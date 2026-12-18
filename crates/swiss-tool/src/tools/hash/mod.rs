//! The Hash tool: every digest of text or a file at once, optionally as HMACs, and a check
//! against an expected value. Files are hashed on a worker, a buffer at a time.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use rune::{FileDialogOptions, Latest, LiveRegion, TextEdit, Tx, Waker};
use swiss_core::hash::{
    self as core, Comparison, Format, KeyError, KeyFormat, LineBreaks, Results,
};
use swiss_core::paste::Target;

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

/// Text longer than this is hashed on a worker.
const TEXT_ON_WORKER: usize = 1 << 20;
/// Hashing that takes longer than this shows progress and Cancel.
const PROGRESS_AFTER: f64 = 1.0;
/// How often the page redraws progress while a file is hashed.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Text,
    File,
}

/// The chosen file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileInfo {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

/// A file being hashed.
pub struct Job {
    pub progress: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    /// Window clock when the page first saw it working.
    pub started: Option<f64>,
    /// It has taken long enough to show progress and Cancel.
    pub slow: bool,
}

impl Job {
    fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// What a file job ends with: results, nothing when cancelled, or why the file was unreadable.
type FileOutcome = Result<Option<Results>, String>;

pub struct Hash {
    pub mode: InputMode,
    pub format: Format,
    pub breaks: LineBreaks,
    pub input: TextEdit,
    /// The HMAC key, hidden as typed. Kept in memory only.
    pub key: TextEdit,
    pub key_format: KeyFormat,
    pub key_error: Option<KeyError>,
    pub expected: TextEdit,
    pub file: Option<FileInfo>,
    pub text_results: Option<Results>,
    pub file_results: Option<Results>,
    pub job: Option<Job>,
    /// A file that could not be read.
    pub error: Option<String>,
    pub note: Option<String>,
    pub drop_hover: bool,
    pub copied: Copied,
    texts: Latest<Results>,
    files: Latest<FileOutcome>,
}

impl Default for Hash {
    fn default() -> Self {
        let mut key = TextEdit::new("");
        key.set_secure(true);
        Hash {
            mode: InputMode::Text,
            format: Format::Hex,
            breaks: LineBreaks::Lf,
            input: TextEdit::new(""),
            key,
            key_format: KeyFormat::Text,
            key_error: None,
            expected: TextEdit::new(""),
            file: None,
            text_results: None,
            file_results: None,
            job: None,
            error: None,
            note: None,
            drop_hover: false,
            copied: Copied::default(),
            texts: Latest::default(),
            files: Latest::default(),
        }
    }
}

impl Hash {
    pub fn setup(&mut self, waker: Waker) {
        self.texts.set_waker(waker.clone());
        self.files.set_waker(waker);
    }

    /// The key's bytes, `None` when there is no key. A bad key is recorded in `key_error`.
    fn key_bytes(&mut self) -> Result<Option<Vec<u8>>, KeyError> {
        if self.key.text.is_empty() {
            self.key_error = None;
            return Ok(None);
        }
        let bytes = core::key_bytes(&self.key.text, self.key_format);
        self.key_error = bytes.as_ref().err().copied();
        bytes.map(Some)
    }

    /// Hashes the text again: at once when short, on a worker when long.
    pub fn recompute_text(&mut self) {
        self.text_results = None;
        let Ok(key) = self.key_bytes() else {
            self.texts.cancel();
            return;
        };
        if self.input.text.is_empty() {
            self.texts.cancel();
            return;
        }
        let breaks = self.breaks;
        if self.input.text.len() <= TEXT_ON_WORKER {
            self.texts.cancel();
            self.text_results = Some(core::hash_text(&self.input.text, breaks, key.as_deref()));
        } else {
            let text = self.input.text.clone();
            self.texts.request((text, key), move |(text, key)| {
                core::hash_text(&text, breaks, key.as_deref())
            });
        }
    }

