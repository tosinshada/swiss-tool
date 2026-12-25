//! Turning SQL Server's `sp_executesql` calls, as Profiler and logs show them, into SQL that
//! can be run by itself.

use super::{Dialect, Kind, Token, tokenize};
use crate::json::Error;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expanded {
    pub text: String,
    pub calls: usize,
    /// Why some calls were left as they are, and what to know about the result.
    pub notes: Vec<String>,
}

struct Cursor<'a> {
    text: &'a str,
    /// The tokens that are not whitespace or comments.
    tokens: Vec<&'a Token>,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str, tokens: &'a [Token]) -> Cursor<'a> {
        Cursor {
            text,
            tokens: tokens
                .iter()
                .filter(|t| !matches!(t.kind, Kind::Space | Kind::LineComment | Kind::BlockComment))
                .collect(),
        }
    }

    fn kind(&self, i: usize) -> Option<Kind> {
        self.tokens.get(i).map(|t| t.kind)
    }

    fn text(&self, i: usize) -> &'a str {
        self.tokens
            .get(i)
            .map_or("", |t| &self.text[t.range.clone()])
    }

    fn is(&self, i: usize, word: &str) -> bool {
        self.text(i).eq_ignore_ascii_case(word)
    }

    fn is_name(&self, i: usize, name: &str) -> bool {
        let text = self.text(i);
        let text = text
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'))
            .unwrap_or(text);
        text.eq_ignore_ascii_case(name)
    }
}

/// The text of a string literal.
fn unquote(literal: &str) -> String {
    let from = literal.find('\'').map_or(0, |i| i + 1);
    literal[from..literal.len().max(from + 1) - 1].replace("''", "'")
}

struct Argument<'a> {
    name: Option<&'a str>,
    kind: Kind,
    /// The value as written.
    value: &'a str,
}

struct Parameter {
    name: String,
    /// The type, and any default value.
    kind: String,
    default: Option<String>,
}

/// The parameters in a list such as `@id int, @price decimal(18,2) output`.
fn parameters(list: &str) -> Option<Vec<Parameter>> {
    let tokens = tokenize(list, Dialect::SqlServer).ok()?;
    let c = Cursor::new(list, &tokens);
    let mut found = Vec::new();
    let mut i = 0;
    while i < c.tokens.len() {
        if c.kind(i) != Some(Kind::Param) {
            return None;
        }
        let name = c.text(i).to_owned();
        i += 1;
        if c.is(i, "as") {
            i += 1;
        }
        let (start, mut end, mut depth) = (i, i, 0);
        let mut equals = None;
        while let Some(kind) = c.kind(i) {
            match kind {
                Kind::Comma if depth == 0 => break,
                Kind::Open => depth += 1,
                Kind::Close => depth -= 1,
                Kind::Op if depth == 0 && c.text(i) == "=" => equals = Some(i),
                _ => {}
            }
            let marker = ["output", "out", "readonly"].iter().any(|w| c.is(i, w));
            if !marker {
                end = i + 1;
            }
            i += 1;
        }
        let slice = |a: usize, b: usize| {
            (a < b).then(|| list[c.tokens[a].range.start..c.tokens[b - 1].range.end].to_owned())
        };
        found.push(Parameter {
            name,
            kind: slice(start, equals.unwrap_or(end))?,
            default: equals.and_then(|e| slice(e + 1, end)),
        });
        // The comma.
        i += 1;
    }
    Some(found)
}

/// The value at `i`, with its sign: where it ends, or `None` when it is not one value.
fn value_end(c: &Cursor<'_>, mut i: usize) -> Option<usize> {
    if c.kind(i) == Some(Kind::Op) && matches!(c.text(i), "-" | "+") {
        i += 1;
    }
    matches!(
        c.kind(i),
        Some(Kind::Str | Kind::Number | Kind::Param | Kind::Word)
    )
    .then_some(i + 1)
}

