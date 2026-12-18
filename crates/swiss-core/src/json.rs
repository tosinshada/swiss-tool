//! Strict JSON (RFC 8259) into a lossless tree that keeps number and string literals as
//! written, with errors that give the line, the column and what was expected in plain words.

use std::borrow::Cow;
use std::fmt;

/// Objects and arrays may nest this deep.
pub const MAX_DEPTH: usize = 512;

/// A JSON value. Strings and numbers keep the text they were written with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node<'a> {
    Object(Vec<(Str<'a>, Node<'a>)>),
    Array(Vec<Node<'a>>),
    Str(Str<'a>),
    /// A number literal exactly as written.
    Num(&'a str),
    Bool(bool),
    Null,
}

/// A string as written (with its quotes and escapes) and as decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Str<'a> {
    pub raw: &'a str,
    pub value: Cow<'a, str>,
}

/// A key found more than once in one object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicate {
    pub key: String,
    /// The line of its first repeat.
    pub line: usize,
}

/// A parsed document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed<'a> {
    pub root: Node<'a>,
    pub duplicates: Vec<Duplicate>,
}

/// Where parsing stopped and why. Lines and columns count from 1; columns count characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Byte offset into the text given to [`parse`].
    pub offset: usize,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for Error {}

/// The line and column (from 1, columns in characters) of a byte offset.
pub fn line_column(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (line, before[line_start..].chars().count() + 1)
}

/// Parses `bytes` as UTF-8 JSON. Bytes that are not UTF-8 are an error.
pub fn parse_bytes(bytes: &[u8]) -> Result<Parsed<'_>, Error> {
    match std::str::from_utf8(bytes) {
        Ok(text) => parse(text),
        Err(e) => {
            let valid = std::str::from_utf8(&bytes[..e.valid_up_to()]).unwrap_or_default();
            let (line, column) = line_column(valid, valid.len());
            Err(Error {
                offset: e.valid_up_to(),
                line,
                column,
                message: "this is not valid UTF-8 text.".into(),
            })
        }
    }
}

/// Whether `text` is strict JSON, as [`parse`] would say, without building anything: for
/// checking large text quickly. A test holds it to [`parse`] over the JSON test suite.
pub fn is_valid(text: &str) -> bool {
    check(
        text.as_bytes(),
        if text.starts_with('\u{FEFF}') { 3 } else { 0 },
    )
    .is_some()
}

fn space(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        i += 1;
    }
    i
}

/// The end of the string starting at `b[i] == b'"'`.
fn check_string(b: &[u8], mut i: usize) -> Option<usize> {
    i += 1;
    loop {
        match *b.get(i)? {
            b'"' => return Some(i + 1),
            b'\\' => match *b.get(i + 1)? {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => i += 2,
                b'u' => {
                    let digits = b.get(i + 2..i + 6)?;
                    if !digits.iter().all(u8::is_ascii_hexdigit) {
                        return None;
                    }
                    i += 6;
                }
                _ => return None,
            },
            0x00..=0x1F => return None,
            _ => i += 1,
        }
    }
}

fn digits(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b'0'..=b'9')) {
        i += 1;
    }
    i
}

/// The end of the number starting at `i`.
fn check_number(b: &[u8], mut i: usize) -> Option<usize> {
    if b.get(i) == Some(&b'-') {
        i += 1;
    }
    match *b.get(i)? {
        b'0' => {
            i += 1;
            if matches!(b.get(i), Some(b'0'..=b'9')) {
                return None;
            }
        }
        b'1'..=b'9' => i = digits(b, i),
        _ => return None,
    }
    if b.get(i) == Some(&b'.') {
        if !matches!(b.get(i + 1), Some(b'0'..=b'9')) {
            return None;
        }
        i = digits(b, i + 1);
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !matches!(b.get(i), Some(b'0'..=b'9')) {
            return None;
        }
        i = digits(b, i);
    }
    Some(i)
}

