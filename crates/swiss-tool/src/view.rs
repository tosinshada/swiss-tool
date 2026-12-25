//! The root view: the sidebar beside the current page, and search over both.

use rune::{Cx, El, ScrollSpec, col, row};
use rune_kit::shell::SplitView;

use crate::State;
use crate::pages::{favourites, home, recent, settings};
use crate::shell::{search, sidebar};
use crate::state::Page;
use crate::theme::{Theme, icons};
use crate::tools;
use crate::ui;

/// Below this window width the sidebar hides behind a "Show navigation" button.
pub const NARROW: f32 = 800.0;

/// The key of the page's `main` landmark. When a page opens, focus moves to its first control.
pub const PAGE: &str = "page";

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.theme.is_dark(cx.system_dark());
    let t = Theme::new(dark);
    let narrow = cx.window_width() < NARROW;
    let main_width = if narrow {
        cx.window_width()
    } else {
        cx.window_width() - s.sidebar.width()
    };
    let mut overlays = Vec::new();

    let (content, scroll) = page(s, &t, cx, main_width, &mut overlays);
    let main = main_panel(page_name(s.page), content, scroll, &t);

    let body = if narrow {
        narrow_layout(s, main, &t)
    } else {
        SplitView::new(main)
            .sidebar(
                &s.sidebar,
                |s: &mut State| &mut s.sidebar,
                sidebar::sidebar(s, &t),
            )
            .titlebar(false)
            .hide_sidebar_toggle()
            .flat_main(true)
            .background(Some(t.w.win))
            .reduced_motion(cx.is_reduced_motion())
            .build(&t.k)
    };

    if let Some(search) = &s.search {
        overlays.push(search::dialog(s, search, &t, cx));
    }
    rune_kit::root(
        body.key("app")
            .test_id(if dark { "theme-dark" } else { "theme-light" })
            .fill(t.w.win)
            .color(t.w.text),
        overlays,
    )
    // Paste outside a text field: Home suggests tools for it (smart paste), and the QR code
    // page reads a pasted image. Rune delivers such pastes only here, at the root.
    .on_paste_content(
        |s: &mut State, content: &rune::ClipboardContent, tx: &mut rune::Tx| match s.page {
            Page::Home => s.smart_paste.take(content, tx),
            Page::Tool(tool) if tool.id == "qr" => s.qr.paste(content),
            _ => {}
        },
    )
}

/// The current page, and whether it scrolls as a whole.
fn page(
    s: &State,
    t: &Theme,
    cx: &Cx<State>,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> (El, bool) {
    match s.page {
        Page::Home => {
            let columns = (((main_width - 56.0) / 170.0) as usize).clamp(1, 4);
            (home::page(s, columns, t, cx), true)
        }
        Page::Favourites => (favourites::page(s, t), true),
        Page::Recent => (recent::page(s, t, cx), true),
        Page::Settings => (settings::page(s, t, overlays), true),
        Page::Tool(tool) => match tool.id {
            "base64" => tools::base64::page(s, tool, t, main_width),
            "jwt" => tools::jwt::page(s, tool, t, main_width, overlays),
            "certificate" => (
                tools::certificate::page(s, tool, t, main_width, overlays),
                true,
            ),
            "keys" => (tools::keys::page(s, tool, t, main_width, overlays), true),
            "qr" => (tools::qr::page(s, tool, t, main_width, overlays), true),
            "url" => tools::url::page(s, tool, t, main_width),
            "html" => tools::html::page(s, tool, t, main_width),
            "escape" => tools::escape::page(s, tool, t, main_width, overlays),
            "hash" => (tools::hash::page(s, tool, t), true),
            "password" => (tools::password::page(s, tool, t), true),
            "json" => tools::json::page(s, tool, t, main_width, overlays),
            "json-yaml" => tools::json_yaml::page(s, tool, t, main_width),
            "csv-json" => tools::csv_json::page(s, tool, t, main_width, overlays),
            "xml" => tools::xml::page(s, tool, t, main_width),
            "sql" => tools::sql::page(s, tool, t, main_width, overlays),
            "timestamp" => (tools::timestamp::page(s, tool, t, overlays), true),
            "number-base" => (tools::number_base::page(s, tool, t), true),
            "uuid" => (tools::uuid::page(s, tool, t), true),
            "regex" => tools::regex::page(s, tool, t, main_width),
            "compare" => tools::compare::page(s, tool, t, main_width),
            // Every tool in the catalog has a page; a headless test opens each one.
            other => unreachable!("no page for the tool {other}"),
        },
    }
}

/// What the page is called, for its landmark: a screen reader says it as focus enters the page.
fn page_name(page: Page) -> &'static str {
    match page {
        Page::Home => "Home",
        Page::Favourites => "Favourites",
        Page::Recent => "Recent",
        Page::Settings => "Settings",
        Page::Tool(tool) => tool.name,
    }
}

/// The raised area the page sits on, inset from the window's top with a rounded corner.
fn main_panel(name: &str, content: El, scroll: bool, t: &Theme) -> El {
    let w = &t.w;
    let inner = col()
        .key("page-content")
        .w_full()
        .pt(22.0)
        .px(28.0)
        .pb(24.0)
        .child(content);
    let inner = if scroll {
        col()
            .key("page-scroll")
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .child(inner)
    } else {
        inner.h_full()
    };
    col()
        .key("main")
        .w_full()
        .h_full()
        .pt(8.0)
        .fill(w.win)
        .child(
            col()
                .key(PAGE)
                .role("main")
                .label(name.to_owned())
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(w.layer)
                .border(1.0, w.layer_border)
                .corners([8.0, 0.0, 0.0, 0.0])
                .clip_corners([8.0, 0.0, 0.0, 0.0])
                .child(inner),
        )
}

/// A narrow window: the page alone, with a button that shows the navigation over it.
fn narrow_layout(s: &State, main: El, t: &Theme) -> El {
    let w = &t.w;
    let bar = row()
        .key("narrow-bar")
        .w_full()
        .items_center()
        .px(8.0)
        .pt(8.0)
        .child(ui::icon_button(
            "show-navigation",
            &icons::MENU,
            "Show navigation",
            |s: &mut State| s.nav_open = true,
            t,
        ));
    let mut layout = col()
        .key("narrow")
        .w_full()
        .h_full()
        .fill(w.win)
        .child(bar)
        .child(col().w_full().grow(1.0).min_h(0.0).child(main));
    if s.nav_open {
        layout = layout.child(
            col()
                .key("nav-scrim")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(w.scrim)
                .child(
                    col()
                        .key("nav-drawer")
                        .role("dialog")
                        .label("Navigation")
                        .modal(true, |s: &mut State| s.nav_open = false)
                        .w(s.sidebar.width().min(300.0))
                        .h_full()
                        .fill(w.win)
                        .shadow(0.0, 24.0, rune::Color::BLACK.alpha(0.28))
                        .child(sidebar::sidebar(s, t)),
                ),
        );
    }
    layout
}
