//! The key generator: RSA, EC and Ed25519 key pairs and random secrets, made on a worker through
//! [`Latest`] and shown in PEM, OpenSSH, JWK, hex or Base64.
//!
//! The key objects wipe themselves when dropped. Private text is written only when it is
//! revealed, copied or saved, held in `Zeroizing<String>`, and dropped when it is hidden. While
//! hidden the page shows fixed dots, so no part of the key reaches the element tree. Nothing is
//! written to disk except by Save.

mod view;

pub use view::page;

use std::path::Path;
use std::time::Duration;

use rune::{FileDialogOptions, Latest, LiveRegion, SecretCopy, Tx, Waker};
use rune_kit::SelectState;
use swiss_core::keys::{self, Format, Generated, KeyError, KeyType, SECRET_FILE_NAME};
use swiss_core::when;
use zeroize::Zeroizing;

use crate::State;
use crate::secrets::{self, ClearAfter};

/// How long a Copy button says Copied.
const COPIED_FOR: f64 = 2.0;

/// The public or private half of what was made. A secret is its private half.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Half {
    Public,
    Private,
}

/// What Generate made, and when.
pub struct Made {
    pub generated: Generated,
    /// Seconds since 1970, from the app's clock.
    pub made_at: i64,
    /// The public key in the shown format; empty for a secret.
    pub public: String,
}

impl Made {
    /// "RSA 3072", "EC P-256", "Ed25519", "256-bit secret".
    pub fn describe(&self) -> String {
        match &self.generated {
            Generated::Pair(pair) => pair.describe(),
            Generated::Secret(bytes) => format!("{}-bit secret", bytes.len() * 8),
        }
    }

    /// "RSA 3072 · made just now", "made 5 minutes ago".
    pub fn caption(&self, now: i64) -> String {
        let age = if now - self.made_at < 60 {
            "just now".to_owned()
        } else {
            when::relative(self.made_at, now)
        };
        format!("{} · made {age}", self.describe())
    }
}

pub struct Keys {
    pub kind: KeyType,
    pub bits: u16,
    /// The format for key pairs, kept while Secret is selected.
    pub pair_format: Format,
    /// The format for secrets, kept while a key pair type is selected.
    pub secret_format: Format,
    pub made: Option<Made>,
    /// The private text while revealed. `None` while hidden.
    revealed: Option<Zeroizing<String>>,
    pub copied: Option<(Half, f64)>,
    /// The last secret copy, kept so tests can follow it.
    pub secret_copy: Option<SecretCopy>,
    pub error: Option<String>,
    /// What the last Save did.
    pub note: Option<String>,
    /// The type and size being made, while Generate runs.
    pub generating: Option<(KeyType, u16)>,
    pub size_picker: SelectState,
    pub format_picker: SelectState,
    jobs: Latest<Result<Generated, KeyError>>,
}

impl Default for Keys {
    fn default() -> Self {
        Keys {
            kind: KeyType::Rsa,
            bits: KeyType::Rsa.default_size(),
            pair_format: Format::Pem,
            secret_format: Format::Hex,
            made: None,
            revealed: None,
            copied: None,
            secret_copy: None,
            error: None,
            note: None,
            generating: None,
            size_picker: SelectState::default(),
            format_picker: SelectState::default(),
            jobs: Latest::default(),
        }
    }
}

impl Keys {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn format(&self) -> Format {
        if self.kind == KeyType::Secret {
            self.secret_format
        } else {
            self.pair_format
        }
    }

    pub fn is_generating(&self) -> bool {
        self.generating.is_some()
    }

    pub fn is_revealed(&self) -> bool {
        self.revealed.is_some()
    }

    /// The private text, while revealed.
    pub fn revealed_text(&self) -> Option<&str> {
        self.revealed.as_deref().map(String::as_str)
    }

    /// Lands a finished key. Returns whether anything changed.
    pub fn poll(&mut self, now: i64, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(result) = self.jobs.take() {
            let message = self.settle(result, now);
            tx.announce(message, LiveRegion::Polite);
            changed = true;
        }
        if self.copied.is_some_and(|(_, until)| clock >= until) {
            self.copied = None;
            changed = true;
        }
        changed
    }

