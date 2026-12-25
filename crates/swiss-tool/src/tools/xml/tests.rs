use super::*;
use crate::tests::{click, tool_page, tree, typed, wait_for};

#[test]
fn defaults() {
    let rt = tool_page("xml", |_| {});
    assert_eq!(rt.state.xml.options, Options::default());
    assert!(tree(&rt).contains("Paste or type XML to format it"));
}

#[test]
fn typing_formats_and_minify_undoes_it() {
    let mut rt = tool_page("xml", |_| {});
    click(&mut rt, "xml-input");
    typed(&mut rt, "<a><b x='1'>hi</b><c/></a>");
    rt.frame(0.1);
    let out = "<a>\n  <b x='1'>hi</b>\n  <c/>\n</a>";
    assert_eq!(rt.state.xml.output(), Some(out));
    assert!(tree(&rt).contains("Well-formed XML · 26 bytes"));
    click(&mut rt, "xml-indent-tab");
    assert!(rt.state.xml.output().unwrap().contains("\n\t<c/>"));
    rt.state.xml.set_text(out);
    click(&mut rt, "xml-mode-minify");
    assert!(rt.find("xml-indent").is_none(), "Indent is for Format");
    assert_eq!(rt.state.xml.output(), Some("<a><b x='1'>hi</b><c/></a>"));
}

#[test]
fn broken_xml_has_an_error_and_a_best_effort() {
    let mut rt = tool_page("xml", |s| s.xml.set_text("<a>\n<b></c>\n</a>"));
    let t = tree(&rt);
    assert!(
        t.contains("Line 2, column 4: `</c>` does not match `<b>`, opened on line 2."),
        "{t}"
    );
    assert!(t.contains("best effort"));
    assert!(!t.contains("Well-formed"));
    assert!(rt.state.xml.output().is_some());
    click(&mut rt, "xml-error-go");
    let input = &rt.state.xml.input;
    assert_eq!((input.focused, input.anchor, input.focus), (true, 7, 7));

    rt.update(|s, _| s.xml.set_text("<a/>"));
    rt.frame(0.1);
    assert!(rt.find("xml-error").is_none() && rt.find("xml-best-effort").is_none());
}

#[test]
fn large_input_works_in_the_background() {
    let big = format!("<a>{}</a>", "<b>text</b>".repeat(120_000));
    let mut rt = tool_page("xml", |s| s.xml.receive(Handoff::text(big)));
    assert_eq!(rt.state.xml.outcome, Outcome::Working);
    assert!(tree(&rt).contains("Working…"));
    wait_for(&mut rt, |s| s.xml.output().is_some());
    assert!(rt.state.xml.error().is_none());
}

#[test]
fn copy_gives_the_output() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("xml", |s| s.xml.set_text("<a><b/></a>"));
    rt.use_clipboard(&board);
    click(&mut rt, "xml-copy");
    wait_for(&mut rt, |s| s.xml.copied.is("xml-copy"));
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("<a>\n  <b/>\n</a>")
    );
}
