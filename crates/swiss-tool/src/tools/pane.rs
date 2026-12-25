//! A text input that can also be filled from a file: the panes of the compare tools, and the
//! input of tools that open data files.

use std::path::{Path, PathBuf};

use rune::{ClipboardContent, FileDialogOptions, Latest, LiveRegion, TextEdit, Tx, Waker};

use crate::State;

/// The largest file a pane opens.
const FILE_LIMIT: u64 = 10 * 1024 * 1024;

/// Which of two panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Original,
    Changed,
}

#[derive(Default)]
pub struct Pane {
    pub edit: TextEdit,
    /// The file the text came from.
    pub file: Option<String>,
    pub error: Option<String>,
    reads: Latest<Result<(String, String), String>>,
}

/// What [`Pane::poll`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Nothing,
    /// The pane has the file's text.
    Loaded,
    /// The pane kept its text and has an error.
    Failed,
}

impl Pane {
    pub fn set_waker(&mut self, waker: Waker) {
        self.reads.set_waker(waker);
    }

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

    /// Typed or pasted text, which forgets the file the earlier text came from.
    pub fn set_text(&mut self, text: &str) {
        self.edit.replace_text(text);
        self.file = None;
        self.error = None;
    }

    /// Starts reading `path`. The pane keeps its text until the read succeeds. `can` is what the
    /// tool does with files, for errors: "Files up to 10 MB can be compared."
    pub fn load_path(&mut self, path: &Path, can: &'static str) {
        self.error = None;
        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > FILE_LIMIT => {
                self.error = Some(too_large(&file_name(path), can));
            }
            _ => self
                .reads
                .request(path.to_path_buf(), move |path| read_text(path, can)),
        }
    }

    pub fn poll(&mut self) -> Read {
        match self.reads.take() {
            Some(Ok((name, text))) => {
                self.edit.replace_text(&text);
                self.file = Some(name);
                self.error = None;
                Read::Loaded
            }
            Some(Err(message)) => {
                self.error = Some(message);
                Read::Failed
            }
            None => Read::Nothing,
        }
    }
}

/// Where a pane is in the app's state, for its Paste and Open… buttons.
#[derive(Clone, Copy)]
pub struct Slot {
    pub pane: fn(&mut State) -> &mut Pane,
    /// Runs after pasted text is in.
    pub changed: fn(&mut State),
    /// What the tool does with files, as [`Pane::load_path`] takes it.
    pub can: &'static str,
    /// The file picker's title.
    pub title: &'static str,
}

pub fn paste(slot: Slot, tx: &mut Tx) {
    tx.read_clipboard(
        move |s: &mut State, content: &ClipboardContent, tx: &mut Tx| {
            let text = content.text();
            if text.is_empty() {
                let message = "There is no text on the clipboard to paste.";
                (slot.pane)(s).error = Some(message.into());
                tx.announce(message, LiveRegion::Polite);
            } else {
                (slot.pane)(s).set_text(text);
                (slot.changed)(s);
            }
        },
    );
}

pub fn choose_file(slot: Slot, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: slot.title.into(),
        add_to_recent: false,
        ..Default::default()
    };
    tx.open_file(
        options,
        move |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => (slot.pane)(s).load_path(&path, slot.can),
            Ok(None) => {}
            Err(_) => (slot.pane)(s).error = Some("The file picker could not be opened.".into()),
        },
    );
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn too_large(name: &str, can: &str) -> String {
    format!("{name} is larger than 10 MB. Files up to 10 MB can be {can}.")
}

fn read_text(path: PathBuf, can: &str) -> Result<(String, String), String> {
    let name = file_name(&path);
    let bytes = std::fs::read(&path)
        .map_err(|_| format!("{name} could not be read. It may be open in another program."))?;
    if bytes.len() as u64 > FILE_LIMIT {
        return Err(too_large(&name, can));
    }
    match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => Ok((name, text)),
        _ => Err(format!(
            "{name} is not text. Only UTF-8 text files can be {can}."
        )),
    }
}
