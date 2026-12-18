//! Date and timestamp: Unix time, ISO 8601 and readable dates in any time zone.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{TextEdit, Tx};
use rune_kit::ComboboxState;
use swiss_core::timestamp::{self as core, Read, Unit};

use crate::State;
use crate::clock::REFRESH;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Outcome {
    #[default]
    Empty,
    Read(Read),
    Error(String),
}

pub struct Timestamp {
    pub input: TextEdit,
    pub unit: Unit,
    pub zone: String,
    pub zone_picker: ComboboxState,
    pub outcome: Outcome,
    pub note: Option<String>,
    pub copied: Copied,
    refresh_at: Option<f64>,
}

impl Default for Timestamp {
    fn default() -> Self {
        Timestamp {
            input: TextEdit::new(""),
            unit: Unit::Auto,
            zone: core::system_zone(),
            zone_picker: ComboboxState::default(),
            outcome: Outcome::Empty,
            note: None,
            copied: Copied::default(),
            refresh_at: None,
        }
    }
}

impl Timestamp {
    pub fn recompute(&mut self) {
        self.outcome = if self.input.text.trim().is_empty() {
            Outcome::Empty
        } else {
            match core::read(&self.input.text, self.unit, &self.zone) {
                Ok(read) => Outcome::Read(read),
                Err(e) => Outcome::Error(e),
            }
        };
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    pub fn set_unit(&mut self, unit: Unit) {
        self.unit = unit;
        self.recompute();
    }

    pub fn set_zone(&mut self, zone: &str) {
        self.zone = zone.to_owned();
        self.recompute();
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            self.set_text(text.trim());
        }
    }

    /// Ends Copied, and redraws every [`REFRESH`] while a relative time is shown.
    pub fn poll(&mut self, showing: bool, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.copied.poll(clock);
        if showing && matches!(self.outcome, Outcome::Read(_)) {
            match self.refresh_at {
                Some(at) if clock < at => {}
                due => {
                    changed |= due.is_some();
                    self.refresh_at = Some(clock + REFRESH.as_secs_f64());
                    tx.wake_after(REFRESH);
                }
            }
        } else {
            self.refresh_at = None;
        }
        changed
    }
}

pub fn now(s: &mut State) {
    let now = s.clock.now();
    s.timestamp.set_text(&now.to_string());
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.timestamp.set_text(text.trim()),
        |s, note| s.timestamp.note = Some(note.into()),
    );
}

pub fn copy_value(_: &mut State, tx: &mut Tx, key: &str, value: String) {
    ui::copy_text(tx, value, key, |s| &mut s.timestamp.copied);
}
