//! The URL page: the mode, the input, and the output or the URL's parts.

use rune::{El, Tx, col, el, row, text};
use swiss_core::catalog::Tool;
use swiss_core::url::Parts;

use super::{Mode, Output, Url};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput, ResultRow};

/// Height of the input card in Parts, where the parts take the rest of the page.
const PARTS_INPUT_HEIGHT: f32 = 150.0;

/// The page, and whether it scrolls as a whole.
pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let u = &s.url;
    let stacked = main_width < ui::STACK_BELOW;
    let header = ui::page_header(
        "URL",
        "Encode, decode and take apart URLs.",
        Some(favourite_button(s, tool, t)),
        t,
    );

    let mut choices = row()
        .key("url-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "url-mode",
            "Mode",
            &["Encode", "Decode", "Parts"],
            u.mode as usize,
            |s, i, _| {
                s.url.set_mode(match i {
                    0 => Mode::Encode,
                    1 => Mode::Decode,
                    _ => Mode::Parts,
                })
            },
            t,
        ));
    if u.mode != Mode::Parts {
        choices = choices.child(ui::switch(
            "url-form",
            "Form encoding",
            u.form,
            |s, _| {
                let on = !s.url.form;
                s.url.set_form(on)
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
        .key("url")
        .w_full()
        .gap(14.0)
        .child(header)
        .child(choices);
    if u.mode == Mode::Parts {
        let page = page
            .child(input_card(u, t).h(PARTS_INPUT_HEIGHT))
            .child(parts_card(s, t))
            .child(params_card(u, t));
        return (page, true);
    }
    let cards = ui::code_pair("url-cards", input_card(u, t), output_card(u, t), stacked);
    let page = page.child(cards);
    if stacked {
        (page, true)
    } else {
        (page.h_full(), false)
    }
}

fn input_card(u: &Url, t: &Theme) -> El {
    let (heading, label, placeholder) = match u.mode {
        Mode::Encode => ("Text", "Text to encode", "Type or paste text to encode"),
        Mode::Decode => (
            "Encoded text",
            "Text to decode",
            "Type or paste percent-encoded text, such as a%20b",
        ),
        Mode::Parts => (
            "URL",
            "URL to take apart",
            "Type or paste a full URL, such as https://example.com/path?q=1",
        ),
    };
    let actions = vec![
        ui::button("url-paste", "Paste", true, super::paste, t),
        ui::button("url-clear", "Clear", true, |s: &mut State| s.url.clear(), t),
    ];
    let editor = ui::code_input(
        CodeInput {
            key: "url-input",
            label,
            placeholder,
            edit: &u.input,
            on_edit: |s| &mut s.url.input,
            on_change: |s, _| s.url.recompute(),
            language: None,
            wrap: true,
        },
        |e| e,
        t,
    );
    let mut card = ui::tool_card("url-input-card", "Input", t)
        .child(ui::card_header(heading, actions, t))
        .child(editor);
    match &u.output {
        Output::DecodeError(e) => {
            card = card.child(ui::error_line("url-error", &e.to_string(), None, t))
        }
        Output::PartsError(e) => {
            card = card.child(ui::error_line("url-error", &e.to_string(), None, t))
        }
        _ => {}
    }
    if let Some(note) = &u.note {
        card = card.child(ui::note_line("url-note", note, t));
    }
    let status = if u.input.text.is_empty() {
        String::new()
    } else {
        ui::characters(&u.input.text)
    };
    card.child(ui::status("url-input-status", status, t))
}

fn output_card(u: &Url, t: &Theme) -> El {
    let heading = match u.mode {
        Mode::Encode => "Encoded",
        _ => "Decoded",
    };
    let copy = ui::primary_copy_button(
        "url-copy",
        u.copied.is("url-copy"),
        u.output_text().is_some(),
        super::copy_output,
        t,
    );
    let body = match &u.output {
        Output::Text(out) => ui::code_output("url-output", heading, out, None, t),
        Output::Empty => ui::hint_box("url-hint", "The result shows here as you type.", t),
        _ => ui::hint_box("url-hint", "Fix the input to see the result.", t),
    };
    let status = match u.output_text() {
        Some(out) => ui::characters(out),
        None => String::new(),
    };
    ui::tool_card("url-output-card", "Output", t)
        .child(ui::card_header(heading, vec![copy], t))
        .child(body)
        .child(ui::status("url-output-status", status, t))
}

/// A Copy button for one part or parameter value, named after it (`item`).
fn copy_part(u: &Url, key: String, item: &str, value: String, t: &Theme) -> El {
    let copied = u.copied.is(&key);
    let press_key = key.clone();
    ui::copy_button_for(
        key,
        item,
        copied,
        true,
        move |s: &mut State, tx: &mut Tx| super::copy_value(s, tx, &press_key, value.clone()),
        t,
    )
}

fn parts_card(s: &State, t: &Theme) -> El {
    let u = &s.url;
    let card =
        ui::tool_card("url-parts-card", "Parts", t).child(ui::card_header("Parts", vec![], t));
    let Output::Parts(p) = &u.output else {
        let hint = match u.output {
            Output::PartsError(_) => "Fix the URL to see its parts.",
            _ => "The URL's parts show here.",
        };
        return card.child(ui::hint_box("url-parts-hint", hint, t).h(80.0));
    };
    card.child(ui::result_rows("url-parts", "Parts", part_rows(u, p, t), t))
}

fn part_rows(u: &Url, p: &Parts, t: &Theme) -> Vec<El> {
    let port = p.port.map(|port| port.to_string());
    let simple: [(&str, &str, Option<&str>); 4] = [
        ("scheme", "Scheme", Some(p.scheme.as_str())),
        ("username", "Username", p.username.as_deref()),
        ("host", "Host", p.host.as_deref()),
        ("port", "Port", port.as_deref()),
    ];
    let later: [(&str, &str, Option<&str>); 3] = [
        (
            "path",
            "Path",
            Some(p.path.as_str()).filter(|p| !p.is_empty()),
        ),
        ("query", "Query", p.query.as_deref()),
        ("fragment", "Fragment", p.fragment.as_deref()),
    ];
    let mut rows = Vec::new();
    let push = |rows: &mut Vec<El>, id: &str, label: &str, value: Option<&str>, last: bool| {
        let key = format!("url-part-{id}");
        let (shown, actions) = match value {
            Some(v) => {
                // Copy gives the port number, not "(default)".
                let copy_value = if id == "port" {
                    p.port
                        .map(|port| port.number.to_string())
                        .unwrap_or_default()
                } else {
                    v.to_owned()
                };
                (
                    v,
                    vec![copy_part(u, format!("{key}-copy"), label, copy_value, t)],
                )
            }
            None => ("None", vec![]),
        };
        let mut r = ResultRow::new(&key, label, shown);
        r.muted = value.is_none();
        rows.push(ui::result_row(r, actions, last, t));
    };
    for (id, label, value) in &simple[..2] {
        push(&mut rows, id, label, *value, false);
    }
    rows.push(password_row(u, p, t));
    for (id, label, value) in &simple[2..] {
        push(&mut rows, id, label, *value, false);
    }
    for (i, (id, label, value)) in later.iter().enumerate() {
        push(&mut rows, id, label, *value, i == later.len() - 1);
    }
    rows
}

fn password_row(u: &Url, p: &Parts, t: &Theme) -> El {
    let Some(password) = &p.password else {
        let mut r = ResultRow::new("url-part-password", "Password", "None");
        r.muted = true;
        return ui::result_row(r, vec![], false, t);
    };
    let hidden = "•".repeat(password.chars().count().min(12));
    let shown = if u.password_shown {
        password.as_str()
    } else {
        hidden.as_str()
    };
    let toggle = ui::button(
        "url-part-password-show",
        if u.password_shown { "Hide" } else { "Show" },
        true,
        |s: &mut State| s.url.password_shown = !s.url.password_shown,
        t,
    );
    let copy = ui::copy_button_for(
        "url-part-password-copy",
        "password",
        u.copied.is("url-part-password-copy"),
        true,
        super::copy_password,
        t,
    );
    ui::result_row(
        ResultRow::new("url-part-password", "Password", shown),
        vec![toggle, copy],
        false,
        t,
    )
}

fn params_card(u: &Url, t: &Theme) -> El {
    let card = ui::tool_card("url-params-card", "Query parameters", t).child(ui::card_header(
        "Query parameters",
        vec![],
        t,
    ));
    let Output::Parts(p) = &u.output else {
        return card;
    };
    if p.params.is_empty() {
        return card.child(
            text("No query parameters")
                .key("url-params-none")
                .font(ty::BODY)
                .color(t.w.muted),
        );
    }
    let count = p.params.len();
    let rows = p
        .params
        .iter()
        .enumerate()
        .map(|(i, (name, value))| {
            let key = format!("url-param-{i}");
            let mut r = ResultRow::new(&key, name, value);
            if value.is_empty() {
                r.value = "(empty)";
                r.muted = true;
            }
            let copy = copy_part(
                u,
                format!("{key}-copy"),
                &format!("parameter {} ({name})", i + 1),
                value.clone(),
                t,
            );
            ui::result_row(r, vec![copy], i + 1 == count, t)
        })
        .collect();
    card.child(ui::result_rows("url-params", "Query parameters", rows, t))
}
