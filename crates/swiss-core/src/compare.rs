//! Text compare: line keys for the ignore options, and putting the Changed side's text onto the
//! lines that count as the same.

use std::borrow::Cow;

/// Which differences between lines are ignored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ignore {
    /// Spaces and tabs anywhere in a line.
    pub whitespace: bool,
    /// Letter case.
    pub case: bool,
}

impl Ignore {
    pub fn any(self) -> bool {
        self.whitespace || self.case
    }
}

/// The lines of `text`, each with its line break.
pub fn lines(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

fn split_break(line: &str) -> (&str, &str) {
    match line.strip_suffix('\n') {
        Some(body) => (body, &line[body.len()..]),
        None => (line, ""),
    }
}

/// The key a line is compared by.
pub fn key(line: &str, ignore: Ignore) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(line);
    if ignore.whitespace && line.contains([' ', '\t']) {
        out = Cow::Owned(line.chars().filter(|c| *c != ' ' && *c != '\t').collect());
    }
    if ignore.case && out.chars().any(char::is_uppercase) {
        out = Cow::Owned(out.to_lowercase());
    }
    out
}

/// `text` with each line replaced by its key. Line breaks stay, so line `n` of the result is
/// the key of line `n` of `text`.
pub fn normalise(text: &str, ignore: Ignore) -> String {
    let mut out = String::with_capacity(text.len());
    for line in lines(text) {
        let (body, end) = split_break(line);
        out.push_str(&key(body, ignore));
        out.push_str(end);
    }
    out
}

/// `old` with each line `o` of `pairs` (0-based `(o, n)`) showing line `n` of `new` instead,
/// keeping `old`'s line break.
pub fn substitute(old: &str, new: &str, pairs: impl IntoIterator<Item = (usize, usize)>) -> String {
    let mut shown: Vec<&str> = lines(old).into_iter().map(|l| split_break(l).0).collect();
    let breaks: Vec<&str> = lines(old).into_iter().map(|l| split_break(l).1).collect();
    let new_lines = lines(new);
    for (o, n) in pairs {
        if let (Some(slot), Some(line)) = (shown.get_mut(o), new_lines.get(n)) {
            *slot = split_break(line).0;
        }
    }
    let mut out = String::with_capacity(old.len());
    for (body, end) in shown.iter().zip(breaks) {
        out.push_str(body);
        out.push_str(end);
    }
    out
}

/// "4 changed · 1 added", or "No differences".
pub fn summary(changed: usize, added: usize, removed: usize) -> String {
    let parts: Vec<String> = [(changed, "changed"), (added, "added"), (removed, "removed")]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}"))
        .collect();
    if parts.is_empty() {
        "No differences".to_owned()
    } else {
        parts.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Ignore = Ignore {
        whitespace: true,
        case: true,
    };

    #[test]
    fn keys() {
        let ws = Ignore {
            whitespace: true,
            case: false,
        };
        assert_eq!(key("a = 1", ws), key("a  =  1  ", ws));
        assert_eq!(key("\tx", ws), "x");
        let case = Ignore {
            whitespace: false,
            case: true,
        };
        assert_eq!(key("Region", case), key("region", case));
        assert_ne!(
            key("Region", Ignore::default()),
            key("region", Ignore::default())
        );
        assert_eq!(key("A b", BOTH), "ab");
    }

    #[test]
    fn normalising_keeps_lines() {
        let text = "A = 1\r\n  B\nc";
        let keyed = normalise(text, BOTH);
        assert_eq!(keyed, "a=1\r\nb\nc");
        assert_eq!(lines(&keyed).len(), lines(text).len());
    }

    #[test]
    fn substituting_keeps_line_breaks() {
        let old = "Region\nkeep\nlast";
        let new = "region\nkeep\nlast\n";
        assert_eq!(substitute(old, new, [(0, 0), (2, 2)]), "region\nkeep\nlast");
    }

    #[test]
    fn summaries() {
        assert_eq!(summary(4, 1, 0), "4 changed · 1 added");
        assert_eq!(summary(1, 0, 0), "1 changed");
        assert_eq!(summary(0, 0, 2), "2 removed");
        assert_eq!(summary(0, 0, 0), "No differences");
    }
}
