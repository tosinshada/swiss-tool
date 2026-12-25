//! The accessibility sweep: every design scene, in light and dark, checked against Rune's
//! WCAG 2.2 AA audit and the app's own rules (see the `app/accessibility` spec).

use rune::{A11yAuditOptions, A11yIssue, Runtime};

use crate::scenes::SCENES;
use crate::tests::runtime_with;
use crate::{State, WINDOW};

/// The window size each scene is drawn at, as in `scripts/render-scenes.ps1`.
fn scene_size(name: &str) -> (f32, f32) {
    match name {
        "base64-narrow" => (700.0, 600.0),
        _ => WINDOW,
    }
}

/// A runtime showing the scene `name`, settled.
pub(crate) fn scene(name: &str, dark: bool) -> Runtime<State> {
    let (_, prepare) = SCENES
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no scene {name}"));
    let mut state = State::default();
    prepare(&mut state);
    let mut rt = runtime_with(state, scene_size(name), dark);
    for _ in 0..3 {
        rt.frame(0.016);
    }
    rt
}

/// Every scene, light then dark.
fn every_scene() -> impl Iterator<Item = (&'static str, bool)> {
    SCENES
        .iter()
        .flat_map(|(name, _)| [(*name, false), (*name, true)])
}

fn describe(name: &str, dark: bool, issue: &A11yIssue) -> String {
    let theme = if dark { "dark" } else { "light" };
    format!(
        "{name} ({theme}): {:?} on {} {:?}: {}",
        issue.rule, issue.role, issue.key, issue.detail
    )
}

/// Rune's audit and the app's own rules, on every scene in both themes. One pass, so each scene
/// is drawn once.
#[test]
fn every_scene_passes_the_audit_and_the_app_rules() {
    let options = A11yAuditOptions::all();
    let mut failures = Vec::new();
    for (name, dark) in every_scene() {
        let rt = scene(name, dark);
        failures.extend(
            rt.a11y_audit_with(&options)
                .iter()
                .map(|issue| describe(name, dark, issue)),
        );
        let theme = if dark { "dark" } else { "light" };
        failures.extend(
            app_rule_failures(&rt)
                .into_iter()
                .map(|f| format!("{name} ({theme}): {f}")),
        );
    }
    assert!(
        failures.is_empty(),
        "{} accessibility issues:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Every node of the accessibility tree, depth first.
fn nodes(tree: &rune::rune_json::Value) -> Vec<&rune::rune_json::Value> {
    let mut out = vec![tree];
    let mut i = 0;
    while i < out.len() {
        if let Some(children) = out[i].get("children").and_then(|c| c.as_array()) {
            out.extend(children.iter());
        }
        i += 1;
    }
    out
}

fn field<'a>(node: &'a rune::rune_json::Value, name: &str) -> Option<&'a str> {
    node.get(name).and_then(|v| v.as_str())
}

fn has_state(node: &rune::rune_json::Value, state: &str) -> bool {
    node.get("states")
        .and_then(|s| s.as_array())
        .is_some_and(|s| s.iter().any(|v| v.as_str() == Some(state)))
}

fn has_action(node: &rune::rune_json::Value, action: &str) -> bool {
    node.get("actions")
        .and_then(|s| s.as_array())
        .is_some_and(|s| s.iter().any(|v| v.as_str() == Some(action)))
}

/// Controls a user can press or type into.
fn is_control(node: &rune::rune_json::Value) -> bool {
    has_action(node, "click") || has_action(node, "focus")
}

