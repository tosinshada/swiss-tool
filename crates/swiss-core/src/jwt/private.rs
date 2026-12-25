//! Reading a private key to sign with: PEM (PKCS#8, PKCS#1, SEC1 or OpenSSH) or a JWK.

use pkcs8::DecodePrivateKey;
use rsa::BoxedUint;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rune_json::Value;
use zeroize::Zeroizing;

use crate::base64::{self, Alphabet};
use crate::keys::KeyPair;
use crate::pem::{self, Block};
use crate::pubkey::PublicKey;

const ENCRYPTED: &str =
    "Password-protected keys can't be used. Decrypt the key first, then paste it.";
const PUBLIC: &str = "This is a public key. Signing needs the private key that goes with it.";
const NOT_RECOGNISED: &str =
    "This is not a private key the app can read. Paste a private key as PEM or as a JWK.";

fn damaged(why: &str) -> String {
    format!("The key is damaged: {why}.")
}

/// The private key in `text`, or why it can't be used.
pub(super) fn read(text: &str) -> Result<KeyPair, String> {
    if pem::looks_like_pem(text) {
        return from_pem(text);
    }
    let value = rune_json::parse(text.trim())
        .map_err(|_| NOT_RECOGNISED)?
        .root()
        .to_value();
    if value.get("keys").and_then(Value::as_array).is_some() {
        return Err(
            "This is a set of keys (JWK Set). Paste the one private key to sign with.".into(),
        );
    }
    from_jwk(&value)
}

fn from_pem(text: &str) -> Result<KeyPair, String> {
    let blocks = pem::blocks(text);
    let Some(block) = blocks.iter().find(|b| b.is_private_key()) else {
        let public = blocks
            .iter()
            .any(|b| b.label.ends_with("PUBLIC KEY") || b.label == "CERTIFICATE");
        return Err(if public { PUBLIC } else { NOT_RECOGNISED }.into());
    };
    // Old OpenSSL files say so in a header line instead of the label.
    if block.label == "ENCRYPTED PRIVATE KEY" || text.contains("Proc-Type: 4,ENCRYPTED") {
        return Err(ENCRYPTED.into());
    }
    let Block { label, der } = block;
    let der = Zeroizing::new(
        der.clone()
            .map_err(|_| damaged("its Base64 is not valid or its END line is missing"))?,
    );
    match label.as_str() {
        "PRIVATE KEY" => from_pkcs8(&der),
        "RSA PRIVATE KEY" => rsa::PrivateKey::from_pkcs1_der(&der)
            .map(|k| KeyPair::Rsa(Box::new(k)))
            .map_err(|_| damaged("it is not a valid RSA private key")),
        "EC PRIVATE KEY" => p256::SecretKey::from_sec1_der(&der)
            .map(KeyPair::P256)
            .or_else(|_| p384::SecretKey::from_sec1_der(&der).map(KeyPair::P384))
            .map_err(|_| "Only P-256 and P-384 EC keys can sign here.".to_owned()),
        "OPENSSH PRIVATE KEY" => from_openssh(&der),
        _ => Err(NOT_RECOGNISED.into()),
    }
}

fn from_pkcs8(der: &[u8]) -> Result<KeyPair, String> {
    use der::Decode;
    let info = pkcs8::PrivateKeyInfoRef::from_der(der)
        .map_err(|_| damaged("it is not a valid PKCS#8 private key"))?;
    // The key types: rsaEncryption, id-ecPublicKey and id-Ed25519.
    match info.algorithm.oid.to_string().as_str() {
        "1.2.840.113549.1.1.1" => rsa::PrivateKey::from_pkcs8_der(der)
            .map(|k| KeyPair::Rsa(Box::new(k)))
            .map_err(|_| damaged("it is not a valid RSA private key")),
        "1.2.840.10045.2.1" => p256::SecretKey::from_pkcs8_der(der)
            .map(KeyPair::P256)
            .or_else(|_| p384::SecretKey::from_pkcs8_der(der).map(KeyPair::P384))
            .map_err(|_| "Only P-256 and P-384 EC keys can sign here.".to_owned()),
        "1.3.101.112" => ed25519_dalek::SigningKey::from_pkcs8_der(der)
            .map(KeyPair::Ed25519)
            .map_err(|_| damaged("it is not a valid Ed25519 private key")),
        _ => Err("Only RSA, P-256, P-384 and Ed25519 keys can sign here.".into()),
    }
}

