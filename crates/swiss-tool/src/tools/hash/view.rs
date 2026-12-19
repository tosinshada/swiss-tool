//! The Hash page: the input, the HMAC key and Expected value, and every result.

use rune::{El, Tx, col, el, row, text};
use swiss_core::catalog::Tool;
use swiss_core::hash::{self as core, Algorithm, Comparison, Format, KeyFormat, LineBreaks};

use super::{Hash, InputMode};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, ty};
use crate::ui::{self, CodeInput, LineInput, ResultRow};

const TEXT_HEIGHT: f32 = 150.0;

/// The Copy button key for one algorithm's row.
pub fn copy_key(a: Algorithm) -> String {
    format!("{}-copy", row_key(a))
}

fn row_key(a: Algorithm) -> String {
    format!("hash-{}", a.name().to_lowercase())
}

pub fn page(s: &State, tool: &'static Tool, t: &Theme) -> El {
    let h = &s.hash;
    let header = ui::page_header(
        "Hash",
        "Compute MD5, SHA-1, SHA-2 and SHA-3 hashes of text and files.",
        Some(favourite_button(s, tool, t)),
        t,
    );
    let mut choices = row()
        .key("hash-choices")
        .w_full()
        .items_center()
        .gap(12.0)
        .flex_wrap()
        .child(ui::segmented(
            "hash-input-mode",
            "Input",
            &["Text", "File"],
            h.mode as usize,
            |s, i, _| {
                s.hash.set_mode(if i == 0 {
                    InputMode::Text
                } else {
                    InputMode::File
                })
            },
            t,
        ))
        .child(ui::segmented(
            "hash-format",
            "Output format",
            &["Hex", "Hex upper case", "Base64"],
            h.format as usize,
            |s, i, _| {
                s.hash.format = match i {
                    0 => Format::Hex,
                    1 => Format::HexUpper,
                    _ => Format::Base64,
                }
            },
            t,
        ));
    if h.mode == InputMode::Text {
        choices = choices.child(ui::segmented(
            "hash-breaks",
            "Line breaks",
            &["LF", "CRLF"],
            h.breaks as usize,
            |s, i, _| {
                s.hash.set_breaks(if i == 0 {
                    LineBreaks::Lf
                } else {
                    LineBreaks::CrLf
                })
            },
            t,
        ));
    }

    col()
        .key("hash")
        .w_full()
        .gap(14.0)
        .on_drop_files(
            |s: &mut State, paths: &[std::path::PathBuf], _tx: &mut Tx| s.hash.drop_files(paths),
        )
        .on_drop_hover(|s: &mut State, over: bool, _tx: &mut Tx| s.hash.drop_hover = over)
        .child(header)
        .child(choices)
        .child(input_card(s, t))
        .child(options_card(h, t))
        .child(results_card(h, t))
}

fn input_card(s: &State, t: &Theme) -> El {
    let h = &s.hash;
    let mut card = ui::tool_card("hash-input-card", "Input", t);
    match h.mode {
        InputMode::Text => {
            let actions = vec![
                ui::button("hash-paste", "Paste", true, super::paste, t),
                ui::button(
                    "hash-clear",
                    "Clear",
                    true,
                    |s: &mut State| s.hash.clear(),
                    t,
                ),
            ];
            let editor = ui::code_input(
                CodeInput {
                    key: "hash-input",
                    label: "Text to hash",
                    placeholder: "Type or paste text to hash",
                    edit: &h.input,
                    on_edit: |s| &mut s.hash.input,
                    on_change: |s, _| s.hash.recompute_text(),
                    language: None,
                    wrap: true,
                },
                |e| e,
                t,
            );
            card = card
                .child(ui::card_header("Text", actions, t))
                .child(editor.h(TEXT_HEIGHT));
            let status = if h.input.text.is_empty() {
                String::new()
            } else {
                ui::characters(&h.input.text)
            };
            card = card.child(ui::status("hash-input-status", status, t));
        }
        InputMode::File => {
            card = card.child(ui::card_header("File", vec![], t));
            card = match &h.file {
                None => card.child(ui::drop_area(
                    "hash-drop",
                    "Drop a file here",
                    "Any file, of any size. It is read here and never uploaded.",
                    vec![ui::button(
                        "hash-open",
                        "Open file",
                        true,
                        super::choose_file,
                        t,
                    )],
                    h.drop_hover,
                    t,
                )),
                Some(file) => {
                    let mut line = row()
                        .key("hash-file")
                        .w_full()
                        .items_center()
                        .gap(10.0)
                        .px(12.0)
                        .py(10.0)
                        .radius(4.0)
                        .fill(t.w.field)
                        .border(
                            if h.drop_hover { 2.0 } else { 1.0 },
                            if h.drop_hover {
                                t.w.accent
                            } else {
                                t.w.field_border
                            },
                        )
                        .child(rune::icon(&crate::theme::icons::FILE, 20.0).color(t.w.muted))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(file.name.clone())
                                        .key("hash-file-name")
                                        .font(ty::BODY_STRONG)
                                        .color(t.w.text)
                                        .wrap_anywhere(),
                                )
                                .child(
                                    text(ui::file_size(file.size))
                                        .key("hash-file-size")
                                        .font(ty::CAPTION)
                                        .color(t.w.faint),
                                ),
                        );
                    if h.progress().is_some() {
                        line = line.child(ui::button(
                            "hash-cancel",
                            "Cancel",
                            true,
                            |s: &mut State| s.hash.cancel(),
                            t,
                        ));
                    }
                    line = line
                        .child(ui::button(
                            "hash-open",
                            "Open another",
                            true,
                            super::choose_file,
                            t,
                        ))
                        .child(ui::button(
                            "hash-clear",
                            "Clear",
                            true,
                            |s: &mut State| s.hash.clear(),
                            t,
                        ));
                    card.child(line)
                }
            };
            if let Some(share) = h.progress() {
                card = card.child(
                    col()
                        .key("hash-progress")
                        .w_full()
                        .gap(6.0)
                        .child(ui::progress_bar("hash-progress-bar", "Hashing", share, t))
                        .child(ui::status(
                            "hash-progress-text",
                            format!("Hashing… {}%", (share * 100.0).floor() as u32),
                            t,
                        )),
                );
            }
            if let Some(error) = &h.error {
                card = card.child(ui::error_line("hash-error", error, None, t));
            }
        }
    }
    if let Some(note) = &h.note {
        card = card.child(ui::note_line("hash-note", note, t));
    }
    card
}