/// Checks the document from `i`, with an explicit stack so deep nesting cannot overflow.
fn check(b: &[u8], i: usize) -> Option<()> {
    // Open containers, innermost last: true for an object, false for an array.
    let mut open: Vec<bool> = Vec::new();
    let mut i = space(b, i);
    // Each pass reads one value at `i`, then what follows it.
    loop {
        match *b.get(i)? {
            b'{' | b'[' => {
                let object = b[i] == b'{';
                if open.len() >= MAX_DEPTH {
                    return None;
                }
                open.push(object);
                i = space(b, i + 1);
                let close = if object { b'}' } else { b']' };
                if b.get(i) == Some(&close) {
                    open.pop();
                    i += 1;
                } else {
                    if object {
                        i = object_key(b, i)?;
                    }
                    continue;
                }
            }
            b'"' => i = check_string(b, i)?,
            b'-' | b'0'..=b'9' => i = check_number(b, i)?,
            b't' if b[i..].starts_with(b"true") => i += 4,
            b'f' if b[i..].starts_with(b"false") => i += 5,
            b'n' if b[i..].starts_with(b"null") => i += 4,
            _ => return None,
        }
        // After a value: close containers, or move on to the next item.
        loop {
            i = space(b, i);
            let Some(&object) = open.last() else {
                return (i == b.len()).then_some(());
            };
            match *b.get(i)? {
                b',' => {
                    i = space(b, i + 1);
                    if object {
                        i = object_key(b, i)?;
                    }
                    break;
                }
                b'}' if object => {
                    open.pop();
                    i += 1;
                }
                b']' if !object => {
                    open.pop();
                    i += 1;
                }
                _ => return None,
            }
        }
    }
}

/// Reads `"key" :` at `i`, returning where the value starts.
fn object_key(b: &[u8], i: usize) -> Option<usize> {
    if b.get(i) != Some(&b'"') {
        return None;
    }
    let i = space(b, check_string(b, i)?);
    (b.get(i) == Some(&b':')).then(|| space(b, i + 1))
}

/// Parses strict JSON. A leading byte order mark is skipped.
pub fn parse(text: &str) -> Result<Parsed<'_>, Error> {
    let start = if text.starts_with('\u{FEFF}') { 3 } else { 0 };
    let mut p = Parser {
        text,
        bytes: text.as_bytes(),
        pos: start,
        depth: 0,
        duplicates: Vec::new(),
    };
    p.skip_space()?;
    if p.pos >= p.bytes.len() {
        return Err(p.error_at(p.pos, "there is no JSON here. Expected a value."));
    }
    let root = p.value()?;
    p.skip_space()?;
    if p.pos < p.bytes.len() {
        return Err(p.error_at(
            p.pos,
            "there is more text after the JSON value. Expected the end of the input.",
        ));
    }
    Ok(Parsed {
        root,
        duplicates: p.duplicates,
    })
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
    duplicates: Vec<Duplicate>,
}

impl<'a> Parser<'a> {
    fn error_at(&self, offset: usize, message: impl Into<String>) -> Error {
        let (line, column) = line_column(self.text, offset);
        Error {
            offset,
            line,
            column,
            message: message.into(),
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    /// Skips JSON whitespace, explaining comments, which JSON does not allow.
    fn skip_space(&mut self) -> Result<(), Error> {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                b'/' if matches!(self.bytes.get(self.pos + 1), Some(b'/' | b'*')) => {
                    return Err(self.error_at(self.pos, "JSON does not allow comments."));
                }
                _ => break,
            }
        }
        Ok(())
    }

    /// What is at `pos`, for "expected X" messages.
    fn unexpected(&self, expected: &str) -> Error {
        match self.peek() {
            None => self.error_at(
                self.pos,
                format!("the input ends before the JSON is complete. Expected {expected}."),
            ),
            Some(_) => self.error_at(self.pos, format!("expected {expected}.")),
        }
    }

