//! Settings: the theme, the search shortcut, how long copied secrets stay, privacy notes and
//! clearing recent history.

use rune::{El, Icon, LiveRegion, col, icon, row, text};
use rune_kit::{Select, SelectOption};

use crate::State;
use crate::secrets::ClearAfter;
use crate::theme::{Theme, ThemeSetting, icons, ty};
use crate::ui;

pub const VERSION: &str = concat!("Swiss Tool ", env!("CARGO_PKG_VERSION"));

pub fn page(s: &State, t: &Theme, overlays: &mut Vec<El>) -> El {
    let w = &t.w;
    let themes: Vec<SelectOption> = ThemeSetting::ALL
        .iter()
        .map(|th| SelectOption::new(th.id(), th.label()))
        .collect();
    let theme_select = Select::options("theme-select", &themes)
        .label("Theme")
        .current(Some(s.theme.id()))
        .open_state(&s.theme_picker, |s: &mut State| &mut s.theme_picker)
        .on_choose(|s: &mut State, id: &str, tx: &mut rune::Tx| {
            if let Some(theme) = ThemeSetting::from_id(id) {
                s.set_theme(theme, tx);
            }
        })
        .build(&t.k, overlays);

    let clear_choices: Vec<SelectOption> = ClearAfter::ALL
        .iter()
        .map(|c| SelectOption::new(c.id(), c.label()))
        .collect();
    let clear_select = Select::options("clear-secrets-select", &clear_choices)
        .label("Clear copied secrets")
        .current(Some(s.clear_secrets_after.id()))
        .open_state(&s.clear_after_picker, |s: &mut State| {
            &mut s.clear_after_picker
        })
        .on_choose(|s: &mut State, id: &str, _tx: &mut rune::Tx| {
            if let Some(setting) = ClearAfter::from_id(id) {
                s.set_clear_secrets_after(setting);
            }
        })
        .build(&t.k, overlays);

    let shortcut = text("Ctrl+K")
        .key("search-shortcut")
        .font(ty::BODY)
        .color(w.text)
        .fill(w.kbd)
        .radius(4.0)
        .px(8.0)
        .py(2.0);

    let has_recent = !s.history.recent().is_empty();
    let history_note = if s.history_cleared {
        "History cleared"
    } else {
        "Remembers which tools you opened, never what you put in them"
    };
    let clear = ui::button(
        "clear-history",
        "Clear history",
        has_recent,
        |s: &mut State, tx: &mut rune::Tx| {
            s.clear_recent();
            s.history_cleared = true;
            tx.announce("History cleared", LiveRegion::Polite);
        },
        t,
    );

    col()
        .key("settings")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Settings",
            "How Swiss Tool looks and what it remembers.",
            None,
            t,
        ))
        .child(
            group("Appearance and behaviour", t)
                .child(setting(
                    &icons::CONTRAST,
                    "Theme",
                    "Follow Windows, or pick one",
                    Some(theme_select),
                    t,
                ))
                .child(setting(
                    &icons::KEYBOARD,
                    "Search shortcut",
                    "Opens search from anywhere in the app",
                    Some(shortcut),
                    t,
                )),
        )
        .child(
            group("Privacy and security", t)
                .child(
                    setting(
                        &icons::CLIPBOARD,
                        "Clear copied secrets",
                        "Empty the clipboard after you copy a private key, password or secret",
                        Some(clear_select),
                        t,
                    )
                    .key("setting-clear-secrets"),
                )
                .child(setting(
                    &icons::OFFLINE,
                    "Works offline",
                    "Swiss Tool never connects to the internet. What you paste stays on this PC.",
                    None,
                    t,
                ))
                .child(
                    setting(
                        &icons::HISTORY,
                        "Recent tools",
                        history_note,
                        Some(clear),
                        t,
                    )
                    .key("setting-recent-tools"),
                ),
        )
        .child(
            text(VERSION)
                .key("version")
                .font(ty::CAPTION)
                .color(w.muted)
                .px(4.0)
                .pt(4.0),
        )
}

fn group(title: &str, t: &Theme) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(ui::heading(title, t).pt(4.0).pb(6.0))
}

fn setting(
    glyph: &'static Icon,
    title: &str,
    description: &str,
    control: Option<El>,
    t: &Theme,
) -> El {
    let w = &t.w;
    let mut r = row()
        .w_full()
        .min_h(62.0)
        .items_center()
        .gap(16.0)
        .px(16.0)
        .py(10.0)
        .fill(w.card)
        .border(1.0, w.card_border)
        .radius(6.0)
        .child(icon(glyph, 16.0).color(w.text))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(text(title.to_owned()).font(ty::NAV).color(w.text))
                .child(
                    text(description.to_owned())
                        .font(ty::CAPTION)
                        .color(w.muted)
                        .wrap()
                        .live_region(LiveRegion::Polite),
                ),
        );
    if let Some(control) = control {
        r = r.child(control);
    }
    r
}
