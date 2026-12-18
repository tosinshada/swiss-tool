//! Smart paste: what pasted content looks like, and which tools can use it.

use crate::catalog::{self, Tool};
use crate::{base64, html, id, json, jwt, number_base, pem, timestamp, url, yaml};

/// Where in a tool pasted text goes, when it is not simply the tool's main input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    /// The tool's main input, set up as the tool sees fit for the text.
    #[default]
    Input,
    /// The Hash tool's Expected field: the text is a hash value to compare against.
    HashExpected,
    /// JSON ↔ YAML in the YAML → JSON direction.
    YamlToJson,
}

/// Only this much of pasted text is examined.
pub const EXAMINED: usize = 1024 * 1024;

/// What was pasted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input<'a> {
    Text(&'a str),
    /// An image, by its size in pixels.
    Image {
        width: u32,
        height: u32,
    },
}

/// A tool's answer to pasted content: where it ranks, why, and where the content goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    /// The row of the smart paste table, times ten, plus an order within the row.
    pub rank: u16,
    pub reason: String,
    pub target: Target,
}

/// Recognises content for one tool.
pub type Detect = fn(&Input<'_>) -> Option<Match>;

/// One suggested tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub tool: &'static Tool,
    pub reason: String,
    pub target: Target,
    /// The first, specific match.
    pub best: bool,
}

/// What smart paste offers for some content.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Suggestions {
    pub items: Vec<Suggestion>,
    /// The text holds a private key, so nothing is suggested.
    pub private_key: bool,
}

impl Suggestions {
    /// Whether any tool recognised the content, rather than only the Hash fallback.
    pub fn recognised(&self) -> bool {
        self.items.first().is_some_and(|s| s.best)
    }

    /// "3 suggestions. Best match: JWT".
    pub fn announcement(&self) -> String {
        let count = match self.items.len() {
            0 => "No suggestions".to_owned(),
            1 => "1 suggestion".to_owned(),
            n => format!("{n} suggestions"),
        };
        match self.items.first() {
            Some(first) if first.best => format!("{count}. Best match: {}", first.tool.name),
            _ => format!("{count}."),
        }
    }
}

pub const PRIVATE_KEY: &str = "This is a private key. No tool needs one, so nothing is suggested. Keep it out of places it could be copied from.";
pub const FALLBACK: &str = "Get a SHA-256 of the text";
pub const TOKEN_PARTS: &str = "Decode each part on its own";

// Ranks: the rows of the smart paste table.
const TOKEN: u16 = 10;
const CERTIFICATE: u16 = 20;
const PUBLIC_KEY: u16 = 30;
const JSON: u16 = 40;
const YAML: u16 = 50;
const URL: u16 = 60;
const PERCENT: u16 = 70;
const ENTITIES: u16 = 80;
const ID: u16 = 90;
const TIME: u16 = 100;
const NUMBER: u16 = 110;
const HASH: u16 = 120;
const BASE64: u16 = 130;
const IMAGE: u16 = 140;

fn text<'a>(input: &Input<'a>) -> Option<&'a str> {
    match *input {
        Input::Text(t) => Some(t),
        Input::Image { .. } => None,
    }
}