/// What is wrong with one scene beyond Rune's audit: controls on the same page that share a
/// name, and controls that hide their state.
fn app_rule_failures(rt: &Runtime<State>) -> Vec<String> {
    let tree = rt.accessibility_json();
    let all = nodes(&tree);
    let mut failures = Vec::new();

    // Same-named buttons, such as two "Copy" buttons, must say what they act on. Choices in
    // different groups may share a name ("Hex" for the output and for the key), because a
    // screen reader announces the group with them.
    let mut seen: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let buttons = all
        .iter()
        .filter(|n| is_control(n) && field(n, "role") == Some("button"));
    for node in buttons {
        if let Some(name) = field(node, "name") {
            let key = field(node, "key").unwrap_or("(no key)").to_owned();
            seen.entry(name.to_owned()).or_default().push(key);
        }
    }
    for (name, keys) in seen.into_iter().filter(|(_, keys)| keys.len() > 1) {
        failures.push(format!(
            "controls share the name {name:?}: {}",
            keys.join(", ")
        ));
    }

    // States: choices say whether they are chosen, and expanders whether they are open.
    for node in &all {
        let role = field(node, "role").unwrap_or("");
        let key = field(node, "key").unwrap_or("(no key)");
        let checkable = matches!(role, "radio-button" | "switch" | "check-box");
        if checkable && !has_state(node, "checked") && !has_state(node, "unchecked") {
            failures.push(format!("{role} {key} does not say whether it is checked"));
        }
        let expands = has_action(node, "expand") || has_action(node, "collapse");
        if expands && !has_state(node, "expanded") && !has_state(node, "collapsed") {
            failures.push(format!("{role} {key} does not say whether it is open"));
        }
    }
    failures
}

// Keyboard order.

/// Where one focus stop is: its id and its top-left corner in page coordinates (as if the page
/// were not scrolled), so scrolling while tabbing does not look like moving backwards.
#[derive(Clone, Debug, PartialEq)]
struct Stop {
    /// The tree path: unique, where keys may repeat (each editor holds an inner "input").
    id: String,
    /// The key, for messages.
    name: String,
    x: f32,
    y: f32,
    /// For a radio button or tab, its group (the parent's path): the whole group is one stop.
    group: Option<String>,
    /// Where it is in the window as it takes focus, to check it was scrolled into view.
    rect: [f32; 4],
}

fn stop_of(e: &rune::ElementInfo) -> Stop {
    let group = matches!(e.role, "radio" | "tab")
        .then(|| e.path.rsplit_once('/').map(|(parent, _)| parent.to_owned()))
        .flatten();
    Stop {
        id: e.path.clone(),
        name: e.key.clone().unwrap_or_else(|| e.path.clone()),
        x: e.rect[0] + e.scrolled[0],
        y: e.rect[1] + e.scrolled[1],
        group,
        rect: e.rect,
    }
}

/// Every element Tab should reach: focusable, enabled, not behind a dialog, and shown.
fn tab_stops(rt: &Runtime<State>) -> Vec<Stop> {
    rt.elements()
        .iter()
        .filter(|e| e.focusable && !e.disabled && !e.inert && !e.exiting && e.opacity > 0.0)
        .filter(|e| e.rect[2] > 0.0 && e.rect[3] > 0.0)
        .map(stop_of)
        .collect()
}

fn focused_stop(rt: &Runtime<State>) -> Option<Stop> {
    rt.elements().iter().find(|e| e.focused).map(stop_of)
}

/// Presses Tab (or Shift+Tab) until focus comes back to where the cycle started.
fn cycle(rt: &mut Runtime<State>, back: bool) -> Vec<Stop> {
    let mods = rune::Mods {
        shift: back,
        ..rune::Mods::default()
    };
    // A dialog opens with focus already inside it: the ring starts there, so its wrap back
    // to the start is not mistaken for a step backwards.
    let mut seen: Vec<Stop> = focused_stop(rt).into_iter().collect();
    for _ in 0..400 {
        crate::tests::press(rt, rune::Key::Tab, mods);
        rt.frame(0.016);
        let Some(stop) = focused_stop(rt) else { break };
        if seen.iter().any(|s| s.id == stop.id) {
            break;
        }
        seen.push(stop);
    }
    seen
}

/// The sidebar ends here; everything to the right is the page.
const SIDEBAR_EDGE: f32 = 248.0;

