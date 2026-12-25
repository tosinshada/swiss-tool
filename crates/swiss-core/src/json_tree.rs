//! An index over a JSON document for showing it as a tree: one small record per value, so a
//! document with a million values costs only what is open. Also search, and JSONPath.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::ops::Range;
use std::sync::Arc;

use crate::json::{self, Error, Indent, Node};

/// The most rows Expand all opens.
pub const MAX_ROWS: usize = 100_000;

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Object,
    Array,
    String,
    Number,
    Bool,
    Null,
}

/// One value. Ranges are byte offsets into the text.
#[derive(Clone, Debug)]
struct Record {
    parent: u32,
    /// The next value in the same object or array.
    next: u32,
    /// The place among its siblings, from 0.
    position: u32,
    /// Members or items it holds.
    count: u32,
    /// The key as written, with its quotes; empty for items and the document itself.
    key: Range<u32>,
    value: Range<u32>,
    kind: Kind,
}

/// Every value in a document, in document order. Value 0 is the document itself.
#[derive(Clone, Debug)]
pub struct Index {
    text: Arc<str>,
    records: Vec<Record>,
}

impl Index {
    /// Reads `text`, with keys in alphabetical order when `sort` is set.
    pub fn new(text: &str, sort: bool) -> Result<Index, Error> {
        if sort {
            let mut root = json::parse(text)?.root;
            json::sort_keys(&mut root);
            return Ok(Index::build(json::minify(&root).into()));
        }
        // Checking is much quicker than building the tree only to find it has no error.
        if !json::is_valid(text) {
            json::parse(text)?;
        }
        Ok(Index::build(text.into()))
    }

