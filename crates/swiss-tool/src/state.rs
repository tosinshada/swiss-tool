//! App state: which page is open, what is remembered, and each page's own state.

use rune::Tx;
use rune_kit::SelectState;
use rune_kit::shell::PaneState;
use swiss_core::catalog::{self, Group, Tool};
use swiss_core::history::History;

use crate::clock::Clock;
use crate::handoff::Handoff;
use crate::prefs::{Saved, Store};
use crate::secrets::ClearAfter;
use crate::shell::search::Search;
use crate::smart_paste::SmartPaste;
use crate::theme::ThemeSetting;
use crate::tools::base64::Base64;
use crate::tools::certificate::Certificate;
use crate::tools::compare::Compare;
use crate::tools::csv_json::CsvJson;
use crate::tools::escape::Escape;
use crate::tools::hash::Hash;
use crate::tools::html::Html;
use crate::tools::json::Json;
use crate::tools::json_yaml::JsonYaml;
use crate::tools::jwt::Jwt;
use crate::tools::keys::Keys;
use crate::tools::number_base::NumberBase;
use crate::tools::password::Password;
use crate::tools::qr::Qr;
use crate::tools::regex::RegexTester;
use crate::tools::sql::Sql;
use crate::tools::timestamp::Timestamp;
use crate::tools::url::Url;
use crate::tools::uuid::Uuid;
use crate::tools::xml::Xml;
use crate::view::PAGE;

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
    /// How long copied private material stays on the clipboard.
    pub clear_secrets_after: ClearAfter,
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
    /// The "Clear copied secrets" list on the Settings page.
    pub clear_after_picker: SelectState,
    /// Settings shows "History cleared" until the user leaves the page.
    pub history_cleared: bool,
    pub base64: Base64,
    pub jwt: Jwt,
    pub certificate: Certificate,
    pub keys: Keys,
    pub qr: Qr,
    pub url: Url,
    pub html: Html,
    pub escape: Escape,
    pub hash: Hash,
    pub password: Password,
    pub json: Json,
    pub json_yaml: JsonYaml,
    pub csv_json: CsvJson,
    pub xml: Xml,
    pub sql: Sql,
    pub timestamp: Timestamp,
    pub number_base: NumberBase,
    pub uuid: Uuid,
    pub regex: RegexTester,
    pub compare: Compare,
    /// What was pasted on Home, while Home is shown.
    pub smart_paste: SmartPaste,
    pub store: Store,
    /// "Now" for relative times: the real time in the app, fixed in tests and scenes.
    pub clock: Clock,
}

impl Default for State {
    /// Defaults with nothing saved or read: for tests, scenes and headless runs.
    fn default() -> Self {
        State {
            clock: Clock::DESIGN,
            ..State::from_saved(Saved::default(), Store::memory())
        }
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
            clear_secrets_after: saved.clear_secrets_after,
            history: saved.history,
            open_groups: saved.open_groups.unwrap_or_default(),
            sidebar: PaneState::new(SIDEBAR_WIDTH)
                .range(SIDEBAR_RANGE.0, SIDEBAR_RANGE.1)
                .with_width(saved.sidebar_width.unwrap_or(SIDEBAR_WIDTH)),
            nav_open: false,
            search: None,
            theme_picker: SelectState::default(),
            clear_after_picker: SelectState::default(),
            history_cleared: false,
            base64: Base64::default(),
            jwt: Jwt::default(),
            certificate: Certificate::default(),
            keys: Keys::default(),
            qr: Qr::default(),
            url: Url::default(),
            html: Html::default(),
            escape: Escape::default(),
            hash: Hash::default(),
            password: Password::default(),
            json: Json::default(),
            json_yaml: JsonYaml::default(),
            csv_json: CsvJson::default(),
            xml: Xml::default(),
            sql: Sql::default(),
            timestamp: Timestamp::default(),
            number_base: NumberBase::default(),
            uuid: Uuid::default(),
            regex: RegexTester::default(),
            compare: Compare::default(),
            smart_paste: SmartPaste::default(),
            store,
            clock: Clock::System,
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
        // Private material is hidden again whenever the page changes, and passwords are
        // dropped: they are made afresh each time the page opens.
        self.keys.hide();
        self.jwt.create.hide();
        self.password.drop_all();
        // What was pasted on Home is held only while Home is shown.
        if page != Page::Home {
            self.smart_paste.clear();
        }
        if matches!(page, Page::Tool(tool) if tool.id == "password") {
            self.password.generate();
        }
        // New IDs each time UUID opens.
        if matches!(page, Page::Tool(tool) if tool.id == "uuid") {
            self.uuid.generate(self.clock.now_ms());
        }
        self.page = page;
        self.nav_open = false;
        self.history_cleared = false;
    }

    /// [`Self::go_at`] with the time the handler runs. Focus moves to the first control at the
    /// top of the new page, whether it was opened from the sidebar, search or a card; its ring
    /// shows when a key opened the page.
    pub fn go(&mut self, page: Page, tx: &mut Tx) {
        self.go_at(page, tx.unix_ms().div_euclid(1000));
        tx.focus_next_in(PAGE, tx.by_keys());
    }

    /// Opens `tool` with content already in it, as smart paste does: the tool takes the content
    /// as if it had been pasted there, then its page is shown and recorded as recent.
    pub fn open_with_at(&mut self, tool: &'static Tool, handoff: Handoff, now: i64) {
        self.receive(tool, handoff);
        self.go_at(Page::Tool(tool), now);
    }

    /// [`Self::open_with_at`] with the time the handler runs, focus moving as [`Self::go`] moves it.
    pub fn open_with(&mut self, tool: &'static Tool, handoff: Handoff, tx: &mut Tx) {
        self.open_with_at(tool, handoff, tx.unix_ms().div_euclid(1000));
        tx.focus_next_in(PAGE, tx.by_keys());
    }

    /// Hands content to the tool's own state.
    fn receive(&mut self, tool: &'static Tool, handoff: Handoff) {
        match tool.id {
            "base64" => self.base64.receive(handoff),
            "jwt" => self.jwt.receive(handoff),
            "certificate" => self.certificate.receive(handoff),
            "qr" => self.qr.receive(handoff),
            "url" => self.url.receive(handoff),
            "html" => self.html.receive(handoff),
            "escape" => self.escape.receive(handoff),
            "hash" => self.hash.receive(handoff),
            "json" => self.json.receive(handoff),
            "json-yaml" => self.json_yaml.receive(handoff),
            "csv-json" => self.csv_json.receive(handoff),
            "xml" => self.xml.receive(handoff),
            "sql" => self.sql.receive(handoff),
            "timestamp" => self.timestamp.receive(handoff),
            "number-base" => self.number_base.receive(handoff),
            "uuid" => self.uuid.receive(handoff),
            "regex" => self.regex.receive(handoff),
            _ => {}
        }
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

    pub fn set_clear_secrets_after(&mut self, setting: ClearAfter) {
        self.clear_secrets_after = setting;
        self.store.save_clear_secrets_after(setting);
    }

    /// Saves what is only written when the window closes.
    pub fn on_close(&mut self) {
        self.store.save_sidebar_width(self.sidebar.width());
        self.store.flush();
    }
}
