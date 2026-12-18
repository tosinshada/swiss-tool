//! The HTML entities tool: encoding text for HTML and decoding character references.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{TextEdit, Tx};
use swiss_core::html::{self as core, Decoded};

use crate::State;
use crate::handoff::Handoff;
use crate::ui::{self, Copied};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Encode,
    Decode,
}

pub struct Html {
    pub direction: Direction,
    pub non_ascii: bool,
    pub input: TextEdit,
    pub output: String,
    /// What decoding found, for the status line.
    pub decoded: Option<Decoded>,
    pub note: Option<String>,
    pub output_note: Option<String>,
    pub copied: Copied,
}

impl Default for Html {
    fn default() -> Self {
        Html {
            direction: Direction::Encode,
            non_ascii: false,
            input: TextEdit::new(""),
            output: String::new(),
            decoded: None,
            note: None,
            output_note: None,
            copied: Copied::default(),
        }
    }
}

impl Html {
    pub fn recompute(&mut self) {
        let text = self.input.text.as_str();
        self.output_note = None;
        match self.direction {
            Direction::Encode => {
                self.output = core::encode(text, self.non_ascii);
                self.decoded = None;
            }
            Direction::Decode => {
                let mut d = core::decode(text);
                self.output = std::mem::take(&mut d.text);
                self.decoded = Some(d);
            }
        }
    }

    pub fn set_direction(&mut self, direction: Direction) {
        self.direction = direction;
        self.recompute();
    }

    pub fn set_non_ascii(&mut self, on: bool) {
        self.non_ascii = on;
        self.recompute();
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    /// Takes text from smart paste: it has entities, so Decode.
    pub fn receive(&mut self, handoff: Handoff) {
        if let Handoff::Text { text, .. } = handoff {
            self.direction = Direction::Decode;
            self.set_text(&text);
        }
    }

    /// The status line under the output.
    pub fn status(&self) -> String {
        if self.input.text.is_empty() {
            return String::new();
        }
        let Some(d) = &self.decoded else {
            return ui::characters(&self.output);
        };
        let mut line = match d.decoded {
            1 => "1 reference decoded".to_owned(),
            n => format!("{} references decoded", ui::thousands(n as u64)),
        };
        if let Some(first) = &d.first_left {
            let left = match d.left {
                1 => "1 left as it is".to_owned(),
                n => format!("{} left as they are", ui::thousands(n as u64)),
            };
            line.push_str(&format!(" · {left}: {first}"));
        }
        line
    }

    pub fn poll(&mut self, clock: f64) -> bool {
        self.copied.poll(clock)
    }
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.html.set_text(text),
        |s, note| s.html.note = Some(note.into()),
    );
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if !s.html.output.is_empty() {
        ui::copy_text(tx, s.html.output.clone(), "html-copy", |s| {
            &mut s.html.copied
        });
    }
}

pub fn save(s: &mut State, tx: &mut Tx) {
    if s.html.output.is_empty() {
        return;
    }
    let (name, ext) = match s.html.direction {
        Direction::Encode => ("encoded.html", "html"),
        Direction::Decode => ("decoded.txt", "txt"),
    };
    ui::save_text(tx, name, ext, s.html.output.clone(), |s| {
        &mut s.html.output_note
    });
}
