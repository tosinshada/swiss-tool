//! Percent-encoding (RFC 3986) and URL parts (WHATWG URL Standard), with errors written for
//! people.

use std::fmt;

use rune_url::Url;

/// Percent-encodes every byte of `text` except the unreserved characters, in upper-case hex.
/// With `form`, a space becomes `+`.
pub fn encode(text: &str, form: bool) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len() * 3 / 2);
    for &b in text.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            b' ' if form => out.push('+'),
            _ => {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 15) as usize] as char);
            }
        }
    }
    out
}

/// Why percent-decoding failed. Positions count characters from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// A `%` at `position` is not followed by two hex digits.
    BrokenEscape { position: usize },
    /// The decoded bytes are not UTF-8, from the input character at `position`.
    NotUtf8 { position: usize },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::BrokenEscape { position } => write!(
                f,
                "The `%` at character {position} is not followed by two hex digits."
            ),
            DecodeError::NotUtf8 { position } => write!(
                f,
                "The decoded bytes are not valid UTF-8 text, starting at character {position}."
            ),
        }
    }
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Turns each `%XX` into its byte and reads the result as UTF-8. With `form`, `+` is a space.
pub fn decode(text: &str, form: bool) -> Result<String, DecodeError> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    // For each output byte, the character position (from 1) of the input it came from.
    let mut from = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut position = 0;
    while i < bytes.len() {
        let b = bytes[i];
        // Count characters, not bytes: a UTF-8 continuation byte starts no character.
        if b & 0xC0 != 0x80 {
            position += 1;
        }
        match b {
            b'%' => {
                let hi = bytes.get(i + 1).copied().and_then(hex_value);
                let lo = bytes.get(i + 2).copied().and_then(hex_value);
                let (Some(hi), Some(lo)) = (hi, lo) else {
                    return Err(DecodeError::BrokenEscape { position });
                };
                out.push(hi << 4 | lo);
                from.push(position);
                i += 3;
                position += 2;
                continue;
            }
            b'+' if form => out.push(b' '),
            _ => out.push(b),
        }
        from.push(position);
        i += 1;
    }
    String::from_utf8(out).map_err(|e| DecodeError::NotUtf8 {
        position: from[e.utf8_error().valid_up_to()],
    })
}

/// A URL split into its parts. Absent parts are `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    pub scheme: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: Option<Port>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
    /// The query's parameters, form-decoded, in order, repeats kept.
    pub params: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub number: u16,
    /// The URL left the port out, and this is its scheme's default.
    pub default: bool,
}

impl fmt::Display for Port {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.default {
            write!(f, "{} (default)", self.number)
        } else {
            write!(f, "{}", self.number)
        }
    }
}

/// Why a URL could not be split into parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartsError {
    /// There is no scheme, so this is not a full URL.
    NotAbsolute,
    /// The URL has a scheme but is not valid; the reason from the URL parser.
    Invalid(String),
}

impl fmt::Display for PartsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PartsError::NotAbsolute => f.write_str(
                "This is not a full URL. Add a scheme at the start, such as `https://`.",
            ),
            PartsError::Invalid(reason) => write!(f, "This is not a valid URL: {reason}."),
        }
    }
}

/// Splits an absolute URL into its parts.
pub fn parts(text: &str) -> Result<Parts, PartsError> {
    let url = Url::parse(text.trim()).map_err(|e| match e {
        rune_url::ParseError::RelativeUrlWithoutBase => PartsError::NotAbsolute,
        other => {
            let reason = other.to_string();
            let reason = reason.trim_end_matches('.');
            PartsError::Invalid(lower_first(reason))
        }
    })?;
    let host = url.host_str().map(str::to_owned);
    let port = port(&url, host.as_deref());
    Ok(Parts {
        scheme: url.scheme().to_owned(),
        username: Some(url.username().to_owned()).filter(|u| !u.is_empty()),
        password: url.password().map(str::to_owned),
        host,
        port,
        path: url.path().to_owned(),
        query: url.query().map(str::to_owned),
        fragment: url.fragment().map(str::to_owned),
        params: query(url.query().unwrap_or("")),
    })
}

fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The port the URL names, or its scheme's default marked as such.
fn port(url: &Url, host: Option<&str>) -> Option<Port> {
    let host = host?;
    // The authority is `user:pass@host:port`; what follows the host is the explicit port.
    let authority = url.authority();
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, hp)| hp);
    let explicit = host_port
        .strip_prefix(host)
        .and_then(|rest| rest.strip_prefix(':'))
        .and_then(|p| p.parse().ok());
    match explicit {
        Some(number) => Some(Port {
            number,
            default: false,
        }),
        None => url.port_or_known_default().map(|number| Port {
            number,
            default: true,
        }),
    }
}

/// Splits a query string into its parameters with form decoding: `+` is a space, then
/// percent-decoding. A parameter without `=` has an empty value. Order and repeats are kept.
pub fn query(query: &str) -> Vec<(String, String)> {
    let query = query.strip_prefix('?').unwrap_or(query);
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (form_decode(name), form_decode(value))
        })
        .collect()
}

