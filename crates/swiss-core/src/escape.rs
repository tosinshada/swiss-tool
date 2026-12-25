//! Escaping text as a string for JSON, C#, JavaScript, SQL, CSV or regex, and back.

use std::fmt::Write;

use crate::json::{self, Error, line_column};

/// What the escaped string is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Json,
    CSharp,
    JavaScript,
    Sql,
    Csv,
    Regex,
}

impl Format {
    pub const ALL: [Format; 6] = [
        Format::Json,
        Format::CSharp,
        Format::JavaScript,
        Format::Sql,
        Format::Csv,
        Format::Regex,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Format::Json => "JSON",
            Format::CSharp => "C#",
            Format::JavaScript => "JavaScript",
            Format::Sql => "SQL",
            Format::Csv => "CSV",
            Format::Regex => "Regex",
        }
    }

    /// Whether the escaped string can be wrapped in quotes.
    pub fn has_quotes(self) -> bool {
        self != Format::Regex
    }

    /// Whether characters can be written as `\u` escapes.
    pub fn has_unicode_escapes(self) -> bool {
        matches!(self, Format::Json | Format::CSharp | Format::JavaScript)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub format: Format,
    /// Line breaks are written as CRLF rather than LF.
    pub crlf: bool,
    pub quotes: bool,
    pub non_ascii: bool,
    /// Removes the whitespace from JSON before escaping it.
    pub compact: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Escaped {
    pub text: String,
    /// Compacting was asked for, but the input is not JSON.
    pub not_json: bool,
}

/// `text` with every line break written as `eol`.
fn line_breaks(text: &str, eol: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                out.push_str(eol);
            }
            '\n' => out.push_str(eol),
            c => out.push(c),
        }
    }
    out
}

pub fn escape(text: &str, options: Options) -> Escaped {
    let o = options;
    let mut not_json = false;
    let mut compacted = None;
    if o.compact && o.format != Format::Regex && !text.trim().is_empty() {
        match json::parse(text) {
            Ok(parsed) => compacted = Some(json::minify(&parsed.root)),
            Err(_) => not_json = true,
        }
    }
    let text = line_breaks(
        compacted.as_deref().unwrap_or(text),
        if o.crlf { "\r\n" } else { "\n" },
    );
    let text = match o.format {
        Format::Json | Format::CSharp | Format::JavaScript => code_string(&text, o),
        Format::Sql => {
            let body = text.replace('\'', "''");
            if o.quotes { format!("'{body}'") } else { body }
        }
        Format::Csv => {
            let needed = text.contains([',', '"', '\n', '\r'])
                || text.starts_with(' ')
                || text.ends_with(' ');
            if o.quotes || needed {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text
            }
        }
        Format::Regex => {
            let mut out = String::with_capacity(text.len() + 8);
            for c in text.chars() {
                match c {
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    '\\' | '^' | '$' | '.' | '|' | '?' | '*' | '+' | '(' | ')' | '[' | ']'
                    | '{' | '}' => {
                        out.push('\\');
                        out.push(c);
                    }
                    c => out.push(c),
                }
            }
            out
        }
    };
    Escaped { text, not_json }
}

fn push_units(out: &mut String, c: char) {
    for unit in c.encode_utf16(&mut [0; 2]) {
        write!(out, "\\u{unit:04x}").expect("writing to a String");
    }
}

fn code_string(text: &str, o: Options) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    if o.quotes {
        out.push('"');
    }
    for c in text.chars() {
        let short = match c {
            '"' => Some("\\\""),
            '\\' => Some("\\\\"),
            '\n' => Some("\\n"),
            '\r' => Some("\\r"),
            '\t' => Some("\\t"),
            '\u{8}' => Some("\\b"),
            '\u{c}' => Some("\\f"),
            '\u{b}' if o.format != Format::Json => Some("\\v"),
            '\0' if o.format == Format::CSharp => Some("\\0"),
            '\u{7}' if o.format == Format::CSharp => Some("\\a"),
            _ => None,
        };
        // JavaScript before 2019 and C# end the line at these two, so a string can't hold them.
        let separator = matches!(c, '\u{2028}' | '\u{2029}') && o.format != Format::Json;
        if let Some(short) = short {
            out.push_str(short);
        } else if c.is_control() || separator || (o.non_ascii && !c.is_ascii()) {
            push_units(&mut out, c);
        } else {
            out.push(c);
        }
    }
    if o.quotes {
        out.push('"');
    }
    out
}

/// What reading a quoted string found.
enum Quoted {
    Text(String),
    /// Text follows the closing quote, so the quotes are part of the text.
    NotOneString,
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
    format: Format,
}

type Read<T> = Result<T, Error>;

