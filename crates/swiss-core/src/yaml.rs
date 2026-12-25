//! JSON ↔ YAML. YAML is read from `yaml-rust2`'s events with the YAML 1.2 core schema and
//! written by a block-style writer of our own, so number literals and key order are kept.

use std::collections::HashMap;

use yaml_rust2::parser::{Event, Parser, Tag};
use yaml_rust2::scanner::TScalarStyle;

use crate::json::{self, Error, Node};

/// Aliases may not expand the result past this many bytes.
pub const ALIAS_BUDGET: usize = 10 * 1024 * 1024;

/// A JSON value read from YAML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Object(Vec<(String, Value)>),
    Array(Vec<Value>),
    Str(String),
    /// A number in JSON's form.
    Num(String),
    Bool(bool),
    Null,
}

/// YAML read as JSON, with notes on what could not be carried across.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Converted {
    pub value: Value,
    pub notes: Vec<String>,
}

pub const COMMENTS_NOTE: &str = "Comments are not kept in JSON, so they were left out.";

fn tags_note(tag: &str) -> String {
    format!("Custom tags such as `{tag}` were ignored.")
}

fn yes_note(word: &str) -> String {
    format!(
        "“{word}” stays text: YAML 1.2 reads yes, no, on and off as text, not as true or false."
    )
}

/// How a plain scalar reads under the YAML 1.2 core schema.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Plain {
    Null,
    Bool(bool),
    /// An integer or float, in JSON's form.
    Num(String),
    Infinity,
    NotANumber,
    Str,
}

fn resolve(text: &str) -> Plain {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Plain::Null,
        "true" | "True" | "TRUE" => return Plain::Bool(true),
        "false" | "False" | "FALSE" => return Plain::Bool(false),
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" | "-.inf" | "-.Inf" | "-.INF" => {
            return Plain::Infinity;
        }
        ".nan" | ".NaN" | ".NAN" => return Plain::NotANumber,
        _ => {}
    }
    if let Some(hex) = text.strip_prefix("0x") {
        return radix(hex, 16).map_or(Plain::Str, Plain::Num);
    }
    if let Some(oct) = text.strip_prefix("0o") {
        return radix(oct, 8).map_or(Plain::Str, Plain::Num);
    }
    decimal(text).map_or(Plain::Str, Plain::Num)
}

/// Digits in `base` as a decimal string of any length.
fn radix(digits: &str, base: u32) -> Option<String> {
    if digits.is_empty() {
        return None;
    }
    // Little-endian base-10^9 limbs.
    let mut limbs: Vec<u64> = vec![0];
    for c in digits.chars() {
        let d = c.to_digit(base)? as u64;
        let mut carry = d;
        for limb in &mut limbs {
            let v = *limb * base as u64 + carry;
            *limb = v % 1_000_000_000;
            carry = v / 1_000_000_000;
        }
        if carry > 0 {
            limbs.push(carry);
        }
    }
    let mut out = limbs.last().unwrap().to_string();
    for limb in limbs.iter().rev().skip(1) {
        out.push_str(&format!("{limb:09}"));
    }
    Some(out)
}

/// A core-schema decimal integer or float, rewritten in JSON's form.
fn decimal(text: &str) -> Option<String> {
    let (negative, rest) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(i) => (&rest[..i], Some(&rest[i..])),
        None => (rest, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((w, f)) => (w, Some(f)),
        None => (mantissa, None),
    };
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(whole) || !fraction.is_none_or(all_digits) {
        return None;
    }
    match fraction {
        None if whole.is_empty() => return None,
        Some(f) if whole.is_empty() && f.is_empty() => return None,
        _ => {}
    }
    if let Some(e) = exponent {
        let digits = e[1..].strip_prefix(['+', '-']).unwrap_or(&e[1..]);
        if digits.is_empty() || !all_digits(digits) {
            return None;
        }
    }
    let mut out = String::with_capacity(text.len() + 2);
    if negative {
        out.push('-');
    }
    let whole = whole.trim_start_matches('0');
    out.push_str(if whole.is_empty() { "0" } else { whole });
    if let Some(f) = fraction {
        out.push('.');
        out.push_str(if f.is_empty() { "0" } else { f });
    }
    if let Some(e) = exponent {
        out.push_str(e);
    }
    Some(out)
}