    fn value(&mut self) -> Result<Node<'a>, Error> {
        match self.peek() {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => Ok(Node::Str(self.string()?)),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.literal("true", Node::Bool(true)),
            Some(b'f') => self.literal("false", Node::Bool(false)),
            Some(b'n') => self.literal("null", Node::Null),
            Some(b'\'') => Err(self.error_at(
                self.pos,
                "JSON strings use double quotes, not single quotes.",
            )),
            _ => Err(self.unexpected("a value")),
        }
    }

    fn literal(&mut self, word: &str, node: Node<'a>) -> Result<Node<'a>, Error> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            Ok(node)
        } else {
            Err(self.unexpected("a value"))
        }
    }

    fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(self.error_at(
                self.pos,
                format!("the JSON nests more than {MAX_DEPTH} levels deep."),
            ));
        }
        Ok(())
    }

    fn object(&mut self) -> Result<Node<'a>, Error> {
        self.enter()?;
        self.pos += 1;
        let mut members: Vec<(Str<'a>, Node<'a>)> = Vec::new();
        let mut seen: std::collections::HashSet<Cow<'a, str>> = std::collections::HashSet::new();
        let mut reported: Vec<Cow<'a, str>> = Vec::new();
        self.skip_space()?;
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Node::Object(members));
        }
        loop {
            self.skip_space()?;
            let key_at = self.pos;
            let key = match self.peek() {
                Some(b'"') => self.string()?,
                Some(b'}') if !members.is_empty() => {
                    return Err(self.error_at(self.pos, "JSON does not allow a comma before `}`."));
                }
                Some(b'\'') => {
                    return Err(self.error_at(
                        self.pos,
                        "JSON strings use double quotes, not single quotes.",
                    ));
                }
                Some(b) if b.is_ascii_alphabetic() || b == b'_' || b == b'$' => {
                    return Err(
                        self.error_at(self.pos, "JSON object keys must be in double quotes.")
                    );
                }
                _ => return Err(self.unexpected("a key in double quotes")),
            };
            if !seen.insert(key.value.clone()) && !reported.contains(&key.value) {
                reported.push(key.value.clone());
                self.duplicates.push(Duplicate {
                    key: key.value.clone().into_owned(),
                    line: line_column(self.text, key_at).0,
                });
            }
            self.skip_space()?;
            if self.peek() != Some(b':') {
                return Err(self.unexpected("`:` after the key"));
            }
            self.pos += 1;
            self.skip_space()?;
            let value = self.value()?;
            members.push((key, value));
            self.skip_space()?;
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(Node::Object(members));
                }
                _ => return Err(self.unexpected("`,` or `}`")),
            }
        }
    }

    fn array(&mut self) -> Result<Node<'a>, Error> {
        self.enter()?;
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_space()?;
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Node::Array(items));
        }
        loop {
            self.skip_space()?;
            if self.peek() == Some(b']') && !items.is_empty() {
                return Err(self.error_at(self.pos, "JSON does not allow a comma before `]`."));
            }
            items.push(self.value()?);
            self.skip_space()?;
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(Node::Array(items));
                }
                _ => return Err(self.unexpected("`,` or `]`")),
            }
        }
    }

    fn number(&mut self) -> Result<Node<'a>, Error> {
        let start = self.pos;
        let bad = |p: &Self| p.error_at(start, "this number is not valid JSON.");
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.error_at(start, "JSON numbers cannot start with a 0."));
                }
            }
            Some(b'1'..=b'9') => self.digits(),
            _ => return Err(bad(self)),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(bad(self));
            }
            self.digits();
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(bad(self));
            }
            self.digits();
        }
        Ok(Node::Num(&self.text[start..self.pos]))
    }

    fn digits(&mut self) {
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
    }

    fn string(&mut self) -> Result<Str<'a>, Error> {
        let start = self.pos;
        self.pos += 1;
        let mut decoded: Option<String> = None;
        let mut run = self.pos;
        loop {
            let Some(b) = self.peek() else {
                return Err(self.error_at(start, "this string has no closing `\"`."));
            };
            match b {
                b'"' => {
                    let raw = &self.text[start..=self.pos];
                    let value = match decoded {
                        Some(mut s) => {
                            s.push_str(&self.text[run..self.pos]);
                            Cow::Owned(s)
                        }
                        None => Cow::Borrowed(&self.text[start + 1..self.pos]),
                    };
                    self.pos += 1;
                    return Ok(Str { raw, value });
                }
                b'\\' => {
                    let s = decoded.get_or_insert_with(String::new);
                    s.push_str(&self.text[run..self.pos]);
                    let escape_at = self.pos;
                    self.pos += 1;
                    let c = match self.peek() {
                        Some(b'"') => '"',
                        Some(b'\\') => '\\',
                        Some(b'/') => '/',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'n') => '\n',
                        Some(b'r') => '\r',
                        Some(b't') => '\t',
                        Some(b'u') => {
                            let unit = self.hex4(escape_at)?;
                            self.pos += 4;
                            let c = if (0xD800..0xDC00).contains(&unit)
                                && self.bytes[self.pos + 1..].starts_with(b"\\u")
                            {
                                let save = self.pos;
                                self.pos += 2;
                                match self.hex4(escape_at) {
                                    Ok(low) if (0xDC00..0xE000).contains(&low) => {
                                        self.pos += 4;
                                        let c = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                                        char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER)
                                    }
                                    Ok(_) => {
                                        self.pos = save;
                                        char::REPLACEMENT_CHARACTER
                                    }
                                    Err(e) => return Err(e),
                                }
                            } else {
                                char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER)
                            };
                            s.push(c);
                            run = self.pos + 1;
                            self.pos += 1;
                            continue;
                        }
                        _ => {
                            return Err(self.error_at(
                                escape_at,
                                "this `\\` escape is not valid JSON. Use \\\" \\\\ \\/ \\b \\f \\n \\r \\t or \\u and four hex digits.",
                            ));
                        }
                    };
                    s.push(c);
                    self.pos += 1;
                    run = self.pos;
                }
                0x00..=0x1F => {
                    return Err(self.error_at(
                        self.pos,
                        "a control character such as a tab or line break must be written as an escape inside a string.",
                    ));
                }
                _ => self.pos += 1,
            }
        }
    }

    /// The four hex digits after `\u` at `pos` (which points at the `u`).
    fn hex4(&self, escape_at: usize) -> Result<u32, Error> {
        let digits = self.bytes.get(self.pos + 1..self.pos + 5);
        let value = digits.and_then(|d| {
            d.iter()
                .try_fold(0u32, |acc, &b| Some(acc << 4 | (b as char).to_digit(16)?))
        });
        value.ok_or_else(|| self.error_at(escape_at, "`\\u` must be followed by four hex digits."))
    }
}

