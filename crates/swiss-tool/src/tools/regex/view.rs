//! The Regex tester page.

use rune::{El, ScrollSpec, TextHighlight, Tx, col, row, text};
use swiss_core::catalog::Tool;
use swiss_core::regex::{self as core, Flags, LISTED, Match};

use super::{Outcome, RegexTester};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput, LineInput};

pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let r = &s.regex;
    let stacked = main_width < ui::STACK_BELOW;
    let page = col()
        .key("regex")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Regex tester",
            "Test a regular expression against sample text and see every match and group.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(ui::code_pair(
            "regex-cards",
            input_card(r, t),
            matches_card(r, t),
            stacked,
        ));
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn flag(key: &str, label: &str, on: bool, toggle: fn(&mut State, &mut Tx), t: &Theme) -> El {
    ui::switch(key, label, on, toggle, t)
}

fn input_card(r: &RegexTester, t: &Theme) -> El {
    let error = match &r.outcome {
        Outcome::Error(e) => Some(e),
        _ => None,
    };
    let pattern = ui::line_input(
        LineInput {
            key: "regex-pattern",
            label: "Pattern",
            placeholder: r"A pattern, such as (?P<key>\w+)=(?P<value>\w*)",
            edit: &r.pattern,
            on_edit: |s| &mut s.regex.pattern,
            on_change: |s, _| s.regex.recompute(),
            mono: true,
            invalid: error.is_some(),
        },
        t,
    );
    let f = r.flags;
    let line = || row().gap(24.0).items_center();
    let flags = col()
        .key("regex-flags")
        .w_full()
        .gap(4.0)
        .child(
            line()
                .child(flag(
                    "regex-flag-i",
                    "Ignore case (i)",
                    f.ignore_case,
                    |s, _| s.regex.toggle(|f: &mut Flags| &mut f.ignore_case),
                    t,
                ))
                .child(flag(
                    "regex-flag-m",
                    "Multi-line (m)",
                    f.multi_line,
                    |s, _| s.regex.toggle(|f: &mut Flags| &mut f.multi_line),
                    t,
                )),
        )
        .child(line().child(flag(
            "regex-flag-s",
            "Dot matches line breaks (s)",
            f.dot_all,
            |s, _| s.regex.toggle(|f: &mut Flags| &mut f.dot_all),
            t,
        )))
        .child(line().child(flag(
            "regex-flag-x",
            "Verbose (x)",
            f.verbose,
            |s, _| s.regex.toggle(|f: &mut Flags| &mut f.verbose),
            t,
        )));
    let mut card = ui::tool_card("regex-input-card", "Pattern and text", t)
        .child(ui::card_header("Pattern", vec![], t))
        .child(pattern)
        .child(
            text("Rust regex syntax. Look-around and backreferences are not supported.")
                .key("regex-syntax")
                .font(ty::CAPTION)
                .color(t.w.faint)
                .wrap(),
        );
    if let Some(e) = error {
        card = card.child(ui::error_line("regex-error", &e.message, None, t));
        if let Some(at) = e.at {
            let caret = format!("{}{}\n{}^", "", r.pattern.text, " ".repeat(at - 1));
            card = card.child(
                text(caret)
                    .key("regex-error-at")
                    .font(ty::MONO)
                    .color(t.w.bad)
                    .px(12.0),
            );
        }
    }
    let highlights = highlights(r, t);
    let editor = ui::code_input(
        CodeInput {
            key: "regex-text",
            label: "Test text",
            placeholder: "Text to test the pattern against",
            edit: &r.text,
            on_edit: |s| &mut s.regex.text,
            on_change: |s, _| s.regex.recompute(),
            language: None,
            wrap: true,
        },
        move |e| e.text_highlights(highlights).reveal_caret_on_focus(true),
        t,
    );
    let status = match &r.outcome {
        Outcome::Found(f) => core::count_text(f.total),
        Outcome::Working => "Matching…".into(),
        _ => String::new(),
    };
    card.child(flags)
        .child(text("Test text").font(ty::CAPTION).color(t.w.muted))
        .child(editor)
        .child(ui::status("regex-status", status, t))
}

