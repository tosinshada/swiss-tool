//! Create's cards and the "Signing key" dialog.

use rune::{El, LiveRegion, ScrollSpec, Tx, col, el, icon, row, text, text_input};
use swiss_core::jwt::{self, ALGORITHMS, SecretEncoding};

use super::create::{self, Create, LIFETIMES, Signed};
use crate::State;
use crate::theme::{Theme, icons, ty};
use crate::ui::{self, Choice, CodeInput, LineInput};

/// The time claims, in the order their notes are shown.
const TIMES: [&str; 3] = ["iat", "nbf", "exp"];

/// Algorithm, Type and Key ID, for the row that starts with the mode.
pub fn options(c: &Create, t: &Theme, overlays: &mut Vec<El>) -> Vec<El> {
    let line = |key, label, placeholder, edit, on_edit, width| {
        let input = ui::line_input(
            LineInput {
                key,
                label,
                placeholder,
                edit,
                on_edit,
                on_change: |s, _| s.jwt.create.sign(),
                mono: false,
                invalid: false,
            },
            t,
        );
        ui::labelled(label, row().w(width).child(input), t)
    };
    vec![
        ui::choice(
            Choice {
                key: "jwt-alg",
                label: "Algorithm",
                options: &ALGORITHMS,
                selected: c.alg,
                width: 110.0,
                picker: &c.alg_picker,
                on_picker: |s| &mut s.jwt.create.alg_picker,
                on_pick: |s, i| s.jwt.create.set_alg(i),
            },
            t,
            overlays,
        ),
        line(
            "jwt-typ",
            "Type",
            "",
            &c.typ,
            |s| &mut s.jwt.create.typ,
            90.0,
        ),
        line(
            "jwt-kid",
            "Key ID",
            "Optional",
            &c.kid,
            |s| &mut s.jwt.create.kid,
            170.0,
        ),
    ]
}

