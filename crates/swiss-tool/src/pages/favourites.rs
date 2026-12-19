//! Favourites: every favourite tool, in the order added, each with a way to remove it.

use rune::{El, col, row, text};
use swiss_core::catalog::Tool;

use crate::State;
use crate::state::Page;
use crate::theme::{Theme, ty};
use crate::ui;

pub fn page(s: &State, t: &Theme) -> El {
    let page = col()
        .key("favourites")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Favourites",
            "The tools you starred, in the order you added them.",
            None,
            t,
        ));
    let favourites = s.history.favourites();
    if favourites.is_empty() {
        return page.child(
            ui::note(
                "No favourites yet. Choose the star on any tool to add it here.",
                t,
            )
            .key("favourites-empty"),
        );
    }
    let list = ui::card(t).key("favourite-list").w_full().px(16.0).py(4.0);
    let list = favourites.iter().enumerate().fold(list, |list, (i, tool)| {
        list.child(favourite_row(tool, i + 1 == favourites.len(), t))
    });
    page.child(list)
}

fn favourite_row(tool: &'static Tool, last: bool, t: &Theme) -> El {
    let w = &t.w;
    let mut r = row()
        .key(format!("favourite-{}", tool.id))
        .w_full()
        .h(56.0)
        .items_center()
        .gap(12.0);
    if !last {
        r = r.border_sides([0.0, 0.0, 1.0, 0.0], w.card_border);
    }
    r.child(
        col()
            .key(format!("open-favourite-{}", tool.id))
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .px(8.0)
            .py(6.0)
            .radius(4.0)
            .hover_fill(w.sel)
            .press_fill(w.sel)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 0.0, w.accent)
            .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(Page::Tool(tool), tx))
            .child(text(tool.name).font(ty::NAV).color(w.text).truncate())
            .child(
                text(format!("{} · {}", tool.group.title(), tool.summary))
                    .font(ty::CAPTION)
                    .color(w.muted)
                    .truncate(),
            ),
    )
    .child(ui::acting_on(
        ui::button(
            format!("remove-favourite-{}", tool.id),
            "Remove",
            true,
            move |s: &mut State| s.toggle_favourite(tool),
            t,
        ),
        "Remove",
        tool.name,
    ))
}