/// Matches in two alternating shades; empty matches as a thin bar.
fn highlights(r: &RegexTester, t: &Theme) -> Vec<TextHighlight> {
    let Outcome::Found(found) = &r.outcome else {
        return Vec::new();
    };
    let shades = [t.w.accent.alpha(0.22), t.w.accent.alpha(0.40)];
    found
        .ranges
        .iter()
        .enumerate()
        .map(|(i, &(start, end))| {
            if start == end {
                TextHighlight::caret(start, t.w.accent).caret_width(2.0)
            } else {
                TextHighlight::new(start..end, shades[i % 2])
            }
        })
        .collect()
}

fn matches_card(r: &RegexTester, t: &Theme) -> El {
    let card = ui::tool_card("regex-matches-card", "Matches", t).child(ui::card_header(
        "Matches",
        vec![],
        t,
    ));
    let found = match &r.outcome {
        Outcome::Found(found) => found,
        Outcome::Working => return card.child(ui::hint_box("regex-hint", "Working…", t)),
        Outcome::Error(_) => {
            return card.child(ui::hint_box(
                "regex-hint",
                "Fix the pattern to see matches.",
                t,
            ));
        }
        Outcome::Empty => {
            return card.child(ui::hint_box(
                "regex-hint",
                "Type a pattern and some text to test it",
                t,
            ));
        }
    };
    if found.total == 0 {
        return card.child(ui::hint_box("regex-hint", "No matches", t));
    }
    let items: Vec<El> = found
        .listed
        .iter()
        .enumerate()
        .map(|(i, m)| match_item(i, m, r.chosen == Some(i), t))
        .collect();
    let mut list = col()
        .key("regex-list")
        .role("list")
        .label("Matches")
        .w_full()
        .gap(6.0)
        .children(items);
    if found.total > LISTED {
        list = list.child(ui::info_line(
            "regex-more",
            &format!(
                "The first {} matches are listed. The rest are highlighted but not listed.",
                ui::thousands(LISTED as u64)
            ),
            t,
        ));
    }
    if found.total > core::HIGHLIGHTED {
        list = list.child(ui::info_line(
            "regex-more-highlights",
            &format!(
                "Only the first {} matches are highlighted.",
                ui::thousands(core::HIGHLIGHTED as u64)
            ),
            t,
        ));
    }
    card.child(
        col()
            .key("regex-list-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(list)
            .scroll(ScrollSpec::default()),
    )
}

fn show(text: &str) -> String {
    if text.is_empty() {
        "(empty)".to_owned()
    } else {
        text.to_owned()
    }
}

fn match_item(i: usize, m: &Match, chosen: bool, t: &Theme) -> El {
    let w = &t.w;
    let key = format!("regex-match-{i}");
    let head = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            text(format!("{}", i + 1))
                .font(ty::CAPTION)
                .color(w.muted)
                .w(28.0),
        )
        .child(
            text(show(&m.text))
                .key(format!("{key}-text"))
                .font(ty::MONO)
                .color(w.text)
                .wrap_anywhere()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(format!("Line {}, column {}", m.line, m.column))
                .key(format!("{key}-at"))
                .font(ty::CAPTION)
                .color(w.muted),
        );
    let mut body = col().w_full().gap(4.0).child(head);
    for g in &m.groups {
        let name = match &g.name {
            Some(n) => format!("{} {n}", g.number),
            None => g.number.to_string(),
        };
        let (value, muted) = match &g.text {
            Some(v) => (show(v), v.is_empty()),
            None => ("did not take part".to_owned(), true),
        };
        body = body.child(
            row()
                .key(format!("{key}-group-{}", g.number))
                .w_full()
                .gap(10.0)
                .pl(38.0)
                .child(text(name).font(ty::CAPTION).color(w.muted).w(90.0))
                .child(
                    text(value)
                        .key(format!("{key}-group-{}-value", g.number))
                        .font(if muted { ty::CAPTION } else { ty::MONO })
                        .color(if muted { w.faint } else { w.text })
                        .wrap_anywhere()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }
    let label = format!(
        "Match {}: {}, line {}, column {}",
        i + 1,
        show(&m.text),
        m.line,
        m.column
    );
    body.key(key)
        .role("button")
        .label(label)
        .px(10.0)
        .py(8.0)
        .radius(6.0)
        .border(1.0, if chosen { w.accent } else { w.card_border })
        .fill(if chosen { w.accent_soft } else { w.field })
        .focus_ring(2.0, 0.0, w.accent)
        .on_press(move |s: &mut State, tx: &mut Tx| super::choose(s, tx, i))
}
