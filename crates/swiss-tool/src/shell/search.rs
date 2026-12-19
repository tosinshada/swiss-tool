//! The search box: a modal dialog over the app for finding and opening tools and quick actions.

use rune::{
    Cx, El, Icon, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, icon, row, text, text_input,
};
use swiss_core::catalog::Tool;
use swiss_core::search::{self, Item, Section, Tab};

use crate::State;
use crate::state::Page;
use crate::theme::{Theme, icons, ty};

/// The dialog's state while it is open.
#[derive(Default)]
pub struct Search {
    pub query: TextEdit,
    pub tab: Tab,
    /// Index into the flattened results.
    pub highlight: usize,
    /// What had focus before search opened, to return to when it closes.
    pub return_focus: Option<String>,
}

/// A quick action offered in search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    GoHome,
    OpenSettings,
    ToggleFavourite(&'static Tool, bool),
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Action::GoHome => "Go to Home",
            Action::OpenSettings => "Open Settings",
            Action::ToggleFavourite(_, false) => "Add to favourites",
            Action::ToggleFavourite(_, true) => "Remove from favourites",
        }
    }

    fn keys(self) -> Option<&'static str> {
        match self {
            Action::OpenSettings => Some("Ctrl+,"),
            _ => None,
        }
    }

    fn glyph(self) -> &'static Icon {
        match self {
            Action::GoHome => &icons::HOME,
            Action::OpenSettings => &icons::SETTINGS,
            Action::ToggleFavourite(_, false) => &icons::STAR,
            Action::ToggleFavourite(_, true) => &icons::STAR_FILLED,
        }
    }
}

/// The quick actions for the current page.
pub fn actions(s: &State) -> Vec<Action> {
    let mut actions = vec![Action::GoHome, Action::OpenSettings];
    if let Page::Tool(tool) = s.page {
        actions.push(Action::ToggleFavourite(tool, s.history.is_favourite(tool)));
    }
    actions
}

/// What search lists now, grouped under headings.
pub fn sections(s: &State, search: &Search) -> Vec<Section> {
    let labels: Vec<&str> = actions(s).iter().map(|a| a.label()).collect();
    let recent: Vec<&'static Tool> = s.history.recent().iter().map(|v| v.tool).collect();
    search::results(
        &search.query.text,
        search.tab,
        &labels,
        &recent,
        s.history.favourites(),
    )
}

/// Opens search, remembering what had focus. Opening it again closes it.
pub fn toggle(s: &mut State, tx: &mut Tx) {
    if s.search.is_some() {
        s.search = None;
    } else {
        s.search = Some(Search {
            return_focus: tx.focused().map(str::to_owned),
            ..Search::default()
        });
    }
}

/// Opens search from the sidebar button.
pub fn open(s: &mut State, tx: &mut Tx) {
    if s.search.is_none() {
        toggle(s, tx);
    }
}

fn close(s: &mut State) {
    s.search = None;
}

/// Opens or runs the result at `index`, closing search.
fn activate(s: &mut State, index: usize, tx: &mut Tx) {
    let Some(search) = &s.search else { return };
    let items = search::flatten(&sections(s, search));
    let Some(item) = items.get(index).copied() else {
        return;
    };
    let actions = actions(s);
    close(s);
    match item {
        Item::Tool(tool) => s.go(Page::Tool(tool), tx),
        Item::Action(i) => match actions[i] {
            Action::GoHome => s.go(Page::Home, tx),
            Action::OpenSettings => s.go(Page::Settings, tx),
            Action::ToggleFavourite(tool, _) => s.toggle_favourite(tool),
        },
    }
}

/// Keys that work anywhere in the app, before the focused control sees them.
pub fn on_key_capture(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let ctrl = key.mods.ctrl || key.mods.cmd;
    match &key.key {
        Key::Text(t) if ctrl && !key.mods.alt && t.eq_ignore_ascii_case("k") => {
            toggle(s, tx);
            true
        }
        Key::Text(t) if ctrl && !key.mods.alt && t == "," => {
            close(s);
            s.go(Page::Settings, tx);
            true
        }
        Key::Tab if ctrl && s.search.is_some() => {
            if let Some(search) = &mut s.search {
                search.tab = search.tab.step(key.mods.shift);
                search.highlight = 0;
            }
            true
        }
        _ => false,
    }
}

/// Up, Down and Enter in the query field move the highlight and open the highlighted result.
fn on_query_key(s: &mut State, key: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(search) = &s.search else {
        return false;
    };
    if key.mods.ctrl || key.mods.alt || key.mods.shift {
        return false;
    }
    let count = search::flatten(&sections(s, search)).len();
    let highlight = search.highlight;
    let next = match key.key {
        Key::Down => (highlight + 1).min(count.saturating_sub(1)),
        Key::Up => highlight.saturating_sub(1),
        Key::Enter => {
            activate(s, highlight, tx);
            return true;
        }
        _ => return false,
    };
    if let Some(search) = &mut s.search {
        search.highlight = next;
    }
    tx.scroll_into_view(format!("result-{next}"));
    true
}

