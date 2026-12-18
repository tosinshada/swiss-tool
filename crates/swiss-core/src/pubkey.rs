//! Public keys from the forms people paste: SubjectPublicKeyInfo (`PUBLIC KEY`), PKCS#1
//! (`RSA PUBLIC KEY`), a certificate, or a JSON Web Key. Used by the JWT tool to check signatures
//! and by the certificate viewer to describe keys.

use std::fmt;

use der::Decode;
use der::asn1::ObjectIdentifier;
use rune_json::Value;
use spki::SubjectPublicKeyInfoRef;

use crate::base64::{self, Alphabet};
use crate::pem;

const RSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.1");
const RSA_PSS: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.113549.1.1.10");
const DSA: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10040.4.1");
const EC: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.2.1");
const P256: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.3.1.7");
const P384: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.132.0.34");
const P521: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.132.0.35");
const SECP256K1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.132.0.10");
const ED25519: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.112");
const ED448: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.113");
const X25519: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.110");
const X448: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.111");

/// The smallest and largest RSA keys accepted for checking signatures.
const RSA_BITS: std::ops::RangeInclusive<usize> = 1024..=16384;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicKey {
    /// Modulus and exponent, big-endian without leading zeros. Kept raw so keys of any size can
    /// be described; see [`PublicKey::rsa`] to check signatures.
    Rsa {
        n: Vec<u8>,
        e: Vec<u8>,
    },
    P256(p256::PublicKey),
    P384(p384::PublicKey),
    Ed25519(ed25519_dalek::VerifyingKey),
    /// A key this app can describe but not use, such as `EC P-521` or `Ed448`.
    Other {
        name: String,
    },
}

/// Why some text is not a public key the app can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyError {
    /// Not PEM, a certificate or a JWK.
    NotRecognised,
    /// A JWK of type `oct`: a shared secret, not a public key.
    SharedSecret,
    /// A key type or curve the app does not support.
    Unsupported(String),
    /// Recognised, but damaged.
    Invalid(String),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyError::NotRecognised => f.write_str(
                "This is not a key the app can read. Paste a PEM public key, a PEM certificate, a JWK or a JWK Set.",
            ),
            KeyError::SharedSecret => {
                f.write_str("This JWK is a shared secret (`oct`). Choose Secret and paste its `k` value as Base64url.")
            }
            KeyError::Unsupported(what) => write!(f, "{what} keys are not supported."),
            KeyError::Invalid(why) => write!(f, "The key is damaged: {why}."),
        }
    }
}

impl std::error::Error for KeyError {}

impl PublicKey {
    /// "RSA 2048-bit", "EC P-256", "Ed25519".
    pub fn describe(&self) -> String {
        match self {
            PublicKey::Rsa { .. } => format!("RSA {}-bit", self.bits()),
            PublicKey::P256(_) => "EC P-256".to_owned(),
            PublicKey::P384(_) => "EC P-384".to_owned(),
            PublicKey::Ed25519(_) => "Ed25519".to_owned(),
            PublicKey::Other { name } => name.clone(),
        }
    }

    /// The key size in bits: the modulus for RSA, the curve size otherwise.
    pub fn bits(&self) -> usize {
        match self {
            PublicKey::Rsa { n, .. } => match n.first() {
                Some(top) => n.len() * 8 - top.leading_zeros() as usize,
                None => 0,
            },
            PublicKey::P256(_) | PublicKey::Ed25519(_) => 256,
            PublicKey::P384(_) => 384,
            PublicKey::Other { .. } => 0,
        }
    }

    /// The RSA key, for checking signatures; `None` for other key types or unusable sizes.
    pub fn rsa(&self) -> Option<rsa::PublicKey> {
        let PublicKey::Rsa { n, e } = self else {
            return None;
        };
        let n = rsa::BoxedUint::from_be_slice_vartime(n);
        let e = rsa::BoxedUint::from_be_slice_vartime(e);
        rsa::PublicKey::new_with_size_limits(n, e, RSA_BITS).ok()
    }

