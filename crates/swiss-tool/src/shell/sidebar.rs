//! The sidebar: app name and search, the four quick links, then tool groups and their tools.

use rune::{Current, El, Icon, ScrollSpec, col, el, icon, row, text};
use rune_kit::glyphs;
use swiss_core::catalog::{Group, Tool};

use crate::State;
use crate::state::Page;
use crate::theme::{Theme, icons, ty};

/// The quick links at the top, with their labels and icons.
const QUICK: [(Page, &str, &Icon); 4] = [
    (Page::Home, "Home", &icons::HOME),
    (Page::Favourites, "Favourites", &icons::STAR),
    (Page::Recent, "Recent", &icons::CLOCK),
    (Page::Settings, "Settings", &icons::SETTINGS),
];

pub fn sidebar(s: &State, t: &Theme) -> El {
    let w = &t.w;
    let mut list = col()
        .key("nav-list")
        .w_full()
        .gap(2.0)
        .grow(1.0)
        .min_h(0.0)
        .pb(14.0);
    for (page, label, glyph) in QUICK {
        list = list.child(quick_row(page, label, glyph, s.page == page, t));
    }
    list = list.child(
        text("Tools")
            .key("nav-tools-heading")
            .role("heading")
            .font(ty::SECTION)
            .color(w.muted)
            .px(10.0)
            .pt(18.0)
            .pb(6.0),
    );
    for group in Group::ALL {
        let open = s.is_group_open(group);
        list = list.child(group_row(group, open, t));
        if open {
            for tool in group.tools() {
                list = list.child(tool_row(tool, s.page == Page::Tool(tool), t));
            }
        }
    }

    col()
        .key("sidebar")
        .role("navigation")
        .label("Tools")
        .w_full()
        .h_full()
        .fill(w.win)
        .pt(14.0)
        .px(10.0)
        .child(header(t))
        .child(list.scroll(ScrollSpec::default()))
}

fn header(t: &Theme) -> El {
    let w = &t.w;
    row()
        .key("sidebar-header")
        .w_full()
        .items_center()
        .gap(4.0)
        .pl(10.0)
        .pr(4.0)
        .pb(10.0)
        .child(
            text("Swiss Tool")
                .font(ty::APP_NAME)
                .color(w.text)
                .grow(1.0),
        )
        .child(
            el().key("open-search")
                .size(32.0, 32.0)
                .center()
                .radius(4.0)
                .color(w.muted)
                .hover_fill(w.sel)
                .press_fill(w.sel)
                .focusable(true)
                .press_on_return()
                .focus_ring(2.0, 0.0, w.accent)
                .label("Search")
                .help("Search (Ctrl+K)")
                .on_press(|s: &mut State, tx: &mut rune::Tx| crate::shell::search::open(s, tx))
                .child(icon(&icons::SEARCH, 16.0).color(w.muted)),
        )
}

/// A selectable sidebar row: a hover fill, a focus ring and, when current, the accent bar.
fn nav_row(key: String, height: f32, current: bool, t: &Theme) -> El {
    let w = &t.w;
    let mut r = row()
        .key(key)
        .w_full()
        .h(height)
        .items_center()
        .gap(12.0)
        .px(10.0)
        .radius(6.0)
        .color(w.text)
        .font(ty::NAV)
        .hover_fill(w.sel)
        .press_fill(w.sel)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, w.accent);
    if current {
        r = r.fill(w.sel).current(Current::Page).child(
            el().absolute(0.0, (height - 16.0) / 2.0)
                .size(3.0, 16.0)
                .radius(2.0)
                .fill(w.accent),
        );
    }
    r
}

fn quick_row(
    page: Page,
    label: &'static str,
    glyph: &'static Icon,
    current: bool,
    t: &Theme,
) -> El {
    nav_row(page.nav_key(), 34.0, current, t)
        .label(label)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(page, tx))
        .child(icon(glyph, 16.0).color(t.w.text))
        .child(nav_text(label, t))
}

fn group_row(group: Group, open: bool, t: &Theme) -> El {
    let w = &t.w;
    nav_row(format!("group-{}", group.id()), 34.0, false, t)
        .label(group.title())
        .expanded(open)
        .on_press(move |s: &mut State| s.toggle_group(group))
        .child(
            icon(
                if open {
                    &icons::FOLDER_OPEN
                } else {
                    &icons::FOLDER
                },
                16.0,
            )
            .color(w.text),
        )
        .child(nav_text(group.title(), t).grow(1.0))
        .child(
            icon(
                if open {
                    &glyphs::CHEVRON_DOWN
                } else {
                    &glyphs::CHEVRON_RIGHT
                },
                14.0,
            )
            .color(w.muted),
        )
}

fn tool_row(tool: &'static Tool, current: bool, t: &Theme) -> El {
    nav_row(format!("tool-{}", tool.id), 32.0, current, t)
        .pl(38.0)
        .label(tool.name)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(Page::Tool(tool), tx))
        .child(nav_text(tool.name, t))
}

fn nav_text(label: &'static str, t: &Theme) -> El {
    text(label)
        .font(ty::NAV)
        .color(t.w.text)
        .truncate()
        .min_w(0.0)
}
