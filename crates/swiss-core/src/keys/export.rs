//! Writing key pairs as PEM, OpenSSH or JWK, and the RFC 7638 thumbprint.

use der::Decode;
use der::pem::LineEnding;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::base64::{self, Alphabet};

use super::{Format, KeyError, KeyPair, KeyType, failed};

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