fn options_card(h: &Hash, t: &Theme) -> El {
    let key_input = ui::line_input(
        LineInput {
            key: "hash-key",
            label: "HMAC key",
            placeholder: "Optional. Leave empty for plain hashes",
            edit: &h.key,
            on_edit: |s| &mut s.hash.key,
            on_change: |s, _| s.hash.key_changed(),
            mono: true,
            invalid: h.key_error.is_some(),
        },
        t,
    );
    let show = ui::button(
        "hash-key-show",
        if h.key.is_masked() { "Show" } else { "Hide" },
        true,
        super::toggle_key_shown,
        t,
    );
    let format = ui::segmented(
        "hash-key-format",
        "Key format",
        &["Text", "Hex", "Base64"],
        h.key_format as usize,
        |s, i, _| {
            s.hash.set_key_format(match i {
                0 => KeyFormat::Text,
                1 => KeyFormat::Hex,
                _ => KeyFormat::Base64,
            })
        },
        t,
    );
    let mut key_col = col()
        .w_full()
        .gap(6.0)
        .child(text("HMAC key").font(ty::CAPTION).color(t.w.muted))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .flex_wrap()
                .child(key_input)
                .child(show)
                .child(format),
        );
    if let Some(e) = h.key_error {
        key_col = key_col.child(ui::error_line("hash-key-error", &e.to_string(), None, t));
    }

    let comparison = h.comparison();
    let expected_input = ui::line_input(
        LineInput {
            key: "hash-expected",
            label: "Expected hash",
            placeholder: "Paste a hash to compare, in hex or Base64",
            edit: &h.expected,
            on_edit: |s| &mut s.hash.expected,
            on_change: |_, _| {},
            mono: true,
            invalid: false,
        },
        t,
    );
    let mut expected_col = col()
        .w_full()
        .gap(6.0)
        .child(text("Expected").font(ty::CAPTION).color(t.w.muted))
        .child(expected_input);
    if comparison != Comparison::Empty {
        let good = matches!(comparison, Comparison::Matches(_));
        expected_col = expected_col.child(
            row()
                .key("hash-comparison")
                // A role keeps the row, and so its live region, in the accessibility tree.
                .role("status")
                .gap(6.0)
                .items_center()
                .live_region(rune::LiveRegion::Polite)
                .child(
                    rune::icon(
                        if good {
                            &crate::theme::icons::CHECK
                        } else {
                            &crate::theme::icons::INFO
                        },
                        14.0,
                    )
                    .color(if good { t.w.ok } else { t.w.muted }),
                )
                .child(
                    text(comparison.to_string())
                        .font(ty::CAPTION)
                        .color(if good { t.w.ok } else { t.w.text }),
                ),
        );
    }
    ui::tool_card("hash-options-card", "Key and comparison", t)
        .gap(14.0)
        .child(key_col)
        .child(expected_col)
}

fn results_card(h: &Hash, t: &Theme) -> El {
    let keyed = !h.key.text.is_empty();
    let heading = if keyed { "HMAC" } else { "Hashes" };
    let card =
        ui::tool_card("hash-results-card", heading, t).child(ui::card_header(heading, vec![], t));
    let Some(results) = h.results() else {
        let hint = if h.key_error.is_some() {
            "Fix the key to see the results."
        } else if h.is_working() {
            "Hashing…"
        } else {
            "Type text or open a file to hash it"
        };
        return card.child(ui::hint_box("hash-hint", hint, t).h(90.0));
    };
    let matched = match h.comparison() {
        Comparison::Matches(a) => Some(a),
        _ => None,
    };
    let count = results.digests.len();
    let rows = results
        .digests
        .iter()
        .enumerate()
        .map(|(i, (a, digest))| {
            let key = row_key(*a);
            let value = core::format(digest, h.format);
            let name = if keyed {
                format!("HMAC-{}", a.name())
            } else {
                a.name().to_owned()
            };
            let mut r = ResultRow::new(&key, &name, &value);
            if matched == Some(*a) {
                r.badge = Some("Matches");
            }
            if a.insecure() {
                r.note = Some("Not safe for security use. Suitable only as a checksum.");
            }
            let copy = ui::copy_button_for(
                copy_key(*a),
                &name,
                h.copied.is(&copy_key(*a)),
                true,
                super::copy_result(i),
                t,
            );
            ui::result_row(r, vec![copy], i + 1 == count, t)
        })
        .collect();
    card.child(ui::result_rows("hash-results", heading, rows, t))
        .child(el())
}
