//! Regex tester: Rust regex syntax with errors in plain words, and every match with its groups.

use ::regex::{Regex, RegexBuilder};
use regex_syntax::ast::{self, parse::ParserBuilder};
use regex_syntax::hir::translate::TranslatorBuilder;

/// Matches listed in full; the rest are counted and highlighted.
pub const LISTED: usize = 1000;
/// Matches highlighted at most.
pub const HIGHLIGHTED: usize = 100_000;
/// The largest compiled program.
const SIZE_LIMIT: usize = 10 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub ignore_case: bool,
    pub multi_line: bool,
    pub dot_all: bool,
    pub verbose: bool,
}

/// What is wrong with a pattern, and where (characters from 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternError {
    pub message: String,
    /// The character the problem starts at, when there is one.
    pub at: Option<usize>,
}

pub const LOOK_AROUND: &str = "Look-around such as (?= and (?<= is not supported in Rust regex syntax, unlike JavaScript and .NET: Rust regex guarantees matching in linear time.";
pub const BACKREFERENCE: &str = "Backreferences such as \\1 are not supported in Rust regex syntax, unlike JavaScript and .NET: Rust regex guarantees matching in linear time.";
pub const TOO_LARGE: &str = "This pattern is too large to compile. Make it shorter or simpler.";

fn character(pattern: &str, offset: usize) -> usize {
    pattern[..offset.min(pattern.len())].chars().count() + 1
}

fn sentence(kind: impl std::fmt::Display) -> String {
    let text = kind.to_string();
    let mut chars = text.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// Checks and builds `pattern` with `flags`.
pub fn compile(pattern: &str, flags: Flags) -> Result<Regex, PatternError> {
    let parsed = ParserBuilder::new()
        .ignore_whitespace(flags.verbose)
        .build()
        .parse(pattern);
    let tree = match parsed {
        Ok(tree) => tree,
        Err(e) => {
            let at = character(pattern, e.span().start.offset);
            let message = match e.kind() {
                ast::ErrorKind::UnsupportedLookAround => LOOK_AROUND.to_owned(),
                ast::ErrorKind::UnsupportedBackreference => BACKREFERENCE.to_owned(),
                ast::ErrorKind::GroupUnclosed => {
                    format!("The group opened at character {at} is not closed.")
                }
                ast::ErrorKind::GroupUnopened => {
                    format!("The `)` at character {at} has no `(` to close.")
                }
                kind => format!("{} at character {at}.", sentence(kind)),
            };
            return Err(PatternError {
                message,
                at: Some(at),
            });
        }
    };
    if let Err(e) = TranslatorBuilder::new()
        .case_insensitive(flags.ignore_case)
        .multi_line(flags.multi_line)
        .dot_matches_new_line(flags.dot_all)
        .build()
        .translate(pattern, &tree)
    {
        let at = character(pattern, e.span().start.offset);
        return Err(PatternError {
            message: format!("{} at character {at}.", sentence(e.kind())),
            at: Some(at),
        });
    }
    RegexBuilder::new(pattern)
        .case_insensitive(flags.ignore_case)
        .multi_line(flags.multi_line)
        .dot_matches_new_line(flags.dot_all)
        .ignore_whitespace(flags.verbose)
        .size_limit(SIZE_LIMIT)
        .build()
        .map_err(|e| PatternError {
            message: match e {
                ::regex::Error::CompiledTooBig(_) => TOO_LARGE.to_owned(),
                other => sentence(other),
            },
            at: None,
        })
}

/// A capture group of one match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub number: usize,
    pub name: Option<String>,
    /// Its text, or `None` when it did not take part.
    pub text: Option<String>,
}

/// One listed match. Positions are in characters from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub column: usize,
    pub text: String,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Every match.
    pub total: usize,
    /// The first [`LISTED`].
    pub listed: Vec<Match>,
    /// Byte ranges of the first [`HIGHLIGHTED`].
    pub ranges: Vec<(usize, usize)>,
}