/// Form-decodes leniently, as browsers do: a broken escape is kept as typed and bytes that are
/// not UTF-8 become U+FFFD.
fn form_decode(text: &str) -> String {
    let spaced = text.replace('+', " ");
    rune_url::percent_decode_str(&spaced)
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_reserved_and_non_ascii() {
        assert_eq!(encode("a b&c=d/é", false), "a%20b%26c%3Dd%2F%C3%A9");
    }

    #[test]
    fn encode_form() {
        assert_eq!(encode("a b", true), "a+b");
        assert_eq!(encode("a+b", true), "a%2Bb");
    }

    #[test]
    fn encode_keeps_only_unreserved() {
        // RFC 3986 section 2.3: unreserved characters are never encoded.
        let unreserved = "ABCXYZabcxyz0189-._~";
        assert_eq!(encode(unreserved, false), unreserved);
        // Section 2.2: every reserved character is encoded.
        assert_eq!(
            encode(":/?#[]@!$&'()*+,;=", false),
            "%3A%2F%3F%23%5B%5D%40%21%24%26%27%28%29%2A%2B%2C%3B%3D"
        );
        assert_eq!(encode("%", false), "%25");
        assert_eq!(encode("😀", false), "%F0%9F%98%80");
        assert_eq!(encode("", false), "");
    }

    #[test]
    fn decode_round_trip() {
        assert_eq!(
            decode("a%20b%26c%3Dd%2F%C3%A9", false).unwrap(),
            "a b&c=d/é"
        );
        assert_eq!(decode("%c3%a9", false).unwrap(), "é", "lower-case hex");
        for text in ["a b&c=d/é", "100% sure", "😀 + ✓", ""] {
            assert_eq!(decode(&encode(text, false), false).unwrap(), text);
            assert_eq!(decode(&encode(text, true), true).unwrap(), text);
        }
    }

    #[test]
    fn decode_plus() {
        assert_eq!(decode("a+b", false).unwrap(), "a+b");
        assert_eq!(decode("a+b", true).unwrap(), "a b");
    }

    #[test]
    fn decode_broken_escape() {
        let err = decode("100%", false).unwrap_err();
        assert_eq!(err, DecodeError::BrokenEscape { position: 4 });
        assert_eq!(
            err.to_string(),
            "The `%` at character 4 is not followed by two hex digits."
        );
        assert_eq!(
            decode("%2", false),
            Err(DecodeError::BrokenEscape { position: 1 })
        );
        assert_eq!(
            decode("é%zz", false),
            Err(DecodeError::BrokenEscape { position: 2 }),
            "positions count characters"
        );
    }

    #[test]
    fn decode_not_utf8() {
        let err = decode("%C3%28", false).unwrap_err();
        assert_eq!(err, DecodeError::NotUtf8 { position: 1 });
        assert_eq!(
            err.to_string(),
            "The decoded bytes are not valid UTF-8 text, starting at character 1."
        );
        assert_eq!(
            decode("ab%FF", false),
            Err(DecodeError::NotUtf8 { position: 3 })
        );
    }

    #[test]
    fn parts_of_a_full_url() {
        let p =
            parts("https://ana@api.example.com:8443/v1/items?id=42&tag=a%20b&tag=c#top").unwrap();
        assert_eq!(p.scheme, "https");
        assert_eq!(p.username.as_deref(), Some("ana"));
        assert_eq!(p.password, None);
        assert_eq!(p.host.as_deref(), Some("api.example.com"));
        assert_eq!(
            p.port,
            Some(Port {
                number: 8443,
                default: false
            })
        );
        assert_eq!(p.path, "/v1/items");
        assert_eq!(p.query.as_deref(), Some("id=42&tag=a%20b&tag=c"));
        assert_eq!(p.fragment.as_deref(), Some("top"));
    }

    #[test]
    fn default_port() {
        let p = parts("https://example.com/").unwrap();
        assert_eq!(p.port.unwrap().to_string(), "443 (default)");
        // A port equal to the default is dropped by the URL Standard, so it reads as default.
        let p = parts("http://example.com:80/").unwrap();
        assert_eq!(p.port.unwrap().to_string(), "80 (default)");
        let p = parts("mailto:ana@example.com").unwrap();
        assert_eq!(p.port, None);
        assert_eq!(p.host, None);
    }

    #[test]
    fn password_and_ipv6() {
        let p = parts("ftp://ana:s3cret@[::1]:2121/x").unwrap();
        assert_eq!(p.password.as_deref(), Some("s3cret"));
        assert_eq!(p.host.as_deref(), Some("[::1]"));
        assert_eq!(p.port.unwrap().number, 2121);
    }

    #[test]
    fn not_a_full_url() {
        let err = parts("example.com/path").unwrap_err();
        assert_eq!(err, PartsError::NotAbsolute);
        assert!(err.to_string().contains("not a full URL"));
        assert!(err.to_string().contains("`https://`"));
        assert!(matches!(
            parts("https://exa mple.com"),
            Err(PartsError::Invalid(_))
        ));
    }

    #[test]
    fn repeated_parameters() {
        let p = parts("https://api.example.com/v1/items?id=42&tag=a%20b&tag=c+d&flag").unwrap();
        let params: Vec<(&str, &str)> = p
            .params
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            params,
            [("id", "42"), ("tag", "a b"), ("tag", "c d"), ("flag", "")]
        );
        assert!(parts("https://example.com/").unwrap().params.is_empty());
    }
}
