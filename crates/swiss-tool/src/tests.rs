//! Headless tests of the app shell: navigation, the pages, search, settings and the theme.

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use swiss_core::catalog::{self, Tool};

use super::*;
use crate::state::Page;
use crate::theme::ThemeSetting;

pub(crate) fn tool(id: &str) -> &'static Tool {
    catalog::find(id).unwrap()
}

/// A runtime of the real app (with its window-wide keys and background hooks) over `state`.
pub(crate) fn runtime_with(state: State, size: (f32, f32), dark: bool) -> Runtime<State> {
    let env = Env {
        system_dark: dark,
        scale: 1.0,
    };
    let mut rt = app().with_state(state).headless_runtime(size, env);
    rt.frame(0.0);
    rt
}

/// A folder under the system temp folder, removed when dropped.
pub(crate) struct TempDir(pub std::path::PathBuf);

impl TempDir {
    pub fn new(name: &str) -> TempDir {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("swiss-tool-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs frames until `done` holds, failing after ten seconds.
pub(crate) fn wait_for(rt: &mut Runtime<State>, done: impl Fn(&State) -> bool) {
    let start = std::time::Instant::now();
    while !done(&rt.state) {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(10),
            "timed out"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        rt.frame(0.016);
    }
}

/// Opens the tool with this ID in a runtime, after `prepare`.
pub(crate) fn tool_page(id: &str, prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(Page::Tool(tool(id)), 0);
    prepare(&mut state);
    runtime_with(state, WINDOW, false)
}

/// The text shown in the element with this key.
pub(crate) fn shown(rt: &Runtime<State>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.accessible_name)
        .unwrap_or_else(|| panic!("{key} is on screen"))
}

/// The accessibility tree as one string, for "is this said anywhere" checks.
pub(crate) fn tree(rt: &Runtime<State>) -> String {
    rt.accessibility_json().to_string()
}

/// What `act` puts on the clipboard.
pub(crate) fn copied_by(rt: &mut Runtime<State>, act: impl FnOnce(&mut Runtime<State>)) -> String {
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    act(rt);
    for _ in 0..5 {
        rt.frame(0.016);
    }
    board
        .text()
        .as_deref()
        .map(String::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn runtime(dark: bool) -> Runtime<State> {
    runtime_with(State::default(), WINDOW, dark)
}

pub(crate) fn click(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
}

/// Clicks the element with this role and accessible name.
pub(crate) fn click_named(rt: &mut Runtime<State>, role: &str, name: &str) {
    let el = rt
        .elements()
        .into_iter()
        .find(|e| e.role == role && e.accessible_name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("a {role} named {name}"));
    let [x, y, w, h] = el.rect;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    rt.pointer_down(cx, cy);
    rt.pointer_up(cx, cy);
    rt.frame(1.0);
}

pub(crate) fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(0.016);
}

fn ctrl() -> Mods {
    Mods {
        ctrl: true,
        ..Mods::default()
    }
}

pub(crate) fn typed(rt: &mut Runtime<State>, text: &str) {
    press(rt, Key::Text(text.into()), Mods::default());
}

fn label_of(rt: &Runtime<State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.accessible_name)
}

fn theme_shown(rt: &Runtime<State>) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("app"))
        .and_then(|e| e.test_id)
        .unwrap()
}

/// The key of the focused element.
pub(crate) fn focused(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .map(|e| e.key.unwrap_or(e.path))
}

/// Presses Tab until `key` has focus.
pub(crate) fn tab_to(rt: &mut Runtime<State>, key: &str) {
    for _ in 0..60 {
        if focused(rt).as_deref() == Some(key) {
            return;
        }
        press(rt, Key::Tab, Mods::default());
    }
    panic!("Tab never reached {key} (stuck on {:?})", focused(rt));
}

// Theme.

#[test]
fn windows_dark_mode_is_followed_only_on_system() {
    let mut rt = runtime(false);
    assert_eq!(theme_shown(&rt), "theme-light");
    rt.set_system_dark(true);
    rt.frame(0.016);
    assert_eq!(theme_shown(&rt), "theme-dark");

    rt.update(|s, tx| s.set_theme(ThemeSetting::Light, tx));
    rt.frame(0.016);
    assert_eq!(
        theme_shown(&rt),
        "theme-light",
        "an override ignores Windows"
    );
    rt.set_system_dark(false);
    rt.set_system_dark(true);
    rt.frame(0.016);
    assert_eq!(theme_shown(&rt), "theme-light");
}

