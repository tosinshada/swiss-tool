//! Number base: four linked fields, binary, octal, decimal and hexadecimal.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{TextEdit, Tx};
use swiss_core::number_base::{self as core, Base};

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

pub struct NumberBase {
    /// Binary, octal, decimal and hexadecimal, in [`Base::ALL`] order.
    pub fields: [TextEdit; 4],
    pub value: Option<u128>,
    /// The field with an error, and the error.
    pub error: Option<(Base, String)>,
    pub group: bool,
    pub upper: bool,
    pub copied: Copied,
}

impl Default for NumberBase {
    fn default() -> Self {
        NumberBase {
            fields: std::array::from_fn(|_| TextEdit::new("")),
            value: None,
            error: None,
            group: false,
            upper: true,
            copied: Copied::default(),
        }
    }
}

pub fn index(base: Base) -> usize {
    Base::ALL.iter().position(|&b| b == base).unwrap_or(0)
}

impl NumberBase {
    pub fn field(&self, base: Base) -> &str {
        &self.fields[index(base)].text
    }

    /// Reads the field the user typed in and rewrites the other three.
    pub fn typed(&mut self, base: Base) {
        let text = self.fields[index(base)].text.clone();
        self.error = None;
        if text.trim().is_empty() {
            self.value = None;
            for f in &mut self.fields {
                if !f.text.is_empty() {
                    f.replace_text("");
                }
            }
            return;
        }
        match core::parse(&text, base) {
            Ok(value) => {
                self.value = value;
                self.write_others(Some(base));
            }
            Err(e) => {
                self.value = None;
                self.error = Some((base, e));
                for (i, f) in self.fields.iter_mut().enumerate() {
                    if i != index(base) && !f.text.is_empty() {
                        f.replace_text("");
                    }
                }
            }
        }
    }

    /// Writes the value into every field but `except` (all of them when `None`).
    fn write_others(&mut self, except: Option<Base>) {
        for base in Base::ALL {
            if Some(base) == except {
                continue;
            }
            let text = self
                .value
                .map(|v| core::format(v, base, self.group, self.upper))
                .unwrap_or_default();
            let field = &mut self.fields[index(base)];
            if field.text != text {
                field.replace_text(&text);
            }
        }
    }

    pub fn set_text(&mut self, base: Base, text: &str) {
        self.fields[index(base)].replace_text(text);
        self.typed(base);
    }

    pub fn toggle_group(&mut self) {
        self.group = !self.group;
        if self.error.is_none() {
            self.write_others(None);
        }
    }

    pub fn toggle_upper(&mut self) {
        self.upper = !self.upper;
        if self.error.is_none() {
            self.write_others(None);
        }
    }

    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            let text = text.trim();
            self.set_text(core::guess(text), text);
        }
    }

    pub fn poll(&mut self, clock: f64) -> bool {
        self.copied.poll(clock)
    }
}

pub fn copy(s: &mut State, tx: &mut Tx, base: Base) {
    let text = s.number_base.field(base).to_owned();
    if !text.is_empty() {
        let key = format!("number-base-{}-copy", base.label().to_ascii_lowercase());
        ui::copy_text(tx, text, key, |s| &mut s.number_base.copied);
    }
}
