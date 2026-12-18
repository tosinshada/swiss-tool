//! The Base64 tool: encode and decode text and files.
//!
//! Results are live: every edit or choice recomputes the output. Inputs up to 1 MB are worked
//! out at once; larger ones on a worker through [`Latest`], so only the newest result lands.
//! Nothing here is ever saved to disk except a file the user asks to save.

mod view;

pub use view::page;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rune::{
    ClipboardContent, FileDialogOptions, ImageCache, Latest, LiveRegion, TextEdit, Tx, Waker,
};
use swiss_core::base64::{self as b64, Alphabet, Content, DecodeError};

use crate::State;

/// Inputs larger than this are worked out on a worker.
pub const SYNC_LIMIT: usize = 1 << 20;
/// Output text longer than this is shown truncated; Copy and Save use all of it.
pub const DISPLAY_LIMIT: usize = 1 << 20;
/// Files larger than this are refused.
pub const FILE_LIMIT: u64 = 50 * 1024 * 1024;
/// How much of binary output the hex view shows.
pub const HEX_LIMIT: usize = 256;
/// How long the Copy button says Copied.
const COPIED_FOR: f64 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Encode,
    Decode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Text,
    File,
}

/// A file chosen or dropped as input.
#[derive(Clone, Debug)]
pub struct LoadedFile {
    pub name: String,
    pub bytes: Arc<[u8]>,
}

/// What the output holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Encoded Base64 text.
    Base64,
    /// Decoded bytes, by content.
    Decoded(Content),
}

/// A finished result.
#[derive(Clone, Debug)]
pub struct Done {
    /// The full output: Base64 text when encoding, the decoded bytes when decoding.
    pub bytes: Arc<[u8]>,
    pub kind: Kind,
    /// Text to show, cut to [`DISPLAY_LIMIT`]; `None` for images and binary data.
    pub display: Option<Arc<str>>,
    pub truncated: bool,
    /// Hex view of the first bytes, for binary data and images that fail to decode.
    pub hex: Option<Arc<str>>,
}

impl Done {
    /// The full output as text, when it is text.
    pub fn text(&self) -> Option<&str> {
        match self.kind {
            Kind::Base64 | Kind::Decoded(Content::Text { .. }) => {
                std::str::from_utf8(&self.bytes).ok()
            }
            Kind::Decoded(_) => None,
        }
    }

