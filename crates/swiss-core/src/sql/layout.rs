//! Laying tokens out. Only whitespace and the case of keywords are ever written differently.

use super::{Case, Commas, Dialect, Kind, Options, Token};
use crate::json::Indent;

/// Parentheses and `CASE` longer than this are split over lines.
const LINE: usize = 60;

/// Words that are keywords in every dialect here.
const COMMON: &[&str] = &[
    "ADD",
    "ALL",
    "ALTER",
    "AND",
    "ANY",
    "AS",
    "ASC",
    "BETWEEN",
    "BY",
    "CASE",
    "CHECK",
    "CONSTRAINT",
    "CREATE",
    "CROSS",
    "DEFAULT",
    "DELETE",
    "DESC",
    "DISTINCT",
    "DROP",
    "ELSE",
    "END",
    "EXISTS",
    "FOR",
    "FOREIGN",
    "FROM",
    "GROUP",
    "HAVING",
    "IN",
    "INNER",
    "INSERT",
    "INTO",
    "IS",
    "JOIN",
    "LEFT",
    "LIKE",
    "NATURAL",
    "NOT",
    "NULL",
    "ON",
    "OR",
    "ORDER",
    "OUTER",
    "PRIMARY",
    "REFERENCES",
    "RIGHT",
    "SELECT",
    "SET",
    "TABLE",
    "THEN",
    "TO",
    "UNION",
    "UNIQUE",
    "UPDATE",
    "USING",
    "VALUES",
    "WHEN",
    "WHERE",
    "WITH",
];

fn dialect_words(dialect: Dialect) -> &'static [&'static str] {
    match dialect {
        Dialect::Standard => &[
            "BEGIN",
            "CAST",
            "COLUMN",
            "COMMIT",
            "CURRENT_DATE",
            "CURRENT_TIMESTAMP",
            "DECLARE",
            "EXCEPT",
            "FALSE",
            "FETCH",
            "FULL",
            "GRANT",
            "INTERSECT",
            "LATERAL",
            "LIMIT",
            "MERGE",
            "OFFSET",
            "ONLY",
            "OVER",
            "PARTITION",
            "RECURSIVE",
            "REVOKE",
            "ROLLBACK",
            "ROWS",
            "TRUE",
            "WINDOW",
        ],
        Dialect::SqlServer => &[
            "BEGIN",
            "BREAK",
            "COLLATE",
            "COLUMN",
            "COMMIT",
            "CONTINUE",
            "CURSOR",
            "DATABASE",
            "DECLARE",
            "EXCEPT",
            "EXEC",
            "EXECUTE",
            "FETCH",
            "FULL",
            "FUNCTION",
            "GRANT",
            "IF",
            "INDEX",
            "INTERSECT",
            "KEY",
            "MERGE",
            "OPTION",
            "OVER",
            "PIVOT",
            "PRINT",
            "PROC",
            "PROCEDURE",
            "RETURN",
            "REVOKE",
            "ROLLBACK",
            "TOP",
            "TRAN",
            "TRANSACTION",
            "TRIGGER",
            "TRUNCATE",
            "UNPIVOT",
            "USE",
            "VIEW",
            "WHILE",
        ],
        Dialect::PostgreSql => &[
            "ANALYZE",
            "ARRAY",
            "CAST",
            "COLLATE",
            "COLUMN",
            "CURRENT_DATE",
            "CURRENT_TIMESTAMP",
            "DO",
            "EXCEPT",
            "FALSE",
            "FETCH",
            "FULL",
            "GRANT",
            "ILIKE",
            "INTERSECT",
            "LATERAL",
            "LIMIT",
            "OFFSET",
            "ONLY",
            "RETURNING",
            "SIMILAR",
            "TRUE",
            "WINDOW",
        ],
        Dialect::MySql => &[
            "CALL",
            "COLLATE",
            "COLUMN",
            "CURRENT_DATE",
            "CURRENT_TIMESTAMP",
            "DATABASE",
            "DECLARE",
            "DIV",
            "EXCEPT",
            "EXPLAIN",
            "FALSE",
            "FORCE",
            "GRANT",
            "IF",
            "IGNORE",
            "INDEX",
            "INTERSECT",
            "INTERVAL",
            "KEY",
            "LATERAL",
            "LIMIT",
            "MOD",
            "OVER",
            "PARTITION",
            "PROCEDURE",
            "RECURSIVE",
            "REGEXP",
            "REPLACE",
            "REVOKE",
            "RLIKE",
            "ROWS",
            "STRAIGHT_JOIN",
            "TRIGGER",
            "TRUE",
            "UNSIGNED",
            "USE",
            "WHILE",
            "WINDOW",
        ],
        Dialect::Sqlite => &[
            "AUTOINCREMENT",
            "COLLATE",
            "COMMIT",
            "EXCEPT",
            "INDEX",
            "INTERSECT",
            "ISNULL",
            "LIMIT",
            "NOTNULL",
            "RETURNING",
            "TRANSACTION",
        ],
        Dialect::Oracle => &[
            "BEGIN",
            "COLUMN",
            "COMMENT",
            "CONNECT",
            "DECLARE",
            "FETCH",
            "FULL",
            "GRANT",
            "INDEX",
            "INTERSECT",
            "LEVEL",
            "MERGE",
            "MINUS",
            "OF",
            "OFFSET",
            "OPTION",
            "OVER",
            "PARTITION",
            "PRIOR",
            "REVOKE",
            "ROWNUM",
            "ROWS",
            "START",
            "SYSDATE",
            "TRIGGER",
            "VIEW",
        ],
    }
}

