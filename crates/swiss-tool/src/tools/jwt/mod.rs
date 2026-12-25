//! The JWT tool: decode a token, show its claims with readable times and check its signature, or
//! create and sign one.
//!
//! Everything is worked out as the person types; tokens and keys are small. The token, secret and
//! public key are held in memory only, for as long as the app is open.

pub mod create;
mod create_view;
mod view;

pub use view::page;

use std::time::Duration;

use rune::rune_json::Value;
use rune::{ClipboardContent, LiveRegion, TextEdit, Tx, Waker};
use swiss_core::jwt::{
    self, Algorithm, KeyInput, KeyKind, Outcome, ParseError, SecretEncoding, Token,
};

use self::create::Create;
use crate::State;
use crate::clock::REFRESH;
use crate::ui::json_lines;

/// How long a Copy button says Copied.
const COPIED_FOR: f64 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Decode,
    Create,
}

/// Which Copy button last copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    Token,
    Header,
    Payload,
}

pub struct Jwt {
    pub mode: Mode,
    pub create: Create,
    pub input: TextEdit,
    /// The decoded token, or why the input is not one.
    pub decoded: Result<Token, ParseError>,
    /// Secret or Public key.
    pub key_kind: KeyKind,
    /// The person picked Secret or Public key; until then it follows the token's `alg`.
    pub key_kind_chosen: bool,
    /// Hidden until Show.
    pub secret: TextEdit,
    pub encoding: SecretEncoding,
    pub public: TextEdit,
    /// The signature result for the current token and key.
    pub outcome: Outcome,
    /// The "Verification key" dialog is open.
    pub dialog_open: bool,
    /// Which Copy says Copied, until when (window clock seconds).
    pub copied: Option<(Copied, f64)>,
    /// A short note under the token: nothing to paste.
    pub note: Option<String>,
    /// When (window clock seconds) relative times next refresh.
    refresh_at: Option<f64>,
}

impl Default for Jwt {
    fn default() -> Self {
        let mut secret = TextEdit::default();
        secret.set_secure(true);
        Jwt {
            mode: Mode::Decode,
            create: Create::default(),
            input: TextEdit::default(),
            decoded: Err(ParseError::Empty),
            key_kind: KeyKind::Secret,
            key_kind_chosen: false,
            secret,
            encoding: SecretEncoding::Text,
            public: TextEdit::default(),
            outcome: Outcome::NotChecked { problem: None },
            dialog_open: false,
            copied: None,
            note: None,
            refresh_at: None,
        }
    }
}

impl Jwt {
    pub fn setup(&mut self, waker: Waker) {
        self.create.set_waker(waker);
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.create.hide();
    }

    /// Decodes the input again and checks the signature. Called after every edit.
    pub fn recompute(&mut self) {
        self.copied = None;
        self.decoded = jwt::parse(&self.input.text);
        if !self.key_kind_chosen
            && let Ok(token) = &self.decoded
            && let Ok(alg) = Algorithm::from_alg(token.alg())
            && let Some(kind) = alg.key_kind()
        {
            self.key_kind = kind;
        }
        self.recheck();
    }

    /// Checks the signature again after the key changes.
    pub fn recheck(&mut self) {
        self.outcome = match &self.decoded {
            Ok(token) => jwt::check(token, self.key_input()),
            Err(_) => Outcome::NotChecked { problem: None },
        };
    }

