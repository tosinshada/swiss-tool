//! The key generator page: the Options card, the Public key card, the Private key (or Secret)
//! card and the clipboard note.

use rune::{El, Span, col, icon, row, text};
use rune_kit::{ControlSize, Select, SelectAppearance, SelectOption};
use swiss_core::catalog::Tool;
use swiss_core::keys::{Format, Generated, KeyType};

use super::{Half, Keys, Made};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui::{self, SecretCard};

/// Below this content width the options stack.
const STACK_BELOW: f32 = 720.0;

const TYPE_LABELS: [&str; 4] = ["RSA", "EC", "Ed25519", "Secret"];

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> El {
    let k = &s.keys;
    let mut page = col()
        .key("keys")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Key generator",
            "Make key pairs and secrets on this PC. Private keys stay hidden until you ask.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(options_card(
            k,
            main_width - 56.0 < STACK_BELOW,
            t,
            overlays,
        ));
    if let Some(error) = &k.error {
        page = page.child(
            row()
                .key("keys-error")
                .role("alert")
                .w_full()
                .gap(8.0)
                .items_center()
                .child(icon(&icons::ERROR, 16.0).color(t.w.bad))
                .child(
                    text(error.clone())
                        .font(ty::BODY)
                        .color(t.w.text)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }
    if let Some((kind, bits)) = k.generating {
        return page.child(generating_card(kind, bits, t));
    }
    let Some(made) = &k.made else {
        return page.child(
            ui::card(t)
                .key("keys-empty")
                .w_full()
                .min_h(220.0)
                .center()
                .child(ui::note("Choose a type and select Generate", t)),
        );
    };
    let now = s.clock.now();
    if matches!(made.generated, Generated::Pair(_)) {
        page = page.child(public_card(k, made, now, t));
    }
    let (heading, status) = match &made.generated {
        Generated::Pair(_) => ("Private key", hidden_status(k)),
        Generated::Secret(_) => ("Secret", secret_status(k, made, now)),
    };
    page.child(ui::secret_card(
        SecretCard {
            key: "keys-private",
            heading,
            status: &status,
            revealed: k.revealed_text().map(str::trim_end),
            copied: k.copied.is_some_and(|(h, _)| h == Half::Private),
            on_toggle: super::toggle_reveal,
            on_copy: super::copy_private,
            on_save: super::save_private,
        },
        t,
    ))
    .child(clipboard_note(s, t))
}

fn hidden_status(k: &Keys) -> String {
    if k.is_revealed() { "Shown" } else { "Hidden" }.to_owned()
}

fn secret_status(k: &Keys, made: &Made, now: i64) -> String {
    format!("{} · {}", made.caption(now), hidden_status(k))
}

/// A caption above a control.
fn labelled(caption: &str, control: El, t: &Theme) -> El {
    col()
        .gap(6.0)
        .child(text(caption.to_owned()).font(ty::CAPTION).color(t.w.muted))
        .child(control)
}

fn options_card(k: &Keys, stacked: bool, t: &Theme, overlays: &mut Vec<El>) -> El {
    let selected = KeyType::ALL
        .iter()
        .position(|&kind| kind == k.kind)
        .unwrap_or(0);
    let type_choice = ui::segmented(
        "keys-type",
        "Key type",
        &TYPE_LABELS,
        selected,
        |s, i, _| s.keys.set_kind(KeyType::ALL[i]),
        t,
    );
    let mut options = if stacked {
        col().gap(14.0).items_start()
    } else {
        row().gap(18.0).items_end()
    }
    .key("keys-options")
    .role("region")
    .label("Options")
    .w_full()
    .child(labelled("Type", type_choice, t));

    if !k.kind.sizes().is_empty() {
        let sizes: Vec<SelectOption> = k
            .kind
            .sizes()
            .iter()
            .map(|&bits| SelectOption::new(bits.to_string(), k.kind.size_label(bits)))
            .collect();
        let current = k.bits.to_string();
        let size = Select::options("keys-size", &sizes)
            .label("Size")
            .current(Some(&current))
            .appearance(SelectAppearance::Field)
            .control_size(ControlSize::Large)
            .width(120.0)
            .step_closed(true)
            .open_state(&k.size_picker, |s: &mut State| &mut s.keys.size_picker)
            .on_choose(|s: &mut State, id: &str, _tx: &mut rune::Tx| {
                if let Ok(bits) = id.parse() {
                    s.keys.set_bits(bits);
                }
            })
            .build(&t.k, overlays);
        options = options.child(labelled("Size", field_row(size), t));
    }

    let formats: Vec<SelectOption> = k
        .kind
        .formats()
        .iter()
        .map(|&f| SelectOption::new(format_id(f), f.label()))
        .collect();
    let format = Select::options("keys-format", &formats)
        .label("Format")
        .current(Some(format_id(k.format())))
        .appearance(SelectAppearance::Field)
        .control_size(ControlSize::Large)
        .width(140.0)
        .step_closed(true)
        .open_state(&k.format_picker, |s: &mut State| &mut s.keys.format_picker)
        .on_choose(|s: &mut State, id: &str, _tx: &mut rune::Tx| {
            if let Some(&f) = s.keys.kind.formats().iter().find(|f| format_id(**f) == id) {
                s.keys.set_format(f);
            }
        })
        .build(&t.k, overlays);
    options = options.child(labelled("Format", field_row(format), t));

    let generate = ui::primary_button(
        "keys-generate",
        "Generate",
        None,
        !k.is_generating(),
        super::generate,
        t,
    )
    .px(18.0)
    .h(32.0);
    options = if stacked {
        options.child(generate)
    } else {
        options.child(row().grow(1.0).justify_end().child(generate))
    };
    ui::card(t).w_full().px(16.0).py(14.0).child(options)
}

/// A select field centred in the 32-point height of the type choice and Generate.
fn field_row(select: El) -> El {
    row().h(32.0).items_center().child(select)
}

fn format_id(f: Format) -> &'static str {
    match f {
        Format::Pem => "pem",
        Format::OpenSsh => "openssh",
        Format::Jwk => "jwk",
        Format::Hex => "hex",
        Format::Base64 => "base64",
    }
}