// Navigation.

#[test]
fn starts_on_home() {
    let rt = runtime(false);
    assert_eq!(rt.state.page, Page::Home);
    assert!(rt.find("home").is_some());
}

#[test]
fn opening_a_group_then_a_tool_shows_its_page() {
    let mut rt = runtime(false);
    assert!(rt.find("tool-certificate").is_none(), "groups start closed");
    click(&mut rt, "group-security");
    click(&mut rt, "tool-certificate");
    assert_eq!(rt.state.page, Page::Tool(tool("certificate")));
    assert_eq!(rt.state.history.recent()[0].tool.id, "certificate");
}

#[test]
fn recent_tools_are_newest_first_and_open_their_group() {
    let mut s = State::default();
    s.go_at(Page::Tool(tool("hash")), 10);
    s.go_at(Page::Tool(tool("base64")), 20);
    s.go_at(Page::Tool(tool("hash")), 30);
    let ids: Vec<&str> = s.history.recent().iter().map(|v| v.tool.id).collect();
    assert_eq!(ids, ["hash", "base64"]);
    assert!(s.is_group_open(tool("hash").group));
    assert!(s.is_group_open(tool("base64").group));
}

#[test]
fn the_sidebar_exposes_the_current_page_and_open_groups() {
    let mut rt = runtime(false);
    click(&mut rt, "group-encode-decode");
    click(&mut rt, "tool-base64");
    let tree = rt.accessibility_json().to_string();
    assert!(
        tree.contains("\"current\""),
        "the current page is marked: {tree:.0}"
    );
    let base64 = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("tool-base64"))
        .unwrap();
    assert_eq!(base64.accessible_name.as_deref(), Some("Base64"));
    assert!(tree.contains("\"expanded\""));
}

#[test]
fn the_star_toggles_the_favourite_and_its_label() {
    let mut rt = runtime(false);
    rt.update(|s, tx| s.open_tool("hash", tx));
    rt.frame(0.016);
    assert!(rt.find("hash").is_some(), "Hash shows its page");
    assert_eq!(
        label_of(&rt, "favourite").as_deref(),
        Some("Add to favourites")
    );
    click(&mut rt, "favourite");
    assert!(rt.state.history.is_favourite(tool("hash")));
    assert_eq!(
        label_of(&rt, "favourite").as_deref(),
        Some("Remove from favourites")
    );
}

#[test]
fn home_shows_first_run_then_favourites_and_recent() {
    let mut rt = runtime(false);
    assert!(rt.find("home-favourites-empty").is_some());
    assert!(rt.find("home-recent-empty").is_some());

    rt.update(|s, _| {
        s.go_at(Page::Tool(tool("jwt")), 100);
        s.toggle_favourite(tool("base64"));
        s.go_at(Page::Home, 100);
    });
    rt.frame(0.016);
    assert!(rt.find("home-recent-jwt").is_some());
    click(&mut rt, "home-favourite-base64");
    assert_eq!(rt.state.page, Page::Tool(tool("base64")));
}

#[test]
fn removing_a_favourite_shows_everywhere() {
    let mut rt = runtime(false);
    rt.update(|s, tx| {
        s.toggle_favourite(tool("jwt"));
        s.go(Page::Favourites, tx);
    });
    rt.frame(0.016);
    click(&mut rt, "remove-favourite-jwt");
    assert!(!rt.state.history.is_favourite(tool("jwt")));
    assert!(rt.find("favourites-empty").is_some());
    click(&mut rt, "nav-home");
    assert!(rt.find("home-favourite-jwt").is_none());
}

#[test]
fn recent_keeps_ten_tools() {
    let mut s = State::default();
    for (i, t) in catalog::TOOLS.iter().enumerate() {
        s.go_at(Page::Tool(t), i as i64);
    }
    assert_eq!(s.history.recent().len(), 10);
    assert_eq!(
        s.history.recent()[0].tool.id,
        catalog::TOOLS.last().unwrap().id
    );
}

