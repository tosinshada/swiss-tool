//! Makes key pairs and random secrets from the operating system's random source, and writes
//! them as PEM (PKCS#8 and SubjectPublicKeyInfo), OpenSSH or JSON Web Keys.
//!
//! Private material is held in types that wipe themselves on drop, and private text is returned
//! as `Zeroizing<String>`.
//!
//! - `generate`: new key pairs and secrets.
//! - `export`: PEM, OpenSSH and JWK text, and the thumbprint used as `kid`.
//! - `secret`: a secret as hex or Base64.

use std::fmt;

mod export;
mod generate;
mod secret;

pub use export::thumbprint;
pub use generate::{Generated, KeyPair, generate};
pub use secret::{SECRET_FILE_NAME, secret_text};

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
