//! JSON Web Tokens: decoding, the time claims, and checking signatures offline.
//!
//! Only signed tokens in compact form are read. Nothing here creates or signs a token.

use std::fmt;
use std::ops::Range;

use rune_json::Value;
use zeroize::Zeroizing;

use crate::base64::{self, Alphabet, DecodeError};
use crate::pem;
use crate::pubkey::{KeyError, PublicKey};
use crate::when;

// Parsing.

/// One of a token's three parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Header,
    Payload,
    Signature,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Part::Header => "header",
            Part::Payload => "payload",
            Part::Signature => "signature",
        }
    }
}

/// A decoded token.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// The token without whitespace or `Bearer `.
    pub compact: String,
    /// Where each part sits in [`Self::compact`].
    pub parts: [Range<usize>; 3],
    pub header: Value,
    pub payload: Value,
    pub signature: Vec<u8>,
}

impl Token {
    /// What the signature covers: the header and payload as written, with the dot between.
    pub fn signing_input(&self) -> &str {
        &self.compact[..self.parts[1].end]
    }

    /// The header's `alg`, if it is a string.
    pub fn alg(&self) -> Option<&str> {
        self.header.get("alg").and_then(Value::as_str)
    }

    /// The header's `kid`, if it is a string.
    pub fn kid(&self) -> Option<&str> {
        self.header.get("kid").and_then(Value::as_str)
    }

    /// "RS256 · JWT": the algorithm and type, as far as the header gives them.
    pub fn header_summary(&self) -> String {
        let typ = self.header.get("typ").and_then(Value::as_str);
        match (self.alg(), typ) {
            (Some(alg), Some(typ)) => format!("{alg} · {typ}"),
            (Some(alg), None) => alg.to_owned(),
            (None, Some(typ)) => typ.to_owned(),
            (None, None) => String::new(),
        }
    }

    /// "9 claims".
    pub fn payload_summary(&self) -> String {
        let n = self.payload.as_object().map_or(0, <[_]>::len);
        if n == 1 {
            "1 claim".to_owned()
        } else {
            format!("{n} claims")
        }
    }
}

/// Why some text is not a token the tool can decode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    /// Not three parts. `found` counts the parts.
    PartCount {
        found: usize,
    },
    /// Five parts: an encrypted token.
    Encrypted,
    /// A character outside Base64url. `position` counts characters of the token from 1.
    BadCharacter {
        part: Part,
        ch: char,
        position: usize,
    },
    /// Every character is allowed, but the part's length cannot be Base64url.
    BadLength {
        part: Part,
    },
    /// The header or payload is not a JSON object.
    NotObject {
        part: Part,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => f.write_str("Paste a token to decode it."),
            ParseError::PartCount { found } => write!(
                f,
                "A token has three parts separated by dots. This input has {}.",
                count_word(*found)
            ),
            ParseError::Encrypted => f.write_str(
                "This is an encrypted token (JWE). Swiss Tool decodes only signed tokens.",
            ),
            ParseError::BadCharacter { part, ch, position } => write!(
                f,
                "The {} is not valid Base64url: character {position} of the token, `{}`, is not allowed.",
                part.name(),
                ch.escape_default()
            ),
            ParseError::BadLength { part } => write!(
                f,
                "The {} is not valid Base64url: it is cut short or has one character too many.",
                part.name()
            ),
            ParseError::NotObject { part } => {
                write!(f, "The {} is not a JSON object.", part.name())
            }
        }
    }
}

impl std::error::Error for ParseError {}