/// How Format indents each level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Indent {
    #[default]
    Two,
    Four,
    Tab,
}

impl Indent {
    fn text(self) -> &'static str {
        match self {
            Indent::Two => "  ",
            Indent::Four => "    ",
            Indent::Tab => "\t",
        }
    }
}

/// Each member and element on its own line, `": "` after keys, literals as written.
pub fn format(node: &Node<'_>, indent: Indent) -> String {
    let mut out = String::new();
    write_pretty(&mut out, node, indent.text(), 0);
    out
}

fn write_pretty(out: &mut String, node: &Node<'_>, unit: &str, level: usize) {
    match node {
        Node::Object(members) if members.is_empty() => out.push_str("{}"),
        Node::Array(items) if items.is_empty() => out.push_str("[]"),
        Node::Object(members) => {
            out.push_str("{\n");
            for (i, (key, value)) in members.iter().enumerate() {
                push_indent(out, unit, level + 1);
                out.push_str(key.raw);
                out.push_str(": ");
                write_pretty(out, value, unit, level + 1);
                out.push_str(if i + 1 < members.len() { ",\n" } else { "\n" });
            }
            push_indent(out, unit, level);
            out.push('}');
        }
        Node::Array(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                push_indent(out, unit, level + 1);
                write_pretty(out, item, unit, level + 1);
                out.push_str(if i + 1 < items.len() { ",\n" } else { "\n" });
            }
            push_indent(out, unit, level);
            out.push(']');
        }
        leaf => write_leaf(out, leaf),
    }
}

fn push_indent(out: &mut String, unit: &str, level: usize) {
    for _ in 0..level {
        out.push_str(unit);
    }
}

fn write_leaf(out: &mut String, node: &Node<'_>) {
    match node {
        Node::Str(s) => out.push_str(s.raw),
        Node::Num(n) => out.push_str(n),
        Node::Bool(true) => out.push_str("true"),
        Node::Bool(false) => out.push_str("false"),
        Node::Null => out.push_str("null"),
        Node::Object(_) | Node::Array(_) => unreachable!("containers are written by the caller"),
    }
}

