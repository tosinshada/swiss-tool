use rune::clipboard::{ClipboardImage, MemoryClipboard};
use rune::{ClipboardContent, Key, Mods, Runtime};

use crate::State;
use crate::scenes::fixtures;
use crate::state::Page;
use crate::tests::{click, press, runtime, runtime_with, tool, tree, wait_for};

const TOKEN: &str = include_str!("../../../swiss-core/tests/fixtures/tokens/rs256-test.jwt");

fn ctrl_v(rt: &mut Runtime<State>) {
    press(
        rt,
        Key::Text("v".into()),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
}

fn home_with(content: Option<ClipboardContent>) -> (Runtime<State>, MemoryClipboard) {
    let board = rune::clipboard::memory();
    if let Some(content) = content {
        board.set_content(content);
    }
    let mut rt = runtime(false);
    rt.use_clipboard(&board);
    (rt, board)
}

fn token() -> ClipboardContent {
    ClipboardContent::new(TOKEN.trim())
}

fn suggested(rt: &Runtime<State>) -> Vec<(&'static str, bool)> {
    rt.state
        .smart_paste
        .suggestions
        .items
        .iter()
        .map(|s| (s.tool.id, s.best))
        .collect()
}

fn pasted(rt: &mut Runtime<State>, content: ClipboardContent) {
    rt.use_clipboard(&{
        let board = rune::clipboard::memory();
        board.set_content(content);
        board
    });
    click(rt, "home-paste-button");
    wait_for(rt, |s| s.smart_paste.pasted.is_some());
}

#[test]
fn first_run_shows_the_hint() {
    let rt = runtime(false);
    let shown = tree(&rt);
    assert!(shown.contains("Paste anything (Ctrl+V) to see which tools can use it"));
    assert!(shown.contains("Paste anything to find the tool for it. Nothing leaves this PC."));
    assert!(rt.find("home-paste-button").is_some());
}

#[test]
fn paste_with_the_keyboard() {
    let (mut rt, _board) = home_with(Some(token()));
    ctrl_v(&mut rt);
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    let shown = tree(&rt);
    assert!(shown.contains("You pasted"));
    let chars = TOKEN.trim().chars().count();
    assert!(
        shown.contains(&format!("{chars} characters from the clipboard")),
        "{shown}"
    );
    assert!(rt.find("home-paste-clear").is_some());
    assert_eq!(
        suggested(&rt),
        [("jwt", true), ("base64", false), ("hash", false)]
    );
    assert!(rt.find("home-best-match").is_some());
    assert!(
        !shown.contains(&TOKEN.trim()[..40]),
        "the content itself is never shown"
    );
}

#[test]
fn paste_button_and_announcement() {
    let (mut rt, _board) = home_with(Some(token()));
    rt.take_announcements();
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    assert_eq!(
        suggested(&rt),
        [("jwt", true), ("base64", false), ("hash", false)]
    );
    let said = rt.take_announcements();
    assert!(
        said.iter().any(|a| a.0 == "3 suggestions. Best match: JWT"),
        "{said:?}"
    );
}

#[test]
fn empty_clipboard() {
    let (mut rt, _board) = home_with(None);
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.empty);
    assert!(tree(&rt).contains("The clipboard is empty"));
    assert!(rt.state.smart_paste.suggestions.items.is_empty());
    assert!(rt.find("home-suggestions").is_none());
}

#[test]
fn an_empty_clipboard_keeps_the_earlier_paste() {
    let (mut rt, board) = home_with(Some(token()));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    board.set_content(ClipboardContent::default());
    ctrl_v(&mut rt);
    wait_for(&mut rt, |s| s.smart_paste.empty);
    assert_eq!(suggested(&rt)[0], ("jwt", true));
    assert!(tree(&rt).contains("The clipboard is empty"));
}

#[test]
fn clear_returns_to_the_hint() {
    let (mut rt, _board) = home_with(Some(token()));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    click(&mut rt, "home-paste-clear");
    assert!(rt.state.smart_paste.pasted.is_none());
    assert!(rt.find("home-paste-button").is_some());
    assert!(rt.find("home-suggestions").is_none());
}

#[test]
fn leaving_home_drops_the_paste() {
    let (mut rt, _board) = home_with(Some(token()));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    click(&mut rt, "nav-settings");
    assert!(rt.state.smart_paste.pasted.is_none());
    click(&mut rt, "nav-home");
    assert!(rt.find("home-paste-button").is_some());
    assert!(!tree(&rt).contains("You pasted"));
}

#[test]
fn plain_text_offers_hash() {
    let (mut rt, _board) = home_with(Some(ClipboardContent::new("Hello, world")));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    assert_eq!(suggested(&rt), [("hash", false)]);
    let shown = tree(&rt);
    assert!(shown.contains("No tool recognises this text."));
    assert!(shown.contains("Get a SHA-256 of the text"));
    assert!(rt.find("home-best-match").is_none());
}