const YAML_11_BOOLEANS: [&str; 16] = [
    "y", "Y", "yes", "Yes", "YES", "n", "N", "no", "No", "NO", "on", "On", "ON", "off", "Off",
    "OFF",
];

/// Turns character offsets from the parser's markers into byte offsets.
struct Offsets<'a> {
    text: &'a str,
    chars: usize,
    bytes: usize,
}

impl Offsets<'_> {
    fn byte(&mut self, chars: usize) -> usize {
        if chars < self.chars {
            (self.chars, self.bytes) = (0, 0);
        }
        let mut it = self.text[self.bytes..].char_indices();
        while self.chars < chars {
            match it.next() {
                Some((_, c)) => {
                    self.bytes += c.len_utf8();
                    self.chars += 1;
                }
                None => break,
            }
        }
        self.bytes
    }
}

enum Frame {
    Seq {
        items: Vec<Value>,
        anchor: usize,
        size: usize,
        at: usize,
    },
    Map {
        members: Vec<(String, Value)>,
        key: Option<String>,
        anchor: usize,
        size: usize,
        at: usize,
    },
}

struct Reader<'a> {
    text: &'a str,
    offsets: Offsets<'a>,
    stack: Vec<Frame>,
    root: Option<Value>,
    anchors: HashMap<usize, (Value, usize)>,
    expanded: usize,
    notes: Vec<String>,
    tag_noted: bool,
    yes_noted: bool,
    /// Byte ranges of quoted and block scalars, where `#` is not a comment.
    quoted: Vec<(usize, usize)>,
    /// A block scalar whose end is the start of the next event.
    open_block: Option<usize>,
}

