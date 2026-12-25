//! SQL: a tokenizer for six dialects, a formatter and minifier that change only whitespace and
//! the case of keywords, and the expansion of SQL Server's `sp_executesql` calls.
//!
//! Nothing here checks that a query is valid: text that is not SQL is laid out as well as it
//! can be.

mod expand;
mod layout;
mod token;

pub use expand::{Expanded, expand};
pub use token::{Kind, Token, tokenize};

use crate::json::{Error, Indent, line_column};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    #[default]
    Standard,
    SqlServer,
    PostgreSql,
    MySql,
    Sqlite,
    Oracle,
}

impl Dialect {
    pub const ALL: [Dialect; 6] = [
        Dialect::Standard,
        Dialect::SqlServer,
        Dialect::PostgreSql,
        Dialect::MySql,
        Dialect::Sqlite,
        Dialect::Oracle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Dialect::Standard => "Standard SQL",
            Dialect::SqlServer => "SQL Server",
            Dialect::PostgreSql => "PostgreSQL",
            Dialect::MySql => "MySQL",
            Dialect::Sqlite => "SQLite",
            Dialect::Oracle => "Oracle",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Case {
    #[default]
    Keep,
    Upper,
    Lower,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Commas {
    #[default]
    After,
    Before,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub dialect: Dialect,
    pub case: Case,
    pub indent: Indent,
    pub commas: Commas,
}

pub fn format(text: &str, options: Options) -> Result<String, Error> {
    let tokens = tokenize(text, options.dialect)?;
    let out = layout::format(text, &tokens, options);
    debug_assert!(
        same_tokens(text, &tokens, &out, options.dialect),
        "formatting changed the query {text:?}\n{out}"
    );
    Ok(out)
}

/// One line, without comments other than hints to the database.
pub fn minify(text: &str, options: Options) -> Result<String, Error> {
    let tokens = tokenize(text, options.dialect)?;
    Ok(layout::minify(text, &tokens, options))
}

/// Whether `out` holds the same tokens as `text`, but for the case of words.
fn same_tokens(text: &str, tokens: &[Token], out: &str, dialect: Dialect) -> bool {
    let Ok(after) = tokenize(out, dialect) else {
        return false;
    };
    let solid = |t: &&Token| t.kind != Kind::Space;
    let mut a = tokens.iter().filter(solid);
    let mut b = after.iter().filter(solid);
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if x.kind == y.kind => {
                let (x, y) = (&text[x.range.clone()], &out[y.range.clone()]);
                if x != y && !x.eq_ignore_ascii_case(y) {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// The first parenthesis without a partner, if any.
pub fn unbalanced(text: &str, tokens: &[Token]) -> Option<Error> {
    let mut open = Vec::new();
    let mut first = None;
    for token in tokens {
        match token.kind {
            Kind::Open => open.push(token.range.start),
            Kind::Close if open.pop().is_none() => {
                first.get_or_insert(token.range.start);
            }
            _ => {}
        }
    }
    let offset = match (first, open.first().copied()) {
        (Some(a), Some(b)) => a.min(b),
        (a, b) => a.or(b)?,
    };
    let (line, column) = line_column(text, offset);
    let has = if text[offset..].starts_with('(') {
        "this `(` has no matching `)`."
    } else {
        "this `)` has no matching `(`."
    };
    Some(Error {
        offset,
        line,
        column,
        message: has.into(),
    })
}

#[cfg(test)]
mod tests;