    /// `text` is valid JSON.
    fn build(text: Arc<str>) -> Index {
        let b = text.as_bytes();
        let space = |mut i: usize| {
            while matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
                i += 1;
            }
            i
        };
        let string_end = |mut i: usize| {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i + 1
        };
        let mut records: Vec<Record> = Vec::new();
        // Open objects and arrays, each with its latest child.
        let mut open: Vec<(u32, u32)> = Vec::new();
        let mut i = if text.starts_with('\u{FEFF}') { 3 } else { 0 };
        loop {
            i = space(i);
            match b.get(i) {
                None => break,
                Some(b',') => {
                    i += 1;
                    continue;
                }
                Some(b'}' | b']') => {
                    i += 1;
                    if let Some((at, _)) = open.pop() {
                        records[at as usize].value.end = i as u32;
                    }
                }
                Some(_) => {
                    let id = records.len() as u32;
                    let mut key = 0..0;
                    let mut parent = NONE;
                    let mut position = 0;
                    if let Some((at, last)) = open.last_mut() {
                        parent = *at;
                        if records[parent as usize].kind == Kind::Object {
                            let end = string_end(i);
                            key = i as u32..end as u32;
                            i = space(space(end) + 1);
                        }
                        if *last != NONE {
                            records[*last as usize].next = id;
                        }
                        *last = id;
                        position = records[parent as usize].count;
                        records[parent as usize].count += 1;
                    }
                    let start = i;
                    let kind = match b[i] {
                        b'{' => Kind::Object,
                        b'[' => Kind::Array,
                        b'"' => Kind::String,
                        b't' | b'f' => Kind::Bool,
                        b'n' => Kind::Null,
                        _ => Kind::Number,
                    };
                    match kind {
                        Kind::Object | Kind::Array => {
                            open.push((id, NONE));
                            i += 1;
                        }
                        Kind::String => i = string_end(i),
                        _ => {
                            while b.get(i).is_some_and(|c| {
                                c.is_ascii_alphanumeric() || matches!(c, b'-' | b'+' | b'.')
                            }) {
                                i += 1;
                            }
                        }
                    }
                    records.push(Record {
                        parent,
                        next: NONE,
                        position,
                        count: 0,
                        key,
                        value: start as u32..i as u32,
                        kind,
                    });
                }
            }
            if open.is_empty() {
                break;
            }
        }
        Index { text, records }
    }

    /// How many values there are, with the document itself.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    fn slice(&self, range: &Range<u32>) -> &str {
        &self.text[range.start as usize..range.end as usize]
    }

    pub fn kind(&self, id: usize) -> Kind {
        self.records[id].kind
    }

    /// Members or items of an object or array.
    pub fn count(&self, id: usize) -> usize {
        self.records[id].count as usize
    }

    pub fn parent(&self, id: usize) -> Option<usize> {
        let parent = self.records[id].parent;
        (parent != NONE).then_some(parent as usize)
    }

    /// The members or items of `id`, in order.
    pub fn children(&self, id: usize) -> impl Iterator<Item = usize> + '_ {
        let first = (self.records[id].count > 0).then_some(id + 1);
        std::iter::successors(first, |&at| {
            let next = self.records[at].next;
            (next != NONE).then_some(next as usize)
        })
    }

    /// The branches that hold `id`, outermost first.
    pub fn ancestors(&self, id: usize) -> Vec<usize> {
        let mut out: Vec<usize> =
            std::iter::successors(self.parent(id), |&at| self.parent(at)).collect();
        out.reverse();
        out
    }

    /// The decoded key of an object's member; `None` for items and the document.
    pub fn key(&self, id: usize) -> Option<Cow<'_, str>> {
        let record = &self.records[id];
        (!record.key.is_empty()).then(|| decoded(self.slice(&record.key)))
    }

    /// What names a row: its key, its number in an array, or `$` for the document.
    pub fn name(&self, id: usize) -> String {
        match self.key(id) {
            Some(key) => one_line(&key, 200),
            None if self.records[id].parent == NONE => "$".into(),
            None => self.records[id].position.to_string(),
        }
    }

    /// The value as written.
    pub fn raw(&self, id: usize) -> &str {
        self.slice(&self.records[id].value)
    }

    /// The value on one line: `{3 keys}`, `[12 items]`, or as written, shortened to `max`
    /// characters.
    pub fn summary(&self, id: usize, max: usize) -> String {
        let n = self.count(id);
        let s = if n == 1 { "" } else { "s" };
        match self.kind(id) {
            Kind::Object => format!("{{{n} key{s}}}"),
            Kind::Array => format!("[{n} item{s}]"),
            _ => one_line(self.raw(id), max),
        }
    }

    /// The JSONPath of a value.
    pub fn path(&self, id: usize) -> String {
        let mut out = String::from("$");
        for at in self.ancestors(id).into_iter().chain([id]) {
            match self.key(at) {
                Some(key) => out.push_str(&path_segment(&key)),
                None if self.records[at].parent == NONE => {}
                None => {
                    let _ = write!(out, "[{}]", self.records[at].position);
                }
            }
        }
        out
    }

    /// What Copy value copies: a string's text, another plain value as written, or an object or
    /// array as formatted JSON.
    pub fn copy_text(&self, id: usize, indent: Indent) -> String {
        let raw = self.raw(id);
        match self.kind(id) {
            Kind::String => decoded(raw).into_owned(),
            Kind::Object | Kind::Array => match json::parse(raw) {
                Ok(parsed) => json::format(&parsed.root, indent),
                Err(_) => raw.to_owned(),
            },
            _ => raw.to_owned(),
        }
    }

    /// The values whose key or own text holds `query`, ignoring letter case, in document order.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let needle = query.to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        (0..self.records.len())
            .filter(|&id| {
                self.key(id).is_some_and(|key| holds(&key, &needle))
                    || match self.kind(id) {
                        Kind::Object | Kind::Array => false,
                        Kind::String => holds(&decoded(self.raw(id)), &needle),
                        _ => holds(self.raw(id), &needle),
                    }
            })
            .collect()
    }

    /// How many levels Expand all may open with at most `max_rows` rows, and whether that is all
    /// of them. The first level is always open.
    pub fn levels(&self, max_rows: usize) -> (usize, bool) {
        let depths = self.depths();
        let mut rows: Vec<usize> = Vec::new();
        for &depth in &depths {
            let depth = depth as usize;
            if rows.len() <= depth {
                rows.resize(depth + 1, 0);
            }
            rows[depth] += 1;
        }
        let mut total = 0;
        for (depth, n) in rows.iter().enumerate().skip(1) {
            total += n;
            if total > max_rows && depth > 1 {
                return (depth - 1, false);
            }
        }
        (rows.len().saturating_sub(1).max(1), true)
    }

    /// The branches to open so that `levels` levels are shown, outermost first in document order.
    pub fn branches(&self, levels: usize) -> Vec<usize> {
        self.depths()
            .iter()
            .enumerate()
            .filter(|&(id, &depth)| (depth as usize) < levels && self.count(id) > 0)
            .map(|(id, _)| id)
            .collect()
    }

    /// How deep each value is; the document is 0. A parent always comes before its children.
    fn depths(&self) -> Vec<u16> {
        let mut depths: Vec<u16> = Vec::with_capacity(self.records.len());
        for record in &self.records {
            depths.push(match record.parent {
                NONE => 0,
                parent => depths[parent as usize] + 1,
            });
        }
        depths
    }
}