impl<'a> Reader<'a> {
    fn error<T>(&self, offset: usize, message: impl Into<String>) -> Read<T> {
        let (line, column) = line_column(self.text, offset);
        Err(Error {
            offset,
            line,
            column,
            message: message.into(),
        })
    }

    fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn next(&mut self) -> Option<char> {
        let c = self.rest().chars().next()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Up to `max` hex digits, at least `min`.
    fn hex(&mut self, start: usize, min: usize, max: usize) -> Read<u32> {
        let len = self
            .rest()
            .bytes()
            .take(max)
            .take_while(u8::is_ascii_hexdigit)
            .count();
        if len < min {
            let shown = &self.text[start..self.pos];
            let need = if min == max {
                format!("{min}")
            } else {
                format!("{min} to {max}")
            };
            let digits = if need == "1" { "digit" } else { "digits" };
            return self.error(
                start,
                format!("`{shown}` needs {need} hex {digits} after it."),
            );
        }
        let value = u32::from_str_radix(&self.rest()[..len], 16).expect("hex digits");
        self.pos += len;
        Ok(value)
    }

    fn scalar(&self, start: usize, value: u32) -> Read<char> {
        match char::from_u32(value) {
            Some(c) => Ok(c),
            None if (0xD800..0xE000).contains(&value) => self.error(
                start,
                format!(
                    "`{}` is half of a surrogate pair, so it is not a character on its own.",
                    &self.text[start..self.pos]
                ),
            ),
            None => self.error(
                start,
                format!(
                    "`{}` is past the last Unicode character.",
                    &self.text[start..self.pos]
                ),
            ),
        }
    }

    /// A UTF-16 unit from `\u`, joined with a second one when it starts a pair.
    fn unit(&mut self, start: usize, value: u32) -> Read<char> {
        if (0xD800..0xDC00).contains(&value) && self.rest().starts_with("\\u") {
            let back = self.pos;
            self.pos += 2;
            if let Ok(low) = self.hex(back, 4, 4)
                && (0xDC00..0xE000).contains(&low)
            {
                return self.scalar(start, 0x10000 + ((value - 0xD800) << 10) + (low - 0xDC00));
            }
            self.pos = back;
        }
        self.scalar(start, value)
    }

    /// The escape whose backslash is at `start`; `pos` is just past the backslash.
    fn escape(&mut self, start: usize, out: &mut String) -> Read<()> {
        use Format::*;
        let format = self.format;
        let Some(c) = self.next() else {
            return self.error(start, "a backslash at the end escapes nothing.");
        };
        let code = matches!(format, Json | CSharp | JavaScript);
        let simple = match c {
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            'f' => Some('\u{c}'),
            'b' if code => Some('\u{8}'),
            'v' if format != Json => Some('\u{b}'),
            '"' | '\\' if code => Some(c),
            '/' if format == Json => Some('/'),
            '\'' if format == CSharp => Some('\''),
            '0' if format == CSharp => Some('\0'),
            'a' if format == CSharp => Some('\u{7}'),
            'e' if format == CSharp => Some('\u{1b}'),
            _ => None,
        };
        if let Some(c) = simple {
            out.push(c);
            return Ok(());
        }
        match (format, c) {
            (JavaScript, 'u') if self.rest().starts_with('{') => {
                self.pos += 1;
                let value = self.hex(start, 1, 6)?;
                if self.next() != Some('}') {
                    return self.error(start, "`\\u{` needs 1 to 6 hex digits and then `}`.");
                }
                out.push(self.scalar(start, value)?);
            }
            (Json | CSharp | JavaScript, 'u') => {
                let value = self.hex(start, 4, 4)?;
                out.push(self.unit(start, value)?);
            }
            (CSharp, 'U') => {
                let value = self.hex(start, 8, 8)?;
                out.push(self.scalar(start, value)?);
            }
            (CSharp, 'x') => {
                let value = self.hex(start, 1, 4)?;
                out.push(self.unit(start, value)?);
            }
            (JavaScript, 'x') => {
                let value = self.hex(start, 2, 2)?;
                out.push(self.scalar(start, value)?);
            }
            (JavaScript, '0'..='7') => {
                // Old octal escapes: up to three digits, no higher than \377.
                let mut value = c as u32 - '0' as u32;
                for _ in 0..2 {
                    match self.rest().bytes().next() {
                        Some(d @ b'0'..=b'7') if value * 8 + u32::from(d - b'0') <= 0xFF => {
                            value = value * 8 + u32::from(d - b'0');
                            self.pos += 1;
                        }
                        _ => break,
                    }
                }
                out.push(self.scalar(start, value)?);
            }
            // A backslash before a line break joins the lines.
            (JavaScript, '\r') => {
                if self.rest().starts_with('\n') {
                    self.pos += 1;
                }
            }
            (JavaScript, '\n' | '\u{2028}' | '\u{2029}') => {}
            (JavaScript, c) => out.push(c),
            (Regex, c) if !c.is_alphanumeric() => out.push(c),
            (Regex, c) => {
                let what = match c {
                    'd' => "any digit",
                    'D' => "anything but a digit",
                    'w' => "any word character",
                    'W' => "anything but a word character",
                    's' => "any space",
                    'S' => "anything but a space",
                    'b' | 'B' | 'A' | 'z' | 'Z' | 'G' => "a position",
                    'p' | 'P' => "a class of characters",
                    '0'..='9' => "an earlier group",
                    _ => {
                        return self.error(
                            start,
                            format!("`\\{c}` is not an escaped character this tool knows."),
                        );
                    }
                };
                return self.error(
                    start,
                    format!(
                        "`\\{c}` matches {what}, so this is a pattern rather than an escaped string."
                    ),
                );
            }
            (format, c) => {
                return self.error(
                    start,
                    format!(
                        "{} has no escape `\\{}`.",
                        format.label(),
                        c.escape_default()
                    ),
                );
            }
        }
        Ok(())
    }

    /// The rest of the text without quotes around it.
    fn plain(&mut self) -> Read<String> {
        let mut out = String::with_capacity(self.rest().len());
        match self.format {
            Format::Sql => return Ok(self.rest().replace("''", "'")),
            Format::Csv => return Ok(self.rest().to_owned()),
            _ => {}
        }
        while let Some(c) = self.next() {
            if c == '\\' {
                self.escape(self.pos - 1, &mut out)?;
            } else {
                out.push(c);
            }
        }
        Ok(out)
    }

    /// A string whose opening quote is at `pos`. With `doubled`, the quote is escaped by
    /// doubling it and backslashes are ordinary.
    fn quoted(&mut self, quote: char, doubled: bool) -> Read<Quoted> {
        let open = self.pos;
        self.pos += quote.len_utf8();
        let mut out = String::with_capacity(self.rest().len());
        loop {
            match self.next() {
                None => {
                    return self.error(
                        open,
                        format!("the `{quote}` that opens here has no closing `{quote}`."),
                    );
                }
                Some(c) if c == quote => {
                    if doubled && self.rest().starts_with(quote) {
                        self.pos += quote.len_utf8();
                        out.push(quote);
                    } else if self.rest().trim().is_empty() {
                        return Ok(Quoted::Text(out));
                    } else {
                        return Ok(Quoted::NotOneString);
                    }
                }
                Some('\\') if !doubled => self.escape(self.pos - 1, &mut out)?,
                Some(c) => out.push(c),
            }
        }
    }
}

/// Turns an escaped string back into text, with or without its quotes.
pub fn unescape(text: &str, format: Format) -> Result<String, Error> {
    let start = text.len() - text.trim_start().len();
    let body = &text[start..];
    let mut r = Reader {
        text,
        pos: start,
        format,
    };
    let first = body.chars().next();
    let quote = match (format, first) {
        (Format::Json | Format::CSharp, Some('"')) => Some(('"', false)),
        (Format::JavaScript, Some(q @ ('"' | '\'' | '`'))) => Some((q, false)),
        (Format::Csv, Some('"')) => Some(('"', true)),
        (Format::Sql, Some('\'')) => Some(('\'', true)),
        (Format::Sql, Some('N' | 'n')) if body[1..].starts_with('\'') => {
            r.pos += 1;
            Some(('\'', true))
        }
        (Format::CSharp, Some('@')) if body[1..].starts_with('"') => {
            r.pos += 1;
            Some(('"', true))
        }
        _ => None,
    };
    if let Some((quote, doubled)) = quote
        && let Quoted::Text(out) = r.quoted(quote, doubled)?
    {
        return Ok(out);
    }
    r.pos = 0;
    r.plain()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(format: Format) -> Options {
        Options {
            format,
            ..Options::default()
        }
    }

    fn quoted(format: Format) -> Options {
        Options {
            quotes: true,
            ..with(format)
        }
    }

    fn run(text: &str, o: Options) -> String {
        escape(text, o).text
    }

    #[test]
    fn code_strings() {
        assert_eq!(
            run(r#"C:\temp "x""#, with(Format::Json)),
            r#"C:\\temp \"x\""#
        );
        assert_eq!(run("a\nb", with(Format::Json)), "a\\nb");
        assert_eq!(run("a\r\nb\rc", with(Format::Json)), "a\\nb\\nc");
        let crlf = Options {
            crlf: true,
            ..with(Format::CSharp)
        };
        assert_eq!(run("a\nb", crlf), "a\\r\\nb");
        let ascii = Options {
            non_ascii: true,
            ..with(Format::Json)
        };
        assert_eq!(run("é😀", ascii), "\\u00e9\\ud83d\\ude00");
        assert_eq!(run("é😀", with(Format::Json)), "é😀");
        assert_eq!(
            run("\0\u{7}\u{b}", with(Format::Json)),
            "\\u0000\\u0007\\u000b"
        );
        assert_eq!(run("\0\u{7}\u{b}", with(Format::CSharp)), "\\0\\a\\v");
        assert_eq!(
            run("\0\u{2028}", with(Format::JavaScript)),
            "\\u0000\\u2028"
        );
    }

    #[test]
    fn sql_csv_and_regex() {
        assert_eq!(run("O'Brien", quoted(Format::Sql)), "'O''Brien'");
        assert_eq!(run("O'Brien", with(Format::Sql)), "O''Brien");
        assert_eq!(run(r#"{"a": 1}"#, with(Format::Csv)), r#""{""a"": 1}""#);
        assert_eq!(run("plain", with(Format::Csv)), "plain");
        assert_eq!(run(" padded", with(Format::Csv)), "\" padded\"");
        assert_eq!(run("a.b(c)?", with(Format::Regex)), r"a\.b\(c\)\?");
    }

    #[test]
    fn compact_first() {
        let o = Options {
            compact: true,
            ..quoted(Format::Json)
        };
        assert_eq!(run(r#"{ "test": "123" }"#, o), r#""{\"test\":\"123\"}""#);
        let plain = Options { quotes: false, ..o };
        let e = escape("hello", plain);
        assert_eq!((e.text.as_str(), e.not_json), ("hello", true));
        assert!(!escape("", plain).not_json);
    }

    #[test]
    fn unescapes_each_format() {
        let ok = |t: &str, f| unescape(t, f).unwrap();
        assert_eq!(ok(r#""{\"a\":1}""#, Format::Json), r#"{"a":1}"#);
        assert_eq!(ok("  \"a\"\n", Format::Json), "a");
        assert_eq!(ok(r"\ud83d\ude00\/", Format::Json), "😀/");
        assert_eq!(ok(r"\x41\e", Format::CSharp), "A\u{1b}");
        assert_eq!(ok(r"\U0001F600\0", Format::CSharp), "😀\0");
        assert_eq!(ok(r#"@"C:\a ""b""""#, Format::CSharp), r#"C:\a "b""#);
        assert_eq!(
            ok(r"'it\'s \x41\u{1F600}\q'", Format::JavaScript),
            "it's A😀q"
        );
        assert_eq!(ok("a\\\nb\\101", Format::JavaScript), "abA");
        assert_eq!(ok("N'O''Brien'", Format::Sql), "O'Brien");
        assert_eq!(ok("''a''", Format::Sql), "'a'");
        assert_eq!(ok(r#""{""a"": 1}""#, Format::Csv), r#"{"a": 1}"#);
        assert_eq!(ok(r"a\.b\n\-", Format::Regex), "a.b\n-");
    }

    #[test]
    fn errors_point_at_the_escape() {
        let err = |t: &str, f| {
            let e = unescape(t, f).unwrap_err();
            (e.line, e.column, e.message)
        };
        assert_eq!(
            err(r"ab\q", Format::Json),
            (1, 3, r"JSON has no escape `\q`.".into())
        );
        let (line, column, message) = err(r"\d+", Format::Regex);
        assert_eq!((line, column), (1, 1));
        assert!(message.contains(r"`\d` matches any digit"), "{message}");
        assert!(message.contains("a pattern rather than an escaped string"));
        assert_eq!(err("x\ny\\u12", Format::Json).0, 2);
        assert!(err(r"\ud83d", Format::Json).2.contains("surrogate"));
        assert!(err(r"\ud83d\u0041", Format::Json).2.contains("surrogate"));
        assert!(err("\"abc", Format::Json).2.contains("no closing"));
        assert!(
            err("a\\", Format::CSharp)
                .2
                .contains("backslash at the end")
        );
    }

    #[test]
    fn round_trips() {
        // A small generator over the characters that matter, so failures repeat.
        let alphabet: Vec<char> =
            "ab \"'`\\/,;.*+?()[]{}^$|@N0dnu\n\t\0\u{7}\u{b}\u{1b}é\u{85}\u{2028}😀"
                .chars()
                .collect();
        let mut seed = 7u64;
        for _ in 0..4000 {
            let mut text = String::new();
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            for i in 0..(seed >> 60) {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(i | 1);
                text.push(alphabet[(seed >> 33) as usize % alphabet.len()]);
            }
            for format in Format::ALL {
                for non_ascii in [false, true] {
                    let o = Options {
                        quotes: format.has_quotes(),
                        non_ascii,
                        ..with(format)
                    };
                    let escaped = run(&text, o);
                    assert_eq!(
                        unescape(&escaped, format).as_deref(),
                        Ok(text.as_str()),
                        "{format:?}: {escaped}"
                    );
                }
            }
        }
    }
}
