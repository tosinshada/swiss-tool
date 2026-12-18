//! Text compare: two texts, line by line and word by word.

mod diff;
#[cfg(test)]
mod tests;
mod view;

pub use diff::{Compared, compare};
pub use view::page;

use std::path::{Path, PathBuf};

use rune::{ClipboardContent, FileDialogOptions, Latest, LiveRegion, TextEdit, Tx, Waker};
use rune_kit::diff::{DiffMode, DiffState};
use swiss_core::compare::{Ignore, lines};

use crate::State;

/// Above this many lines in total, comparing runs on a worker.
const ON_WORKER: usize = 10_000;
/// The largest file a pane opens.
const FILE_LIMIT: u64 = 10 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    SideBySide,
    Inline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Original,
    Changed,
}

/// One of the two texts.
#[derive(Default)]
pub struct Pane {
    pub edit: TextEdit,
    /// The file the text came from.
    pub file: Option<String>,
    pub error: Option<String>,
    reads: Latest<Result<(String, String), String>>,
}

impl Pane {
    /// "Original · appsettings.json", "Original · pasted", or "Original" while empty.
    pub fn label(&self, which: Which) -> String {
        let name = match which {
            Which::Original => "Original",
            Which::Changed => "Changed",
        };
        match (&self.file, self.edit.text.is_empty()) {
            (Some(file), _) => format!("{name} · {file}"),
            (None, false) => format!("{name} · pasted"),
            (None, true) => name.to_owned(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        summary: String,
        identical: bool,
    },
}

pub struct Compare {
    pub original: Pane,
    pub changed: Pane,
    pub layout: Layout,
    pub ignore: Ignore,
    pub outcome: Outcome,
    /// The result drawn side by side, and inline.
    pub split: DiffState,
    pub unified: DiffState,
    pub drop_hover: Option<Which>,
    jobs: Latest<Compared>,
}

impl Default for Compare {
    fn default() -> Self {
        let mut split = DiffState::default();
        split.set_mode(DiffMode::Split);
        let mut unified = DiffState::default();
        unified.set_mode(DiffMode::Unified);
        Compare {
            original: Pane::default(),
            changed: Pane::default(),
            layout: Layout::default(),
            ignore: Ignore::default(),
            outcome: Outcome::Empty,
            split,
            unified,
            drop_hover: None,
            jobs: Latest::default(),
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn too_large(name: &str) -> String {
    format!("{name} is larger than 10 MB. Files up to 10 MB can be compared.")
}

fn read_text(path: PathBuf) -> Result<(String, String), String> {
    let name = file_name(&path);
    let bytes = std::fs::read(&path)
        .map_err(|_| format!("{name} could not be read. It may be open in another program."))?;
    if bytes.len() as u64 > FILE_LIMIT {
        return Err(too_large(&name));
    }
    match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Ok((name, text)),
        _ => Err(format!(
            "{name} is not text. Only UTF-8 text files can be compared."
        )),
    }
}

impl Compare {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker.clone());
        self.original.reads.set_waker(waker.clone());
        self.changed.reads.set_waker(waker);
    }

    pub fn pane(&self, which: Which) -> &Pane {
        match which {
            Which::Original => &self.original,
            Which::Changed => &self.changed,
        }
    }

    pub fn pane_mut(&mut self, which: Which) -> &mut Pane {
        match which {
            Which::Original => &mut self.original,
            Which::Changed => &mut self.changed,
        }
    }

    fn show(&mut self, compared: Compared) {
        self.outcome = Outcome::Done {
            summary: compared.summary(),
            identical: compared.changed + compared.added + compared.removed == 0,
        };
        self.split.set_files(vec![compared.diff.clone()]);
        self.unified.set_files(vec![compared.diff]);
    }

    pub fn recompute(&mut self) {
        let (old, new) = (&self.original.edit.text, &self.changed.edit.text);
        if old.is_empty() && new.is_empty() {
            self.jobs.cancel();
            self.outcome = Outcome::Empty;
            self.split.set_files(Vec::new());
            self.unified.set_files(Vec::new());
            return;
        }
        let ignore = self.ignore;
        if lines(old).len() + lines(new).len() > ON_WORKER {
            self.outcome = Outcome::Working;
            self.jobs
                .request((old.clone(), new.clone()), move |(old, new)| {
                    compare(&old, &new, ignore)
                });
        } else {
            self.jobs.cancel();
            let compared = compare(old, new, ignore);
            self.show(compared);
        }
    }

    /// Typed or pasted text. Pasting forgets the file the text came from.
    pub fn set_text(&mut self, which: Which, text: &str) {
        let pane = self.pane_mut(which);
        pane.edit.replace_text(text);
        pane.file = None;
        pane.error = None;
        self.recompute();
    }

    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = layout;
    }

    pub fn toggle_whitespace(&mut self) {
        self.ignore.whitespace = !self.ignore.whitespace;
        self.recompute();
    }

    pub fn toggle_case(&mut self) {
        self.ignore.case = !self.ignore.case;
        self.recompute();
    }

    /// Exchanges the two texts and their labels.
    pub fn swap(&mut self) {
        std::mem::swap(&mut self.original.edit, &mut self.changed.edit);
        std::mem::swap(&mut self.original.file, &mut self.changed.file);
        std::mem::swap(&mut self.original.error, &mut self.changed.error);
        self.original.edit.focused = false;
        self.changed.edit.focused = false;
        self.recompute();
    }

    /// Starts reading `path` into a pane. The pane keeps its text until the read succeeds.
    pub fn load_path(&mut self, which: Which, path: &Path) {
        let pane = self.pane_mut(which);
        pane.error = None;
        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > FILE_LIMIT => pane.error = Some(too_large(&file_name(path))),
            _ => pane.reads.request(path.to_path_buf(), read_text),
        }
    }

    /// Takes dropped files on a pane: the first one.
    pub fn drop_files(&mut self, which: Which, paths: &[PathBuf]) {
        self.drop_hover = None;
        if let Some(first) = paths.first() {
            self.load_path(which, first);
        }
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        let mut reloaded = false;
        for which in [Which::Original, Which::Changed] {
            let pane = self.pane_mut(which);
            match pane.reads.take() {
                Some(Ok((name, text))) => {
                    pane.edit.replace_text(&text);
                    pane.file = Some(name);
                    pane.error = None;
                    reloaded = true;
                }
                Some(Err(message)) => {
                    pane.error = Some(message);
                    changed = true;
                }
                None => {}
            }
        }
        if reloaded {
            self.recompute();
            changed = true;
        }
        if let Some(compared) = self.jobs.take() {
            self.show(compared);
            changed = true;
        }
        changed
    }
}

// Handlers for the page's controls.

pub fn paste(which: Which, tx: &mut Tx) {
    tx.read_clipboard(
        move |s: &mut State, content: &ClipboardContent, tx: &mut Tx| {
            let text = content.text();
            if text.is_empty() {
                let message = "There is no text on the clipboard to paste.";
                s.compare.pane_mut(which).error = Some(message.into());
                tx.announce(message, LiveRegion::Polite);
            } else {
                s.compare.set_text(which, text);
            }
        },
    );
}

pub fn choose_file(which: Which, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Choose a text file".into(),
        add_to_recent: false,
        ..Default::default()
    };
    tx.open_file(
        options,
        move |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => s.compare.load_path(which, &path),
            Ok(None) => {}
            Err(_) => {
                s.compare.pane_mut(which).error =
                    Some("The file picker could not be opened.".into())
            }
        },
    );
}
