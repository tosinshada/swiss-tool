//! The SQL formatter: format or minify SQL, and expand `sp_executesql` calls.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{Latest, TextEdit, Tx, Waker};
use rune_kit::SelectState;
use swiss_core::json::Error;
use swiss_core::sql::{self as core, Dialect};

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
    pub format: core::Options,
    /// Expand `sp_executesql` calls, with SQL Server.
    pub expand: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mode: Mode::Format,
            format: core::Options::default(),
            expand: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        text: String,
        /// About the calls that were expanded and those that could not be.
        notes: Vec<String>,
        /// The first parenthesis without a partner.
        warning: Option<Error>,
    },
    Error(Error),
}

/// Pure, for the worker.
fn compute(text: &str, options: Options) -> Outcome {
    if text.trim().is_empty() {
        return Outcome::Empty;
    }
    run(text, options).unwrap_or_else(Outcome::Error)
}

fn run(text: &str, options: Options) -> Result<Outcome, Error> {
    let tokens = core::tokenize(text, options.format.dialect)?;
    let warning = core::unbalanced(text, &tokens);
    let mut notes = Vec::new();
    let mut expanded = None;
    if options.expand && options.format.dialect == Dialect::SqlServer {
        let e = core::expand(text)?;
        match e.calls {
            0 => {}
            1 => notes.push("Expanded 1 sp_executesql call.".to_owned()),
            n => notes.push(format!("Expanded {n} sp_executesql calls.")),
        }
        notes.extend(e.notes);
        expanded = Some(e.text);
    }
    let text = expanded.as_deref().unwrap_or(text);
    Ok(Outcome::Done {
        text: match options.mode {
            Mode::Format => core::format(text, options.format)?,
            Mode::Minify => core::minify(text, options.format)?,
        },
        notes,
        warning,
    })
}

#[derive(Default)]
pub struct Sql {
    pub options: Options,
    pub dialect_picker: SelectState,
    pub case_picker: SelectState,
    pub indent_picker: SelectState,
    pub commas_picker: SelectState,
    pub input: TextEdit,
    pub outcome: Outcome,
    pub note: Option<String>,
    pub output_note: Option<String>,
    pub copied: Copied,
    jobs: Latest<Outcome>,
}

impl Sql {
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

    /// Takes a query from smart paste. Only SQL Server has `sp_executesql`.
    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            self.options.mode = Mode::Format;
            if text.to_ascii_lowercase().contains("sp_executesql") {
                self.options.format.dialect = Dialect::SqlServer;
                self.options.expand = true;
            }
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
        |s, text| s.sql.set_text(text),
        |s, note| s.sql.note = Some(note.into()),
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.sql.output() {
        ui::copy_text(tx, text.to_owned(), "sql-copy", |s| &mut s.sql.copied);
    }
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.sql.output() {
        let name = match s.sql.options.mode {
            Mode::Format => "formatted.sql",
            Mode::Minify => "minified.sql",
        };
        ui::save_text(tx, name, "sql", text.to_owned(), |s| &mut s.sql.output_note);
    }
}

/// Puts the cursor where the error or the warning is.
pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Outcome::Error(e)
    | Outcome::Done {
        warning: Some(e), ..
    } = &s.sql.outcome
    {
        let at = e.offset;
        s.sql.input.set_selection(at, at);
        tx.focus("sql-input", false);
    }
}