pub fn dialog(s: &State, search: &Search, t: &Theme, cx: &Cx<State>) -> El {
    let w = &t.w;
    let window_h = cx.window_height();
    let top = if window_h < 600.0 { 24.0 } else { 92.0 };
    let list_h = (window_h - top - 54.0 - 51.0 - 24.0).clamp(120.0, 392.0);
    let width = (cx.window_width() - 32.0).min(620.0);

    let sections = sections(s, search);
    let count = search::flatten(&sections).len();
    let highlight = search.highlight.min(count.saturating_sub(1));
    let actions = actions(s);

    let query = text_input(&search.query, ty::QUERY)
        .key("search-query")
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        // Taller than its text, so the click target is the search row rather than one line.
        .py(12.0)
        .color(w.text)
        .placeholder("Search tools and actions", w.faint)
        .label("Search tools and actions")
        .autofocus()
        .active_descendant(format!("result-{highlight}"))
        .on_edit_opt(|s: &mut State| s.search.as_mut().map(|x| &mut x.query))
        .on_input_change(|s: &mut State, _tx: &mut Tx| {
            if let Some(search) = &mut s.search {
                search.highlight = 0;
            }
        })
        .on_key_preview(on_query_key);

    let field = row()
        .key("search-field")
        .w_full()
        .h(54.0)
        .items_center()
        .gap(12.0)
        .pl(18.0)
        .pr(16.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], w.pop_border)
        .child(icon(&icons::SEARCH, 18.0).color(w.muted))
        .child(query)
        .child(kbd("Esc", t));

    let mut list = col()
        .key("search-results")
        .role("listbox")
        .label("Results")
        .w_full()
        .h(list_h)
        .padding(8.0)
        .scroll(ScrollSpec::default());
    if count == 0 {
        let q = search.query.text.trim();
        let message = if q.is_empty() {
            match search.tab {
                Tab::Recent => "Tools you open appear here.".to_owned(),
                Tab::Favourites => {
                    "No favourites yet. Choose the star on any tool to add it here.".to_owned()
                }
                _ => "Nothing to show.".to_owned(),
            }
        } else {
            format!("No tools or actions match \u{201c}{q}\u{201d}.")
        };
        list = list.child(
            text(message)
                .key("search-empty")
                .font(ty::NAV)
                .color(w.muted)
                .padding(12.0)
                .wrap(),
        );
    }
    let mut index = 0;
    for (n, section) in sections.iter().enumerate() {
        list = list.child(
            text(section.heading)
                .font(ty::CAPTION)
                .color(w.muted)
                .px(12.0)
                .pt(if n == 0 { 8.0 } else { 12.0 })
                .pb(6.0),
        );
        for item in &section.items {
            let on = index == highlight;
            list = list.child(match *item {
                Item::Tool(tool) => result_row(
                    index,
                    on,
                    &icons::FILE,
                    tool.name,
                    Some(tool.group.title()),
                    None,
                    t,
                ),
                Item::Action(i) => {
                    let a = actions[i];
                    result_row(index, on, a.glyph(), a.label(), None, a.keys(), t)
                }
            });
            index += 1;
        }
    }

    let mut tabs = row()
        .key("search-tabs")
        .role("tablist")
        .label("Filter results")
        .w_full()
        .gap(4.0)
        .padding(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], w.pop_border)
        .focus_group();
    for tab in Tab::ALL {
        let on = tab == search.tab;
        let b = row()
            .key(format!("search-tab-{}", tab.label().to_lowercase()))
            .role("tab")
            .label(tab.label())
            .a11y_selected(on)
            .focus_selected(on)
            .h(34.0)
            .px(14.0)
            .items_center()
            .radius(6.0)
            .font(if on { ty::NAV_STRONG } else { ty::NAV })
            .color(if on { w.text } else { w.muted })
            .hover_fill(w.sel)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 0.0, w.accent)
            .on_press(move |s: &mut State| {
                if let Some(search) = &mut s.search {
                    search.tab = tab;
                    search.highlight = 0;
                }
            })
            .child(
                text(tab.label())
                    .font(if on { ty::NAV_STRONG } else { ty::NAV })
                    .color(if on { w.text } else { w.muted }),
            );
        tabs = tabs.child(if on { b.fill(w.sel) } else { b });
    }

    let mut dialog = col()
        .key("search")
        .role("dialog")
        .label("Search")
        .modal(true, close)
        .w(width)
        .fill(w.pop)
        .border(1.0, w.pop_border)
        .radius(12.0)
        .shadow(24.0, 48.0, rune::Color::BLACK.alpha(0.28))
        .clip_rounded(12.0)
        .child(field)
        .child(list)
        .child(tabs);
    if let Some(key) = &search.return_focus {
        dialog = dialog.focus_return(key.clone());
    }

    col()
        .key("search-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .pt(top)
        .fill(w.scrim)
        .child(dialog)
}

fn result_row(
    index: usize,
    on: bool,
    glyph: &'static Icon,
    label: &'static str,
    detail: Option<&'static str>,
    keys: Option<&'static str>,
    t: &Theme,
) -> El {
    let w = &t.w;
    let mut r = row()
        .key(format!("result-{index}"))
        .role("option")
        .a11y_selected(on)
        .w_full()
        .h(38.0)
        .items_center()
        .gap(12.0)
        .px(12.0)
        .radius(6.0)
        .font(ty::NAV)
        .color(w.text)
        .hover_fill(w.sel)
        .on_press(move |s: &mut State, tx: &mut Tx| activate(s, index, tx))
        .child(icon(glyph, 16.0).color(w.muted))
        .child(
            text(label)
                .font(ty::NAV)
                .color(w.text)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if on {
        r = r.fill(w.sel);
    }
    if let Some(detail) = detail {
        r = r.child(text(detail).font(ty::BODY).color(w.muted));
    }
    if let Some(keys) = keys {
        r = r.child(kbd(keys, t));
    }
    r
}

fn kbd(keys: &'static str, t: &Theme) -> El {
    el().child(text(keys).font(ty::CAPTION).color(t.w.muted))
        .fill(t.w.kbd)
        .radius(4.0)
        .px(6.0)
        .py(1.0)
}
