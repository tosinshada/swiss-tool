//! Colours, type and icons: the approved Workbench design, applied over rune-kit's neutral kit.

use rune::tok::{Family, TextStyle};
use rune::{Color, ColorScheme, Icon};
use rune_kit::Kit;

/// The theme setting: follow Windows, or always light or dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeSetting {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeSetting {
    pub const ALL: [ThemeSetting; 3] = [
        ThemeSetting::System,
        ThemeSetting::Light,
        ThemeSetting::Dark,
    ];

    /// The identifier saved in settings.
    pub fn id(self) -> &'static str {
        match self {
            ThemeSetting::System => "system",
            ThemeSetting::Light => "light",
            ThemeSetting::Dark => "dark",
        }
    }

    pub fn from_id(id: &str) -> Option<ThemeSetting> {
        ThemeSetting::ALL.into_iter().find(|t| t.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeSetting::System => "Use system setting",
            ThemeSetting::Light => "Light",
            ThemeSetting::Dark => "Dark",
        }
    }

    /// The title bar's colour scheme: System lets Windows keep it in step on its own.
    pub fn color_scheme(self) -> ColorScheme {
        match self {
            ThemeSetting::System => ColorScheme::System,
            ThemeSetting::Light => ColorScheme::Light,
            ThemeSetting::Dark => ColorScheme::Dark,
        }
    }

    /// Whether to draw dark, given whether Windows is in dark mode.
    pub fn is_dark(self, system_dark: bool) -> bool {
        match self {
            ThemeSetting::System => system_dark,
            ThemeSetting::Light => false,
            ThemeSetting::Dark => true,
        }
    }
}

/// Body text: Windows' own font, then Segoe UI on older Windows, then Rune's bundled Inter.
/// `Segoe UI Variable` has an optical-size axis, so larger text takes its Display cut on its own.
pub const SANS_FAMILIES: &str =
    "\"Segoe UI Variable\", \"Segoe UI Variable Text\", \"Segoe UI\", Inter";
/// Code and data: `ui-monospace` is Cascadia Mono on Windows, then Consolas.
pub const MONO_FAMILIES: &str = "ui-monospace";
/// Page titles: the Display cut by name, falling back to the sans stack.
pub const TITLE_FAMILY: Family =
    Family::Named("\"Segoe UI Variable Display\", \"Segoe UI Variable\", \"Segoe UI\", Inter");

/// The Workbench design's tokens, light or dark. Names follow the design canvas.
#[derive(Clone, Copy, Debug)]
pub struct Workbench {
    /// Window background, behind the sidebar.
    pub win: Color,
    /// The main area beside the sidebar.
    pub layer: Color,
    pub layer_border: Color,
    pub card: Color,
    pub card_border: Color,
    pub field: Color,
    pub field_border: Color,
    /// Selected and hovered rows.
    pub sel: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub warn_bg: Color,
    pub warn_border: Color,
    pub warn_icon: Color,
    pub ok: Color,
    pub ok_bg: Color,
    pub ok_border: Color,
    pub bad: Color,
    pub bad_bg: Color,
    /// JSON highlighting: keys, strings, numbers, punctuation.
    pub json_key: Color,
    pub json_string: Color,
    pub json_number: Color,
    pub json_punct: Color,
    pub kbd: Color,
    pub scrim: Color,
    pub pop: Color,
    pub pop_border: Color,
}

impl Workbench {
    pub fn new(dark: bool) -> Workbench {
        let c = Color::srgb;
        if dark {
            Workbench {
                win: c(0x202020),
                layer: c(0x272727),
                layer_border: c(0x1c1c1c),
                card: c(0x2d2d2d),
                card_border: c(0x383838),
                field: c(0x1f1f1f),
                field_border: c(0x3d3d3d),
                sel: c(0x353535),
                text: c(0xffffff),
                muted: c(0xc8c8c8),
                faint: c(0xa0a0a0),
                accent: c(0x60cdff),
                on_accent: c(0x003049),
                warn_bg: c(0x433519),
                warn_border: c(0x5a4718),
                warn_icon: c(0xfce100),
                ok: c(0x6ccb5f),
                ok_bg: c(0x26361f),
                ok_border: c(0x3a5530),
                bad: c(0xff99a4),
                bad_bg: c(0x442726),
                json_key: c(0x9cdcfe),
                json_string: c(0xce9178),
                json_number: c(0xb5cea8),
                json_punct: c(0xa0a0a0),
                kbd: c(0x3a3a3a),
                scrim: Color::BLACK.alpha(0.45),
                pop: c(0x2c2c2c),
                pop_border: c(0x3d3d3d),
            }
        } else {
            Workbench {
                win: c(0xf3f3f3),
                layer: c(0xf9f9f9),
                layer_border: c(0xe5e5e5),
                card: c(0xffffff),
                card_border: c(0xe5e5e5),
                field: c(0xfbfbfb),
                field_border: c(0xd6d6d6),
                sel: c(0xeaeaea),
                text: c(0x1b1b1b),
                muted: c(0x5c5c5c),
                faint: c(0x6e6e6e),
                accent: c(0x005fb8),
                on_accent: c(0xffffff),
                warn_bg: c(0xfff4ce),
                warn_border: c(0xf2e2a8),
                warn_icon: c(0x9d5d00),
                ok: c(0x0f7b0f),
                ok_bg: c(0xdff6dd),
                ok_border: c(0xc3e6c0),
                bad: c(0xc42b1c),
                bad_bg: c(0xfde7e9),
                json_key: c(0x0451a5),
                json_string: c(0xa31515),
                json_number: c(0x098658),
                json_punct: c(0x6e6e6e),
                kbd: c(0xefefef),
                scrim: Color::BLACK.alpha(0.22),
                pop: c(0xffffff),
                pop_border: c(0xe5e5e5),
            }
        }
    }
}