/// After these a space always follows, even before a parenthesis.
fn takes_space(word: &str) -> bool {
    matches!(
        word,
        "SELECT"
            | "FROM"
            | "WHERE"
            | "AND"
            | "OR"
            | "IN"
            | "BY"
            | "ON"
            | "HAVING"
            | "WHEN"
            | "THEN"
            | "ELSE"
            | "VALUES"
            | "SET"
            | "USING"
            | "DISTINCT"
            | "AS"
            | "UNION"
            | "LIMIT"
            | "INTO"
            | "CASE"
            | "BETWEEN"
            | "OFFSET"
            | "FETCH"
            | "WITH"
            | "RETURNING"
    )
}

fn is_comment(kind: Kind) -> bool {
    matches!(kind, Kind::LineComment | Kind::BlockComment)
}

/// A token that is not whitespace, with what stood before it.
struct Item<'a> {
    kind: Kind,
    text: &'a str,
    /// In capitals, for a word that is not part of a dotted name; empty for anything else.
    word: String,
    keyword: bool,
    /// Whitespace, and a line break in it, before this in the input.
    space: bool,
    newline: bool,
}

fn items<'a>(text: &'a str, tokens: &[Token], dialect: Dialect) -> Vec<Item<'a>> {
    let mut out: Vec<Item<'a>> = Vec::with_capacity(tokens.len());
    let (mut space, mut newline) = (false, false);
    for token in tokens {
        let part = &text[token.range.clone()];
        if token.kind == Kind::Space {
            space = true;
            newline = part.contains(['\n', '\r']);
            continue;
        }
        out.push(Item {
            kind: token.kind,
            text: part,
            word: String::new(),
            keyword: false,
            space: std::mem::take(&mut space),
            newline: std::mem::take(&mut newline),
        });
    }
    let more = dialect_words(dialect);
    for i in 0..out.len() {
        let dotted = (i > 0 && out[i - 1].kind == Kind::Dot)
            || out.get(i + 1).is_some_and(|n| n.kind == Kind::Dot);
        if out[i].kind == Kind::Word && !dotted {
            let word = out[i].text.to_ascii_uppercase();
            out[i].keyword =
                COMMON.binary_search(&word.as_str()).is_ok() || more.contains(&word.as_str());
            out[i].word = word;
        }
    }
    out
}

impl Item<'_> {
    fn is(&self, word: &str) -> bool {
        self.word == word
    }

    fn is_comparison(&self) -> bool {
        self.kind == Kind::Op && matches!(self.text, "=" | "<>" | "!=" | "<" | ">" | "<=" | ">=")
    }

    fn write(&self, out: &mut String, case: Case) {
        match case {
            Case::Upper if self.keyword => out.push_str(&self.word),
            Case::Lower if self.keyword => out.push_str(&self.word.to_ascii_lowercase()),
            _ => out.push_str(self.text),
        }
    }
}