#[test]
fn base64_opens_with_tab_and_enter_alone() {
    let mut rt = runtime(false);
    tab_to(&mut rt, "group-encode-decode");
    press(&mut rt, Key::Enter, Mods::default());
    tab_to(&mut rt, "tool-base64");
    press(&mut rt, Key::Enter, Mods::default());
    assert_eq!(rt.state.page, Page::Tool(tool("base64")));
}

#[test]
fn ctrl_comma_opens_settings() {
    let mut rt = runtime(false);
    press(&mut rt, Key::Text(",".into()), ctrl());
    assert_eq!(rt.state.page, Page::Settings);
}

#[test]
fn narrow_windows_hide_the_sidebar_behind_a_button() {
    let mut rt = runtime_with(State::default(), (700.0, 600.0), false);
    assert!(rt.find("nav-home").is_none(), "the sidebar is hidden");
    assert_eq!(
        label_of(&rt, "show-navigation").as_deref(),
        Some("Show navigation")
    );
    click(&mut rt, "show-navigation");
    assert!(rt.find("nav-drawer").is_some());
    click(&mut rt, "nav-settings");
    assert_eq!(rt.state.page, Page::Settings);
    assert!(
        rt.find("nav-drawer").is_none(),
        "choosing a page hides it again"
    );
}

// Search.

fn result_names(rt: &Runtime<State>) -> Vec<String> {
    let mut rows: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("result-")))
        .collect();
    rows.sort_by(|a, b| a.rect[1].total_cmp(&b.rect[1]));
    rows.into_iter().filter_map(|e| e.accessible_name).collect()
}

#[test]
fn search_lists_tools_and_actions_and_filters_as_you_type() {
    let mut rt = runtime(false);
    press(&mut rt, Key::Text("k".into()), ctrl());
    let tree = rt.accessibility_json().to_string();
    assert!(tree.contains("\"Search\""), "the dialog is labelled");
    assert!(rt.find("search-tab-favourites").is_some());
    assert!(!result_names(&rt).is_empty());

    typed(&mut rt, "base");
    let names = result_names(&rt);
    assert!(
        names[0].starts_with("Base64"),
        "Base64 comes first: {names:?}"
    );
}

#[test]
fn the_favourites_tab_lists_only_favourites() {
    let mut s = State::default();
    s.toggle_favourite(tool("qr"));
    let mut rt = runtime_with(s, WINDOW, false);
    press(&mut rt, Key::Text("k".into()), ctrl());
    click(&mut rt, "search-tab-favourites");
    let names = result_names(&rt);
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].starts_with("QR"));
}

#[test]
fn ctrl_k_in_a_field_opens_search_without_typing_and_esc_returns() {
    let mut rt = runtime(false);
    rt.update(|s, tx| s.open_tool("base64", tx));
    rt.frame(0.016);
    click(&mut rt, "base64-input");
    let field = focused(&rt);
    typed(&mut rt, "ab");
    press(&mut rt, Key::Text("k".into()), ctrl());
    assert!(rt.state.search.is_some());
    assert_eq!(rt.state.base64.input.text, "ab", "no k was typed");
    press(&mut rt, Key::Escape, Mods::default());
    assert!(rt.state.search.is_none());
    assert_eq!(focused(&rt), field, "focus went back to the input");

    press(&mut rt, Key::Text("k".into()), ctrl());
    press(&mut rt, Key::Text("k".into()), ctrl());
    assert!(rt.state.search.is_none(), "Ctrl+K toggles");
}

#[test]
fn down_then_enter_opens_the_second_result() {
    let mut rt = runtime(false);
    press(&mut rt, Key::Text("k".into()), ctrl());
    typed(&mut rt, "co");
    let second = result_names(&rt)[1].clone();
    press(&mut rt, Key::Down, Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.search.is_none());
    match rt.state.page {
        Page::Tool(t) => assert!(second.starts_with(t.name), "{second} opened {}", t.name),
        other => panic!("{second} should open a tool, got {other:?}"),
    }
}

#[test]
fn fav_then_enter_toggles_the_open_tools_favourite() {
    let mut rt = runtime(false);
    rt.update(|s, tx| s.open_tool("base64", tx));
    rt.frame(0.016);
    press(&mut rt, Key::Text("k".into()), ctrl());
    typed(&mut rt, "fav");
    press(&mut rt, Key::Enter, Mods::default());
    assert!(rt.state.history.is_favourite(tool("base64")));
    assert!(rt.state.search.is_none());
}

