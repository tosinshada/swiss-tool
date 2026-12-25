//! JSON Web Tokens: decoding, the time claims, checking signatures, and
//! creating signed tokens, all offline.
//!
//! Only signed tokens in compact form are read.
//!
//! - `parse`: splitting a token into its parts and decoding them.
//! - `claims`: the time claims and whether the token is current.
//! - `key`: the secret or public key to check with, and JWK Set selection.
//! - `verify`: the algorithms and the signature check.
//! - `private`: reading a private key to sign with.
//! - `sign`: the claims, the header and the signature of a new token.

mod claims;
mod key;
mod parse;
mod private;
mod sign;
mod verify;

pub use claims::{ClaimNote, Validity, claim_note, time_claim, validity};
pub use key::{Candidate, Key, PublicKeys, SecretEncoding, choose, read_public, secret_bytes};
pub use parse::{ParseError, Part, Token, clean, parse};
pub use sign::{
    ALGORITHMS, SigningKey, claims, create, describe, header, read_signing_key, set_times, weakness,
};
pub use verify::{Algorithm, Hash, KeyInput, KeyKind, Outcome, check, verify};

#[cfg(test)]
mod sign_tests;
#[cfg(test)]
mod tests;
