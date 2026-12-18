//! The page shown for a tool that is not built yet.

use rune::El;
use swiss_core::catalog::Tool;

use crate::State;
use crate::pages::favourite_button;
use crate::theme::Theme;
use crate::ui;

pub fn page(s: &State, tool: &'static Tool, t: &Theme) -> El {
    rune::col()
        .key(format!("tool-page-{}", tool.id))
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            tool.name,
            tool.summary,
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(
            ui::card(t)
                .key("not-built")
                .w_full()
                .padding(16.0)
                .child(ui::note("This tool arrives in a later build.", t)),
        )
}
