//! The Base64 page: choices, the input card and the output card.

use rune::{El, LiveRegion, SurfaceFit, Tx, col, el, icon, row, text};
use rune_kit::{CodeEditor, CodeView};
use swiss_core::base64::{Alphabet, Content, DecodeError};
use swiss_core::catalog::Tool;

use super::{Base64, Direction, Done, InputMode, Kind, Output};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui;

/// Below this content width the input and output cards stack.
pub use crate::ui::STACK_BELOW;

/// The page, and whether it scrolls as a whole (only when the cards are stacked).
pub fn page(s: &State, tool: &'static Tool, t: &Theme, main_width: f32) -> (El, bool) {
    let b = &s.base64;
    let stacked = main_width < STACK_BELOW;

    let header = ui::page_header(
        "Base64",
        "Encode and decode text and files.",
        Some(favourite_button(s, tool, t)),
        t,
    );

    let choices = row()
        .key("base64-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "direction",
            "Direction",
            &["Encode", "Decode"],
            (b.direction == Direction::Decode) as usize,
            |s, i, _| {
                s.base64.set_direction(if i == 0 {
                    Direction::Encode
                } else {
                    Direction::Decode
                })
            },
            t,
        ))
        .child(ui::segmented(
            "alphabet",
            "Alphabet",
            &["Standard", "URL-safe"],
            (b.alphabet == Alphabet::UrlSafe) as usize,
            |s, i, _| {
                s.base64.set_alphabet(if i == 0 {
                    Alphabet::Standard
                } else {
                    Alphabet::UrlSafe
                })
            },
            t,
        ))
        .child(ui::segmented(
            "input-mode",
            "Input",
            &["Text", "File"],
            (b.mode == InputMode::File) as usize,
            |s, i, _| {
                s.base64.set_mode(if i == 0 {
                    InputMode::Text
                } else {
                    InputMode::File
                })
            },
            t,
        ))
        .child(el().grow(1.0))
        .child(
            text("Output updates as you type")
                .font(ty::CAPTION)
                .color(t.w.faint),
        );

    let input = input_card(b, t);
    let output = output_card(b, t);
    let cards = ui::code_pair("base64-cards", input, output, stacked);

    let mut page = col()
        .key("base64")
        .w_full()
        .gap(14.0)
        .on_drop_files(
            |s: &mut State, paths: &[std::path::PathBuf], _tx: &mut Tx| s.base64.drop_files(paths),
        )
        .on_drop_hover(|s: &mut State, over: bool, _tx: &mut Tx| s.base64.drop_hover = over)
        .child(header)
        .child(choices)
        .child(cards);
    if !stacked {
        page = page.h_full();
    }
    (page, stacked)
}

fn input_card(b: &Base64, t: &Theme) -> El {
    let w = &t.w;
    let (heading, hint) = match (b.mode, b.direction) {
        (InputMode::File, _) => ("File", None),
        (InputMode::Text, Direction::Encode) => ("Text", Some("Type or paste text to encode")),
        (InputMode::Text, Direction::Decode) => ("Base64", Some("Type or paste Base64 to decode")),
    };
    let clear = ui::button(
        "base64-clear",
        "Clear",
        true,
        |s: &mut State| s.base64.clear(),
        t,
    );
    let actions = match b.mode {
        InputMode::Text => vec![
            ui::button("base64-paste", "Paste", true, super::paste, t),
            clear,
        ],
        InputMode::File => vec![
            ui::button(
                "base64-choose-file",
                "Choose file",
                true,
                super::choose_file,
                t,
            ),
            clear,
        ],
    };

    let body = match b.mode {
        InputMode::Text => {
            let editor = CodeEditor::new(&b.input)
                .key("base64-input")
                // Tab moves on, so the keyboard is never trapped in the input.
                .indent_with_tab(false)
                // Tabbing in scrolls the caret into view, even in a box taller than the window.
                .reveal_caret_on_focus(true)
                .label(if b.direction == Direction::Encode {
                    "Text to encode"
                } else {
                    "Base64 to decode"
                })
                .placeholder(hint.unwrap_or_default())
                .line_numbers(false)
                .highlight_active_line(false)
                .highlight_matching_brackets(false)
                .wrap_anywhere(true)
                .plain()
                .padding(12.0, 10.0)
                .style(ty::MONO)
                .on_edit(|s: &mut State| &mut s.base64.input)
                .on_change(|s: &mut State, _tx: &mut Tx| s.base64.recompute())
                .build(&t.k)
                .w_full()
                .h_full();
            ui::input_edge(ui::field(t).child(editor), b.input.focused, t)
        }
        InputMode::File => file_box(b, t),
    };
    let body = if b.drop_hover {
        body.border(2.0, w.accent)
    } else {
        body
    };

    let mut card = ui::tool_card("base64-input-card", "Input", t)
        .child(ui::card_header(heading, actions, t))
        .child(body);
    if let Output::Error(err) = &b.output {
        card = card.child(error_box(err, t));
    }
    if let Some(note) = &b.note {
        card = card.child(
            text(note.clone())
                .key("base64-note")
                .font(ty::CAPTION)
                .color(w.text)
                .wrap()
                .live_region(LiveRegion::Polite),
        );
    }
    card.child(ui::status("base64-input-status", input_status(b), t))
}

