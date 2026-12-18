//! Home: favourites as cards and the last few tools. It never reads the clipboard.

use rune::{Cx, El, GridTrack, col, text};
use swiss_core::catalog::Tool;

use crate::State;
use crate::pages::{ago, tool_list_row};
use crate::state::Page;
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
            "Your tools, in one place. Nothing leaves this PC.",
            None,
            t,
        ))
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