/// The text of a string literal.
fn decoded(raw: &str) -> Cow<'_, str> {
    if !raw.contains('\\') {
        return Cow::Borrowed(raw.trim_matches('"'));
    }
    match json::parse(raw).map(|p| p.root) {
        Ok(Node::Str(s)) => Cow::Owned(s.value.into_owned()),
        _ => Cow::Borrowed(raw),
    }
}

/// Whether `text` holds `needle`, which is lower case.
fn holds(text: &str, needle: &str) -> bool {
    if text.is_ascii() {
        return text
            .as_bytes()
            .windows(needle.len())
            .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()));
    }
    text.to_lowercase().contains(needle)
}

/// `text` without line breaks or other control characters, cut to `max` characters with `…`.
pub fn one_line(text: &str, max: usize) -> String {
    let mut out: String = text
        .chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if text.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

/// One key as a step of a JSONPath: `.name`, or `['na me']`.
pub fn path_segment(key: &str) -> String {
    let plain = key.chars().all(|c| c.is_alphanumeric() || c == '_')
        && key.chars().next().is_some_and(|c| !c.is_numeric());
    if plain {
        return format!(".{key}");
    }
    let mut out = String::from("['");
    for c in key.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push_str("']");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(text: &str) -> Index {
        Index::new(text, false).unwrap()
    }

    const SAMPLE: &str = r#"{"user": {"id": 7, "tags": ["a", "b"]}, "ok": true}"#;

    #[test]
    fn rows_and_counts() {
        let ix = index(SAMPLE);
        let rows: Vec<_> = ix
            .children(0)
            .map(|id| (ix.name(id), ix.summary(id, 80)))
            .collect();
        assert_eq!(
            rows,
            [
                ("user".into(), "{2 keys}".into()),
                ("ok".into(), "true".to_owned())
            ]
        );
        let tags = ix.search("TAGS")[0];
        assert_eq!(ix.summary(tags, 80), "[2 items]");
        assert_eq!(ix.ancestors(tags).len(), 2);
        assert_eq!(index("[1]").summary(0, 80), "[1 item]");
        assert_eq!(index("{}").children(0).count(), 0);
        assert_eq!(index("\"abcdef\"").summary(0, 4), "\"abc…");
    }

    #[test]
    fn paths() {
        let ix = index(
            r#"{"user": {"tags": ["a", "b"]}, "content-type": 1, "it's \\": 2, "1a": 3, "": 4, "naïve": 5}"#,
        );
        let path = |q: &str| ix.path(ix.search(q)[0]);
        assert_eq!(ix.path(0), "$");
        assert_eq!(path("b"), "$.user.tags[1]");
        assert_eq!(path("content"), "$['content-type']");
        assert_eq!(path("it's"), r"$['it\'s \\']");
        assert_eq!(path("1a"), "$['1a']");
        assert_eq!(path("na"), "$.naïve");
        assert_eq!(path_segment(""), "['']");
        assert_eq!(path_segment("a\nb"), r"['a\nb']");
    }

    #[test]
    fn copying() {
        let ix = index(r#"{"s": "a\n\u00e9", "n": 1.50, "t": ["a","b"]}"#);
        let ids: Vec<_> = ix.children(0).collect();
        assert_eq!(ix.copy_text(ids[0], Indent::Two), "a\né");
        assert_eq!(ix.copy_text(ids[1], Indent::Two), "1.50");
        assert_eq!(ix.copy_text(ids[2], Indent::Two), "[\n  \"a\",\n  \"b\"\n]");
    }

    #[test]
    fn sorted() {
        let ix = Index::new(r#"{"b": 1, "a": {"d": 1.0, "c": 2}}"#, true).unwrap();
        let names: Vec<_> = (0..ix.len()).map(|id| ix.name(id)).collect();
        assert_eq!(names, ["$", "a", "c", "d", "b"]);
        assert_eq!(ix.raw(3), "1.0");
    }

    #[test]
    fn searching() {
        let ix = index(r#"{"Name": "Ana", "x": ["name tag", 12, null, "\u0041NA", "ÉTÉ"]}"#);
        let raw = |q: &str| {
            ix.search(q)
                .iter()
                .map(|&id| ix.raw(id))
                .collect::<Vec<_>>()
        };
        assert_eq!(raw("name"), ["\"Ana\"", "\"name tag\""]);
        assert_eq!(raw("ana"), ["\"Ana\"", r#""\u0041NA""#]);
        assert_eq!(raw("été"), ["\"ÉTÉ\""]);
        assert_eq!(raw("NULL"), ["null"]);
        assert_eq!(raw("12"), ["12"]);
        assert!(raw("zzz").is_empty() && raw("").is_empty());
    }

    #[test]
    fn expand_all_stops_at_whole_levels() {
        let ix = index(SAMPLE);
        assert_eq!(ix.levels(MAX_ROWS), (3, true));
        assert_eq!(ix.branches(3).len(), 3);
        assert_eq!(ix.levels(4), (2, false));
        // The first level is shown whatever its size.
        assert_eq!(ix.levels(1), (1, false));
        let wide = format!("[{}]", vec!["[1,2,3]"; 40_000].join(","));
        let ix = index(&wide);
        assert_eq!(ix.levels(MAX_ROWS), (1, false));
        assert_eq!(ix.branches(1), [0]);
    }

    #[test]
    fn every_fixture_that_parses() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/json");
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let Ok(text) = String::from_utf8(std::fs::read(&path).unwrap()) else {
                continue;
            };
            let Ok(parsed) = json::parse(&text) else {
                assert!(Index::new(&text, false).is_err());
                continue;
            };
            let ix = index(&text);
            fn check(ix: &Index, id: usize, node: &Node<'_>) {
                let kids: Vec<usize> = ix.children(id).collect();
                assert_eq!(json::parse(ix.raw(id)).unwrap().root, *node);
                match node {
                    Node::Object(members) => {
                        assert_eq!(kids.len(), members.len());
                        for (&kid, (key, value)) in kids.iter().zip(members) {
                            assert_eq!(ix.key(kid).unwrap(), key.value);
                            check(ix, kid, value);
                        }
                    }
                    Node::Array(items) => {
                        assert_eq!(kids.len(), items.len());
                        for (&kid, item) in kids.iter().zip(items) {
                            check(ix, kid, item);
                        }
                    }
                    _ => assert!(kids.is_empty()),
                }
            }
            check(&ix, 0, &parsed.root);
            seen += 1;
        }
        assert!(seen > 90, "{seen}");
    }
}