    /// What the dialog currently holds, for the chosen kind.
    pub fn key_input(&self) -> KeyInput<'_> {
        match self.key_kind {
            KeyKind::Secret => KeyInput::Secret {
                text: &self.secret.text,
                encoding: self.encoding,
            },
            KeyKind::PublicKey => KeyInput::Public(&self.public.text),
        }
    }

    /// Whether a key has been entered for the chosen kind: Add key becomes Change key.
    pub fn has_key(&self) -> bool {
        let text = match self.key_kind {
            KeyKind::Secret => &self.secret.text,
            KeyKind::PublicKey => &self.public.text,
        };
        !text.trim().is_empty()
    }

    /// What the key text is wrong with, for the dialog.
    pub fn key_problem(&self) -> Option<String> {
        if let Outcome::NotChecked { problem } = &self.outcome {
            return problem.clone();
        }
        if self.decoded.is_err() && self.has_key() {
            // No token to check against: still say when the key text can't be read.
            if let KeyInput::Secret { text, encoding } = self.key_input() {
                return jwt::secret_bytes(text, encoding).err();
            }
            return jwt::read_public(&self.public.text)
                .err()
                .map(|e| e.to_string());
        }
        None
    }

    pub fn set_text(&mut self, text: &str) {
        self.input.replace_text(text);
        self.note = None;
        self.recompute();
    }

    /// Takes a token or a public key handed over by smart paste.
    pub fn receive(&mut self, handoff: crate::handoff::Handoff) {
        let crate::handoff::Handoff::Text { text, .. } = handoff else {
            return;
        };
        self.set_mode(Mode::Decode);
        if swiss_core::jwt::parse(&text).is_ok() || !looks_like_key(&text) {
            self.set_text(&text);
        } else {
            // A public key: keep it for checking signatures, and open the key dialog on it.
            self.public.replace_text(text);
            self.set_key_kind(KeyKind::PublicKey);
            self.dialog_open = true;
            self.recheck();
        }
    }

    /// Empties the token. The key stays, so the next token can be checked with it.
    pub fn clear(&mut self) {
        self.input.replace_text("");
        self.note = None;
        self.refresh_at = None;
        self.recompute();
    }

    pub fn set_key_kind(&mut self, kind: KeyKind) {
        self.key_kind = kind;
        self.key_kind_chosen = true;
        self.recheck();
    }

    pub fn set_encoding(&mut self, encoding: SecretEncoding) {
        self.encoding = encoding;
        self.recheck();
    }

    /// Whether the mode shows a time claim, so its notes go stale.
    pub fn has_time_claims(&self) -> bool {
        match self.mode {
            Mode::Decode => matches!(&self.decoded, Ok(t) if has_time_claims(&t.payload)),
            Mode::Create => self.create.has_time_claims(),
        }
    }

    /// Ends Copied, and redraws every [`REFRESH`] while relative times are shown. Returns whether
    /// anything changed.
    pub fn poll(&mut self, showing: bool, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = self.create.poll(clock);
        if self.copied.is_some_and(|(_, until)| clock >= until) {
            self.copied = None;
            changed = true;
        }
        if showing && self.has_time_claims() {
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

    /// The header or payload as the card shows it, for Copy.
    pub fn json_text(&self, which: Copied) -> Option<String> {
        let token = self.decoded.as_ref().ok()?;
        let value = match which {
            Copied::Header => &token.header,
            Copied::Payload => &token.payload,
            Copied::Token => return Some(self.input.text.clone()),
        };
        let lines: Vec<String> = json_lines(value).into_iter().map(|l| l.text).collect();
        Some(lines.join("\n"))
    }
}

/// Whether the claims have a time.
fn has_time_claims(payload: &Value) -> bool {
    ["iat", "nbf", "exp"]
        .iter()
        .any(|c| payload.get(c).is_some())
}

// Handlers for the page's controls.

/// Whether pasted text is a public key (PEM or JWK) rather than a token.
fn looks_like_key(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with("-----BEGIN") || text.starts_with('{')
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut State, content: &ClipboardContent, tx: &mut Tx| {
        let text = content.text();
        if text.trim().is_empty() {
            s.jwt.note = Some("There is no text on the clipboard to paste.".into());
            tx.announce(
                "There is no text on the clipboard to paste.",
                LiveRegion::Polite,
            );
        } else {
            s.jwt.set_text(text);
        }
    });
}

pub fn copy(which: Copied) -> impl Fn(&mut State, &mut Tx) + Clone {
    move |s: &mut State, tx: &mut Tx| {
        let Some(text) = s.jwt.json_text(which) else {
            return;
        };
        tx.copy_then(text, move |s: &mut State, result, tx: &mut Tx| {
            if result.is_ok() {
                s.jwt.copied = Some((which, tx.clock() + COPIED_FOR));
                tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
                tx.announce("Copied", LiveRegion::Polite);
            }
        });
    }
}

pub fn open_dialog(s: &mut State, _: &mut Tx) {
    s.jwt.dialog_open = true;
}

pub fn close_dialog(s: &mut State, tx: &mut Tx) {
    s.jwt.dialog_open = false;
    tx.announce(
        format!("{}. {}", s.jwt.outcome.title(), s.jwt.outcome.explanation()),
        LiveRegion::Polite,
    );
}

pub fn toggle_secret_shown(s: &mut State, _: &mut Tx) {
    let shown = s.jwt.secret.is_masked();
    s.jwt.secret.set_revealed(shown);
}

#[cfg(test)]
mod tests;
