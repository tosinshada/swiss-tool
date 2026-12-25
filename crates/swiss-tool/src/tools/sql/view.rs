//! The SQL formatter page.

use rune::{El, col, row};
use swiss_core::catalog::Tool;
use swiss_core::json::Indent;
use swiss_core::sql::{Case, Commas, Dialect};

use super::{Mode, Outcome, Sql};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::Theme;
use crate::ui::{self, Choice, CodeInput};

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> (El, bool) {
    let q = &s.sql;
    let stacked = main_width < ui::STACK_BELOW;
    let mut page = col()
        .key("sql")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "SQL formatter",
            "Lay out or minify SQL. It does not check that a query is valid.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices(q, t, overlays));
    if q.options.format.dialect == Dialect::SqlServer {
        page = page.child(ui::switch(
            "sql-expand",
            "Expand sp_executesql",
            q.options.expand,
            |s, _| s.sql.set_options(|o| o.expand = !o.expand),
            t,
        ));
    }
    let page = page.child(ui::code_pair(
        "sql-cards",
        input_card(q, t),
        output_card(q, t),
        stacked,
    ));
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn choices(q: &Sql, t: &Theme, overlays: &mut Vec<El>) -> El {
    let o = q.options;
    let mut choices = row()
        .key("sql-choices")
        .w_full()
        .items_end()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "sql-mode",
            "Mode",
            &["Format", "Minify"],
            o.mode as usize,
            |s, i, _| {
                s.sql
                    .set_options(|o| o.mode = if i == 0 { Mode::Format } else { Mode::Minify })
            },
            t,
        ))
        .child(ui::choice(
            Choice {
                key: "sql-dialect",
                label: "Dialect",
                options: &Dialect::ALL.map(Dialect::label),
                selected: o.format.dialect as usize,
                width: 150.0,
                picker: &q.dialect_picker,
                on_picker: |s| &mut s.sql.dialect_picker,
                on_pick: |s, i| s.sql.set_options(|o| o.format.dialect = Dialect::ALL[i]),
            },
            t,
            overlays,
        ))
        .child(ui::choice(
            Choice {
                key: "sql-keywords",
                label: "Keywords",
                options: &["Keep", "UPPER", "lower"],
                selected: o.format.case as usize,
                width: 100.0,
                picker: &q.case_picker,
                on_picker: |s| &mut s.sql.case_picker,
                on_pick: |s, i| {
                    s.sql
                        .set_options(|o| o.format.case = [Case::Keep, Case::Upper, Case::Lower][i])
                },
            },
            t,
            overlays,
        ));
    if o.mode == Mode::Format {
        choices = choices
            .child(ui::choice(
                Choice {
                    key: "sql-indent",
                    label: "Indent",
                    options: &["2 spaces", "4 spaces", "Tab"],
                    selected: o.format.indent as usize,
                    width: 110.0,
                    picker: &q.indent_picker,
                    on_picker: |s| &mut s.sql.indent_picker,
                    on_pick: |s, i| {
                        s.sql.set_options(|o| {
                            o.format.indent = [Indent::Two, Indent::Four, Indent::Tab][i]
                        })
                    },
                },
                t,
                overlays,
            ))
            .child(ui::choice(
                Choice {
                    key: "sql-commas",
                    label: "Commas",
                    options: &["After", "Before"],
                    selected: o.format.commas as usize,
                    width: 100.0,
                    picker: &q.commas_picker,
                    on_picker: |s| &mut s.sql.commas_picker,
                    on_pick: |s, i| {
                        s.sql
                            .set_options(|o| o.format.commas = [Commas::After, Commas::Before][i])
                    },
                },
                t,
                overlays,
            ));
    }
    choices
}

fn input_card(q: &Sql, t: &Theme) -> El {
    let actions = vec![
        ui::button("sql-paste", "Paste", true, super::paste, t),
        ui::button(
            "sql-clear",
            "Clear",
            true,
            |s: &mut State| s.sql.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "sql-input",
            label: "SQL to format",
            placeholder: "Paste or type SQL",
            edit: &q.input,
            on_edit: |s| &mut s.sql.input,
            on_change: |s, _| s.sql.recompute(),
            language: Some("sql"),
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("sql-input-card", "Input", t)
        .child(ui::card_header("SQL", actions, t))
        .child(editor);
    match &q.outcome {
        Outcome::Error(e) => {
            let go = ui::button("sql-error-go", "Go to error", true, super::go_to_error, t);
            card = card.child(ui::error_line("sql-error", &e.to_string(), Some(go), t));
        }
        Outcome::Done {
            warning: Some(e), ..
        } => {
            card = card.child(ui::info_line("sql-warning", &e.to_string(), t));
        }
        _ => {}
    }
    if let Some(note) = &q.note {
        card = card.child(ui::note_line("sql-note", note, t));
    }
    let status = if q.input.text.is_empty() {
        String::new()
    } else {
        ui::characters(&q.input.text)
    };
    card.child(ui::status("sql-input-status", status, t))
}

fn output_card(q: &Sql, t: &Theme) -> El {
    let has = q.output().is_some();
    let actions = vec![
        ui::button("sql-save", "Save as file", has, super::save, t),
        ui::primary_copy_button("sql-copy", q.copied.is("sql-copy"), has, super::copy, t),
    ];
    let heading = match q.options.mode {
        Mode::Format => "Formatted",
        Mode::Minify => "Minified",
    };
    let body = match &q.outcome {
        Outcome::Done { text, .. } => ui::code_output("sql-output", heading, text, Some("sql"), t),
        Outcome::Working => ui::hint_box("sql-hint", "Working…", t),
        Outcome::Error(_) => ui::hint_box("sql-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box("sql-hint", "Paste or type SQL to format it", t),
    };
    let mut card = ui::tool_card("sql-output-card", "Output", t)
        .child(ui::card_header(heading, actions, t))
        .child(body);
    if let Outcome::Done { notes, .. } = &q.outcome {
        for (i, note) in notes.iter().enumerate() {
            card = card.child(ui::info_line(format!("sql-about-{i}"), note, t));
        }
    }
    if let Some(note) = &q.output_note {
        card = card.child(ui::note_line("sql-output-note", note, t));
    }
    let status = q.output().map(ui::characters).unwrap_or_default();
    card.child(ui::status("sql-output-status", status, t))
}
