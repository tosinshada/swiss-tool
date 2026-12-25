//! Creating a signed token: the claims as written, the header, and the signature.

use std::borrow::Cow;
use std::collections::HashSet;

use getrandom::SysRng;
use rsa::traits::PublicKeyParts;
use zeroize::Zeroizing;

use crate::base64::{self, Alphabet};
use crate::json::{self, Error, Indent, Node, Str};
use crate::keys::KeyPair;
use crate::yaml::json_string;

use super::key::{SecretEncoding, secret_bytes};
use super::private;
use super::verify::{Algorithm, Hash};

/// The algorithms a token can be signed with, in menu order.
pub const ALGORITHMS: [&str; 12] = [
    "HS256", "HS384", "HS512", "RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256",
    "ES384", "EdDSA",
];

/// A key ready to sign with, wiped on drop.
#[derive(Debug)]
// One is made per key and seldom moved, so boxing the pair would gain nothing.
#[allow(clippy::large_enum_variant)]
pub enum SigningKey {
    Secret(Zeroizing<Vec<u8>>),
    Pair(KeyPair),
}

fn error(text: &str, offset: usize, message: String) -> Error {
    let (line, column) = json::line_column(text, offset);
    Error {
        offset,
        line,
        column,
        message,
    }
}

/// The claims in `text`, checked: a JSON object with no key given twice in one object.
fn read_claims(text: &str) -> Result<Node<'_>, Error> {
    let parsed = json::parse(text)?;
    if !matches!(parsed.root, Node::Object(_)) {
        let start = text.len()
            - text
                .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}')
                .len();
        return Err(error(
            text,
            start,
            "the claims must be a JSON object.".into(),
        ));
    }
    if !parsed.duplicates.is_empty()
        && let Some(key) = repeated(&parsed.root)
    {
        // `raw` is a slice of `text`, so the distance between them is its position.
        let offset = (key.raw.as_ptr() as usize).saturating_sub(text.as_ptr() as usize);
        return Err(error(
            text,
            offset,
            format!("the claim `{}` is given twice.", key.value),
        ));
    }
    Ok(parsed.root)
}

/// The first key that an object already has.
fn repeated<'n, 'a>(node: &'n Node<'a>) -> Option<&'n Str<'a>> {
    match node {
        Node::Object(members) => {
            let mut seen = HashSet::new();
            members.iter().find_map(|(key, value)| {
                if seen.insert(key.value.as_ref()) {
                    repeated(value)
                } else {
                    Some(key)
                }
            })
        }
        Node::Array(items) => items.iter().find_map(repeated),
        _ => None,
    }
}

/// The payload to sign: the claims as written, without the whitespace outside strings.
pub fn claims(text: &str) -> Result<String, Error> {
    read_claims(text).map(|root| json::minify(&root))
}

/// The header: `alg`, then `typ` and `kid` when they are not empty.
pub fn header(alg: &str, typ: &str, kid: &str) -> String {
    let mut out = String::from("{\"alg\":");
    json_string(&mut out, alg);
    for (name, value) in [("typ", typ.trim()), ("kid", kid.trim())] {
        if !value.is_empty() {
            out.push_str(",\"");
            out.push_str(name);
            out.push_str("\":");
            json_string(&mut out, value);
        }
    }
    out.push('}');
    out
}

/// `text` with `iat` set to `now` and `exp` to `now + lifetime`, in seconds: replaced where they
/// are, or added at the end. Every other claim stays as written. Empty text gives a new object.
pub fn set_times(text: &str, now: i64, lifetime: i64) -> Result<String, Error> {
    let text = if text.trim().is_empty() { "{}" } else { text };
    let times = [
        ("\"iat\"", now.to_string()),
        ("\"exp\"", now.saturating_add(lifetime).to_string()),
    ];
    let Node::Object(mut members) = read_claims(text)? else {
        return Ok(text.to_owned());
    };
    for (raw, value) in &times {
        let name = raw.trim_matches('"');
        match members.iter_mut().find(|(key, _)| key.value == name) {
            Some((_, old)) => *old = Node::Num(value),
            None => members.push((
                Str {
                    raw,
                    value: Cow::Borrowed(name),
                },
                Node::Num(value),
            )),
        }
    }
    Ok(json::format(&Node::Object(members), Indent::Two))
}

