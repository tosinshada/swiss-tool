//! The certificate page: Open file and Paste PEM, the drop area, the file summary, the chain,
//! the date status, the details and the password dialog.

use rune::{El, LiveRegion, Tx, col, el, icon, row, text, text_input};
use swiss_core::catalog::Tool;
use swiss_core::certificate::{Details, Link};

use super::{Certificate, Fingerprint, OpenFile};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui;

/// The label column of the details list.
const LABEL_WIDTH: f32 = 150.0;
/// Below this content width each detail's label sits above its value.
const STACK_BELOW: f32 = 560.0;

pub fn page(
    s: &State,
    tool: &'static Tool,
    t: &Theme,
    main_width: f32,
    overlays: &mut Vec<El>,
) -> El {
    let c = &s.certificate;
    let now = s.clock.now();
    let trailing = row()
        .gap(8.0)
        .items_center()
        .child(ui::primary_button(
            "cert-open",
            "Open file",
            Some(&icons::FOLDER),
            true,
            super::choose_file,
            t,
        ))
        .child(ui::button("cert-paste", "Paste PEM", true, super::paste, t))
        .child(favourite_button(s, tool, t));
    let mut page = col()
        .key("certificate")
        .w_full()
        .gap(14.0)
        .on_drop_files(
            |s: &mut State, paths: &[std::path::PathBuf], _tx: &mut Tx| {
                s.certificate.drop_files(paths)
            },
        )
        .on_drop_hover(|s: &mut State, over: bool, _tx: &mut Tx| s.certificate.drop_hover = over)
        .child(ui::page_header(
            "Certificate viewer",
            "Open PEM, DER and .pfx files. Private keys are never shown.",
            Some(trailing),
            t,
        ));
    if let Some(error) = &c.error {
        page = page.child(
            row()
                .key("cert-error")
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
    if let Some(note) = &c.note {
        page = page.child(
            text(note.clone())
                .key("cert-note")
                .font(ty::CAPTION)
                .color(t.w.muted)
                .wrap(),
        );
    }
    if c.is_working() {
        page = page.child(
            text("Opening…")
                .key("cert-working")
                .role("status")
                .font(ty::CAPTION)
                .color(t.w.muted),
        );
    }
    match &c.file {
        None => {
            page = page.child(
                ui::drop_area(
                    "cert-drop",
                    "Drop a certificate here",
                    "PEM, DER, CRT, CER, PFX and P12 files",
                    Vec::new(),
                    c.drop_hover,
                    t,
                )
                .min_h(360.0)
                .justify_center(),
            );
        }
        Some(file) => {
            page = page
                .child(summary_row(file, t))
                .child(chain_list(c, file, t));
            if let Some((link, details)) = c.shown() {
                page = page
                    .child(status_strip(details, now, t))
                    .child(details_card(c, link, details, main_width, t));
            }
        }
    }
    if let Some(locked) = &c.locked {
        overlays.push(password_dialog(c, &locked.name, t));
    }
    page
}

fn summary_row(file: &OpenFile, t: &Theme) -> El {
    let w = &t.w;
    row()
        .key("cert-summary")
        .role("region")
        .label("Open file")
        .w_full()
        .items_center()
        .gap(12.0)
        .px(14.0)
        .py(10.0)
        .fill(w.card)
        .border(1.0, w.card_border)
        .radius(8.0)
        .child(icon(&icons::FILE, 18.0).color(w.muted))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(file.name.clone())
                        .key("cert-file-name")
                        .font(ty::BODY_STRONG)
                        .color(w.text)
                        .truncate(),
                )
                .child(
                    text(file.summary())
                        .key("cert-file-summary")
                        .font(ty::CAPTION)
                        .color(w.muted)
                        .wrap(),
                ),
        )
        .child(ui::button(
            "cert-close",
            "Close",
            true,
            |s: &mut State| s.certificate.close(),
            t,
        ))
}

fn chain_label(file: &OpenFile, link: &Link) -> String {
    let name = &file.details[link.index].short_name;
    if link.self_signed {
        format!("{name}, self-signed")
    } else {
        name.clone()
    }
}