impl Reader<'_> {
    fn error(&self, offset: usize, message: impl Into<String>) -> Error {
        let (line, column) = json::line_column(self.text, offset);
        Error {
            offset,
            line,
            column,
            message: message.into(),
        }
    }

    fn note_tag(&mut self, tag: &Option<Tag>) -> Option<&'static str> {
        let tag = tag.as_ref()?;
        let core = tag.handle == "tag:yaml.org,2002:" || tag.handle == "!!";
        if core {
            return match tag.suffix.as_str() {
                "str" => Some("str"),
                "int" | "float" | "bool" | "null" => Some("resolve"),
                _ => None,
            };
        }
        if tag.handle == "!" && tag.suffix.is_empty() {
            return Some("str");
        }
        if !self.tag_noted {
            self.tag_noted = true;
            self.notes
                .push(tags_note(&format!("{}{}", tag.handle, tag.suffix)));
        }
        None
    }

    /// Adds a finished value to its parent. `key` is its text when it may be a key.
    fn finish(
        &mut self,
        value: Value,
        size: usize,
        key: Option<String>,
        at: usize,
    ) -> Result<(), Error> {
        match self.stack.last_mut() {
            None => self.root = Some(value),
            Some(Frame::Seq { items, size: s, .. }) => {
                *s += size + 1;
                items.push(value);
            }
            Some(Frame::Map {
                members,
                key: pending,
                size: s,
                ..
            }) => match pending.take() {
                Some(k) => {
                    *s += k.len() + size + 4;
                    members.push((k, value));
                }
                None => match key {
                    Some(k) => *pending = Some(k),
                    None => {
                        return Err(self.error(
                            at,
                            "this key is a mapping or list, and JSON keys can only be text.",
                        ));
                    }
                },
            },
        }
        Ok(())
    }

    fn scalar(
        &mut self,
        text: String,
        style: TScalarStyle,
        anchor: usize,
        tag: Option<Tag>,
        at: usize,
    ) -> Result<(), Error> {
        let how = self.note_tag(&tag);
        let value = if style != TScalarStyle::Plain || how == Some("str") {
            Value::Str(text.clone())
        } else {
            match resolve(&text) {
                Plain::Null => Value::Null,
                Plain::Bool(b) => Value::Bool(b),
                Plain::Num(n) => Value::Num(n),
                Plain::Infinity => {
                    return Err(self.error(at, "JSON has no value for infinity."));
                }
                Plain::NotANumber => {
                    return Err(self.error(at, "JSON has no value for not-a-number."));
                }
                Plain::Str => {
                    if !self.yes_noted && YAML_11_BOOLEANS.contains(&text.as_str()) {
                        self.yes_noted = true;
                        self.notes.push(yes_note(&text));
                    }
                    Value::Str(text.clone())
                }
            }
        };
        let size = text.len() + 2;
        if anchor > 0 {
            self.anchors.insert(anchor, (value.clone(), size));
        }
        self.finish(value, size, Some(text), at)
    }

    fn alias(&mut self, id: usize, at: usize) -> Result<(), Error> {
        let Some((value, size)) = self.anchors.get(&id) else {
            return Err(self.error(at, "this alias refers to an anchor that is not defined."));
        };
        self.expanded += size;
        if self.expanded > ALIAS_BUDGET {
            return Err(self.error(
                at,
                "expanding the aliases would make a result over 10 MB, so it was not converted.",
            ));
        }
        let (value, size) = (value.clone(), *size);
        let key = match &value {
            Value::Str(s) | Value::Num(s) => Some(s.clone()),
            Value::Bool(b) => Some(b.to_string()),
            Value::Null => Some("null".into()),
            Value::Object(_) | Value::Array(_) => None,
        };
        self.finish(value, size, key, at)
    }

    fn end(&mut self) -> Result<(), Error> {
        let (value, anchor, size, at) = match self.stack.pop() {
            Some(Frame::Seq {
                items,
                anchor,
                size,
                at,
            }) => (Value::Array(items), anchor, size + 2, at),
            Some(Frame::Map {
                members,
                anchor,
                size,
                at,
                ..
            }) => (Value::Object(members), anchor, size + 2, at),
            None => return Ok(()),
        };
        if anchor > 0 {
            self.anchors.insert(anchor, (value.clone(), size));
        }
        self.finish(value, size, None, at)
    }

    fn has_comment(&self) -> bool {
        let bytes = self.text.as_bytes();
        let mut ranges = self.quoted.iter().peekable();
        for (i, &b) in bytes.iter().enumerate() {
            if b != b'#' || (i > 0 && !matches!(bytes[i - 1], b' ' | b'\t' | b'\n' | b'\r')) {
                continue;
            }
            while ranges.next_if(|&&(_, end)| end <= i).is_some() {}
            match ranges.peek() {
                Some(&&(start, end)) if start <= i && i < end => {}
                _ => return true,
            }
        }
        false
    }
}

