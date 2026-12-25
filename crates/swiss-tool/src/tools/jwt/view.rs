//! The JWT page: the token card, the validity banner, the Header and Payload cards, the signature
//! card and the "Verification key" dialog.

use rune::{Color, El, LiveRegion, Span, Tx, col, el, icon, row, text, text_input};
use rune_kit::CodeEditor;
use swiss_core::catalog::Tool;
use swiss_core::jwt::{self, KeyKind, Outcome, ParseError, SecretEncoding, Token};

use super::{Copied, Jwt, Mode, create_view};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui::{self, BannerKind, Note, Tone};

/// The Header card's width beside the Payload card.
const HEADER_WIDTH: f32 = 252.0;
/// Below this content width the Header card sits above the Payload card.
const STACK_BELOW: f32 = 640.0;

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> (El, bool) {
    let j = &s.jwt;
    let now = s.clock.now();
    let create = j.mode == Mode::Create;
    let mode = ui::segmented(
        "jwt-mode",
        "Mode",
        &["Decode", "Create"],
        create as usize,
        |s, i, _| s.jwt.set_mode([Mode::Decode, Mode::Create][i]),
        t,
    );
    let header = |trailing| {
        ui::page_header(
            "JWT",
            "Decode a token, or create and sign one. Everything stays on this PC.",
            Some(trailing),
            t,
        )
    };
    if create {
        let options = row()
            .key("jwt-options")
            .w_full()
            .flex_wrap()
            .items_end()
            .gap(12.0)
            .child(mode)
            .children(create_view::options(&j.create, t, overlays));
        let (cards, scrolls) = create_view::cards(&j.create, now, t, main_width, overlays);
        let mut page = col()
            .key("jwt")
            .w_full()
            .gap(14.0)
            .child(header(favourite_button(s, tool, t)))
            .child(options)
            .child(cards);
        if !scrolls {
            page = page.h_full();
        }
        return (page, scrolls);
    }
    let trailing = row()
        .gap(8.0)
        .items_center()
        .child(ui::primary_button(
            "jwt-paste",
            "Paste",
            Some(&icons::PASTE),
            true,
            super::paste,
            t,
        ))
        .child(ui::button(
            "jwt-clear",
            "Clear",
            true,
            |s: &mut State| s.jwt.clear(),
            t,
        ))
        .child(favourite_button(s, tool, t));
    let mut page = col()
        .key("jwt")
        .w_full()
        .gap(14.0)
        .child(header(trailing))
        .child(row().child(mode))
        .child(token_card(j, t));

    match &j.decoded {
        Ok(token) => {
            if let Some((title, message)) = jwt::validity(&token.payload, now).banner(now) {
                page = page.child(ui::banner(
                    "jwt-banner",
                    BannerKind::Warning,
                    &icons::CLOCK,
                    title,
                    &message,
                    None,
                    t,
                ));
            }
            let header = json_card(j, token, Copied::Header, now, t);
            let payload = json_card(j, token, Copied::Payload, now, t);
            page = page.child(if main_width < STACK_BELOW {
                col()
                    .key("jwt-cards")
                    .w_full()
                    .gap(14.0)
                    .child(header.w_full())
                    .child(payload.w_full())
            } else {
                row()
                    .key("jwt-cards")
                    .w_full()
                    .gap(14.0)
                    .items_start()
                    .child(header.w(HEADER_WIDTH))
                    .child(payload.grow(1.0).w(0.0))
            });
        }
        Err(ParseError::Empty) => {
            page = page.child(
                ui::card(t)
                    .key("jwt-empty")
                    .w_full()
                    .padding(24.0)
                    .items_center()
                    .gap(4.0)
                    .child(
                        text("Paste a token to decode it")
                            .font(ty::NAV)
                            .color(t.w.text),
                    )
                    .child(
                        text("The header, claims and signature appear here as you type.")
                            .font(ty::CAPTION)
                            .color(t.w.faint),
                    ),
            );
        }
        Err(_) => {}
    }
    page = page.child(signature_card(j, t));
    if j.dialog_open {
        overlays.push(key_dialog(j, t, main_width));
    }
    (page, true)
}

fn card(key: &str, label: &str, t: &Theme) -> El {
    ui::card(t)
        .key(key.to_owned())
        .role("region")
        .label(label.to_owned())
        .min_w(0.0)
        .gap(10.0)
        .px(16.0)
        .py(14.0)
}