/// Reads the key for `alg` from what was typed, or says what `alg` needs.
pub fn read_signing_key(
    alg: &str,
    text: &str,
    encoding: SecretEncoding,
) -> Result<SigningKey, String> {
    let algorithm = Algorithm::from_alg(Some(alg))?;
    if let Algorithm::Hmac(_) = algorithm {
        return secret_bytes(text, encoding).map(SigningKey::Secret);
    }
    let pair = private::read(text)?;
    let suits = matches!(
        (algorithm, &pair),
        (
            Algorithm::RsaPkcs1(_) | Algorithm::RsaPss(_),
            KeyPair::Rsa(_)
        ) | (Algorithm::Es256, KeyPair::P256(_))
            | (Algorithm::Es384, KeyPair::P384(_))
            | (Algorithm::EdDsa, KeyPair::Ed25519(_))
    );
    if !suits {
        return Err(format!(
            "{alg} needs {}. This is {} {}.",
            algorithm.signs_with(),
            if matches!(pair, KeyPair::Rsa(_) | KeyPair::Ed25519(_)) {
                "an"
            } else {
                "a"
            },
            describe_pair(&pair)
        ));
    }
    // Decode checks keys from 1024 bits, and every token made here must pass there.
    if let KeyPair::Rsa(key) = &pair
        && !(1024..=16384).contains(&key.n().bit_width())
    {
        return Err(format!(
            "This RSA key has {} bits. Keys from 1024 to 16384 bits can sign.",
            key.n().bit_width()
        ));
    }
    Ok(SigningKey::Pair(pair))
}

fn describe_pair(pair: &KeyPair) -> String {
    match pair {
        KeyPair::Rsa(key) => format!("RSA {}-bit private key", key.n().bit_width()),
        KeyPair::P256(_) => "P-256 private key".into(),
        KeyPair::P384(_) => "P-384 private key".into(),
        KeyPair::Ed25519(_) => "Ed25519 private key".into(),
    }
}

/// "RSA 2048-bit private key", "32-byte secret": what was read, and nothing of the key itself.
pub fn describe(key: &SigningKey) -> String {
    match key {
        SigningKey::Secret(bytes) => format!("{}-byte secret", bytes.len()),
        SigningKey::Pair(pair) => describe_pair(pair),
    }
}

/// A warning for a key that signs but is shorter than it should be.
pub fn weakness(alg: &str, key: &SigningKey) -> Option<String> {
    match (Algorithm::from_alg(Some(alg)).ok()?, key) {
        (Algorithm::Hmac(hash), SigningKey::Secret(secret)) => {
            let least = match hash {
                Hash::Sha256 => 32,
                Hash::Sha384 => 48,
                Hash::Sha512 => 64,
            };
            let n = secret.len();
            let s = if n == 1 { "" } else { "s" };
            (n < least).then(|| {
                format!("The secret is {n} byte{s}. {alg} needs at least {least} to be safe.")
            })
        }
        (_, SigningKey::Pair(KeyPair::Rsa(key))) => {
            let bits = key.n().bit_width();
            (bits < 2048).then(|| {
                format!("The RSA key is {bits} bits. It should be at least 2048 to be safe.")
            })
        }
        _ => None,
    }
}

