//! Recent: the last tools opened, most recent first, with when each was opened.

use rune::{Cx, El, col};

use crate::State;
use crate::pages::{ago, tool_list_row};
use crate::ui;

pub fn page(s: &State, t: &crate::theme::Theme, cx: &Cx<State>) -> El {
    let page = col()
        .key("recent")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Recent",
            "The last 10 tools you opened. What you put in them is never kept.",
            None,
            t,
        ));
    let visits = s.history.recent();
    if visits.is_empty() {
        return page.child(ui::note("Tools you open appear here.", t));
    }
    let list = ui::card(t).key("recent-list").w_full().px(16.0).py(4.0);
    page.child(visits.iter().enumerate().fold(list, |list, (i, visit)| {
        list.child(tool_list_row(
            format!("recent-{}", visit.tool.id),
            visit.tool,
            Some(ago(visit.at, cx)),
            i + 1 == visits.len(),
            t,
        ))
    }))
}
