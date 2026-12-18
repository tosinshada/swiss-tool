use super::*;
use crate::tests::{click, tool_page, tree, typed, wait_for};

const SAMPLE: &str = r#"{"b":1,"a":[true,null,{}],"c":"x\u00e9"}"#;

#[test]
fn defaults_show_the_hint() {
    let rt = tool_page("json", |_| {});
    let o = rt.state.json.options;
    assert_eq!(
        (o.mode, o.indent, o.sort),
        (Mode::Format, Indent::Two, false)
    );
    assert!(tree(&rt).contains("Paste or type JSON to format it"));
}

#[test]
fn typing_formats_and_minify_minifies() {
    let mut rt = tool_page("json", |_| {});
    click(&mut rt, "json-input");
    typed(&mut rt, SAMPLE);
    rt.frame(0.1);
    let out = rt.state.json.output().unwrap().to_owned();
    assert!(
        out.starts_with("{\n  \"b\": 1,\n  \"a\": [\n    true,"),
        "{out}"
    );
    assert!(out.contains("\"c\": \"x\\u00e9\""));
    assert!(tree(&rt).contains("Valid JSON"));

    click(&mut rt, "json-mode-minify");
    assert!(rt.find("json-indent").is_none(), "Indent is for Format");
    assert_eq!(rt.state.json.output(), Some(SAMPLE));
    click(&mut rt, "json-mode-format");
    click(&mut rt, "json-indent-tab");
    assert!(rt.state.json.output().unwrap().contains("\n\t\"b\": 1"));
}

#[test]
fn sort_keys_at_every_depth() {
    let mut rt = tool_page("json", |s| s.json.set_text(r#"{"b":{"z":1,"y":2},"a":0}"#));
    click(&mut rt, "json-sort");
    let out = rt.state.json.output().unwrap();
    assert!(out.find("\"a\"").unwrap() < out.find("\"b\"").unwrap());
    assert!(out.find("\"y\"").unwrap() < out.find("\"z\"").unwrap());
}

#[test]
fn an_error_points_to_its_place_and_clears_when_fixed() {
    let mut rt = tool_page("json", |s| s.json.set_text("{\"a\": 1\n\"b\": 2}"));
    let t = tree(&rt);
    assert!(t.contains("Line 2, column 1: expected `,` or `}`."));
    assert_eq!(
        rt.state.json.input.text, "{\"a\": 1\n\"b\": 2}",
        "the input is kept"
    );
    assert!(rt.state.json.output().is_none());

    click(&mut rt, "json-error-go");
    assert!(rt.state.json.input.focused, "the input is focused");
    assert_eq!(
        (rt.state.json.input.anchor, rt.state.json.input.focus),
        (8, 8),
        "the cursor is at the error"
    );

    rt.update(|s, _| s.json.set_text("{\"a\": 1,\n\"b\": 2}"));
    rt.frame(0.1);
    assert!(rt.find("json-error").is_none());
    assert!(rt.state.json.output().is_some());
}

#[test]
fn trailing_comma_and_duplicates() {
    let rt = tool_page("json", |s| s.json.set_text("[1, 2,]"));
    assert!(tree(&rt).contains("Line 1, column 7: JSON does not allow a comma before `]`."));
    let rt = tool_page("json", |s| s.json.set_text(r#"{"id": 1, "id": 2}"#));
    assert!(rt.state.json.output().unwrap().matches("\"id\"").count() == 2);
    assert!(tree(&rt).contains("“id” appears more than once in an object, on line 1."));
}

#[test]
fn large_input_works_in_the_background() {
    let big = format!(
        "[{}]",
        vec!["{\"k\": 12345678901234567890}"; 50_000].join(",")
    );
    assert!(big.len() > ON_WORKER);
    let mut rt = tool_page("json", |s| s.json.set_text(&big));
    assert_eq!(rt.state.json.outcome, Outcome::Working);
    assert!(tree(&rt).contains("Working…"));
    wait_for(&mut rt, |s| s.json.output().is_some());
    assert!(
        rt.state
            .json
            .output()
            .unwrap()
            .contains("12345678901234567890")
    );
}

#[test]
fn copy_gives_the_output() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("json", |s| {
        s.json.set_options(|o| o.mode = Mode::Minify);
        s.json.set_text("[ 1 , 2 ]");
    });
    rt.use_clipboard(&board);
    click(&mut rt, "json-copy");
    wait_for(&mut rt, |s| s.json.copied.is("json-copy"));
    assert_eq!(board.text().as_deref().map(String::as_str), Some("[1,2]"));
}
