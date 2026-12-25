use super::*;
use crate::State;
use crate::tests::{TempDir, click, tool_page, tree, typed, wait_for};

const ORIGINAL: &str = "{\n  \"Logging\": {\n    \"LogLevel\": {\n      \"Default\": \"Information\",\n    }\n  }\n}\n";
const CHANGED: &str =
    "{\n  \"Logging\": {\n    \"LogLevel\": {\n      \"Default\": \"Debug\",\n    }\n  }\n}\n";

fn with(original: &str, changed: &str) -> rune::Runtime<State> {
    tool_page("compare", |s| {
        s.compare.set_text(Which::Original, original);
        s.compare.set_text(Which::Changed, changed);
    })
}

fn summary(rt: &rune::Runtime<State>) -> String {
    match &rt.state.compare.outcome {
        Outcome::Done { summary, .. } => summary.clone(),
        other => panic!("not compared: {other:?}"),
    }
}

#[test]
fn defaults() {
    let rt = tool_page("compare", |_| {});
    let c = &rt.state.compare;
    assert_eq!(c.layout, Layout::SideBySide);
    assert_eq!(c.ignore, Ignore::default());
    assert!(tree(&rt).contains("Paste, type or open two texts to see what changed"));
    assert!(rt.find("compare-original-paste").is_some());
    assert!(rt.find("compare-changed-open").is_some());
}

#[test]
fn one_changed_line_updates_as_you_type() {
    let mut rt = with(ORIGINAL, "");
    click(&mut rt, "compare-changed");
    typed(&mut rt, "x");
    rt.frame(0.1);
    assert!(summary(&rt).contains("removed"));
    rt.state.compare.set_text(Which::Changed, CHANGED);
    rt.frame(0.1);
    assert_eq!(summary(&rt), "1 changed");
    assert!(tree(&rt).contains("1 changed"));
    assert!(rt.find("compare-diff-side-by-side").is_some());
}

#[test]
fn identical() {
    let rt = with(ORIGINAL, ORIGINAL);
    assert_eq!(summary(&rt), "No differences");
    assert!(tree(&rt).contains("No differences"));
}

#[test]
fn inline_layout() {
    let mut rt = with(ORIGINAL, CHANGED);
    click(&mut rt, "compare-layout-inline");
    assert_eq!(rt.state.compare.layout, Layout::Inline);
    assert!(rt.find("compare-diff-inline").is_some());
    assert!(rt.find("compare-diff-side-by-side").is_none());
}

#[test]
fn narrow_windows_use_inline() {
    let mut state = State::default();
    state.go_at(crate::state::Page::Tool(crate::tests::tool("compare")), 0);
    state.compare.set_text(Which::Original, ORIGINAL);
    state.compare.set_text(Which::Changed, CHANGED);
    let mut rt = crate::tests::runtime_with(state, (640.0, 720.0), false);
    rt.frame(0.1);
    assert_eq!(rt.state.compare.layout, Layout::SideBySide);
    assert!(rt.find("compare-diff-inline").is_some());
}

#[test]
fn ignore_whitespace_and_case() {
    let mut rt = with("a = 1\nRegion\n", "a  =  1  \nregion\n");
    assert_eq!(summary(&rt), "2 changed");
    click(&mut rt, "compare-ignore-whitespace");
    assert_eq!(summary(&rt), "1 changed");
    click(&mut rt, "compare-ignore-case");
    assert_eq!(summary(&rt), "No differences");
}

#[test]
fn swap_sides() {
    let mut rt = with("a\n", "a\nb\n");
    assert_eq!(summary(&rt), "1 added");
    rt.state.compare.original.file = Some("old.txt".into());
    click(&mut rt, "compare-swap");
    let c = &rt.state.compare;
    assert_eq!(c.original.edit.text, "a\nb\n");
    assert_eq!(c.changed.edit.text, "a\n");
    assert_eq!(c.original.label(Which::Original), "Original · pasted");
    assert_eq!(c.changed.label(Which::Changed), "Changed · old.txt");
    assert_eq!(summary(&rt), "1 removed");
}

#[test]
fn open_a_file() {
    let dir = TempDir::new("compare-open");
    let path = dir.0.join("appsettings.json");
    std::fs::write(&path, ORIGINAL).unwrap();
    let mut rt = tool_page("compare", |_| {});
    click(&mut rt, "compare-original-open");
    rt.resolve_file_dialog(Some(path)).unwrap();
    wait_for(&mut rt, |s| s.compare.original.file.is_some());
    assert_eq!(rt.state.compare.original.edit.text, ORIGINAL);
    assert!(tree(&rt).contains("Original · appsettings.json"));
}

#[test]
fn dropping_a_binary_file_keeps_the_text() {
    let dir = TempDir::new("compare-drop");
    let path = dir.0.join("logo.png");
    std::fs::write(
        &path,
        [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0xFF,
        ],
    )
    .unwrap();
    let mut rt = with(ORIGINAL, CHANGED);
    let at = rt.find("compare-changed-card");
    rt.drop_files(vec![path], at);
    wait_for(&mut rt, |s| s.compare.changed.error.is_some());
    assert_eq!(
        rt.state.compare.changed.error.as_deref(),
        Some("logo.png is not text. Only UTF-8 text files can be compared.")
    );
    assert_eq!(rt.state.compare.changed.edit.text, CHANGED);
    assert!(tree(&rt).contains("logo.png is not text"));
}

#[test]
fn large_files_are_refused() {
    let dir = TempDir::new("compare-large");
    let path = dir.0.join("big.log");
    std::fs::write(&path, vec![b'a'; 10 * 1024 * 1024 + 1]).unwrap();
    let mut rt = with("keep", "");
    rt.state.compare.load_path(Which::Original, &path);
    rt.frame(0.1);
    assert_eq!(
        rt.state.compare.original.error.as_deref(),
        Some("big.log is larger than 10 MB. Files up to 10 MB can be compared.")
    );
    assert_eq!(rt.state.compare.original.edit.text, "keep");
}

#[test]
fn large_texts_compare_in_the_background() {
    let old: String = (0..50_000).map(|i| format!("line {i}\n")).collect();
    let new = old.replace("line 25000\n", "line 25000 changed\n");
    let mut rt = with(&old, &new);
    assert_eq!(rt.state.compare.outcome, Outcome::Working);
    assert!(tree(&rt).contains("Comparing…"));
    wait_for(&mut rt, |s| {
        matches!(s.compare.outcome, Outcome::Done { .. })
    });
    assert_eq!(summary(&rt), "1 changed");
}
