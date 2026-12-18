//! Making key pairs and secrets from the operating system's random source.

use std::fmt;

use getrandom::SysRng;
use zeroize::Zeroizing;

use super::{KeyError, KeyType, failed};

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
}
