//! Text compare: two texts, line by line and word by word.

mod diff;
#[cfg(test)]
mod tests;
mod view;

pub use diff::{Compared, compare};
pub use view::page;

use std::path::{Path, PathBuf};

use rune::{Latest, Tx, Waker};
use rune_kit::diff::{DiffMode, DiffState};
use swiss_core::compare::{Ignore, lines};

use super::pane::{self, Read, Slot};
pub use super::pane::{Pane, Which};

/// Above this many lines in total, comparing runs on a worker.
const ON_WORKER: usize = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    SideBySide,
    Inline,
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

impl Compare {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker.clone());
        self.original.set_waker(waker.clone());
        self.changed.set_waker(waker);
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
        self.pane_mut(which).set_text(text);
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
        self.pane_mut(which).load_path(path, "compared");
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
            match self.pane_mut(which).poll() {
                Read::Loaded => reloaded = true,
                Read::Failed => changed = true,
                Read::Nothing => {}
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

fn slot(which: Which) -> Slot {
    Slot {
        pane: match which {
            Which::Original => |s| &mut s.compare.original,
            Which::Changed => |s| &mut s.compare.changed,
        },
        changed: |s| s.compare.recompute(),
        can: "compared",
        title: "Choose a text file",
    }
}

pub fn paste(which: Which, tx: &mut Tx) {
    pane::paste(slot(which), tx);
}

pub fn choose_file(which: Which, tx: &mut Tx) {
    pane::choose_file(slot(which), tx);
}
