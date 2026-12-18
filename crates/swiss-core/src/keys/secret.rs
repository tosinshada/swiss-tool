//! Writing a random secret as text.

use zeroize::Zeroizing;

use crate::base64::{self, Alphabet};

use super::Format;

/// A secret as lower-case hex or standard padded Base64.
pub fn secret_text(bytes: &[u8], format: Format) -> Zeroizing<String> {
    Zeroizing::new(match format {
        Format::Base64 => base64::encode(bytes, Alphabet::Standard),
        _ => bytes.iter().map(|b| format!("{b:02x}")).collect(),
    })
}

/// The name Save suggests for a secret.
pub const SECRET_FILE_NAME: &str = "secret.txt";