/// Every match of `re` in `text`.
pub fn find_all(re: &Regex, text: &str) -> Found {
    let names: Vec<Option<String>> = re.capture_names().map(|n| n.map(str::to_owned)).collect();
    let mut found = Found::default();
    // Line and column of byte `pos`, walking forward from the last match.
    let (mut at, mut line, mut column) = (0usize, 1usize, 1usize);
    let mut place = |pos: usize| {
        for c in text[at..pos].chars() {
            if c == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        at = pos;
        (line, column)
    };
    for caps in re.captures_iter(text) {
        let whole = caps.get(0).expect("group 0 always matches");
        found.total += 1;
        if found.ranges.len() < HIGHLIGHTED {
            found.ranges.push((whole.start(), whole.end()));
        }
        if found.listed.len() < LISTED {
            let (line, column) = place(whole.start());
            let groups = (1..caps.len())
                .map(|i| Group {
                    number: i,
                    name: names.get(i).cloned().flatten(),
                    text: caps.get(i).map(|m| m.as_str().to_owned()),
                })
                .collect();
            found.listed.push(Match {
                start: whole.start(),
                end: whole.end(),
                line,
                column,
                text: whole.as_str().to_owned(),
                groups,
            });
        }
    }
    found
}

/// "3 matches", "1 match", "No matches".
pub fn count_text(n: usize) -> String {
    match n {
        0 => "No matches".to_owned(),
        1 => "1 match".to_owned(),
        n => format!("{} matches", thousands(n)),
    }
}

/// `5000` as "5,000".
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(pattern: &str, text: &str, flags: Flags) -> Found {
        find_all(&compile(pattern, flags).unwrap(), text)
    }

    #[test]
    fn several_matches() {
        let f = found(r"\d+", "a1 b22 c333", Flags::default());
        assert_eq!(f.total, 3);
        let texts: Vec<_> = f.listed.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, ["1", "22", "333"]);
        assert_eq!(count_text(f.total), "3 matches");
        assert_eq!(count_text(0), "No matches");
    }

    #[test]
    fn ignore_case() {
        assert_eq!(found("error", "Error and ERROR", Flags::default()).total, 0);
        let f = found(
            "error",
            "Error and ERROR",
            Flags {
                ignore_case: true,
                ..Flags::default()
            },
        );
        assert_eq!(f.total, 2);
    }

    #[test]
    fn other_flags() {
        let text = "a\nb";
        assert_eq!(found("^b", text, Flags::default()).total, 0);
        assert_eq!(
            found(
                "^b",
                text,
                Flags {
                    multi_line: true,
                    ..Flags::default()
                }
            )
            .total,
            1
        );
        assert_eq!(found("a.b", text, Flags::default()).total, 0);
        assert_eq!(
            found(
                "a.b",
                text,
                Flags {
                    dot_all: true,
                    ..Flags::default()
                }
            )
            .total,
            1
        );
        let verbose = Flags {
            verbose: true,
            ..Flags::default()
        };
        assert_eq!(found("a # the letter a\n", text, verbose).total, 1);
    }

    #[test]
    fn named_groups_and_positions() {
        let f = found(r"(?P<key>\w+)=(?P<value>\w*)", "a=1 b=", Flags::default());
        assert_eq!(f.listed.len(), 2);
        let m = &f.listed[0];
        assert_eq!((m.text.as_str(), m.line, m.column), ("a=1", 1, 1));
        assert_eq!(m.groups[0].name.as_deref(), Some("key"));
        assert_eq!(m.groups[0].text.as_deref(), Some("a"));
        assert_eq!(m.groups[1].text.as_deref(), Some("1"));
        let m = &f.listed[1];
        assert_eq!((m.text.as_str(), m.line, m.column), ("b=", 1, 5));
        assert_eq!(m.groups[1].text.as_deref(), Some(""));
    }

    #[test]
    fn lines_and_columns_count_characters() {
        let f = found("x", "éx\nab x", Flags::default());
        let at: Vec<_> = f.listed.iter().map(|m| (m.line, m.column)).collect();
        assert_eq!(at, [(1, 2), (2, 4)]);
    }

    #[test]
    fn optional_group() {
        let f = found("(a)|(b)", "b", Flags::default());
        assert_eq!(f.listed[0].groups[0].text, None);
        assert_eq!(f.listed[0].groups[1].text.as_deref(), Some("b"));
    }

    #[test]
    fn many_matches() {
        let f = found(".", &"x".repeat(5000), Flags::default());
        assert_eq!(f.total, 5000);
        assert_eq!(f.listed.len(), LISTED);
        assert_eq!(f.ranges.len(), 5000);
        assert_eq!(count_text(f.total), "5,000 matches");
    }

    #[test]
    fn empty_matches() {
        let f = found("x*", "ab", Flags::default());
        assert_eq!(f.ranges, [(0, 0), (1, 1), (2, 2)]);
    }

    #[test]
    fn errors() {
        let e = compile("(abc", Flags::default()).unwrap_err();
        assert_eq!(e.message, "The group opened at character 1 is not closed.");
        assert_eq!(e.at, Some(1));
        let e = compile("foo(?=bar)", Flags::default()).unwrap_err();
        assert_eq!(e.message, LOOK_AROUND);
        assert_eq!(e.at, Some(4));
        assert_eq!(
            compile("(?<!a)b", Flags::default()).unwrap_err().message,
            LOOK_AROUND
        );
        assert_eq!(
            compile(r"(a)\1", Flags::default()).unwrap_err().message,
            BACKREFERENCE
        );
        let e = compile(r"é\q", Flags::default()).unwrap_err();
        assert!(e.message.ends_with("at character 2."), "{}", e.message);
        assert!(
            compile(r"\p{Nope}", Flags::default())
                .unwrap_err()
                .message
                .contains("character 1")
        );
        assert_eq!(
            compile(r"\w{1000}{1000}", Flags::default())
                .unwrap_err()
                .message,
            TOO_LARGE
        );
    }
}