/// Whether a space goes between two items on one line.
fn spaced(a: &Item<'_>, b: &Item<'_>) -> bool {
    use Kind::*;
    if is_comment(a.kind) || is_comment(b.kind) {
        return true;
    }
    if matches!(b.kind, Comma | Semi | Close) || a.kind == Open {
        return false;
    }
    if matches!(a.kind, Comma | Semi) {
        return true;
    }
    if a.kind == Dot || b.kind == Dot {
        return b.space;
    }
    a.is_comparison()
        || b.is_comparison()
        || takes_space(&a.word)
        || (!b.word.is_empty() && COMMON.binary_search(&b.word.as_str()).is_ok())
        || (b.kind == Word && matches!(a.kind, Close | Str | Quoted))
        || b.space
}

pub fn minify(text: &str, tokens: &[Token], options: Options) -> String {
    let all = items(text, tokens, options.dialect);
    let mut out = String::with_capacity(text.len());
    let mut last: Option<&Item<'_>> = None;
    let (mut space, mut newline) = (false, false);
    for item in &all {
        space |= item.space;
        newline |= item.newline;
        if is_comment(item.kind) && !item.text.starts_with("/*+") && !item.text.starts_with("/*!") {
            space = true;
            continue;
        }
        if let Some(a) = last {
            if a.kind == Kind::Command
                || item.kind == Kind::Command
                || (a.kind == Kind::Str && item.kind == Kind::Str && newline)
            {
                out.push('\n');
            } else if space && !joins(a, item) {
                out.push(' ');
            }
        }
        item.write(&mut out, options.case);
        last = Some(item);
        (space, newline) = (false, false);
    }
    out
}

/// Whether two items read the same with nothing between them.
fn joins(a: &Item<'_>, b: &Item<'_>) -> bool {
    use Kind::*;
    // Beside a comparison, what can't be read as one longer operator.
    let plain = |i: &Item<'_>| matches!(i.kind, Word | Number | Str | Quoted | Open | Close);
    if a.kind == Comma || a.kind == Semi || a.kind == Open || matches!(b.kind, Comma | Semi | Close)
    {
        return true;
    }
    (a.is_comparison() && plain(b)) || (b.is_comparison() && plain(a))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    /// A space, or nothing.
    Inline,
    Line(usize),
    /// A blank line and then the indented line.
    Blank(usize),
}

/// Statements, at the top or in a subquery or a `BEGIN` block.
#[derive(Debug, Default)]
struct Block {
    base: usize,
    /// The indent of the parenthesis or `BEGIN` that opened it.
    outer: usize,
    /// The next token starts a statement.
    start: bool,
    /// The statement's first word, and the one before it.
    lead: String,
    before: String,
    /// In a clause whose contents are indented below it.
    clause: String,
    between: bool,
    join: bool,
}

#[derive(Debug)]
enum Frame {
    Block(Block),
    /// Kept on one line.
    Inline,
    /// Parentheses split at their commas.
    Split(usize),
    Case {
        split: bool,
        indent: usize,
    },
}

struct Layout<'a> {
    all: Vec<Item<'a>>,
    /// The items that are not comments, as places in `all`.
    solid: Vec<usize>,
    /// For each solid item, the one that closes or opens it.
    partner: Vec<Option<usize>>,
    /// Characters on one line up to and including each item in `all`.
    width: Vec<usize>,
    dialect: Dialect,
}

