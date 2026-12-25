use super::*;
use crate::tests::{click, tool_page, tree, typed, wait_for};

#[test]
fn defaults() {
    let mut rt = tool_page("escape", |_| {});
    let e = &rt.state.escape;
    assert_eq!(
        (e.mode, e.options),
        (Mode::Escape, core::Options::default())
    );
    assert!(tree(&rt).contains("Type or paste text to escape"));
    click(&mut rt, "escape-mode-unescape");
    assert!(tree(&rt).contains("Type or paste an escaped string"));
    assert!(
        rt.find("escape-quotes").is_none(),
        "switches are for Escape"
    );
}

#[test]
fn typing_escapes_and_options_apply() {
    let mut rt = tool_page("escape", |_| {});
    click(&mut rt, "escape-input");
    typed(&mut rt, "é\"");
    rt.frame(0.1);
    assert_eq!(rt.state.escape.output(), Some("é\\\""));
    click(&mut rt, "escape-quotes");
    click(&mut rt, "escape-non-ascii");
    assert_eq!(rt.state.escape.output(), Some("\"\\u00e9\\\"\""));
    click(&mut rt, "escape-compact");
    assert!(tree(&rt).contains("The input is not JSON, so it was not compacted."));

    rt.update(|s, _| s.escape.set_options(|o| o.format = Format::Sql));
    rt.frame(0.1);
    assert!(rt.find("escape-non-ascii").is_none());
    rt.update(|s, _| s.escape.set_options(|o| o.format = Format::Regex));
    rt.frame(0.1);
    assert!(rt.find("escape-quotes").is_none());
}

#[test]
fn swap() {
    let mut rt = tool_page("escape", |s| s.escape.set_text("say \"hi\""));
    click(&mut rt, "escape-swap");
    let e = &rt.state.escape;
    assert_eq!(e.mode, Mode::Unescape);
    assert_eq!(e.input.text, "say \\\"hi\\\"");
    assert_eq!(e.output(), Some("say \"hi\""));
}

#[test]
fn an_error_moves_the_cursor() {
    let mut rt = tool_page("escape", |s| {
        s.escape.set_mode(Mode::Unescape);
        s.escape.set_text("ab\\q");
    });
    assert!(tree(&rt).contains("Line 1, column 3: JSON has no escape"));
    assert!(rt.state.escape.output().is_none());
    click(&mut rt, "escape-error-go");
    let input = &rt.state.escape.input;
    assert_eq!((input.focused, input.anchor, input.focus), (true, 2, 2));
    assert_eq!(input.text, "ab\\q");
}

#[test]
fn large_input_works_in_the_background() {
    let big = "line \"one\"\n".repeat(120_000);
    let mut rt = tool_page("escape", |s| s.escape.set_text(&big));
    assert_eq!(rt.state.escape.outcome, Outcome::Working);
    assert!(tree(&rt).contains("Working…"));
    wait_for(&mut rt, |s| s.escape.output().is_some());
}

#[test]
fn copy_and_receive() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("escape", |s| {
        s.escape.options.format = Format::Sql;
        s.escape.receive(Handoff::text(r#""a\nb""#));
    });
    assert_eq!(rt.state.escape.options.format, Format::Json);
    rt.use_clipboard(&board);
    click(&mut rt, "escape-copy");
    wait_for(&mut rt, |s| s.escape.copied.is("escape-copy"));
    assert_eq!(board.text().as_deref().map(String::as_str), Some("a\nb"));
}