fn file_box(b: &Base64, t: &Theme) -> El {
    let w = &t.w;
    let inner = match &b.file {
        Some(file) => col()
            .items_center()
            .gap(6.0)
            .child(icon(&icons::FILE, 24.0).color(w.muted))
            .child(
                text(file.name.clone())
                    .key("base64-file-name")
                    .font(ty::NAV)
                    .color(w.text)
                    .truncate(),
            )
            .child(
                text(size_label(file.bytes.len()))
                    .font(ty::CAPTION)
                    .color(w.muted),
            ),
        None => col()
            .items_center()
            .gap(6.0)
            .child(icon(&icons::FILE, 24.0).color(w.muted))
            .child(
                text(if b.is_reading() {
                    "Reading the file…"
                } else {
                    "Drop a file here, or choose one"
                })
                .font(ty::BODY)
                .color(w.muted),
            )
            .child(text("Files up to 50 MB").font(ty::CAPTION).color(w.faint)),
    };
    ui::field(t)
        .key("base64-file")
        .center()
        .padding(16.0)
        .child(inner)
}

fn error_box(err: &DecodeError, t: &Theme) -> El {
    let action = match *err {
        DecodeError::WrongAlphabet { suggested } => Some(ui::button(
            "base64-switch-alphabet",
            &format!("Switch to {}", alphabet_title(suggested)),
            true,
            move |s: &mut State| s.base64.set_alphabet(suggested),
            t,
        )),
        _ => None,
    };
    ui::error_line("base64-error", &err.to_string(), action, t)
}

fn output_card(b: &Base64, t: &Theme) -> El {
    let w = &t.w;
    let ready = match &b.output {
        Output::Ready(done) => Some(done),
        _ => None,
    };
    let image_failed = b.image.as_ref().is_some_and(|img| img.error().is_some());
    let heading = match ready.map(|d| &d.kind) {
        Some(Kind::Base64) => "Base64",
        Some(Kind::Decoded(Content::Text { .. })) => "Text",
        Some(Kind::Decoded(Content::Image(_))) if !image_failed => "Image",
        Some(Kind::Decoded(_)) => "Binary data",
        None => "Output",
    };

    let copied = b.copied_until.is_some();
    let copy = match ready {
        Some(done) if done.text().is_some() => ui::primary_button(
            "base64-copy",
            if copied { "Copied" } else { "Copy" },
            Some(if copied { &icons::CHECK } else { &icons::COPY }),
            true,
            super::copy,
            t,
        ),
        Some(_) => ui::primary_button(
            "base64-copy",
            "Copy",
            Some(&icons::COPY),
            false,
            |_: &mut State| {},
            t,
        )
        .help("Images and binary data can't be copied as text. Use Save as file."),
        None => ui::primary_button(
            "base64-copy",
            "Copy",
            Some(&icons::COPY),
            false,
            |_: &mut State| {},
            t,
        ),
    };
    let save = ui::button(
        "base64-save",
        "Save as file",
        ready.is_some(),
        super::save,
        t,
    );

    let body = match &b.output {
        Output::Empty => hint_box(
            match (b.mode, b.direction) {
                (InputMode::Text, Direction::Encode) => "Type or paste text to encode",
                (InputMode::Text, Direction::Decode) => "Type or paste Base64 to decode",
                (InputMode::File, Direction::Encode) => "Choose or drop a file to encode",
                (InputMode::File, Direction::Decode) => "Choose or drop a file of Base64 to decode",
            },
            t,
        ),
        Output::Working => hint_box("Working…", t),
        Output::Error(_) => hint_box("Fix the input to see the output", t),
        Output::Ready(done) => result_box(b, done, image_failed, t),
    };

    let mut card = ui::tool_card("base64-output-card", "Output", t)
        .child(ui::card_header(heading, vec![copy, save], t))
        .child(body.key("base64-output"));
    if let Some(done) = ready
        && done.truncated
    {
        card = card.child(
            text("Showing the first 1 MB. Copy and Save as file use the full output.")
                .key("base64-truncated")
                .font(ty::CAPTION)
                .color(w.text),
        );
    }
    if let Some(note) = &b.output_note {
        card = card.child(
            text(note.clone())
                .key("base64-output-note")
                .font(ty::CAPTION)
                .color(w.text)
                .wrap(),
        );
    }
    card.child(ui::status(
        "base64-output-status",
        output_status(b, image_failed),
        t,
    ))
}