    /// Applies a result, returning what to announce. It never names any private material.
    fn settle(&mut self, result: Result<Generated, KeyError>, now: i64) -> String {
        self.generating = None;
        match result {
            Ok(generated) => {
                self.hide();
                self.copied = None;
                self.error = None;
                self.note = None;
                let mut made = Made {
                    generated,
                    made_at: now,
                    public: String::new(),
                };
                let message = match &made.generated {
                    Generated::Pair(_) => format!("Made an {} key pair.", made.describe()),
                    Generated::Secret(_) => format!("Made a {}.", made.describe()),
                };
                made.public = public_text(&made, self.format());
                self.made = Some(made);
                message
            }
            Err(err) => {
                let message = err.to_string();
                self.error = Some(message.clone());
                message
            }
        }
    }

    /// Starts making a key with the chosen options.
    pub fn generate(&mut self) -> String {
        let (kind, bits) = (self.kind, self.bits);
        self.generating = Some((kind, bits));
        self.error = None;
        self.jobs
            .request((kind, bits), |(kind, bits)| keys::generate(kind, bits));
        format!("Generating {}.", generating_name(kind, bits))
    }

    /// [`Self::generate`] at once rather than on the worker, for scenes and tests.
    pub fn generate_now(&mut self, now: i64) {
        let result = keys::generate(self.kind, self.bits);
        self.settle(result, now);
    }

    /// Clears what is shown: the options changed, so it no longer matches.
    fn clear(&mut self) {
        self.jobs.cancel();
        self.generating = None;
        self.made = None;
        self.revealed = None;
        self.copied = None;
        self.error = None;
        self.note = None;
    }

    pub fn set_kind(&mut self, kind: KeyType) {
        if kind != self.kind {
            self.kind = kind;
            self.bits = kind.default_size();
            self.clear();
        }
    }

    pub fn set_bits(&mut self, bits: u16) {
        if bits != self.bits && self.kind.sizes().contains(&bits) {
            self.bits = bits;
            self.clear();
        }
    }

    /// Shows the same key in another format.
    pub fn set_format(&mut self, format: Format) {
        if !self.kind.formats().contains(&format) {
            return;
        }
        if self.kind == KeyType::Secret {
            self.secret_format = format;
        } else {
            self.pair_format = format;
        }
        if let Some(made) = &mut self.made {
            made.public = public_text(made, format);
        }
        if self.revealed.is_some() {
            self.revealed = self.private_text().ok();
        }
        self.copied = None;
    }

    /// The private key or secret in the shown format.
    pub fn private_text(&self) -> Result<Zeroizing<String>, KeyError> {
        match &self.made {
            Some(Made {
                generated: Generated::Pair(pair),
                ..
            }) => pair.private_text(self.format()),
            Some(Made {
                generated: Generated::Secret(bytes),
                ..
            }) => Ok(keys::secret_text(bytes, self.format())),
            None => Err(KeyError("Nothing has been made yet.".into())),
        }
    }

    pub fn reveal(&mut self) {
        self.revealed = self.private_text().ok();
    }

    /// Hides the private text and wipes it.
    pub fn hide(&mut self) {
        self.revealed = None;
    }

    /// Shows the Generating state without starting a worker, for scenes.
    pub fn show_generating(&mut self, kind: KeyType, bits: u16) {
        self.kind = kind;
        self.bits = bits;
        self.made = None;
        self.generating = Some((kind, bits));
    }

    /// The name Save suggests for a half.
    pub fn file_name(&self, half: Half) -> String {
        match &self.made {
            Some(Made {
                generated: Generated::Pair(pair),
                ..
            }) => pair.file_name(self.format(), half == Half::Private),
            _ => SECRET_FILE_NAME.to_owned(),
        }
    }

    /// The exact text a half's card shows, for Save.
    fn text_of(&self, half: Half) -> Option<Zeroizing<String>> {
        match half {
            Half::Public => self
                .made
                .as_ref()
                .filter(|m| matches!(m.generated, Generated::Pair(_)))
                .map(|m| Zeroizing::new(m.public.clone())),
            Half::Private => self.private_text().ok(),
        }
    }

    /// Writes a half to `path`, returning what to say.
    pub fn save_to(&self, half: Half, path: &Path) -> String {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(text) = self.text_of(half) else {
            return "There is nothing to save.".into();
        };
        match std::fs::write(path, text.as_bytes()) {
            Ok(()) => format!("Saved as {name}."),
            Err(_) => format!("Could not save {name}. Check the folder can be written to."),
        }
    }
}