/// The payload beside the key and the signed token.
pub fn cards(
    c: &Create,
    now: i64,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> (El, bool) {
    let stacked = main_width < ui::STACK_BELOW;
    let payload = payload_card(c, now, t, overlays);
    let key = key_card(c, t);
    let token = token_card(c, t);
    if c.dialog_open {
        overlays.push(key_dialog(c, t, main_width));
    }
    let cards = if stacked {
        col()
            .key("jwt-create")
            .w_full()
            .gap(14.0)
            .child(payload.h(400.0))
            .child(key)
            .child(token.h(ui::STACKED_CARD_HEIGHT))
    } else {
        row()
            .key("jwt-create")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(14.0)
            .child(payload.grow(1.0).w(0.0).h_full())
            .child(
                col()
                    .grow(1.0)
                    .w(0.0)
                    .h_full()
                    .min_h(0.0)
                    .gap(14.0)
                    .child(key)
                    .child(token.w_full().grow(1.0).min_h(0.0)),
            )
    };
    (cards, stacked)
}

fn payload_card(c: &Create, now: i64, t: &Theme, overlays: &mut Vec<El>) -> El {
    let w = &t.w;
    let input = ui::code_input(
        CodeInput {
            key: "jwt-claims",
            label: "Payload",
            placeholder: "Type or paste the claims as JSON",
            edit: &c.payload,
            on_edit: |s| &mut s.jwt.create.payload,
            on_change: |s, _| s.jwt.create.read_claims(),
            language: Some("json"),
            wrap: true,
        },
        |e| e.rows(1),
        t,
    );
    let mut card = ui::tool_card("jwt-payload-card", "Payload", t)
        .child(ui::card_header(
            "Payload",
            vec![
                ui::button("jwt-claims-paste", "Paste", true, create::paste, t),
                ui::button(
                    "jwt-claims-clear",
                    "Clear",
                    true,
                    |s: &mut State| s.jwt.create.set_payload(""),
                    t,
                ),
            ],
            t,
        ))
        .child(input);
    match &c.claims {
        Err(e) => {
            card = card.child(ui::error_line(
                "jwt-claims-error",
                &e.to_string(),
                Some(ui::button(
                    "jwt-claims-error-go",
                    "Go to error",
                    true,
                    create::go_to_error,
                    t,
                )),
                t,
            ));
        }
        Ok(Some(claims)) => {
            let mut notes = col().key("jwt-claims-times").w_full().gap(4.0);
            for name in TIMES {
                let Some(note) = jwt::claim_note(&claims.value, name, now) else {
                    continue;
                };
                notes = notes.child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .items_center()
                        .child(text(name).font(ty::MONO).color(w.json_key).w(32.0))
                        .child(
                            text(note.text)
                                .key(format!("jwt-claims-{name}"))
                                .font(ty::CAPTION)
                                .color(if note.bad { w.bad } else { w.muted })
                                .wrap()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                );
            }
            if claims.value.get("exp").is_none() {
                notes = notes.child(ui::info_line(
                    "jwt-no-exp",
                    "There is no `exp`, so this token never expires.",
                    t,
                ));
            }
            card = card.child(notes);
        }
        Ok(None) => {}
    }
    if let Some(note) = &c.note {
        card = card.child(ui::note_line("jwt-claims-note", note, t));
    }
    card.child(
        row()
            .w_full()
            .gap(8.0)
            .items_end()
            .child(ui::choice(
                Choice {
                    key: "jwt-lifetime",
                    label: "Expires after",
                    options: &LIFETIMES.map(|(label, _)| label),
                    selected: c.lifetime,
                    width: 130.0,
                    picker: &c.lifetime_picker,
                    on_picker: |s| &mut s.jwt.create.lifetime_picker,
                    on_pick: |s, i| s.jwt.create.lifetime = i,
                },
                t,
                overlays,
            ))
            .child(
                ui::button(
                    "jwt-set-times",
                    "Set times",
                    c.claims.is_ok(),
                    create::set_times,
                    t,
                )
                .h(32.0),
            ),
    )
}

/// What was read from the key, or what is wrong with it.
fn key_line(c: &Create) -> Result<String, &str> {
    match &c.key {
        Ok(Some(key)) => Ok(jwt::describe(key)),
        Ok(None) => Ok(if c.uses_secret() {
            format!("{} signs with a shared secret", c.alg())
        } else {
            format!("{} signs with a private key", c.alg())
        }),
        Err(e) => Err(e),
    }
}

fn key_card(c: &Create, t: &Theme) -> El {
    let w = &t.w;
    let (line, color) = match key_line(c) {
        Ok(line) if c.has_key() => (format!("{line} · hidden"), w.muted),
        Ok(line) => (line, w.muted),
        Err(e) => (e.to_owned(), w.bad),
    };
    row()
        .key("jwt-signing-card")
        .role("region")
        .label("Signing key")
        .w_full()
        .fill(w.card)
        .border(1.0, w.card_border)
        .radius(8.0)
        .items_center()
        .gap(12.0)
        .px(14.0)
        .py(12.0)
        .child(
            el().size(32.0, 32.0)
                .radius(16.0)
                .fill(w.sel)
                .center()
                .child(icon(&icons::KEY, 16.0).color(w.muted)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(ui::heading("Signing key", t))
                .child(
                    text(line)
                        .key("jwt-signing-line")
                        .font(ty::CAPTION)
                        .color(color)
                        .wrap()
                        .live_region(LiveRegion::Polite),
                ),
        )
        .child(ui::button(
            "jwt-signing-open",
            if c.has_key() { "Change key" } else { "Add key" },
            true,
            create::open_dialog,
            t,
        ))
}

fn token_card(c: &Create, t: &Theme) -> El {
    let w = &t.w;
    let shown = match &c.signed {
        Signed::Token(token) => Some(token),
        Signed::Working(before) => before.as_ref(),
        _ => None,
    };
    let has = shown.is_some();
    let card = ui::tool_card("jwt-signed-card", "Signed token", t).child(ui::card_header(
        "Signed token",
        vec![
            ui::button(
                "jwt-open-in-decode",
                "Open in Decode",
                has,
                create::open_in_decode,
                t,
            ),
            ui::primary_copy_button(
                "jwt-create-copy",
                c.copied.is("jwt-create-copy"),
                has,
                create::copy,
                t,
            ),
        ],
        t,
    ));
    let Some(token) = shown else {
        let hint = match &c.signed {
            Signed::Missing(what) => what,
            Signed::Failed(why) => {
                return card
                    .child(ui::hint_box("jwt-create-hint", "No token was made", t))
                    .child(ui::error_line("jwt-create-error", why, None, t));
            }
            _ => "Signing…",
        };
        return card.child(ui::hint_box("jwt-create-hint", hint, t));
    };
    let spans = super::view::part_spans(token, w.accent, w.faint, w.faint);
    let body = ui::field(t).child(
        col()
            .key("jwt-signed-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(12.0)
            .scroll(ScrollSpec::default())
            .child(
                text(token.clone())
                    .key("jwt-signed")
                    .font(ty::MONO.lh(19.0))
                    .color(w.text)
                    .spans(spans)
                    .wrap_anywhere()
                    .selectable(true),
            ),
    );
    let mut card = card.child(body);
    if let Some(weak) = c.weakness() {
        card = card.child(warning("jwt-weak", &weak, t));
    }
    let line = match &c.signed {
        Signed::Working(_) => "Signing…".to_owned(),
        _ => format!("{} · signed with {}", ui::characters(token), c.alg()),
    };
    card.child(ui::status("jwt-create-status", line, t))
}

/// A strip on the warning fill, for a key that signs but is too short.
fn warning(key: &str, message: &str, t: &Theme) -> El {
    let w = &t.w;
    row()
        .key(key.to_owned())
        .role("status")
        .live_region(LiveRegion::Polite)
        .w_full()
        .gap(10.0)
        .items_center()
        .px(12.0)
        .py(8.0)
        .radius(4.0)
        .fill(w.warn_bg)
        .child(icon(&icons::WARNING, 16.0).color(w.warn_icon))
        .child(
            text(message.to_owned())
                .font(ty::CAPTION)
                .color(w.text)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

// The key dialog.

/// What the chosen algorithm signs with, for the dialog.
fn needs(alg: &str) -> String {
    let key = match alg {
        "ES256" => "a P-256 private key, as PEM or JWK",
        "ES384" => "a P-384 private key, as PEM or JWK",
        "EdDSA" => "an Ed25519 private key, as PEM or JWK",
        _ if alg.starts_with("HS") => "a secret that whoever checks the token also has",
        _ => "an RSA private key, as PEM or JWK",
    };
    format!(
        "{alg} signs with {key}. It stays in memory while the app is open and is never saved. A \
         test key from the key generator is safer."
    )
}

fn key_dialog(c: &Create, t: &Theme, main_width: f32) -> El {
    let w = &t.w;
    let edit = c.key_edit();
    let secret = c.uses_secret();
    let name = if secret { "Secret" } else { "Private key" };
    let shown = edit.is_revealed();

    let mut field = text_input(edit, if secret { ty::BODY } else { ty::MONO })
        .key("jwt-signing-key")
        .secure()
        .label(name)
        .placeholder(
            if secret {
                "The shared secret"
            } else {
                "Paste a private key as PEM or JWK"
            },
            w.faint,
        )
        .color(w.text)
        .on_edit(|s: &mut State| s.jwt.create.key_edit_mut())
        .on_input_change(|s: &mut State, _: &mut Tx| s.jwt.create.read_key());
    let boxed = if secret {
        field = field.single_line().grow(1.0).min_w(0.0).py(5.0);
        row().h(32.0).px(10.0).items_center()
    } else {
        field = field.w_full().grow(1.0).min_h(0.0).px(12.0).py(8.0);
        col().h(156.0).clip_rounded(4.0)
    };
    let boxed = boxed
        .key("jwt-signing-box")
        .w_full()
        .fill(w.field)
        .radius(4.0)
        .child(field);

    let mut body = col()
        .w_full()
        .gap(12.0)
        .child(ui::heading("Signing key", t))
        .child(text(needs(c.alg())).font(ty::BODY).color(w.muted).wrap())
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(text(name).font(ty::BODY).color(w.text).grow(1.0))
                .child(ui::acting_on(
                    ui::button("jwt-signing-paste", "Paste", true, create::paste_key, t),
                    "Paste",
                    &name.to_lowercase(),
                ))
                .child(ui::acting_on(
                    ui::button_with_icon(
                        "jwt-signing-show",
                        if shown { &icons::EYE_OFF } else { &icons::EYE },
                        if shown { "Hide" } else { "Show" },
                        true,
                        create::toggle_shown,
                        t,
                    ),
                    if shown { "Hide" } else { "Show" },
                    &name.to_lowercase(),
                )),
        )
        .child(ui::input_edge(boxed, edit.focused, t));
    if secret {
        body = body.child(
            row()
                .gap(12.0)
                .items_center()
                .child(text("The secret is").font(ty::BODY).color(w.muted))
                .child(ui::segmented(
                    "jwt-signing-encoding",
                    "Secret encoding",
                    &["Text", "Base64", "Base64url"],
                    match c.encoding {
                        SecretEncoding::Text => 0,
                        SecretEncoding::Base64 => 1,
                        SecretEncoding::Base64Url => 2,
                    },
                    |s, i, _| {
                        s.jwt.create.set_encoding(match i {
                            0 => SecretEncoding::Text,
                            1 => SecretEncoding::Base64,
                            _ => SecretEncoding::Base64Url,
                        })
                    },
                    t,
                )),
        );
    }
    if c.has_key() {
        let (glyph, tint, line) = match key_line(c) {
            Ok(line) => (&icons::CHECK_CIRCLE, w.ok, line),
            Err(e) => (&icons::ERROR, w.bad, e.to_owned()),
        };
        body = body.child(
            row()
                .key("jwt-signing-status")
                .role("status")
                .live_region(LiveRegion::Polite)
                .w_full()
                .gap(8.0)
                .items_center()
                .child(icon(glyph, 16.0).color(tint))
                .child(
                    text(line)
                        .font(ty::BODY)
                        .color(w.text)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }
    if let Some(weak) = c.weakness() {
        body = body.child(warning("jwt-signing-weak", &weak, t));
    }
    if let Some(note) = &c.key_note {
        body = body.child(ui::note_line("jwt-signing-note", note, t));
    }

    let dialog = col()
        .key("jwt-signing-dialog")
        .role("dialog")
        .label("Signing key")
        .modal(true, |s: &mut State| {
            s.jwt.create.dialog_open = false;
            s.jwt.create.hide();
        })
        .focus_return("jwt-signing-open")
        .w((main_width - 32.0).clamp(320.0, 520.0))
        .fill(w.pop)
        .border(1.0, w.pop_border)
        .radius(8.0)
        .clip_rounded(8.0)
        .shadow(24.0, 48.0, rune::Color::BLACK.alpha(0.28))
        .child(body.px(24.0).pt(22.0).pb(20.0))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .px(24.0)
                .py(16.0)
                .fill(w.layer)
                .border_sides([1.0, 0.0, 0.0, 0.0], w.pop_border)
                .child(el().grow(1.0))
                .child(
                    ui::button(
                        "jwt-signing-clear",
                        "Clear",
                        c.has_key(),
                        create::clear_key,
                        t,
                    )
                    .h(32.0)
                    .min_w(88.0)
                    .justify_center(),
                )
                .child(
                    ui::primary_button(
                        "jwt-signing-done",
                        "Done",
                        None,
                        true,
                        create::close_dialog,
                        t,
                    )
                    .h(32.0)
                    .min_w(88.0)
                    .justify_center(),
                ),
        );
    col()
        .key("jwt-signing-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(w.scrim)
        .center()
        .child(dialog)
}
