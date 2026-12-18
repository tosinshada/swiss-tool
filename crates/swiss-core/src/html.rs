//! HTML character references: encoding text for HTML, and decoding named and numeric
//! references as the HTML Standard's tokenizer does in text.

use std::fmt::Write as _;

/// Encodes the five characters that matter in HTML text and attributes. With `non_ascii`, every
/// character above U+007F also becomes a hexadecimal reference, one per code point.
pub fn encode(text: &str, non_ascii: bool) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if non_ascii && !c.is_ascii() => {
                let _ = write!(out, "&#x{:X};", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// The result of decoding, with what the status line reports.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    /// References replaced with their characters.
    pub decoded: usize,
    /// Things shaped like `&name;` that are not references, left as they are.
    pub left: usize,
    /// The first of those.
    pub first_left: Option<String>,
}

/// Decodes named, decimal and hexadecimal references. Unknown names are left as they are.
pub fn decode(text: &str) -> Decoded {
    let bytes = text.as_bytes();
    let mut d = Decoded {
        text: String::with_capacity(text.len()),
        ..Decoded::default()
    };
    // Start of the text not yet copied to the output.
    let mut copied = 0;
    let mut i = 0;
    while let Some(offset) = memchr_amp(&bytes[i..]) {
        let at = i + offset;
        let reference = if bytes.get(at + 1) == Some(&b'#') {
            numeric(&bytes[at..])
        } else {
            named(&bytes[at..])
        };
        match reference {
            Reference::Decoded { len, text: chars } => {
                d.text.push_str(&text[copied..at]);
                match chars {
                    Replacement::Char(c) => d.text.push(c),
                    Replacement::Table(chars) => d.text.push_str(&String::from_utf8_lossy(chars)),
                }
                d.decoded += 1;
                i = at + len;
                copied = i;
            }
            Reference::Unknown { len } => {
                d.left += 1;
                if d.first_left.is_none() {
                    d.first_left = Some(text[at..at + len].to_owned());
                }
                i = at + len;
            }
            Reference::None => i = at + 1,
        }
    }
    d.text.push_str(&text[copied..]);
    d
}

fn memchr_amp(bytes: &[u8]) -> Option<usize> {
    bytes.iter().position(|&b| b == b'&')
}

/// What a reference stands for, without allocating.
enum Replacement {
    Char(char),
    /// UTF-8 from the HTML Standard's table.
    Table(&'static [u8]),
}

enum Reference {
    /// Replaced: `len` bytes of input became `text`.
    Decoded { len: usize, text: Replacement },
    /// `&name;` with a name that is not a reference.
    Unknown { len: usize },
    /// Not shaped like a reference at all.
    None,
}

/// `&#233;`, `&#xE9;` or `&#XE9;`, the final `;` optional.
fn numeric(bytes: &[u8]) -> Reference {
    let (radix, start) = match bytes.get(2) {
        Some(b'x' | b'X') => (16, 3),
        _ => (10, 2),
    };
    let digits = bytes[start..]
        .iter()
        .take_while(|b| (b as &u8).is_ascii_hexdigit() && (radix == 16 || b.is_ascii_digit()))
        .count();
    if digits == 0 {
        return Reference::None;
    }
    let mut len = start + digits;
    if bytes.get(len) == Some(&b';') {
        len += 1;
    }
    let mut value: u32 = 0;
    for &b in &bytes[start..start + digits] {
        let digit = (b as char).to_digit(radix).unwrap_or(0);
        // Saturate rather than wrap: any value over U+10FFFF becomes U+FFFD anyway.
        value = value.saturating_mul(radix).saturating_add(digit);
    }
    let c = match value {
        0 => char::REPLACEMENT_CHARACTER,
        v => char::from_u32(v).unwrap_or(char::REPLACEMENT_CHARACTER),
    };
    Reference::Decoded {
        len,
        text: Replacement::Char(c),
    }
}

/// `&name;`: the longest name in the HTML Standard's table that the text starts with. A few
/// legacy names may leave out the `;`, so `&copyx` decodes as `©x`.
fn named(bytes: &[u8]) -> Reference {
    let run = bytes[1..]
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric())
        .count();
    if run == 0 {
        return Reference::None;
    }
    let semicolon = bytes.get(1 + run) == Some(&b';');
    if semicolon {
        let key = &bytes[..run + 2];
        if let Some(chars) = htmlize::ENTITIES.get(key) {
            return Reference::Decoded {
                len: key.len(),
                text: Replacement::Table(chars),
            };
        }
    }
    // Legacy names without `;`, longest first.
    let longest = run.min(htmlize::ENTITY_MAX_LENGTH);
    for n in (1..=longest).rev() {
        let key = &bytes[..1 + n];
        if let Some(chars) = htmlize::ENTITIES.get(key) {
            return Reference::Decoded {
                len: key.len(),
                text: Replacement::Table(chars),
            };
        }
    }
    if semicolon {
        Reference::Unknown { len: run + 2 }
    } else {
        Reference::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_markup() {
        assert_eq!(
            encode(r#"<a href="x">Tom & Jerry's</a>"#, false),
            "&lt;a href=&quot;x&quot;&gt;Tom &amp; Jerry&#39;s&lt;/a&gt;"
        );
        assert_eq!(encode("café 😀", false), "café 😀");
    }

    #[test]
    fn encode_non_ascii() {
        assert_eq!(encode("café 😀", true), "caf&#xE9; &#x1F600;");
        assert_eq!(encode("<é>", true), "&lt;&#xE9;&gt;");
    }

    #[test]
    fn named_and_numeric() {
        let d = decode("Tom &amp; Jerry&#39;s &lt;b&gt; &hellip; &#xE9;&#233;");
        assert_eq!(d.text, "Tom & Jerry's <b> … éé");
        assert_eq!(d.decoded, 7);
        assert_eq!(d.left, 0);
    }

    #[test]
    fn unknown_name() {
        let d = decode("a &nope; b");
        assert_eq!(d.text, "a &nope; b");
        assert_eq!(d.decoded, 0);
        assert_eq!(d.left, 1);
        assert_eq!(d.first_left.as_deref(), Some("&nope;"));
    }

    #[test]
    fn invalid_code_points() {
        for input in ["&#0;", "&#xD800;", "&#x110000;", "&#99999999999999999999;"] {
            assert_eq!(decode(input).text, "\u{FFFD}", "{input}");
        }
    }

    #[test]
    fn legacy_names_without_semicolon() {
        assert_eq!(decode("&copyx;").text, "©x;");
        assert_eq!(decode("&amp x").text, "& x");
        assert_eq!(decode("&notit;").text, "¬it;");
        assert_eq!(decode("&notin;").text, "∉");
        // `hellip` is not a legacy name, so without `;` it is left alone.
        assert_eq!(decode("&hellip").text, "&hellip");
    }

    #[test]
    fn numeric_forms() {
        assert_eq!(decode("&#X1F600;").text, "😀");
        assert_eq!(decode("&#233").text, "é", "the `;` is optional");
        assert_eq!(decode("&#;&#x;").text, "&#;&#x;", "no digits, no reference");
        assert_eq!(decode("a & b").text, "a & b");
        assert_eq!(decode("&").text, "&");
    }

    #[test]
    fn round_trip() {
        for text in ["<a href=\"x\">Tom & Jerry's</a>", "café 😀 ∑"] {
            assert_eq!(decode(&encode(text, false)).text, text);
            assert_eq!(decode(&encode(text, true)).text, text);
        }
    }

    #[test]
    fn agrees_with_htmlize() {
        let input =
            "&amp;&lt;&nbsp;&hellip;&notin;&notit;&copyx;&#xE9;&#233;&#0;&nope;&AMP &frac12;";
        assert_eq!(decode(input).text, htmlize::unescape(input));
    }
}
