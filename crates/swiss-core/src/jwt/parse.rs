//! Splitting a compact token into its three parts and decoding them.

use std::fmt;
use std::ops::Range;

use rune_json::Value;

use crate::base64::{self, Alphabet, DecodeError};

/// One of a token's three parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Header,
    Payload,
    Signature,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Part::Header => "header",
            Part::Payload => "payload",
            Part::Signature => "signature",
        }
    }
}

/// A decoded token.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// The token without whitespace or `Bearer `.
    pub compact: String,
    /// Where each part sits in [`Self::compact`]. A missing signature is an empty range at the end.
    pub parts: [Range<usize>; 3],
    pub header: Value,
    pub payload: Value,
    pub signature: Vec<u8>,
}

impl Token {
    /// What the signature covers: the header and payload as written, with the dot between.
    pub fn signing_input(&self) -> &str {
        &self.compact[..self.parts[1].end]
    }

    /// The header's `alg`, if it is a string.
    pub fn alg(&self) -> Option<&str> {
        self.header.get("alg").and_then(Value::as_str)
    }

    /// The header's `kid`, if it is a string.
    pub fn kid(&self) -> Option<&str> {
        self.header.get("kid").and_then(Value::as_str)
    }

    /// "RS256 · JWT": the algorithm and type, as far as the header gives them.
    pub fn header_summary(&self) -> String {
        let typ = self.header.get("typ").and_then(Value::as_str);
        match (self.alg(), typ) {
            (Some(alg), Some(typ)) => format!("{alg} · {typ}"),
            (Some(alg), None) => alg.to_owned(),
            (None, Some(typ)) => typ.to_owned(),
            (None, None) => String::new(),
        }
    }

    /// "9 claims".
    pub fn payload_summary(&self) -> String {
        let n = self.payload.as_object().map_or(0, <[_]>::len);
        if n == 1 {
            "1 claim".to_owned()
        } else {
            format!("{n} claims")
        }
    }
}

/// Why some text is not a token the tool can decode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    /// Not two or three parts. `found` counts the parts.
    PartCount {
        found: usize,
    },
    /// Five parts: an encrypted token.
    Encrypted,
    /// A character outside Base64url. `position` counts characters of the token from 1.
    BadCharacter {
        part: Part,
        ch: char,
        position: usize,
    },
    /// Every character is allowed, but the part's length cannot be Base64url.
    BadLength {
        part: Part,
    },
    /// The header or payload is not a JSON object.
    NotObject {
        part: Part,
    },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => f.write_str("Paste a token to decode it."),
            ParseError::PartCount { found } => write!(
                f,
                "A token has three parts separated by dots. This input has {}.",
                count_word(*found)
            ),
            ParseError::Encrypted => f.write_str(
                "This is an encrypted token (JWE). Swiss Tool decodes only signed tokens.",
            ),
            ParseError::BadCharacter { part, ch, position } => write!(
                f,
                "The {} is not valid Base64url: character {position} of the token, `{}`, is not allowed.",
                part.name(),
                ch.escape_default()
            ),
            ParseError::BadLength { part } => write!(
                f,
                "The {} is not valid Base64url: it is cut short or has one character too many.",
                part.name()
            ),
            ParseError::NotObject { part } => {
                write!(f, "The {} is not a JSON object.", part.name())
            }
        }
    }
}

impl std::error::Error for ParseError {}

fn count_word(n: usize) -> String {
    const WORDS: [&str; 10] = [
        "none", "one part", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

/// The token in `input` without spaces, tabs, line breaks, a leading `Bearer ` or matching
/// quotes around it.
pub fn clean(input: &str) -> String {
    let mut rest = input.trim();
    loop {
        let before = rest;
        if let Some(prefix) = rest.get(..7)
            && prefix.eq_ignore_ascii_case("bearer ")
        {
            rest = rest[7..].trim();
        }
        for quote in ["\\\"", "\"", "'", "`"] {
            if let Some(inner) = rest.strip_prefix(quote).and_then(|r| r.strip_suffix(quote)) {
                rest = inner.trim();
                break;
            }
        }
        if rest == before {
            break;
        }
    }
    rest.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Decodes a token, ignoring what [`clean`] removes. Two parts are a token with no signature.
pub fn parse(input: &str) -> Result<Token, ParseError> {
    let compact = clean(input);
    if compact.is_empty() {
        return Err(ParseError::Empty);
    }
    let pieces: Vec<&str> = compact.split('.').collect();
    match pieces.len() {
        2 | 3 => {}
        5 => return Err(ParseError::Encrypted),
        found => return Err(ParseError::PartCount { found }),
    }
    let mut ranges = Vec::with_capacity(3);
    let mut start = 0;
    for piece in &pieces {
        ranges.push(start..start + piece.len());
        start += piece.len() + 1;
    }
    let end = compact.len();
    let signature = ranges.get(2).cloned().unwrap_or(end..end);
    let parts: [Range<usize>; 3] = [ranges[0].clone(), ranges[1].clone(), signature];
    let decode = |part: Part, range: &Range<usize>| decode_part(&compact, part, range);
    let header = decode(Part::Header, &parts[0])?;
    let payload = decode(Part::Payload, &parts[1])?;
    let signature = decode(Part::Signature, &parts[2])?;
    let header = json_object(&header).ok_or(ParseError::NotObject { part: Part::Header })?;
    let payload = json_object(&payload).ok_or(ParseError::NotObject {
        part: Part::Payload,
    })?;
    Ok(Token {
        compact,
        parts,
        header,
        payload,
        signature,
    })
}

fn decode_part(compact: &str, part: Part, range: &Range<usize>) -> Result<Vec<u8>, ParseError> {
    let text = &compact[range.clone()];
    // The token is ASCII up to any bad character, so a byte offset before it is a character
    // count.
    let chars_before = compact[..range.start].chars().count();
    for (i, ch) in text.chars().enumerate() {
        if !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_') {
            return Err(ParseError::BadCharacter {
                part,
                ch,
                position: chars_before + i + 1,
            });
        }
    }
    base64::decode(text, Alphabet::UrlSafe).map_err(|err| match err {
        DecodeError::InvalidCharacter { .. }
        | DecodeError::MisplacedPadding { .. }
        | DecodeError::WrongAlphabet { .. }
        | DecodeError::BadPadding
        | DecodeError::Incomplete => ParseError::BadLength { part },
    })
}

fn json_object(bytes: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(bytes).ok()?;
    let value = rune_json::parse(text).ok()?.root().to_value();
    value.as_object().is_some().then_some(value)
}