impl<'a> Layout<'a> {
    fn new(all: Vec<Item<'a>>, dialect: Dialect) -> Layout<'a> {
        let solid: Vec<usize> = (0..all.len())
            .filter(|&i| !is_comment(all[i].kind))
            .collect();
        let mut width = Vec::with_capacity(all.len());
        let mut sum = 0;
        for (i, item) in all.iter().enumerate() {
            sum += item.text.chars().count();
            if i > 0 && spaced(&all[i - 1], item) {
                sum += 1;
            }
            width.push(sum);
        }
        let mut l = Layout {
            partner: vec![None; solid.len()],
            all,
            solid,
            width,
            dialect,
        };
        let mut open: Vec<usize> = Vec::new();
        for k in 0..l.solid.len() {
            let item = l.at(k);
            match item.kind {
                Kind::Open => open.push(k),
                Kind::Close => {
                    if let Some(i) = open.iter().rposition(|&o| l.at(o).kind == Kind::Open) {
                        let o = open[i];
                        open.truncate(i);
                        l.partner[o] = Some(k);
                        l.partner[k] = Some(o);
                    }
                }
                Kind::Word if item.is("CASE") && !(k > 0 && l.at(k - 1).is("END")) => open.push(k),
                Kind::Word if item.is("BEGIN") && l.begins_block(k) => open.push(k),
                Kind::Word if item.is("END") => {
                    let flow = matches!(l.word(k + 1), "IF" | "LOOP" | "WHILE" | "REPEAT" | "FOR");
                    if !flow
                        && let Some(&o) = open.last()
                        && l.at(o).kind == Kind::Word
                    {
                        open.pop();
                        l.partner[o] = Some(k);
                        l.partner[k] = Some(o);
                    }
                }
                _ => {}
            }
        }
        l
    }

    fn at(&self, k: usize) -> &Item<'a> {
        &self.all[self.solid[k]]
    }

    fn word(&self, k: usize) -> &str {
        self.solid.get(k).map_or("", |&i| &self.all[i].word)
    }

    fn kind(&self, k: usize) -> Option<Kind> {
        self.solid.get(k).map(|&i| self.all[i].kind)
    }

    /// `BEGIN` that opens a block of statements rather than a transaction.
    fn begins_block(&self, k: usize) -> bool {
        !matches!(self.kind(k + 1), None | Some(Kind::Semi | Kind::Command))
            && !matches!(
                self.word(k + 1),
                "TRAN"
                    | "TRANSACTION"
                    | "WORK"
                    | "ISOLATION"
                    | "READ"
                    | "DEFERRED"
                    | "IMMEDIATE"
                    | "EXCLUSIVE"
                    | "DISTRIBUTED"
                    | "DIALOG"
                    | "CONVERSATION"
            )
    }

    /// The length of items `a` to `b` on one line.
    fn length(&self, a: usize, b: usize) -> usize {
        let (a, b) = (self.solid[a], self.solid[b]);
        self.width[b] - self.width[a] + self.all[a].text.chars().count()
    }

    fn is_subquery(&self, open: usize) -> bool {
        matches!(self.word(open + 1), "SELECT" | "WITH")
            || (self.word(open + 1) == "VALUES" && self.kind(open + 2) == Some(Kind::Open))
    }

    /// Whether a line break came anywhere between this item and the one before it.
    fn new_line(&self, k: usize) -> bool {
        let from = if k == 0 { 0 } else { self.solid[k - 1] + 1 };
        self.all[from..=self.solid[k]].iter().any(|i| i.newline)
    }

    /// The last word of a join that starts here (`LEFT OUTER JOIN`), if one does.
    fn join(&self, k: usize) -> Option<usize> {
        for j in k..k + 5 {
            match self.word(j) {
                "JOIN" | "STRAIGHT_JOIN" => return Some(j),
                "APPLY" if j > k => return Some(j),
                "NATURAL" | "INNER" | "LEFT" | "RIGHT" | "FULL" | "CROSS" | "OUTER" | "SEMI"
                | "ANTI" | "GLOBAL" | "ASOF" => {}
                "HASH" | "LOOP" | "MERGE" | "REMOTE" if j > k => {}
                _ => return None,
            }
        }
        None
    }

