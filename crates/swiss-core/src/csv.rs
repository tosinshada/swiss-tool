//! CSV and JSON, in both directions. The reader follows RFC 4180 and gives an error with a
//! position for a quote that is never closed.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::json::{self, Error, Node};
use crate::yaml::json_string;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Separator {
    #[default]
    Comma,
    Semicolon,
    Tab,
    Pipe,
}

impl Separator {
    pub const ALL: [Separator; 4] = [
        Separator::Comma,
        Separator::Semicolon,
        Separator::Tab,
        Separator::Pipe,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Separator::Comma => "Comma",
            Separator::Semicolon => "Semicolon",
            Separator::Tab => "Tab",
            Separator::Pipe => "Pipe",
        }
    }

    pub fn char(self) -> char {
        match self {
            Separator::Comma => ',',
            Separator::Semicolon => ';',
            Separator::Tab => '\t',
            Separator::Pipe => '|',
        }
    }
}

/// One field, as a range of the text it was read from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Inside the quotes, when it has them.
    pub range: Range<usize>,
    pub quoted: bool,
}

impl Field {
    pub fn text(&self, source: &str) -> String {
        let raw = &source[self.range.clone()];
        if self.quoted {
            raw.replace("\"\"", "\"")
        } else {
            raw.to_owned()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Where it starts, counted from 1.
    pub line: usize,
    pub fields: Vec<Field>,
}

/// Every record of `text`, without blank lines.
pub fn parse(text: &str, separator: Separator) -> Result<Vec<Record>, Error> {
    let (records, error) = read(text, separator, usize::MAX);
    error.map_or(Ok(records), Err)
}

/// The records before the first error, for looking at the start of a text.
pub(crate) fn readable(text: &str, separator: Separator) -> Vec<Record> {
    read(text, separator, usize::MAX).0
}

/// Up to `limit` records, and the error that stopped the reading, if any.
fn read(text: &str, separator: Separator, limit: usize) -> (Vec<Record>, Option<Error>) {
    let b = text.as_bytes();
    let separator = separator.char() as u8;
    let mut records = Vec::new();
    let mut i = if text.starts_with('\u{FEFF}') { 3 } else { 0 };
    let mut line = 1;
    // The end of a line break at `i`, if there is one.
    let line_break = |i: usize| match b.get(i) {
        Some(b'\r') if b.get(i + 1) == Some(&b'\n') => Some(i + 2),
        Some(b'\r' | b'\n') => Some(i + 1),
        _ => None,
    };
    while i < b.len() && records.len() < limit {
        if let Some(next) = line_break(i) {
            i = next;
            line += 1;
            continue;
        }
        let mut record = Record {
            line,
            fields: Vec::new(),
        };
        loop {
            if b.get(i) == Some(&b'"') {
                let open = i;
                i += 1;
                loop {
                    match b.get(i) {
                        None => {
                            return (
                                records,
                                Some(error(
                                    text,
                                    open,
                                    "the quote that opens here is never closed.",
                                )),
                            );
                        }
                        Some(b'"') if b.get(i + 1) == Some(&b'"') => i += 2,
                        Some(b'"') => break,
                        Some(_) => match line_break(i) {
                            Some(next) => {
                                i = next;
                                line += 1;
                            }
                            None => i += 1,
                        },
                    }
                }
                record.fields.push(Field {
                    range: open + 1..i,
                    quoted: true,
                });
                i += 1;
                if i < b.len() && b[i] != separator && line_break(i).is_none() {
                    return (
                        records,
                        Some(error(
                            text,
                            i,
                            "there is text after a closing quote. Double a quote that belongs to the text (\"\").",
                        )),
                    );
                }
            } else {
                let start = i;
                while i < b.len() && b[i] != separator && !matches!(b[i], b'\r' | b'\n') {
                    i += 1;
                }
                record.fields.push(Field {
                    range: start..i,
                    quoted: false,
                });
            }
            if b.get(i) != Some(&separator) {
                break;
            }
            i += 1;
        }
        if let Some(next) = line_break(i) {
            i = next;
            line += 1;
        }
        records.push(record);
    }
    (records, None)
}

fn error(text: &str, offset: usize, message: &str) -> Error {
    let (line, column) = json::line_column(text, offset);
    Error {
        offset,
        line,
        column,
        message: message.into(),
    }
}

/// How well a separator splits the first rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub separator: Separator,
    /// The number of fields most rows have; 1 when no separator splits them.
    pub columns: usize,
    /// How many of the rows read have that many.
    pub even: usize,
    pub rows: usize,
}

/// The separator that gives the most of the first 20 rows the same number of fields, above one.
/// Comma when none does.
pub fn detect(text: &str) -> Fit {
    let mut best = Fit {
        separator: Separator::Comma,
        columns: 1,
        even: 0,
        rows: 0,
    };
    for separator in Separator::ALL {
        let (records, _) = read(text, separator, 20);
        let mut counts: HashMap<usize, usize> = HashMap::new();
        for record in &records {
            *counts.entry(record.fields.len()).or_default() += 1;
        }
        let top = counts
            .into_iter()
            .filter(|&(columns, _)| columns > 1)
            .max_by_key(|&(columns, rows)| (rows, columns));
        if let Some((columns, even)) = top
            && even > best.even
        {
            best = Fit {
                separator,
                columns,
                even,
                rows: records.len(),
            };
        }
    }
    best
}

/// Rows of cells for the table view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub names: Vec<String>,
    /// Every cell's text, one after another.
    data: String,
    /// Where each cell ends in `data`.
    ends: Vec<usize>,
    /// Each row's first cell, and its place in the text output.
    rows: Vec<(usize, Range<usize>)>,
}