    pub fn content(&self) -> Content {
        match self.kind {
            Kind::Base64 => Content::Text { json: false },
            Kind::Decoded(content) => content,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum Output {
    #[default]
    Empty,
    /// Work on a large input is running.
    Working,
    Ready(Done),
    Error(DecodeError),
}

/// What the input side holds, for [`compute`].
#[derive(Clone, Debug)]
pub enum Source {
    Text(String),
    Bytes(Arc<[u8]>),
}

impl Source {
    fn len(&self) -> usize {
        match self {
            Source::Text(t) => t.len(),
            Source::Bytes(b) => b.len(),
        }
    }
}

#[derive(Default)]
pub struct Base64 {
    pub direction: Direction,
    pub alphabet: Alphabet,
    pub mode: InputMode,
    pub input: TextEdit,
    pub file: Option<LoadedFile>,
    pub output: Output,
    /// A short note on the input side: a refused file, nothing to paste, several files dropped.
    pub note: Option<String>,
    /// A short note on the output side: where a file was saved, or why it was not.
    pub output_note: Option<String>,
    /// Until when (window clock seconds) Copy says Copied.
    pub copied_until: Option<f64>,
    /// A file is being dragged over the page.
    pub drop_hover: bool,
    /// The preview of an image result.
    pub image: Option<rune::Image>,
    /// The preview has finished decoding, one way or the other, and the page has been told.
    image_settled: bool,
    images: Option<ImageCache>,
    jobs: Latest<Output>,
    reads: Latest<Result<LoadedFile, String>>,
    saves: Latest<String>,
}

/// Works out the output for `source`. Pure, so it can run on a worker.
pub fn compute(direction: Direction, alphabet: Alphabet, source: Source) -> Output {
    if source.len() == 0 {
        return Output::Empty;
    }
    match direction {
        Direction::Encode => {
            let bytes = match &source {
                Source::Text(t) => t.as_bytes(),
                Source::Bytes(b) => b,
            };
            let text = b64::encode(bytes, alphabet);
            Output::Ready(done(text.into_bytes().into(), Kind::Base64))
        }
        Direction::Decode => {
            let text = match &source {
                Source::Text(t) => std::borrow::Cow::Borrowed(t.as_str()),
                Source::Bytes(b) => String::from_utf8_lossy(b),
            };
            match b64::decode(&text, alphabet) {
                Ok(bytes) => {
                    let content = b64::inspect(&bytes);
                    Output::Ready(done(bytes.into(), Kind::Decoded(content)))
                }
                Err(err) => Output::Error(err),
            }
        }
    }
}

fn done(bytes: Arc<[u8]>, kind: Kind) -> Done {
    let is_text = matches!(kind, Kind::Base64 | Kind::Decoded(Content::Text { .. }));
    let (display, truncated) = if is_text {
        let text = std::str::from_utf8(&bytes).unwrap_or_default();
        let mut end = text.len().min(DISPLAY_LIMIT);
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        (Some(Arc::from(&text[..end])), end < text.len())
    } else {
        (None, false)
    };
    let hex = (!is_text).then(|| Arc::from(b64::hex_dump(&bytes, HEX_LIMIT)));
    Done {
        bytes,
        kind,
        display,
        truncated,
        hex,
    }
}

impl Base64 {
    /// Called once with the app's waker: background results and image decodes wake the window.
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker.clone());
        self.reads.set_waker(waker.clone());
        self.saves.set_waker(waker.clone());
        self.images = Some(ImageCache::new(waker));
        // A result computed before setup (a scene, say) gets its preview now.
        let output = std::mem::take(&mut self.output);
        self.set_output(output);
    }

    /// What the input side currently holds.
    pub fn source(&self) -> Source {
        match self.mode {
            InputMode::Text => Source::Text(self.input.text.clone()),
            InputMode::File => match &self.file {
                Some(file) => Source::Bytes(file.bytes.clone()),
                None => Source::Bytes(Arc::from([])),
            },
        }
    }

    /// Recomputes the output after any change to the input or the choices.
    pub fn recompute(&mut self) {
        self.copied_until = None;
        self.output_note = None;
        let source = self.source();
        if source.len() <= SYNC_LIMIT {
            self.jobs.cancel();
            let output = compute(self.direction, self.alphabet, source);
            self.set_output(output);
        } else {
            let (direction, alphabet) = (self.direction, self.alphabet);
            self.jobs
                .request(source, move |source| compute(direction, alphabet, source));
            self.set_output(Output::Working);
        }
    }

    fn set_output(&mut self, output: Output) {
        self.image = match (&output, &self.images) {
            (Output::Ready(done), Some(images))
                if matches!(done.kind, Kind::Decoded(Content::Image(_))) =>
            {
                Some(images.load(done.bytes.clone()))
            }
            _ => None,
        };
        self.image_settled = false;
        self.output = output;
    }

    /// Lands background results. Returns whether anything changed.
    pub fn poll(&mut self, clock: f64) -> bool {
        let mut changed = false;
        if let Some(output) = self.jobs.take() {
            self.set_output(output);
            changed = true;
        }
        if let Some(read) = self.reads.take() {
            match read {
                Ok(file) => {
                    self.file = Some(file);
                    self.mode = InputMode::File;
                    self.recompute();
                }
                Err(note) => self.note = Some(note),
            }
            changed = true;
        }
        if let Some(note) = self.saves.take() {
            self.output_note = Some(note);
            changed = true;
        }
        if let Some(image) = &self.image
            && !self.image_settled
            && (image.is_ready() || image.error().is_some())
        {
            self.image_settled = true;
            changed = true;
        }
        if self.copied_until.is_some_and(|until| clock >= until) {
            self.copied_until = None;
            changed = true;
        }
        changed
    }

    pub fn is_reading(&self) -> bool {
        self.reads.is_busy()
    }

    pub fn set_direction(&mut self, direction: Direction) {
        if self.direction != direction {
            self.direction = direction;
            self.recompute();
        }
    }

    pub fn set_alphabet(&mut self, alphabet: Alphabet) {
        if self.alphabet != alphabet {
            self.alphabet = alphabet;
            self.recompute();
        }
    }

    pub fn set_mode(&mut self, mode: InputMode) {
        if self.mode != mode {
            self.mode = mode;
            self.note = None;
            self.recompute();
        }
    }

    /// Empties the input and the output.
    pub fn clear(&mut self) {
        self.input.replace_text("");
        self.file = None;
        self.note = None;
        self.reads.cancel();
        self.recompute();
    }

    /// Replaces the text input, as Paste does.
    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    /// Takes text handed over by smart paste: Decode with Text input, in the alphabet the text is
    /// valid in.
    pub fn receive(&mut self, handoff: crate::handoff::Handoff) {
        let crate::handoff::Handoff::Text { text, .. } = handoff else {
            return;
        };
        self.mode = InputMode::Text;
        self.direction = Direction::Decode;
        self.alphabet = match b64::decode(&text, Alphabet::Standard) {
            Err(DecodeError::WrongAlphabet { suggested }) => suggested,
            _ => Alphabet::Standard,
        };
        self.set_text(&text);
    }

    /// Starts reading `path` as the input file, unless it is too large. The previous input stays
    /// until the read succeeds.
    pub fn load_path(&mut self, path: &Path) {
        self.note = None;
        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > FILE_LIMIT => {
                self.note = Some("Files up to 50 MB are supported. This one is larger.".into());
            }
            Ok(_) => {
                self.reads.request(path.to_path_buf(), read_file);
            }
            Err(_) => self.note = Some(unreadable(path)),
        }
    }

