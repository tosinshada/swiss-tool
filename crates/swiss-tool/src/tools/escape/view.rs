//! The String escape page.

use rune::{El, col, row};
use swiss_core::catalog::Tool;
use swiss_core::escape::Format;

use super::{Escape, Mode, Outcome};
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
    let e = &s.escape;
    let stacked = main_width < ui::STACK_BELOW;
    let mut page = col()
        .key("escape")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "String escape",
            "Turn text into a string for code, a query or a CSV field, and back.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(choices(e, t, overlays));
    if e.mode == Mode::Escape && e.options.format != Format::Regex {
        page = page.child(switches(e, t));
    }
    let page = page.child(ui::code_pair(
        "escape-cards",
        input_card(e, t),
        output_card(e, t),
        stacked,
    ));
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn choices(e: &Escape, t: &Theme, overlays: &mut Vec<El>) -> El {
    let mut choices = row()
        .key("escape-choices")
        .w_full()
        .items_end()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "escape-mode",
            "Mode",
            &["Escape", "Unescape"],
            e.mode as usize,
            |s, i, _| {
                s.escape
                    .set_mode(if i == 0 { Mode::Escape } else { Mode::Unescape })
            },
            t,
        ))
        .child(ui::choice(
            Choice {
                key: "escape-format",
                label: "Format",
                options: &Format::ALL.map(Format::label),
                selected: e.options.format as usize,
                width: 130.0,
                picker: &e.format_picker,
                on_picker: |s| &mut s.escape.format_picker,
                on_pick: |s, i| s.escape.set_options(|o| o.format = Format::ALL[i]),
            },
            t,
            overlays,
        ));
    if e.mode == Mode::Escape {
        choices = choices.child(ui::labelled(
            "Line endings",
            ui::segmented(
                "escape-eol",
                "Line endings",
                &["LF", "CRLF"],
                usize::from(e.options.crlf),
                |s, i, _| s.escape.set_options(|o| o.crlf = i == 1),
                t,
            ),
            t,
        ));
    }
    choices.child(ui::button(
        "escape-swap",
        "Swap",
        true,
        |s: &mut State| s.escape.swap(),
        t,
    ))
}

fn switches(e: &Escape, t: &Theme) -> El {
    let o = e.options;
    let mut switches = row()
        .key("escape-switches")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::switch(
            "escape-quotes",
            "Include quotes",
            o.quotes,
            |s, _| s.escape.set_options(|o| o.quotes = !o.quotes),
            t,
        ));
    if o.format.has_unicode_escapes() {
        switches = switches.child(ui::switch(
            "escape-non-ascii",
            "Escape non-ASCII",
            o.non_ascii,
            |s, _| s.escape.set_options(|o| o.non_ascii = !o.non_ascii),
            t,
        ));
    }
    switches.child(ui::switch(
        "escape-compact",
        "Compact JSON first",
        o.compact,
        |s, _| s.escape.set_options(|o| o.compact = !o.compact),
        t,
    ))
}

fn input_card(e: &Escape, t: &Theme) -> El {
    let (heading, label, placeholder) = match e.mode {
        Mode::Escape => ("Text", "Text to escape", "Type or paste text"),
        Mode::Unescape => (
            "Escaped string",
            "String to unescape",
            "Type or paste an escaped string, with or without its quotes",
        ),
    };
    let actions = vec![
        ui::button("escape-paste", "Paste", true, super::paste, t),
        ui::button(
            "escape-clear",
            "Clear",
            true,
            |s: &mut State| s.escape.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "escape-input",
            label,
            placeholder,
            edit: &e.input,
            on_edit: |s| &mut s.escape.input,
            on_change: |s, _| s.escape.recompute(),
            language: None,
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("escape-input-card", "Input", t)
        .child(ui::card_header(heading, actions, t))
        .child(editor);
    match &e.outcome {
        Outcome::Error(error) => {
            let go = ui::button(
                "escape-error-go",
                "Go to error",
                true,
                super::go_to_error,
                t,
            );
            card = card.child(ui::error_line(
                "escape-error",
                &error.to_string(),
                Some(go),
                t,
            ));
        }
        Outcome::Done { not_json: true, .. } => {
            card = card.child(ui::info_line(
                "escape-not-json",
                "The input is not JSON, so it was not compacted.",
                t,
            ));
        }
        _ => {}
    }
    if let Some(note) = &e.note {
        card = card.child(ui::note_line("escape-note", note, t));
    }
    let status = if e.input.text.is_empty() {
        String::new()
    } else {
        ui::characters(&e.input.text)
    };
    card.child(ui::status("escape-input-status", status, t))
}

fn output_card(e: &Escape, t: &Theme) -> El {
    let has = e.output().is_some();
    let actions = vec![
        ui::button("escape-save", "Save as file", has, super::save, t),
        ui::primary_copy_button(
            "escape-copy",
            e.copied.is("escape-copy"),
            has,
            super::copy,
            t,
        ),
    ];
    let (heading, hint) = match e.mode {
        Mode::Escape => ("Escaped", "Type or paste text to escape"),
        Mode::Unescape => ("Text", "Type or paste an escaped string"),
    };
    let body = match &e.outcome {
        Outcome::Done { text, .. } => ui::code_output("escape-output", heading, text, None, t),
        Outcome::Working => ui::hint_box("escape-hint", "Working…", t),
        Outcome::Error(_) => ui::hint_box("escape-hint", "Fix the error to see the result.", t),
        Outcome::Empty => ui::hint_box("escape-hint", hint, t),
    };
    let mut card = ui::tool_card("escape-output-card", "Output", t)
        .child(ui::card_header(heading, actions, t))
        .child(body);
    if let Some(note) = &e.output_note {
        card = card.child(ui::note_line("escape-output-note", note, t));
    }
    let status = e.output().map(ui::characters).unwrap_or_default();
    card.child(ui::status("escape-status", status, t))
}