fn chain_list(c: &Certificate, file: &OpenFile, t: &Theme) -> El {
    let w = &t.w;
    let mut list = row()
        .key("cert-chain")
        .role("list")
        .label("Certificate chain")
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(6.0)
        .child(text("Chain").font(ty::BODY).color(w.muted).pr(4.0));
    let mut leftovers_started = false;
    for (position, link) in file.links.iter().enumerate() {
        if !link.in_chain && !leftovers_started {
            leftovers_started = true;
            list = list.child(
                text("Also in the file")
                    .font(ty::BODY)
                    .color(w.muted)
                    .pl(8.0)
                    .pr(4.0),
            );
        } else if position > 0 && link.in_chain {
            list = list.child(icon(&icons::CHEVRON_RIGHT, 12.0).color(w.faint));
        }
        let selected = position == c.selected;
        let name = file.details[link.index].short_name.clone();
        let mut pill = row()
            .key(format!("cert-chain-{position}"))
            .role("button")
            .label(chain_label(file, link))
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 0.0, w.accent)
            .h(28.0)
            .px(10.0)
            .items_center()
            .radius(14.0)
            .hover_fill(w.sel)
            .on_press(move |s: &mut State| s.certificate.select(position))
            .child(
                text(name)
                    .font(if selected { ty::BODY_STRONG } else { ty::BODY })
                    .color(w.text),
            );
        pill = if selected {
            pill.fill(w.accent_soft)
                .border(1.0, w.accent)
                .current(rune::Current::Location)
        } else {
            pill.fill(w.card).border(1.0, w.card_border)
        };
        list = list.child(pill);
    }
    list
}

