//! Opens X.509 certificates from PEM text, DER files and PKCS#12 (`.pfx` / `.p12`) files, puts
//! them in chain order and describes each one as text for the certificate viewer.
//!
//! Private keys are only noticed: `open` sets [`Opened::has_private_key`] and drops the key. The
//! viewer never checks trust, revocation or signatures, and nothing here touches the network.
//!
//! - `open`: format detection and reading PEM, DER and PKCS#12.
//! - `chain`: ordering certificates from root to end certificate.
//! - `details`: a display model of plain strings, so the page only lays text out.

mod chain;
mod details;
mod open;

pub use chain::{Link, chain, end_position};
pub use details::{AltName, Details, Extension, Status, colon_hex, details, distinguished_name};
pub use open::{Format, MAX_BYTES, OpenError, Opened, has_pem_certificate, open};

#[cfg(test)]
mod tests;
