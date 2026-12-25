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

// The tree.

const NESTED: &str = r#"{"user": {"id": 7, "tags": ["a", "b"]}, "ok": true}"#;

fn tree_of(text: &str) -> rune::Runtime<State> {
    tool_page("json", |s| {
        s.json.set_options(|o| o.mode = Mode::Tree);
        s.json.set_text(text);
    })
}

/// The rows open now, as `key: value`.
fn rows(rt: &rune::Runtime<State>) -> Vec<String> {
    let model = &rt.state.json.browse.model;
    (0..model.visible_len())
        .map(|i| model.row(i).unwrap().0.label.clone())
        .collect()
}

fn search(rt: &mut rune::Runtime<State>, query: &str) {
    click(rt, "json-tree-search");
    typed(rt, query);
    rt.frame(0.1);
}

fn key(rt: &mut rune::Runtime<State>, key: rune::Key) {
    crate::tests::press(rt, key, rune::Mods::default());
}

#[test]
fn the_tree_opens_at_its_first_level() {
    let mut rt = tool_page("json", |s| s.json.set_text(NESTED));
    click(&mut rt, "json-mode-tree");
    assert_eq!(rows(&rt), ["user: {2 keys}", "ok: true"]);
    let shown = tree(&rt);
    assert!(shown.contains("user: {2 keys}"));
    assert!(shown.contains("Valid JSON"));
    assert!(rt.find("json-indent").is_none());
}

#[test]
fn expand_and_collapse_all() {
    let mut rt = tree_of(NESTED);
    click(&mut rt, "json-tree-expand");
    let all = [
        "user: {2 keys}",
        "id: 7",
        "tags: [2 items]",
        "0: \"a\"",
        "1: \"b\"",
        "ok: true",
    ];
    assert_eq!(rows(&rt), all);
    click(&mut rt, "json-tree-collapse");
    assert_eq!(rows(&rt), ["user: {2 keys}", "ok: true"]);
}

#[test]
fn the_keyboard_opens_and_closes_a_branch() {
    let mut rt = tree_of(NESTED);
    crate::tests::tab_to(&mut rt, "json-tree");
    key(&mut rt, rune::Key::Down);
    assert_eq!(rt.state.json.browse.model.cursor(), Some("1"));
    key(&mut rt, rune::Key::Right);
    assert_eq!(rows(&rt).len(), 4, "its members are loaded");
    key(&mut rt, rune::Key::Left);
    assert_eq!(rows(&rt).len(), 2);
}

