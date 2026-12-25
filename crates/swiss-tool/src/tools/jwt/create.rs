//! Create: claims, a header and a signing key in, a signed token out.
//!
//! The key is held in memory only, in wiped buffers, and its text is hidden until Show. RSA
//! signing runs on a worker.

use std::sync::Arc;

use rune::rune_json::{self, Value};
use rune::{Latest, TextEdit, Tx, Waker};
use rune_kit::SelectState;
use swiss_core::json::Error;
use swiss_core::jwt::{self, ALGORITHMS, SecretEncoding, SigningKey};

use super::Mode;
use crate::State;
use crate::ui;

/// The Expires after choices, in seconds.
pub const LIFETIMES: [(&str, i64); 4] = [
    ("15 minutes", 15 * 60),
    ("1 hour", 60 * 60),
    ("1 day", 24 * 60 * 60),
    ("30 days", 30 * 24 * 60 * 60),
];

/// The claims as they will be signed.
#[derive(Clone, Debug)]
pub struct Claims {
    pub text: String,
    pub value: Value,
}

/// What the Signed token card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signed {
    /// What is missing.
    Missing(&'static str),
    /// A worker is signing. The token before it stays on screen, so typing does not flicker.
    Working(Option<String>),
    Token(String),
    Failed(String),
}

pub struct Create {
    pub payload: TextEdit,
    /// Index into [`ALGORITHMS`].
    pub alg: usize,
    pub typ: TextEdit,
    pub kid: TextEdit,
    /// The secret for HS algorithms, and how it is written.
    pub secret: TextEdit,
    pub encoding: SecretEncoding,
    /// The private key for the others.
    pub private: TextEdit,
    /// Index into [`LIFETIMES`].
    pub lifetime: usize,
    /// `None` while there are no claims.
    pub claims: Result<Option<Claims>, Error>,
    /// What was read from the key, `None` while there is none.
    pub key: Result<Option<Arc<SigningKey>>, String>,
    pub signed: Signed,
    pub dialog_open: bool,
    pub note: Option<String>,
    pub key_note: Option<String>,
    pub copied: ui::Copied,
    pub alg_picker: SelectState,
    pub lifetime_picker: SelectState,
    jobs: Latest<Result<String, String>>,
}

impl Default for Create {
    fn default() -> Self {
        let mut private = TextEdit::default();
        private.set_single_line(false);
        let mut create = Create {
            payload: TextEdit::default(),
            alg: 0,
            typ: TextEdit::new("JWT"),
            kid: TextEdit::default(),
            secret: TextEdit::default().secure(),
            encoding: SecretEncoding::Text,
            private: private.secure(),
            lifetime: 1,
            claims: Ok(None),
            key: Ok(None),
            signed: Signed::Missing(""),
            dialog_open: false,
            note: None,
            key_note: None,
            copied: ui::Copied::default(),
            alg_picker: SelectState::default(),
            lifetime_picker: SelectState::default(),
            jobs: Latest::default(),
        };
        create.sign();
        create
    }
}

impl Create {
    pub fn set_waker(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn alg(&self) -> &'static str {
        ALGORITHMS[self.alg]
    }

    /// HS algorithms sign with a shared secret, the others with a private key.
    pub fn uses_secret(&self) -> bool {
        self.alg().starts_with("HS")
    }

    /// The field the key for this algorithm is typed in.
    pub fn key_edit(&self) -> &TextEdit {
        if self.uses_secret() {
            &self.secret
        } else {
            &self.private
        }
    }

    pub fn key_edit_mut(&mut self) -> &mut TextEdit {
        if self.uses_secret() {
            &mut self.secret
        } else {
            &mut self.private
        }
    }

    pub fn has_key(&self) -> bool {
        !self.key_edit().text.trim().is_empty()
    }

    pub fn weakness(&self) -> Option<String> {
        match &self.key {
            Ok(Some(key)) => jwt::weakness(self.alg(), key),
            _ => None,
        }
    }

    pub fn set_payload(&mut self, text: &str) {
        self.payload.replace_text(text);
        self.read_claims();
    }

    /// Reads the claims again after an edit.
    pub fn read_claims(&mut self) {
        self.note = None;
        self.claims = if self.payload.text.trim().is_empty() {
            Ok(None)
        } else {
            jwt::claims(&self.payload.text).map(|text| {
                let value = rune_json::parse(&text)
                    .map(|v| v.root().to_value())
                    .unwrap_or(Value::Null);
                Some(Claims { text, value })
            })
        };
        self.sign();
    }

    pub fn set_alg(&mut self, alg: usize) {
        self.alg = alg.min(ALGORITHMS.len() - 1);
        self.read_key();
    }

    pub fn set_encoding(&mut self, encoding: SecretEncoding) {
        self.encoding = encoding;
        self.read_key();
    }

    pub fn set_key(&mut self, text: &str) {
        self.key_edit_mut().replace_text(text);
        self.read_key();
    }

