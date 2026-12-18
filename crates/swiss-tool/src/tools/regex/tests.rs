use super::*;
use crate::tests::{click, shown, tool_page, tree, typed};

fn with(pattern: &str, text: &str) -> rune::Runtime<State> {
    tool_page("regex", |s| {
        s.regex.set_pattern(pattern);
        s.regex.set_text(text);
    })
}

fn found(rt: &rune::Runtime<State>) -> Arc<Found> {
    match &rt.state.regex.outcome {
        Outcome::Found(f) => f.clone(),
        other => panic!("no matches: {other:?}"),
    }
}

#[test]
fn defaults() {
    let rt = tool_page("regex", |_| {});
    assert_eq!(rt.state.regex.flags, Flags::default());
    assert!(tree(&rt).contains("Type a pattern and some text to test it"));
    assert!(tree(&rt).contains("Rust regex syntax"));
}

#[test]
fn several_matches_as_you_type() {
    let mut rt = tool_page("regex", |s| s.regex.set_text("a1 b22 c333"));
    click(&mut rt, "regex-pattern");
    typed(&mut rt, r"\d+");
    rt.frame(0.1);
    assert_eq!(found(&rt).ranges, [(1, 2), (4, 6), (8, 11)]);
    assert!(tree(&rt).contains("3 matches"));
    assert_eq!(shown(&rt, "regex-match-2-text"), "333");
}

#[test]
fn ignore_case_flag() {
    let mut rt = with("error", "Error and ERROR");
    assert_eq!(found(&rt).total, 0);
    click(&mut rt, "regex-flag-i");
    assert_eq!(found(&rt).total, 2);
}

#[test]
fn named_and_optional_groups() {
    let rt = with(r"(?P<key>\w+)=(?P<value>\w*)", "a=1 b=");
    assert_eq!(shown(&rt, "regex-match-0-at"), "Line 1, column 1");
    assert_eq!(shown(&rt, "regex-match-0-group-1-value"), "a");
    assert_eq!(shown(&rt, "regex-match-0-group-2-value"), "1");
    assert_eq!(shown(&rt, "regex-match-1-at"), "Line 1, column 5");
    assert_eq!(shown(&rt, "regex-match-1-group-2-value"), "(empty)");
    let rt = with("(a)|(b)", "b");
    assert_eq!(
        shown(&rt, "regex-match-0-group-1-value"),
        "did not take part"
    );
    assert_eq!(shown(&rt, "regex-match-0-group-2-value"), "b");
}

#[test]
fn choosing_a_match_selects_it() {
    let mut rt = with(r"\d+", "a1 b22 c333");
    click(&mut rt, "regex-match-1");
    let text = &rt.state.regex.text;
    assert_eq!((text.anchor, text.focus), (4, 6));
    assert!(text.focused);
    assert_eq!(rt.state.regex.chosen, Some(1));
}

#[test]
fn many_matches_list_the_first_thousand() {
    let rt = with(".", &"x".repeat(5000));
    assert!(tree(&rt).contains("5,000 matches"));
    assert_eq!(found(&rt).listed.len(), 1000);
    assert!(rt.find("regex-match-999").is_some());
    assert!(rt.find("regex-match-1000").is_none());
    assert!(tree(&rt).contains("The rest are highlighted but not listed"));
}

#[test]
fn pattern_errors() {
    let rt = with("(abc", "abc");
    assert!(tree(&rt).contains("The group opened at character 1 is not closed."));
    assert_eq!(rt.state.regex.pattern.text, "(abc");
    let rt = with("foo(?=bar)", "foobar");
    assert!(tree(&rt).contains("not supported in Rust regex syntax, unlike JavaScript and .NET"));
}

#[test]
fn large_text_matches_in_the_background() {
    let big = "ab1 ".repeat(300_000);
    let mut rt = with(r"\d", &big);
    assert_eq!(rt.state.regex.outcome, Outcome::Working);
    crate::tests::wait_for(&mut rt, |s| matches!(s.regex.outcome, Outcome::Found(_)));
    assert_eq!(found(&rt).total, 300_000);
}