/// One call from `i`, the first item after the procedure's name: the text that replaces it and
/// the item after it, or why it can't be expanded.
fn call(c: &Cursor<'_>, mut i: usize) -> Result<(String, Vec<String>, usize), String> {
    let mut args: Vec<Argument<'_>> = Vec::new();
    loop {
        let name = (c.kind(i) == Some(Kind::Param) && c.text(i + 1) == "=").then(|| c.text(i));
        if name.is_some() {
            i += 2;
        }
        let Some(end) = value_end(c, i) else {
            return Err("its values could not be read".into());
        };
        args.push(Argument {
            name,
            kind: c.kind(end - 1).unwrap_or(Kind::Word),
            value: &c.text[c.tokens[i].range.start..c.tokens[end - 1].range.end],
        });
        i = end;
        if c.is(i, "output") || c.is(i, "out") {
            i += 1;
        }
        if c.kind(i) != Some(Kind::Comma) {
            break;
        }
        i += 1;
    }
    let mut args = args.into_iter();
    let statement = args.next().expect("at least one argument");
    match statement.kind {
        Kind::Str if c.kind(i) == Some(Kind::Op) => {
            return Err("the statement is built from several parts".into());
        }
        Kind::Str => {}
        Kind::Param => return Err("the statement is in a variable".into()),
        _ => return Err("the statement is not a string".into()),
    }
    let inner = unquote(statement.value);
    let Ok(inner_tokens) = tokenize(&inner, Dialect::SqlServer) else {
        return Err("a quote or comment in its statement is never closed".into());
    };
    let declared = match args.next() {
        None => Vec::new(),
        Some(list) if list.kind == Kind::Str => {
            parameters(&unquote(list.value)).ok_or("its list of parameters could not be read")?
        }
        Some(_) => return Err("its list of parameters is not a string".into()),
    };
    let mut values: Vec<Option<Argument<'_>>> = declared.iter().map(|_| None).collect();
    for (position, arg) in args.enumerate() {
        let at = match arg.name {
            Some(name) => declared
                .iter()
                .position(|p| p.name.eq_ignore_ascii_case(name)),
            None => Some(position).filter(|&p| p < declared.len()),
        };
        match (at, arg.name) {
            (Some(at), _) => values[at] = Some(arg),
            (None, Some(name)) => {
                return Err(format!(
                    "it gives a value to `{name}`, which its list does not have"
                ));
            }
            (None, None) => return Err("it has more values than parameters".into()),
        }
    }
    let mut out = String::new();
    let mut names = Vec::new();
    for (p, value) in declared.iter().zip(&values) {
        // A variable of the same name is already there to use.
        if value
            .as_ref()
            .is_some_and(|v| v.kind == Kind::Param && v.value.eq_ignore_ascii_case(&p.name))
        {
            continue;
        }
        let default = p.default.as_deref();
        let value = value
            .as_ref()
            .map(|v| v.value)
            .filter(|v| !v.eq_ignore_ascii_case("default"))
            .or(default);
        out.push_str(&format!("DECLARE {} {}", p.name, p.kind));
        if let Some(value) = value {
            out.push_str(&format!(" = {value}"));
        }
        out.push_str(";\n");
        names.push(p.name.to_lowercase());
    }
    out.push_str(&inner);
    if inner_tokens
        .last()
        .is_some_and(|t| t.kind == Kind::LineComment)
    {
        out.push('\n');
    }
    let ends = inner_tokens
        .iter()
        .rev()
        .find(|t| !matches!(t.kind, Kind::Space | Kind::LineComment | Kind::BlockComment))
        .is_some_and(|t| t.kind == Kind::Semi);
    if !ends
        && c.kind(i)
            .is_some_and(|k| !matches!(k, Kind::Semi | Kind::Command))
    {
        out.push(';');
    }
    // Its own semicolon and the call's would leave an empty statement.
    if ends && c.kind(i) == Some(Kind::Semi) {
        i += 1;
    }
    Ok((out, names, i))
}

/// Replaces each `EXEC sp_executesql N'…'` in SQL Server text with its parameters as `DECLARE`
/// lines and the statement itself.
pub fn expand(text: &str) -> Result<Expanded, Error> {
    let tokens = tokenize(text, Dialect::SqlServer)?;
    let c = Cursor::new(text, &tokens);
    let mut out = Expanded::default();
    let mut copied = 0;
    let mut declared: Vec<String> = Vec::new();
    let mut repeated: Option<String> = None;
    let mut i = 0;
    while i < c.tokens.len() {
        let at = i;
        i += 1;
        if c.kind(at) != Some(Kind::Word) || !(c.is(at, "exec") || c.is(at, "execute")) {
            continue;
        }
        let mut name = at + 1;
        let returns = c.kind(name) == Some(Kind::Param) && c.text(name + 1) == "=";
        if returns {
            name += 2;
        }
        if c.is_name(name, "sys") && c.kind(name + 1) == Some(Kind::Dot) {
            name += 2;
        }
        if !c.is_name(name, "sp_executesql") {
            continue;
        }
        let result = if returns {
            Err("its return code is kept in a variable".into())
        } else {
            call(&c, name + 1)
        };
        match result {
            Ok((replacement, names, next)) => {
                let start = c.tokens[at].range.start;
                out.text.push_str(&text[copied..start]);
                if at > 0 {
                    out.text.push('\n');
                }
                out.text.push_str(&replacement);
                copied = c.tokens[next - 1].range.end;
                if c.tokens.get(next).is_some_and(|t| t.kind != Kind::Semi) {
                    out.text.push('\n');
                }
                for name in names {
                    if declared.contains(&name) {
                        repeated.get_or_insert(name);
                    } else {
                        declared.push(name);
                    }
                }
                out.calls += 1;
                i = next;
            }
            Err(why) => {
                let note = format!("A call was kept as it is: {why}, so it cannot be expanded.");
                if !out.notes.contains(&note) {
                    out.notes.push(note);
                }
            }
        }
    }
    out.text.push_str(&text[copied..]);
    if let Some(name) = repeated {
        out.notes.push(format!(
            "`{name}` is declared more than once, so run the calls one at a time."
        ));
    }
    Ok(out)
}