fn hint_box(hint: &str, t: &Theme) -> El {
    ui::hint_box("base64-hint", hint, t)
}

fn result_box(b: &Base64, done: &Done, image_failed: bool, t: &Theme) -> El {
    let w = &t.w;
    match (&done.kind, &done.display) {
        (_, Some(display)) => {
            let json = matches!(done.kind, Kind::Decoded(Content::Text { json: true }));
            let theme = ui::syntax_theme(None, t);
            let mut view = CodeView::new(display)
                .key("base64-output-text")
                .label("Output")
                .line_numbers(false)
                .wrap_anywhere(true)
                .plain()
                .padding(12.0, 10.0)
                .style(ty::MONO)
                .syntax_theme(theme);
            if json {
                view = view.language("json");
            }
            ui::field(t).child(view.build(&t.k).w_full().h_full())
        }
        (Kind::Decoded(Content::Image(format)), None) if !image_failed => match &b.image {
            Some(image) => ui::field(t).padding(8.0).child(
                el().key("base64-image")
                    .role("img")
                    // Described by what it is, for screen readers: "Decoded PNG image, 64 × 64 pixels".
                    .label(match image.size() {
                        Some([width, height]) => {
                            format!("Decoded {} image, {width} × {height} pixels", format.name())
                        }
                        None => format!("Decoded {} image", format.name()),
                    })
                    .w_full()
                    .h_full()
                    .pixels_fit(image.pixels(), SurfaceFit::Fit),
            ),
            None => hint_box("Preview unavailable", t),
        },
        _ => {
            let hex = done.hex.as_deref().unwrap_or_default();
            let caption = format!(
                "Binary data, {}. The first {} bytes:",
                size_label(done.bytes.len()),
                done.bytes.len().min(super::HEX_LIMIT)
            );
            let view = CodeView::new(hex)
                .key("base64-hex")
                .label("Hex view of the output")
                .line_numbers(false)
                .wrap(false)
                .plain()
                .padding(12.0, 6.0)
                .style(ty::MONO)
                .build(&t.k)
                .w_full()
                .grow(1.0)
                .min_h(0.0);
            ui::field(t)
                .child(
                    text(caption)
                        .font(ty::BODY)
                        .color(w.muted)
                        .px(12.0)
                        .pt(10.0),
                )
                .child(view)
        }
    }
}

fn input_status(b: &Base64) -> String {
    match b.mode {
        InputMode::File => match &b.file {
            Some(file) => format!("{} · {}", file.name, size_label(file.bytes.len())),
            None => String::new(),
        },
        InputMode::Text => {
            let text = &b.input.text;
            if text.is_empty() {
                return String::new();
            }
            let count = text.chars().count();
            let mut line = format!(
                "{count} {}",
                if count == 1 {
                    "character"
                } else {
                    "characters"
                }
            );
            if b.direction == Direction::Decode && matches!(b.output, Output::Ready(_)) {
                line.push_str(&format!(" · valid {} Base64", b.alphabet.name()));
            }
            line
        }
    }
}

fn output_status(b: &Base64, image_failed: bool) -> String {
    let Output::Ready(done) = &b.output else {
        return String::new();
    };
    let size = size_label(done.bytes.len());
    match done.kind {
        Kind::Base64 => {
            let count = done.bytes.len();
            format!(
                "{count} {} · {} Base64",
                if count == 1 {
                    "character"
                } else {
                    "characters"
                },
                b.alphabet.name()
            )
        }
        Kind::Decoded(Content::Text { json }) => {
            if json {
                format!("{size} · UTF-8 · looks like JSON")
            } else {
                format!("{size} · UTF-8")
            }
        }
        Kind::Decoded(Content::Image(format)) if !image_failed => {
            match b.image.as_ref().and_then(|img| img.size()) {
                Some([width, height]) => {
                    format!("{} · {width} × {height} pixels · {size}", format.name())
                }
                None => format!("{} · {size}", format.name()),
            }
        }
        Kind::Decoded(_) => format!("{size} · binary data"),
    }
}

/// "1 byte", "43 bytes", "2.5 KB", "20.0 MB".
pub fn size_label(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    match bytes {
        1 => "1 byte".into(),
        0..1024 => format!("{bytes} bytes"),
        _ if (bytes as f64) < KB * KB => format!("{:.1} KB", bytes as f64 / KB),
        _ => format!("{:.1} MB", bytes as f64 / (KB * KB)),
    }
}

fn alphabet_title(alphabet: Alphabet) -> &'static str {
    match alphabet {
        Alphabet::Standard => "Standard",
        Alphabet::UrlSafe => "URL-safe",
    }
}