impl Rows {
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The text of a cell; `None` where a row is shorter than the others.
    pub fn cell(&self, row: usize, column: usize) -> Option<&str> {
        let at = self.rows.get(row)?.0 + column;
        let end = self.rows.get(row + 1).map_or(self.ends.len(), |r| r.0);
        if at >= end {
            return None;
        }
        let start = if at == 0 { 0 } else { self.ends[at - 1] };
        Some(&self.data[start..self.ends[at]])
    }

    /// The row as it is written in the text output.
    pub fn output<'a>(&self, row: usize, output: &'a str) -> &'a str {
        self.rows
            .get(row)
            .and_then(|r| output.get(r.1.clone()))
            .unwrap_or_default()
    }

    fn begin(&mut self) {
        self.rows.push((self.ends.len(), 0..0));
    }

    fn push(&mut self, cell: &str) {
        self.data.push_str(cell);
        self.ends.push(self.data.len());
    }

    fn written(&mut self, range: Range<usize>) {
        if let Some(row) = self.rows.last_mut() {
            row.1 = range;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Converted {
    pub text: String,
    pub rows: Rows,
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToJson {
    pub separator: Separator,
    pub header: bool,
    /// Write unquoted numbers, `true` and `false` as such.
    pub types: bool,
}

impl Default for ToJson {
    fn default() -> ToJson {
        ToJson {
            separator: Separator::Comma,
            header: true,
            types: true,
        }
    }
}

/// A field that JSON can hold as it is written: a number, `true` or `false`.
fn is_literal(text: &str) -> bool {
    match text.as_bytes() {
        b"true" | b"false" => true,
        [first, .., last] | [first @ last] => {
            (first.is_ascii_digit() || *first == b'-')
                && last.is_ascii_digit()
                && json::is_valid(text)
        }
        [] => false,
    }
}

pub fn to_json(text: &str, options: ToJson) -> Result<Converted, Error> {
    let mut records = parse(text, options.separator)?.into_iter();
    let mut out = Converted::default();
    let mut taken: HashSet<String> = HashSet::new();
    let mut names: Vec<String> = Vec::new();
    let mut renamed = 0;
    if options.header
        && let Some(header) = records.next()
    {
        let given: Vec<String> = header.fields.iter().map(|f| f.text(text)).collect();
        // A new name must not be one that a later column has.
        let all: HashSet<&str> = given.iter().map(String::as_str).collect();
        for (i, name) in given.iter().enumerate() {
            let wanted = if name.is_empty() {
                format!("column {}", i + 1)
            } else {
                name.clone()
            };
            let free = |n: &str| !taken.contains(n) && (n == name || !all.contains(n));
            let unique = unique(&wanted, free);
            renamed += usize::from(unique != *name);
            taken.insert(unique.clone());
            names.push(unique);
        }
    }
    let width = names.len();
    let mut uneven = 0;
    let mut first_uneven = 0;
    out.text.push('[');
    for record in records {
        if options.header && record.fields.len() != width {
            uneven += 1;
            if first_uneven == 0 {
                first_uneven = record.line;
            }
        }
        while names.len() < record.fields.len() {
            let name = unique(&format!("column {}", names.len() + 1), |n| {
                !taken.contains(n)
            });
            taken.insert(name.clone());
            names.push(name);
        }
        if !out.rows.is_empty() {
            out.text.push(',');
        }
        out.text.push_str("\n  ");
        let start = out.text.len();
        out.text.push(if options.header { '{' } else { '[' });
        out.rows.begin();
        for (i, field) in record.fields.iter().enumerate() {
            out.text.push_str(if i > 0 { ",\n    " } else { "\n    " });
            if options.header {
                json_string(&mut out.text, &names[i]);
                out.text.push_str(": ");
            }
            let value = field.text(text);
            if options.types && !field.quoted && is_literal(&value) {
                out.text.push_str(&value);
            } else {
                json_string(&mut out.text, &value);
            }
            out.rows.push(&value);
        }
        out.text
            .push_str(if options.header { "\n  }" } else { "\n  ]" });
        let end = out.text.len();
        out.rows.written(start..end);
    }
    out.text
        .push_str(if out.rows.is_empty() { "]" } else { "\n]" });
    if renamed > 0 {
        out.notes.push(match renamed {
            1 => "1 column had an empty or repeated name and was given a new one.".into(),
            n => format!("{n} columns had an empty or repeated name and were given new ones."),
        });
    }
    if uneven > 0 {
        out.notes.push(match uneven {
            1 => format!(
                "1 row has a different number of fields from the header, first on line {first_uneven}."
            ),
            n => format!(
                "{n} rows have a different number of fields from the header, first on line {first_uneven}."
            ),
        });
    }
    out.rows.names = names;
    Ok(out)
}

/// `wanted`, or `wanted_2`, `wanted_3`… until `free` accepts it.
fn unique(wanted: &str, free: impl Fn(&str) -> bool) -> String {
    if free(wanted) {
        return wanted.to_owned();
    }
    (2..)
        .map(|n| format!("{wanted}_{n}"))
        .find(|name| free(name))
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FromJson {
    pub separator: Separator,
    pub header: bool,
    /// Quote every field, not only those that need it.
    pub always_quote: bool,
    pub crlf: bool,
}

impl Default for FromJson {
    fn default() -> FromJson {
        FromJson {
            separator: Separator::Comma,
            header: true,
            always_quote: false,
            crlf: true,
        }
    }
}

impl FromJson {
    fn write_line<'c>(&self, out: &mut String, cells: impl Iterator<Item = &'c str>) {
        let separator = self.separator.char();
        let start = out.len();
        for (i, cell) in cells.enumerate() {
            if i > 0 {
                out.push(separator);
            }
            if self.always_quote || cell.contains([separator, '"', '\n', '\r']) {
                out.push('"');
                out.push_str(&cell.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(cell);
            }
        }
        if out.len() == start {
            // A line with nothing on it would be read back as a blank line.
            out.push_str("\"\"");
        }
        out.push_str(if self.crlf { "\r\n" } else { "\n" });
    }
}

/// The column for plain values.
const VALUE: &str = "value";

pub fn from_json(text: &str, options: FromJson) -> Result<Converted, Error> {
    let parsed = json::parse(text)?;
    let single;
    let items: &[Node<'_>] = match &parsed.root {
        Node::Array(items) => items,
        Node::Object(_) => {
            single = [parsed.root.clone()];
            &single
        }
        _ => {
            let blank = |c: char| c.is_whitespace() || c == '\u{FEFF}';
            let start = text.len() - text.trim_start_matches(blank).len();
            return Err(error(text, start, "CSV needs an array or an object."));
        }
    };
    let mut out = Converted::default();
    let mut nested = 0;
    let mut cell = |node: &Node<'_>| match node {
        Node::Str(s) => s.value.clone().into_owned(),
        Node::Null => String::new(),
        Node::Object(_) | Node::Array(_) => {
            nested += 1;
            json::minify(node)
        }
        plain => json::minify(plain),
    };
    let arrays = !items.is_empty() && items.iter().all(|i| matches!(i, Node::Array(_)));
    if arrays {
        for item in items {
            let Node::Array(values) = item else { continue };
            let cells: Vec<String> = values.iter().map(&mut cell).collect();
            write_row(&mut out, &options, &cells);
            while out.rows.names.len() < cells.len() {
                let name = format!("column {}", out.rows.names.len() + 1);
                out.rows.names.push(name);
            }
        }
    } else {
        let mut at: HashMap<&str, usize> = HashMap::new();
        let mut names: Vec<String> = Vec::new();
        let mut column = |name| {
            *at.entry(name).or_insert_with(|| {
                names.push(str::to_owned(name));
                names.len() - 1
            })
        };
        // Each row's cells with their columns, before the number of columns is known.
        let mut rows: Vec<Vec<(usize, String)>> = Vec::with_capacity(items.len());
        for item in items {
            rows.push(match item {
                Node::Object(members) => members
                    .iter()
                    .map(|(key, value)| (column(key.value.as_ref()), cell(value)))
                    .collect(),
                plain => vec![(column(VALUE), cell(plain))],
            });
        }
        if options.header && !names.is_empty() {
            options.write_line(&mut out.text, names.iter().map(String::as_str));
        }
        for row in rows {
            let mut cells = vec![String::new(); names.len()];
            for (i, text) in row {
                cells[i] = text;
            }
            write_row(&mut out, &options, &cells);
        }
        out.rows.names = names;
    }
    match nested {
        0 => {}
        1 => out.notes.push("1 nested value was written as JSON.".into()),
        n => out
            .notes
            .push(format!("{n} nested values were written as JSON.")),
    }
    for d in &parsed.duplicates {
        out.notes.push(format!(
            "The key \"{}\" is in one object more than once (again on line {}). The last one is used.",
            crate::json_tree::one_line(&d.key, 60),
            d.line
        ));
    }
    Ok(out)
}

fn write_row(out: &mut Converted, options: &FromJson, cells: &[String]) {
    let start = out.text.len();
    options.write_line(&mut out.text, cells.iter().map(String::as_str));
    let end = out.text.trim_end_matches(['\r', '\n']).len();
    out.rows.begin();
    for cell in cells {
        out.rows.push(cell);
    }
    out.rows.written(start..end);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(text: &str) -> Vec<Vec<String>> {
        parse(text, Separator::Comma)
            .unwrap()
            .iter()
            .map(|r| r.fields.iter().map(|f| f.text(text)).collect())
            .collect()
    }

    fn csv(text: &str) -> Converted {
        to_json(text, ToJson::default()).unwrap()
    }

    fn compact(c: &Converted) -> String {
        json::minify(&json::parse(&c.text).unwrap().root)
    }

    fn lines(json: &str, options: FromJson) -> Vec<String> {
        let out = from_json(json, options).unwrap().text;
        assert_eq!(out.matches("\r\n").count(), out.matches('\n').count());
        out.lines().map(str::to_owned).collect()
    }

    #[test]
    fn rfc_4180() {
        assert_eq!(fields("aaa,bbb,ccc\r\nzzz,yyy,xxx\r\n").len(), 2);
        assert_eq!(fields("aaa,bbb,ccc\r\nzzz,yyy,xxx").len(), 2);
        assert_eq!(
            fields("\"aaa\",\"b\r\nbb\",\"ccc\"\r\nzzz,yyy,xxx"),
            [["aaa", "b\r\nbb", "ccc"], ["zzz", "yyy", "xxx"]]
        );
        assert_eq!(
            fields("\"aaa\",\"b\"\"bb\",\"ccc\""),
            [["aaa", "b\"bb", "ccc"]]
        );
        assert_eq!(
            fields("1,\"Smith, \"\"Jo\"\"\",x"),
            [["1", "Smith, \"Jo\"", "x"]]
        );
    }

    #[test]
    fn line_endings_blank_lines_and_byte_order_mark() {
        for eol in ["\n", "\r\n", "\r"] {
            let text = format!("\u{FEFF}a, b {eol}{eol}c,{eol}");
            assert_eq!(fields(&text), [["a", " b "], ["c", ""]], "{eol:?}");
            let records = parse(&text, Separator::Comma).unwrap();
            assert_eq!(records[1].line, 3);
        }
        assert!(fields("").is_empty());
        assert_eq!(fields("\"\"\n"), [[""]]);
    }

    #[test]
    fn errors_point_to_the_quote() {
        let e = parse("a,b\n1,2\n\"abc,4\n5,6", Separator::Comma).unwrap_err();
        assert_eq!((e.line, e.column), (3, 1));
        assert!(e.message.contains("never closed"));
        let e = parse("a,b\n\"x\"y,2", Separator::Comma).unwrap_err();
        assert_eq!((e.line, e.column), (2, 4));
        assert!(e.message.contains("after a closing quote"));
    }

    #[test]
    fn finds_the_separator() {
        assert_eq!(detect("id;price\n1;2,50").separator, Separator::Semicolon);
        assert_eq!(detect("a\tb\n1,5\t2").separator, Separator::Tab);
        assert_eq!(detect("a|b|c\n1|2|3").separator, Separator::Pipe);
        assert_eq!(detect("a,b;c\n1,2;3").separator, Separator::Comma);
        let one = detect("name\nAna");
        assert_eq!((one.separator, one.columns), (Separator::Comma, 1));
        assert_eq!(detect("\"a;b\",c\n\"d\",e").separator, Separator::Comma);
    }

    #[test]
    fn types() {
        let out = csv("id,zip,ok\n7,02134,true");
        assert_eq!(
            out.text,
            "[\n  {\n    \"id\": 7,\n    \"zip\": \"02134\",\n    \"ok\": true\n  }\n]"
        );
        assert!(out.notes.is_empty());
        assert_eq!(
            compact(&csv(
                "a,b,c,d,e,f,g\n12345678901234567890,\"7\",,-1.50e3,1., 1,null"
            )),
            r#"[{"a":12345678901234567890,"b":"7","c":"","d":-1.50e3,"e":"1.","f":" 1","g":"null"}]"#
        );
        let off = ToJson {
            types: false,
            ..ToJson::default()
        };
        assert_eq!(compact(&to_json("a\n1", off).unwrap()), r#"[{"a":"1"}]"#);
        assert_eq!(csv("a,b").text, "[]");
    }

    #[test]
    fn no_header() {
        let options = ToJson {
            header: false,
            ..ToJson::default()
        };
        let out = to_json("a,b\nc", options).unwrap();
        assert_eq!(compact(&out), r#"[["a","b"],["c"]]"#);
        assert_eq!(out.rows.names, ["column 1", "column 2"]);
        assert!(out.notes.is_empty());
    }

    #[test]
    fn header_names() {
        let out = csv("name,,name,name_2\n1,2,3,4");
        assert_eq!(out.rows.names, ["name", "column 2", "name_3", "name_2"]);
        assert_eq!(out.notes.len(), 1);
        assert_eq!(csv("a,a\n1,2").rows.names, ["a", "a_2"]);
    }

    #[test]
    fn uneven_rows() {
        let out = csv("a,b,c\n1,2,3\n\n4,5\n1,2,3,4");
        assert_eq!(
            compact(&out),
            r#"[{"a":1,"b":2,"c":3},{"a":4,"b":5},{"a":1,"b":2,"c":3,"column 4":4}]"#
        );
        assert_eq!(
            out.notes,
            ["2 rows have a different number of fields from the header, first on line 4."]
        );
        assert_eq!(out.rows.cell(1, 1), Some("5"));
        assert_eq!(out.rows.cell(1, 2), None);
        assert_eq!(out.rows.cell(2, 3), Some("4"));
        assert_eq!(out.rows.cell(3, 0), None);
        assert_eq!(
            out.rows.output(1, &out.text),
            "{\n    \"a\": 4,\n    \"b\": 5\n  }"
        );
    }

    #[test]
    fn json_to_csv() {
        let d = FromJson::default();
        assert_eq!(
            lines(r#"[{"a":1},{"b":"x,y","a":2}]"#, d),
            ["a,b", "1,", "2,\"x,y\""]
        );
        let always = FromJson {
            always_quote: true,
            ..d
        };
        assert_eq!(lines(r#"[{"a":1}]"#, always), ["\"a\"", "\"1\""]);
        let out = from_json(r#"[{"tags":["x","y"]}]"#, d).unwrap();
        assert_eq!(out.text, "tags\r\n\"[\"\"x\"\",\"\"y\"\"]\"\r\n");
        assert_eq!(out.notes, ["1 nested value was written as JSON."]);
        assert_eq!(out.rows.cell(0, 0), Some(r#"["x","y"]"#));
        assert_eq!(out.rows.output(0, &out.text), "\"[\"\"x\"\",\"\"y\"\"]\"");
        assert_eq!(lines(r#"{"a":1.50,"b":null}"#, d), ["a,b", "1.50,"]);
        assert_eq!(lines(r#"[1,"two",true]"#, d), ["value", "1", "two", "true"]);
        assert_eq!(lines("[[1,2],[3]]", d), ["1,2", "3"]);
        assert_eq!(lines(r#"[{"a":null},{}]"#, d), ["a", "\"\"", "\"\""]);
        let semicolon = FromJson {
            separator: Separator::Semicolon,
            header: false,
            crlf: false,
            ..d
        };
        assert_eq!(
            from_json(r#"[{"a":"x;y","b":"1,2"}]"#, semicolon)
                .unwrap()
                .text,
            "\"x;y\";1,2\n"
        );
        assert_eq!(from_json("[]", d).unwrap().text, "");
    }

    #[test]
    fn mixed_items_lose_nothing() {
        assert_eq!(
            lines(r#"[{"a":1},[2],3]"#, FromJson::default()),
            ["a,value", "1,", ",[2]", ",3"]
        );
    }

    #[test]
    fn not_rows_and_repeated_keys() {
        let e = from_json("\n 42", FromJson::default()).unwrap_err();
        assert_eq!((e.line, e.column), (2, 2));
        assert_eq!(e.message, "CSV needs an array or an object.");
        assert!(from_json("[1,]", FromJson::default()).is_err());
        let out = from_json(r#"{"a":1,"a":2}"#, FromJson::default()).unwrap();
        assert_eq!(out.text, "a\r\n2\r\n");
        assert_eq!(out.notes.len(), 1);
    }

    #[test]
    fn flat_rows_round_trip() {
        let rows =
            r#"[{"id":1,"s":"a \"q\", b","m":"two\r\nlines"},{"id":-2.50,"s":"007","m":"é|;"}]"#;
        for separator in Separator::ALL {
            for always_quote in [false, true] {
                let to = FromJson {
                    separator,
                    always_quote,
                    ..FromJson::default()
                };
                let text = from_json(rows, to).unwrap().text;
                assert_eq!(detect(&text).separator, separator);
                let from = ToJson {
                    separator,
                    ..ToJson::default()
                };
                let back = compact(&to_json(&text, from).unwrap());
                if always_quote {
                    assert_eq!(
                        back.replace("\"1\"", "1").replace("\"-2.50\"", "-2.50"),
                        rows
                    );
                } else {
                    assert_eq!(back, rows);
                }
            }
        }
    }
}
