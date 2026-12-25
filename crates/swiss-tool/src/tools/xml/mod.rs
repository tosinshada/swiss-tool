//! The XML formatter: format, minify and check XML, broken or not.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{Latest, TextEdit, Tx, Waker};
use swiss_core::json::{Error, Indent};
use swiss_core::xml as core;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub mode: Mode,
    pub indent: Indent,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        text: String,
        /// The first problem, when the result is a best effort.
        error: Option<Error>,
        /// The input's size in bytes.
        size: usize,
    },
}

/// Pure, for the worker.
fn compute(text: &str, options: Options) -> Outcome {
    if text.trim().is_empty() {
        return Outcome::Empty;
    }
    let tokens = core::scan(text);
    Outcome::Done {
        text: match options.mode {
            Mode::Format => core::format(text, &tokens, options.indent),
            Mode::Minify => core::minify(text, &tokens),
        },
        error: core::check(text, &tokens),
        size: text.len(),
    }
}

#[derive(Default)]
pub struct Xml {
    pub options: Options,
    pub input: TextEdit,
    pub outcome: Outcome,
    pub note: Option<String>,
    pub output_note: Option<String>,
    pub copied: Copied,
    jobs: Latest<Outcome>,
}

impl Xml {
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

    pub fn error(&self) -> Option<&Error> {
        match &self.outcome {
            Outcome::Done { error, .. } => error.as_ref(),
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
        |s, text| s.xml.set_text(text),
        |s, note| s.xml.note = Some(note.into()),
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.xml.output() {
        ui::copy_text(tx, text.to_owned(), "xml-copy", |s| &mut s.xml.copied);
    }
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.xml.output() {
        let name = match s.xml.options.mode {
            Mode::Format => "formatted.xml",
            Mode::Minify => "minified.xml",
        };
        ui::save_text(tx, name, "xml", text.to_owned(), |s| &mut s.xml.output_note);
    }
}

/// Puts the cursor where the error is.
pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Some(e) = s.xml.error() {
        let at = e.offset;
        s.xml.input.set_selection(at, at);
        tx.focus("xml-input", false);
    }
}