#[test]
fn clicking_outside_closes_search_without_touching_the_page() {
    let mut rt = runtime(false);
    press(&mut rt, Key::Text("k".into()), ctrl());
    // The bottom-left corner: the sidebar's empty space under the scrim.
    let (x, y) = (20.0, WINDOW.1 - 20.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0);
    assert!(rt.state.search.is_none());
    assert_eq!(rt.state.page, Page::Home);
}

#[test]
fn tab_stays_inside_search() {
    let mut rt = runtime(false);
    press(&mut rt, Key::Text("k".into()), ctrl());
    for _ in 0..20 {
        press(&mut rt, Key::Tab, Mods::default());
        let focused = focused(&rt).unwrap_or_default();
        assert!(
            focused.starts_with("search"),
            "focus left search for {focused}"
        );
    }
}

// Settings.

#[test]
fn choosing_dark_switches_at_once() {
    let mut rt = runtime(false);
    click(&mut rt, "nav-settings");
    click(&mut rt, "theme-select-trigger");
    click_named(&mut rt, "option", "Dark");
    assert_eq!(rt.state.theme, ThemeSetting::Dark);
    assert_eq!(theme_shown(&rt), "theme-dark");
}

#[test]
fn clear_copied_secrets_defaults_to_thirty_seconds_and_saves_a_choice() {
    use crate::secrets::ClearAfter;
    let dir = crate::prefs::tests::TempDir::new();
    let store = crate::prefs::Store::at(dir.file());
    let mut s = State::from_saved(store.load(), store);
    s.go_at(Page::Settings, 0);
    let mut rt = runtime_with(s, WINDOW, false);
    let row = rt.accessibility_json().to_string();
    assert!(row.contains("After 30 seconds"), "the default is shown");
    click(&mut rt, "clear-secrets-select-trigger");
    click_named(&mut rt, "option", "After 10 seconds");
    assert_eq!(rt.state.clear_secrets_after, ClearAfter::TenSeconds);
    let saved = crate::prefs::Store::at(dir.file()).load();
    assert_eq!(saved.clear_secrets_after, ClearAfter::TenSeconds);
}

#[test]
fn clear_history_keeps_favourites() {
    let mut s = State::default();
    s.go_at(Page::Tool(tool("jwt")), 1);
    s.toggle_favourite(tool("jwt"));
    s.go_at(Page::Settings, 2);
    let mut rt = runtime_with(s, WINDOW, false);
    click(&mut rt, "clear-history");
    assert!(rt.state.history.recent().is_empty());
    assert!(rt.state.history.is_favourite(tool("jwt")));
    let tree = rt.accessibility_json().to_string();
    assert!(tree.contains("History cleared"));
    let clear = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("clear-history"))
        .unwrap();
    assert!(clear.disabled, "nothing left to clear");
}

// Opening a tool with content (smart paste's hand-over).

#[test]
fn opening_a_tool_with_content_records_it_and_shows_its_page() {
    use crate::handoff::Handoff;
    use crate::tools::base64::{Direction, Output};

    let mut state = State::default();
    state.base64.set_text("hello");
    state.open_with_at(tool("base64"), Handoff::text("Zm9vYmFy"), 100);
    assert_eq!(state.page, Page::Tool(tool("base64")));
    assert_eq!(state.history.recent()[0].tool.id, "base64");
    assert_eq!(state.base64.direction, Direction::Decode);
    assert_eq!(
        state.base64.input.text, "Zm9vYmFy",
        "replaces the earlier input"
    );
    assert!(matches!(&state.base64.output, Output::Ready(done) if done.text() == Some("foobar")));

    let rt = runtime_with(state, WINDOW, false);
    assert!(
        rt.find("base64-input").is_some(),
        "the Base64 page is shown"
    );
    assert!(rt.find("nav-home").is_some());
}

#[test]
fn base64_takes_url_safe_text_in_the_url_safe_alphabet() {
    use crate::handoff::Handoff;
    use swiss_core::base64::Alphabet;

    let mut state = State::default();
    state.open_with_at(tool("base64"), Handoff::text("-_8"), 100);
    assert_eq!(state.base64.alphabet, Alphabet::UrlSafe);
}
