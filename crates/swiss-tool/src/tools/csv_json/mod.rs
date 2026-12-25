//! CSV ↔ JSON: converts in both directions, and shows the rows as a table.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use std::path::PathBuf;

use rune::{Latest, Tx, Waker};
use rune_kit::{SelectState, TableState};
use swiss_core::csv::{self as core, Converted, FromJson, Separator, ToJson};
use swiss_core::json::Error;

use super::pane::{self, Pane, Read, Slot};
use crate::State;
use crate::handoff::{Handoff, Target};
use crate::ui::{self, Copied};

/// Input longer than this is converted on a worker.
const ON_WORKER: usize = 1 << 20;
/// The table shows this many columns.
pub const COLUMNS: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    CsvToJson,
    JsonToCsv,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Text,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub direction: Direction,
    /// How CSV is read; `None` finds the separator.
    pub read: Option<Separator>,
    pub header: bool,
    pub types: bool,
    /// How CSV is written.
    pub write: FromJson,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            direction: Direction::default(),
            read: None,
            header: true,
            types: true,
            write: FromJson::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        converted: Converted,
        /// What separates the CSV, on either side.
        separator: Separator,
    },
    Error(Error),
}

/// Converts `text` with `options`. Pure, for the worker.
pub fn compute(text: &str, options: Options) -> Outcome {
    if text.trim().is_empty() {
        return Outcome::Empty;
    }
    let (result, separator) = match options.direction {
        Direction::CsvToJson => {
            let separator = options.read.unwrap_or_else(|| core::detect(text).separator);
            let to = ToJson {
                separator,
                header: options.header,
                types: options.types,
            };
            (core::to_json(text, to), separator)
        }
        Direction::JsonToCsv => (
            core::from_json(text, options.write),
            options.write.separator,
        ),
    };
    match result {
        Ok(converted) => Outcome::Done {
            converted,
            separator,
        },
        Err(e) => Outcome::Error(e),
    }
}

pub struct CsvJson {
    pub options: Options,
    pub input: Pane,
    pub view: View,
    pub outcome: Outcome,
    pub table: TableState,
    pub separator_picker: SelectState,
    pub quotes_picker: SelectState,
    pub endings_picker: SelectState,
    pub output_note: Option<String>,
    pub drop_hover: bool,
    pub copied: Copied,
    jobs: Latest<Outcome>,
}

impl Default for CsvJson {
    fn default() -> Self {
        CsvJson {
            options: Options::default(),
            input: Pane::default(),
            view: View::default(),
            outcome: Outcome::default(),
            table: new_table(),
            separator_picker: SelectState::default(),
            quotes_picker: SelectState::default(),
            endings_picker: SelectState::default(),
            output_note: None,
            drop_hover: false,
            copied: Copied::default(),
            jobs: Latest::default(),
        }
    }
}

fn new_table() -> TableState {
    TableState::new().key("csv-json-table")
}

impl CsvJson {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker.clone());
        self.input.set_waker(waker);
    }

    pub fn recompute(&mut self) {
        self.output_note = None;
        let options = self.options;
        let text = &self.input.edit.text;
        if text.len() > ON_WORKER {
            self.jobs
                .request(text.clone(), move |text| compute(&text, options));
            self.outcome = Outcome::Working;
            self.table.reset_selection();
        } else {
            self.jobs.cancel();
            let outcome = compute(text, options);
            self.show(outcome);
        }
    }

    fn show(&mut self, outcome: Outcome) {
        // Widths the user dragged stay while the columns do.
        let names = |o: &Outcome| match o {
            Outcome::Done { converted, .. } => converted.rows.names.clone(),
            _ => Vec::new(),
        };
        if names(&self.outcome) == names(&outcome) {
            self.table.reset_selection();
        } else {
            self.table = new_table();
        }
        self.outcome = outcome;
    }

    pub fn set_options(&mut self, change: impl FnOnce(&mut Options)) {
        change(&mut self.options);
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.set_text(text);
        self.recompute();
    }

    /// Moves the output into the input and switches the direction.
    pub fn swap(&mut self) {
        let output = self.converted().map(|c| c.text.clone());
        self.options.direction = match self.options.direction {
            Direction::CsvToJson => Direction::JsonToCsv,
            Direction::JsonToCsv => Direction::CsvToJson,
        };
        match output {
            Some(text) => self.set_text(&text),
            None => self.recompute(),
        }
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, target } = handoff {
            if target == Target::JsonToCsvTable {
                self.options.direction = Direction::JsonToCsv;
                self.view = View::Table;
            } else {
                self.options.direction = Direction::CsvToJson;
            }
            self.set_text(&text);
        }
    }

    pub fn converted(&self) -> Option<&Converted> {
        match &self.outcome {
            Outcome::Done { converted, .. } => Some(converted),
            _ => None,
        }
    }

    /// The table row that Ctrl+C copies.
    pub fn selected_row(&self) -> Option<usize> {
        let row = self.table.cursor()?.parse().ok()?;
        self.table.is_selected(self.table.cursor()?).then_some(row)
    }

    /// Takes dropped files: the first one.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        self.drop_hover = false;
        if let Some(first) = paths.first() {
            self.input.load_path(first, SLOT.can);
        }
    }

    pub fn poll(&mut self, clock: f64) -> bool {
        let mut changed = self.copied.poll(clock);
        match self.input.poll() {
            Read::Loaded => {
                self.recompute();
                changed = true;
            }
            Read::Failed => changed = true,
            Read::Nothing => {}
        }
        if let Some(outcome) = self.jobs.take() {
            self.show(outcome);
            changed = true;
        }
        changed
    }
}

const SLOT: Slot = Slot {
    pane: |s| &mut s.csv_json.input,
    changed: |s| s.csv_json.recompute(),
    can: "converted",
    title: "Choose a CSV or JSON file",
};

pub fn paste(_: &mut State, tx: &mut Tx) {
    pane::paste(SLOT, tx);
}

pub fn choose_file(_: &mut State, tx: &mut Tx) {
    pane::choose_file(SLOT, tx);
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Some(c) = s.csv_json.converted() {
        ui::copy_text(tx, c.text.clone(), "csv-json-copy", |s| {
            &mut s.csv_json.copied
        });
    }
}

/// Copies the selected row as the text output writes it. False when no row is selected.
pub fn copy_row(s: &mut State, tx: &mut Tx) -> bool {
    let c = &s.csv_json;
    let (Some(row), Some(converted)) = (c.selected_row(), c.converted()) else {
        return false;
    };
    let text = converted.rows.output(row, &converted.text).to_owned();
    ui::copy_text(tx, text, "csv-json-row", |s| &mut s.csv_json.copied);
    true
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if let Some(c) = s.csv_json.converted() {
        let (name, extension) = match s.csv_json.options.direction {
            Direction::CsvToJson => ("converted.json", "json"),
            Direction::JsonToCsv => ("converted.csv", "csv"),
        };
        ui::save_text(tx, name, extension, c.text.clone(), |s| {
            &mut s.csv_json.output_note
        });
    }
}

/// Puts the cursor where the error is.
pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Outcome::Error(e) = &s.csv_json.outcome {
        let at = e.offset;
        s.csv_json.input.edit.set_selection(at, at);
        tx.focus("csv-json-input", false);
    }
}