fn from_openssh(der: &[u8]) -> Result<KeyPair, String> {
    use ssh_key::private::{EcdsaKeypair, KeypairData};
    let bad = || damaged("it is not a valid OpenSSH private key");
    let key = ssh_key::PrivateKey::from_bytes(der).map_err(|_| bad())?;
    match key.key_data() {
        KeypairData::Encrypted(_) => Err(ENCRYPTED.into()),
        KeypairData::Rsa(pair) => rsa::PrivateKey::try_from(pair)
            .map(|k| KeyPair::Rsa(Box::new(k)))
            .map_err(|_| bad()),
        KeypairData::Ecdsa(EcdsaKeypair::NistP256 { private, .. }) => {
            p256::SecretKey::from_slice(private.as_slice())
                .map(KeyPair::P256)
                .map_err(|_| bad())
        }
        KeypairData::Ecdsa(EcdsaKeypair::NistP384 { private, .. }) => {
            p384::SecretKey::from_slice(private.as_slice())
                .map(KeyPair::P384)
                .map_err(|_| bad())
        }
        KeypairData::Ed25519(pair) => Ok(KeyPair::Ed25519(ed25519_dalek::SigningKey::from_bytes(
            &pair.private.to_bytes(),
        ))),
        _ => Err("Only RSA, P-256, P-384 and Ed25519 keys can sign here.".into()),
    }
}

fn from_jwk(jwk: &Value) -> Result<KeyPair, String> {
    let kty = jwk
        .get("kty")
        .and_then(Value::as_str)
        .ok_or(NOT_RECOGNISED)?;
    if kty == "oct" {
        return Err("This JWK is a shared secret (`oct`). It signs with the HS algorithms: paste its `k` value there as Base64url.".into());
    }
    if jwk.get("d").is_none() {
        return Err(PUBLIC.into());
    }
    let part = |name: &str| -> Result<Zeroizing<Vec<u8>>, String> {
        let text = jwk
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| damaged(&format!("the JWK has no `{name}`")))?;
        base64::decode(text, Alphabet::UrlSafe)
            .map(Zeroizing::new)
            .map_err(|_| damaged(&format!("`{name}` is not Base64url")))
    };
    let crv = jwk.get("crv").and_then(Value::as_str).unwrap_or_default();
    let bad = || damaged("its private part is not valid");
    let pair = match (kty, crv) {
        ("RSA", _) => {
            let number =
                |name: &str| part(name).map(|bytes| BoxedUint::from_be_slice_vartime(&bytes));
            let primes = if jwk.get("p").is_some() {
                vec![number("p")?, number("q")?]
            } else {
                Vec::new()
            };
            let key =
                rsa::PrivateKey::from_components(number("n")?, number("e")?, number("d")?, primes)
                    .map_err(|_| damaged("its numbers do not belong together"))?;
            return Ok(KeyPair::Rsa(Box::new(key)));
        }
        ("EC", "P-256") => {
            KeyPair::P256(p256::SecretKey::from_slice(&part("d")?).map_err(|_| bad())?)
        }
        ("EC", "P-384") => {
            KeyPair::P384(p384::SecretKey::from_slice(&part("d")?).map_err(|_| bad())?)
        }
        ("OKP", "Ed25519") => {
            let d = part("d")?;
            let seed: &[u8; 32] = d.as_slice().try_into().map_err(|_| bad())?;
            KeyPair::Ed25519(ed25519_dalek::SigningKey::from_bytes(seed))
        }
        _ => return Err("Only RSA, P-256, P-384 and Ed25519 keys can sign here.".into()),
    };
    // A public half from another key would give tokens that fail with the public key it names.
    let matches = match (PublicKey::from_jwk(jwk).map_err(|e| e.to_string())?, &pair) {
        (PublicKey::P256(public), KeyPair::P256(key)) => key.public_key() == public,
        (PublicKey::P384(public), KeyPair::P384(key)) => key.public_key() == public,
        (PublicKey::Ed25519(public), KeyPair::Ed25519(key)) => key.verifying_key() == public,
        _ => false,
    };
    if !matches {
        return Err(damaged(
            "its public and private parts do not belong together",
        ));
    }
    Ok(pair)
}
