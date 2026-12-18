//! The JSON formatter: format, minify and validate JSON, keeping literals as written.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{Latest, TextEdit, Tx, Waker};
use swiss_core::json::{self as core, Duplicate, Error, Indent};

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

/// Input longer than this is formatted on a worker.
const ON_WORKER: usize = 1 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Format,
    Minify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub mode: Mode,
    pub indent: Indent,
    pub sort: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        text: String,
        /// The first key repeated in an object, if any.
        duplicate: Option<Duplicate>,
        /// The input's size in bytes.
        size: usize,
    },
    Error(Error),
}

/// Parses and writes `text` with `options`. Pure, for the worker.
pub fn compute(text: &str, options: Options) -> Outcome {
    if text.trim().is_empty() {
        return Outcome::Empty;
    }
    match core::parse(text) {
        Ok(mut parsed) => {
            if options.sort {
                core::sort_keys(&mut parsed.root);
            }
            let out = match options.mode {
                Mode::Format => core::format(&parsed.root, options.indent),
                Mode::Minify => core::minify(&parsed.root),
            };
            Outcome::Done {
                text: out,
                duplicate: parsed.duplicates.into_iter().next(),
                size: text.len(),
            }
        }
        Err(e) => Outcome::Error(e),
    }
}

pub struct Json {
    pub options: Options,
    pub input: TextEdit,
    pub outcome: Outcome,
    pub note: Option<String>,
    pub output_note: Option<String>,
    pub copied: Copied,
    jobs: Latest<Outcome>,
}

impl Default for Json {
    fn default() -> Self {
        Json {
            options: Options {
                mode: Mode::Format,
                indent: Indent::Two,
                sort: false,
            },
            input: TextEdit::new(""),
            outcome: Outcome::Empty,
            note: None,
            output_note: None,
            copied: Copied::default(),
            jobs: Latest::default(),
        }
    }
}

impl Json {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn recompute(&mut self) {
        self.output_note = None;
        let options = self.options;
        if self.input.text.len() > ON_WORKER {
            self.outcome = Outcome::Working;
            self.jobs
                .request(self.input.text.clone(), move |text| compute(&text, options));
        } else {
            self.jobs.cancel();
            self.outcome = compute(&self.input.text, options);
        }
    }

    pub fn set_options(&mut self, change: impl FnOnce(&mut Options)) {
        change(&mut self.options);
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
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
        |s, text| s.json.set_text(text),
        |s, note| s.json.note = Some(note.into()),
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.json.output() {
        ui::copy_text(tx, text.to_owned(), "json-copy", |s| &mut s.json.copied);
    }
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.json.output() {
        let name = match s.json.options.mode {
            Mode::Format => "formatted.json",
            Mode::Minify => "minified.json",
        };
        ui::save_text(tx, name, "json", text.to_owned(), |s| {
            &mut s.json.output_note
        });
    }
}

/// Puts the cursor where the error is.
pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Outcome::Error(e) = &s.json.outcome {
        let at = e.offset;
        s.json.input.set_selection(at, at);
        tx.focus("json-input", false);
    }
}
