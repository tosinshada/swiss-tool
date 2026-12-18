//! Home: smart paste, favourites as cards and the last few tools. The clipboard is read only
//! when the user pastes.

use rune::{Cx, El, GridTrack, Tx, col, row, text};
use swiss_core::catalog::Tool;

use crate::State;
use crate::pages::{ago, tool_list_row};
use crate::smart_paste::{self, SmartPaste};
use crate::state::Page;
use crate::theme::icons;
use crate::theme::{Theme, ty};
use crate::ui;

/// How many recent tools Home lists.
const HOME_RECENT: usize = 5;

pub fn page(s: &State, columns: usize, t: &Theme, cx: &Cx<State>) -> El {
    col()
        .key("home")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Home",
            "Paste anything to find the tool for it. Nothing leaves this PC.",
            None,
            t,
        ))
        .child(paste_area(&s.smart_paste, t))
        .child(favourites(s, columns, t))
        .child(recent(s, t, cx))
}

fn favourites(s: &State, columns: usize, t: &Theme) -> El {
    let section = col()
        .key("home-favourites")
        .role("region")
        .label("Favourites")
        .w_full()
        .gap(8.0)
        .pt(4.0);
    let section = section.child(ui::heading("Favourites", t));
    let favourites = s.history.favourites();
    if favourites.is_empty() {
        return section.child(
            ui::note(
                "No favourites yet. Choose the star on any tool to add it here.",
                t,
            )
            .key("home-favourites-empty"),
        );
    }
    let grid = col()
        .key("home-favourite-cards")
        .w_full()
        .gap(10.0)
        .grid_columns(&vec![GridTrack::new(0.0, 1.0); columns]);
    section.child(
        favourites
            .iter()
            .fold(grid, |grid, tool| grid.child(favourite_card(tool, t))),
    )
}

fn favourite_card(tool: &'static Tool, t: &Theme) -> El {
    let w = &t.w;
    ui::card(t)
        .key(format!("home-favourite-{}", tool.id))
        .min_w(0.0)
        .gap(4.0)
        .padding(12.0)
        .hover_fill(w.sel)
        .press_fill(w.sel)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, w.accent)
        .label(tool.name)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(Page::Tool(tool), tx))
        .child(text(tool.name).font(ty::HEADING).color(w.text).truncate())
        .child(
            text(tool.summary)
                .font(ty::CAPTION)
                .color(w.muted)
                .truncate(),
        )
}

fn recent(s: &State, t: &Theme, cx: &Cx<State>) -> El {
    let section = col()
        .key("home-recent")
        .role("region")
        .label("Recent")
        .w_full()
        .pt(4.0);
    let section = section.child(ui::heading("Recent", t).pb(6.0));
    let visits = &s.history.recent()[..s.history.recent().len().min(HOME_RECENT)];
    if visits.is_empty() {
        return section.child(ui::note("Tools you open appear here.", t).key("home-recent-empty"));
    }
    visits
        .iter()
        .enumerate()
        .fold(section, |section, (i, visit)| {
            section.child(tool_list_row(
                format!("home-recent-{}", visit.tool.id),
                visit.tool,
                Some(ago(visit.at, cx)),
                i + 1 == visits.len(),
                t,
            ))
        })
}

fn paste_area(p: &SmartPaste, t: &Theme) -> El {
    let w = &t.w;
    let area = ui::card(t)
        .key("home-paste")
        .role("region")
        .label("Smart paste")
        .w_full()
        .gap(10.0)
        .padding(16.0);
    let Some(summary) = p.summary() else {
        let hint = row()
            .w_full()
            .gap(12.0)
            .items_center()
            .child(icon_box(t))
            .child(
                text("Paste anything (Ctrl+V) to see which tools can use it")
                    .key("home-paste-hint")
                    .font(ty::BODY)
                    .color(w.muted)
                    .wrap()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(ui::primary_button(
                "home-paste-button",
                "Paste",
                Some(&icons::PASTE),
                true,
                smart_paste::paste,
                t,
            ));
        let area = area.child(hint);
        return if p.empty {
            area.child(empty_line(t))
        } else {
            area
        };
    };
    let pasted = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(ui::heading("You pasted", t))
        .child(
            text(summary)
                .key("home-paste-summary")
                .font(ty::BODY)
                .color(w.muted)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(ui::button(
            "home-paste-clear",
            "Clear",
            true,
            |s: &mut State| s.smart_paste.clear(),
            t,
        ));
    let mut area = area.child(pasted);
    if p.empty {
        area = area.child(empty_line(t));
    }
    let suggestions = &p.suggestions;
    if suggestions.private_key {
        return area.child(ui::info_line(
            "home-paste-private-key",
            swiss_core::paste::PRIVATE_KEY,
            t,
        ));
    }
    if !suggestions.recognised() {
        area =
            area.child(ui::note("No tool recognises this text.", t).key("home-paste-unrecognised"));
    }
    let mut list = col()
        .key("home-suggestions")
        .role("list")
        .label("Suggested tools")
        .w_full()
        .child(ui::heading("Suggested tools", t).pb(6.0));
    let last = suggestions.items.len().saturating_sub(1);
    for (i, suggestion) in suggestions.items.iter().enumerate() {
        list = list.child(suggestion_row(i, suggestion, i == last, t));
    }
    area.child(list)
}

fn icon_box(t: &Theme) -> El {
    rune::el()
        .size(36.0, 36.0)
        .center()
        .radius(6.0)
        .fill(t.w.accent_soft)
        .child(rune::icon(&icons::CLIPBOARD, 18.0).color(t.w.accent))
}

fn empty_line(t: &Theme) -> El {
    ui::status("home-paste-empty", smart_paste::EMPTY.to_owned(), t)
}

fn suggestion_row(
    i: usize,
    suggestion: &swiss_core::paste::Suggestion,
    last: bool,
    t: &Theme,
) -> El {
    let w = &t.w;
    let tool = suggestion.tool;
    let key = format!("home-suggestion-{}", tool.id);
    let mut name = row()
        .gap(8.0)
        .items_center()
        .child(text(tool.name).font(ty::HEADING).color(w.text));
    if suggestion.best {
        name = name.child(
            text("Best match")
                .key("home-best-match")
                .font(ty::CAPTION)
                .color(w.accent),
        );
    }
    let on_open = move |s: &mut State, tx: &mut Tx| smart_paste::open(s, i, tx);
    let open = if suggestion.best {
        ui::primary_button(format!("{key}-open"), "Open", None, true, on_open, t)
    } else {
        ui::button(format!("{key}-open"), "Open", true, on_open, t)
    }
    .label(format!("Open {}", tool.name));
    let item = row()
        .key(key)
        .role("listitem")
        .w_full()
        .gap(12.0)
        .px(10.0)
        .py(8.0)
        .radius(6.0)
        .items_center()
        .child(
            col().gap(2.0).grow(1.0).min_w(0.0).child(name).child(
                text(suggestion.reason.clone())
                    .font(ty::CAPTION)
                    .color(w.muted)
                    .wrap(),
            ),
        )
        .child(open);
    let item = if suggestion.best {
        item.fill(w.accent_soft)
    } else {
        item
    };
    if last {
        item
    } else {
        item.border_sides([0.0, 0.0, 1.0, 0.0], w.card_border)
    }
}
