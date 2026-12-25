//! The JSON formatter: format, minify and validate JSON, keeping literals as written, or browse it
//! as a tree.

pub mod browse;
#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use std::sync::Arc;

use rune::{Latest, TextEdit, Tx, Waker};
use swiss_core::json::{self as core, Duplicate, Error, Indent};

use swiss_core::json_tree::Index;

use self::browse::Browse;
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
    Tree,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub mode: Mode,
    pub indent: Indent,
    pub sort: bool,
}

/// A document's index, which a worker builds and the tree view shares.
#[derive(Clone, Debug)]
pub struct Shared(Arc<Index>);

impl PartialEq for Shared {
    fn eq(&self, other: &Shared) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Shared {}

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
    /// [`Outcome::Done`] for the tree view.
    Tree {
        index: Shared,
        duplicate: Option<Duplicate>,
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
        Ok(parsed) if options.mode == Mode::Tree => {
            let duplicate = parsed.duplicates.into_iter().next();
            match Index::new(text, options.sort) {
                Ok(index) => Outcome::Tree {
                    index: Shared(Arc::new(index)),
                    duplicate,
                    size: text.len(),
                },
                Err(e) => Outcome::Error(e),
            }
        }
        Ok(mut parsed) => {
            if options.sort {
                core::sort_keys(&mut parsed.root);
            }
            let out = match options.mode {
                Mode::Format => core::format(&parsed.root, options.indent),
                Mode::Minify | Mode::Tree => core::minify(&parsed.root),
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
    pub browse: Browse,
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
            browse: Browse::default(),
            note: None,
            output_note: None,
            copied: Copied::default(),
            jobs: Latest::default(),
        }
    }
}

impl Json {
    pub fn setup(&mut self, waker: Waker) {
        self.browse.set_waker(waker.clone());
        self.jobs.set_waker(waker);
    }

    pub fn recompute(&mut self) {
        self.output_note = None;
        let options = self.options;
        if self.input.text.len() > ON_WORKER {
            self.show(Outcome::Working);
            self.jobs
                .request(self.input.text.clone(), move |text| compute(&text, options));
        } else {
            self.jobs.cancel();
            let outcome = compute(&self.input.text, options);
            self.show(outcome);
        }
    }

    fn show(&mut self, outcome: Outcome) {
        self.browse.show(match &outcome {
            Outcome::Tree { index, .. } => Some(index.0.clone()),
            _ => None,
        });
        self.outcome = outcome;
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

    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.copied.poll(clock) | self.browse.poll(tx);
        if let Some(outcome) = self.jobs.take() {
            self.show(outcome);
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
            Mode::Minify | Mode::Tree => "minified.json",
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
