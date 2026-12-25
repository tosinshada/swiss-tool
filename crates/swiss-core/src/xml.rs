//! XML: a scanner that keeps every character, a well-formedness check, and a formatter that
//! works on broken input too. Nothing a document refers to is opened, and no entity is expanded.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::json::{Error, Indent, line_column};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Comment,
    CData,
    /// `<?xml … ?>` or any other processing instruction.
    Instruction,
    Doctype,
    /// `<a>`
    Open,
    /// `<a/>`
    Empty,
    /// `</a>`
    Close,
    /// From something never finished to the end of the text.
    Raw,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub range: Range<usize>,
    /// The element's name, for the three kinds of tag.
    pub name: Range<usize>,
}

fn is_name_start(c: char) -> bool {
    matches!(c, ':' | '_' | 'A'..='Z' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

fn is_name(c: char) -> bool {
    is_name_start(c)
        || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

fn is_xml_char(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn blank(text: &str) -> bool {
    text.chars().all(is_space)
}

/// The length of the name at the start of `text`, or 0.
fn name_len(text: &str) -> usize {
    if !text.starts_with(is_name_start) {
        return 0;
    }
    text.find(|c| !is_name(c)).unwrap_or(text.len())
}

/// The end of a tag that starts at `at`, just past its `>`: quotes hide a `>`, and another `<`
/// outside quotes means the tag was never finished.
fn tag_end(text: &str, at: usize) -> Option<usize> {
    let mut quote = None;
    for (i, b) in text.as_bytes().iter().enumerate().skip(at + 1) {
        match (quote, b) {
            (Some(q), b) if q == *b => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(*b),
            (None, b'>') => return Some(i + 1),
            (None, b'<') => return None,
            _ => {}
        }
    }
    None
}

/// The end of a doctype, past its internal subset.
fn doctype_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = at + 2;
    let mut inside = false;
    while i < bytes.len() {
        match bytes[i] {
            b'<' if text[i..].starts_with("<!--") => i += text[i..].find("-->")? + 2,
            b'<' if text[i..].starts_with("<?") => i += text[i..].find("?>")? + 1,
            q @ (b'"' | b'\'') => i += 1 + text[i + 1..].find(q as char)?,
            b'[' => inside = true,
            b']' => inside = false,
            b'>' if !inside => return Some(i + 1),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Splits `text` into tokens that cover all of it. Never fails: what can't be read is one last
/// [`Kind::Raw`].
pub fn scan(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut pos = 0;
    let mut text_from = 0;
    let push_text = |tokens: &mut Vec<Token>, range: Range<usize>| {
        if !range.is_empty() {
            tokens.push(Token {
                kind: Kind::Text,
                range,
                name: 0..0,
            });
        }
    };
    while let Some(found) = text[pos..].find('<') {
        let at = pos + found;
        let rest = &text[at..];
        let until = |close: &str, from: usize| {
            rest[from..]
                .find(close)
                .map(|i| at + from + i + close.len())
        };
        let (kind, name_at, end) = if rest.starts_with("<!--") {
            (Kind::Comment, 0, until("-->", 4))
        } else if rest.starts_with("<![CDATA[") {
            (Kind::CData, 0, until("]]>", 9))
        } else if rest.starts_with("<!DOCTYPE") {
            (Kind::Doctype, 0, doctype_end(text, at))
        } else if rest.starts_with("<?") {
            (Kind::Instruction, 0, until("?>", 2))
        } else if rest.starts_with("</") && name_len(&rest[2..]) > 0 {
            (Kind::Close, 2, tag_end(text, at))
        } else if name_len(&rest[1..]) > 0 {
            (Kind::Open, 1, tag_end(text, at))
        } else {
            // A bare `<`: part of the text.
            pos = at + 1;
            continue;
        };
        push_text(&mut tokens, text_from..at);
        let Some(end) = end else {
            tokens.push(Token {
                kind: Kind::Raw,
                range: at..text.len(),
                name: 0..0,
            });
            return tokens;
        };
        let kind = if kind == Kind::Open && text[..end].ends_with("/>") {
            Kind::Empty
        } else {
            kind
        };
        let name = if name_at > 0 {
            let from = at + name_at;
            from..from + name_len(&text[from..])
        } else {
            0..0
        };
        tokens.push(Token {
            kind,
            range: at..end,
            name,
        });
        pos = end;
        text_from = end;
    }
    push_text(&mut tokens, text_from..text.len());
    tokens
}

/// A problem and where it is.
type Problem = (usize, String);

/// One attribute: its name and its value without quotes.
type Attribute = (Range<usize>, Range<usize>);

/// The attributes of an [`Kind::Open`] or [`Kind::Empty`] tag, or the first thing wrong.
fn attributes(text: &str, token: &Token) -> Result<Vec<Attribute>, Problem> {
    let end = token.range.end - if token.kind == Kind::Empty { 2 } else { 1 };
    let mut found = Vec::new();
    let mut pos = token.name.end;
    let skip = |pos: usize| end - text[pos..end].trim_start_matches(is_space).len();
    loop {
        let at = skip(pos);
        if at == end {
            return Ok(found);
        }
        let len = name_len(&text[at..end]);
        if len == 0 {
            let c = text[at..].chars().next().unwrap_or(' ');
            return Err((
                at,
                format!("`{}` can't start an attribute name.", c.escape_default()),
            ));
        }
        if at == pos {
            return Err((at, "there must be a space before an attribute.".into()));
        }
        let name = at..at + len;
        let shown = &text[name.clone()];
        let eq = skip(name.end);
        if !text[eq..end].starts_with('=') {
            return Err((at, format!("the attribute `{shown}` has no value.")));
        }
        let open = skip(eq + 1);
        let Some(quote) = text[open..end]
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
        else {
            return Err((open, format!("the value of `{shown}` must be in quotes.")));
        };
        let Some(len) = text[open + 1..end].find(quote) else {
            return Err((
                open,
                format!("the value of `{shown}` has no closing quote."),
            ));
        };
        found.push((name, open + 1..open + 1 + len));
        pos = open + len + 2;
    }
}

/// The entities a doctype declares. `external` means there may be others we never open.
#[derive(Default)]
struct Entities<'a> {
    names: HashSet<&'a str>,
    external: bool,
}

impl<'a> Entities<'a> {
    fn read(doctype: &'a str) -> Entities<'a> {
        let subset = doctype.find('[');
        let head = &doctype[..subset.unwrap_or(doctype.len())];
        let body = &doctype[subset.unwrap_or(doctype.len())..];
        let names = body
            .split("<!ENTITY")
            .skip(1)
            .map(|d| d.trim_start())
            .map(|d| &d[..name_len(d)])
            .filter(|n| !n.is_empty())
            .collect();
        Entities {
            names,
            // A parameter entity such as `%more;` may declare others.
            external: head.contains("SYSTEM")
                || head.contains("PUBLIC")
                || body.split('%').skip(1).any(|p| {
                    let n = name_len(p);
                    n > 0 && p[n..].starts_with(';')
                }),
        }
    }
}

/// Checks the references and characters of text or an attribute's value.
fn check_text(
    text: &str,
    range: Range<usize>,
    value: bool,
    entities: &Entities<'_>,
) -> Option<Problem> {
    let part = &text[range.clone()];
    for (i, c) in part.char_indices() {
        let at = range.start + i;
        match c {
            '<' => return Some((at, "`<` must be written as `&lt;` here.".into())),
            '&' => {
                let body = &part[i + 1..];
                let name = body.split(';').next().filter(|n| n.len() < body.len());
                let ok = match name {
                    Some(n) if n.starts_with('#') => {
                        let code = match n.strip_prefix("#x") {
                            Some(hex) if hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
                                u32::from_str_radix(hex, 16).ok()
                            }
                            None if n[1..].bytes().all(|b| b.is_ascii_digit()) => {
                                n[1..].parse().ok()
                            }
                            _ => None,
                        };
                        if !code.and_then(char::from_u32).is_some_and(is_xml_char) {
                            return Some((at, format!("`&{n};` is not a character XML allows.")));
                        }
                        true
                    }
                    Some(n) if !n.is_empty() && name_len(n) == n.len() => {
                        let known = matches!(n, "amp" | "lt" | "gt" | "quot" | "apos")
                            || entities.external
                            || entities.names.contains(n);
                        if !known {
                            return Some((at, format!("the entity `&{n};` is not defined.")));
                        }
                        true
                    }
                    _ => false,
                };
                if !ok {
                    return Some((at, "`&` must be written as `&amp;`.".into()));
                }
            }
            ']' if !value && part[i..].starts_with("]]>") => {
                return Some((at, "`]]>` must be written as `]]&gt;` in text.".into()));
            }
            c if !is_xml_char(c) => {
                return Some((
                    at,
                    format!(
                        "the control character `{}` is not allowed.",
                        c.escape_default()
                    ),
                ));
            }
            _ => {}
        }
    }
    None
}

fn prefix(name: &str) -> Option<&str> {
    name.split_once(':').map(|(p, _)| p)
}

/// The first problem in the document, if any.
pub fn check(text: &str, tokens: &[Token]) -> Option<Error> {
    let (offset, message) = problem(text, tokens)?;
    let (line, column) = line_column(text, offset);
    Some(Error {
        offset,
        line,
        column,
        message,
    })
}

struct Element<'a> {
    name: &'a str,
    at: usize,
    /// The namespace prefixes it declares.
    declares: Vec<&'a str>,
}

fn problem(text: &str, tokens: &[Token]) -> Option<Problem> {
    let mut stack: Vec<Element<'_>> = Vec::new();
    let mut prefixes: HashMap<&str, usize> = HashMap::new();
    let mut entities = Entities::default();
    let mut doctype = false;
    let mut roots = 0;
    let start = if text.starts_with('\u{FEFF}') { 3 } else { 0 };
    for token in tokens {
        let at = token.range.start;
        let body = &text[token.range.clone()];
        match token.kind {
            Kind::Text => {
                let from = at.max(start);
                if !stack.is_empty() {
                    if let Some(p) = check_text(text, from..token.range.end, false, &entities) {
                        return Some(p);
                    }
                } else if let Some(i) = text[from..token.range.end].find(|c| !is_space(c)) {
                    let message = if text[from + i..].starts_with('<') {
                        "`<` must start a tag, or be written as `&lt;`."
                    } else {
                        "text can only be inside the root element."
                    };
                    return Some((from + i, message.into()));
                }
            }
            Kind::Comment => {
                let inner = &body[4..body.len() - 3];
                if let Some(i) = inner.find("--") {
                    return Some((at + 4 + i, "`--` is not allowed inside a comment.".into()));
                }
                if inner.ends_with('-') {
                    return Some((at, "a comment can't end with `--->`.".into()));
                }
            }
            Kind::CData => {
                if stack.is_empty() {
                    return Some((
                        at,
                        "a CDATA section can only be inside the root element.".into(),
                    ));
                }
            }
            Kind::Instruction => {
                let len = name_len(&body[2..]);
                let name = &body[2..2 + len];
                if len == 0 {
                    return Some((at, "`<?` must be followed by a name.".into()));
                }
                if name.eq_ignore_ascii_case("xml") {
                    if name != "xml" || at != start {
                        return Some((
                            at,
                            "the XML declaration must be the very first thing, written `<?xml`."
                                .into(),
                        ));
                    }
                    if !body[5..].trim_start().starts_with("version") {
                        return Some((at, "the XML declaration must give a version.".into()));
                    }
                }
            }
            Kind::Doctype => {
                if doctype || roots > 0 {
                    return Some((
                        at,
                        "a document has one doctype, before its root element.".into(),
                    ));
                }
                doctype = true;
                entities = Entities::read(body);
            }
            Kind::Open | Kind::Empty => {
                let name = &text[token.name.clone()];
                if stack.is_empty() {
                    roots += 1;
                    if roots > 1 {
                        return Some((
                            at,
                            format!("a document has one root element, and `<{name}>` is another."),
                        ));
                    }
                }
                let attributes = match attributes(text, token) {
                    Ok(a) => a,
                    Err(p) => return Some(p),
                };
                let mut seen = HashSet::new();
                let mut declares = Vec::new();
                for (n, v) in &attributes {
                    let shown = &text[n.clone()];
                    if !seen.insert(shown) {
                        return Some((n.start, format!("the attribute `{shown}` is repeated.")));
                    }
                    if let Some(p) = check_text(text, v.clone(), true, &entities) {
                        return Some(p);
                    }
                    if let Some(p) = shown.strip_prefix("xmlns:") {
                        declares.push(p);
                    }
                }
                for p in &declares {
                    *prefixes.entry(p).or_default() += 1;
                }
                let names = std::iter::once(&token.name).chain(attributes.iter().map(|(n, _)| n));
                for n in names {
                    if let Some(p) = prefix(&text[n.clone()])
                        && !matches!(p, "xml" | "xmlns")
                        && prefixes.get(p).is_none_or(|&n| n == 0)
                    {
                        return Some((n.start, format!("the prefix `{p}` is not declared.")));
                    }
                }
                if token.kind == Kind::Open {
                    stack.push(Element { name, at, declares });
                } else {
                    for p in declares {
                        *prefixes.entry(p).or_default() -= 1;
                    }
                }
            }
            Kind::Close => {
                let name = &text[token.name.clone()];
                if !blank(&text[token.name.end..token.range.end - 1]) {
                    return Some((at, format!("`</{name}` must be followed by `>`.")));
                }
                match stack.last() {
                    None => return Some((at, format!("`</{name}>` closes nothing."))),
                    Some(top) if top.name == name => {
                        for p in stack.pop().expect("not empty").declares {
                            *prefixes.entry(p).or_default() -= 1;
                        }
                    }
                    Some(top) if stack.iter().any(|e| e.name == name) => {
                        return Some((top.at, format!("`<{}>` is never closed.", top.name)));
                    }
                    Some(top) => {
                        let (line, _) = line_column(text, top.at);
                        return Some((
                            at,
                            format!(
                                "`</{name}>` does not match `<{}>`, opened on line {line}.",
                                top.name
                            ),
                        ));
                    }
                }
            }
            Kind::Raw => {
                let what = if body.starts_with("<!--") {
                    "comment"
                } else if body.starts_with("<![CDATA[") {
                    "CDATA section"
                } else if body.starts_with("<!DOCTYPE") {
                    "doctype"
                } else if body.starts_with("<?") {
                    "processing instruction"
                } else {
                    "tag"
                };
                return Some((
                    at,
                    format!("the {what} that starts here is never finished."),
                ));
            }
        }
    }
    if let Some(e) = stack.last() {
        return Some((e.at, format!("`<{}>` is never closed.", e.name)));
    }
    (roots == 0).then(|| (start, "there is no root element.".to_owned()))
}

/// How each token sits among the others, under the forgiving rules for broken input.
struct Shape {
    /// For an opening tag: the token that ends its element (its closing tag, included), or the
    /// first token past it when it is never closed.
    end: Vec<usize>,
    /// For an opening tag whose element was closed.
    closed: Vec<bool>,
    /// For an opening tag: its contents must stay exactly as written.
    verbatim: Vec<bool>,
    /// For a closing tag: its opening tag.
    opened: Vec<Option<usize>>,
}

fn shape(text: &str, tokens: &[Token]) -> Shape {
    let n = tokens.len();
    let mut s = Shape {
        end: vec![n; n],
        closed: vec![false; n],
        verbatim: vec![false; n],
        opened: vec![None; n],
    };
    let mut stack: Vec<usize> = Vec::new();
    // Counts open elements by name, so an unmatched closing tag is known without a search.
    let mut open: HashMap<&str, usize> = HashMap::new();
    for (i, token) in tokens.iter().enumerate() {
        let name = &text[token.name.clone()];
        match token.kind {
            Kind::Open => {
                s.verbatim[i] = attributes(text, token).is_ok_and(|a| {
                    a.iter().any(|(n, v)| {
                        &text[n.clone()] == "xml:space" && &text[v.clone()] == "preserve"
                    })
                });
                stack.push(i);
                *open.entry(name).or_default() += 1;
            }
            Kind::Close if open.get(name).is_some_and(|&c| c > 0) => {
                while let Some(top) = stack.pop() {
                    let top_name = &text[tokens[top].name.clone()];
                    *open.entry(top_name).or_default() -= 1;
                    if top_name == name {
                        s.end[top] = i + 1;
                        s.closed[top] = true;
                        s.opened[i] = Some(top);
                        break;
                    }
                    s.end[top] = i;
                }
            }
            Kind::Text | Kind::CData => {
                let solid = token.kind == Kind::CData || !blank(&text[token.range.clone()]);
                if let Some(&top) = stack.last()
                    && (solid || only_whitespace(tokens, i))
                {
                    s.verbatim[top] = true;
                }
            }
            _ => {}
        }
    }
    s
}

/// Whether the blank text at `i` is all its element holds: `<a> </a>` keeps its space.
fn only_whitespace(tokens: &[Token], i: usize) -> bool {
    i > 0
        && tokens[i - 1].kind == Kind::Open
        && tokens.get(i + 1).is_some_and(|t| t.kind == Kind::Close)
}

fn write(text: &str, tokens: &[Token], indent: Option<Indent>) -> String {
    let s = shape(text, tokens);
    let unit = match indent {
        Some(Indent::Two) => "  ",
        Some(Indent::Four) => "    ",
        Some(Indent::Tab) => "\t",
        None => "",
    };
    let mut out = String::with_capacity(text.len() + text.len() / 4);
    // The elements open around the current token, as the token that ends each.
    let mut open: Vec<usize> = Vec::new();
    let line = |out: &mut String, depth: usize, part: &str| {
        if indent.is_some() && !out.is_empty() {
            out.push('\n');
            for _ in 0..depth {
                out.push_str(unit);
            }
        }
        out.push_str(part);
    };
    let mut i = 0;
    while i < tokens.len() {
        // An element never closed ends where the one around it does.
        while open.last().is_some_and(|&o| !s.closed[o] && s.end[o] <= i) {
            open.pop();
        }
        let token = &tokens[i];
        let part = &text[token.range.clone()];
        match token.kind {
            Kind::Open => {
                let end = s.end[i];
                if s.verbatim[i] || (s.closed[i] && end == i + 2) {
                    let to = tokens[end - 1].range.end;
                    let whole = &text[token.range.start..to];
                    // The line break before the next tag is layout, not contents, when the
                    // element was never closed.
                    let whole = if s.closed[i] {
                        whole
                    } else {
                        whole.trim_end_matches(is_space)
                    };
                    line(&mut out, open.len(), whole);
                    i = end;
                    continue;
                }
                line(&mut out, open.len(), part);
                open.push(i);
            }
            Kind::Close => {
                if s.opened[i].is_some() {
                    open.pop();
                }
                line(&mut out, open.len(), part);
            }
            Kind::Text => {
                let shown = part.trim_start_matches('\u{FEFF}').trim_matches(is_space);
                if !shown.is_empty() {
                    line(&mut out, open.len(), shown);
                }
            }
            _ => line(&mut out, open.len(), part),
        }
        i += 1;
    }
    out
}

/// Each element, comment and instruction on its own line; elements with text as written.
pub fn format(text: &str, tokens: &[Token], indent: Indent) -> String {
    write(text, tokens, Some(indent))
}

/// No whitespace between tags where an element holds no other text.
pub fn minify(text: &str, tokens: &[Token]) -> String {
    write(text, tokens, None)
}

/// Whether `text` is a well-formed document, for smart paste.
pub fn is_well_formed(text: &str) -> bool {
    check(text, &scan(text)).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formatted(text: &str) -> String {
        format(text, &scan(text), Indent::Two)
    }

    fn minified(text: &str) -> String {
        minify(text, &scan(text))
    }

    fn error(text: &str) -> (usize, usize, String) {
        let e = check(text, &scan(text)).unwrap_or_else(|| panic!("no error in {text}"));
        (e.line, e.column, e.message)
    }

    const WELL_FORMED: &[&str] = &[
        "<a/>",
        "\u{FEFF}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<a></a>\n",
        "<!-- before --><?go on?><a x='1' y=\"&lt;>\">t&#233;&#x1F600;</a><!-- after -->",
        "<!DOCTYPE a [<!ELEMENT a (#PCDATA)> <!ENTITY b \"x > y\"> <!-- ' ] --> ]><a>&b;</a>",
        "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0//EN\" \"http://x/y.dtd\"><a>&nbsp;</a>",
        "<a><![CDATA[a < b && c]]></a>",
        "<a xmlns:n='u'><n:b n:c='1'/><n:b></n:b ></a>",
        "<a xml:space=\"preserve\"> <b/> </a>",
        "<\u{e9}l\u{e9}ment-1.x/>",
        "<a>]] > ]]</a>",
        "<a\n  b\t=\n'1'\n/>",
    ];

    const BROKEN: &[(&str, &str)] = &[
        ("", "no root element"),
        ("text", "inside the root"),
        ("<a>", "never closed"),
        ("</a>", "closes nothing"),
        ("<a/><b/>", "one root element"),
        ("<a/>text", "inside the root"),
        ("<a b='1' b='2'/>", "repeated"),
        ("<a b=1/>", "in quotes"),
        ("<a b/>", "has no value"),
        ("<a b='1'c='2'/>", "a space before"),
        ("<a b='<'/>", "`&lt;`"),
        ("<a>1 < 2</a>", "`&lt;`"),
        ("<a>x & y</a>", "`&amp;`"),
        ("<a>&nope;</a>", "not defined"),
        ("<a>&#0;</a>", "not a character"),
        ("<a>&#x;</a>", "not a character"),
        ("<a>]]></a>", "`]]&gt;`"),
        ("<a><!-- x -- y --></a>", "inside a comment"),
        ("<a><!-- x </a>", "never finished"),
        ("<a><![CDATA[ x </a>", "never finished"),
        ("<a><b x='1</a>", "never finished"),
        ("<a><b </a>", "never finished"),
        (" <?xml version='1.0'?><a/>", "very first"),
        ("<?xml encoding='utf-8'?><a/>", "a version"),
        ("<a/><!DOCTYPE a>", "one doctype"),
        ("<n:a/>", "prefix `n` is not declared"),
        ("<a n:b='1'/>", "prefix `n` is not declared"),
        (
            "<a><b xmlns:n='u'/><n:c/></a>",
            "prefix `n` is not declared",
        ),
        ("<a>\u{1}</a>", "control character"),
        ("<a></a b>", "followed by"),
        ("<a 1='x'/>", "can't start an attribute"),
    ];

    #[test]
    fn tokens_cover_the_text() {
        for text in WELL_FORMED
            .iter()
            .copied()
            .chain(BROKEN.iter().map(|b| b.0))
        {
            let joined: String = scan(text).iter().map(|t| &text[t.range.clone()]).collect();
            assert_eq!(joined, text);
        }
    }

    #[test]
    fn well_formed_and_not() {
        for text in WELL_FORMED {
            assert_eq!(check(text, &scan(text)), None, "{text}");
        }
        for (text, says) in BROKEN {
            let (_, _, message) = error(text);
            assert!(message.contains(says), "{text}: {message}");
        }
    }

    #[test]
    fn errors_have_their_place() {
        let (line, column, message) = error("<a>\n<b></c>\n</a>");
        assert_eq!((line, column), (2, 4));
        assert_eq!(message, "`</c>` does not match `<b>`, opened on line 2.");
        assert_eq!(error("<a>x & y</a>").1, 6);
        let (_, column, message) = error("<foo><bar>abc</bar><bar>abc</foo>");
        assert_eq!((column, message.as_str()), (20, "`<bar>` is never closed."));
    }

    #[test]
    fn formats() {
        assert_eq!(
            formatted("<a><b x='1'>hi</b><c/></a>"),
            "<a>\n  <b x='1'>hi</b>\n  <c/>\n</a>"
        );
        let mixed = "<p>one <b>two</b> three</p>";
        assert_eq!(formatted(mixed), mixed);
        assert_eq!(
            formatted("<a><b><![CDATA[a < b]]></b><c></c><d> </d></a>"),
            "<a>\n  <b><![CDATA[a < b]]></b>\n  <c></c>\n  <d> </d>\n</a>"
        );
        assert_eq!(
            formatted("<?xml version='1.0'?><!-- x --><a><p xml:space='preserve'> <b/> </p></a>"),
            "<?xml version='1.0'?>\n<!-- x -->\n<a>\n  <p xml:space='preserve'> <b/> </p>\n</a>"
        );
    }

    #[test]
    fn minify_undoes_format() {
        let text = "<a><b x='1'>hi</b><c/><!-- k --><p>one <b>two</b></p></a>";
        assert_eq!(minified(&formatted(text)), text);
    }

    #[test]
    fn broken_input_still_formats() {
        assert_eq!(formatted("<a><b/></a><c/>"), "<a>\n  <b/>\n</a>\n<c/>");
        assert_eq!(
            formatted("<ac:body><p>x</p></ac:body>"),
            "<ac:body>\n  <p>x</p>\n</ac:body>"
        );
        assert_eq!(
            formatted("<foo><bar>abc</bar><bar>abc</foo>"),
            "<foo>\n  <bar>abc</bar>\n  <bar>abc\n</foo>"
        );
        assert_eq!(formatted("<a></b><c/></a>"), "<a>\n  </b>\n  <c/>\n</a>");
        assert_eq!(formatted("<a><b><c/></a>"), "<a>\n  <b>\n    <c/>\n</a>");
        assert_eq!(formatted("<a><b/><c x='1"), "<a>\n  <b/>\n  <c x='1");
    }

    #[test]
    fn only_whitespace_between_tags_changes() {
        let solid = |t: &str| {
            t.chars()
                .filter(|c| !is_space(*c) && *c != '\u{FEFF}')
                .collect::<String>()
        };
        for text in WELL_FORMED
            .iter()
            .copied()
            .chain(BROKEN.iter().map(|b| b.0))
        {
            let out = formatted(text);
            assert_eq!(solid(&out), solid(text), "{text}");
            assert_eq!(solid(&minified(text)), solid(text), "{text}");
            assert_eq!(formatted(&out), out, "formatting twice: {text}");
        }
    }

    #[test]
    fn entities_are_never_expanded() {
        let mut bomb = String::from("<!DOCTYPE a [<!ENTITY e0 \"ha\">");
        for i in 1..=10 {
            let refs = format!("&e{};", i - 1).repeat(10);
            bomb.push_str(&format!("<!ENTITY e{i} \"{refs}\">"));
        }
        bomb.push_str("]><a>&e10;</a>");
        assert_eq!(check(&bomb, &scan(&bomb)), None);
        assert!(formatted(&bomb).ends_with("<a>&e10;</a>"));
        let external = "<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///c:/windows/win.ini\">]><a>&x;</a>";
        assert_eq!(check(external, &scan(external)), None);
        assert!(formatted(external).ends_with("<a>&x;</a>"));
    }

    #[test]
    fn deep_nesting_does_not_overflow() {
        let n = 100_000;
        let text = "<a>".repeat(n) + &"</a>".repeat(n);
        assert!(is_well_formed(&text));
        assert_eq!(minified(&text), text);
    }
}