#[test]
fn a_private_key_suggests_nothing() {
    let key = include_str!("../../../swiss-core/tests/fixtures/keys/rsa-2048-test.key.pem");
    let (mut rt, _board) = home_with(Some(ClipboardContent::new(key)));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    assert!(suggested(&rt).is_empty());
    assert!(tree(&rt).contains("Private keys are never suggested to a tool."));
    assert!(tree(&rt).contains("paste it into JWT, under Create"));
}

#[test]
fn open_buttons_are_named_and_reachable() {
    let (mut rt, _board) = home_with(Some(token()));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    let name = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("home-suggestion-jwt-open"))
        .and_then(|e| e.accessible_name);
    assert_eq!(name.as_deref(), Some("Open JWT"));
    crate::tests::tab_to(&mut rt, "home-suggestion-jwt-open");
    crate::tests::tab_to(&mut rt, "home-paste-clear");
}

// Opening a suggestion.

#[test]
fn open_jwt() {
    let (mut rt, _board) = home_with(Some(token()));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    click(&mut rt, "home-suggestion-jwt-open");
    assert_eq!(rt.state.page, Page::Tool(tool("jwt")));
    assert_eq!(rt.state.jwt.input.text, TOKEN.trim());
    assert!(
        rt.state.jwt.decoded.is_ok(),
        "the header and claims are decoded"
    );
    assert_eq!(rt.state.history.recent()[0].tool.id, "jwt");
    assert!(
        rt.state.smart_paste.pasted.is_none(),
        "leaving Home drops the paste"
    );
}

#[test]
fn open_hash_with_a_hash_value() {
    let value = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let (mut rt, _board) = home_with(Some(ClipboardContent::new(value)));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    click(&mut rt, "home-suggestion-hash-open");
    assert_eq!(rt.state.page, Page::Tool(tool("hash")));
    assert_eq!(rt.state.hash.expected.text, value);
    assert_eq!(rt.state.hash.input.text, "");
}

#[test]
fn opening_replaces_earlier_input() {
    use crate::tools::base64::Direction;
    let mut state = State::default();
    state.base64.set_text("hello");
    let mut rt = runtime_with(state, crate::WINDOW, false);
    pasted(&mut rt, ClipboardContent::new("Zm9vYmFy"));
    assert_eq!(suggested(&rt)[0], ("base64", true));
    click(&mut rt, "home-suggestion-base64-open");
    wait_for(
        &mut rt,
        |s| matches!(&s.base64.output, crate::tools::base64::Output::Ready(done) if done.text() == Some("foobar")),
    );
    assert_eq!(rt.state.base64.direction, Direction::Decode);
    assert_eq!(rt.state.base64.input.text, "Zm9vYmFy");
}

#[test]
fn an_image_opens_in_qr_read() {
    let image = ClipboardImage::from_png(fixtures::qr_png("from home", 300)).unwrap();
    let (mut rt, _board) = home_with(Some(ClipboardContent::default().with_image(image)));
    click(&mut rt, "home-paste-button");
    wait_for(&mut rt, |s| s.smart_paste.pasted.is_some());
    assert!(tree(&rt).contains("an image, 300 × 300 pixels"));
    assert_eq!(suggested(&rt), [("qr", true)]);
    click(&mut rt, "home-suggestion-qr-open");
    wait_for(&mut rt, |s| s.qr.opened.is_some());
    assert_eq!(rt.state.qr.mode, crate::tools::qr::Mode::Read);
    assert_eq!(
        rt.state.qr.opened.as_ref().unwrap().found,
        vec!["from home".to_owned()]
    );
}

// The clipboard is read only on paste.

#[test]
fn home_reads_the_clipboard_only_on_paste() {
    // No clipboard is attached, so every read waits here to be counted.
    let mut rt = runtime(false);
    click(&mut rt, "nav-settings");
    click(&mut rt, "nav-home");
    rt.window_focus(false);
    rt.frame(0.1);
    rt.window_focus(true);
    rt.frame(0.1);
    assert!(
        rt.take_clipboard_read_requests().is_empty(),
        "opening or refocusing Home reads nothing"
    );
    assert!(rt.state.smart_paste.pasted.is_none());
    click(&mut rt, "home-paste-button");
    assert_eq!(
        rt.take_clipboard_read_requests().len(),
        1,
        "Paste reads it once"
    );
}

