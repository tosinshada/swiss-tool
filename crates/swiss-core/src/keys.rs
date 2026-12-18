//! Makes key pairs and random secrets from the operating system's random source, and writes
//! them as PEM (PKCS#8 and SubjectPublicKeyInfo), OpenSSH or JSON Web Keys.
//!
//! Private material is held in types that wipe themselves on drop, and private text is returned
//! as `Zeroizing<String>`.

use std::fmt;

use der::Decode;
use der::pem::LineEnding;
use getrandom::SysRng;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::base64::{self, Alphabet};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KeyType {
    #[default]
    Rsa,
    Ec,
    Ed25519,
    Secret,
}

impl KeyType {
    pub const ALL: [KeyType; 4] = [KeyType::Rsa, KeyType::Ec, KeyType::Ed25519, KeyType::Secret];

    pub fn label(self) -> &'static str {
        match self {
            KeyType::Rsa => "RSA",
            KeyType::Ec => "EC",
            KeyType::Ed25519 => "Ed25519",
            KeyType::Secret => "Secret",
        }
    }

    /// The sizes offered, in bits: RSA modulus, EC curve or secret length. Empty for Ed25519.
    pub fn sizes(self) -> &'static [u16] {
        match self {
            KeyType::Rsa => &[2048, 3072, 4096],
            KeyType::Ec => &[256, 384],
            KeyType::Ed25519 => &[],
            KeyType::Secret => &[128, 256, 512],
        }
    }

    /// The size selected when the type is chosen.
    pub fn default_size(self) -> u16 {
        match self {
            KeyType::Rsa => 3072,
            KeyType::Ec | KeyType::Secret => 256,
            KeyType::Ed25519 => 255,
        }
    }

    /// "3072 bits", "P-256".
    pub fn size_label(self, bits: u16) -> String {
        match self {
            KeyType::Ec => format!("P-{bits}"),
            _ => format!("{bits} bits"),
        }
    }

    pub fn formats(self) -> &'static [Format] {
        match self {
            KeyType::Secret => &[Format::Hex, Format::Base64],
            _ => &[Format::Pem, Format::OpenSsh, Format::Jwk],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Format {
    #[default]
    Pem,
    OpenSsh,
    Jwk,
    Hex,
    Base64,
}

impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Format::Pem => "PEM (PKCS#8)",
            Format::OpenSsh => "OpenSSH",
            Format::Jwk => "JWK",
            Format::Hex => "Hex",
            Format::Base64 => "Base64",
        }
    }
}

/// A generated key pair. Each variant wipes its private key on drop.
pub enum KeyPair {
    Rsa(Box<rsa::PrivateKey>),
    P256(p256::SecretKey),
    P384(p384::SecretKey),
    Ed25519(ed25519_dalek::SigningKey),
}

impl fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "KeyPair({})", self.describe())
    }
}