fn status_strip(details: &Details, now: i64, t: &Theme) -> El {
    let w = &t.w;
    let status = details.status(now);
    let (title, message) = status.line(now);
    let (fill, border, tint, glyph) = if status.is_bad() {
        (w.bad_bg, w.bad_bg, w.bad, &icons::ERROR)
    } else {
        (w.ok_bg, w.ok_border, w.ok, &icons::CHECK_CIRCLE)
    };
    row()
        .key("cert-status")
        .role("status")
        .live_region(LiveRegion::Polite)
        .w_full()
        .min_h(40.0)
        .items_center()
        .gap(12.0)
        .px(14.0)
        .py(8.0)
        .radius(6.0)
        .fill(fill)
        .border(1.0, border)
        .child(icon(glyph, 16.0).color(tint))
        .child(text(title).font(ty::BODY_STRONG).color(if status.is_bad() {
            w.bad
        } else {
            w.text
        }))
        .child(
            text(message)
                .font(ty::BODY)
                .color(w.text)
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

/// One label and value in the details list.
fn detail(label: &str, value: El, first: bool, stacked: bool, t: &Theme) -> El {
    let w = &t.w;
    let label_el = text(label.to_owned()).font(ty::BODY).color(w.muted);
    let line = if stacked {
        col()
            .w_full()
            .gap(2.0)
            .py(8.0)
            .child(label_el)
            .child(value.w_full())
    } else {
        row()
            .w_full()
            .items_start()
            .py(8.0)
            .child(label_el.w(LABEL_WIDTH))
            .child(value.grow(1.0).w(0.0).min_w(0.0))
    };
    let line = line.role("group").label(label.to_owned());
    if first {
        line
    } else {
        line.border_sides([1.0, 0.0, 0.0, 0.0], w.card_border)
    }
}

fn plain(value: &str, t: &Theme) -> El {
    text(value.to_owned())
        .font(ty::BODY)
        .color(t.w.text)
        .wrap()
        .selectable(true)
}

fn mono(value: &str, t: &Theme) -> El {
    text(value.to_owned())
        .font(ty::MONO)
        .color(t.w.text)
        .wrap_anywhere()
        .selectable(true)
}

/// Colon-separated hexadecimal, such as a key identifier or an unknown extension's value.
fn is_hex(value: &str) -> bool {
    value.contains(':') && value.chars().all(|c| c == ':' || c.is_ascii_hexdigit())
}

fn chip(value: &str, t: &Theme) -> El {
    let w = &t.w;
    text(value.to_owned())
        .font(ty::BODY)
        .color(w.text)
        .selectable(true)
        .px(8.0)
        .radius(4.0)
        .fill(w.field)
        .border(1.0, w.field_border)
}

fn fingerprint_row(c: &Certificate, which: Fingerprint, value: &str, t: &Theme) -> El {
    let (key, label) = match which {
        Fingerprint::Sha256 => ("cert-copy-sha256", "Copy SHA-256"),
        Fingerprint::Sha1 => ("cert-copy-sha1", "Copy SHA-1"),
    };
    let copied = c.copied.is_some_and(|(f, _)| f == which);
    row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(mono(value, t).grow(1.0).w(0.0).min_w(0.0))
        .child(ui::icon_button_tinted(
            key,
            if copied { &icons::CHECK } else { &icons::COPY },
            if copied { t.w.ok } else { t.w.muted },
            if copied { "Copied" } else { label },
            super::copy(which),
            t,
        ))
}

fn details_card(c: &Certificate, link: &Link, d: &Details, main_width: f32, t: &Theme) -> El {
    let w = &t.w;
    let stacked = main_width < STACK_BELOW;
    let mut issuer = row()
        .w_full()
        .flex_wrap()
        .gap(8.0)
        .items_center()
        .child(plain(&d.issuer, t).grow(1.0).w(0.0).min_w(0.0));
    if link.self_signed {
        issuer = issuer.child(
            text("Self-signed")
                .key("cert-self-signed")
                .font(ty::CAPTION)
                .color(w.text)
                .px(8.0)
                .radius(4.0)
                .fill(w.sel),
        );
    }
    let alt_names = if d.alt_names.is_empty() {
        text("None").font(ty::BODY).color(w.muted)
    } else {
        row()
            .w_full()
            .flex_wrap()
            .gap(6.0)
            .children(d.alt_names.iter().map(|a| match a.kind {
                "DNS" => chip(&a.value, t),
                kind => chip(&format!("{kind}: {}", a.value), t),
            }))
    };
    let extensions = if c.show_all {
        let mut list = col().w_full().gap(8.0);
        for ext in &d.extensions {
            let heading = if ext.critical {
                format!("{} · critical", ext.name)
            } else {
                ext.name.clone()
            };
            list = list.child(
                col()
                    .w_full()
                    .gap(2.0)
                    .child(text(heading).font(ty::BODY_STRONG).color(w.text).wrap())
                    .child(if is_hex(&ext.value) {
                        mono(&ext.value, t)
                    } else {
                        plain(&ext.value, t)
                    }),
            );
        }
        list.child(link_button("cert-extensions-toggle", "Show fewer", t))
    } else {
        let mut r = row()
            .w_full()
            .gap(8.0)
            .items_center()
            .child(plain(&d.extension_summary, t).grow(1.0).w(0.0).min_w(0.0));
        if !d.extensions.is_empty() {
            r = r.child(link_button(
                "cert-extensions-toggle",
                &format!("Show all {}", d.extensions.len()),
                t,
            ));
        }
        r
    };
    col()
        .key("cert-details")
        .role("region")
        .label("Details")
        .w_full()
        .px(16.0)
        .py(4.0)
        .fill(w.card)
        .border(1.0, w.card_border)
        .radius(8.0)
        .child(detail("Subject", plain(&d.subject, t), true, stacked, t))
        .child(detail("Issuer", issuer, false, stacked, t))
        .child(detail("Valid", plain(&d.validity, t), false, stacked, t))
        .child(detail("Alternative names", alt_names, false, stacked, t))
        .child(detail("Public key", plain(&d.key, t), false, stacked, t))
        .child(detail(
            "Serial number",
            mono(&d.serial, t),
            false,
            stacked,
            t,
        ))
        .child(detail(
            "SHA-256",
            fingerprint_row(c, Fingerprint::Sha256, &d.sha256, t),
            false,
            stacked,
            t,
        ))
        .child(detail(
            "SHA-1",
            fingerprint_row(c, Fingerprint::Sha1, &d.sha1, t),
            false,
            stacked,
            t,
        ))
        .child(detail("Extensions", extensions, false, stacked, t))
}

/// A text button in the accent colour, for Show all.
fn link_button(key: &str, label: &str, t: &Theme) -> El {
    text(label.to_owned())
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .font(ty::BODY)
        .color(t.w.accent)
        // A 24-point target at least (WCAG 2.5.8), with the text where it was.
        .py(4.0)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 2.0, t.w.accent)
        .on_press(|s: &mut State| s.certificate.show_all = !s.certificate.show_all)
}

// The password dialog.

fn password_dialog(c: &Certificate, name: &str, t: &Theme) -> El {
    let w = &t.w;
    let shown = c.password.is_revealed();
    let field = text_input(&c.password, ty::NAV)
        .key("cert-password")
        .single_line()
        .secure()
        .label("Password")
        .color(w.text)
        .grow(1.0)
        .min_w(0.0)
        // Fills the 34-point box, so a click anywhere in it reaches the field.
        .py(6.0)
        .autofocus()
        .on_edit(|s: &mut State| &mut s.certificate.password)
        .on_submit(|s: &mut State, _tx: &mut Tx| s.certificate.unlock());
    let mut input = row()
        .h(34.0)
        .pl(10.0)
        .pr(4.0)
        .items_center()
        .gap(4.0)
        .w_full()
        .fill(w.field)
        .border(1.0, w.field_border)
        .radius(4.0)
        .child(field)
        .child(ui::button(
            "cert-password-show",
            if shown { "Hide" } else { "Show" },
            true,
            |s: &mut State| super::toggle_password_shown(s),
            t,
        ));
    input = ui::input_edge(input, c.password.focused, t);
    let mut body = col()
        .w_full()
        .gap(12.0)
        .padding(24.0)
        .child(ui::heading("Enter the password", t).font(ty::SUBTITLE))
        .child({
            let sentence = format!(
                "{name} is protected. The password is used once to open it and is never saved."
            );
            text(sentence)
                .key("cert-password-message")
                .font(ty::BODY.lh(19.0))
                .color(w.muted)
                .spans(vec![rune::Span::new(0, name.len()).bold().color(w.text)])
                .wrap()
                .w_full()
        })
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("Password").font(ty::BODY).color(w.text))
                .child(input),
        );
    if let Some(error) = &c.password_error {
        body = body.child(
            row()
                .key("cert-password-error")
                .role("alert")
                .gap(8.0)
                .items_center()
                .child(icon(&icons::ERROR, 16.0).color(w.bad))
                .child(text(error.clone()).font(ty::BODY).color(w.bad).wrap()),
        );
    }
    let footer = row()
        .w_full()
        .gap(8.0)
        .px(24.0)
        .py(16.0)
        .fill(w.layer)
        .border_sides([1.0, 0.0, 0.0, 0.0], w.pop_border)
        .child(el().grow(1.0))
        .child(
            ui::primary_button(
                "cert-password-open",
                "Open",
                None,
                !c.is_working(),
                |s: &mut State| s.certificate.unlock(),
                t,
            )
            .min_w(96.0)
            .justify_center(),
        )
        .child(
            ui::button(
                "cert-password-cancel",
                "Cancel",
                true,
                |s: &mut State| s.certificate.close_password(),
                t,
            )
            .min_w(96.0)
            .justify_center(),
        );
    let dialog = col()
        .key("cert-password-dialog")
        .role("dialog")
        .label("Enter the password")
        .modal(true, |s: &mut State| s.certificate.close_password())
        .focus_return("cert-open")
        .w(440.0)
        .fill(w.pop)
        .border(1.0, w.pop_border)
        .radius(8.0)
        .clip_rounded(8.0)
        .shadow(24.0, 48.0, rune::Color::BLACK.alpha(0.28))
        .child(body)
        .child(footer);
    col()
        .key("cert-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(w.scrim)
        .center()
        .child(dialog)
}
