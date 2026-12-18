//! The JSON ↔ YAML page.

use rune::{El, col, el, row, text};
use swiss_core::catalog::Tool;

use super::{Direction, JsonYaml, Outcome};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput};

fn languages(d: Direction) -> (&'static str, &'static str) {
    match d {
        Direction::JsonToYaml => ("JSON", "YAML"),
        Direction::YamlToJson => ("YAML", "JSON"),
    }
}

pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let j = &s.json_yaml;
    let stacked = main_width < ui::STACK_BELOW;
    let choices = row()
        .key("json-yaml-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "json-yaml-direction",
            "Direction",
            &["JSON → YAML", "YAML → JSON"],
            j.direction as usize,
            |s, i, _| {
                s.json_yaml.set_direction(if i == 0 {
                    Direction::JsonToYaml
                } else {
                    Direction::YamlToJson
                })
            },
            t,
        ))
        .child(ui::button(
            "json-yaml-swap",
            "Swap",
            true,
            |s: &mut State| s.json_yaml.swap(),
            t,
        ))
        .child(el().grow(1.0))
        .child(
            text("Output updates as you type")
                .font(ty::CAPTION)
                .color(t.w.faint),
        );
    let page = col()
        .key("json-yaml")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "JSON ↔ YAML",
            "Convert between JSON and YAML, keeping key order and numbers as written.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices)
        .child(ui::code_pair(
            "json-yaml-cards",
            input_card(j, t),
            output_card(j, t),
            stacked,
        ));
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn input_card(j: &JsonYaml, t: &Theme) -> El {
    let (from, _) = languages(j.direction);
    let actions = vec![
        ui::button("json-yaml-paste", "Paste", true, super::paste, t),
        ui::button(
            "json-yaml-clear",
            "Clear",
            true,
            |s: &mut State| s.json_yaml.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "json-yaml-input",
            label: if from == "JSON" {
                "JSON to convert"
            } else {
                "YAML to convert"
            },
            placeholder: if from == "JSON" {
                "Paste or type JSON"
            } else {
                "Paste or type YAML"
            },
            edit: &j.input,
            on_edit: |s| &mut s.json_yaml.input,
            on_change: |s, _| s.json_yaml.recompute(),
            language: Some(if from == "JSON" { "json" } else { "yaml" }),
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("json-yaml-input-card", "Input", t)
        .child(ui::card_header(from, actions, t))
        .child(editor);
    if let Outcome::Error(e) = &j.outcome {
        let go = ui::button(
            "json-yaml-error-go",
            "Go to error",
            true,
            super::go_to_error,
            t,
        );
        card = card.child(ui::error_line(
            "json-yaml-error",
            &e.to_string(),
            Some(go),
            t,
        ));
    }
    if let Some(note) = &j.note {
        card = card.child(ui::note_line("json-yaml-note", note, t));
    }
    let status = if j.input.text.is_empty() {
        String::new()
    } else {
        ui::characters(&j.input.text)
    };
    card.child(ui::status("json-yaml-status", status, t))
}

fn output_card(j: &JsonYaml, t: &Theme) -> El {
    let (from, to) = languages(j.direction);
    let has = j.output().is_some();
    let actions = vec![
        ui::button("json-yaml-save", "Save as file", has, super::save, t),
        ui::primary_copy_button(
            "json-yaml-copy",
            j.copied.is("json-yaml-copy"),
            has,
            super::copy,
            t,
        ),
    ];
    let language = if to == "JSON" { "json" } else { "yaml" };
    let body = match &j.outcome {
        Outcome::Done { text, .. } => {
            ui::code_output("json-yaml-output", to, text, Some(language), t)
        }
        Outcome::Working => ui::hint_box("json-yaml-hint", "Working…", t),
        Outcome::Error(_) => ui::hint_box("json-yaml-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box(
            "json-yaml-hint",
            &format!("Paste or type {from} to convert it"),
            t,
        ),
    };
    let mut card = ui::tool_card("json-yaml-output-card", "Output", t)
        .child(ui::card_header(to, actions, t))
        .child(body);
    if let Outcome::Done { notes, .. } = &j.outcome {
        for (i, note) in notes.iter().enumerate() {
            card = card.child(ui::info_line(format!("json-yaml-notes-{i}"), note, t));
        }
    }
    if let Some(note) = &j.output_note {
        card = card.child(ui::note_line("json-yaml-output-note", note, t));
    }
    let status = j.output().map(ui::characters).unwrap_or_default();
    card.child(ui::status("json-yaml-output-status", status, t))
}