/// Type sizes from the design, in points.
pub mod ty {
    use super::{TITLE_FAMILY, TextStyle};

    /// Page titles: 28 on 36, semibold.
    pub const TITLE: TextStyle = TextStyle::new(28.0, 600.0).family(TITLE_FAMILY).lh(36.0);
    /// The app name in the sidebar.
    pub const APP_NAME: TextStyle = TextStyle::new(18.0, 600.0);
    /// Navigation rows, search results, settings labels.
    pub const NAV: TextStyle = TextStyle::new(14.0, 400.0);
    pub const NAV_STRONG: TextStyle = TextStyle::new(14.0, 600.0);
    /// Card headings.
    pub const HEADING: TextStyle = TextStyle::new(14.0, 600.0);
    /// Descriptions, buttons and body text.
    pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
    pub const BODY_STRONG: TextStyle = TextStyle::new(13.0, 600.0);
    /// Status lines, hints and group names.
    pub const CAPTION: TextStyle = TextStyle::new(12.0, 400.0);
    /// Sidebar section heading ("Tools").
    pub const SECTION: TextStyle = TextStyle::new(13.0, 600.0);
    /// Code and data: 12 on 20.
    pub const MONO: TextStyle = TextStyle::new(12.0, 400.0).mono().lh(20.0);
    /// The search query.
    pub const QUERY: TextStyle = TextStyle::new(16.0, 400.0);
}

/// Everything a view needs to paint: the kit for rune-kit components and the design's tokens.
pub struct Theme {
    pub k: Kit,
    pub w: Workbench,
}

impl Theme {
    pub fn new(dark: bool) -> Theme {
        let w = Workbench::new(dark);
        let mut k = Kit::neutral(dark);
        let c = &mut k.c;
        c.page = w.win;
        c.bg_deep = w.win;
        c.bg_base = w.card;
        c.layer_01 = w.layer;
        c.bg_button_neutral = w.card;
        c.surface_base = w.card;
        c.surface_raised = w.card;
        c.surface_raised_base = w.card;
        c.surface_float = w.pop;
        c.bg_accent = w.accent;
        c.submit_fg = w.on_accent;
        c.submit_icon = w.on_accent;
        c.text_base = w.text;
        c.text_strong = w.text;
        c.text_muted = w.muted;
        c.text_faint = w.faint;
        c.text_accent = w.accent;
        c.icon_base = w.text;
        c.icon_muted = w.muted;
        c.icon_faint = w.faint;
        c.icon_accent = w.accent;
        c.border_muted = w.card_border;
        c.border_weak = w.card_border;
        c.border_base = w.field_border;
        c.border_focus = w.accent;
        c.scrim = w.scrim;
        c.success.fg = w.ok;
        c.success.icon = w.ok;
        c.success.bg = w.ok_bg;
        c.success.border = w.ok_border;
        c.danger.fg = w.bad;
        c.danger.icon = w.bad;
        c.danger.bg = w.bad_bg;
        c.warning.bg = w.warn_bg;
        c.warning.border = w.warn_border;
        c.warning.icon = w.warn_icon;
        Theme { k, w }
    }
}

/// Icons from the design, in its 16-point, 1.4-stroke style.
pub mod icons {
    use super::Icon;

