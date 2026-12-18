//! JSON Web Tokens: decoding, the time claims, and checking signatures offline.
//!
//! Only signed tokens in compact form are read. Nothing here creates or signs a token.
//!
//! - `parse`: splitting a token into its parts and decoding them.
//! - `claims`: the time claims and whether the token is current.
//! - `key`: the secret or public key to check with, and JWK Set selection.
//! - `verify`: the algorithms and the signature check.

mod claims;
mod key;
mod parse;
mod verify;

pub use claims::{ClaimNote, Validity, claim_note, time_claim, validity};
pub use key::{Candidate, Key, PublicKeys, SecretEncoding, choose, read_public, secret_bytes};
pub use parse::{ParseError, Part, Token, clean, parse};
pub use verify::{Algorithm, Hash, KeyInput, KeyKind, Outcome, check, verify};

#[cfg(test)]
mod tests;
