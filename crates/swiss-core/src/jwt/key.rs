//! The secret or public key to check with, including choosing a key from a JWK Set.

use rune_json::Value;
use zeroize::Zeroizing;

use crate::base64::{self, Alphabet, DecodeError};
use crate::pem;
use crate::pubkey::{KeyError, PublicKey};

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