/// Where a quoted scalar starting at `start` ends (just after its closing quote).
fn quoted_end(text: &str, start: usize, quote: u8) -> usize {
    let bytes = text.as_bytes();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if quote == b'"' => i += 2,
            b'\'' if quote == b'\'' && bytes.get(i + 1) == Some(&b'\'') => i += 2,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// Whether `text` parses as a single YAML document whose root is a mapping, without converting
/// it. Quicker than [`to_json`], for recognising YAML.
pub fn is_mapping(text: &str) -> bool {
    let mut parser = Parser::new_from_str(text);
    let (mut documents, mut depth, mut root_is_mapping) = (0, 0usize, false);
    loop {
        match parser.next_token() {
            Err(_) => return false,
            Ok((Event::StreamEnd, _)) => return documents == 1 && root_is_mapping,
            Ok((Event::DocumentStart, _)) => {
                documents += 1;
                if documents > 1 {
                    return false;
                }
            }
            Ok((Event::MappingStart(..), _)) => {
                if depth == 0 {
                    root_is_mapping = true;
                }
                depth += 1;
            }
            Ok((Event::SequenceStart(..), _)) => depth += 1,
            Ok((Event::MappingEnd | Event::SequenceEnd, _)) => depth = depth.saturating_sub(1),
            Ok(_) => {}
        }
    }
}

/// Reads one YAML document as JSON.
pub fn to_json(text: &str) -> Result<Converted, Error> {
    let mut r = Reader {
        text,
        offsets: Offsets {
            text,
            chars: 0,
            bytes: 0,
        },
        stack: Vec::new(),
        root: None,
        anchors: HashMap::new(),
        expanded: 0,
        notes: Vec::new(),
        tag_noted: false,
        yes_noted: false,
        quoted: Vec::new(),
        open_block: None,
    };
    let mut parser = Parser::new_from_str(text);
    let mut documents = 0;
    let mut second_at = 0;
    loop {
        let (event, mark) = match parser.next_token() {
            Ok(next) => next,
            Err(e) => {
                let at = r.offsets.byte(e.marker().index());
                let mut message = e.info().to_owned();
                if !message.ends_with('.') {
                    message.push('.');
                }
                if documents > 1 {
                    break;
                }
                return Err(r.error(at, message));
            }
        };
        let at = r.offsets.byte(mark.index());
        if let Some(start) = r.open_block.take() {
            r.quoted.push((start, at));
        }
        if documents > 1 && !matches!(event, Event::DocumentStart | Event::StreamEnd) {
            continue;
        }
        match event {
            Event::StreamEnd => break,
            Event::DocumentStart => {
                documents += 1;
                if documents == 2 {
                    second_at = at;
                }
            }
            Event::Scalar(value, style, anchor, tag) => {
                match style {
                    TScalarStyle::SingleQuoted | TScalarStyle::DoubleQuoted => {
                        let quote = if style == TScalarStyle::DoubleQuoted {
                            b'"'
                        } else {
                            b'\''
                        };
                        let start = text[at..].find(quote as char).map_or(at, |i| at + i);
                        r.quoted.push((start, quoted_end(text, start, quote)));
                    }
                    TScalarStyle::Literal | TScalarStyle::Folded => r.open_block = Some(at),
                    TScalarStyle::Plain => {}
                }
                r.scalar(value, style, anchor, tag, at)?;
            }
            Event::Alias(id) => r.alias(id, at)?,
            Event::SequenceStart(anchor, tag) => {
                r.note_tag(&tag);
                r.stack.push(Frame::Seq {
                    items: Vec::new(),
                    anchor,
                    size: 0,
                    at,
                });
            }
            Event::MappingStart(anchor, tag) => {
                r.note_tag(&tag);
                r.stack.push(Frame::Map {
                    members: Vec::new(),
                    key: None,
                    anchor,
                    size: 0,
                    at,
                });
            }
            Event::SequenceEnd | Event::MappingEnd => r.end()?,
            Event::StreamStart | Event::DocumentEnd | Event::Nothing => {}
        }
    }
    if documents > 1 {
        return Err(r.error(
            second_at,
            format!("this YAML has {documents} documents. One document is converted at a time."),
        ));
    }
    let Some(value) = r.root.take() else {
        return Err(r.error(text.len(), "there is no YAML value here, only comments."));
    };
    if r.has_comment() {
        r.notes.insert(0, COMMENTS_NOTE.into());
    }
    Ok(Converted {
        value,
        notes: r.notes,
    })
}

/// JSON text for a value read from YAML: two-space indents, like the JSON formatter.
pub fn write_json(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, 0);
    out
}

