//! JSON ↔ YAML: converts either way, keeping key order and explaining what cannot cross.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{Latest, TextEdit, Tx, Waker};
use swiss_core::json::{self, Error};
use swiss_core::paste::Target;
use swiss_core::yaml;

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

/// Input longer than this is converted on a worker.
const ON_WORKER: usize = 1 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    JsonToYaml,
    YamlToJson,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Empty,
    Working,
    Done {
        text: String,
        notes: Vec<String>,
    },
    Error(Error),
}

/// Converts `text`. Pure, for the worker.
pub fn compute(text: &str, direction: Direction) -> Outcome {
    if text.trim().is_empty() {
        return Outcome::Empty;
    }
    match direction {
        Direction::JsonToYaml => match json::parse(text) {
            Ok(parsed) => Outcome::Done {
                text: yaml::from_json(&parsed.root),
                notes: Vec::new(),
            },
            Err(e) => Outcome::Error(e),
        },
        Direction::YamlToJson => match yaml::to_json(text) {
            Ok(c) => Outcome::Done {
                text: yaml::write_json(&c.value),
                notes: c.notes,
            },
            Err(e) => Outcome::Error(e),
        },
    }
}

#[derive(Default)]
pub struct JsonYaml {
    pub direction: Direction,
    pub input: TextEdit,
    pub outcome: Outcome,
    pub note: Option<String>,
    pub output_note: Option<String>,
    pub copied: Copied,
    jobs: Latest<Outcome>,
}

impl JsonYaml {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn recompute(&mut self) {
        self.output_note = None;
        let direction = self.direction;
        if self.input.text.len() > ON_WORKER {
            self.outcome = Outcome::Working;
            self.jobs.request(self.input.text.clone(), move |text| {
                compute(&text, direction)
            });
        } else {
            self.jobs.cancel();
            self.outcome = compute(&self.input.text, direction);
        }
    }

    pub fn set_direction(&mut self, direction: Direction) {
        self.direction = direction;
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    /// Moves the output into the input and turns the direction around.
    pub fn swap(&mut self) {
        let output = self.output().map(str::to_owned);
        self.direction = match self.direction {
            Direction::JsonToYaml => Direction::YamlToJson,
            Direction::YamlToJson => Direction::JsonToYaml,
        };
        match output {
            Some(text) => self.set_text(&text),
            None => self.recompute(),
        }
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, target } = handoff {
            self.direction = match target {
                Target::YamlToJson => Direction::YamlToJson,
                _ => Direction::JsonToYaml,
            };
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
        |s, text| s.json_yaml.set_text(text),
        |s, note| s.json_yaml.note = Some(note.into()),
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.json_yaml.output() {
        ui::copy_text(tx, text.to_owned(), "json-yaml-copy", |s| {
            &mut s.json_yaml.copied
        });
    }
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.json_yaml.output() {
        let (name, ext) = match s.json_yaml.direction {
            Direction::JsonToYaml => ("converted.yaml", "yaml"),
            Direction::YamlToJson => ("converted.json", "json"),
        };
        ui::save_text(tx, name, ext, text.to_owned(), |s| {
            &mut s.json_yaml.output_note
        });
    }
}

/// Puts the cursor where the error is.
pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Outcome::Error(e) = &s.json_yaml.outcome {
        let at = e.offset;
        s.json_yaml.input.set_selection(at, at);
        tx.focus("json-yaml-input", false);
    }
}
