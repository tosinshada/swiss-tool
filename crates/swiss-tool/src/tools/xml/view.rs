//! The XML formatter page.

use rune::{El, col, el, row, text};
use swiss_core::catalog::Tool;
use swiss_core::json::Indent;

use super::{Mode, Outcome, Xml};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput};

pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let x = &s.xml;
    let stacked = main_width < ui::STACK_BELOW;
    let mut choices = row()
        .key("xml-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "xml-mode",
            "Mode",
            &["Format", "Minify"],
            x.options.mode as usize,
            |s, i, _| {
                s.xml
                    .set_options(|o| o.mode = if i == 0 { Mode::Format } else { Mode::Minify })
            },
            t,
        ));
    if x.options.mode == Mode::Format {
        choices = choices.child(ui::segmented(
            "xml-indent",
            "Indent",
            &["2 spaces", "4 spaces", "Tab"],
            x.options.indent as usize,
            |s, i, _| {
                s.xml
                    .set_options(|o| o.indent = [Indent::Two, Indent::Four, Indent::Tab][i])
            },
            t,
        ));
    }
    choices = choices.child(el().grow(1.0)).child(
        text("Output updates as you type")
            .font(ty::CAPTION)
            .color(t.w.faint),
    );
    let page = col()
        .key("xml")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "XML formatter",
            "Format, minify and check XML. Nothing it refers to is opened.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices)
        .child(ui::code_pair(
            "xml-cards",
            input_card(x, t),
            output_card(x, t),
            stacked,
        ));
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn input_card(x: &Xml, t: &Theme) -> El {
    let actions = vec![
        ui::button("xml-paste", "Paste", true, super::paste, t),
        ui::button(
            "xml-clear",
            "Clear",
            true,
            |s: &mut State| s.xml.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "xml-input",
            label: "XML to format",
            placeholder: "Paste or type XML",
            edit: &x.input,
            on_edit: |s| &mut s.xml.input,
            on_change: |s, _| s.xml.recompute(),
            language: Some("xml"),
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("xml-input-card", "Input", t)
        .child(ui::card_header("XML", actions, t))
        .child(editor);
    if let Some(e) = x.error() {
        let go = ui::button("xml-error-go", "Go to error", true, super::go_to_error, t);
        card = card.child(ui::error_line("xml-error", &e.to_string(), Some(go), t));
    }
    if let Some(note) = &x.note {
        card = card.child(ui::note_line("xml-note", note, t));
    }
    let status = match &x.outcome {
        Outcome::Done {
            error: None, size, ..
        } => format!("Well-formed XML · {}", ui::file_size(*size as u64)),
        _ if x.input.text.is_empty() => String::new(),
        _ => ui::characters(&x.input.text),
    };
    card.child(ui::status("xml-status", status, t))
}

fn output_card(x: &Xml, t: &Theme) -> El {
    let has = x.output().is_some();
    let actions = vec![
        ui::button("xml-save", "Save as file", has, super::save, t),
        ui::primary_copy_button("xml-copy", x.copied.is("xml-copy"), has, super::copy, t),
    ];
    let heading = match x.options.mode {
        Mode::Format => "Formatted",
        Mode::Minify => "Minified",
    };
    let mut card =
        ui::tool_card("xml-output-card", "Output", t).child(ui::card_header(heading, actions, t));
    if x.error().is_some() {
        card = card.child(ui::info_line(
            "xml-best-effort",
            "The XML has an error, so this result is a best effort.",
            t,
        ));
    }
    card = card.child(match &x.outcome {
        Outcome::Done { text, .. } => ui::code_output("xml-output", heading, text, Some("xml"), t),
        Outcome::Working => ui::hint_box("xml-hint", "Working…", t),
        Outcome::Empty => ui::hint_box("xml-hint", "Paste or type XML to format it", t),
    });
    if let Some(note) = &x.output_note {
        card = card.child(ui::note_line("xml-output-note", note, t));
    }
    let status = x.output().map(ui::characters).unwrap_or_default();
    card.child(ui::status("xml-output-status", status, t))
}