fn write_value(out: &mut String, value: &Value, level: usize) {
    let pad = |out: &mut String, level: usize| {
        for _ in 0..level {
            out.push_str("  ");
        }
    };
    match value {
        Value::Object(m) if m.is_empty() => out.push_str("{}"),
        Value::Array(a) if a.is_empty() => out.push_str("[]"),
        Value::Object(members) => {
            out.push_str("{\n");
            for (i, (k, v)) in members.iter().enumerate() {
                pad(out, level + 1);
                json_string(out, k);
                out.push_str(": ");
                write_value(out, v, level + 1);
                out.push_str(if i + 1 < members.len() { ",\n" } else { "\n" });
            }
            pad(out, level);
            out.push('}');
        }
        Value::Array(items) => {
            out.push_str("[\n");
            for (i, v) in items.iter().enumerate() {
                pad(out, level + 1);
                write_value(out, v, level + 1);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            pad(out, level);
            out.push(']');
        }
        Value::Str(s) => json_string(out, s),
        Value::Num(n) => out.push_str(n),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Null => out.push_str("null"),
    }
}

/// Writes `s` as a JSON string.
pub(crate) fn json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Block-style YAML 1.2 with two-space indents. Number literals are copied as written.
pub fn from_json(node: &Node<'_>) -> String {
    let mut out = String::new();
    write_node(&mut out, node, 0);
    out.push('\n');
    out
}

fn spaces(out: &mut String, n: usize) {
    out.extend(std::iter::repeat_n(' ', n));
}

/// Writes `node` with the cursor already at column `indent`.
fn write_node(out: &mut String, node: &Node<'_>, indent: usize) {
    match node {
        Node::Object(members) if members.is_empty() => out.push_str("{}"),
        Node::Array(items) if items.is_empty() => out.push_str("[]"),
        Node::Object(members) => {
            for (i, (key, value)) in members.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                    spaces(out, indent);
                }
                write_string(out, &key.value, indent, true);
                out.push(':');
                match value {
                    Node::Object(m) if !m.is_empty() => {
                        out.push('\n');
                        spaces(out, indent + 2);
                        write_node(out, value, indent + 2);
                    }
                    Node::Array(a) if !a.is_empty() => {
                        out.push('\n');
                        spaces(out, indent + 2);
                        write_node(out, value, indent + 2);
                    }
                    _ => {
                        out.push(' ');
                        write_node(out, value, indent);
                    }
                }
            }
        }
        Node::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                    spaces(out, indent);
                }
                out.push_str("- ");
                match item {
                    // Block content sits two spaces in from the `-`.
                    Node::Str(s) => write_string(out, &s.value, indent, false),
                    _ => write_node(out, item, indent + 2),
                }
            }
        }
        Node::Str(s) => write_string(out, &s.value, indent, false),
        Node::Num(n) => out.push_str(n),
        Node::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Node::Null => out.push_str("null"),
    }
}

/// Characters YAML can hold without an escape.
fn printable(c: char) -> bool {
    matches!(c as u32, 0x9 | 0xA | 0x20..=0x7E | 0xA0..=0xD7FF | 0xE000..=0xFFFD | 0x10000..)
        && !matches!(c, '\u{2028}' | '\u{2029}' | '\u{FEFF}')
}

/// Whether `s` must be quoted to read back as this string.
pub fn needs_quotes(s: &str) -> bool {
    let Some(first) = s.chars().next() else {
        return true;
    };
    resolve(s) != Plain::Str
        || YAML_11_BOOLEANS.contains(&s)
        || "-?:,[]{}#&*!|>'\"%@`".contains(first)
        || s.starts_with("...")
        || s.starts_with([' ', '\t'])
        || s.ends_with([' ', '\t', ':'])
        || s.contains(": ")
        || s.contains(" #")
        || s.chars().any(|c| !printable(c) || matches!(c, '\n' | '\t'))
}

