use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use swiss_core::catalog::{self, Group};

use super::*;

/// A fresh, empty folder for one test, removed when dropped.
pub(crate) struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> TempDir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("swiss-tool-test-{}-{n}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub fn file(&self) -> PathBuf {
        self.0.join("prefs.json")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn tool(id: &str) -> &'static catalog::Tool {
    catalog::find(id).unwrap()
}

#[test]
fn settings_round_trip() {
    let dir = TempDir::new();
    let mut history = History::default();
    history.toggle_favourite(tool("jwt"));
    history.record_visit(tool("base64"), 100);
    history.record_visit(tool("hash"), 200);
    let placement = WindowPlacement {
        position: (40, 60),
        content_size: (1200, 800),
        scale: 1.5,
        maximized: true,
        restore: Some(((10, 20), (1000, 700))),
        ..WindowPlacement::default()
    };
    {
        let mut store = Store::at(dir.file());
        store.save_theme(ThemeSetting::Dark);
        store.save_clear_secrets_after(crate::secrets::ClearAfter::TwoMinutes);
        store.save_history(&history);
        store.save_open_groups(&[Group::Security, Group::Text]);
        store.save_sidebar_width(300.0);
        store.save_window(placement);
    }

    let saved = Store::at(dir.file()).load();
    assert_eq!(saved.theme, ThemeSetting::Dark);
    assert_eq!(
        saved.clear_secrets_after,
        crate::secrets::ClearAfter::TwoMinutes
    );
    assert_eq!(saved.history, history);
    assert_eq!(saved.open_groups, Some(vec![Group::Security, Group::Text]));
    assert_eq!(saved.sidebar_width, Some(300.0));
    let window = saved.window.unwrap();
    assert_eq!(window.position, (40, 60));
    assert_eq!(window.content_size, (1200, 800));
    assert!(window.maximized);
    assert_eq!(window.restore, Some(((10, 20), (1000, 700))));

    let text = std::fs::read_to_string(dir.file()).unwrap();
    assert!(
        text.contains("\"version\": 1") || text.contains("\"version\":1"),
        "{text}"
    );
}

#[test]
fn first_run_has_defaults() {
    let dir = TempDir::new();
    let saved = Store::at(dir.file()).load();
    assert_eq!(saved.theme, ThemeSetting::System);
    assert!(saved.history.favourites().is_empty());
    assert!(saved.history.recent().is_empty());
    assert_eq!(saved.open_groups, None);
    assert_eq!(saved.sidebar_width, None);
    assert!(saved.window.is_none());
    assert!(!dir.file().exists(), "reading must not create the file");
}

#[test]
fn damaged_file_is_kept_aside() {
    let dir = TempDir::new();
    std::fs::write(dir.file(), "{ this is not json").unwrap();

    let mut store = Store::at(dir.file());
    assert_eq!(store.load().theme, ThemeSetting::System);
    store.save_theme(ThemeSetting::Light);

    let kept: Vec<_> = std::fs::read_dir(&dir.0)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("prefs.bad-") && name.ends_with(".json"))
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(
        std::fs::read_to_string(dir.0.join(&kept[0])).unwrap(),
        "{ this is not json"
    );
    assert_eq!(Store::at(dir.file()).load().theme, ThemeSetting::Light);
}

#[test]
fn unknown_ids_and_bad_values_are_ignored() {
    let dir = TempDir::new();
    std::fs::write(
        dir.file(),
        r#"{
            "version": 1,
            "theme": "purple",
            "favourites": ["base64", "no-such-tool", "base64"],
            "recent": [["gone", 5], ["hash", 9]],
            "open_groups": ["text", "nope"],
            "sidebar_width": 9000
        }"#,
    )
    .unwrap();

    let saved = Store::at(dir.file()).load();
    assert_eq!(saved.theme, ThemeSetting::System);
    assert_eq!(saved.history.favourites(), &[tool("base64")]);
    assert_eq!(saved.history.recent().len(), 1);
    assert_eq!(saved.history.recent()[0].tool, tool("hash"));
    assert_eq!(saved.open_groups, Some(vec![Group::Text]));
    assert_eq!(saved.sidebar_width, Some(400.0));
}

#[test]
fn window_moves_are_written_at_most_once_a_second() {
    let dir = TempDir::new();
    let mut store = Store::at(dir.file());
    let at = |x| WindowPlacement {
        position: (x, 0),
        content_size: (800, 600),
        scale: 1.0,
        ..Default::default()
    };
    store.save_window(at(1));
    store.save_window(at(2));
    store.save_window(at(3));
    assert_eq!(
        Store::at(dir.file()).load().window.unwrap().position,
        (1, 0)
    );
    store.flush();
    assert_eq!(
        Store::at(dir.file()).load().window.unwrap().position,
        (3, 0)
    );
}

#[test]
fn a_step_3_file_without_the_secrets_setting_keeps_everything_else() {
    use crate::secrets::ClearAfter;
    let dir = TempDir::new();
    std::fs::write(
        dir.file(),
        r#"{"version": 1, "theme": "dark", "favourites": ["jwt"], "recent": [["base64", 100]]}"#,
    )
    .unwrap();
    let saved = Store::at(dir.file()).load();
    assert_eq!(saved.theme, ThemeSetting::Dark);
    assert_eq!(saved.history.favourites(), &[tool("jwt")]);
    assert_eq!(saved.clear_secrets_after, ClearAfter::ThirtySeconds);

    std::fs::write(dir.file(), r#"{"version": 1, "clear_secrets_after": "5m"}"#).unwrap();
    assert_eq!(
        Store::at(dir.file()).load().clear_secrets_after,
        ClearAfter::ThirtySeconds,
        "an unknown value loads as the default"
    );
}