#[test]
fn pasted_text_is_never_saved() {
    let dir = crate::prefs::tests::TempDir::new();
    let store = crate::prefs::Store::at(dir.file());
    let path = store
        .path()
        .map(std::path::PathBuf::from)
        .expect("a file-backed store");
    let state = State::from_saved(store.load(), store);
    let mut rt = runtime_with(state, crate::WINDOW, false);
    pasted(&mut rt, token());
    click(&mut rt, "home-suggestion-jwt-open");
    rt.state.go_at(Page::Tool(tool("password")), 1);
    rt.frame(0.1);
    assert!(!rt.state.password.passwords.is_empty());
    rt.state.on_close();
    let saved = std::fs::read_to_string(path).unwrap();
    assert!(saved.contains("jwt"), "the visit was saved");
    let token = TOKEN.trim();
    for part in token.split('.') {
        assert!(
            !saved.contains(&part[..part.len().min(16)]),
            "no part of the token is saved"
        );
    }
    for password in &rt.state.password.passwords {
        assert!(
            !saved.contains(password.as_str()),
            "no generated password is saved"
        );
    }
}

// Every tool is built.

#[test]
fn every_tool_opens_its_own_page() {
    assert_eq!(swiss_core::catalog::TOOLS.len(), 20);
    for t in swiss_core::catalog::TOOLS.iter() {
        let rt = crate::tests::tool_page(t.id, |_| {});
        let shown = tree(&rt);
        assert!(
            !shown.contains("later build"),
            "{} shows the not-built note",
            t.id
        );
        assert!(shown.contains(t.name), "{} shows its name", t.id);
        assert!(rt.find("not-built").is_none());
    }
}

/// Pastes `text` on Home, checks that `id` is the best match, and opens it.
fn opened(state: State, id: &str, text: &str) -> Runtime<State> {
    let mut rt = runtime_with(state, crate::WINDOW, false);
    pasted(&mut rt, ClipboardContent::new(text));
    assert_eq!(suggested(&rt)[0], (id, true), "{text}");
    click(&mut rt, &format!("home-suggestion-{id}-open"));
    assert_eq!(rt.state.page, Page::Tool(tool(id)));
    rt
}

#[test]
fn open_string_escape() {
    let rt = opened(State::default(), "escape", r#""a\nb \"c\"""#);
    assert_eq!(rt.state.escape.output(), Some("a\nb \"c\""));
}

#[test]
fn open_xml() {
    let rt = opened(State::default(), "xml", "<a><b>x &amp; y</b></a>");
    assert_eq!(rt.state.xml.output(), Some("<a>\n  <b>x &amp; y</b>\n</a>"));
}

#[test]
fn open_a_query_keeps_the_dialect() {
    use swiss_core::sql::Dialect;
    let mut state = State::default();
    state
        .sql
        .set_options(|o| o.format.dialect = Dialect::PostgreSql);
    let rt = opened(state, "sql", "SELECT id FROM users WHERE id = 1");
    assert_eq!(rt.state.sql.options.format.dialect, Dialect::PostgreSql);
    assert_eq!(
        rt.state.sql.output(),
        Some("SELECT\n  id\nFROM\n  users\nWHERE\n  id = 1")
    );
}

#[test]
fn open_an_sp_executesql_call_expands_it() {
    let mut state = State::default();
    state.sql.set_options(|o| o.expand = false);
    let rt = opened(
        state,
        "sql",
        "exec sp_executesql N'SELECT * FROM Users WHERE Id = @id',N'@id int',@id=5",
    );
    let output = rt.state.sql.output().unwrap();
    assert!(output.contains("@id int = 5"), "{output}");
    assert!(!output.contains("sp_executesql"), "{output}");
}

fn converted(c: &crate::tools::csv_json::CsvJson) -> &str {
    match &c.outcome {
        crate::tools::csv_json::Outcome::Done { converted, .. } => &converted.text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn open_a_csv_export() {
    let rt = opened(State::default(), "csv-json", "id,name\n1,Ann\n2,Bo");
    let c = &rt.state.csv_json;
    assert_eq!(c.input.edit.text, "id,name\n1,Ann\n2,Bo");
    assert!(converted(c).contains("\"name\": \"Ann\""));
}

#[test]
fn open_an_array_of_objects_as_a_table() {
    use crate::tools::csv_json::View;
    let text = r#"[{"id": 1, "name": "Ann"}, {"id": 2, "name": "Bo"}]"#;
    let mut rt = runtime_with(State::default(), crate::WINDOW, false);
    pasted(&mut rt, ClipboardContent::new(text));
    assert_eq!(
        suggested(&rt),
        [("json", true), ("json-yaml", false), ("csv-json", false)]
    );
    click(&mut rt, "home-suggestion-csv-json-open");
    let c = &rt.state.csv_json;
    assert_eq!(c.view, View::Table);
    assert_eq!(converted(c), "id,name\r\n1,Ann\r\n2,Bo\r\n");
    assert!(tree(&rt).contains("Ann"));
}

#[test]
fn open_a_token_with_no_signature() {
    let two: Vec<&str> = TOKEN.trim().split('.').take(2).collect();
    let rt = opened(State::default(), "jwt", &two.join("."));
    assert!(tree(&rt).contains("No signature"));
}