/// Steps that read backwards: up and to the left at once, inside the page. Moving down-left
/// (the next row) and up-right (the top of the next column of cards) are both reading order.
fn backward_steps(order: &[Stop]) -> Vec<String> {
    const SLACK: f32 = 8.0;
    order
        .windows(2)
        .filter(|w| w[0].x >= SIDEBAR_EDGE && w[1].x >= SIDEBAR_EDGE)
        .filter(|w| w[1].y < w[0].y - SLACK && w[1].x < w[0].x - SLACK)
        .map(|w| format!("{} -> {}", w[0].name, w[1].name))
        .collect()
}

/// Deliberate exceptions to reading order, by scene and step.
const ORDER_EXCEPTIONS: &[(&str, &str)] = &[];

fn tab_order_failures(name: &str) -> Vec<String> {
    let mut rt = scene(name, false);
    let expected = tab_stops(&rt);
    let forward = cycle(&mut rt, false);
    let mut failures = Vec::new();

    // Each control is in the window as it takes focus: a page scrolls to show it. A text box
    // taller than the window cannot fit, so it need only be on screen: its editor scrolls the
    // caret into view (`reveal_caret_on_focus`).
    let (w, h) = scene_size(name);
    const SLACK: f32 = 1.0;
    let hidden: Vec<String> = forward
        .iter()
        .filter(|s| {
            let [x, y, sw, sh] = s.rect;
            if sw > w || sh > h {
                return x + sw <= 0.0 || y + sh <= 0.0 || x >= w || y >= h;
            }
            x < -SLACK || y < -SLACK || x + sw > w + SLACK || y + sh > h + SLACK
        })
        .map(|s| format!("{} at {:?}", s.name, s.rect))
        .collect();
    if !hidden.is_empty() {
        failures.push(format!("focus is out of view on {}", hidden.join(", ")));
    }

    let reached: std::collections::HashSet<&str> = forward.iter().map(|s| s.id.as_str()).collect();
    // A radio group or tab strip is one stop: Tab reaches its chosen item and the arrow keys
    // move within it, so the group counts as reached when any of its items is.
    let mut skipped: Vec<String> = Vec::new();
    let mut groups: Vec<(String, Vec<&Stop>)> = Vec::new();
    for stop in &expected {
        match &stop.group {
            Some(g) => match groups.iter_mut().find(|(k, _)| k == g) {
                Some((_, items)) => items.push(stop),
                None => groups.push((g.clone(), vec![stop])),
            },
            None if !reached.contains(stop.id.as_str()) => skipped.push(stop.name.clone()),
            None => {}
        }
    }
    for (_, items) in &groups {
        if !items.iter().any(|s| reached.contains(s.id.as_str())) {
            let names: Vec<&str> = items.iter().map(|s| s.name.as_str()).collect();
            skipped.push(format!("the group {}", names.join("/")));
        }
    }
    if !skipped.is_empty() {
        failures.push(format!("Tab never reaches {}", skipped.join(", ")));
    }
    for step in backward_steps(&forward) {
        if !ORDER_EXCEPTIONS.contains(&(name, step.as_str())) {
            failures.push(format!("Tab goes backwards: {step}"));
        }
    }

    // Shift+Tab walks the same cycle the other way.
    let backward = cycle(&mut rt, true);
    let mut ids: Vec<&str> = forward.iter().map(|s| s.id.as_str()).collect();
    let mut back_ids: Vec<&str> = backward.iter().map(|s| s.id.as_str()).collect();
    ids.sort_unstable();
    back_ids.sort_unstable();
    if ids != back_ids {
        failures.push("Shift+Tab does not visit the same stops as Tab".to_owned());
    }
    failures
}

