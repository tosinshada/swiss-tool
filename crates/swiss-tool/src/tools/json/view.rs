//! The JSON formatter page.

use rune::{El, col, el, row, text};
use swiss_core::catalog::Tool;
use swiss_core::json::Indent;

use super::{Json, Mode, Outcome};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput};

pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let j = &s.json;
    let stacked = main_width < ui::STACK_BELOW;
    let o = j.options;
    let mut choices = row()
        .key("json-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "json-mode",
            "Mode",
            &["Format", "Minify"],
            o.mode as usize,
            |s, i, _| {
                s.json
                    .set_options(|o| o.mode = if i == 0 { Mode::Format } else { Mode::Minify })
            },
            t,
        ));
    if o.mode == Mode::Format {
        choices = choices.child(ui::segmented(
            "json-indent",
            "Indent",
            &["2 spaces", "4 spaces", "Tab"],
            o.indent as usize,
            |s, i, _| {
                s.json.set_options(|o| {
                    o.indent = match i {
                        0 => Indent::Two,
                        1 => Indent::Four,
                        _ => Indent::Tab,
                    }
                })
            },
            t,
        ));
    }
    choices = choices
        .child(ui::switch(
            "json-sort",
            "Sort keys",
            o.sort,
            |s, _| s.json.set_options(|o| o.sort = !o.sort),
            t,
        ))
        .child(el().grow(1.0))
        .child(
            text("Output updates as you type")
                .font(ty::CAPTION)
                .color(t.w.faint),
        );
    let page = col()
        .key("json")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "JSON formatter",
            "Format, minify and check JSON. Numbers and strings stay exactly as written.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices)
        .child(ui::code_pair(
            "json-cards",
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

fn input_card(j: &Json, t: &Theme) -> El {
    let actions = vec![
        ui::button("json-paste", "Paste", true, super::paste, t),
        ui::button(
            "json-clear",
            "Clear",
            true,
            |s: &mut State| s.json.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "json-input",
            label: "JSON to format",
            placeholder: "Paste or type JSON",
            edit: &j.input,
            on_edit: |s| &mut s.json.input,
            on_change: |s, _| s.json.recompute(),
            language: Some("json"),
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("json-input-card", "Input", t)
        .child(ui::card_header("JSON", actions, t))
        .child(editor);
    if let Outcome::Error(e) = &j.outcome {
        let go = ui::button("json-error-go", "Go to error", true, super::go_to_error, t);
        card = card.child(ui::error_line("json-error", &e.to_string(), Some(go), t));
    }
    if let Outcome::Done {
        duplicate: Some(d), ..
    } = &j.outcome
    {
        card = card.child(ui::info_line(
            "json-duplicate",
            &format!(
                "“{}” appears more than once in an object, on line {}. Both are kept.",
                d.key, d.line
            ),
            t,
        ));
    }
    if let Some(note) = &j.note {
        card = card.child(ui::note_line("json-note", note, t));
    }
    let status = match &j.outcome {
        Outcome::Done { size, .. } => format!("Valid JSON · {}", ui::file_size(*size as u64)),
        _ if j.input.text.is_empty() => String::new(),
        _ => ui::characters(&j.input.text),
    };
    card.child(ui::status("json-status", status, t))
}

fn output_card(j: &Json, t: &Theme) -> El {
    let has = j.output().is_some();
    let actions = vec![
        ui::button("json-save", "Save as file", has, super::save, t),
        ui::primary_copy_button("json-copy", j.copied.is("json-copy"), has, super::copy, t),
    ];
    let heading = match j.options.mode {
        Mode::Format => "Formatted",
        Mode::Minify => "Minified",
    };
    let body = match &j.outcome {
        Outcome::Done { text, .. } => {
            ui::code_output("json-output", heading, text, Some("json"), t)
        }
        Outcome::Working => ui::hint_box("json-hint", "Working…", t),
        Outcome::Error(_) => ui::hint_box("json-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box("json-hint", "Paste or type JSON to format it", t),
    };
    let mut card = ui::tool_card("json-output-card", "Output", t)
        .child(ui::card_header(heading, actions, t))
        .child(body);
    if let Some(note) = &j.output_note {
        card = card.child(ui::note_line("json-output-note", note, t));
    }
    let status = j.output().map(ui::characters).unwrap_or_default();
    card.child(ui::status("json-output-status", status, t))
}
