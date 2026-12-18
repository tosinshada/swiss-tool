//! Base64 encoding and decoding (RFC 4648), with errors written for people.
//!
//! Decoding is forgiving where it is safe to be: whitespace anywhere is ignored, padding is
//! optional, and unused bits in the last character are ignored. It is strict about the alphabet,
//! so a URL-safe string is never silently decoded as standard Base64.

mod inspect;

pub use inspect::{Content, ImageFormat, hex_dump, inspect, suggested_name};

use std::fmt;

use rune_base64::{STANDARD, URL_SAFE_NO_PAD};

/// Which 64 characters encode the data.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Alphabet {
    /// `+` and `/`, padded with `=` (RFC 4648 section 4).
    #[default]
    Standard,
    /// `-` and `_`, without padding (RFC 4648 section 5).
    UrlSafe,
}

impl Alphabet {
    pub fn name(self) -> &'static str {
        match self {
            Alphabet::Standard => "standard",
            Alphabet::UrlSafe => "URL-safe",
        }
    }

    pub fn other(self) -> Alphabet {
        match self {
            Alphabet::Standard => Alphabet::UrlSafe,
            Alphabet::UrlSafe => Alphabet::Standard,
        }
    }

    /// The 6-bit value of `c` in this alphabet.
    fn value(self, c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' if self == Alphabet::Standard => Some(62),
            b'/' if self == Alphabet::Standard => Some(63),
            b'-' if self == Alphabet::UrlSafe => Some(62),
            b'_' if self == Alphabet::UrlSafe => Some(63),
            _ => None,
        }
    }

    fn symbol(self, value: u8) -> u8 {
        match value {
            0..=25 => b'A' + value,
            26..=51 => b'a' + value - 26,
            52..=61 => b'0' + value - 52,
            62 if self == Alphabet::Standard => b'+',
            63 if self == Alphabet::Standard => b'/',
            62 => b'-',
            _ => b'_',
        }
    }
}

/// Encodes `bytes`: padded for [`Alphabet::Standard`], unpadded for [`Alphabet::UrlSafe`].
pub fn encode(bytes: &[u8], alphabet: Alphabet) -> String {
    match alphabet {
        Alphabet::Standard => STANDARD.encode(bytes),
        Alphabet::UrlSafe => URL_SAFE_NO_PAD.encode(bytes),
    }
}

/// Why some text is not Base64. Positions count characters from 1, including whitespace, so they
/// match what the person sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// A character outside the alphabet.
    InvalidCharacter { position: usize, ch: char },
    /// An `=` before the end.
    MisplacedPadding { position: usize },
    /// More than two `=`, or a number of `=` that does not fit the length.
    BadPadding,
    /// One character left over after groups of four: it cannot hold a whole byte.
    Incomplete,
    /// Not valid in the chosen alphabet, but valid in this one.
    WrongAlphabet { suggested: Alphabet },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::InvalidCharacter { position, ch } => {
                write!(
                    f,
                    "Character {position}, `{}`, is not valid Base64.",
                    Printable(*ch)
                )
            }
            DecodeError::MisplacedPadding { position } => write!(
                f,
                "Character {position}, `=`, is padding, which can only come at the end."
            ),
            DecodeError::BadPadding => {
                f.write_str("The `=` padding at the end does not match the length of the input.")
            }
            DecodeError::Incomplete => {
                f.write_str("The input is incomplete or has one character too many.")
            }
            DecodeError::WrongAlphabet { suggested } => {
                write!(f, "This looks like {} Base64.", suggested.name())
            }
        }
    }
}

impl std::error::Error for DecodeError {}

/// Shows control characters as their escape so an error message never contains them raw.
struct Printable(char);

impl fmt::Display for Printable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_control() {
            write!(f, "{}", self.0.escape_default())
        } else {
            write!(f, "{}", self.0)
        }
    }
}

/// Decodes `input` in `alphabet`, ignoring whitespace and accepting missing padding.
pub fn decode(input: &str, alphabet: Alphabet) -> Result<Vec<u8>, DecodeError> {
    match decode_strict(input, alphabet) {
        Ok(bytes) => Ok(bytes),
        Err(err @ DecodeError::InvalidCharacter { .. }) => {
            let other = alphabet.other();
            if decode_strict(input, other).is_ok() {
                Err(DecodeError::WrongAlphabet { suggested: other })
            } else {
                Err(err)
            }
        }
        Err(err) => Err(err),
    }
}

/// Whether `input` is non-empty Base64 in `alphabet`, by the same rules as [`decode`].
pub fn is_valid(input: &str, alphabet: Alphabet) -> bool {
    input.chars().any(|c| !c.is_whitespace()) && decode_strict(input, alphabet).is_ok()
}

fn decode_strict(input: &str, alphabet: Alphabet) -> Result<Vec<u8>, DecodeError> {
    // The symbols without whitespace and padding, each with its 1-based character position.
    let mut symbols: Vec<u8> = Vec::with_capacity(input.len());
    let mut padding = 0usize;
    for (index, ch) in input.chars().enumerate() {
        let position = index + 1;
        if ch.is_whitespace() {
            continue;
        }
        if ch == '=' {
            padding += 1;
            continue;
        }
        if padding > 0 {
            // A symbol after padding: the first `=` was in the wrong place.
            return Err(DecodeError::MisplacedPadding {
                position: misplaced_padding_position(input),
            });
        }
        let value = u8::try_from(ch)
            .ok()
            .and_then(|c| alphabet.value(c))
            .ok_or(DecodeError::InvalidCharacter { position, ch })?;
        symbols.push(value);
    }

    if symbols.len() % 4 == 1 {
        return Err(DecodeError::Incomplete);
    }
    if padding > 0 && (padding > 2 || !(symbols.len() + padding).is_multiple_of(4)) {
        return Err(DecodeError::BadPadding);
    }

    // Clear the unused low bits of the last symbol, which some encoders leave set.
    match symbols.len() % 4 {
        2 => {
            if let Some(last) = symbols.last_mut() {
                *last &= 0b11_0000;
            }
        }
        3 => {
            if let Some(last) = symbols.last_mut() {
                *last &= 0b11_1100;
            }
        }
        _ => {}
    }

    let text: Vec<u8> = symbols.iter().map(|&v| alphabet.symbol(v)).collect();
    let engine = match alphabet {
        Alphabet::Standard => rune_base64::STANDARD_NO_PAD,
        Alphabet::UrlSafe => URL_SAFE_NO_PAD,
    };
    // Every symbol is valid and canonical by now, so this cannot fail.
    engine.decode(&text).map_err(|_| DecodeError::Incomplete)
}

#[cold]
fn misplaced_padding_position(input: &str) -> usize {
    input
        .chars()
        .position(|c| c == '=')
        .map_or(0, |index| index + 1)
}

#[cfg(test)]
mod tests;