    /// The clause that starts here: its last item, and whether its contents go below it.
    fn clause(&self, k: usize, b: &Block) -> Option<(usize, bool)> {
        let w = |j: usize| self.word(k + j);
        let prev = if k == 0 { "" } else { self.word(k - 1) };
        let prev_kind = if k == 0 { None } else { self.kind(k - 1) };
        // Where a statement can start: also after the names of a `WITH`.
        let start = b.start
            || (b.clause == "WITH" && prev_kind == Some(Kind::Close))
            || (matches!(b.lead.as_str(), "EXPLAIN" | "CREATE" | "ANALYZE")
                && prev != "ON"
                && matches!(prev, "EXPLAIN" | "ANALYZE" | "AS"));
        let plain = matches!(
            b.lead.as_str(),
            "GRANT" | "REVOKE" | "DENY" | "SET" | "COMMENT" | "DROP" | "TRUNCATE"
        ) && !b.start;
        if plain {
            return None;
        }
        // Words that are often names too.
        let soft = || {
            let after = self.kind(k + 1);
            !b.clause.is_empty()
                && !matches!(prev_kind, None | Some(Kind::Comma | Kind::Op | Kind::Open))
                && !takes_space(prev)
                && !matches!(after, None | Some(Kind::Comma | Kind::Close | Kind::Semi))
                && !(k + 1 < self.solid.len() && self.at(k + 1).is_comparison())
        };
        Some(match w(0) {
            "SELECT" => {
                let mut end = k;
                if matches!(w(1), "DISTINCT" | "ALL") {
                    end += 1;
                }
                if self.word(end) == "DISTINCT"
                    && self.word(end + 1) == "ON"
                    && let Some(Some(close)) = self.partner.get(end + 2)
                {
                    end = *close;
                }
                if self.word(end + 1) == "TOP" {
                    match self.kind(end + 2) {
                        Some(Kind::Number | Kind::Param) => end += 2,
                        Some(Kind::Open) => end = self.partner[end + 2].unwrap_or(end),
                        _ => {}
                    }
                }
                (end, true)
            }
            "FROM" if prev == "DISTINCT" && matches!(b.clause.as_str(), "SELECT") => return None,
            "FROM" if prev == "DISTINCT" => return None,
            "FROM" | "WHERE" | "HAVING" if !b.start => (k, true),
            "GROUP" | "ORDER" if w(1) == "BY" => (k + 1, true),
            "ORDER" if w(1) == "SIBLINGS" && w(2) == "BY" => (k + 2, true),
            "CONNECT" if w(1) == "BY" => (k + 1, true),
            "START" if w(1) == "WITH" && !b.start => (k + 1, true),
            "LIMIT" | "OFFSET" | "FETCH" | "RETURNING" | "WINDOW" | "QUALIFY" if soft() => {
                (k, true)
            }
            "OUTPUT" if soft() && self.dialect == Dialect::SqlServer && b.lead != "EXEC" => {
                (k, true)
            }
            "INTO" if matches!(b.clause.as_str(), "SELECT") && prev != "INSERT" => (k, true),
            "VALUES" if !matches!(b.clause.as_str(), "SET" | "ON") => (k, true),
            "SET"
                if !b.start
                    && matches!(
                        b.lead.as_str(),
                        "UPDATE" | "MERGE" | "INSERT" | "WITH" | "REPLACE"
                    ) =>
            {
                (k, true)
            }
            "UNION" | "INTERSECT" | "EXCEPT" => {
                (k + usize::from(matches!(w(1), "ALL" | "DISTINCT")), false)
            }
            "MINUS" if soft() && w(1) == "SELECT" => (k, false),
            "INSERT" | "REPLACE" | "MERGE" if start && w(1) == "INTO" => (k + 1, true),
            "DELETE" if start && w(1) == "FROM" => (k + 1, true),
            "UPDATE" | "DELETE" | "INSERT" if start => (k, true),
            "MERGE" if start && self.kind(k + 1) != Some(Kind::Op) => (k, true),
            "USING" if matches!(b.lead.as_str(), "MERGE" | "DELETE") && !b.join => (k, true),
            "WITH" if (b.start || prev == "AS") && self.kind(k + 1) != Some(Kind::Open) => {
                (k + usize::from(w(1) == "RECURSIVE"), true)
            }
            "WHEN" if b.lead == "MERGE" => (k, false),
            "ON" if w(1) == "DUPLICATE" && w(2) == "KEY" && w(3) == "UPDATE" => (k + 3, true),
            "ON" if w(1) == "CONFLICT" => (k + 1, false),
            "FOR" if matches!(w(1), "UPDATE" | "SHARE" | "XML" | "JSON") && soft() => (k, false),
            _ => return None,
        })
    }

