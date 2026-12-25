//! The CSV ↔ JSON page.

use std::borrow::Cow;

use rune::{Align, El, KeyEvent, Tx, col, el, row};
use rune_kit::{Cell, Table, TableColumn};
use swiss_core::catalog::Tool;
use swiss_core::csv::Separator;

use super::{COLUMNS, CsvJson, Direction, Outcome, View};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, Choice, CodeInput};

/// The input's text height.
const INPUT_HEIGHT: f32 = 88.0;

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> (El, bool) {
    let c = &s.csv_json;
    let narrow = main_width < ui::STACK_BELOW;
    let trailing = row()
        .gap(8.0)
        .items_center()
        .child(ui::button(
            "csv-json-swap",
            "Swap",
            true,
            |s: &mut State| s.csv_json.swap(),
            t,
        ))
        .child(favourite_button(s, tool, t));
    let output = output_card(s, t);
    let page = col()
        .key("csv-json")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "CSV ↔ JSON",
            "Convert CSV to JSON and back, or look at the rows as a table.",
            Some(trailing),
            t,
        ))
        .child(choices(c, t, overlays))
        .child(input_card(c, t))
        .child(if narrow {
            output.h(420.0)
        } else {
            output.grow(1.0).min_h(0.0)
        })
        .on_drop_files(|s: &mut State, paths: &[std::path::PathBuf], _: &mut Tx| {
            s.csv_json.drop_files(paths)
        })
        .on_drop_hover(|s: &mut State, over: bool, _: &mut Tx| s.csv_json.drop_hover = over);
    if narrow {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn choices(c: &CsvJson, t: &Theme, overlays: &mut Vec<El>) -> El {
    let o = c.options;
    let bar = row()
        .key("csv-json-choices")
        .w_full()
        .items_end()
        .gap(8.0)
        .flex_wrap()
        .child(ui::segmented_named(
            "csv-json-direction",
            "Direction",
            &[
                ("to-json".into(), "CSV → JSON".into()),
                ("to-csv".into(), "JSON → CSV".into()),
            ],
            o.direction as usize,
            |s, i, _| {
                s.csv_json
                    .set_options(|o| o.direction = [Direction::CsvToJson, Direction::JsonToCsv][i])
            },
            t,
        ));
    let index = |separator: Separator| {
        Separator::ALL
            .iter()
            .position(|s| *s == separator)
            .unwrap_or_default()
    };
    match o.direction {
        Direction::CsvToJson => bar
            .child(ui::choice(
                Choice {
                    key: "csv-json-separator",
                    label: "Separator",
                    options: &["Auto", "Comma", "Semicolon", "Tab", "Pipe"],
                    selected: o.read.map_or(0, |s| index(s) + 1),
                    width: 104.0,
                    picker: &c.separator_picker,
                    on_picker: |s| &mut s.csv_json.separator_picker,
                    on_pick: |s, i| {
                        s.csv_json.set_options(|o| {
                            o.read = i.checked_sub(1).map(|i| Separator::ALL[i]);
                        })
                    },
                },
                t,
                overlays,
            ))
            .child(ui::switch(
                "csv-json-header",
                "First row is a header",
                o.header,
                |s, _| s.csv_json.set_options(|o| o.header = !o.header),
                t,
            ))
            .child(ui::switch(
                "csv-json-types",
                "Detect numbers and booleans",
                o.types,
                |s, _| s.csv_json.set_options(|o| o.types = !o.types),
                t,
            )),
        Direction::JsonToCsv => bar
            .child(ui::choice(
                Choice {
                    key: "csv-json-separator",
                    label: "Separator",
                    options: &Separator::ALL.map(Separator::label),
                    selected: index(o.write.separator),
                    width: 104.0,
                    picker: &c.separator_picker,
                    on_picker: |s| &mut s.csv_json.separator_picker,
                    on_pick: |s, i| {
                        s.csv_json
                            .set_options(|o| o.write.separator = Separator::ALL[i])
                    },
                },
                t,
                overlays,
            ))
            .child(ui::choice(
                Choice {
                    key: "csv-json-quotes",
                    label: "Quotes",
                    options: &["When needed", "Always"],
                    selected: usize::from(o.write.always_quote),
                    width: 128.0,
                    picker: &c.quotes_picker,
                    on_picker: |s| &mut s.csv_json.quotes_picker,
                    on_pick: |s, i| s.csv_json.set_options(|o| o.write.always_quote = i == 1),
                },
                t,
                overlays,
            ))
            .child(ui::choice(
                Choice {
                    key: "csv-json-endings",
                    label: "Line endings",
                    options: &["CRLF", "LF"],
                    selected: usize::from(!o.write.crlf),
                    width: 90.0,
                    picker: &c.endings_picker,
                    on_picker: |s| &mut s.csv_json.endings_picker,
                    on_pick: |s, i| s.csv_json.set_options(|o| o.write.crlf = i == 0),
                },
                t,
                overlays,
            ))
            .child(ui::switch(
                "csv-json-write-header",
                "Header row",
                o.write.header,
                |s, _| s.csv_json.set_options(|o| o.write.header = !o.write.header),
                t,
            )),
    }
}

fn input_name(c: &CsvJson) -> &'static str {
    match c.options.direction {
        Direction::CsvToJson => "CSV",
        Direction::JsonToCsv => "JSON",
    }
}

