//! The algorithms and checking a signature with a key.

use crate::pubkey::{KeyError, PublicKey};

use super::key::{Key, SecretEncoding, choose, read_public, secret_bytes};
use super::parse::Token;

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

    /// The key that signs with this algorithm, for messages.
    pub(super) fn signs_with(self) -> &'static str {
        match self {
            Algorithm::Hmac(_) => "a shared secret",
            Algorithm::RsaPkcs1(_) | Algorithm::RsaPss(_) => "an RSA private key",
            Algorithm::Es256 => "a P-256 key",
            Algorithm::Es384 => "a P-384 key",
            Algorithm::EdDsa => "an Ed25519 private key",
            Algorithm::None => "no key",
        }
    }
}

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
    /// The signature part is missing or empty, though the header names an algorithm.
    NoSignature,
    NotSigned,
}

impl Outcome {
    pub fn title(&self) -> &'static str {
        match self {
            Outcome::Verified { .. } => "Signature verified",
            Outcome::Mismatch { .. } => "Signature does not match",
            Outcome::NotChecked { .. } => "Not checked",
            Outcome::CantCheck(_) => "Can't check",
            Outcome::NoSignature => "No signature",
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
            Outcome::NoSignature => {
                "The signature is missing, so the claims can be read but not trusted".into()
            }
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
        _ if token.signature.is_empty() => return Outcome::NoSignature,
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