    pub static HOME: Icon = Icon {
        name: "swiss-home",
        view: 16.0,
        body: r#"<path d="M2.5 7.2 8 2.75l5.5 4.45V13a.75.75 0 0 1-.75.75H9.5V10h-3v3.75H3.25A.75.75 0 0 1 2.5 13V7.2Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/>"#,
    };
    pub static STAR: Icon = Icon {
        name: "swiss-star",
        view: 16.0,
        body: r#"<path d="m8 1.9 1.85 3.85 4.2.55-3.07 2.9.78 4.15L8 11.3l-3.76 2.05.78-4.15L1.95 6.3l4.2-.55L8 1.9Z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"#,
    };
    pub static STAR_FILLED: Icon = Icon {
        name: "swiss-star-filled",
        view: 16.0,
        body: r#"<path d="m8 1.9 1.85 3.85 4.2.55-3.07 2.9.78 4.15L8 11.3l-3.76 2.05.78-4.15L1.95 6.3l4.2-.55L8 1.9Z" fill="currentColor" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"#,
    };
    pub static CLOCK: Icon = Icon {
        name: "swiss-clock",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M8 4.6V8l2.3 1.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
    };
    pub static SETTINGS: Icon = Icon {
        name: "swiss-settings",
        view: 16.0,
        body: r#"<path d="M2.5 4.5h6M11.5 4.5h2M2.5 11.5h2M7.5 11.5h6" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/><circle cx="10" cy="4.5" r="1.5" fill="none" stroke="currentColor" stroke-width="1.4"/><circle cx="6" cy="11.5" r="1.5" fill="none" stroke="currentColor" stroke-width="1.4"/>"#,
    };
    pub static SEARCH: Icon = Icon {
        name: "swiss-search",
        view: 16.0,
        body: r#"<circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="m10.4 10.4 3.35 3.35" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
    };
    pub static FOLDER: Icon = Icon {
        name: "swiss-folder",
        view: 16.0,
        body: r#"<path d="M1.75 4.25a1 1 0 0 1 1-1h3.1l1.4 1.5h5.95a1 1 0 0 1 1 1v6.5a1 1 0 0 1-1 1H2.75a1 1 0 0 1-1-1v-8Z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"#,
    };
    pub static FOLDER_OPEN: Icon = Icon {
        name: "swiss-folder-open",
        view: 16.0,
        body: r#"<path d="M1.75 12.25v-8a1 1 0 0 1 1-1h3.1l1.4 1.5h4.5a1 1 0 0 1 1 1v1.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><path d="M1.75 12.25 3.4 7.5a1 1 0 0 1 .95-.7h9.15a.6.6 0 0 1 .57.8l-1.5 4.2a.7.7 0 0 1-.66.45H1.75Z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"#,
    };
    pub static COPY: Icon = Icon {
        name: "swiss-copy",
        view: 16.0,
        body: r#"<rect x="5.25" y="5.25" width="8.5" height="8.5" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M10.75 5.25v-1.5a1.5 1.5 0 0 0-1.5-1.5h-5.5a1.5 1.5 0 0 0-1.5 1.5v5.5a1.5 1.5 0 0 0 1.5 1.5h1.5" fill="none" stroke="currentColor" stroke-width="1.4"/>"#,
    };
    pub static CHECK: Icon = Icon {
        name: "swiss-check",
        view: 16.0,
        body: r#"<path d="m3.5 8.25 3 3 6-6.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    pub static ERROR: Icon = Icon {
        name: "swiss-error",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M8 4.75v4M8 10.9v.35" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
    };
    pub static MENU: Icon = Icon {
        name: "swiss-menu",
        view: 16.0,
        body: r#"<path d="M2.5 4h11M2.5 8h11M2.5 12h11" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
    };
    pub static CONTRAST: Icon = Icon {
        name: "swiss-contrast",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M8 1.75v12.5A6.25 6.25 0 0 0 8 1.75Z" fill="currentColor" stroke="currentColor" stroke-width="1.3"/>"#,
    };
    pub static KEYBOARD: Icon = Icon {
        name: "swiss-keyboard",
        view: 16.0,
        body: r#"<rect x="1.75" y="4" width="12.5" height="8" rx="1.5" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M4.5 6.75h.01M7 6.75h.01M9.5 6.75h.01M12 6.75h.01M5 9.5h6" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };
    pub static OFFLINE: Icon = Icon {
        name: "swiss-offline",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M1.75 8h12.5M8 1.75c-2.2 2.4-2.2 10.1 0 12.5M8 1.75c2.2 2.4 2.2 10.1 0 12.5M3 3l10 10" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };
    pub static HISTORY: Icon = Icon {
        name: "swiss-history",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6.25" fill="none" stroke="currentColor" stroke-width="1.3"/><path d="M5 5.5h6M5 8h6M5 10.5h3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round"/>"#,
    };
    pub static FILE: Icon = Icon {
        name: "swiss-file",
        view: 16.0,
        body: r#"<path d="M4 1.75h5l3.25 3.25v8.25a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1v-10.5a1 1 0 0 1 1-1Z" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/><path d="M8.75 1.75V5.25h3.5" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round"/>"#,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_windows_and_overrides_ignore_it() {
        assert!(ThemeSetting::System.is_dark(true));
        assert!(!ThemeSetting::System.is_dark(false));
        assert!(!ThemeSetting::Light.is_dark(true));
        assert!(ThemeSetting::Dark.is_dark(false));
    }

    #[test]
    fn setting_ids_round_trip() {
        for t in ThemeSetting::ALL {
            assert_eq!(ThemeSetting::from_id(t.id()), Some(t));
        }
        assert_eq!(ThemeSetting::from_id("purple"), None);
    }
}