    /// From SubjectPublicKeyInfo DER.
    pub fn from_spki_der(der: &[u8]) -> Result<PublicKey, KeyError> {
        let spki = SubjectPublicKeyInfoRef::from_der(der)
            .map_err(|_| KeyError::Invalid("not a SubjectPublicKeyInfo".into()))?;
        let bits = spki.subject_public_key.raw_bytes();
        let oid = spki.algorithm.oid;
        if oid == RSA {
            return PublicKey::from_pkcs1_der(bits);
        }
        if oid == EC {
            let curve = spki.algorithm.parameters_oid().ok();
            return match curve {
                Some(c) if c == P256 => p256::PublicKey::from_sec1_bytes(bits)
                    .map(PublicKey::P256)
                    .map_err(|_| KeyError::Invalid("not a point on P-256".into())),
                Some(c) if c == P384 => p384::PublicKey::from_sec1_bytes(bits)
                    .map(PublicKey::P384)
                    .map_err(|_| KeyError::Invalid("not a point on P-384".into())),
                Some(c) if c == P521 => Ok(other("EC P-521")),
                Some(c) if c == SECP256K1 => Ok(other("EC secp256k1")),
                Some(c) => Ok(other(&format!("EC ({c})"))),
                None => Ok(other("EC")),
            };
        }
        if oid == ED25519 {
            let bytes: [u8; 32] = bits
                .try_into()
                .map_err(|_| KeyError::Invalid("an Ed25519 key is 32 bytes".into()))?;
            return ed25519_dalek::VerifyingKey::from_bytes(&bytes)
                .map(PublicKey::Ed25519)
                .map_err(|_| KeyError::Invalid("not a valid Ed25519 point".into()));
        }
        let name = match oid {
            o if o == RSA_PSS => "RSA-PSS".to_owned(),
            o if o == DSA => "DSA".to_owned(),
            o if o == ED448 => "Ed448".to_owned(),
            o if o == X25519 => "X25519".to_owned(),
            o if o == X448 => "X448".to_owned(),
            o => format!("Unknown key type ({o})"),
        };
        Ok(PublicKey::Other { name })
    }

    /// From a PKCS#1 `RSAPublicKey` DER.
    pub fn from_pkcs1_der(der: &[u8]) -> Result<PublicKey, KeyError> {
        let key = pkcs1::RsaPublicKey::<der::asn1::UintRef<'_>>::from_der(der)
            .map_err(|_| KeyError::Invalid("not an RSA public key".into()))?;
        Ok(PublicKey::Rsa {
            n: trim(key.modulus.as_bytes()),
            e: trim(key.public_exponent.as_bytes()),
        })
    }

    /// The public key inside a DER certificate.
    pub fn from_certificate_der(der: &[u8]) -> Result<PublicKey, KeyError> {
        let (_, cert) = x509_parser::parse_x509_certificate(der)
            .map_err(|_| KeyError::Invalid("not a certificate".into()))?;
        PublicKey::from_spki_der(cert.public_key().raw)
    }

    /// From the first `PUBLIC KEY`, `RSA PUBLIC KEY` or `CERTIFICATE` block in `text`.
    pub fn from_pem(text: &str) -> Result<PublicKey, KeyError> {
        for block in pem::blocks(text) {
            let parse = match block.label.as_str() {
                "PUBLIC KEY" => PublicKey::from_spki_der,
                "RSA PUBLIC KEY" => PublicKey::from_pkcs1_der,
                "CERTIFICATE" => PublicKey::from_certificate_der,
                _ => continue,
            };
            let der = block
                .der
                .map_err(|_| KeyError::Invalid(format!("the {} block is damaged", block.label)))?;
            return parse(&der);
        }
        Err(KeyError::NotRecognised)
    }

