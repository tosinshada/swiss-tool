//! Saved settings: what the app remembers between runs.
//!
//! Only the theme, how long copied secrets stay on the clipboard, favourite and recent tool IDs, open groups, the sidebar width and the window
//! placement are saved. Nothing typed, pasted, opened or produced in a tool is ever written here.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rune::WindowPlacement;
use rune::prefs::Prefs;
use swiss_core::catalog::Group;
use swiss_core::history::History;

use crate::secrets::ClearAfter;
use crate::theme::ThemeSetting;

/// The settings folder under `%APPDATA%`.
pub const APP_ID: &str = "SwissTool";
const VERSION: u32 = 1;
/// At most one window placement write per this long while the window moves.
const PLACEMENT_INTERVAL: Duration = Duration::from_secs(1);

mod key {
    pub const VERSION: &str = "version";
    pub const THEME: &str = "theme";
    pub const CLEAR_SECRETS_AFTER: &str = "clear_secrets_after";
    pub const FAVOURITES: &str = "favourites";
    pub const RECENT: &str = "recent";
    pub const OPEN_GROUPS: &str = "open_groups";
    pub const SIDEBAR_WIDTH: &str = "sidebar_width";
    pub const WINDOW: &str = "window";
}

/// Window placement as saved: frame position, content size, scale, maximized, full screen, and
/// the frame a maximized window restores to.
type SavedPlacement = (
    (i32, i32),
    (u32, u32),
    f64,
    bool,
    bool,
    Option<((i32, i32), (u32, u32))>,
);

/// Everything read back at start-up.
#[derive(Clone, Debug, Default)]
pub struct Saved {
    pub theme: ThemeSetting,
    /// Missing (a file from before this setting) or unknown values load as the default.
    pub clear_secrets_after: ClearAfter,
    pub history: History,
    /// `None` on first run, when only the current tool's group opens.
    pub open_groups: Option<Vec<Group>>,
    pub sidebar_width: Option<f32>,
    pub window: Option<WindowPlacement>,
}

/// The settings file, or a stand-in that keeps nothing (tests, scenes and headless runs).
pub struct Store {
    prefs: Prefs,
    last_placement_write: Option<Instant>,
    pending_placement: Option<WindowPlacement>,
}

impl Store {
    /// `%APPDATA%\SwissTool\prefs.json`, with a damaged file kept aside as `prefs.bad-*.json`.
    pub fn open() -> Store {
        Store::from_prefs(Prefs::open(APP_ID))
    }

    /// A settings file at `path`, with a damaged file kept aside next to it.
    pub fn at(path: impl Into<PathBuf>) -> Store {
        Store::from_prefs(Prefs::at(path))
    }

    /// Settings that are never written anywhere.
    pub fn memory() -> Store {
        Store::from_prefs(Prefs::memory())
    }

    fn from_prefs(prefs: Prefs) -> Store {
        // Rune moves a file it cannot parse to `prefs.json.bad`, replacing any earlier one. Give
        // it a name of its own so no damaged file is ever lost.
        if let Some(path) = prefs.path() {
            keep_damaged_file(path);
        }
        Store {
            prefs,
            last_placement_write: None,
            pending_placement: None,
        }
    }

