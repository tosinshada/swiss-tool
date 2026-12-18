//! App state: which page is open, what is remembered, and each page's own state.

use rune::Tx;
use rune_kit::SelectState;
use rune_kit::shell::PaneState;
use swiss_core::catalog::{self, Group, Tool};
use swiss_core::history::History;

use crate::prefs::{Saved, Store};
use crate::shell::search::Search;
use crate::theme::ThemeSetting;
use crate::tools::base64::Base64;

/// The default sidebar width, and the range it can be dragged to.
pub const SIDEBAR_WIDTH: f32 = 248.0;
pub const SIDEBAR_RANGE: (f32, f32) = (200.0, 400.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Favourites,
    Recent,
    Settings,
    Tool(&'static Tool),
}

impl Page {
    /// The element key of this page's sidebar item.
    pub fn nav_key(self) -> String {
        match self {
            Page::Home => "nav-home".into(),
            Page::Favourites => "nav-favourites".into(),
            Page::Recent => "nav-recent".into(),
            Page::Settings => "nav-settings".into(),
            Page::Tool(tool) => format!("tool-{}", tool.id),
        }
    }
}

pub struct State {
    pub page: Page,
    pub theme: ThemeSetting,
    pub history: History,
    /// Sidebar groups that are open, in the order they were opened.
    pub open_groups: Vec<Group>,
    pub sidebar: PaneState,
    /// In a narrow window, whether the navigation is shown over the page.
    pub nav_open: bool,
    /// The search dialog, while it is open.
    pub search: Option<Search>,
    /// The theme list on the Settings page.
    pub theme_picker: SelectState,
    /// Settings shows "History cleared" until the user leaves the page.
    pub history_cleared: bool,
    pub base64: Base64,
    pub store: Store,
}

impl Default for State {
    /// Defaults with nothing saved or read: for tests, scenes and headless runs.
    fn default() -> Self {
        State::from_saved(Saved::default(), Store::memory())
    }
}

impl State {
    /// The state the app starts in, from its settings file.
    pub fn load() -> State {
        let store = Store::open();
        State::from_saved(store.load(), store)
    }

    pub fn from_saved(saved: Saved, store: Store) -> State {
        State {
            page: Page::Home,
            theme: saved.theme,
            history: saved.history,
            open_groups: saved.open_groups.unwrap_or_default(),
            sidebar: PaneState::new(SIDEBAR_WIDTH)
                .range(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1)
                .with_width(saved.sidebar_width.unwrap_or(SIDEBAR_WIDTH)),
            nav_open: false,
            search: None,
            theme_picker: SelectState::default(),
            history_cleared: false,
            base64: Base64::default(),
            store,
        }
    }

    /// Shows `page`. A tool page is recorded as the most recent tool, at `now` (Unix seconds),
    /// and its sidebar group opens.
    pub fn go_at(&mut self, page: Page, now: i64) {
        if let Page::Tool(tool) = page {
            self.history.record_visit(tool, now);
            self.store.save_history(&self.history);
            if !self.open_groups.contains(&tool.group) {
                self.open_groups.push(tool.group);
                self.store.save_open_groups(&self.open_groups);
            }
        }
        self.page = page;
        self.nav_open = false;
        self.history_cleared = false;
    }

    /// [`Self::go_at`] with the time the handler runs.
    pub fn go(&mut self, page: Page, tx: &mut Tx) {
        self.go_at(page, tx.unix_ms().div_euclid(1000));
    }

    /// Opens the tool with this ID, if there is one.
    pub fn open_tool(&mut self, id: &str, tx: &mut Tx) {
        if let Some(tool) = catalog::find(id) {
            self.go(Page::Tool(tool), tx);
        }
    }

    pub fn is_group_open(&self, group: Group) -> bool {
        self.open_groups.contains(&group)
    }

    pub fn toggle_group(&mut self, group: Group) {
        if let Some(i) = self.open_groups.iter().position(|g| *g == group) {
            self.open_groups.remove(i);
        } else {
            self.open_groups.push(group);
        }
        self.store.save_open_groups(&self.open_groups);
    }

    pub fn toggle_favourite(&mut self, tool: &'static Tool) {
        self.history.toggle_favourite(tool);
        self.store.save_history(&self.history);
    }

    pub fn clear_recent(&mut self) {
        self.history.clear_recent();
        self.store.save_history(&self.history);
    }

    pub fn set_theme(&mut self, theme: ThemeSetting, tx: &mut Tx) {
        self.theme = theme;
        self.store.save_theme(theme);
        tx.set_color_scheme(theme.color_scheme());
    }

    /// Saves what is only written when the window closes.
    pub fn on_close(&mut self) {
        self.store.save_sidebar_width(self.sidebar.width());
        self.store.flush();
    }
}
