use std::time::{Duration, Instant};

use rune::Runtime;

use super::*;
use crate::state::Page;
use crate::tests::{click, runtime_with, typed};

fn page_with(prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(Page::Tool(swiss_core::catalog::find("html").unwrap()), 0);
    prepare(&mut state);
    runtime_with(state, crate::WINDOW, false)
}

fn tree(rt: &Runtime<State>) -> String {
    rt.accessibility_json().to_string()
}

#[test]
fn defaults() {
    let rt = page_with(|_| {});
    assert_eq!(rt.state.html.direction, Direction::Encode);
    assert!(!rt.state.html.non_ascii);
    assert!(rt.find("html-non-ascii").is_some());
}

#[test]
fn typing_encodes_and_the_switch_encodes_non_ascii() {
    let mut rt = page_with(|_| {});
    click(&mut rt, "html-input");
    typed(&mut rt, "<b>café</b>");
    rt.frame(0.1);
    assert_eq!(rt.state.html.output, "&lt;b&gt;café&lt;/b&gt;");
    click(&mut rt, "html-non-ascii");
    assert_eq!(rt.state.html.output, "&lt;b&gt;caf&#xE9;&lt;/b&gt;");
    assert!(tree(&rt).contains("caf&#xE9;"));
}

#[test]
fn decode_reports_references() {
    let mut rt = page_with(|s| {
        s.html
            .set_text("Tom &amp; Jerry&#39;s &lt;b&gt; &hellip; &#xE9;&#233;")
    });
    click(&mut rt, "html-direction-decode");
    assert!(
        rt.find("html-non-ascii").is_none(),
        "the switch is for Encode"
    );
    assert_eq!(rt.state.html.output, "Tom & Jerry's <b> … éé");
    assert!(tree(&rt).contains("7 references decoded"));

    rt.update(|s, _| s.html.set_text("a &nope; b"));
    rt.frame(0.1);
    assert!(tree(&rt).contains("0 references decoded · 1 left as it is: &nope;"));
}

#[test]
fn copy_and_clear() {
    let board = rune::clipboard::memory();
    let mut rt = page_with(|s| s.html.set_text("a & b"));
    rt.use_clipboard(&board);
    click(&mut rt, "html-copy");
    let start = Instant::now();
    while !rt.state.html.copied.is("html-copy") {
        assert!(start.elapsed() < Duration::from_secs(10));
        rt.frame(0.016);
    }
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("a &amp; b")
    );
    click(&mut rt, "html-clear");
    assert!(rt.state.html.output.is_empty());
    assert!(tree(&rt).contains("The result shows here as you type."));
}

#[test]
fn receive_decodes() {
    let mut h = Html::default();
    h.receive(Handoff::text("&lt;p&gt;"));
    assert_eq!(h.direction, Direction::Decode);
    assert_eq!(h.output, "<p>");
}
