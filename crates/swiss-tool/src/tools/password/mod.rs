//! The Password generator: random passwords from the chosen options, shown, copied as secrets,
//! and dropped when the page is left.

#[cfg(test)]
mod tests;
mod view;

pub use view::page;

use rune::{TextEdit, Tx};
use swiss_core::password::{self as core, COUNT, Error, LENGTH, Options};
use zeroize::Zeroizing;

use crate::State;
use crate::secrets::ClearAfter;
use crate::ui::{self, Copied};

pub struct Password {
    pub options: Options,
    pub length_field: TextEdit,
    pub count_field: TextEdit,
    pub passwords: Vec<Zeroizing<String>>,
    pub error: Option<Error>,
    pub copied: Copied,
}

impl Default for Password {
    fn default() -> Self {
        let options = Options::default();
        Password {
            length_field: TextEdit::new(options.length.to_string()),
            count_field: TextEdit::new(options.count.to_string()),
            options,
            passwords: Vec::new(),
            error: None,
            copied: Copied::default(),
        }
    }
}

impl Password {
    /// Makes a new set from the current options.
    pub fn generate(&mut self) {
        self.drop_all();
        match core::generate(&self.options) {
            Ok(made) => self.passwords = made,
            Err(e) => self.error = Some(e),
        }
    }

    /// Forgets the passwords; their memory is wiped as they drop.
    pub fn drop_all(&mut self) {
        self.passwords.clear();
        self.error = None;
        self.copied.clear();
    }

    pub fn set_length(&mut self, length: u32) {
        let length = length.clamp(LENGTH.0, LENGTH.1);
        if !self.length_field.focused || self.length_field.text.parse() != Ok(length) {
            self.length_field.replace_text(length.to_string());
        }
        if self.options.length != length {
            self.options.length = length;
            self.generate();
        }
    }

    pub fn set_count(&mut self, count: u32) {
        let count = count.clamp(COUNT.0, COUNT.1);
        if !self.count_field.focused || self.count_field.text.parse() != Ok(count) {
            self.count_field.replace_text(count.to_string());
        }
        if self.options.count != count {
            self.options.count = count;
            self.generate();
        }
    }

    /// Typing in the length field: an allowed value applies at once; others wait for blur.
    pub fn length_typed(&mut self) {
        if let Ok(n) = self.length_field.text.trim().parse::<u32>()
            && (LENGTH.0..=LENGTH.1).contains(&n)
        {
            self.set_length(n);
        }
    }

    pub fn count_typed(&mut self) {
        if let Ok(n) = self.count_field.text.trim().parse::<u32>()
            && (COUNT.0..=COUNT.1).contains(&n)
        {
            self.set_count(n);
        }
    }

    /// A field that lost focus with a value outside its range is corrected to the nearest one.
    fn correct_fields(&mut self) -> bool {
        let mut changed = false;
        if !self.length_field.focused && self.length_field.text != self.options.length.to_string() {
            let n = nearest(&self.length_field.text, self.options.length);
            self.length_field
                .replace_text(n.clamp(LENGTH.0, LENGTH.1).to_string());
            self.set_length(n);
            changed = true;
        }
        if !self.count_field.focused && self.count_field.text != self.options.count.to_string() {
            let n = nearest(&self.count_field.text, self.options.count);
            self.count_field
                .replace_text(n.clamp(COUNT.0, COUNT.1).to_string());
            self.set_count(n);
            changed = true;
        }
        changed
    }

    pub fn toggle(&mut self, which: fn(&mut Options) -> &mut bool) {
        let flag = which(&mut self.options);
        *flag = !*flag;
        self.generate();
    }

    /// Fixed passwords, so the scene renders the same each time. Not random: scenes only.
    pub fn show_for_scene(&mut self, fixed: &[&str]) {
        self.passwords = fixed
            .iter()
            .map(|p| Zeroizing::new((*p).to_owned()))
            .collect();
        self.error = None;
    }

    pub fn poll(&mut self, clock: f64) -> bool {
        self.copied.poll(clock) | self.correct_fields()
    }
}

/// The whole number typed, saturating, or `fallback` when there are no digits.
fn nearest(text: &str, fallback: u32) -> u32 {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return fallback;
    }
    digits
        .parse::<u64>()
        .map_or(u32::MAX, |n| n.min(u32::MAX as u64) as u32)
}

/// The note under the list, saying when copied passwords leave the clipboard.
pub fn clipboard_note(setting: ClearAfter) -> String {
    let time = match setting {
        ClearAfter::TenSeconds => "10 seconds",
        ClearAfter::ThirtySeconds => "30 seconds",
        ClearAfter::TwoMinutes => "2 minutes",
        ClearAfter::Never => {
            return "Copying keeps passwords out of clipboard history, but leaves them on the \
                    clipboard until you copy something else. Passwords are never saved."
                .into();
        }
    };
    format!(
        "Copying puts the password on the clipboard for {time}, then clears it. Passwords are \
         never saved."
    )
}

fn copied(s: &mut State) -> &mut Copied {
    &mut s.password.copied
}

pub fn copy_one(i: usize) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |s: &mut State, tx: &mut Tx| {
        let Some(p) = s.password.passwords.get(i) else {
            return;
        };
        let text = p.as_str().to_owned();
        ui::copy_secret_text(s, tx, text, &view::copy_key(i), copied);
    }
}

pub fn copy_all(s: &mut State, tx: &mut Tx) {
    if s.password.passwords.is_empty() {
        return;
    }
    let all = s
        .password
        .passwords
        .iter()
        .map(|p| p.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    ui::copy_secret_text(s, tx, all, "password-copy-all", copied);
}
