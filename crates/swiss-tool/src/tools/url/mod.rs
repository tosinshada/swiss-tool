//! The URL tool: percent-encoding and decoding, and a URL's parts.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{TextEdit, Tx};
use swiss_core::url::{self as core, DecodeError, Parts, PartsError};

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Encode,
    Decode,
    Parts,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Empty,
    Text(String),
    DecodeError(DecodeError),
    Parts(Box<Parts>),
    PartsError(PartsError),
}

pub struct Url {
    pub mode: Mode,
    pub form: bool,
    pub input: TextEdit,
    pub output: Output,
    pub password_shown: bool,
    pub note: Option<String>,
    pub copied: Copied,
}

impl Default for Url {
    fn default() -> Self {
        Url {
            mode: Mode::Encode,
            form: false,
            input: TextEdit::new(""),
            output: Output::Empty,
            password_shown: false,
            note: None,
            copied: Copied::default(),
        }
    }
}

impl Url {
    pub fn recompute(&mut self) {
        let text = self.input.text.as_str();
        self.output = if text.is_empty() {
            Output::Empty
        } else {
            match self.mode {
                Mode::Encode => Output::Text(core::encode(text, self.form)),
                Mode::Decode => match core::decode(text, self.form) {
                    Ok(decoded) => Output::Text(decoded),
                    Err(e) => Output::DecodeError(e),
                },
                Mode::Parts => match core::parts(text) {
                    Ok(parts) => Output::Parts(Box::new(parts)),
                    Err(e) => Output::PartsError(e),
                },
            }
        };
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.recompute();
    }

    pub fn set_form(&mut self, form: bool) {
        self.form = form;
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.password_shown = false;
        self.recompute();
    }

    pub fn clear(&mut self) {
        self.set_text("");
    }

    /// Takes text from smart paste: a full URL opens in Parts, percent-encoded text in Decode.
    pub fn receive(&mut self, handoff: Handoff) {
        let Handoff::Text { text, .. } = handoff else {
            return;
        };
        self.mode = if core::parts(&text).is_ok() {
            Mode::Parts
        } else {
            Mode::Decode
        };
        self.set_text(&text);
    }

    /// The text a Copy button copies.
    pub fn output_text(&self) -> Option<&str> {
        match &self.output {
            Output::Text(t) => Some(t),
            _ => None,
        }
    }

    /// Ends the Copied state on time. Returns whether anything changed.
    pub fn poll(&mut self, clock: f64) -> bool {
        self.copied.poll(clock)
    }
}

fn copied(s: &mut State) -> &mut Copied {
    &mut s.url.copied
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.url.set_text(text),
        |s, note| s.url.note = Some(note.into()),
    );
}

pub fn copy_output(s: &mut State, tx: &mut Tx) {
    if let Some(text) = s.url.output_text() {
        ui::copy_text(tx, text.to_owned(), "url-copy", copied);
    }
}

/// Copies one part or parameter value; `key` is its Copy button's key.
pub fn copy_value(s: &mut State, tx: &mut Tx, key: &str, value: String) {
    let _ = s;
    ui::copy_text(tx, value, key, copied);
}

/// Copies the password with the expiring copy for secrets.
pub fn copy_password(s: &mut State, tx: &mut Tx) {
    let Output::Parts(parts) = &s.url.output else {
        return;
    };
    let Some(password) = parts.password.clone() else {
        return;
    };
    ui::copy_secret_text(s, tx, password, "url-part-password-copy", copied);
}