    /// The file this store writes, if it writes one.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn path(&self) -> Option<&Path> {
        self.prefs.path()
    }

    /// Reads every saved setting, ignoring values of the wrong shape and IDs that no longer
    /// name a tool or group.
    pub fn load(&self) -> Saved {
        let p = &self.prefs;
        let favourites: Vec<String> = p.get(key::FAVOURITES).unwrap_or_default();
        let recent: Vec<(String, i64)> = p.get(key::RECENT).unwrap_or_default();
        Saved {
            theme: p
                .get::<String>(key::THEME)
                .and_then(|id| ThemeSetting::from_id(&id))
                .unwrap_or_default(),
            clear_secrets_after: p
                .get::<String>(key::CLEAR_SECRETS_AFTER)
                .and_then(|id| ClearAfter::from_id(&id))
                .unwrap_or_default(),
            history: History::from_saved(
                favourites.iter().map(String::as_str),
                recent.iter().map(|(id, at)| (id.as_str(), *at)),
            ),
            open_groups: p
                .get::<Vec<String>>(key::OPEN_GROUPS)
                .map(|ids| ids.iter().filter_map(|id| Group::from_id(id)).collect()),
            sidebar_width: p
                .get::<f32>(key::SIDEBAR_WIDTH)
                .filter(|w| w.is_finite())
                .map(|w| w.clamp(200.0, 400.0)),
            window: p.get::<SavedPlacement>(key::WINDOW).map(decode_placement),
        }
    }

    pub fn save_theme(&mut self, theme: ThemeSetting) {
        self.set(key::THEME, theme.id());
    }

    pub fn save_clear_secrets_after(&mut self, setting: ClearAfter) {
        self.set(key::CLEAR_SECRETS_AFTER, setting.id());
    }

    /// Favourites and recent tools: IDs and times only.
    pub fn save_history(&mut self, history: &History) {
        let favourites: Vec<&str> = history.favourites().iter().map(|t| t.id).collect();
        let recent: Vec<(&str, i64)> = history.recent().iter().map(|v| (v.tool.id, v.at)).collect();
        self.set(key::FAVOURITES, &favourites);
        self.set(key::RECENT, &recent);
    }

    pub fn save_open_groups(&mut self, groups: &[Group]) {
        let ids: Vec<&str> = groups.iter().map(|g| g.id()).collect();
        self.set(key::OPEN_GROUPS, &ids);
    }

    pub fn save_sidebar_width(&mut self, width: f32) {
        if self.prefs.get::<f32>(key::SIDEBAR_WIDTH) != Some(width) {
            self.set(key::SIDEBAR_WIDTH, &width);
        }
    }

    /// Records where the window is. Writes at most once a second while it moves; the last
    /// position is written by [`Self::flush`] when the window closes.
    pub fn save_window(&mut self, placement: WindowPlacement) {
        let now = Instant::now();
        let due = self
            .last_placement_write
            .is_none_or(|at| now.duration_since(at) >= PLACEMENT_INTERVAL);
        if due {
            self.last_placement_write = Some(now);
            self.pending_placement = None;
            self.set(key::WINDOW, &encode_placement(placement));
        } else {
            self.pending_placement = Some(placement);
        }
    }

    /// Writes anything held back, before the window closes.
    pub fn flush(&mut self) {
        if let Some(placement) = self.pending_placement.take() {
            self.set(key::WINDOW, &encode_placement(placement));
        }
    }

    fn set<T: rune::prefs::ToPrefsValue + ?Sized>(&mut self, key: &str, value: &T) {
        if self.prefs.get::<u32>(key::VERSION) != Some(VERSION) {
            self.prefs.set(key::VERSION, &VERSION).ok();
        }
        // A failed write keeps the value for this run; there is nothing more useful to do.
        self.prefs.set(key, value).ok();
    }
}

fn encode_placement(p: WindowPlacement) -> SavedPlacement {
    (
        p.position,
        p.content_size,
        p.scale,
        p.maximized,
        p.full_screen,
        p.restore,
    )
}

fn decode_placement(s: SavedPlacement) -> WindowPlacement {
    WindowPlacement {
        position: s.0,
        content_size: s.1,
        scale: s.2,
        maximized: s.3,
        full_screen: s.4,
        restore: s.5,
        ..WindowPlacement::default()
    }
}

/// Renames `prefs.json.bad`, if Rune left one, to `prefs.bad-<unix seconds>.json`.
fn keep_damaged_file(path: &Path) {
    let mut bad = path.as_os_str().to_owned();
    bad.push(".bad");
    let bad = PathBuf::from(bad);
    if !bad.exists() {
        return;
    }
    let Some(dir) = path.parent() else { return };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut target = dir.join(format!("prefs.bad-{stamp}.json"));
    let mut n = 1;
    while target.exists() {
        target = dir.join(format!("prefs.bad-{stamp}-{n}.json"));
        n += 1;
    }
    std::fs::rename(&bad, &target).ok();
}

#[cfg(test)]
pub(crate) mod tests;
