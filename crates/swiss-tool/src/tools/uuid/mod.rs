//! UUID: makes UUID v4, UUID v7 and ULID identifiers, and inspects any UUID or ULID.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{TextEdit, Tx};
use swiss_core::id::{self as core, COUNT, Inspected, Kind};

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Generate,
    Inspect,
}

pub struct Uuid {
    pub mode: Mode,
    pub kind: Kind,
    pub count: u32,
    pub count_field: TextEdit,
    pub upper: bool,
    pub hyphens: bool,
    pub ids: Vec<String>,
    pub error: Option<String>,
    pub input: TextEdit,
    pub inspected: Option<Result<Inspected, String>>,
    pub note: Option<String>,
    pub copied: Copied,
}

impl Default for Uuid {
    fn default() -> Self {
        Uuid {
            mode: Mode::Generate,
            kind: Kind::V4,
            count: 1,
            count_field: TextEdit::new("1"),
            upper: false,
            hyphens: true,
            ids: Vec::new(),
            error: None,
            input: TextEdit::new(""),
            inspected: None,
            note: None,
            copied: Copied::default(),
        }
    }
}

impl Uuid {
    pub fn generate(&mut self, now_ms: u64) {
        self.note = None;
        match core::generate(self.kind, self.count as usize, now_ms) {
            Ok(ids) => {
                let hyphens = self.hyphens || !self.kind.is_uuid();
                self.ids = ids
                    .iter()
                    .map(|b| core::format(b, self.kind, self.upper, hyphens))
                    .collect();
                self.error = None;
            }
            Err(_) => {
                self.ids.clear();
                self.error = Some("Windows could not supply random numbers. Try again.".into());
            }
        }
    }

    /// A batch from fixed "random" bytes, so scenes look the same on every render.
    pub fn show_for_scene(&mut self, now_ms: u64) {
        let mut next: u8 = 0x5A;
        let ids = core::generate_with(self.kind, self.count as usize, now_ms, |b| {
            for byte in b {
                next = next.wrapping_mul(37).wrapping_add(11);
                *byte = next;
            }
        });
        let hyphens = self.hyphens || !self.kind.is_uuid();
        self.ids = ids
            .iter()
            .map(|b| core::format(b, self.kind, self.upper, hyphens))
            .collect();
    }

    pub fn inspect(&mut self) {
        let text = self.input.text.trim();
        self.inspected = (!text.is_empty()).then(|| core::inspect(text));
    }

    pub fn set_input(&mut self, text: &str) {
        self.input.replace_text(text);
        self.inspect();
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            self.mode = Mode::Inspect;
            self.set_input(text.trim());
        }
    }

    /// Corrects How many to the nearest allowed value once its field loses focus.
    fn correct_count(&mut self, now_ms: u64) -> bool {
        if self.count_field.focused || self.count_field.text == self.count.to_string() {
            return false;
        }
        let n = self
            .count_field
            .text
            .trim()
            .parse::<u64>()
            .map_or(self.count, |n| {
                n.clamp(COUNT.0 as u64, COUNT.1 as u64) as u32
            });
        self.count_field.replace_text(n.to_string());
        if n != self.count {
            self.count = n;
            self.generate(now_ms);
        }
        true
    }

    pub fn poll(&mut self, clock: f64, now_ms: u64) -> bool {
        self.copied.poll(clock) | self.correct_count(now_ms)
    }
}

/// Makes a new batch with the current options.
pub fn regenerate(s: &mut State) {
    let now = s.clock.now_ms();
    s.uuid.generate(now);
}

pub fn set_kind(s: &mut State, kind: Kind) {
    s.uuid.kind = kind;
    s.uuid.upper = kind == Kind::Ulid;
    regenerate(s);
}

pub fn count_typed(s: &mut State) {
    if let Ok(n) = s.uuid.count_field.text.trim().parse::<u32>()
        && (COUNT.0..=COUNT.1).contains(&n)
        && n != s.uuid.count
    {
        s.uuid.count = n;
        regenerate(s);
    }
}

pub fn copy_all(s: &mut State, tx: &mut Tx) {
    if !s.uuid.ids.is_empty() {
        let text = s.uuid.ids.join("\n");
        ui::copy_text(tx, text, "uuid-copy-all", |s| &mut s.uuid.copied);
    }
}

pub fn copy_value(_: &mut State, tx: &mut Tx, key: &str, value: String) {
    ui::copy_text(tx, value, key, |s| &mut s.uuid.copied);
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if !s.uuid.ids.is_empty() {
        let mut text = s.uuid.ids.join("\n");
        text.push('\n');
        let name = if s.uuid.kind == Kind::Ulid {
            "ulids.txt"
        } else {
            "uuids.txt"
        };
        ui::save_text(tx, name, "txt", text, |s| &mut s.uuid.note);
    }
}