fn write_string(out: &mut String, s: &str, indent: usize, key: bool) {
    let block = !key && s.contains('\n') && !s.starts_with([' ', '\n']) && s.chars().all(printable);
    if block {
        let body = s.trim_end_matches('\n');
        let breaks = s.len() - body.len();
        out.push_str(match breaks {
            0 => "|-",
            1 => "|",
            _ => "|+",
        });
        for line in body.split('\n') {
            out.push('\n');
            if !line.is_empty() {
                spaces(out, indent + 2);
                out.push_str(line);
            }
        }
        for _ in 1..breaks {
            out.push('\n');
        }
        return;
    }
    if !needs_quotes(s) {
        out.push_str(s);
        return;
    }
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if !printable(c) || c == '\u{85}' => {
                out.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yaml(json: &str) -> String {
        from_json(&json::parse(json).unwrap().root)
    }

    fn json_of(yaml: &str) -> String {
        write_json(&to_json(yaml).unwrap().value)
    }

    fn err(yaml: &str) -> Error {
        to_json(yaml).unwrap_err()
    }

    #[test]
    fn nested_object() {
        assert_eq!(
            yaml(r#"{"name": "api", "ports": [80, 443], "tls": {"enabled": true}}"#),
            "name: api\nports:\n  - 80\n  - 443\ntls:\n  enabled: true\n"
        );
        assert_eq!(
            yaml("[[1, 2], {\"a\": {}}, []]"),
            "- - 1\n  - 2\n- a: {}\n- []\n"
        );
        assert_eq!(yaml("[1.0, 1e3]"), "- 1.0\n- 1e3\n");
    }

    #[test]
    fn strings_that_look_like_other_types() {
        assert_eq!(
            yaml(r#"{"a": "true", "b": "123", "c": "", "d": "null"}"#),
            "a: \"true\"\nb: \"123\"\nc: \"\"\nd: \"null\"\n"
        );
        for s in [
            "yes", "0x1F", "1e3", ".nan", "- x", "a: b", "a #b", " a", "...", "~", "{x}",
        ] {
            assert!(needs_quotes(s), "{s}");
        }
        for s in ["api", "hello world", "a#b", "a:b", "é", "1.2.3"] {
            assert!(!needs_quotes(s), "{s}");
        }
    }

    #[test]
    fn multi_line_strings() {
        assert_eq!(
            yaml(r#"{"a": "line one\nline two"}"#),
            "a: |-\n  line one\n  line two\n"
        );
        assert_eq!(yaml(r#"["x\n"]"#), "- |\n  x\n");
        assert_eq!(yaml(r#"["x\n\n"]"#), "- |+\n  x\n\n");
        assert_eq!(yaml(r#"[" x\ny"]"#), "- \" x\\ny\"\n");
    }

    #[test]
    fn simple_mapping() {
        assert_eq!(
            json_of("name: api\nreplicas: 3\n"),
            "{\n  \"name\": \"api\",\n  \"replicas\": 3\n}"
        );
    }

    #[test]
    fn core_schema() {
        assert_eq!(
            json_of(
                "[~, null, '', true, False, 0x1F, 0o17, +12, 007, 1., .5, -1.5e+3, '3', \"x\"]"
            ),
            json_of("[null, null, '', true, false, 31, 15, 12, 7, 1.0, 0.5, -1.5e+3, '3', x]")
        );
        assert_eq!(
            write_json(&Value::Num(radix("FFFFFFFFFFFFFFFFFFFFFFFF", 16).unwrap())),
            "79228162514264337593543950335"
        );
        assert_eq!(json_of("1."), "1.0");
        assert_eq!(json_of("[+.5, -0]"), "[\n  0.5,\n  -0\n]");
    }

    #[test]
    fn keys_become_strings() {
        assert_eq!(
            json_of("1: a\ntrue: b\n~: c\n"),
            "{\n  \"1\": \"a\",\n  \"true\": \"b\",\n  \"~\": \"c\"\n}"
        );
    }

    #[test]
    fn aliases_expanded() {
        let c = to_json("base: &b {x: 1}\ncopy: *b\n").unwrap();
        assert_eq!(
            write_json(&c.value),
            "{\n  \"base\": {\n    \"x\": 1\n  },\n  \"copy\": {\n    \"x\": 1\n  }\n}"
        );
        assert!(c.notes.is_empty());
    }

    #[test]
    fn comments_dropped() {
        let c = to_json("# replicas for prod\nreplicas: 3 # three\n").unwrap();
        assert_eq!(c.notes, [COMMENTS_NOTE]);
        for none in [
            "a: \"x # y\"\n",
            "a: 'x # y'\n",
            "a: |\n  # not a comment\nb: 1\n",
            "a#b: c#d\n",
        ] {
            assert!(to_json(none).unwrap().notes.is_empty(), "{none}");
        }
    }

    #[test]
    fn yaml_11_booleans_and_tags() {
        let c = to_json("enabled: yes\n").unwrap();
        assert_eq!(write_json(&c.value), "{\n  \"enabled\": \"yes\"\n}");
        assert_eq!(c.notes, [yes_note("yes")]);
        let c = to_json("a: !thing 1\nb: !!str 2\n").unwrap();
        assert_eq!(write_json(&c.value), "{\n  \"a\": 1,\n  \"b\": \"2\"\n}");
        assert_eq!(c.notes, [tags_note("!thing")]);
    }

    #[test]
    fn cannot_convert() {
        let e = err("a: 1\n---\nb: 2\n");
        assert_eq!(e.line, 2);
        assert_eq!(
            e.message,
            "this YAML has 2 documents. One document is converted at a time."
        );
        let e = err("x: 1\nratio: .nan\n");
        assert_eq!(
            (e.line, e.message.as_str()),
            (2, "JSON has no value for not-a-number.")
        );
        assert_eq!(err("a: -.inf").message, "JSON has no value for infinity.");
        assert!(
            err("? [a, b]\n: c\n")
                .message
                .contains("JSON keys can only be text")
        );
        assert!(err("a: [1, 2\n").message.ends_with('.'));
        assert!(err("# only a comment\n").message.contains("no YAML value"));
    }

    #[test]
    fn alias_bomb_stops_quickly() {
        let mut bomb = String::from(
            "a: &a [\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\",\"lol\"]\n",
        );
        let names = ["b", "c", "d", "e", "f", "g", "h", "i"];
        let mut prev = "a";
        for n in names {
            bomb.push_str(&format!(
                "{n}: &{n} [{}]\n",
                vec![format!("*{prev}"); 9].join(",")
            ));
            prev = n;
        }
        let started = std::time::Instant::now();
        let e = err(&bomb);
        assert!(e.message.contains("over 10 MB"), "{}", e.message);
        assert!(started.elapsed().as_secs_f64() < 2.0);
    }

    #[test]
    fn errors_have_lines_and_columns() {
        let e = err("a: b\nc: [d\n");
        assert!(e.line >= 2, "{e}");
        let e = err("a:\n  - b\n c: d\n");
        assert!(e.to_string().starts_with("Line "), "{e}");
    }

    /// The same tree: strings by value, numbers by literal.
    fn same(node: &Node<'_>, value: &Value) -> bool {
        match (node, value) {
            (Node::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|((k, x), (l, y))| k.value == *l && same(x, y))
            }
            (Node::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same(x, y))
            }
            (Node::Str(s), Value::Str(t)) => s.value == *t,
            (Node::Num(n), Value::Num(m)) => n == m,
            (Node::Bool(a), Value::Bool(b)) => a == b,
            (Node::Null, Value::Null) => true,
            _ => false,
        }
    }

    #[test]
    fn round_trip_over_the_json_fixtures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/json");
        let mut checked = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.starts_with("y_") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let parsed = json::parse_bytes(&bytes).unwrap();
            let text = from_json(&parsed.root);
            let back = to_json(&text).unwrap_or_else(|e| panic!("{name}: {e}\n{text}"));
            assert!(
                same(&parsed.root, &back.value),
                "{name}:\n{text}\n{:?}",
                back.value
            );
            checked += 1;
        }
        assert_eq!(checked, 95);
    }
}