fn count_word(n: usize) -> String {
    const WORDS: [&str; 10] = [
        "none", "one part", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

/// The token in `input` without spaces, tabs, line breaks or a leading `Bearer `.
pub fn clean(input: &str) -> String {
    let trimmed = input.trim_start();
    let rest = match trimmed.get(..7) {
        Some(prefix) if prefix.eq_ignore_ascii_case("bearer ") => &trimmed[7..],
        _ => trimmed,
    };
    rest.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Decodes a token, ignoring whitespace and a leading `Bearer `.
pub fn parse(input: &str) -> Result<Token, ParseError> {
    let compact = clean(input);
    if compact.is_empty() {
        return Err(ParseError::Empty);
    }
    let pieces: Vec<&str> = compact.split('.').collect();
    match pieces.len() {
        3 => {}
        5 => return Err(ParseError::Encrypted),
        found => return Err(ParseError::PartCount { found }),
    }
    let mut ranges = Vec::with_capacity(3);
    let mut start = 0;
    for piece in &pieces {
        ranges.push(start..start + piece.len());
        start += piece.len() + 1;
    }
    let parts: [Range<usize>; 3] = [ranges[0].clone(), ranges[1].clone(), ranges[2].clone()];
    let decode = |part: Part, range: &Range<usize>| decode_part(&compact, part, range);
    let header = decode(Part::Header, &parts[0])?;
    let payload = decode(Part::Payload, &parts[1])?;
    let signature = decode(Part::Signature, &parts[2])?;
    let header = json_object(&header).ok_or(ParseError::NotObject { part: Part::Header })?;
    let payload = json_object(&payload).ok_or(ParseError::NotObject {
        part: Part::Payload,
    })?;
    Ok(Token {
        compact,
        parts,
        header,
        payload,
        signature,
    })
}

fn decode_part(compact: &str, part: Part, range: &Range<usize>) -> Result<Vec<u8>, ParseError> {
    let text = &compact[range.clone()];
    // The token is ASCII up to any bad character, so a byte offset before it is a character
    // count.
    let chars_before = compact[..range.start].chars().count();
    for (i, ch) in text.chars().enumerate() {
        if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
            return Err(ParseError::BadCharacter {
                part,
                ch,
                position: chars_before + i + 1,
            });
        }
    }
    base64::decode(text, Alphabet::UrlSafe).map_err(|err| match err {
        DecodeError::InvalidCharacter { .. }
        | DecodeError::MisplacedPadding { .. }
        | DecodeError::WrongAlphabet { .. }
        | DecodeError::BadPadding
        | DecodeError::Incomplete => ParseError::BadLength { part },
    })
}

fn json_object(bytes: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(bytes).ok()?;
    let value = rune_json::parse(text).ok()?.root().to_value();
    value.as_object().is_some().then_some(value)
}

// Time claims.

/// Seconds from 1 Jan 0001 to 31 Dec 9999: the dates this tool can show.
const DATE_RANGE: std::ops::RangeInclusive<i64> = -62_135_596_800..=253_402_300_799;

/// Whether a time claim is usable: `Some(Ok(secs))` for a number of seconds (fractions dropped),
/// `Some(Err(()))` for any other value, `None` when the claim is absent.
pub fn time_claim(payload: &Value, name: &str) -> Option<Result<i64, ()>> {
    let value = payload.get(name)?;
    let secs = match value {
        Value::Int(n) => Some(*n),
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Float(f) if f.is_finite() => Some(f.floor() as i64),
        _ => None,
    };
    Some(secs.filter(|s| DATE_RANGE.contains(s)).ok_or(()))
}

/// A note beside a time claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimNote {
    pub text: String,
    /// The token has expired: shown bold in the error colour.
    pub bad: bool,
}

/// The note beside `iat`, `nbf` or `exp` at time `now`; `None` for other claims.
pub fn claim_note(payload: &Value, name: &str, now: i64) -> Option<ClaimNote> {
    if !matches!(name, "iat" | "nbf" | "exp") {
        return None;
    }
    let note = |text: String, bad| Some(ClaimNote { text, bad });
    match time_claim(payload, name)? {
        Err(()) => note(format!("`{name}` should be a number of seconds"), false),
        Ok(secs) if name == "exp" && secs <= now => {
            note(format!("Expired {}", when::relative(secs, now)), true)
        }
        Ok(secs) if name == "exp" => note(format!("Expires {}", when::relative(secs, now)), false),
        Ok(secs) => note(
            format!("{} · {}", when::short(secs, now), when::relative(secs, now)),
            false,
        ),
    }
}

/// Whether the token is within its time limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    /// No limit is broken, or there are none.
    Current,
    Expired {
        at: i64,
    },
    NotYetValid {
        at: i64,
    },
}