fn input_card(c: &CsvJson, t: &Theme) -> El {
    let name = input_name(c);
    let to_json = c.options.direction == Direction::CsvToJson;
    let actions = vec![
        ui::button("csv-json-paste", "Paste", true, super::paste, t),
        ui::button("csv-json-open", "Open…", true, super::choose_file, t),
        ui::button(
            "csv-json-clear",
            "Clear",
            true,
            |s: &mut State| s.csv_json.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "csv-json-input",
            label: if to_json {
                "CSV to convert"
            } else {
                "JSON to convert"
            },
            placeholder: if to_json {
                "Paste, type or drop CSV"
            } else {
                "Paste, type or drop JSON"
            },
            edit: &c.input.edit,
            on_edit: |s| &mut s.csv_json.input.edit,
            on_change: |s, _| s.csv_json.recompute(),
            language: (!to_json).then_some("json"),
            wrap: false,
        },
        |e| e.rows(1),
        t,
    );
    let heading = match (&c.input.file, c.input.edit.text.is_empty()) {
        (Some(file), _) => format!("{name} · {file}"),
        _ => name.to_owned(),
    };
    let mut card = ui::tool_card("csv-json-input-card", name, t)
        .child(ui::card_header(&heading, actions, t))
        .child(editor.h(INPUT_HEIGHT));
    if let Outcome::Error(e) = &c.outcome {
        let go = ui::button(
            "csv-json-error-go",
            "Go to error",
            true,
            super::go_to_error,
            t,
        );
        card = card.child(ui::error_line(
            "csv-json-error",
            &e.to_string(),
            Some(go),
            t,
        ));
    }
    if let Some(error) = &c.input.error {
        card = card.child(ui::error_line("csv-json-file-error", error, None, t));
    }
    if c.drop_hover {
        card = card.border(2.0, t.w.accent);
    }
    let count = |n: usize, one: &str| {
        format!(
            "{} {one}{}",
            ui::thousands(n as u64),
            if n == 1 { "" } else { "s" }
        )
    };
    let status = match &c.outcome {
        Outcome::Done {
            converted,
            separator,
        } => {
            let mut line = format!(
                "{} · {}",
                count(converted.rows.len(), "row"),
                count(converted.rows.names.len(), "column")
            );
            if to_json {
                line.push_str(&format!(" · separated by {}", separator.label()));
            }
            line
        }
        _ if c.input.edit.text.is_empty() => String::new(),
        _ => ui::characters(&c.input.edit.text),
    };
    card.child(ui::status("csv-json-status", status, t))
}