/// What Generate made.
#[derive(Debug)]
// One is made per Generate and moved a few times, so boxing the pair would gain nothing.
#[allow(clippy::large_enum_variant)]
pub enum Generated {
    Pair(KeyPair),
    Secret(Zeroizing<Vec<u8>>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyError(pub String);

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn failed(what: &str) -> KeyError {
    KeyError(format!("The key could not be {what}. Try again."))
}

fn random_bytes(len: usize) -> Result<Zeroizing<Vec<u8>>, KeyError> {
    let mut bytes = Zeroizing::new(vec![0u8; len]);
    getrandom::fill(&mut bytes).map_err(|_| KeyError("The system random source failed.".into()))?;
    Ok(bytes)
}

/// Makes a new key or secret. RSA 4096 takes seconds: call it off the UI thread.
pub fn generate(kind: KeyType, bits: u16) -> Result<Generated, KeyError> {
    let unsupported = || KeyError(format!("{} {bits} is not offered.", kind.label()));
    match kind {
        KeyType::Rsa => {
            if !kind.sizes().contains(&bits) {
                return Err(unsupported());
            }
            let key =
                rsa::PrivateKey::new(&mut SysRng, usize::from(bits)).map_err(|_| failed("made"))?;
            Ok(Generated::Pair(KeyPair::Rsa(Box::new(key))))
        }
        KeyType::Ec => {
            // A random scalar is valid unless it is zero or not below the group order, which
            // happens with negligible probability; try again if it does.
            for _ in 0..8 {
                let pair = match bits {
                    256 => {
                        let bytes = random_bytes(32)?;
                        p256::SecretKey::from_slice(&bytes).ok().map(KeyPair::P256)
                    }
                    384 => {
                        let bytes = random_bytes(48)?;
                        p384::SecretKey::from_slice(&bytes).ok().map(KeyPair::P384)
                    }
                    _ => return Err(unsupported()),
                };
                if let Some(pair) = pair {
                    return Ok(Generated::Pair(pair));
                }
            }
            Err(failed("made"))
        }
        KeyType::Ed25519 => {
            let seed = random_bytes(32)?;
            let seed: &[u8; 32] = seed.as_slice().try_into().map_err(|_| failed("made"))?;
            Ok(Generated::Pair(KeyPair::Ed25519(
                ed25519_dalek::SigningKey::from_bytes(seed),
            )))
        }
        KeyType::Secret => {
            if !kind.sizes().contains(&bits) {
                return Err(unsupported());
            }
            Ok(Generated::Secret(random_bytes(usize::from(bits / 8))?))
        }
    }
}

/// A secret as lower-case hex or standard padded Base64.
pub fn secret_text(bytes: &[u8], format: Format) -> Zeroizing<String> {
    Zeroizing::new(match format {
        Format::Base64 => base64::encode(bytes, Alphabet::Standard),
        _ => bytes.iter().map(|b| format!("{b:02x}")).collect(),
    })
}

fn b64url(bytes: &[u8]) -> String {
    base64::encode(bytes, Alphabet::UrlSafe)
}

/// Big-endian bytes without leading zeros, as JWK integers are written.
fn minimal(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|&b| b != 0)
        .unwrap_or(bytes.len().saturating_sub(1));
    &bytes[start..]
}

/// The JWK members of a public key, in the order they are shown, and the required members in
/// lexicographic order for the RFC 7638 thumbprint.
struct PublicJwk {
    members: Vec<(&'static str, String)>,
    required: Vec<(&'static str, String)>,
}

fn object(members: &[(&str, String)], pretty: bool) -> String {
    if pretty {
        let lines: Vec<String> = members
            .iter()
            .map(|(k, v)| format!("  \"{k}\": \"{v}\""))
            .collect();
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    } else {
        let parts: Vec<String> = members
            .iter()
            .map(|(k, v)| format!("\"{k}\":\"{v}\""))
            .collect();
        format!("{{{}}}", parts.join(","))
    }
}

/// The RFC 7638 thumbprint of a JWK given by its required members, in lexicographic order.
pub fn thumbprint(required: &[(&str, String)]) -> String {
    b64url(&Sha256::digest(object(required, false).as_bytes()))
}

impl KeyPair {
    pub fn kind(&self) -> KeyType {
        match self {
            KeyPair::Rsa(_) => KeyType::Rsa,
            KeyPair::P256(_) | KeyPair::P384(_) => KeyType::Ec,
            KeyPair::Ed25519(_) => KeyType::Ed25519,
        }
    }

    pub fn bits(&self) -> u16 {
        match self {
            KeyPair::Rsa(key) => {
                use rsa::traits::PublicKeyParts;
                key.size() as u16 * 8
            }
            KeyPair::P256(_) => 256,
            KeyPair::P384(_) => 384,
            KeyPair::Ed25519(_) => 255,
        }
    }

    /// "RSA 3072", "EC P-256", "Ed25519".
    pub fn describe(&self) -> String {
        match self {
            KeyPair::Rsa(_) => format!("RSA {}", self.bits()),
            KeyPair::P256(_) => "EC P-256".to_owned(),
            KeyPair::P384(_) => "EC P-384".to_owned(),
            KeyPair::Ed25519(_) => "Ed25519".to_owned(),
        }
    }

    fn spki_der(&self) -> Result<Vec<u8>, KeyError> {
        use pkcs8::EncodePublicKey;
        let doc = match self {
            KeyPair::Rsa(key) => key.to_public_key().to_public_key_der(),
            KeyPair::P256(key) => key.public_key().to_public_key_der(),
            KeyPair::P384(key) => key.public_key().to_public_key_der(),
            KeyPair::Ed25519(key) => key.verifying_key().to_public_key_der(),
        };
        doc.map(|d| d.as_bytes().to_vec())
            .map_err(|_| failed("written"))
    }

    fn ssh(&self) -> Result<ssh_key::PrivateKey, KeyError> {
        use ssh_key::private::{EcdsaKeypair, Ed25519Keypair, KeypairData, RsaKeypair};
        let data: KeypairData = match self {
            KeyPair::Rsa(key) => RsaKeypair::try_from(key.as_ref())
                .map_err(|_| failed("written"))?
                .into(),
            KeyPair::P256(key) => {
                use p256::elliptic_curve::sec1::ToSec1Point;
                EcdsaKeypair::NistP256 {
                    public: key.public_key().to_sec1_point(false),
                    private: key.clone().into(),
                }
                .into()
            }
            KeyPair::P384(key) => {
                use p384::elliptic_curve::sec1::ToSec1Point;
                EcdsaKeypair::NistP384 {
                    public: key.public_key().to_sec1_point(false),
                    private: key.clone().into(),
                }
                .into()
            }
            KeyPair::Ed25519(key) => Ed25519Keypair::from(key).into(),
        };
        ssh_key::PrivateKey::new(data, "").map_err(|_| failed("written"))
    }

    fn public_jwk(&self) -> Result<PublicJwk, KeyError> {
        let s = |v: &str| v.to_owned();
        Ok(match self {
            KeyPair::Rsa(_) => {
                let spki = self.spki_der()?;
                let crate::pubkey::PublicKey::Rsa { n, e } =
                    crate::pubkey::PublicKey::from_spki_der(&spki)
                        .map_err(|_| failed("written"))?
                else {
                    return Err(failed("written"));
                };
                let (n, e) = (b64url(&n), b64url(&e));
                PublicJwk {
                    members: vec![("kty", s("RSA")), ("n", n.clone()), ("e", e.clone())],
                    required: vec![("e", e), ("kty", s("RSA")), ("n", n)],
                }
            }
            KeyPair::P256(_) | KeyPair::P384(_) => {
                let (crv, point) = match self {
                    KeyPair::P256(key) => {
                        use p256::elliptic_curve::sec1::ToSec1Point;
                        (
                            "P-256",
                            key.public_key().to_sec1_point(false).as_bytes().to_vec(),
                        )
                    }
                    KeyPair::P384(key) => {
                        use p384::elliptic_curve::sec1::ToSec1Point;
                        (
                            "P-384",
                            key.public_key().to_sec1_point(false).as_bytes().to_vec(),
                        )
                    }
                    _ => unreachable!(),
                };
                let len = (point.len() - 1) / 2;
                let (x, y) = (b64url(&point[1..1 + len]), b64url(&point[1 + len..]));
                PublicJwk {
                    members: vec![
                        ("kty", s("EC")),
                        ("crv", s(crv)),
                        ("x", x.clone()),
                        ("y", y.clone()),
                    ],
                    required: vec![("crv", s(crv)), ("kty", s("EC")), ("x", x), ("y", y)],
                }
            }
            KeyPair::Ed25519(key) => {
                let x = b64url(key.verifying_key().as_bytes());
                PublicJwk {
                    members: vec![("kty", s("OKP")), ("crv", s("Ed25519")), ("x", x.clone())],
                    required: vec![("crv", s("Ed25519")), ("kty", s("OKP")), ("x", x)],
                }
            }
        })
    }

    /// The public JWK's RFC 7638 thumbprint, used as its `kid`.
    pub fn kid(&self) -> Result<String, KeyError> {
        Ok(thumbprint(&self.public_jwk()?.required))
    }

    /// The public key in `format`.
    pub fn public_text(&self, format: Format) -> Result<String, KeyError> {
        match format {
            Format::OpenSsh => {
                let line = self
                    .ssh()?
                    .public_key()
                    .to_openssh()
                    .map_err(|_| failed("written"))?;
                Ok(format!("{}\n", line.trim_end()))
            }
            Format::Jwk => {
                let jwk = self.public_jwk()?;
                let kid = thumbprint(&jwk.required);
                let mut members = jwk.members;
                members.insert(1, ("kid", kid));
                Ok(object(&members, true))
            }
            _ => Ok(crate::pem::encode("PUBLIC KEY", &self.spki_der()?)),
        }
    }

    /// The private key in `format`.
    pub fn private_text(&self, format: Format) -> Result<Zeroizing<String>, KeyError> {
        match format {
            Format::OpenSsh => self
                .ssh()?
                .to_openssh(ssh_key::LineEnding::LF)
                .map_err(|_| failed("written")),
            Format::Jwk => {
                let jwk = self.public_jwk()?;
                let kid = thumbprint(&jwk.required);
                let mut members = jwk.members;
                members.insert(1, ("kid", kid));
                let private: Vec<(&'static str, Zeroizing<String>)> = match self {
                    KeyPair::Rsa(key) => {
                        use rsa::pkcs1::EncodeRsaPrivateKey;
                        let der = key.to_pkcs1_der().map_err(|_| failed("written"))?;
                        let k = pkcs1::RsaPrivateKey::<der::asn1::UintRef<'_>>::from_der(
                            der.as_bytes(),
                        )
                        .map_err(|_| failed("written"))?;
                        let part = |v: &[u8]| Zeroizing::new(b64url(minimal(v)));
                        vec![
                            ("d", part(k.private_exponent.as_bytes())),
                            ("p", part(k.prime1.as_bytes())),
                            ("q", part(k.prime2.as_bytes())),
                            ("dp", part(k.exponent1.as_bytes())),
                            ("dq", part(k.exponent2.as_bytes())),
                            ("qi", part(k.coefficient.as_bytes())),
                        ]
                    }
                    KeyPair::P256(key) => vec![("d", Zeroizing::new(b64url(&key.to_bytes())))],
                    KeyPair::P384(key) => vec![("d", Zeroizing::new(b64url(&key.to_bytes())))],
                    KeyPair::Ed25519(key) => {
                        vec![("d", Zeroizing::new(b64url(key.as_bytes())))]
                    }
                };
                let mut lines: Vec<Zeroizing<String>> = members
                    .iter()
                    .map(|(k, v)| Zeroizing::new(format!("  \"{k}\": \"{v}\"")))
                    .collect();
                lines.extend(
                    private
                        .iter()
                        .map(|(k, v)| Zeroizing::new(format!("  \"{k}\": \"{}\"", v.as_str()))),
                );
                let mut out = Zeroizing::new(String::from("{\n"));
                for (i, line) in lines.iter().enumerate() {
                    out.push_str(line);
                    out.push_str(if i + 1 < lines.len() { ",\n" } else { "\n" });
                }
                out.push_str("}\n");
                Ok(out)
            }
            _ => {
                use pkcs8::EncodePrivateKey;
                let pem = match self {
                    KeyPair::Rsa(key) => key.to_pkcs8_pem(LineEnding::LF),
                    KeyPair::P256(key) => key.to_pkcs8_pem(LineEnding::LF),
                    KeyPair::P384(key) => key.to_pkcs8_pem(LineEnding::LF),
                    KeyPair::Ed25519(key) => key.to_pkcs8_pem(LineEnding::LF),
                };
                pem.map_err(|_| failed("written"))
            }
        }
    }

    /// The name Save suggests: `id_ed25519`, `id_ed25519.pub`, `rsa-3072-private.pem`,
    /// `ed25519-public.json`.
    pub fn file_name(&self, format: Format, private: bool) -> String {
        let stem = match self.kind() {
            KeyType::Rsa => format!("rsa-{}", self.bits()),
            KeyType::Ec => format!("ec-p{}", self.bits()),
            _ => "ed25519".to_owned(),
        };
        let half = if private { "private" } else { "public" };
        match format {
            Format::OpenSsh => {
                let id = match self.kind() {
                    KeyType::Rsa => "id_rsa",
                    KeyType::Ec => "id_ecdsa",
                    _ => "id_ed25519",
                };
                if private {
                    id.to_owned()
                } else {
                    format!("{id}.pub")
                }
            }
            Format::Jwk => format!("{stem}-{half}.json"),
            _ => format!("{stem}-{half}.pem"),
        }
    }
}

/// The name Save suggests for a secret.
pub const SECRET_FILE_NAME: &str = "secret.txt";