pub fn validity(payload: &Value, now: i64) -> Validity {
    if let Some(Ok(exp)) = time_claim(payload, "exp")
        && exp <= now
    {
        return Validity::Expired { at: exp };
    }
    if let Some(Ok(nbf)) = time_claim(payload, "nbf")
        && nbf > now
    {
        return Validity::NotYetValid { at: nbf };
    }
    Validity::Current
}

impl Validity {
    /// The banner's title and sentence, when there is a banner.
    pub fn banner(self, now: i64) -> Option<(&'static str, String)> {
        match self {
            Validity::Current => None,
            Validity::Expired { at } => Some((
                "Expired",
                format!(
                    "This token expired {}, at {}.",
                    when::relative(at, now),
                    when::full(at)
                ),
            )),
            Validity::NotYetValid { at } => Some((
                "Not valid yet",
                format!(
                    "This token becomes valid {}, at {}.",
                    when::relative(at, now),
                    when::full(at)
                ),
            )),
        }
    }
}

// Algorithms.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hash {
    Sha256,
    Sha384,
    Sha512,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Hmac(Hash),
    RsaPkcs1(Hash),
    RsaPss(Hash),
    Es256,
    Es384,
    EdDsa,
    None,
}

/// Which input a token's algorithm needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Secret,
    PublicKey,
}

impl Algorithm {
    /// The algorithm an `alg` value names, or why it can't be checked.
    pub fn from_alg(alg: Option<&str>) -> Result<Algorithm, String> {
        let Some(alg) = alg else {
            return Err("The header has no `alg`, so the signature can't be checked.".into());
        };
        Ok(match alg {
            "HS256" => Algorithm::Hmac(Hash::Sha256),
            "HS384" => Algorithm::Hmac(Hash::Sha384),
            "HS512" => Algorithm::Hmac(Hash::Sha512),
            "RS256" => Algorithm::RsaPkcs1(Hash::Sha256),
            "RS384" => Algorithm::RsaPkcs1(Hash::Sha384),
            "RS512" => Algorithm::RsaPkcs1(Hash::Sha512),
            "PS256" => Algorithm::RsaPss(Hash::Sha256),
            "PS384" => Algorithm::RsaPss(Hash::Sha384),
            "PS512" => Algorithm::RsaPss(Hash::Sha512),
            "ES256" => Algorithm::Es256,
            "ES384" => Algorithm::Es384,
            "EdDSA" => Algorithm::EdDsa,
            "none" => Algorithm::None,
            other => return Err(format!("{other} is not supported in this version.")),
        })
    }

    /// The input this algorithm needs; `None` for an unsigned token.
    pub fn key_kind(self) -> Option<KeyKind> {
        match self {
            Algorithm::Hmac(_) => Some(KeyKind::Secret),
            Algorithm::None => None,
            _ => Some(KeyKind::PublicKey),
        }
    }

    /// What kind of key the algorithm needs, for "Can't check" messages.
    fn needs(self) -> &'static str {
        match self {
            Algorithm::Hmac(_) => "a shared secret",
            Algorithm::RsaPkcs1(_) | Algorithm::RsaPss(_) => "an RSA public key",
            Algorithm::Es256 => "a P-256 key",
            Algorithm::Es384 => "a P-384 key",
            Algorithm::EdDsa => "an Ed25519 key",
            Algorithm::None => "no key",
        }
    }
}

// Keys.

/// How the secret's text is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SecretEncoding {
    /// The text's UTF-8 bytes.
    #[default]
    Text,
    /// Standard or URL-safe Base64.
    Base64,
    /// URL-safe or standard Base64.
    Base64Url,
}

