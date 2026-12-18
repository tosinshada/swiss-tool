//! The comparison itself: the ignore options by diffing line keys, then the shown diff.

use rune_kit::diff::{FileDiff, LineKind, Side};
use swiss_core::compare::{self as core, Ignore};

/// A finished comparison.
#[derive(Clone, Debug)]
pub struct Compared {
    pub diff: FileDiff,
    pub changed: usize,
    pub added: usize,
    pub removed: usize,
}

impl Compared {
    pub fn summary(&self) -> String {
        core::summary(self.changed, self.added, self.removed)
    }
}

/// The 0-based line pairs `diff` keeps as unchanged, given each side's line count.
fn unchanged_pairs(diff: &FileDiff, old_len: usize, new_len: usize) -> Vec<(usize, usize)> {
    let mut pairs = Vec::new();
    let (mut o, mut n) = (0usize, 0usize);
    for hunk in &diff.hunks {
        // Lines before the hunk are unchanged, one for one.
        let first = (hunk.first(Side::Old) as usize).saturating_sub(1);
        while o < first {
            pairs.push((o, n));
            o += 1;
            n += 1;
        }
        for line in &hunk.lines {
            match line.kind {
                LineKind::Context => {
                    pairs.push((o, n));
                    o += 1;
                    n += 1;
                }
                LineKind::Removed => o += 1,
                LineKind::Added => n += 1,
            }
        }
    }
    while o < old_len && n < new_len {
        pairs.push((o, n));
        o += 1;
        n += 1;
    }
    pairs
}

/// Compares `old` with `new`. Lines that count as the same under `ignore` are shown with the
/// Changed side's text, so they diff as unchanged.
pub fn compare(old: &str, new: &str, ignore: Ignore) -> Compared {
    let shown_old = if ignore.any() {
        let keys = FileDiff::from_texts(
            "keys",
            &core::normalise(old, ignore),
            &core::normalise(new, ignore),
        );
        let pairs = unchanged_pairs(&keys, core::lines(old).len(), core::lines(new).len());
        core::substitute(old, new, pairs)
    } else {
        old.to_owned()
    };
    let diff = FileDiff::from_texts("Text compare", &shown_old, new);
    let (mut changed, mut added, mut removed) = (0, 0, 0);
    for line in diff.hunks.iter().flat_map(|h| &h.lines) {
        match (line.kind, line.pair.is_some()) {
            (LineKind::Added, true) => changed += 1,
            (LineKind::Added, false) => added += 1,
            (LineKind::Removed, false) => removed += 1,
            _ => {}
        }
    }
    Compared {
        diff,
        changed,
        added,
        removed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed_lines(c: &Compared) -> Vec<(LineKind, String)> {
        c.diff
            .hunks
            .iter()
            .flat_map(|h| &h.lines)
            .filter(|l| l.kind != LineKind::Context)
            .map(|l| (l.kind, l.text.clone()))
            .collect()
    }

    #[test]
    fn one_changed_line() {
        let old = "{\n  \"LogLevel\": {\n    \"Default\": \"Information\",\n  }\n}\n";
        let new = "{\n  \"LogLevel\": {\n    \"Default\": \"Debug\",\n  }\n}\n";
        let c = compare(old, new, Ignore::default());
        assert_eq!((c.changed, c.added, c.removed), (1, 0, 0));
        assert_eq!(c.summary(), "1 changed");
        let lines: Vec<_> = c.diff.hunks.iter().flat_map(|h| &h.lines).collect();
        let removed = lines.iter().find(|l| l.kind == LineKind::Removed).unwrap();
        let added = lines.iter().find(|l| l.kind == LineKind::Added).unwrap();
        let word = |l: &rune_kit::diff::Line| {
            l.changes
                .iter()
                .map(|r| &l.text[r.clone()])
                .collect::<String>()
        };
        assert!(
            word(removed).contains("Information"),
            "{:?}",
            removed.changes
        );
        assert!(word(added).contains("Debug"), "{:?}", added.changes);
    }

    #[test]
    fn identical() {
        assert_eq!(
            compare("a\nb\n", "a\nb\n", Ignore::default()).summary(),
            "No differences"
        );
    }

    #[test]
    fn whitespace() {
        let ws = Ignore {
            whitespace: true,
            case: false,
        };
        assert_eq!(
            compare("a = 1", "a  =  1  ", Ignore::default()).summary(),
            "1 changed"
        );
        let c = compare("a = 1", "a  =  1  ", ws);
        assert_eq!(c.summary(), "No differences");
        // The Changed text is what is shown.
        assert_eq!(c.diff.side_text_line(Side::Old, 1), Some("a  =  1  "));
    }

    #[test]
    fn case() {
        let case = Ignore {
            whitespace: false,
            case: true,
        };
        let c = compare("Region\nkeep\n", "region\nkeep\n", case);
        assert_eq!(c.summary(), "No differences");
        assert_eq!(c.diff.side_text_line(Side::Old, 1), Some("region"));
    }

    #[test]
    fn ignoring_keeps_real_changes() {
        let both = Ignore {
            whitespace: true,
            case: true,
        };
        let old = "Alpha\nbeta\n  gamma\ndelta\n";
        let new = "alpha\nBETA\ngamma\nepsilon\nzeta\n";
        let c = compare(old, new, both);
        assert_eq!(
            changed_lines(&c),
            [
                (LineKind::Removed, "delta".into()),
                (LineKind::Added, "epsilon".into()),
                (LineKind::Added, "zeta".into()),
            ]
        );
        assert_eq!(c.summary(), "1 changed · 1 added");
    }

    #[test]
    fn far_apart_changes() {
        let old: String = (0..40).map(|i| format!("line {i}\n")).collect();
        let new = old
            .replace("line 3\n", "LINE 3\n")
            .replace("line 30\n", "Line  30\n");
        let both = Ignore {
            whitespace: true,
            case: true,
        };
        assert_eq!(compare(&old, &new, both).summary(), "No differences");
        assert_eq!(
            compare(&old, &new, Ignore::default()).summary(),
            "2 changed"
        );
    }
}
