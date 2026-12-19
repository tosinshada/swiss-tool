//! The Text compare page.

use rune::{El, Tx, col, row, text};
use rune_kit::diff::DiffView;
use swiss_core::catalog::Tool;

use super::{Compare, Layout, Outcome, Which};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput};

/// Each pane's height.
const PANE_HEIGHT: f32 = 168.0;
/// The differences' height when the page scrolls.
const STACKED_DIFF_HEIGHT: f32 = 420.0;

pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let c = &s.compare;
    let narrow = main_width < ui::STACK_BELOW;
    let panes = if narrow {
        col().key("compare-panes").w_full().gap(14.0)
    } else {
        row().key("compare-panes").w_full().gap(16.0)
    }
    .child(pane_card(c, Which::Original, narrow, t))
    .child(pane_card(c, Which::Changed, narrow, t));
    let mut differences = differences_card(s, narrow, t);
    differences = if narrow {
        differences.h(STACKED_DIFF_HEIGHT)
    } else {
        differences.grow(1.0).min_h(0.0)
    };
    let page = col()
        .key("compare")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Text compare",
            "See what changed between two texts, line by line and word by word.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices(c, narrow, t))
        .child(panes)
        .child(differences);
    if narrow {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn choices(c: &Compare, narrow: bool, t: &Theme) -> El {
    let layout = ui::segmented(
        "compare-layout",
        "Layout",
        &["Side by side", "Inline"],
        if c.layout == Layout::Inline { 1 } else { 0 },
        |s: &mut State, i: usize, _: &mut Tx| {
            s.compare.set_layout(if i == 1 {
                Layout::Inline
            } else {
                Layout::SideBySide
            })
        },
        t,
    );
    let mut bar = row()
        .key("compare-choices")
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .items_center()
        .child(layout)
        .child(ui::switch(
            "compare-ignore-whitespace",
            "Ignore whitespace",
            c.ignore.whitespace,
            |s, _| s.compare.toggle_whitespace(),
            t,
        ))
        .child(ui::switch(
            "compare-ignore-case",
            "Ignore case",
            c.ignore.case,
            |s, _| s.compare.toggle_case(),
            t,
        ));
    if !narrow {
        bar = bar.child(row().grow(1.0));
    }
    bar.child(ui::button(
        "compare-swap",
        "Swap sides",
        true,
        |s: &mut State| s.compare.swap(),
        t,
    ))
}

fn pane_card(c: &Compare, which: Which, narrow: bool, t: &Theme) -> El {
    let pane = c.pane(which);
    let (key, paste_key, open_key, label, placeholder) = match which {
        Which::Original => (
            "compare-original",
            "compare-original-paste",
            "compare-original-open",
            "Original text",
            "Paste, type or drop the original text",
        ),
        Which::Changed => (
            "compare-changed",
            "compare-changed-paste",
            "compare-changed-open",
            "Changed text",
            "Paste, type or drop the changed text",
        ),
    };
    // Both sides have Paste and Open…, so each names its side: "Paste original text".
    let item = label.to_lowercase();
    let actions = vec![
        ui::acting_on(
            ui::button(
                paste_key,
                "Paste",
                true,
                move |_: &mut State, tx: &mut Tx| super::paste(which, tx),
                t,
            ),
            "Paste",
            &item,
        ),
        ui::acting_on(
            ui::button(
                open_key,
                "Open…",
                true,
                move |_: &mut State, tx: &mut Tx| super::choose_file(which, tx),
                t,
            ),
            "Open…",
            &item,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key,
            label,
            placeholder,
            edit: &pane.edit,
            on_edit: match which {
                Which::Original => |s| &mut s.compare.original.edit,
                Which::Changed => |s| &mut s.compare.changed.edit,
            },
            on_change: |s, _| s.compare.recompute(),
            language: None,
            wrap: false,
        },
        |e| e.line_numbers(true),
        t,
    );
    let heading = pane.label(which);
    let mut card = ui::tool_card(format!("{key}-card"), &heading, t)
        .child(
            row()
                .w_full()
                .h(28.0)
                .items_center()
                .gap(8.0)
                .child(ui::heading(&heading, t).truncate().grow(1.0).min_w(0.0))
                .children(actions),
        )
        .child(editor.h(PANE_HEIGHT));
    if let Some(error) = &pane.error {
        card = card.child(ui::error_line(format!("{key}-error"), error, None, t));
    }
    if c.drop_hover == Some(which) {
        card = card.border(2.0, t.w.accent);
    }
    let card = card
        .on_drop_files(
            move |s: &mut State, paths: &[std::path::PathBuf], _: &mut Tx| {
                s.compare.drop_files(which, paths)
            },
        )
        .on_drop_hover(move |s: &mut State, over: bool, _: &mut Tx| {
            s.compare.drop_hover = if over { Some(which) } else { None }
        });
    if narrow {
        card.w_full()
    } else {
        card.grow(1.0).w(0.0)
    }
}

/// "4 changed · 1 added", with changed and removed counts in red and added in green.
fn summary_line(summary: String, t: &Theme) -> El {
    let parts: Vec<&str> = summary.split(" · ").collect();
    let counted = parts
        .iter()
        .all(|p| p.ends_with(" changed") || p.ends_with(" added") || p.ends_with(" removed"));
    if !counted {
        return ui::status("compare-summary", summary, t);
    }
    let caption = |line: String, color| text(line).font(ty::CAPTION).color(color);
    let mut line = row()
        .key("compare-summary")
        // A role keeps the row, and so its live region, in the accessibility tree.
        .role("status")
        .items_center()
        .live_region(rune::LiveRegion::Polite);
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            line = line.child(caption(" · ".into(), t.w.faint));
        }
        let color = if part.ends_with(" added") {
            t.w.ok
        } else {
            t.w.bad
        };
        line = line.child(caption((*part).to_owned(), color));
    }
    line
}

fn differences_card(s: &State, narrow: bool, t: &Theme) -> El {
    let c = &s.compare;
    let summary = match &c.outcome {
        Outcome::Done { summary, .. } => summary.clone(),
        Outcome::Working => "Comparing…".into(),
        Outcome::Empty => String::new(),
    };
    let header = row()
        .w_full()
        .h(28.0)
        .items_center()
        .gap(8.0)
        .child(ui::heading("Differences", t).grow(1.0).min_w(0.0))
        .child(summary_line(summary, t));
    let card = ui::tool_card("compare-differences", "Differences", t).child(header);
    let body = match &c.outcome {
        Outcome::Empty => ui::hint_box(
            "compare-hint",
            "Paste, type or open two texts to see what changed",
            t,
        ),
        Outcome::Working => ui::hint_box("compare-hint", "Comparing…", t),
        Outcome::Done {
            identical: true, ..
        } => ui::hint_box(
            "compare-hint",
            "No differences. The two texts are the same.",
            t,
        ),
        Outcome::Done { .. } => {
            let inline = narrow || c.layout == Layout::Inline;
            let view = if inline {
                DiffView::new(
                    |s: &State| &s.compare.unified,
                    |s: &mut State| &mut s.compare.unified,
                )
                .key("compare-diff-inline")
            } else {
                DiffView::new(
                    |s: &State| &s.compare.split,
                    |s: &mut State| &mut s.compare.split,
                )
                .key("compare-diff-side-by-side")
            };
            ui::field(t)
                .clip_rounded(4.0)
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .child(view.header_height(0.0).scroll_bar(true).build(s, &t.k))
        }
    };
    card.child(body.grow(1.0).min_h(0.0))
}