/// A key ready to check a signature with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    Secret(Zeroizing<Vec<u8>>),
    Public {
        key: PublicKey,
        /// "the public key for 2026-11-signing (RSA 2048-bit)".
        name: String,
    },
}

/// The secret's bytes, or why the text is not in the chosen encoding.
pub fn secret_bytes(text: &str, encoding: SecretEncoding) -> Result<Zeroizing<Vec<u8>>, String> {
    let alphabet = match encoding {
        SecretEncoding::Text => return Ok(Zeroizing::new(text.as_bytes().to_vec())),
        SecretEncoding::Base64 => Alphabet::Standard,
        SecretEncoding::Base64Url => Alphabet::UrlSafe,
    };
    match base64::decode(text, alphabet) {
        Ok(bytes) => Ok(Zeroizing::new(bytes)),
        Err(DecodeError::WrongAlphabet { suggested }) => base64::decode(text, suggested)
            .map(Zeroizing::new)
            .map_err(|e| format!("The secret is not valid Base64. {e}")),
        Err(e) => Err(format!("The secret is not valid Base64. {e}")),
    }
}

/// One key read from the public key text, with its `kid` when it came from a JWK.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub kid: Option<String>,
    pub key: Result<PublicKey, KeyError>,
}

/// What the public key text holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicKeys {
    /// A PEM key or certificate, or a single JWK.
    One(Candidate),
    /// A JWK Set.
    Set(Vec<Candidate>),
}

/// Reads a PEM public key or certificate, a JWK, or a JWK Set. Private JWK members are ignored.
pub fn read_public(text: &str) -> Result<PublicKeys, KeyError> {
    if pem::looks_like_pem(text) {
        return PublicKey::from_pem(text).map(|key| {
            PublicKeys::One(Candidate {
                kid: None,
                key: Ok(key),
            })
        });
    }
    let value = rune_json::parse(text.trim())
        .map_err(|_| KeyError::NotRecognised)?
        .root()
        .to_value();
    let candidate = |jwk: &Value| Candidate {
        kid: jwk.get("kid").and_then(Value::as_str).map(str::to_owned),
        key: PublicKey::from_jwk(jwk),
    };
    if let Some(keys) = value.get("keys").and_then(Value::as_array) {
        return Ok(PublicKeys::Set(keys.iter().map(candidate).collect()));
    }
    if value.get("kty").is_some() {
        return Ok(PublicKeys::One(candidate(&value)));
    }
    Err(KeyError::NotRecognised)
}

/// Picks the key for a token from what [`read_public`] found: the set member whose `kid` matches,
/// or the only member when the token has no `kid`. `Err` is the "Can't check" reason.
pub fn choose(keys: PublicKeys, token_kid: Option<&str>) -> Result<Key, String> {
    let chosen = match keys {
        PublicKeys::One(c) => c,
        PublicKeys::Set(mut set) => match token_kid {
            Some(kid) => match set.iter().position(|c| c.kid.as_deref() == Some(kid)) {
                Some(i) => set.swap_remove(i),
                None => {
                    let kids: Vec<String> = set
                        .iter()
                        .filter_map(|c| c.kid.as_deref())
                        .map(|k| format!("\"{k}\""))
                        .collect();
                    let have = if kids.is_empty() {
                        "Its keys have no kid.".to_owned()
                    } else {
                        format!("Its keys have kid {}.", list(&kids))
                    };
                    return Err(format!("The key set has no key with kid \"{kid}\". {have}"));
                }
            },
            None if set.len() == 1 => set.remove(0),
            None if set.is_empty() => return Err("The key set has no keys.".into()),
            None => {
                return Err(format!(
                    "The token has no kid, so no key can be chosen from a set of {}. Paste the one key instead.",
                    set.len()
                ));
            }
        },
    };
    let key = chosen.key.map_err(|e| e.to_string())?;
    let name = match &chosen.kid {
        Some(kid) => format!("the public key for {kid} ({})", key.describe()),
        None => format!("the public key ({})", key.describe()),
    };
    Ok(Key::Public { key, name })
}

fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

// Checking.

/// The signature card's result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Verified {
        alg: String,
        key: String,
    },
    Mismatch {
        alg: String,
        key: String,
    },
    /// No usable key yet; `problem` explains what is wrong with the key text, if anything.
    NotChecked {
        problem: Option<String>,
    },
    CantCheck(String),
    NotSigned,
}

impl Outcome {
    pub fn title(&self) -> &'static str {
        match self {
            Outcome::Verified { .. } => "Signature verified",
            Outcome::Mismatch { .. } => "Signature does not match",
            Outcome::NotChecked { .. } => "Not checked",
            Outcome::CantCheck(_) => "Can't check",
            Outcome::NotSigned => "Not signed",
        }
    }

    pub fn explanation(&self) -> String {
        match self {
            Outcome::Verified { alg, key } => format!("{alg}, checked with {key}"),
            Outcome::Mismatch { alg, key } => format!(
                "{alg}, checked with {key}. The token was changed or signed with another key."
            ),
            Outcome::NotChecked { .. } => {
                "Add the secret or public key to check the signature".into()
            }
            Outcome::CantCheck(why) => why.clone(),
            Outcome::NotSigned => {
                "The algorithm is none, so anyone could have written this token".into()
            }
        }
    }
}

/// What the person entered to check with.
#[derive(Clone, Copy, Debug)]
pub enum KeyInput<'a> {
    Secret {
        text: &'a str,
        encoding: SecretEncoding,
    },
    Public(&'a str),
}

/// Checks `token`'s signature with what the person entered.
pub fn check(token: &Token, input: KeyInput<'_>) -> Outcome {
    match Algorithm::from_alg(token.alg()) {
        Ok(Algorithm::None) => return Outcome::NotSigned,
        Ok(_) => {}
        Err(why) => return Outcome::CantCheck(why),
    }
    let key = match input {
        KeyInput::Secret { text, .. } | KeyInput::Public(text) if text.trim().is_empty() => {
            return Outcome::NotChecked { problem: None };
        }
        KeyInput::Secret { text, encoding } => match secret_bytes(text, encoding) {
            Ok(bytes) => Key::Secret(bytes),
            Err(problem) => {
                return Outcome::NotChecked {
                    problem: Some(problem),
                };
            }
        },
        KeyInput::Public(text) => match read_public(text) {
            Ok(keys) => match choose(keys, token.kid()) {
                Ok(key) => key,
                Err(why) => return Outcome::CantCheck(why),
            },
            Err(KeyError::NotRecognised) => {
                return Outcome::NotChecked {
                    problem: Some(KeyError::NotRecognised.to_string()),
                };
            }
            Err(e @ KeyError::Invalid(_)) => {
                return Outcome::NotChecked {
                    problem: Some(e.to_string()),
                };
            }
            Err(e) => return Outcome::CantCheck(e.to_string()),
        },
    };
    verify(
        token.alg().unwrap_or_default(),
        token.signing_input().as_bytes(),
        &token.signature,
        &key,
    )
}

