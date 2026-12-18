//! Placeholder shell: it lists the tools and shows which one is open. The UI design phase decides
//! how the app really looks.

use rune::{Cx, El, col, text};
use rune_kit::Kit;
use rune_kit::shell::{Sidebar, SidebarRow, SidebarSection, SplitView};
use swiss_core::catalog::{Group, Tool};

use crate::State;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let k = Kit::neutral(cx.system_dark());
    SplitView::new(page(s.tool, &k))
        .sidebar(&s.sidebar, |s: &mut State| &mut s.sidebar, sidebar(s, &k))
        .reduced_motion(cx.is_reduced_motion())
        .build(&k)
}

fn sidebar(s: &State, k: &Kit) -> El {
    Group::ALL
        .into_iter()
        .fold(Sidebar::new().label("Tools"), |sidebar, group| {
            let rows: Vec<El> = group
                .tools()
                .map(|tool| tool_row(tool, s.tool == tool, k))
                .collect();
            sidebar.section(SidebarSection::new(group.title()).rows(rows))
        })
        .build(k)
}

fn tool_row(tool: &'static Tool, selected: bool, k: &Kit) -> El {
    SidebarRow::new(tool.name)
        .selected(selected)
        .on_select(move |s: &mut State, _| s.tool = tool)
        .build(k)
        .key(format!("tool-{}", tool.id))
}

fn page(tool: &Tool, k: &Kit) -> El {
    col()
        .key("page")
        .w_full()
        .padding(24.0)
        .gap(8.0)
        .child(
            text(tool.name)
                .key("page-title")
                .font(k.ty.body_medium)
                .color(k.c.text_base),
        )
        .child(text(tool.summary).font(k.ty.body).color(k.c.text_muted))
        .child(
            text("This tool is not built yet.")
                .font(k.ty.body)
                .color(k.c.text_faint),
        )
}
