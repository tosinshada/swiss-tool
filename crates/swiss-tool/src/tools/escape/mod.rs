//! String escape: text as a string for JSON, C#, JavaScript, SQL, CSV or regex, and back.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{Latest, TextEdit, Tx, Waker};
use rune_kit::SelectState;
use swiss_core::escape::{self as core, Format};
use swiss_core::json::Error;

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

/// Input longer than this is processed on a worker.
const ON_WORKER: usize = 1 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Escape,
    Unescape,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        text: String,
        /// Compacting was asked for, but the input is not JSON.
        not_json: bool,
    },
    Error(Error),
}

/// Pure, for the worker.
fn compute(text: &str, mode: Mode, options: core::Options) -> Outcome {
    if text.is_empty() {
        return Outcome::Empty;
    }
    match mode {
        Mode::Escape => {
            let core::Escaped { text, not_json } = core::escape(text, options);
            Outcome::Done { text, not_json }
        }
        Mode::Unescape => match core::unescape(text, options.format) {
            Ok(text) => Outcome::Done {
                text,
                not_json: false,
            },
            Err(e) => Outcome::Error(e),
        },
    }
}

#[derive(Default)]
pub struct Escape {
    pub mode: Mode,
    pub options: core::Options,
    pub format_picker: SelectState,
    pub input: TextEdit,
    pub outcome: Outcome,
    pub note: Option<String>,
    pub output_note: Option<String>,
    pub copied: Copied,
    jobs: Latest<Outcome>,
}

impl Escape {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn recompute(&mut self) {
        self.output_note = None;
        let (mode, options) = (self.mode, self.options);
        if self.input.text.len() > ON_WORKER {
            self.outcome = Outcome::Working;
            self.jobs.request(self.input.text.clone(), move |text| {
                compute(&text, mode, options)
            });
        } else {
            self.jobs.cancel();
            self.outcome = compute(&self.input.text, mode, options);
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.recompute();
    }

    pub fn set_options(&mut self, change: impl FnOnce(&mut core::Options)) {
        change(&mut self.options);
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    /// Moves the output into the input and turns the other way.
    pub fn swap(&mut self) {
        let mode = match self.mode {
            Mode::Escape => Mode::Unescape,
            Mode::Unescape => Mode::Escape,
        };
        let output = self.output().map(str::to_owned);
        self.mode = mode;
        match output {
            Some(output) => self.set_text(&output),
            None => self.recompute(),
        }
    }

    /// Takes a string from smart paste: a quoted JSON string.
    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            self.mode = Mode::Unescape;
            self.options.format = Format::Json;
            self.set_text(&text);
        }
    }

    pub fn output(&self) -> Option<&str> {
        match &self.outcome {
            Outcome::Done { text, .. } => Some(text),
            _ => None,
        }
    }

    pub fn poll(&mut self, clock: f64) -> bool {
        let mut changed = self.copied.poll(clock);
        if let Some(outcome) = self.jobs.take() {
            self.outcome = outcome;
            changed = true;
        }
        changed
    }
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.escape.set_text(text),
        |s, note| s.escape.note = Some(note.into()),
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.escape.output() {
        ui::copy_text(tx, text.to_owned(), "escape-copy", |s| &mut s.escape.copied);
    }
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.escape.output() {
        let name = match s.escape.mode {
            Mode::Escape => "escaped.txt",
            Mode::Unescape => "unescaped.txt",
        };
        ui::save_text(tx, name, "txt", text.to_owned(), |s| {
            &mut s.escape.output_note
        });
    }
}

/// Puts the cursor where the error is.
pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Outcome::Error(e) = &s.escape.outcome {
        let at = e.offset;
        s.escape.input.set_selection(at, at);
        tx.focus("escape-input", false);
    }
}