fn matched(rank: u16, reason: impl Into<String>) -> Option<Match> {
    Some(Match {
        rank,
        reason: reason.into(),
        target: Target::Input,
    })
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn size(bytes: usize) -> String {
    if bytes < 1024 {
        plural(bytes, "byte", "bytes")
    } else if bytes < 1024 * 1024 {
        format!("{} KB", (bytes + 512) / 1024)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// The first [`EXAMINED`] bytes of `text`, cut at a character boundary.
pub fn examined(text: &str) -> &str {
    if text.len() <= EXAMINED {
        return text;
    }
    let mut end = EXAMINED;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn is_json(t: &str) -> bool {
    matches!(t.trim_start().as_bytes().first(), Some(b'{' | b'[')) && json::is_valid(t)
}

fn is_hex(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_hexdigit())
}

// Detectors, one per tool.

pub fn detect_jwt(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    if t.matches('.').count() == 2
        && let Ok(token) = jwt::parse(t)
        && let Some(alg) = token.alg()
    {
        let signed = if alg.eq_ignore_ascii_case("none") {
            "not signed".to_owned()
        } else {
            format!("signed with {alg}")
        };
        return matched(
            TOKEN,
            format!("Three Base64url parts with a JSON header, {signed}"),
        );
    }
    let public_pem = pem::looks_like_pem(t)
        && pem::blocks(t)
            .iter()
            .any(|b| b.label.ends_with("PUBLIC KEY"));
    let jwk = t.starts_with('{') && jwt::read_public(t).is_ok();
    if public_pem || jwk {
        return matched(PUBLIC_KEY, "A public key you can verify tokens with");
    }
    None
}

pub fn detect_certificate(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?;
    if !pem::looks_like_pem(t) {
        return None;
    }
    match pem::blocks(t)
        .iter()
        .filter(|b| b.label == "CERTIFICATE")
        .count()
    {
        0 => None,
        1 => matched(CERTIFICATE, "A PEM certificate"),
        n => matched(CERTIFICATE, format!("A chain of {n} PEM certificates")),
    }
}

pub fn detect_json(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?;
    is_json(t).then(|| Match {
        rank: JSON,
        reason: format!("Valid JSON, {}", size(t.trim().len())),
        target: Target::Input,
    })
}

/// Lines shaped like `key: value` or `key:`, outside comments.
fn yaml_keys(t: &str) -> usize {
    t.lines()
        .filter(|line| {
            let line = line.trim_start().trim_start_matches("- ");
            if line.starts_with('#') {
                return false;
            }
            match line.find(':') {
                Some(at) if at > 0 => {
                    let rest = &line[at + 1..];
                    let key = &line[..at];
                    (rest.is_empty() || rest.starts_with([' ', '\t']))
                        && !key.contains("://")
                        && !key.starts_with(['{', '[', '"'])
                }
                _ => false,
            }
        })
        .count()
}

/// YAML is checked on its first 64 KB, cut at a line end: parsing all of a large paste would
/// take most of the time smart paste is allowed.
fn yaml_sample(t: &str) -> &str {
    const SAMPLE: usize = 64 * 1024;
    if t.len() <= SAMPLE {
        return t;
    }
    match t[..t.floor_char_boundary(SAMPLE)].rfind('\n') {
        Some(end) => &t[..end + 1],
        None => t,
    }
}

pub fn detect_json_yaml(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?;
    if is_json(t) {
        return Some(Match {
            rank: JSON + 1,
            reason: "Valid JSON, to convert to YAML".into(),
            target: Target::Input,
        });
    }
    let keys = yaml_keys(t);
    if keys == 0 || !yaml::is_mapping(yaml_sample(t)) {
        return None;
    }
    Some(Match {
        rank: YAML,
        reason: format!("YAML with {}", plural(keys, "key", "keys")),
        target: Target::YamlToJson,
    })
}

fn has_percent_escape(t: &str) -> bool {
    t.as_bytes()
        .windows(3)
        .any(|w| w[0] == b'%' && w[1].is_ascii_hexdigit() && w[2].is_ascii_hexdigit())
}

pub fn detect_url(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    if !t.contains(char::is_whitespace)
        && t.contains("://")
        && let Ok(parts) = url::parts(t)
        && parts.host.is_some()
    {
        let reason = match parts.params.len() {
            0 => "A URL".to_owned(),
            n => format!(
                "A URL with {}",
                plural(n, "query parameter", "query parameters")
            ),
        };
        return matched(URL, reason);
    }
    (has_percent_escape(t) && url::decode(t, false).is_ok()).then(|| Match {
        rank: PERCENT,
        reason: "Percent-encoded text".into(),
        target: Target::Input,
    })
}

pub fn detect_html(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?;
    if !t.contains('&') {
        return None;
    }
    match html::decode(t).decoded {
        0 => None,
        n => matched(
            ENTITIES,
            format!("Text with {}", plural(n, "HTML entity", "HTML entities")),
        ),
    }
}

pub fn detect_uuid(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    let bare = t
        .trim_start_matches("urn:uuid:")
        .trim_start_matches('{')
        .trim_end_matches('}');
    // A UUID is written with hyphens; 32 bare hex digits are left to Hash.
    let uuid_shaped = bare.len() == 36
        && bare.char_indices().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == '-',
            _ => c.is_ascii_hexdigit(),
        });
    let ulid_shaped = t.len() == 26 && t.bytes().all(|b| b.is_ascii_alphanumeric());
    if !(uuid_shaped || ulid_shaped) {
        return None;
    }
    let inspected = id::inspect(t).ok()?;
    let what = match inspected.version {
        Some(v) if inspected.kind == "UUID" => format!("A UUID v{v}"),
        _ => format!("A {}", inspected.kind),
    };
    let reason = match inspected.made_ms {
        Some(ms) => {
            let made = id::made_text(ms);
            let day = made.split(',').next().unwrap_or(&made);
            format!("{what}, made on {day}")
        }
        None => what,
    };
    matched(ID, reason)
}

pub fn detect_timestamp(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    let digits =
        (9..=13).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()) && !t.starts_with('0');
    let iso = t.len() >= 16 && {
        let b = t.as_bytes();
        b[..4].iter().all(u8::is_ascii_digit)
            && b[4] == b'-'
            && b[7] == b'-'
            && matches!(b[10], b'T' | b't' | b' ')
            && b[13] == b':'
    };
    if !(digits || iso) {
        return None;
    }
    let read = timestamp::read(t, timestamp::Unit::Auto, "UTC").ok()?;
    let when = read.at.strftime("%-d %b %Y, %H:%M UTC").to_string();
    let reason = if !digits {
        format!("An ISO 8601 date: {when}")
    } else if read.how.contains("milliseconds") {
        format!("Unix time in milliseconds: {when}")
    } else {
        format!("Unix time: {when}")
    };
    matched(TIME, reason)
}

