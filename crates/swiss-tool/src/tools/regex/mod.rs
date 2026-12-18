//! Regex tester: a pattern in Rust regex syntax against sample text.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use std::sync::Arc;

use rune::{Latest, TextEdit, Tx, Waker};
use swiss_core::regex::{self as core, Flags, Found, PatternError};

use crate::State;
use crate::handoff::Handoff;

/// Text longer than this is matched on a worker.
const ON_WORKER: usize = 1 << 20;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Error(PatternError),
    Found(Arc<Found>),
}

fn compute(pattern: &str, flags: Flags, text: &str) -> Outcome {
    if pattern.is_empty() {
        return Outcome::Empty;
    }
    match core::compile(pattern, flags) {
        Err(e) => Outcome::Error(e),
        Ok(_) if text.is_empty() => Outcome::Empty,
        Ok(re) => Outcome::Found(Arc::new(core::find_all(&re, text))),
    }
}

#[derive(Default)]
pub struct RegexTester {
    pub pattern: TextEdit,
    pub flags: Flags,
    pub text: TextEdit,
    pub outcome: Outcome,
    /// The match chosen in the list.
    pub chosen: Option<usize>,
    jobs: Latest<Outcome>,
}

impl RegexTester {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn recompute(&mut self) {
        self.chosen = None;
        let pattern = self.pattern.text.clone();
        let flags = self.flags;
        if self.text.text.len() > ON_WORKER && !pattern.is_empty() {
            // A pattern error shows at once; only matching waits for the worker.
            if let Err(e) = core::compile(&pattern, flags) {
                self.jobs.cancel();
                self.outcome = Outcome::Error(e);
                return;
            }
            self.outcome = Outcome::Working;
            self.jobs.request(self.text.text.clone(), move |text| {
                compute(&pattern, flags, &text)
            });
        } else {
            self.jobs.cancel();
            self.outcome = compute(&pattern, flags, &self.text.text);
        }
    }

    pub fn set_pattern(&mut self, pattern: &str) {
        self.pattern.replace_text(pattern);
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.text.replace_text(text);
        self.recompute();
    }

    pub fn toggle(&mut self, flag: fn(&mut Flags) -> &mut bool) {
        let f = flag(&mut self.flags);
        *f = !*f;
        self.recompute();
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            self.set_text(&text);
        }
    }

    pub fn poll(&mut self) -> bool {
        match self.jobs.take() {
            Some(outcome) => {
                self.outcome = outcome;
                true
            }
            None => false,
        }
    }
}

/// Selects match `i` in the test text and moves the editor to it.
pub fn choose(s: &mut State, tx: &mut Tx, i: usize) {
    let Outcome::Found(found) = &s.regex.outcome else {
        return;
    };
    let Some(m) = found.listed.get(i) else {
        return;
    };
    let (start, end) = (m.start, m.end);
    s.regex.chosen = Some(i);
    s.regex.text.set_selection(start, end);
    tx.focus("regex-text", false);
}