    /// In SQL Server's language statements often end without a `;`: a word on a new line that
    /// can only start one does so.
    fn starts_statement(&self, k: usize, b: &Block) -> bool {
        if self.dialect != Dialect::SqlServer || b.start || k == 0 {
            return false;
        }
        if matches!(
            self.word(k - 1),
            "AS" | "THEN"
                | "FOR"
                | "ON"
                | "OR"
                | "AFTER"
                | "OF"
                | "ELSE"
                | "GRANT"
                | "DENY"
                | "REVOKE"
                | "AND"
                | "NOT"
                | "WITH"
                | "END"
                | "BEGIN"
                | "INSTEAD"
        ) || matches!(self.kind(k - 1), Some(Kind::Comma | Kind::Op | Kind::Dot))
        {
            return false;
        }
        // Another statement can't hold these words here, so one of them ends it.
        let simple = matches!(
            b.lead.as_str(),
            "SET"
                | "DECLARE"
                | "EXEC"
                | "EXECUTE"
                | "PRINT"
                | "USE"
                | "TRUNCATE"
                | "DROP"
                | "COMMIT"
                | "ROLLBACK"
        );
        // `SELECT` gets its own line anyway, so it must not depend on having one already.
        if self.word(k) == "SELECT" {
            return simple;
        }
        if !self.new_line(k) {
            return false;
        }
        match self.word(k) {
            "DECLARE" | "PRINT" | "WHILE" | "RETURN" | "COMMIT" | "ROLLBACK" | "USE"
            | "TRUNCATE" | "RAISERROR" | "THROW" | "IF" => true,
            "EXEC" | "EXECUTE" => b.lead != "INSERT",
            "SET" => !matches!(
                b.lead.as_str(),
                "UPDATE" | "MERGE" | "ALTER" | "WITH" | "INSERT" | "REPLACE"
            ),
            "CREATE" | "ALTER" | "DROP" => b.lead != "ALTER",
            "INSERT" | "UPDATE" | "DELETE" | "MERGE" => simple,
            _ => false,
        }
    }
}

struct Writer {
    out: String,
    unit: &'static str,
    indent: usize,
}

impl Writer {
    fn line(&mut self, indent: usize, blank: bool) {
        if self.out.is_empty() {
            return;
        }
        self.out.push_str(if blank { "\n\n" } else { "\n" });
        for _ in 0..indent {
            self.out.push_str(self.unit);
        }
        self.indent = indent;
    }

    fn go(&mut self, to: Break, space: bool) {
        match to {
            Break::Inline if space && !self.out.is_empty() => self.out.push(' '),
            Break::Inline => {}
            Break::Line(indent) => self.line(indent, false),
            Break::Blank(indent) => self.line(indent, true),
        }
    }
}