#[test]
fn plain_documents_and_sort_keys() {
    assert_eq!(rows(&tree_of("42")), ["$: 42"]);
    assert_eq!(rows(&tree_of("[]")), ["$: [0 items]"]);
    let mut rt = tree_of(r#"{"b":1,"a":2}"#);
    click(&mut rt, "json-sort");
    assert_eq!(rows(&rt), ["a: 2", "b: 1"]);
}

#[test]
fn invalid_json_gives_the_same_error_in_the_tree() {
    let mut rt = tree_of("{\"a\": 1\n\"b\": 2}");
    let shown = tree(&rt);
    assert!(shown.contains("Line 2, column 1: expected `,` or `}`."));
    assert!(shown.contains("Fix the error to see the result."));
    click(&mut rt, "json-error-go");
    assert_eq!(rt.state.json.input.focus, 8);
}

#[test]
fn search_opens_the_branch_that_holds_a_match() {
    let mut rt = tree_of(NESTED);
    search(&mut rt, "TAGS");
    assert!(tree(&rt).contains("1 match"));
    assert_eq!(rows(&rt).len(), 2, "nothing opens before Enter");
    key(&mut rt, rune::Key::Enter);
    rt.frame(0.1);
    let b = &rt.state.json.browse;
    assert_eq!(b.count(), "1 of 1");
    assert_eq!(
        b.index().unwrap().path(b.selected().unwrap()),
        "$.user.tags"
    );
    assert!(rows(&rt).contains(&"tags: [2 items]".to_owned()));
    assert!(tree(&rt).contains("$.user.tags"));
}

#[test]
fn next_and_previous_go_round_the_matches() {
    let mut rt = tree_of(r#"["cat", {"cat": 1}, "dog", "Cats"]"#);
    search(&mut rt, "cat");
    let count = |rt: &rune::Runtime<State>| rt.state.json.browse.count();
    assert_eq!(count(&rt), "3 matches");
    key(&mut rt, rune::Key::Enter);
    assert_eq!(count(&rt), "1 of 3");
    click(&mut rt, "json-tree-next");
    assert_eq!(count(&rt), "2 of 3");
    click(&mut rt, "json-tree-previous");
    click(&mut rt, "json-tree-previous");
    assert_eq!(count(&rt), "3 of 3");
    click(&mut rt, "json-tree-search");
    crate::tests::press(&mut rt, rune::Key::Enter, rune::Mods::SHIFT);
    assert_eq!(count(&rt), "2 of 3");
}

#[test]
fn nothing_found_leaves_the_tree_alone() {
    let mut rt = tree_of(NESTED);
    let before = rows(&rt);
    search(&mut rt, "zzz");
    key(&mut rt, rune::Key::Enter);
    assert!(tree(&rt).contains("No matches"));
    assert_eq!(rows(&rt), before);
    assert_eq!(rt.state.json.browse.selected(), None);
}

/// Expands everything and selects the row with this label.
fn select(rt: &mut rune::Runtime<State>, label: &str) {
    click(rt, "json-tree-expand");
    let at = rows(rt).iter().position(|r| r == label).unwrap();
    let id = rt
        .state
        .json
        .browse
        .model
        .visible_id(at)
        .unwrap()
        .to_owned();
    rt.update(move |s, _| s.json.browse.model.select(&id));
    rt.frame(0.1);
}

#[test]
fn copy_path_and_value() {
    use crate::tests::copied_by;
    let mut rt = tree_of(r#"{"user": {"tags": ["a", "b"]}, "content-type": "x\ny"}"#);
    assert!(tree(&rt).contains("Select a row to see its path"));
    select(&mut rt, "1: \"b\"");
    let path = copied_by(&mut rt, |rt| click(rt, "json-tree-copy-path"));
    assert_eq!(path, "$.user.tags[1]");
    let value = copied_by(&mut rt, |rt| click(rt, "json-tree-copy-value"));
    assert_eq!(value, "b");

    select(&mut rt, r#"content-type: "x\ny""#);
    assert!(tree(&rt).contains("$['content-type']"));
    let value = copied_by(&mut rt, |rt| click(rt, "json-tree-copy-value"));
    assert_eq!(value, "x\ny");

    rt.update(|s, _| s.json.options.indent = Indent::Four);
    select(&mut rt, "tags: [2 items]");
    let value = copied_by(&mut rt, |rt| click(rt, "json-tree-copy-value"));
    assert_eq!(value, "[\n    \"a\",\n    \"b\"\n]");
}

#[test]
fn a_rows_menu_copies_its_path() {
    let mut rt = tree_of(NESTED);
    crate::tests::tab_to(&mut rt, "json-tree");
    key(&mut rt, rune::Key::Down);
    crate::tests::press(&mut rt, rune::Key::Function(10), rune::Mods::SHIFT);
    rt.frame(0.1);
    assert!(rt.state.json.browse.menu.is_some());
    let copied = crate::tests::copied_by(&mut rt, |rt| click(rt, "json-tree-menu-path"));
    assert_eq!(copied, "$.user");
    assert!(rt.state.json.browse.menu.is_none());
}

/// 1,000,000 values: 1,000 objects of 999 members.
fn million() -> String {
    let members: Vec<String> = (0..999).map(|i| format!("\"k{i}\":{i}")).collect();
    let one = format!("{{{}}}", members.join(","));
    format!("[{}]", vec![one; 1_000].join(","))
}

#[test]
fn a_million_values_load_only_the_first_level() {
    // Without the text in the editor, which takes most of the time and has its own tests.
    let options = Options {
        mode: Mode::Tree,
        indent: Indent::Two,
        sort: false,
    };
    let outcome = compute(&million(), options);
    let mut rt = tree_of("");
    rt.update(move |s, _| s.json.show(outcome));
    let b = &rt.state.json.browse;
    assert_eq!(b.index().unwrap().len(), 1_000_001);
    assert_eq!(b.model.len(), 1_000);
    rt.frame(0.1);
    assert!(rt.elements().len() < 1_000, "{}", rt.elements().len());

    // Opening every level would show too many rows, so only whole levels that fit are opened.
    click(&mut rt, "json-tree-expand");
    let b = &rt.state.json.browse;
    assert_eq!(b.model.len(), 1_000);
    assert_eq!(
        b.note.as_deref(),
        Some("Opened 1 level. Opening more would show over 100,000 rows.")
    );

    // A step asked for while the search still runs is taken when it ends.
    rt.update(|s, tx| {
        s.json.browse.query.replace_text("k998");
        s.json.browse.search();
        s.json.browse.step(browse::Step::Previous, tx);
    });
    assert_eq!(rt.state.json.browse.count(), "Searching…");
    wait_for(&mut rt, |s| !s.json.browse.searching);
    let b = &rt.state.json.browse;
    assert_eq!(b.count(), "1,000 of 1,000");
    assert_eq!(
        b.index().unwrap().path(b.selected().unwrap()),
        "$[999].k998"
    );
    assert_eq!(b.model.len(), 1_999, "one branch more is loaded");
}

/// `cargo test --release -- --ignored flat_array_timing --nocapture`
#[test]
#[ignore = "prints how long a flat array of 1,000,000 items takes; for release builds"]
fn flat_array_timing() {
    let text = format!("[{}]", vec!["12345"; 1_000_000].join(","));
    let outcome = compute(
        &text,
        Options {
            mode: Mode::Tree,
            indent: Indent::Two,
            sort: false,
        },
    );
    let mut rt = tree_of("[]");
    let start = std::time::Instant::now();
    rt.update(move |s, _| s.json.show(outcome));
    println!("shown in {:?}", start.elapsed());
    for _ in 0..3 {
        let start = std::time::Instant::now();
        rt.update(|_, _| {});
        rt.frame(0.016);
        println!("frame in {:?}", start.elapsed());
    }
}
