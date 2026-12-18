use std::time::{Duration, Instant};

use rune::Runtime;

use super::*;
use crate::state::Page;
use crate::tests::{click, runtime_with, typed};

fn page_with(prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(Page::Tool(swiss_core::catalog::find("url").unwrap()), 0);
    prepare(&mut state);
    runtime_with(state, crate::WINDOW, false)
}

fn tree(rt: &Runtime<State>) -> String {
    rt.accessibility_json().to_string()
}

/// The text shown in the element with this key.
fn shown(rt: &Runtime<State>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.accessible_name)
        .unwrap_or_else(|| panic!("{key} is on screen"))
}

fn wait_for(rt: &mut Runtime<State>, done: impl Fn(&State) -> bool) {
    let start = Instant::now();
    while !done(&rt.state) {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.016);
    }
}

const FULL: &str = "https://ana:pa55@api.example.com:8443/v1/items?id=42&tag=a%20b&tag=c#top";

#[test]
fn defaults_are_encode_without_form_encoding() {
    let rt = page_with(|_| {});
    assert_eq!(rt.state.url.mode, Mode::Encode);
    assert!(!rt.state.url.form);
    assert!(rt.state.url.input.text.is_empty());
    assert!(rt.find("url-input").is_some() && rt.find("url-output-card").is_some());
}

#[test]
fn typing_encodes_as_you_go() {
    let mut rt = page_with(|_| {});
    click(&mut rt, "url-input");
    typed(&mut rt, "a b&c=d/é");
    rt.frame(0.1);
    assert_eq!(rt.state.url.output_text(), Some("a%20b%26c%3Dd%2F%C3%A9"));
    assert!(tree(&rt).contains("a%20b%26c%3Dd%2F%C3%A9"));

    click(&mut rt, "url-form");
    assert!(rt.state.url.form);
    assert_eq!(rt.state.url.output_text(), Some("a+b%26c%3Dd%2F%C3%A9"));
}

#[test]
fn decode_mode_and_its_error() {
    let mut rt = page_with(|s| s.url.set_text("100%"));
    click(&mut rt, "url-mode-decode");
    assert_eq!(rt.state.url.mode, Mode::Decode);
    assert!(tree(&rt).contains("The `%` at character 4 is not followed by two hex digits."));
    assert_eq!(rt.state.url.input.text, "100%", "the input stays as typed");
    assert!(rt.find("url-error").is_some());

    rt.update(|s, _| s.url.set_text("a%20b"));
    rt.frame(0.1);
    assert_eq!(rt.state.url.output_text(), Some("a b"));
    assert!(rt.find("url-error").is_none());
}

#[test]
fn parts_lists_every_part_and_the_parameters() {
    let mut rt = page_with(|s| s.url.set_text(FULL));
    click(&mut rt, "url-mode-parts");
    assert!(
        rt.find("url-form").is_none(),
        "Form encoding is for Encode and Decode"
    );
    let t = tree(&rt);
    for part in [
        "https",
        "ana",
        "api.example.com",
        "8443",
        "/v1/items",
        "top",
    ] {
        assert!(t.contains(&format!("\"{part}\"")), "{part} is shown");
    }
    assert_eq!(
        shown(&rt, "url-part-password-value"),
        "••••",
        "the password is hidden"
    );
    assert!(rt.find("url-param-2").is_some(), "three parameters");
    assert!(t.contains("\"a b\""), "parameter values are decoded");
}

#[test]
fn show_password_and_copy_it_as_a_secret() {
    let board = rune::clipboard::memory();
    let mut rt = page_with(|s| {
        s.url.set_mode(Mode::Parts);
        s.url.set_text(FULL);
    });
    rt.use_clipboard(&board);
    click(&mut rt, "url-part-password-show");
    assert_eq!(shown(&rt, "url-part-password-value"), "pa55");
    click(&mut rt, "url-part-password-show");
    assert_eq!(
        shown(&rt, "url-part-password-value"),
        "••••",
        "Hide hides it again"
    );

    rt.take_announcements();
    click(&mut rt, "url-part-password-copy");
    assert_eq!(board.text().as_deref().map(String::as_str), Some("pa55"));
    let said = rt.take_announcements();
    assert!(
        said.iter()
            .any(|(m, _)| m.starts_with("Copied. The clipboard is emptied")),
        "{said:?}"
    );
}

#[test]
fn copy_a_part() {
    let board = rune::clipboard::memory();
    let mut rt = page_with(|s| {
        s.url.set_mode(Mode::Parts);
        s.url.set_text("https://example.com/a?q=1");
    });
    rt.use_clipboard(&board);
    click(&mut rt, "url-part-host-copy");
    wait_for(&mut rt, |s| s.url.copied.is("url-part-host-copy"));
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("example.com")
    );
    assert!(tree(&rt).contains("\"Copied\""));

    click(&mut rt, "url-part-port-copy");
    wait_for(&mut rt, |s| s.url.copied.is("url-part-port-copy"));
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("443"),
        "no (default)"
    );
    rt.frame(2.5);
    assert!(
        !rt.state.url.copied.is("url-part-port-copy"),
        "Copied lasts about two seconds"
    );
}

#[test]
fn not_a_full_url_and_no_parameters() {
    let rt = page_with(|s| {
        s.url.set_mode(Mode::Parts);
        s.url.set_text("example.com/path");
    });
    assert!(tree(&rt).contains("This is not a full URL"));
    let rt = page_with(|s| {
        s.url.set_mode(Mode::Parts);
        s.url.set_text("https://example.com/");
    });
    assert!(tree(&rt).contains("No query parameters"));
    assert!(tree(&rt).contains("443 (default)"));
}

#[test]
fn copy_the_output_and_paste() {
    let board = rune::clipboard::memory();
    let mut rt = page_with(|s| s.url.set_text("a b"));
    rt.use_clipboard(&board);
    click(&mut rt, "url-copy");
    wait_for(&mut rt, |s| s.url.copied.is("url-copy"));
    assert_eq!(board.text().as_deref().map(String::as_str), Some("a%20b"));

    board.set_text("x y");
    click(&mut rt, "url-paste");
    wait_for(&mut rt, |s| s.url.input.text == "x y");
    assert_eq!(rt.state.url.output_text(), Some("x%20y"));
    click(&mut rt, "url-clear");
    assert!(rt.state.url.input.text.is_empty());
}

#[test]
fn receive_picks_the_mode() {
    let mut u = Url::default();
    u.receive(Handoff::text("https://example.com/?a=1"));
    assert_eq!(u.mode, Mode::Parts);
    u.receive(Handoff::text("a%20b"));
    assert_eq!(u.mode, Mode::Decode);
    assert_eq!(u.output_text(), Some("a b"));
}