/// No whitespace outside strings.
pub fn minify(node: &Node<'_>) -> String {
    let mut out = String::new();
    write_min(&mut out, node);
    out
}

fn write_min(out: &mut String, node: &Node<'_>) {
    match node {
        Node::Object(members) => {
            out.push('{');
            for (i, (key, value)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(key.raw);
                out.push(':');
                write_min(out, value);
            }
            out.push('}');
        }
        Node::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_min(out, item);
            }
            out.push(']');
        }
        leaf => write_leaf(out, leaf),
    }
}

/// Orders every object's members by key, at every depth, in code point order. Members with
/// the same key keep their order.
pub fn sort_keys(node: &mut Node<'_>) {
    match node {
        Node::Object(members) => {
            members.sort_by(|a, b| a.0.value.cmp(&b.0.value));
            for (_, value) in members {
                sort_keys(value);
            }
        }
        Node::Array(items) => items.iter_mut().for_each(sort_keys),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"b":1,"a":[true,null,{}],"c":"x\u00e9"}"#;

    fn err(text: &str) -> Error {
        parse(text).unwrap_err()
    }

    #[test]
    fn format_two_spaces() {
        let p = parse(SAMPLE).unwrap();
        assert_eq!(
            format(&p.root, Indent::Two),
            "{\n  \"b\": 1,\n  \"a\": [\n    true,\n    null,\n    {}\n  ],\n  \"c\": \"x\\u00e9\"\n}"
        );
        assert!(format(&p.root, Indent::Tab).contains("\n\t\"b\": 1,"));
        assert!(format(&p.root, Indent::Four).contains("\n    \"b\": 1,"));
    }

    #[test]
    fn minify_round_trip() {
        let formatted = format(&parse(SAMPLE).unwrap().root, Indent::Two);
        assert_eq!(minify(&parse(&formatted).unwrap().root), SAMPLE);
    }

    #[test]
    fn numbers_kept_as_written() {
        let out = format(
            &parse("[1.0, 1e3, 12345678901234567890123]").unwrap().root,
            Indent::Two,
        );
        for n in ["1.0", "1e3", "12345678901234567890123"] {
            assert!(out.contains(n), "{n} in {out}");
        }
        assert_eq!(
            minify(&parse("[-0.5E+10, 0]").unwrap().root),
            "[-0.5E+10,0]"
        );
    }

    #[test]
    fn nested_sort() {
        let mut p = parse(r#"{"b":{"z":1,"y":2},"a":0}"#).unwrap();
        sort_keys(&mut p.root);
        assert_eq!(minify(&p.root), r#"{"a":0,"b":{"y":2,"z":1}}"#);
        // Stable for equal keys, and by decoded value: "\u0061" is "a".
        let mut p = parse(r#"{"b":1,"a":1,"\u0061":2,"A":3}"#).unwrap();
        sort_keys(&mut p.root);
        assert_eq!(minify(&p.root), r#"{"A":3,"a":1,"\u0061":2,"b":1}"#);
    }

    #[test]
    fn bom_is_skipped() {
        assert_eq!(minify(&parse("\u{FEFF}[1]").unwrap().root), "[1]");
    }

    #[test]
    fn missing_comma() {
        let e = err("{\"a\": 1\n\"b\": 2}");
        assert_eq!((e.line, e.column), (2, 1));
        assert_eq!(e.to_string(), "Line 2, column 1: expected `,` or `}`.");
    }

    #[test]
    fn trailing_commas() {
        let e = err("[1, 2,]");
        assert_eq!((e.line, e.column), (1, 7));
        assert_eq!(e.message, "JSON does not allow a comma before `]`.");
        let e = err("{\"a\": 1,}");
        assert_eq!(e.message, "JSON does not allow a comma before `}`.");
    }

    #[test]
    fn plain_language_for_common_mistakes() {
        assert_eq!(
            err("{\"a\": 1 // note\n}").message,
            "JSON does not allow comments."
        );
        assert_eq!(err("/* x */ 1").message, "JSON does not allow comments.");
        assert_eq!(
            err("{'a': 1}").message,
            "JSON strings use double quotes, not single quotes."
        );
        assert_eq!(
            err("['a']").message,
            "JSON strings use double quotes, not single quotes."
        );
        assert_eq!(
            err("{a: 1}").message,
            "JSON object keys must be in double quotes."
        );
        assert!(err("").message.contains("no JSON here"));
        assert!(err("[1, 2").message.starts_with("the input ends before"));
        assert!(err("[1] x").message.contains("more text after"));
        assert!(err("01").message.contains("cannot start with a 0"));
    }

    #[test]
    fn columns_count_characters() {
        let e = err("[\"é\", ]");
        assert_eq!(e.column, 7);
    }

    #[test]
    fn duplicates_are_recorded() {
        let p = parse("{\"id\": 1, \"id\": 2}").unwrap();
        assert_eq!(minify(&p.root), "{\"id\":1,\"id\":2}", "both kept");
        assert_eq!(
            p.duplicates,
            [Duplicate {
                key: "id".into(),
                line: 1
            }]
        );
        let p = parse("{\"a\": 1,\n\"a\": 2,\n\"a\": 3}").unwrap();
        assert_eq!(p.duplicates.len(), 1, "reported once");
        assert_eq!(p.duplicates[0].line, 2);
    }

    #[test]
    fn strings_decode() {
        let p = parse(r#""a\n\u00e9\ud83d\ude00\ud800x""#).unwrap();
        let Node::Str(s) = p.root else { panic!() };
        assert_eq!(s.value, "a\né😀\u{FFFD}x");
        assert_eq!(s.raw, r#""a\n\u00e9\ud83d\ude00\ud800x""#);
    }

    #[test]
    fn depth_limit() {
        let deep = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
        assert!(parse(&deep).is_ok());
        let deeper = "[".repeat(MAX_DEPTH + 1) + &"]".repeat(MAX_DEPTH + 1);
        assert!(err(&deeper).message.contains("more than 512 levels"));
    }

    #[test]
    fn is_valid_agrees_with_parse() {
        let cases = [
            "",
            " ",
            "1",
            "-0",
            "01",
            "1.",
            "1.5e",
            "1e+5",
            "[]",
            "[1,]",
            "[,1]",
            "[1 2]",
            "{}",
            "{\"a\":1}",
            "{\"a\":1,}",
            "{\"a\" 1}",
            "{a:1}",
            "{\"a\":1}x",
            "\"\\u12\"",
            "\"\\ud83d\\ude00\"",
            "\"\\x\"",
            "\"a\tb\"",
            "[1]//",
            "\u{FEFF}[true, false, null]",
            "[[[]]]",
            "[[[]]",
            "]",
            "{\"a\":[1,{\"b\":null}]}",
            "nul",
            "truex",
            "[\"a\" , \"b\" ]",
        ];
        for case in cases {
            assert_eq!(is_valid(case), parse(case).is_ok(), "{case:?}");
        }
        let deep_ok = format!("{}{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
        let deep_bad = format!("{}{}", "[".repeat(MAX_DEPTH + 1), "]".repeat(MAX_DEPTH + 1));
        assert!(is_valid(&deep_ok) && parse(&deep_ok).is_ok());
        assert!(!is_valid(&deep_bad) && parse(&deep_bad).is_err());
    }

    #[test]
    fn json_test_suite() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/json");
        let mut checked = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let bytes = std::fs::read(&path).unwrap();
            if let Ok(text) = std::str::from_utf8(&bytes) {
                assert_eq!(
                    is_valid(text),
                    parse(text).is_ok(),
                    "is_valid disagrees on {name}"
                );
            }
            if name.starts_with("y_") {
                assert!(
                    parse_bytes(&bytes).is_ok(),
                    "{name} should parse: {:?}",
                    parse_bytes(&bytes).err()
                );
                checked += 1;
            } else if name.starts_with("n_") {
                assert!(parse_bytes(&bytes).is_err(), "{name} should be rejected");
                checked += 1;
            }
        }
        assert_eq!(checked, 283);
    }
}