/// Checks `signature` over `signing_input` for the algorithm named `alg`.
pub fn verify(alg_name: &str, signing_input: &[u8], signature: &[u8], key: &Key) -> Outcome {
    let alg = match Algorithm::from_alg(Some(alg_name)) {
        Ok(Algorithm::None) => return Outcome::NotSigned,
        Ok(alg) => alg,
        Err(why) => return Outcome::CantCheck(why),
    };
    let cant = || {
        Outcome::CantCheck(format!(
            "{alg_name} needs {}. {}",
            alg.needs(),
            match alg.key_kind() {
                Some(KeyKind::Secret) => "Choose Secret and enter it.",
                _ => "Choose Public key and paste a matching key.",
            }
        ))
    };
    let (matches, name) = match (alg, key) {
        (Algorithm::Hmac(hash), Key::Secret(secret)) => (
            hmac_matches(hash, secret, signing_input, signature),
            "the secret you entered".to_owned(),
        ),
        (Algorithm::Hmac(_), _) | (_, Key::Secret(_)) => return cant(),
        (Algorithm::RsaPkcs1(hash) | Algorithm::RsaPss(hash), Key::Public { key, name }) => {
            if !matches!(key, PublicKey::Rsa { .. }) {
                return cant();
            }
            let Some(rsa) = key.rsa() else {
                return Outcome::CantCheck(
                    "RSA keys from 1024 to 16384 bits can be checked. This key is outside that range."
                        .into(),
                );
            };
            let pss = matches!(alg, Algorithm::RsaPss(_));
            (
                rsa_matches(pss, hash, rsa, signing_input, signature),
                name.clone(),
            )
        }
        (
            Algorithm::Es256,
            Key::Public {
                key: PublicKey::P256(k),
                name,
            },
        ) => {
            use p256::ecdsa::signature::Verifier;
            let ok = p256::ecdsa::Signature::from_slice(signature).is_ok_and(|sig| {
                p256::ecdsa::VerifyingKey::from(k)
                    .verify(signing_input, &sig)
                    .is_ok()
            });
            (ok, name.clone())
        }
        (
            Algorithm::Es384,
            Key::Public {
                key: PublicKey::P384(k),
                name,
            },
        ) => {
            use p384::ecdsa::signature::Verifier;
            let ok = p384::ecdsa::Signature::from_slice(signature).is_ok_and(|sig| {
                p384::ecdsa::VerifyingKey::from(k)
                    .verify(signing_input, &sig)
                    .is_ok()
            });
            (ok, name.clone())
        }
        (
            Algorithm::EdDsa,
            Key::Public {
                key: PublicKey::Ed25519(k),
                name,
            },
        ) => {
            let ok = ed25519_dalek::Signature::from_slice(signature)
                .is_ok_and(|sig| k.verify_strict(signing_input, &sig).is_ok());
            (ok, name.clone())
        }
        _ => return cant(),
    };
    let alg = alg_name.to_owned();
    if matches {
        Outcome::Verified { alg, key: name }
    } else {
        Outcome::Mismatch { alg, key: name }
    }
}

fn hmac_matches(hash: Hash, secret: &[u8], input: &[u8], signature: &[u8]) -> bool {
    use hmac::{Hmac, KeyInit, Mac};
    fn run<D>(secret: &[u8], input: &[u8], signature: &[u8]) -> bool
    where
        Hmac<D>: KeyInit + Mac,
        D: hmac::EagerHash,
    {
        let Ok(mut mac) = <Hmac<D> as KeyInit>::new_from_slice(secret) else {
            return false;
        };
        mac.update(input);
        // `verify_slice` compares in constant time.
        mac.verify_slice(signature).is_ok()
    }
    match hash {
        Hash::Sha256 => run::<sha2::Sha256>(secret, input, signature),
        Hash::Sha384 => run::<sha2::Sha384>(secret, input, signature),
        Hash::Sha512 => run::<sha2::Sha512>(secret, input, signature),
    }
}

fn rsa_matches(pss: bool, hash: Hash, key: rsa::PublicKey, input: &[u8], signature: &[u8]) -> bool {
    use rsa::signature::Verifier;
    macro_rules! check {
        ($digest:ty) => {
            if pss {
                rsa::pss::Signature::try_from(signature).is_ok_and(|sig| {
                    rsa::pss::VerifyingKey::<$digest>::new(key)
                        .verify(input, &sig)
                        .is_ok()
                })
            } else {
                rsa::pkcs1v15::Signature::try_from(signature).is_ok_and(|sig| {
                    rsa::pkcs1v15::VerifyingKey::<$digest>::new(key)
                        .verify(input, &sig)
                        .is_ok()
                })
            }
        };
    }
    match hash {
        Hash::Sha256 => check!(sha2::Sha256),
        Hash::Sha384 => check!(sha2::Sha384),
        Hash::Sha512 => check!(sha2::Sha512),
    }
}

#[cfg(test)]
mod tests;