/// A card's heading with the faint summary beside it and an optional action at the end.
fn card_header(heading: &str, summary: &str, action: Option<El>, t: &Theme) -> El {
    let mut r = row()
        .w_full()
        .h(28.0)
        .items_center()
        .gap(8.0)
        .child(ui::heading(heading, t))
        .child(
            text(summary.to_owned())
                .font(ty::CAPTION)
                .color(t.w.faint)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if let Some(action) = action {
        r = r.child(action);
    }
    r
}

fn copy_button(key: &str, label: &str, which: Copied, j: &Jwt, enabled: bool, t: &Theme) -> El {
    let copied = j.copied.is_some_and(|(c, _)| c == which);
    if !enabled {
        return el()
            .key(key.to_owned())
            .size(32.0, 32.0)
            .center()
            .label(label.to_owned())
            .disabled(true)
            .opacity(0.45)
            .child(icon(&icons::COPY, 16.0).color(t.w.muted));
    }
    ui::icon_button_tinted(
        key.to_owned(),
        if copied { &icons::CHECK } else { &icons::COPY },
        if copied { t.w.ok } else { t.w.muted },
        if copied { "Copied" } else { label },
        super::copy(which),
        t,
    )
}

// The token.

/// The colours of the token's parts over the text as typed, whitespace and all.
pub(super) fn part_spans(text: &str, header: Color, dot: Color, signature: Color) -> Vec<Span> {
    // Past any quotes and `Bearer `, which are not part of the token.
    let compact = jwt::clean(text);
    let start: String = compact.chars().take(4).collect();
    let offset = text.find(&start).unwrap_or(0);
    let mut spans = Vec::new();
    let mut part = 0;
    for (i, ch) in text.char_indices().skip_while(|(i, _)| *i < offset) {
        let end = i + ch.len_utf8();
        let color = match (ch, part) {
            ('.', _) => {
                part += 1;
                Some(dot)
            }
            (_, 0) => Some(header),
            (_, 1) => None,
            _ => Some(signature),
        };
        if let Some(color) = color {
            spans.push(Span::new(i, end).color(color));
        }
    }
    spans
}

fn token_card(j: &Jwt, t: &Theme) -> El {
    let w = &t.w;
    let raw = &j.input.text;
    let summary = match &j.decoded {
        Ok(token) => {
            let n = token.compact.chars().count();
            format!(
                "{n} {} · {} parts",
                if n == 1 { "character" } else { "characters" },
                token.compact.split('.').filter(|p| !p.is_empty()).count()
            )
        }
        Err(_) if raw.trim().is_empty() => String::new(),
        Err(_) => {
            let compact = jwt::clean(raw);
            let parts = compact.split('.').count();
            format!(
                "{} characters · {parts} {}",
                compact.chars().count(),
                if parts == 1 { "part" } else { "parts" }
            )
        }
    };
    let (accent, faint) = (w.accent, w.faint);
    let editor = CodeEditor::new(&j.input)
        .key("jwt-input")
        // Tab moves on: the token is never indented.
        .indent_with_tab(false)
        // Tabbing in scrolls the caret into view, even in a box taller than the window.
        .reveal_caret_on_focus(true)
        .label("Token")
        .placeholder("Paste a token to decode it")
        .line_numbers(false)
        .highlight_active_line(false)
        .highlight_matching_brackets(false)
        .wrap_anywhere(true)
        .plain()
        .padding(12.0, 7.0)
        .style(ty::MONO.lh(19.0))
        .highlight_spans(move |text| part_spans(text, accent, faint, faint))
        .highlight_key(format!("{accent:?}"))
        .on_edit(|s: &mut State| &mut s.jwt.input)
        .on_change(|s: &mut State, _tx: &mut Tx| s.jwt.recompute())
        .build(&t.k)
        .w_full()
        .h_full();
    let invalid = matches!(&j.decoded, Err(e) if *e != ParseError::Empty);
    let mut field = col()
        .w_full()
        .h(78.0)
        .fill(w.field)
        .border(1.0, w.field_border)
        .radius(4.0)
        .clip_rounded(4.0)
        .child(editor);
    field = if invalid {
        field.border_sides([1.0, 1.0, 2.0, 1.0], w.bad)
    } else {
        ui::input_edge(field, j.input.focused, t)
    };
    let mut card = card("jwt-token-card", "Encoded token", t)
        .child(card_header(
            "Encoded token",
            &summary,
            Some(copy_button(
                "jwt-copy-token",
                "Copy token",
                Copied::Token,
                j,
                !raw.trim().is_empty(),
                t,
            )),
            t,
        ))
        .child(field);
    if let Err(err) = &j.decoded
        && *err != ParseError::Empty
    {
        card = card.child(
            row()
                .key("jwt-error")
                .role("alert")
                .live_region(LiveRegion::Assertive)
                .w_full()
                .gap(8.0)
                .items_center()
                .child(icon(&icons::ERROR, 16.0).color(w.bad))
                .child(
                    text(err.to_string())
                        .font(ty::BODY)
                        .color(w.text)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }
    if let Some(note) = &j.note {
        card = card.child(
            text(note.clone())
                .key("jwt-note")
                .font(ty::CAPTION)
                .color(w.text)
                .live_region(LiveRegion::Polite),
        );
    }
    card
}

// Header and payload.

fn json_card(j: &Jwt, token: &Token, which: Copied, now: i64, t: &Theme) -> El {
    let (key, heading, summary, value) = match which {
        Copied::Header => (
            "jwt-header",
            "Header",
            token.header_summary(),
            &token.header,
        ),
        _ => (
            "jwt-payload",
            "Payload",
            token.payload_summary(),
            &token.payload,
        ),
    };
    let copy_label = format!("Copy {}", heading.to_lowercase());
    let payload = &token.payload;
    let view = ui::json_view(
        &format!("{key}-json"),
        value,
        |name| {
            if which != Copied::Payload {
                return None;
            }
            jwt::claim_note(payload, name, now).map(|n| Note {
                text: n.text,
                tone: if n.bad { Tone::Bad } else { Tone::Quiet },
            })
        },
        t,
    );
    card(&format!("{key}-card"), heading, t)
        .child(card_header(
            heading,
            &summary,
            Some(copy_button(
                &format!("{key}-copy"),
                &copy_label,
                which,
                j,
                true,
                t,
            )),
            t,
        ))
        .child(view)
}

// The signature.

fn signature_card(j: &Jwt, t: &Theme) -> El {
    let w = &t.w;
    let decoded = j.decoded.as_ref().ok();
    let (glyph, tint, disc) = match &j.outcome {
        Outcome::Verified { .. } => (&icons::SHIELD_CHECK, w.ok, w.ok_bg),
        Outcome::Mismatch { .. } => (&icons::SHIELD_X, w.bad, w.bad_bg),
        Outcome::NotChecked { .. } => (&icons::KEY, w.muted, w.sel),
        Outcome::CantCheck(_) | Outcome::NoSignature | Outcome::NotSigned => {
            (&icons::WARNING, w.warn_icon, w.warn_bg)
        }
    };
    let (title, explanation) = match decoded {
        Some(_) => (j.outcome.title().to_owned(), j.outcome.explanation()),
        None => (
            "Not checked".to_owned(),
            "Paste a token, then add its secret or public key to check the signature".to_owned(),
        ),
    };
    let result = col()
        .key("jwt-signature-result")
        .role("status")
        .live_region(LiveRegion::Polite)
        .grow(1.0)
        .min_w(0.0)
        .child(text(title).font(ty::NAV_STRONG).color(w.text))
        .child(text(explanation).font(ty::CAPTION).color(w.muted).wrap());
    let mut card = row()
        .key("jwt-signature")
        .fill(w.card)
        .border(1.0, w.card_border)
        .radius(8.0)
        .role("region")
        .label("Signature")
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(12.0)
        .px(16.0)
        .py(12.0)
        .child(
            el().size(32.0, 32.0)
                .radius(16.0)
                .fill(disc)
                .center()
                .child(icon(glyph, 16.0).color(tint)),
        )
        .child(result);
    // An unsigned token has nothing to check.
    if !matches!(j.outcome, Outcome::NoSignature | Outcome::NotSigned) || decoded.is_none() {
        card = card
            .child(key_kind_choice("jwt-key-kind", j, t))
            .child(ui::button(
                "jwt-key",
                if j.has_key() { "Change key" } else { "Add key" },
                true,
                super::open_dialog,
                t,
            ));
    }
    card
}

fn key_kind_choice(key: &str, j: &Jwt, t: &Theme) -> El {
    ui::segmented(
        key,
        "Key type",
        &["Secret", "Public key"],
        (j.key_kind == KeyKind::PublicKey) as usize,
        |s, i, _| {
            s.jwt.set_key_kind(if i == 0 {
                KeyKind::Secret
            } else {
                KeyKind::PublicKey
            })
        },
        t,
    )
}

// The key dialog.

fn key_dialog(j: &Jwt, t: &Theme, main_width: f32) -> El {
    let w = &t.w;
    let close = |s: &mut State, tx: &mut Tx| super::close_dialog(s, tx);
    let mut body = col().w_full().gap(12.0);
    body = body.child(row().child(key_kind_choice("jwt-dialog-kind", j, t)));
    match j.key_kind {
        KeyKind::Secret => {
            let shown = !j.secret.is_masked();
            let field = text_input(&j.secret, ty::BODY)
                .key("jwt-secret")
                .single_line()
                .secure()
                .label("Secret")
                .placeholder("The shared secret", w.faint)
                .color(w.text)
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut State| &mut s.jwt.secret)
                .on_input_change(|s: &mut State, _tx: &mut Tx| s.jwt.recheck());
            let input = row()
                .h(32.0)
                .px(10.0)
                .items_center()
                .grow(1.0)
                .min_w(0.0)
                .fill(w.field)
                .border(1.0, w.field_border)
                .radius(4.0)
                .child(field);
            let input = ui::input_edge(input, j.secret.focused, t);
            body = body
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(input)
                        .child(ui::button(
                            "jwt-secret-show",
                            if shown { "Hide" } else { "Show" },
                            true,
                            super::toggle_secret_shown,
                            t,
                        )),
                )
                .child(
                    row()
                        .gap(12.0)
                        .items_center()
                        .child(text("The secret is").font(ty::BODY).color(w.muted))
                        .child(ui::segmented(
                            "jwt-encoding",
                            "Secret encoding",
                            &["Text", "Base64", "Base64url"],
                            match j.encoding {
                                SecretEncoding::Text => 0,
                                SecretEncoding::Base64 => 1,
                                SecretEncoding::Base64Url => 2,
                            },
                            |s, i, _| {
                                s.jwt.set_encoding(match i {
                                    0 => SecretEncoding::Text,
                                    1 => SecretEncoding::Base64,
                                    _ => SecretEncoding::Base64Url,
                                })
                            },
                            t,
                        )),
                );
        }
        KeyKind::PublicKey => {
            let editor = CodeEditor::new(&j.public)
                .key("jwt-public")
                // Tab moves on: the token is never indented.
                .indent_with_tab(false)
                // Tabbing in scrolls the caret into view, even in a box taller than the window.
                .reveal_caret_on_focus(true)
                .label("Public key")
                .placeholder("Paste a PEM public key or certificate, a JWK or a JWK Set")
                .line_numbers(false)
                .highlight_active_line(false)
                .highlight_matching_brackets(false)
                .wrap_anywhere(true)
                .plain()
                .padding(12.0, 8.0)
                .style(ty::MONO)
                .on_edit(|s: &mut State| &mut s.jwt.public)
                .on_change(|s: &mut State, _tx: &mut Tx| s.jwt.recheck())
                .build(&t.k)
                .w_full()
                .h_full();
            body = body.child(ui::input_edge(
                col()
                    .w_full()
                    .h(180.0)
                    .fill(w.field)
                    .radius(4.0)
                    .clip_rounded(4.0)
                    .child(editor),
                j.public.focused,
                t,
            ));
        }
    }
    if let Some(problem) = j.key_problem() {
        body = body.child(
            text(problem)
                .key("jwt-key-problem")
                .font(ty::CAPTION)
                .color(w.bad)
                .wrap()
                .live_region(LiveRegion::Polite),
        );
    }
    let result = match &j.decoded {
        Ok(_) => format!("{}. {}", j.outcome.title(), j.outcome.explanation()),
        Err(_) => "Paste a token to check it with this key.".to_owned(),
    };
    body = body.child(
        text(result)
            .key("jwt-dialog-result")
            .role("status")
            .font(ty::CAPTION)
            .color(w.muted)
            .wrap()
            .live_region(LiveRegion::Polite),
    );
    body = body.child(
        text("The key is kept in memory while Swiss Tool is open, and never saved.")
            .font(ty::CAPTION)
            .color(w.faint)
            .wrap(),
    );

    let dialog = col()
        .key("jwt-dialog")
        .role("dialog")
        .label("Verification key")
        .modal(true, |s: &mut State| s.jwt.dialog_open = false)
        .focus_return("jwt-key")
        .w((main_width - 32.0).clamp(320.0, 560.0))
        .fill(w.pop)
        .border(1.0, w.pop_border)
        .radius(8.0)
        .shadow(24.0, 48.0, rune::Color::BLACK.alpha(0.28))
        .padding(20.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(ui::heading("Verification key", t).grow(1.0))
                .child(ui::icon_button(
                    "jwt-dialog-close",
                    &icons::CLOSE,
                    "Close",
                    close,
                    t,
                )),
        )
        .child(body)
        .child(
            row()
                .w_full()
                .child(el().grow(1.0))
                .child(ui::primary_button(
                    "jwt-dialog-done",
                    "Done",
                    None,
                    true,
                    close,
                    t,
                )),
        );
    col()
        .key("jwt-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(w.scrim)
        .center()
        .child(dialog)
}