    /// Hashes the chosen file again on a worker, stopping any earlier work.
    pub fn rehash_file(&mut self) {
        if let Some(job) = self.job.take() {
            job.stop();
        }
        self.file_results = None;
        self.error = None;
        let Ok(key) = self.key_bytes() else { return };
        let Some(file) = &self.file else { return };
        let progress = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            progress: progress.clone(),
            cancel: cancel.clone(),
            started: None,
            slow: false,
        });
        let path = file.path.clone();
        let name = file.name.clone();
        self.files.request(path, move |path| {
            let unreadable =
                || format!("{name} could not be read. Check it still exists and you can open it.");
            let reader = std::fs::File::open(&path).map_err(|_| unreadable())?;
            core::hash_reader(reader, key.as_deref(), &progress, &cancel).map_err(|_| unreadable())
        });
    }

    /// The key or its format changed: both inputs are hashed again.
    pub fn key_changed(&mut self) {
        self.recompute_text();
        if self.file.is_some() {
            self.rehash_file();
        }
    }

    pub fn set_mode(&mut self, mode: InputMode) {
        self.mode = mode;
        self.note = None;
    }

    pub fn set_breaks(&mut self, breaks: LineBreaks) {
        self.breaks = breaks;
        self.recompute_text();
    }

    pub fn set_key_format(&mut self, format: KeyFormat) {
        self.key_format = format;
        self.key_changed();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute_text();
    }

    /// Takes a file to hash: File input, its name and size, and the work started.
    pub fn load_path(&mut self, path: &Path) {
        self.mode = InputMode::File;
        self.note = None;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        match std::fs::metadata(path) {
            Ok(meta) if meta.is_file() => {
                self.file = Some(FileInfo {
                    path: path.to_path_buf(),
                    name,
                    size: meta.len(),
                });
                self.rehash_file();
            }
            _ => {
                if let Some(job) = self.job.take() {
                    job.stop();
                }
                self.file = None;
                self.file_results = None;
                self.error = Some(format!(
                    "{name} could not be read. Check it still exists and you can open it."
                ));
            }
        }
    }

    /// Takes dropped files: the first one.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        self.drop_hover = false;
        let Some(first) = paths.first() else { return };
        self.load_path(first);
        if paths.len() > 1 {
            self.note = Some("Only one file is hashed at a time. The first one was used.".into());
        }
    }

    /// Stops hashing the file.
    pub fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.stop();
        }
        self.files.cancel();
        self.note = Some("Hashing was cancelled.".into());
    }

    pub fn clear(&mut self) {
        match self.mode {
            InputMode::Text => self.set_text(""),
            InputMode::File => {
                if let Some(job) = self.job.take() {
                    job.stop();
                }
                self.files.cancel();
                self.file = None;
                self.file_results = None;
                self.error = None;
                self.note = None;
            }
        }
    }

    /// Takes text from smart paste: a hash value goes into Expected, anything else is hashed.
    pub fn receive(&mut self, handoff: Handoff) {
        let Handoff::Text { text, target } = handoff else {
            return;
        };
        if target == Target::HashExpected {
            self.expected.replace_text(text.trim());
        } else {
            self.mode = InputMode::Text;
            self.set_text(&text);
        }
    }

    /// A file part-way through hashing, for the scene that shows progress. Nothing is read.
    pub fn show_working_for_scene(&mut self, name: &str, size: u64, share: f64) {
        self.mode = InputMode::File;
        self.file = Some(FileInfo {
            path: PathBuf::from(name),
            name: name.to_owned(),
            size,
        });
        self.job = Some(Job {
            progress: Arc::new(AtomicU64::new((size as f64 * share) as u64)),
            cancel: Arc::new(AtomicBool::new(false)),
            started: Some(f64::MIN),
            slow: true,
        });
    }

    /// The results for the input shown.
    pub fn results(&self) -> Option<&Results> {
        match self.mode {
            InputMode::Text => self.text_results.as_ref(),
            InputMode::File => self.file_results.as_ref(),
        }
    }

    pub fn comparison(&self) -> Comparison {
        match self.results() {
            Some(r) => core::compare(&self.expected.text, r),
            None => Comparison::Empty,
        }
    }

    pub fn is_working(&self) -> bool {
        match self.mode {
            InputMode::Text => self.texts.is_busy(),
            InputMode::File => self.job.is_some(),
        }
    }

    /// The share of the file read so far, once it has taken long enough to show.
    pub fn progress(&self) -> Option<f64> {
        let job = self.job.as_ref().filter(|j| j.slow)?;
        let size = self.file.as_ref()?.size.max(1);
        Some((job.progress.load(Ordering::Relaxed) as f64 / size as f64).min(1.0))
    }

    /// Lands finished work, keeps progress moving and ends the Copied state.
    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.copied.poll(clock);
        if let Some(results) = self.texts.take() {
            self.text_results = Some(results);
            changed = true;
        }
        if let Some(outcome) = self.files.take() {
            self.job = None;
            match outcome {
                Ok(Some(results)) => {
                    self.file_results = Some(results);
                    tx.announce("Hashes ready", LiveRegion::Polite);
                }
                Ok(None) => {}
                Err(message) => {
                    self.file_results = None;
                    self.error = Some(message);
                }
            }
            changed = true;
        }
        if let Some(job) = &mut self.job {
            let started = *job.started.get_or_insert(clock);
            job.slow = clock - started >= PROGRESS_AFTER;
            tx.wake_after(PROGRESS_EVERY);
            changed = true;
        }
        changed
    }
}

fn copied(s: &mut State) -> &mut Copied {
    &mut s.hash.copied
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.hash.set_text(text),
        |s, note| s.hash.note = Some(note.into()),
    );
}

pub fn choose_file(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Choose a file to hash".into(),
        add_to_recent: false,
        ..Default::default()
    };
    tx.open_file(
        options,
        |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => s.hash.load_path(&path),
            Ok(None) => {}
            Err(_) => s.hash.note = Some("The file picker could not be opened.".into()),
        },
    );
}

/// Copies one result as shown, in the chosen format.
pub fn copy_result(i: usize) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |s: &mut State, tx: &mut Tx| {
        let Some(results) = s.hash.results() else {
            return;
        };
        let Some((algorithm, digest)) = results.digests.get(i) else {
            return;
        };
        let text = core::format(digest, s.hash.format);
        ui::copy_text(tx, text, view::copy_key(*algorithm), copied);
    }
}

pub fn toggle_key_shown(s: &mut State) {
    let shown = !s.hash.key.is_masked();
    s.hash.key.set_revealed(!shown);
}