/// The signed token in compact form. `claims` is what [`claims`] returned. RSA takes a while with
/// a long key: call it off the UI thread.
pub fn create(
    alg: &str,
    typ: &str,
    kid: &str,
    claims: &str,
    key: &SigningKey,
) -> Result<String, String> {
    let algorithm = Algorithm::from_alg(Some(alg))?;
    let b64 = |bytes: &[u8]| base64::encode(bytes, Alphabet::UrlSafe);
    let mut token = format!(
        "{}.{}",
        b64(header(alg, typ, kid).as_bytes()),
        b64(claims.as_bytes())
    );
    let signature = sign(algorithm, token.as_bytes(), key).ok_or_else(|| {
        format!("This key can't sign with {alg}. It may be too short for the algorithm.")
    })?;
    token.push('.');
    token.push_str(&b64(&signature));
    Ok(token)
}

fn sign(algorithm: Algorithm, input: &[u8], key: &SigningKey) -> Option<Vec<u8>> {
    match (algorithm, key) {
        (Algorithm::Hmac(hash), SigningKey::Secret(secret)) => hmac(hash, secret, input),
        (Algorithm::RsaPkcs1(hash), SigningKey::Pair(KeyPair::Rsa(key))) => {
            rsa_sign(false, hash, key, input)
        }
        (Algorithm::RsaPss(hash), SigningKey::Pair(KeyPair::Rsa(key))) => {
            rsa_sign(true, hash, key, input)
        }
        // RFC 6979: the same input and key always give the same signature.
        (Algorithm::Es256, SigningKey::Pair(KeyPair::P256(key))) => {
            use p256::ecdsa::signature::Signer;
            let signature: p256::ecdsa::Signature =
                p256::ecdsa::SigningKey::from(key).try_sign(input).ok()?;
            Some(signature.to_bytes().to_vec())
        }
        (Algorithm::Es384, SigningKey::Pair(KeyPair::P384(key))) => {
            use p384::ecdsa::signature::Signer;
            let signature: p384::ecdsa::Signature =
                p384::ecdsa::SigningKey::from(key).try_sign(input).ok()?;
            Some(signature.to_bytes().to_vec())
        }
        (Algorithm::EdDsa, SigningKey::Pair(KeyPair::Ed25519(key))) => {
            use ed25519_dalek::Signer;
            Some(key.try_sign(input).ok()?.to_bytes().to_vec())
        }
        _ => None,
    }
}

fn hmac(hash: Hash, secret: &[u8], input: &[u8]) -> Option<Vec<u8>> {
    use hmac::{Hmac, KeyInit, Mac};
    macro_rules! mac {
        ($digest:ty) => {{
            let mut mac = <Hmac<$digest> as KeyInit>::new_from_slice(secret).ok()?;
            mac.update(input);
            Some(mac.finalize().into_bytes().to_vec())
        }};
    }
    match hash {
        Hash::Sha256 => mac!(sha2::Sha256),
        Hash::Sha384 => mac!(sha2::Sha384),
        Hash::Sha512 => mac!(sha2::Sha512),
    }
}

/// The random source blinds the private key operation, and salts PSS.
fn rsa_sign(pss: bool, hash: Hash, key: &rsa::PrivateKey, input: &[u8]) -> Option<Vec<u8>> {
    use rsa::signature::{RandomizedSigner, SignatureEncoding};
    macro_rules! sign {
        ($digest:ty) => {
            if pss {
                rsa::pss::SigningKey::<$digest>::new(key.clone())
                    .try_sign_with_rng(&mut SysRng, input)
                    .ok()?
                    .to_vec()
            } else {
                rsa::pkcs1v15::SigningKey::<$digest>::new(key.clone())
                    .try_sign_with_rng(&mut SysRng, input)
                    .ok()?
                    .to_vec()
            }
        };
    }
    Some(match hash {
        Hash::Sha256 => sign!(sha2::Sha256),
        Hash::Sha384 => sign!(sha2::Sha384),
        Hash::Sha512 => sign!(sha2::Sha512),
    })
}

/// A signature over any bytes, for the RFC examples.
#[cfg(test)]
pub(super) fn raw(alg: &str, input: &[u8], key: &SigningKey) -> Vec<u8> {
    Algorithm::from_alg(Some(alg))
        .ok()
        .and_then(|a| sign(a, input, key))
        .unwrap_or_default()
}
