//! Splitting SQL into tokens that cover the text exactly.

use std::ops::Range;

use super::Dialect;
use crate::json::{Error, line_column};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Space,
    LineComment,
    BlockComment,
    /// A string literal, with any prefix such as `N`.
    Str,
    /// A quoted name.
    Quoted,
    /// A keyword or an unquoted name.
    Word,
    Number,
    /// `@id`, `:id`, `$1` or `?`.
    Param,
    Op,
    Comma,
    Dot,
    Semi,
    Open,
    Close,
    /// A line for the client rather than the database, such as `GO`. It must keep its own line.
    Command,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub range: Range<usize>,
}

const OPERATORS: &str = "+-*/<>=~!@#%^&|?:";

struct Lexer<'a> {
    text: &'a str,
    dialect: Dialect,
    pos: usize,
}

fn is_word_start(c: char, dialect: Dialect) -> bool {
    c.is_alphabetic()
        || c == '_'
        || (!c.is_ascii() && !c.is_whitespace())
        || (c == '#' && dialect == Dialect::SqlServer)
}

fn is_word(c: char, dialect: Dialect) -> bool {
    c.is_alphanumeric()
        || matches!(c, '_' | '$')
        || (!c.is_ascii() && !c.is_whitespace())
        || (c == '#' && matches!(dialect, Dialect::SqlServer | Dialect::Oracle))
        || (c == '@' && dialect == Dialect::SqlServer)
}