fn output_card(s: &State, t: &Theme) -> El {
    let c = &s.csv_json;
    let (from, to, language) = match c.options.direction {
        Direction::CsvToJson => ("CSV", "JSON", Some("json")),
        Direction::JsonToCsv => ("JSON", "CSV", None),
    };
    let has = c.converted().is_some();
    let header = row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(ui::segmented(
            "csv-json-view",
            "View",
            &["Text", "Table"],
            c.view as usize,
            |s, i, _| s.csv_json.view = [View::Text, View::Table][i],
            t,
        ))
        .child(row().grow(1.0))
        .child(ui::button(
            "csv-json-save",
            "Save as file",
            has,
            super::save,
            t,
        ))
        .child(ui::primary_copy_button(
            "csv-json-copy",
            c.copied.is("csv-json-copy"),
            has,
            super::copy,
            t,
        ));
    let body = match &c.outcome {
        Outcome::Done { converted, .. } if c.view == View::Text => {
            ui::code_output("csv-json-output", to, &converted.text, language, t)
        }
        Outcome::Done { converted, .. } if converted.rows.is_empty() => {
            ui::hint_box("csv-json-hint", "There are no rows to show.", t)
        }
        Outcome::Done { .. } => table(s, t),
        Outcome::Working => ui::hint_box("csv-json-hint", "Working…", t),
        Outcome::Error(_) => ui::hint_box("csv-json-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box(
            "csv-json-hint",
            &format!("Paste or type {from} to convert it"),
            t,
        ),
    };
    let mut card = ui::tool_card("csv-json-output-card", "Output", t)
        .child(header)
        .child(body);
    let mut status = String::new();
    if let Some(converted) = c.converted() {
        for (i, note) in converted.notes.iter().enumerate() {
            card = card.child(ui::info_line(format!("csv-json-about-{i}"), note, t));
        }
        let columns = converted.rows.names.len();
        status = match (c.view, c.selected_row()) {
            (View::Text, _) => ui::characters(&converted.text),
            (View::Table, _) if c.copied.is("csv-json-row") => format!("Copied the row as {to}."),
            (View::Table, Some(row)) => format!(
                "Row {} selected. Ctrl+C copies it as {to}.",
                ui::thousands(row as u64 + 1)
            ),
            (View::Table, None) => format!("Select a row to copy it as {to}."),
        };
        if c.view == View::Table && columns > COLUMNS {
            card = card.child(ui::info_line(
                "csv-json-columns",
                &format!(
                    "The table shows the first {COLUMNS} of {} columns. Copy and Save as file give all of them.",
                    ui::thousands(columns as u64)
                ),
                t,
            ));
        }
    }
    if let Some(note) = &c.output_note {
        card = card.child(ui::note_line("csv-json-output-note", note, t));
    }
    card.child(ui::status("csv-json-output-status", status, t))
}

fn table(s: &State, t: &Theme) -> El {
    let names = s
        .csv_json
        .converted()
        .map(|c| c.rows.names.as_slice())
        .unwrap_or_default();
    let faint = t.w.faint;
    let mut table = Table::new(
        |s: &State| &s.csv_json.table,
        |s: &mut State| &mut s.csv_json.table,
        |s: &State| s.csv_json.converted().map_or(0, |c| c.rows.len()),
        |_: &State, i| Cow::Owned(i.to_string()),
    )
    .name("Rows")
    .column(
        TableColumn::new("row", "")
            .label("Row")
            .width(56.0)
            .max(90.0)
            .align(Align::End)
            .row_header(true),
    )
    .cell(move |s: &State, i: usize, column: &str| {
        if column == "row" {
            return Cell::text((i + 1).to_string()).mono().color(faint);
        }
        let text = column
            .parse()
            .ok()
            .and_then(|c| s.csv_json.converted()?.rows.cell(i, c))
            .unwrap_or_default();
        // A cell shows on one line, and the start of a long one.
        let end = text.char_indices().nth(200).map_or(text.len(), |(i, _)| i);
        Cell::text(text[..end].replace(['\r', '\n', '\t'], " ")).mono()
    });
    for (i, name) in names.iter().take(COLUMNS).enumerate() {
        table = table.column(
            TableColumn::new(i.to_string(), name.as_str())
                .flex(1.0)
                .min(110.0),
        );
    }
    // The names and row numbers stay in view, so they are drawn on the field's own colour.
    let mut kit = t.k.clone();
    kit.c.bg_base = t.w.field;
    let mut style = ui::table_style(29.0, t);
    style.header_height = 32.0;
    style.header_font = ty::BODY_STRONG;
    style.header_text = t.w.text;
    let table = table
        .style(style)
        .scroll_wide(true)
        .virtual_columns(true)
        .frozen_columns(1)
        .scroll_bar(true)
        .build(s, &kit);
    ui::field(t).child(el().w_full().h_full().child(table).on_key(
        |s: &mut State, key: &KeyEvent, tx: &mut Tx| key.is_command('c') && super::copy_row(s, tx),
    ))
}