    /// Takes dropped files: the first one, switching to File input.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        self.drop_hover = false;
        let Some(first) = paths.first() else { return };
        // File input is selected once the read succeeds, so a refused file leaves the input as
        // it was.
        self.load_path(first);
        if paths.len() > 1 && self.note.is_none() {
            self.note = Some("Only one file is used at a time. The first one was loaded.".into());
        }
    }

    /// The name Save as file suggests.
    pub fn suggested_name(&self) -> String {
        let content = match &self.output {
            Output::Ready(done) => done.content(),
            _ => Content::Binary,
        };
        let input_name = match self.mode {
            InputMode::File => self.file.as_ref().map(|f| f.name.as_str()),
            InputMode::Text => None,
        };
        b64::suggested_name(self.direction == Direction::Encode, content, input_name)
    }

    /// Writes the full output to `path` on a worker.
    pub fn save_to(&mut self, path: PathBuf) {
        let Output::Ready(done) = &self.output else {
            return;
        };
        let bytes = done.bytes.clone();
        self.saves.request(path, move |path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match std::fs::write(&path, &bytes) {
                Ok(()) => format!("Saved as {name}."),
                Err(_) => format!("Could not save {name}. Check the folder can be written to."),
            }
        });
    }
}

fn read_file(path: PathBuf) -> Result<LoadedFile, String> {
    let bytes = std::fs::read(&path).map_err(|_| unreadable(&path))?;
    if bytes.len() as u64 > FILE_LIMIT {
        return Err("Files up to 50 MB are supported. This one is larger.".into());
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(LoadedFile {
        name,
        bytes: bytes.into(),
    })
}

fn unreadable(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{name} could not be read. It may be open in another program.")
}

// Handlers for the page's controls.

pub fn paste(_: &mut State, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut State, content: &ClipboardContent, tx: &mut Tx| {
        let text = content.text();
        if text.is_empty() {
            s.base64.note = Some("There is no text on the clipboard to paste.".into());
            tx.announce(
                "There is no text on the clipboard to paste.",
                LiveRegion::Polite,
            );
        } else {
            s.base64.set_text(text);
        }
    });
}

pub fn choose_file(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Choose a file".into(),
        add_to_recent: false,
        ..Default::default()
    };
    tx.open_file(
        options,
        |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => s.base64.load_path(&path),
            Ok(None) => {}
            Err(_) => s.base64.note = Some("The file picker could not be opened.".into()),
        },
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    let Output::Ready(done) = &s.base64.output else {
        return;
    };
    let Some(text) = done.text() else { return };
    tx.copy_then(text.to_owned(), |s: &mut State, result, tx: &mut Tx| {
        if result.is_ok() {
            s.base64.copied_until = Some(tx.clock() + COPIED_FOR);
            tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
            tx.announce("Copied", LiveRegion::Polite);
        }
    });
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if !matches!(s.base64.output, Output::Ready(_)) {
        return;
    }
    let name = s.base64.suggested_name();
    let extension = name.rsplit('.').next().unwrap_or("bin").to_owned();
    let options = FileDialogOptions {
        title: "Save output".into(),
        file_name: Some(name),
        add_to_recent: false,
        ..Default::default()
    }
    .filter(
        format!("{} file", extension.to_uppercase()),
        &[extension.as_str()],
    )
    .filter("All files", &["*"]);
    tx.save_file(
        options,
        |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => s.base64.save_to(path),
            Ok(None) => {}
            Err(_) => s.base64.output_note = Some("The save dialog could not be opened.".into()),
        },
    );
}

#[cfg(test)]
mod tests;