pub fn format(text: &str, tokens: &[Token], options: Options) -> String {
    let l = Layout::new(items(text, tokens, options.dialect), options.dialect);
    let mut w = Writer {
        out: String::with_capacity(text.len() * 3 / 2),
        unit: match options.indent {
            Indent::Two => "  ",
            Indent::Four => "    ",
            Indent::Tab => "\t",
        },
        indent: 0,
    };
    let mut frames = vec![Frame::Block(Block {
        start: true,
        ..Block::default()
    })];
    let mut next = Break::Inline;
    // The clause heading being written: its last item, and whether contents follow below.
    let mut heading: Option<(usize, bool)> = None;

    for k in 0..l.solid.len() {
        let item = l.at(k);
        let mut to = std::mem::replace(&mut next, Break::Inline);
        let mut push = None;

        if heading.is_some_and(|(end, _)| k <= end) {
            to = Break::Inline;
        } else {
            match item.kind {
                Kind::Semi => {
                    to = Break::Inline;
                    if let Some(Frame::Block(b)) = frames.last_mut() {
                        next = Break::Blank(b.base);
                        *b = Block {
                            base: b.base,
                            outer: b.outer,
                            start: true,
                            before: std::mem::take(&mut b.lead),
                            ..Block::default()
                        };
                    }
                }
                Kind::Command => {
                    to = Break::Line(0);
                    next = Break::Line(0);
                    if let Some(Frame::Block(b)) = frames.last_mut() {
                        next = Break::Blank(b.base);
                        *b = Block {
                            base: b.base,
                            outer: b.outer,
                            start: true,
                            ..Block::default()
                        };
                    }
                }
                Kind::Comma => {
                    let split = match frames.last() {
                        Some(Frame::Block(b)) if !b.clause.is_empty() => Some(b.base + 1),
                        Some(Frame::Split(indent)) => Some(indent + 1),
                        _ => None,
                    };
                    if let Some(Frame::Block(b)) = frames.last_mut() {
                        b.join = false;
                    }
                    if let Some(indent) = split {
                        match options.commas {
                            Commas::After => next = Break::Line(indent),
                            Commas::Before => to = Break::Line(indent),
                        }
                    }
                }
                Kind::Close if l.partner[k].is_some() => match frames.pop() {
                    Some(Frame::Block(b)) => to = Break::Line(b.outer),
                    Some(Frame::Split(indent)) => to = Break::Line(indent),
                    _ => {}
                },
                Kind::Open if l.partner[k].is_some() => {
                    let close = l.partner[k].unwrap_or(k);
                    let commas = || {
                        // Its own commas, not those of parentheses inside it.
                        let mut j = k + 1;
                        while j < close {
                            match l.kind(j) {
                                Some(Kind::Comma) => return true,
                                Some(Kind::Open) => j = l.partner[j].unwrap_or(j),
                                _ => {}
                            }
                            j += 1;
                        }
                        false
                    };
                    push = Some(if l.is_subquery(k) {
                        Frame::Block(Block {
                            start: true,
                            ..Block::default()
                        })
                    } else if l.length(k, close) > LINE && commas() {
                        Frame::Split(0)
                    } else {
                        Frame::Inline
                    });
                }
                Kind::Word if item.is("CASE") && l.partner[k].is_some() => {
                    push = Some(Frame::Case {
                        split: l.length(k, l.partner[k].unwrap_or(k)) > LINE,
                        indent: 0,
                    });
                }
                Kind::Word if item.is("END") && l.partner[k].is_some() => match frames.pop() {
                    Some(Frame::Case {
                        split: true,
                        indent,
                    }) => to = Break::Line(indent),
                    Some(Frame::Block(b)) => {
                        to = Break::Line(b.outer);
                        let more = matches!(l.word(k + 1), "TRY" | "CATCH" | "CONVERSATION");
                        if more {
                            heading = Some((k + 1, false));
                        }
                        next = if more {
                            Break::Inline
                        } else {
                            Break::Line(b.outer)
                        };
                        if let Some(Frame::Block(outer)) = frames.last_mut() {
                            outer.start = true;
                            outer.clause.clear();
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
            // Where a line starts inside statements.
            let place = frames.len();
            match frames.last_mut() {
                Some(Frame::Case {
                    split: true,
                    indent,
                }) if push.is_none() && matches!(item.word.as_str(), "WHEN" | "ELSE") => {
                    to = Break::Line(*indent + 1);
                }
                Some(Frame::Block(b))
                    if !matches!(item.kind, Kind::Semi | Kind::Command | Kind::Comma)
                        && !(item.is("END") && l.partner[k].is_some()) =>
                {
                    if to == Break::Inline && l.starts_statement(k, b) {
                        let lead = std::mem::take(&mut b.lead);
                        to = if matches!(lead.as_str(), "IF" | "WHILE" | "ELSE") {
                            Break::Line(b.base)
                        } else {
                            Break::Blank(b.base)
                        };
                        *b = Block {
                            base: b.base,
                            outer: b.outer,
                            start: true,
                            before: lead,
                            ..Block::default()
                        };
                    }
                    if b.start && item.is("DECLARE") && b.before == "DECLARE" {
                        to = Break::Line(b.base);
                    }
                    if item.is("BEGIN") && l.partner[k].is_some() {
                        if !matches!(to, Break::Blank(_)) {
                            to = Break::Line(b.base);
                        }
                        push = Some(Frame::Block(Block {
                            start: true,
                            ..Block::default()
                        }));
                    } else if let Some((end, body)) = l.clause(k, b) {
                        if !matches!(to, Break::Blank(_)) {
                            to = Break::Line(b.base);
                        }
                        heading = Some((end, body));
                        if b.start {
                            b.lead = item.word.clone();
                        }
                        // The statement after its `WITH` names is what the rest belongs to.
                        if b.lead == "WITH"
                            && matches!(
                                item.word.as_str(),
                                "INSERT" | "UPDATE" | "DELETE" | "MERGE"
                            )
                        {
                            b.lead = item.word.clone();
                        }
                        b.clause = if body {
                            item.word.clone()
                        } else {
                            String::new()
                        };
                        (b.join, b.between, b.start) = (false, false, false);
                    } else {
                        if b.start {
                            b.lead = item.word.clone();
                            b.start = false;
                        }
                        let from = matches!(
                            b.clause.as_str(),
                            "FROM" | "UPDATE" | "DELETE" | "USING" | "INTO" | "JOIN"
                        );
                        if from && let Some(end) = l.join(k) {
                            to = Break::Line(b.base + 1);
                            heading = Some((end, false));
                            (b.join, b.between) = (true, false);
                        } else if item.is("BETWEEN") {
                            b.between = true;
                        } else if matches!(item.word.as_str(), "AND" | "OR") && !b.clause.is_empty()
                        {
                            if item.is("AND") && std::mem::take(&mut b.between) {
                                // The second half of a BETWEEN.
                            } else {
                                to = Break::Line(b.base + 1 + usize::from(b.join));
                            }
                        }
                    }
                }
                _ => {}
            }
            debug_assert_eq!(place, frames.len());
        }

        // A client command keeps its line to itself, whatever follows.
        if k > 0 && l.at(k - 1).kind == Kind::Command && to == Break::Inline {
            to = Break::Line(0);
        }
        // Two strings on separate lines are one string in Standard SQL.
        if k > 0
            && item.kind == Kind::Str
            && l.at(k - 1).kind == Kind::Str
            && l.new_line(k)
            && to == Break::Inline
        {
            to = Break::Line(w.indent);
        }
        let from = if k == 0 { 0 } else { l.solid[k - 1] + 1 };
        comments(&mut w, &l, from..l.solid[k], &mut to);
        let space = l.solid[k] > 0 && spaced(&l.all[l.solid[k] - 1], item);
        w.go(to, space);
        item.write(&mut w.out, options.case);

        if let Some(mut frame) = push {
            match &mut frame {
                Frame::Block(b) => {
                    (b.base, b.outer) = (w.indent + 1, w.indent);
                    if item.is("BEGIN") && matches!(l.word(k + 1), "TRY" | "CATCH" | "ATOMIC") {
                        heading = Some((k + 1, true));
                    }
                    next = Break::Line(b.base);
                }
                Frame::Split(indent) => {
                    *indent = w.indent;
                    next = Break::Line(*indent + 1);
                }
                Frame::Case { indent, .. } => *indent = w.indent,
                Frame::Inline => {}
            }
            frames.push(frame);
        }
        if let Some((end, body)) = heading
            && k >= end
        {
            heading = None;
            if body && let Some(Frame::Block(b)) = frames.last() {
                let own = b.clause.is_empty();
                next = Break::Line(b.base + usize::from(!own));
            }
        } else if heading.is_some() {
            next = Break::Inline;
        }
    }
    let from = l.solid.last().map_or(0, |i| i + 1);
    let mut to = match next {
        Break::Inline => Break::Line(w.indent),
        other => other,
    };
    comments(&mut w, &l, from..l.all.len(), &mut to);
    w.out
}

/// Writes the comments before an item, on the line they were on or on lines of their own, and
/// updates how the item itself starts.
fn comments(w: &mut Writer, l: &Layout<'_>, range: std::ops::Range<usize>, to: &mut Break) {
    let mut broken = false;
    for i in range {
        let item = &l.all[i];
        if item.newline || broken {
            let at = match *to {
                Break::Inline => Break::Line(w.indent),
                other => other,
            };
            w.go(at, false);
            if let Break::Blank(indent) = *to {
                *to = Break::Line(indent);
            }
        } else if !w.out.is_empty() {
            w.out.push(' ');
        }
        w.out.push_str(item.text);
        broken = item.kind == Kind::LineComment || l.all.get(i + 1).is_some_and(|n| n.newline);
    }
    if broken && *to == Break::Inline {
        *to = Break::Line(w.indent);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn common_words_are_sorted() {
        assert!(super::COMMON.is_sorted());
    }
}