fn public_text(made: &Made, format: Format) -> String {
    match &made.generated {
        Generated::Pair(pair) => pair.public_text(format).unwrap_or_default(),
        Generated::Secret(_) => String::new(),
    }
}

/// "an RSA 4096 key", "an Ed25519 key", "a 256-bit secret".
fn generating_name(kind: KeyType, bits: u16) -> String {
    match kind {
        KeyType::Rsa => format!("an RSA {bits} key"),
        KeyType::Ec => format!("an EC P-{bits} key"),
        KeyType::Ed25519 => "an Ed25519 key".to_owned(),
        KeyType::Secret => format!("a {bits}-bit secret"),
    }
}

/// The note under the cards, following the "Clear copied secrets" setting.
pub fn clipboard_note(setting: ClearAfter) -> String {
    let time = match setting {
        ClearAfter::TenSeconds => "10 seconds",
        ClearAfter::ThirtySeconds => "30 seconds",
        ClearAfter::TwoMinutes => "2 minutes",
        ClearAfter::Never => {
            return "Copying keeps the key out of clipboard history, but leaves it on the \
                    clipboard until you copy something else. Nothing is written to disk unless \
                    you save."
                .into();
        }
    };
    format!(
        "Copying puts the key on the clipboard for {time}, then clears it. Nothing is written to \
         disk unless you save."
    )
}

// Handlers for the page's controls.

pub fn generate(s: &mut State, tx: &mut Tx) {
    if s.keys.is_generating() {
        return;
    }
    let message = s.keys.generate();
    tx.announce(message, LiveRegion::Polite);
}

pub fn toggle_reveal(s: &mut State, _tx: &mut Tx) {
    if s.keys.is_revealed() {
        s.keys.hide();
    } else {
        s.keys.reveal();
    }
}

fn copy_half(half: Half, s: &mut State, tx: &mut Tx) {
    let until = tx.clock() + COPIED_FOR;
    match half {
        Half::Public => {
            let Some(made) = &s.keys.made else { return };
            tx.copy_then(
                made.public.clone(),
                move |s: &mut State, result, tx: &mut Tx| {
                    if result.is_ok() {
                        s.keys.copied = Some((Half::Public, until));
                        tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
                        tx.announce("Copied", LiveRegion::Polite);
                    }
                },
            );
        }
        Half::Private => {
            let Ok(text) = s.keys.private_text() else {
                return;
            };
            let copy = secrets::copy_secret(tx, text.as_str(), s.clear_secrets_after);
            s.keys.secret_copy = Some(copy);
            s.keys.copied = Some((Half::Private, until));
            tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
            tx.announce(
                format!("Copied. {}", s.clear_secrets_after.sentence()),
                LiveRegion::Polite,
            );
        }
    }
}

pub fn copy_public(s: &mut State, tx: &mut Tx) {
    copy_half(Half::Public, s, tx);
}

pub fn copy_private(s: &mut State, tx: &mut Tx) {
    copy_half(Half::Private, s, tx);
}

fn save_half(half: Half, s: &mut State, tx: &mut Tx) {
    if s.keys.made.is_none() {
        return;
    }
    let options = FileDialogOptions {
        title: match half {
            Half::Public => "Save the public key".into(),
            Half::Private => "Save the private key".into(),
        },
        file_name: Some(s.keys.file_name(half)),
        add_to_recent: false,
        ..Default::default()
    }
    .filter("All files", &["*"]);
    tx.save_file(options, move |s: &mut State, result, tx: &mut Tx| {
        let message = match result {
            Ok(Some(path)) => s.keys.save_to(half, &path),
            Ok(None) => return,
            Err(_) => "The save dialog could not be opened.".into(),
        };
        s.keys.note = Some(message.clone());
        tx.announce(message, LiveRegion::Polite);
    });
}

pub fn save_public(s: &mut State, tx: &mut Tx) {
    save_half(Half::Public, s, tx);
}

pub fn save_private(s: &mut State, tx: &mut Tx) {
    save_half(Half::Private, s, tx);
}

#[cfg(test)]
mod tests;