fn generating_card(kind: KeyType, bits: u16, t: &Theme) -> El {
    let what = match kind {
        KeyType::Rsa => format!("RSA {bits} key"),
        KeyType::Ec => format!("EC P-{bits} key"),
        KeyType::Ed25519 => "Ed25519 key".to_owned(),
        KeyType::Secret => format!("{bits}-bit secret"),
    };
    let detail = if kind == KeyType::Rsa && bits >= 4096 {
        "This can take several seconds. You can use other tools meanwhile."
    } else {
        "This takes a moment."
    };
    ui::card(t)
        .key("keys-generating")
        .role("status")
        .label(format!("Generating {what}"))
        .w_full()
        .min_h(220.0)
        .center()
        .gap(6.0)
        .child(
            text(format!("Generating {what}…"))
                .font(ty::HEADING)
                .color(t.w.text),
        )
        .child(text(detail).font(ty::CAPTION).color(t.w.muted))
}

/// Colours a PEM's BEGIN and END lines in the faint colour, as the design does.
fn pem_spans(text: &str, t: &Theme) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        if body.starts_with("-----") {
            spans.push(Span::new(start, start + body.len()).color(t.w.faint));
        }
        start += line.len();
    }
    spans
}

fn public_card(k: &Keys, made: &Made, now: i64, t: &Theme) -> El {
    let w = &t.w;
    let copied = k.copied.is_some_and(|(h, _)| h == Half::Public);
    let header = row()
        .w_full()
        .h(28.0)
        .items_center()
        .gap(8.0)
        .child(ui::heading("Public key", t))
        .child(
            text(made.caption(now))
                .key("keys-public-status")
                .font(ty::CAPTION)
                .color(w.faint)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(ui::acting_on(
            ui::primary_button(
                "keys-public-copy",
                if copied { "Copied" } else { "Copy" },
                None,
                true,
                super::copy_public,
                t,
            ),
            if copied { "Copied" } else { "Copy" },
            "public key",
        ))
        .child(ui::acting_on(
            ui::button("keys-public-save", "Save…", true, super::save_public, t),
            "Save…",
            "public key",
        ));
    let public = made.public.trim_end().to_owned();
    let spans = pem_spans(&public, t);
    ui::card(t)
        .key("keys-public")
        .role("region")
        .label("Public key")
        .w_full()
        .gap(10.0)
        .px(16.0)
        .py(14.0)
        .child(header)
        .child(
            col()
                .key("keys-public-text")
                .w_full()
                .px(12.0)
                .py(10.0)
                .radius(4.0)
                .fill(w.field)
                .border(1.0, w.field_border)
                .child(
                    text(public)
                        .font(ty::MONO)
                        .color(w.text)
                        .spans(spans)
                        .wrap_anywhere()
                        .selectable(true),
                ),
        )
}

fn clipboard_note(s: &State, t: &Theme) -> El {
    let mut note = super::clipboard_note(s.clear_secrets_after);
    if let Some(saved) = &s.keys.note {
        note = format!("{saved} {note}");
    }
    row()
        .key("keys-note")
        .w_full()
        .gap(8.0)
        .items_center()
        .child(icon(&icons::INFO, 14.0).color(t.w.warn_icon))
        .child(
            text(note)
                .font(ty::CAPTION)
                .color(t.w.muted)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}