#[test]
fn tab_reaches_everything_in_reading_order_and_in_view() {
    let mut failures = Vec::new();
    for (name, _) in SCENES {
        failures.extend(
            tab_order_failures(name)
                .into_iter()
                .map(|f| format!("{name}: {f}")),
        );
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn hidden_private_keys_and_secrets_stay_out_of_the_tree() {
    for name in ["keys-rsa", "keys-secret"] {
        let rt = scene(name, false);
        assert!(!rt.state.keys.is_revealed(), "{name} starts hidden");
        let private = rt.state.keys.private_text().expect("a key was made");
        let tree = rt.accessibility_json().to_string();
        let body =
            |pem: &str| -> String { pem.lines().filter(|l| !l.starts_with("-----")).collect() };
        // An RSA private key holds the public modulus, which the public key card rightly
        // shows, so pieces that are also in the public key give nothing away.
        let public = rt
            .state
            .keys
            .made
            .as_ref()
            .map(|m| body(&m.public))
            .unwrap_or_default();
        // Any other 12 characters in a row of the private key would give part of it away.
        let private: Vec<char> = body(&private).chars().collect();
        assert!(private.len() >= 12, "{name}: a key body to look for");
        let mut checked = 0;
        for piece in private.chunks(12).filter(|c| c.len() == 12) {
            let piece: String = piece.iter().collect();
            if public.contains(&piece) {
                continue;
            }
            checked += 1;
            assert!(
                !tree.contains(&piece),
                "{name}: part of the private key ({piece}) is in the accessibility tree"
            );
        }
        assert!(checked > 0, "{name}: some of the private key is its own");
        assert!(
            tree.contains("Hidden"),
            "{name}: the Hidden status is there"
        );
    }
}

#[test]
fn images_are_described_by_what_they_show() {
    let tree = scene("base64-image", false)
        .accessibility_json()
        .to_string();
    assert!(
        tree.contains("Decoded PNG image, ") && tree.contains(" pixels"),
        "the Base64 preview gives its format and size"
    );
    let tree = scene("qr-make", false).accessibility_json().to_string();
    assert!(tree.contains("\"name\":\"QR code for https://"));
}

#[test]
fn text_compare_says_how_each_line_changed() {
    let tree = scene("compare-inline", false)
        .accessibility_json()
        .to_string();
    for word in ["\"name\":\"removed line ", "\"name\":\"added line "] {
        assert!(tree.contains(word), "a line announced as {word}");
    }
}

// Announcements: changes that happen away from focus are said politely.

fn said_politely(said: &[(String, rune::LiveRegion)], message: &str) -> bool {
    said.iter()
        .any(|(m, r)| m == message && matches!(r, rune::LiveRegion::Polite))
}

#[test]
fn clearing_history_is_announced() {
    let mut rt = scene("settings", false);
    rt.take_announcements();
    crate::tests::click(&mut rt, "clear-history");
    let said = rt.take_announcements();
    assert!(said_politely(&said, "History cleared"), "{said:?}");
}

#[test]
fn a_note_under_an_input_is_announced() {
    let board = rune::clipboard::memory();
    let mut rt = crate::tests::tool_page("base64", |_| {});
    rt.use_clipboard(&board);
    rt.take_announcements();
    crate::tests::click(&mut rt, "base64-paste");
    crate::tests::wait_for(&mut rt, |s| s.base64.note.is_some());
    let said = rt.take_announcements();
    assert!(
        said_politely(&said, "There is no text on the clipboard to paste."),
        "{said:?}"
    );
}

/// Rows that are live regions need a role: Rune leaves role-less rows out of the tree, and their
/// live region with them, so nothing would be said.
#[test]
fn live_rows_stay_in_the_tree() {
    for (name, key, says) in [
        ("hash-hmac-match", "hash-comparison", "Matches SHA-256."),
        ("compare-side-by-side", "compare-summary", "changed"),
    ] {
        let rt = scene(name, false);
        let tree = rt.accessibility_json();
        let all = nodes(&tree);
        let line = all
            .iter()
            .find(|n| field(n, "key") == Some(key))
            .unwrap_or_else(|| panic!("{key} is in the tree of {name}"));
        assert!(has_state(line, "live-polite"), "{line}");
        assert!(line.to_string().contains(says), "{line}");
    }
}

// Display scaling (design decision 3).

/// The scenes the scaling pass renders and checks: Home, Settings, search, one scene of each
/// tool page, and every dialog. `scripts/render-scenes.ps1 -Scale` renders the same list.
pub(crate) const SCALE_SCENES: &[&str] = &[
    "home-filled",
    "settings",
    "search-open",
    "base64-encode",
    "jwt-verified",
    "jwt-key-dialog",
    "jwt-create",
    "jwt-create-key-error",
    "cert-chain",
    "cert-password",
    "keys-rsa",
    "qr-make",
    "url-parts",
    "html-encode",
    "hash-hmac-match",
    "password-default",
    "json-format",
    "json-tree-search",
    "csv-table",
    "escape-json",
    "xml-format",
    "sql-executesql",
    "yaml-to-json",
    "timestamp-seconds",
    "number-base",
    "uuid-generate",
    "regex-groups",
    "compare-side-by-side",
];

/// A scene at a display scale and window size.
fn scene_scaled(name: &str, size: (f32, f32), scale: f32) -> Runtime<State> {
    let (_, prepare) = SCENES
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("no scene {name}"));
    let mut state = State::default();
    prepare(&mut state);
    let env = rune::Env {
        system_dark: false,
        scale,
    };
    let mut rt = crate::app().with_state(state).headless_runtime(size, env);
    for _ in 0..3 {
        rt.frame(0.016);
    }
    rt
}

/// Text that is shortened by design, as parts that its path holds, with where its full text is.
const CUT_ON_PURPOSE: &[&[&str]] = &[
    // Home's favourite cards clamp a tool's description; the tool's own page and the Tools
    // list show it whole, and the card's accessible name is the full text.
    &["home-favourite-"],
];

/// Text that does not fit: wider than its own box without wrapping or truncating on purpose,
/// or cut at the side by an ancestor that does not scroll sideways. Text below the fold of a
/// scrolling page is fine: scrolling reaches it.
fn clipped_text(rt: &Runtime<State>) -> Vec<String> {
    const SLACK: f32 = 1.0;
    let all = rt.elements();
    let scrolls_sideways = |mut i: Option<usize>| {
        while let Some(at) = i {
            if all[at].scroll_axes[0] {
                return true;
            }
            i = all[at].parent;
        }
        false
    };
    all.iter()
        .filter(|e| e.opacity > 0.0 && !e.exiting && e.rect[2] > 0.0)
        .filter_map(|e| {
            let size = e.text_size?;
            let name = e
                .key
                .clone()
                .or_else(|| e.text.clone())
                .unwrap_or_else(|| e.path.clone());
            let [x, _, w, _] = e.rect;
            let [vx, _, vw, vh] = e.visible;
            if !e.truncate && !e.wrap && size[0] > w + SLACK {
                return Some(format!("{name}: text {:.0} wide in a {w:.0} box", size[0]));
            }
            // Text that truncates on purpose may be cut only where its full text is shown
            // elsewhere (see `CUT_ON_PURPOSE`).
            if e.text_cut
                && !CUT_ON_PURPOSE
                    .iter()
                    .any(|parts| parts.iter().all(|p| e.path.contains(p)))
            {
                return Some(format!("{name}: cut short ({})", e.path));
            }
            let cut_sideways = vh > 0.0 && (vx > x + SLACK || vx + vw < x + w - SLACK);
            if cut_sideways && !scrolls_sideways(e.parent) {
                return Some(format!("{name}: cut at the side"));
            }
            None
        })
        .collect()
}

#[test]
fn no_text_is_clipped_at_200_percent() {
    let mut failures = Vec::new();
    for name in SCALE_SCENES {
        for size in [WINDOW, crate::MIN_WINDOW] {
            let rt = scene_scaled(name, size, 2.0);
            failures.extend(
                clipped_text(&rt)
                    .into_iter()
                    .map(|f| format!("{name} at {}x{}: {f}", size.0, size.1)),
            );
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
#[ignore = "prints the Tab order of one scene, for writing checks"]
fn dump_tab_order() {
    let name = std::env::var("SCENE").unwrap_or_else(|_| "settings".into());
    let mut rt = scene(&name, false);
    for e in rt.elements().iter().filter(|e| e.focusable) {
        println!(
            "stop {:?} role={} disabled={} rect={:?}",
            e.key, e.role, e.disabled, e.rect
        );
    }
    for s in cycle(&mut rt, false) {
        println!("tab {} ({:.0}, {:.0})", s.name, s.x, s.y);
    }
    for s in cycle(&mut rt, true) {
        println!("back {} ({:.0}, {:.0})", s.name, s.x, s.y);
    }
}

// Focus when pages, dialogs and search open and close.

fn enter(rt: &mut Runtime<State>) {
    crate::tests::press(rt, rune::Key::Enter, rune::Mods::default());
    rt.frame(0.1);
}

/// A page starts at its top: focus moves to its first control, with the focus ring when a key
/// opened the page, and the page's landmark carries its name for screen readers.
#[test]
fn an_opened_page_starts_at_its_top() {
    use crate::tests::{focused, tab_to, typed};
    let ring_on = |rt: &Runtime<State>, key: &str| {
        rt.elements()
            .iter()
            .any(|e| e.key.as_deref() == Some(key) && e.focused && e.focus_visible)
    };

    // From the sidebar. JWT's header holds Paste and Clear before the star.
    let mut rt = crate::tests::runtime(false);
    tab_to(&mut rt, "group-security");
    enter(&mut rt);
    tab_to(&mut rt, "tool-jwt");
    enter(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some("jwt-paste"));
    assert!(ring_on(&rt, "jwt-paste"));
    let tree = rt.accessibility_json();
    assert!(
        nodes(&tree)
            .iter()
            .any(|n| field(n, "key") == Some("page") && field(n, "name") == Some("JWT")),
        "the main landmark is named after the page"
    );

    // From search, which would otherwise hand focus back to the sidebar.
    let ctrl = rune::Mods {
        ctrl: true,
        ..rune::Mods::default()
    };
    crate::tests::press(&mut rt, rune::Key::Text("k".into()), ctrl);
    typed(&mut rt, "hash");
    enter(&mut rt);
    assert_eq!(focused(&rt).as_deref(), Some("favourite"));

    // From a Home card, with the mouse: focus moves without a ring.
    let mut s = State::default();
    s.toggle_favourite(crate::tests::tool("hash"));
    let mut rt = crate::tests::runtime_with(s, WINDOW, false);
    rt.frame(0.1);
    crate::tests::click(&mut rt, "home-favourite-hash");
    rt.frame(0.1);
    assert!(matches!(rt.state.page, crate::state::Page::Tool(t) if t.id == "hash"));
    assert_eq!(focused(&rt).as_deref(), Some("favourite"));
    assert!(!ring_on(&rt, "favourite"), "no ring after a click");
}

#[test]
fn closing_the_jwt_key_dialog_returns_focus_to_its_button() {
    use crate::tests::{focused, tab_to};
    let mut rt = crate::tests::tool_page("jwt", |_| {});
    tab_to(&mut rt, "jwt-key");
    enter(&mut rt);
    assert!(rt.state.jwt.dialog_open);
    crate::tests::press(&mut rt, rune::Key::Escape, rune::Mods::default());
    rt.frame(0.1);
    assert!(!rt.state.jwt.dialog_open);
    assert_eq!(focused(&rt).as_deref(), Some("jwt-key"));
}

#[test]
#[ignore = "prints the tree of one scene, for writing checks"]
fn dump_tree() {
    let name = std::env::var("SCENE").unwrap_or_else(|_| "settings".into());
    println!("{}", scene(&name, false).accessibility_json());
}
