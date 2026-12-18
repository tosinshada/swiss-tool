//! The HTML entities page: the direction, the input and the output.

use rune::{El, col, el, row, text};
use swiss_core::catalog::Tool;

use super::{Direction, Html};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput};

/// The page, and whether it scrolls as a whole (only when the cards are stacked).
pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let h = &s.html;
    let stacked = main_width < ui::STACK_BELOW;
    let header = ui::page_header(
        "HTML entities",
        "Encode text for HTML, or decode character references.",
        Some(favourite_button(s, tool, t)),
        t,
    );
    let mut choices = row()
        .key("html-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "html-direction",
            "Direction",
            &["Encode", "Decode"],
            h.direction as usize,
            |s, i, _| {
                s.html.set_direction(if i == 0 {
                    Direction::Encode
                } else {
                    Direction::Decode
                })
            },
            t,
        ));
    if h.direction == Direction::Encode {
        choices = choices.child(ui::switch(
            "html-non-ascii",
            "Encode non-ASCII characters",
            h.non_ascii,
            |s, _| {
                let on = !s.html.non_ascii;
                s.html.set_non_ascii(on)
            },
            t,
        ));
    }
    choices = choices.child(el().grow(1.0)).child(
        text("Output updates as you type")
            .font(ty::CAPTION)
            .color(t.w.faint),
    );
    let cards = ui::code_pair("html-cards", input_card(h, t), output_card(h, t), stacked);
    let page = col()
        .key("html")
        .w_full()
        .gap(14.0)
        .child(header)
        .child(choices)
        .child(cards);
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn input_card(h: &Html, t: &Theme) -> El {
    let (heading, label, placeholder) = match h.direction {
        Direction::Encode => (
            "Text",
            "Text to encode",
            "Type or paste text or markup to encode",
        ),
        Direction::Decode => (
            "HTML",
            "HTML to decode",
            "Type or paste text with references such as &amp; or &#233;",
        ),
    };
    let actions = vec![
        ui::button("html-paste", "Paste", true, super::paste, t),
        ui::button(
            "html-clear",
            "Clear",
            true,
            |s: &mut State| s.html.set_text(""),
            t,
        ),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "html-input",
            label,
            placeholder,
            edit: &h.input,
            on_edit: |s| &mut s.html.input,
            on_change: |s, _| s.html.recompute(),
            language: None,
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("html-input-card", "Input", t)
        .child(ui::card_header(heading, actions, t))
        .child(editor);
    if let Some(note) = &h.note {
        card = card.child(ui::note_line("html-note", note, t));
    }
    let status = if h.input.text.is_empty() {
        String::new()
    } else {
        ui::characters(&h.input.text)
    };
    card.child(ui::status("html-input-status", status, t))
}

fn output_card(h: &Html, t: &Theme) -> El {
    let heading = match h.direction {
        Direction::Encode => "Encoded",
        Direction::Decode => "Decoded",
    };
    let has = !h.output.is_empty();
    let actions = vec![
        ui::button("html-save", "Save as file", has, super::save, t),
        ui::primary_copy_button("html-copy", h.copied.is("html-copy"), has, super::copy, t),
    ];
    let body = if has {
        ui::code_output("html-output", heading, &h.output, None, t)
    } else {
        ui::hint_box("html-hint", "The result shows here as you type.", t)
    };
    let mut card = ui::tool_card("html-output-card", "Output", t)
        .child(ui::card_header(heading, actions, t))
        .child(body);
    if let Some(note) = &h.output_note {
        card = card.child(ui::note_line("html-output-note", note, t));
    }
    card.child(ui::status("html-status", h.status(), t))
}