/// The tokens of `text`, joined giving it back, or the place of a quote or comment that is
/// never closed.
pub fn tokenize(text: &str, dialect: Dialect) -> Result<Vec<Token>, Error> {
    let mut lexer = Lexer {
        text,
        dialect,
        pos: 0,
    };
    let mut tokens: Vec<Token> = Vec::with_capacity(text.len() / 4);
    while lexer.pos < text.len() {
        let start = lexer.pos;
        let kind = lexer.next(tokens.last().map(|t| t.kind))?;
        debug_assert!(lexer.pos > start);
        tokens.push(Token {
            kind,
            range: start..lexer.pos,
        });
    }
    Ok(tokens)
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    fn error<T>(&self, offset: usize, message: impl Into<String>) -> Result<T, Error> {
        let (line, column) = line_column(self.text, offset);
        Err(Error {
            offset,
            line,
            column,
            message: message.into(),
        })
    }

    fn take(&mut self, len: usize, kind: Kind) -> Result<Kind, Error> {
        self.pos += len;
        Ok(kind)
    }

    fn word_len(&self, text: &str) -> usize {
        text.find(|c| !is_word(c, self.dialect))
            .unwrap_or(text.len())
    }

    fn next(&mut self, before: Option<Kind>) -> Result<Kind, Error> {
        use Dialect::*;
        let rest = self.rest();
        let start = self.pos;
        let d = self.dialect;
        let c = rest.chars().next().expect("not at the end");
        let second = rest[c.len_utf8()..].chars().next();
        let line_end = rest.find(['\n', '\r']).unwrap_or(rest.len());

        if c.is_whitespace() || c == '\u{FEFF}' {
            let len = rest
                .find(|c: char| !c.is_whitespace() && c != '\u{FEFF}')
                .unwrap_or(rest.len());
            return self.take(len, Kind::Space);
        }
        if let Some(len) = self.command(&rest[..line_end]) {
            return self.take(len, Kind::Command);
        }
        if rest.starts_with("--")
            && (d != MySql
                || rest[2..]
                    .chars()
                    .next()
                    .is_none_or(|c| c.is_whitespace() || c.is_control()))
            || (c == '#' && d == MySql)
        {
            return self.take(line_end, Kind::LineComment);
        }
        if rest.starts_with("/*") {
            return self.block_comment();
        }
        match c {
            ',' => return self.take(1, Kind::Comma),
            ';' => return self.take(1, Kind::Semi),
            '(' => return self.take(1, Kind::Open),
            ')' => return self.take(1, Kind::Close),
            '\'' => return self.quoted(start, '\'', d == MySql, Kind::Str),
            '"' if d == MySql => return self.quoted(start, '"', true, Kind::Str),
            '"' => return self.quoted(start, '"', false, Kind::Quoted),
            '`' if matches!(d, MySql | Sqlite) => {
                return self.quoted(start, '`', false, Kind::Quoted);
            }
            '[' if matches!(d, SqlServer | Sqlite) => {
                return self.quoted(start, ']', false, Kind::Quoted);
            }
            // Not Standard SQL, but text pasted without choosing a dialect often has them.
            '`' | '[' if d == Standard => {
                let close = if c == '`' { '`' } else { ']' };
                let named = second.is_some_and(|c| is_word_start(c, d));
                if named && let Some(end) = rest[1..line_end].find(close) {
                    return self.take(end + 2, Kind::Quoted);
                }
                return self.take(1, Kind::Op);
            }
            '$' if d == PostgreSql => {
                if let Some(len) = dollar_tag(rest) {
                    let tag = &rest[..len];
                    return match rest[len..].find(tag) {
                        Some(end) => self.take(len + end + len, Kind::Str),
                        None => self.error(
                            start,
                            format!("the text that starts here has no closing `{tag}`."),
                        ),
                    };
                }
            }
            _ => {}
        }
        // Parameters.
        let named = second.is_some_and(|c| c.is_alphanumeric() || c == '_');
        match c {
            '@' if named || (second == Some('@') && d != PostgreSql) => {
                let len = rest.len() - rest.trim_start_matches('@').len();
                return self.take(len + self.word_len(&rest[len..]), Kind::Param);
            }
            ':' | '$' if named => {
                return self.take(1 + self.word_len(&rest[1..]), Kind::Param);
            }
            '&' if d == Oracle
                && rest
                    .trim_start_matches('&')
                    .starts_with(char::is_alphabetic) =>
            {
                let len = rest.len() - rest.trim_start_matches('&').len();
                return self.take(len + self.word_len(&rest[len..]), Kind::Param);
            }
            '?' if !matches!(second, Some('|' | '&' | '?')) => return self.take(1, Kind::Param),
            _ => {}
        }
        if c.is_ascii_digit()
            || (c == '.'
                && second.is_some_and(|c| c.is_ascii_digit())
                && !matches!(
                    before,
                    Some(Kind::Word | Kind::Quoted | Kind::Close | Kind::Dot)
                ))
        {
            return self.take(number_len(rest), Kind::Number);
        }
        if c == '.' {
            return self.take(1, Kind::Dot);
        }
        if is_word_start(c, d) {
            let len = self.word_len(rest);
            if rest[len..].starts_with('\'')
                && let Some(kind) = self.prefixed(len)
            {
                return kind;
            }
            return self.take(len, Kind::Word);
        }
        if OPERATORS.contains(c) {
            return self.take(self.operator_len(), Kind::Op);
        }
        self.take(c.len_utf8(), Kind::Op)
    }

    /// The length of a client command that fills `line`, the rest of this line.
    fn command(&self, line: &str) -> Option<usize> {
        let before = self.text[..self.pos]
            .rfind(['\n', '\r'])
            .map_or(0, |i| i + 1);
        if !self.text[before..self.pos]
            .chars()
            .all(|c| c.is_whitespace() || c == '\u{FEFF}')
        {
            return None;
        }
        let line = line.trim_end();
        let mut words = line.split_whitespace();
        let first = words.next()?;
        let yes = match self.dialect {
            Dialect::SqlServer => {
                first.eq_ignore_ascii_case("go")
                    && words.next().is_none_or(|n| n.parse::<u32>().is_ok())
                    && words.next().is_none()
            }
            Dialect::MySql => first.eq_ignore_ascii_case("delimiter") && words.next().is_some(),
            Dialect::Oracle => line == "/",
            Dialect::PostgreSql => first.starts_with('\\'),
            Dialect::Sqlite => {
                first.starts_with('.') && first[1..].starts_with(|c: char| c.is_ascii_alphabetic())
            }
            Dialect::Standard => false,
        };
        yes.then_some(line.len())
    }

    fn block_comment(&mut self) -> Result<Kind, Error> {
        let rest = self.rest();
        let nested = matches!(self.dialect, Dialect::SqlServer | Dialect::PostgreSql);
        let mut depth = 1;
        let mut i = 2;
        while let Some(found) = rest[i..].find(['*', '/']) {
            i += found;
            if rest[i..].starts_with("*/") {
                depth -= 1;
                i += 2;
                if depth == 0 {
                    return self.take(i, Kind::BlockComment);
                }
            } else if nested && rest[i..].starts_with("/*") {
                depth += 1;
                i += 2;
            } else {
                i += 1;
            }
        }
        self.error(self.pos, "the comment that starts here is never closed.")
    }

    /// Text up to `close`, which is doubled to stand for itself. `pos` is at the opening quote
    /// and `start` where the token starts.
    fn quoted(
        &mut self,
        start: usize,
        close: char,
        backslash: bool,
        kind: Kind,
    ) -> Result<Kind, Error> {
        let rest = self.rest();
        let bytes = rest.as_bytes();
        let mut i = 1;
        while i < bytes.len() {
            if bytes[i] == b'\\' && backslash {
                i += 2;
            } else if bytes[i] == close as u8 {
                // SQLite's `[x]` has no way to hold a `]`.
                let doubles = close != ']' || self.dialect == Dialect::SqlServer;
                if doubles && bytes.get(i + 1) == Some(&(close as u8)) {
                    i += 2;
                } else {
                    return self.take(i + 1, kind);
                }
            } else {
                i += 1;
            }
        }
        let what = if kind == Kind::Str {
            "the text that starts here has no closing quote.".to_owned()
        } else {
            format!("the name that starts here has no closing `{close}`.")
        };
        self.error(start, what)
    }

    /// A string with a prefix of `len` bytes, if the prefix is one.
    fn prefixed(&mut self, len: usize) -> Option<Result<Kind, Error>> {
        let start = self.pos;
        let prefix = self.rest()[..len].to_ascii_lowercase();
        if self.dialect == Dialect::Oracle && matches!(prefix.as_str(), "q" | "nq") {
            let body = &self.rest()[len + 1..];
            let open = body.chars().next()?;
            let close = match open {
                '[' => ']',
                '(' => ')',
                '{' => '}',
                '<' => '>',
                c => c,
            };
            let end = format!("{close}'");
            return Some(match body[open.len_utf8()..].find(&end) {
                Some(i) => self.take(len + 1 + open.len_utf8() + i + end.len(), Kind::Str),
                None => self.error(
                    start,
                    format!("the text that starts here has no closing `{end}`."),
                ),
            });
        }
        let backslash = match (self.dialect, prefix.as_str()) {
            (Dialect::PostgreSql, "e") | (Dialect::MySql, _) => true,
            (_, "n" | "b" | "x" | "e") => false,
            _ => return None,
        };
        if self.dialect == Dialect::MySql && !matches!(prefix.as_str(), "n" | "b" | "x") {
            return None;
        }
        self.pos += len;
        Some(self.quoted(start, '\'', backslash, Kind::Str))
    }

    /// Operators are read as long as they go, so an unknown one is still kept whole.
    fn operator_len(&self) -> usize {
        let rest = self.rest();
        let bytes = rest.as_bytes();
        let pg = self.dialect == Dialect::PostgreSql;
        let mut i = 1;
        while i < bytes.len() && OPERATORS.contains(bytes[i] as char) {
            let next = bytes.get(i + 1).copied().unwrap_or(b' ');
            let name = next.is_ascii_alphanumeric() || next == b'_';
            let stop = rest[i..].starts_with("--")
                || rest[i..].starts_with("/*")
                || match bytes[i] {
                    b'@' => !pg && (name || next == b'@'),
                    b':' => name && bytes[i - 1] != b':',
                    b'?' => !pg,
                    b'#' => matches!(self.dialect, Dialect::SqlServer | Dialect::MySql),
                    b'&' => self.dialect == Dialect::Oracle && (name || next == b'&'),
                    _ => false,
                };
            if stop {
                break;
            }
            i += 1;
        }
        // As in PostgreSQL: a sign after an operator belongs to what follows (`a=-1`).
        while i > 1
            && matches!(bytes[i - 1], b'+' | b'-')
            && !rest[..i].contains(['~', '!', '@', '#', '%', '^', '&', '|', '?'])
        {
            i -= 1;
        }
        i
    }
}

/// The length of a `$tag$` that opens a PostgreSQL string.
fn dollar_tag(text: &str) -> Option<usize> {
    let end = text[1..].find('$')? + 1;
    let tag = &text[1..end];
    let ok = !tag.starts_with(|c: char| c.is_ascii_digit())
        && tag.chars().all(|c| c.is_alphanumeric() || c == '_');
    ok.then_some(end + 1)
}

fn number_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut dot = false;
    let hex = text.len() > 1 && matches!(bytes[1], b'x' | b'X');
    while i < bytes.len() {
        match bytes[i] {
            b'.' if !dot && bytes.get(i + 1) != Some(&b'.') => dot = true,
            b'+' | b'-'
                if !hex
                    && i > 0
                    && matches!(bytes[i - 1], b'e' | b'E')
                    && bytes[..i - 1]
                        .iter()
                        .all(|b| b.is_ascii_digit() || *b == b'.')
                    && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) => {}
            b if b.is_ascii_alphanumeric() || b == b'_' => {}
            _ => break,
        }
        i += 1;
    }
    i
}