pub fn detect_number_base(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    let lower = t.to_ascii_lowercase();
    let prefixed = [
        ("0x", number_base::Base::Hex, "A hexadecimal number"),
        ("0o", number_base::Base::Octal, "An octal number"),
        ("0b", number_base::Base::Binary, "A binary number"),
    ];
    for (prefix, base, reason) in prefixed {
        if let Some(rest) = lower.strip_prefix(prefix)
            && !rest.is_empty()
            && matches!(number_base::parse(t, base), Ok(Some(_)))
        {
            return matched(NUMBER, reason);
        }
    }
    let hex_word = (2..=31).contains(&t.len())
        && is_hex(t)
        && t.bytes().any(|b| b.is_ascii_digit())
        && t.bytes().any(|b| b.is_ascii_alphabetic());
    hex_word.then(|| Match {
        rank: NUMBER,
        reason: "A hexadecimal number".into(),
        target: Target::Input,
    })
}

pub fn detect_hash(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    if !is_hex(t) {
        return None;
    }
    let name = match t.len() {
        32 => "an MD5",
        40 => "a SHA-1",
        64 => "a SHA-256",
        128 => "a SHA-512",
        _ => return None,
    };
    Some(Match {
        rank: HASH,
        reason: format!("Looks like {name} hash: compare it"),
        target: Target::HashExpected,
    })
}

pub fn detect_base64(input: &Input<'_>) -> Option<Match> {
    let t = text(input)?.trim();
    // Letters and digits alone: words and numbers are valid Base64 too, so both are needed.
    let letters = t.bytes().any(|b| b.is_ascii_alphabetic());
    let others = t.bytes().any(|b| !b.is_ascii_alphabetic());
    if t.len() < 8 || t.contains(char::is_whitespace) || !letters || !others {
        return None;
    }
    let bytes = base64::decode(t, base64::Alphabet::Standard)
        .or_else(|_| base64::decode(t, base64::Alphabet::UrlSafe))
        .ok()?;
    let readable = std::str::from_utf8(&bytes)
        .is_ok_and(|s| s.chars().all(|c| !c.is_control() || c.is_whitespace()));
    let what = if readable { "text" } else { "binary data" };
    matched(
        BASE64,
        format!(
            "Base64 that decodes to {} of {what}",
            plural(bytes.len(), "byte", "bytes")
        ),
    )
}

pub fn detect_qr(input: &Input<'_>) -> Option<Match> {
    matches!(input, Input::Image { .. }).then(|| Match {
        rank: IMAGE,
        reason: "An image: read a QR code from it".into(),
        target: Target::Input,
    })
}

/// Up to three tools for `input`, best match first.
pub fn suggest(input: &Input<'_>) -> Suggestions {
    let input = match *input {
        Input::Text(t) => Input::Text(examined(t)),
        image => image,
    };
    if let Input::Text(t) = input
        && pem::looks_like_pem(t)
        && pem::blocks(t).iter().any(pem::Block::is_private_key)
    {
        return Suggestions {
            items: Vec::new(),
            private_key: true,
        };
    }
    let mut found: Vec<(Match, &'static Tool)> = catalog::TOOLS
        .iter()
        .filter_map(|tool| tool.detect.and_then(|d| d(&input)).map(|m| (m, tool)))
        .collect();
    found.sort_by_key(|(m, _)| m.rank);
    // Base64 is suggested only for text nothing else recognised.
    if found.len() > 1 {
        found.retain(|(m, _)| m.rank != BASE64);
    }
    let mut items: Vec<Suggestion> = found
        .into_iter()
        .map(|(m, tool)| Suggestion {
            tool,
            reason: m.reason,
            target: m.target,
            best: false,
        })
        .collect();
    if let Some(first) = items.first_mut() {
        first.best = true;
    }
    let has = |items: &[Suggestion], id: &str| items.iter().any(|s| s.tool.id == id);
    // A token: Base64 second, to decode each part.
    if detect_jwt(&input).is_some_and(|m| m.rank == TOKEN) && !has(&items, "base64") {
        let base64 = catalog::find("base64").expect("Base64 is in the catalog");
        let at = items.len().min(1);
        items.insert(
            at,
            Suggestion {
                tool: base64,
                reason: TOKEN_PARTS.into(),
                target: Target::Input,
                best: false,
            },
        );
    }
    items.truncate(3);
    if matches!(input, Input::Text(_)) && items.len() < 3 && !has(&items, "hash") {
        let hash = catalog::find("hash").expect("Hash is in the catalog");
        items.push(Suggestion {
            tool: hash,
            reason: FALLBACK.into(),
            target: Target::Input,
            best: false,
        });
    }
    Suggestions {
        items,
        private_key: false,
    }
}

/// "671 characters from the clipboard", or "an image, 640 × 480 pixels".
pub fn summary(input: &Input<'_>) -> String {
    match *input {
        Input::Text(t) => {
            let n = t.chars().count();
            format!(
                "{} from the clipboard",
                plural(n, "character", "characters").replace(&n.to_string(), &thousands(n),)
            )
        }
        Input::Image { width, height } => format!("an image, {width} × {height} pixels"),
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests;