    /// From a JSON Web Key object. Private members (`d` and the rest) are ignored.
    pub fn from_jwk(jwk: &Value) -> Result<PublicKey, KeyError> {
        let member = |name: &str| -> Result<Vec<u8>, KeyError> {
            let text = jwk
                .get(name)
                .and_then(Value::as_str)
                .ok_or_else(|| KeyError::Invalid(format!("the JWK has no `{name}`")))?;
            base64::decode(text, Alphabet::UrlSafe)
                .map_err(|_| KeyError::Invalid(format!("`{name}` is not Base64url")))
        };
        let kty = jwk
            .get("kty")
            .and_then(Value::as_str)
            .ok_or(KeyError::NotRecognised)?;
        match kty {
            "RSA" => Ok(PublicKey::Rsa {
                n: trim(&member("n")?),
                e: trim(&member("e")?),
            }),
            "EC" => {
                let crv = jwk.get("crv").and_then(Value::as_str).unwrap_or_default();
                let (x, y) = (member("x")?, member("y")?);
                let point = [&[4u8][..], &x, &y].concat();
                match crv {
                    "P-256" => p256::PublicKey::from_sec1_bytes(&point)
                        .map(PublicKey::P256)
                        .map_err(|_| KeyError::Invalid("not a point on P-256".into())),
                    "P-384" => p384::PublicKey::from_sec1_bytes(&point)
                        .map(PublicKey::P384)
                        .map_err(|_| KeyError::Invalid("not a point on P-384".into())),
                    other => Err(KeyError::Unsupported(format!("EC {other}"))),
                }
            }
            "OKP" => {
                let crv = jwk.get("crv").and_then(Value::as_str).unwrap_or_default();
                if crv != "Ed25519" {
                    return Err(KeyError::Unsupported(crv.to_owned()));
                }
                let bytes: [u8; 32] = member("x")?
                    .try_into()
                    .map_err(|_| KeyError::Invalid("an Ed25519 key is 32 bytes".into()))?;
                ed25519_dalek::VerifyingKey::from_bytes(&bytes)
                    .map(PublicKey::Ed25519)
                    .map_err(|_| KeyError::Invalid("not a valid Ed25519 point".into()))
            }
            "oct" => Err(KeyError::SharedSecret),
            other => Err(KeyError::Unsupported(other.to_owned())),
        }
    }
}

fn other(name: &str) -> PublicKey {
    PublicKey::Other {
        name: name.to_owned(),
    }
}

fn trim(bytes: &[u8]) -> Vec<u8> {
    let start = bytes.iter().position(|b| *b != 0).unwrap_or(bytes.len());
    bytes[start..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(path: &str) -> String {
        std::fs::read_to_string(format!(
            "{}/tests/fixtures/{path}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    fn jwk(path: &str) -> Value {
        rune_json::parse(&fixture(path)).unwrap().root().to_value()
    }

    #[test]
    fn each_key_in_pem_and_jwk_is_the_same_key() {
        for (name, description) in [
            ("rsa-2048", "RSA 2048-bit"),
            ("ec-p256", "EC P-256"),
            ("ec-p384", "EC P-384"),
            ("ed25519", "Ed25519"),
        ] {
            let from_pem =
                PublicKey::from_pem(&fixture(&format!("keys/{name}-test.pub.pem"))).unwrap();
            let from_jwk =
                PublicKey::from_jwk(&jwk(&format!("keys/{name}-test.jwk.json"))).unwrap();
            assert_eq!(from_pem, from_jwk, "{name}");
            assert_eq!(from_pem.describe(), description);
        }
    }

    #[test]
    fn pkcs1_and_certificate_forms() {
        let spki = PublicKey::from_pem(&fixture("keys/rsa-2048-test.pub.pem")).unwrap();
        let pkcs1 = PublicKey::from_pem(&fixture("keys/rsa-2048-test.pkcs1.pub.pem")).unwrap();
        let cert = PublicKey::from_pem(&fixture("certs/leaf-test.cert.pem")).unwrap();
        assert_eq!(spki, pkcs1);
        assert_eq!(spki, cert);
        assert!(spki.rsa().is_some());
    }

    #[test]
    fn ec_certificate_key() {
        let key = PublicKey::from_pem(&fixture("certs/ec-p256-test.cert.pem")).unwrap();
        assert_eq!(key.describe(), "EC P-256");
    }

    #[test]
    fn unreadable_text() {
        assert_eq!(PublicKey::from_pem("hello"), Err(KeyError::NotRecognised));
        let private = fixture("keys/rsa-2048-test.key.pem");
        assert_eq!(PublicKey::from_pem(&private), Err(KeyError::NotRecognised));
    }

    #[test]
    fn oct_jwk_is_a_shared_secret() {
        let value = rune_json::parse(r#"{"kty":"oct","k":"AyM1SysPpbyDfgZld3umj1qzKObwVMkoqQ-EstJQLr_T-1qS0gZH75aKtMN3Yj0iPS4hcgUuTwjAzZr1Z9CAow"}"#)
            .unwrap()
            .root()
            .to_value();
        assert_eq!(PublicKey::from_jwk(&value), Err(KeyError::SharedSecret));
    }

    #[test]
    fn unsupported_curve() {
        let value = rune_json::parse(r#"{"kty":"EC","crv":"P-521","x":"AA","y":"AA"}"#)
            .unwrap()
            .root()
            .to_value();
        assert_eq!(
            PublicKey::from_jwk(&value),
            Err(KeyError::Unsupported("EC P-521".into()))
        );
    }
}