    /// Reads the key again after an edit or a change of algorithm.
    pub fn read_key(&mut self) {
        self.key_note = None;
        self.key = if self.has_key() {
            jwt::read_signing_key(self.alg(), &self.key_edit().text, self.encoding)
                .map(|key| Some(Arc::new(key)))
        } else {
            Ok(None)
        };
        self.sign();
    }

    /// Hides the key's text again.
    pub fn hide(&mut self) {
        self.secret.set_revealed(false);
        self.private.set_revealed(false);
    }

    /// Signs the claims as they are now. Called after every change.
    pub fn sign(&mut self) {
        self.copied.clear();
        self.jobs.cancel();
        let (claims, key) = match (&self.claims, &self.key) {
            (Err(_), _) => return self.missing("Fix the claims to create a token"),
            (_, Err(_)) => return self.missing("Fix the signing key to create a token"),
            (Ok(None), Ok(None)) => return self.missing("Add claims and a key to create a token"),
            (Ok(None), _) => return self.missing("Add claims to create a token"),
            (_, Ok(None)) => return self.missing("Add a key to create a token"),
            (Ok(Some(claims)), Ok(Some(key))) => (claims.text.clone(), key.clone()),
        };
        let alg = self.alg();
        let (typ, kid) = (self.typ.text.clone(), self.kid.text.clone());
        if alg.starts_with("RS") || alg.starts_with("PS") {
            let before = match std::mem::replace(&mut self.signed, Signed::Working(None)) {
                Signed::Token(token) => Some(token),
                Signed::Working(before) => before,
                _ => None,
            };
            self.signed = Signed::Working(before);
            self.jobs
                .request((claims, typ, kid, key), move |(claims, typ, kid, key)| {
                    jwt::create(alg, &typ, &kid, &claims, &key)
                });
        } else {
            self.land(jwt::create(alg, &typ, &kid, &claims, &key));
        }
    }

    fn missing(&mut self, what: &'static str) {
        self.signed = Signed::Missing(what);
    }

    fn land(&mut self, result: Result<String, String>) {
        self.signed = match result {
            Ok(token) => Signed::Token(token),
            Err(e) => Signed::Failed(e),
        };
    }

    /// Sets `iat` to `now` and `exp` to the chosen time after it.
    pub fn set_times(&mut self, now: i64) {
        let (_, lifetime) = LIFETIMES[self.lifetime];
        if let Ok(text) = jwt::set_times(&self.payload.text, now, lifetime) {
            self.set_payload(&text);
        }
    }

    pub fn has_time_claims(&self) -> bool {
        matches!(&self.claims, Ok(Some(c)) if super::has_time_claims(&c.value))
    }

    pub fn poll(&mut self, clock: f64) -> bool {
        let mut changed = self.copied.poll(clock);
        if let Some(result) = self.jobs.take() {
            self.land(result);
            changed = true;
        }
        changed
    }
}

// Handlers for the page's controls.

pub fn paste(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.jwt.create.set_payload(text),
        |s, note| s.jwt.create.note = Some(note.into()),
    );
}

pub fn go_to_error(s: &mut State, tx: &mut Tx) {
    if let Err(e) = &s.jwt.create.claims {
        let at = e.offset;
        s.jwt.create.payload.set_selection(at, at);
        tx.focus("jwt-claims", false);
    }
}

pub fn set_times(s: &mut State, _: &mut Tx) {
    let now = s.clock.now();
    s.jwt.create.set_times(now);
}

pub fn copy(s: &mut State, tx: &mut Tx) {
    if let Signed::Token(token) = &s.jwt.create.signed {
        ui::copy_text(tx, token.clone(), "jwt-create-copy", |s| {
            &mut s.jwt.create.copied
        });
    }
}

/// Shows the token in Decode, whose own key stays as it was.
pub fn open_in_decode(s: &mut State, tx: &mut Tx) {
    if let Signed::Token(token) = &s.jwt.create.signed {
        let token = token.clone();
        s.jwt.set_mode(Mode::Decode);
        s.jwt.set_text(&token);
        tx.focus("jwt-input", false);
    }
}

pub fn open_dialog(s: &mut State, _: &mut Tx) {
    s.jwt.create.dialog_open = true;
}

pub fn close_dialog(s: &mut State, _: &mut Tx) {
    s.jwt.create.dialog_open = false;
    s.jwt.create.hide();
}

pub fn toggle_shown(s: &mut State, _: &mut Tx) {
    let edit = s.jwt.create.key_edit_mut();
    let shown = edit.is_revealed();
    edit.set_revealed(!shown);
}

pub fn paste_key(_: &mut State, tx: &mut Tx) {
    ui::paste_text(
        tx,
        |s, text| s.jwt.create.set_key(text),
        |s, note| s.jwt.create.key_note = Some(note.into()),
    );
}

pub fn clear_key(s: &mut State, tx: &mut Tx) {
    s.jwt.create.set_key("");
    tx.focus("jwt-signing-key", false);
}
