//! The Password generator page: the options, the strength, and the list.

use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::Slider;
use swiss_core::catalog::Tool;
use swiss_core::password::{self as core, LENGTH, Options, Rating};

use super::Password;
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui::{self, LineInput};

pub fn copy_key(i: usize) -> String {
    format!("password-{i}-copy")
}

pub fn page(s: &State, tool: &'static Tool, t: &Theme) -> El {
    let p = &s.password;
    col()
        .key("password")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Password generator",
            "Make strong random passwords on this PC.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(options_card(p, t))
        .child(list_card(s, t))
}

fn number_field(
    key: &'static str,
    label: &'static str,
    edit: &rune::TextEdit,
    on_edit: fn(&mut State) -> &mut rune::TextEdit,
    on_change: fn(&mut State, &mut Tx),
    t: &Theme,
) -> El {
    ui::line_input(
        LineInput {
            key,
            label,
            placeholder: "",
            edit,
            on_edit,
            on_change,
            mono: false,
            invalid: false,
        },
        t,
    )
    .w(80.0)
    .min_w(80.0)
    .grow(0.0)
}

fn options_card(p: &Password, t: &Theme) -> El {
    let o = &p.options;
    let slider = Slider::new("password-length-slider", o.length as f32)
        .range(LENGTH.0 as f32..=LENGTH.1 as f32)
        .step(1.0)
        .label("Length")
        .hide_label()
        .fill()
        .value_text(format!("{} characters", o.length))
        .on_change(|s: &mut State, v: f32, _done: bool| s.password.set_length(v.round() as u32))
        .build(&t.k)
        .grow(1.0)
        .min_w(0.0);
    let length = ui::labelled(
        "Length",
        row()
            .w_full()
            .gap(12.0)
            .items_center()
            .child(slider)
            .child(number_field(
                "password-length",
                "Length",
                &p.length_field,
                |s| &mut s.password.length_field,
                |s, _| s.password.length_typed(),
                t,
            )),
        t,
    );
    let switches = row()
        .w_full()
        .gap(16.0)
        .flex_wrap()
        .items_center()
        .child(ui::switch(
            "password-upper",
            "Upper case",
            o.upper,
            |s, _| s.password.toggle(|o| &mut o.upper),
            t,
        ))
        .child(ui::switch(
            "password-lower",
            "Lower case",
            o.lower,
            |s, _| s.password.toggle(|o| &mut o.lower),
            t,
        ))
        .child(ui::switch(
            "password-digits",
            "Digits",
            o.digits,
            |s, _| s.password.toggle(|o| &mut o.digits),
            t,
        ))
        .child(ui::switch(
            "password-symbols",
            "Symbols",
            o.symbols,
            |s, _| s.password.toggle(|o| &mut o.symbols),
            t,
        ));
    let more = row()
        .w_full()
        .gap(24.0)
        .flex_wrap()
        .items_end()
        .child(ui::labelled(
            "Look-alikes",
            ui::switch(
                "password-avoid",
                "Avoid look-alikes (I l 1 O 0 o)",
                o.avoid_look_alikes,
                |s, _| s.password.toggle(|o| &mut o.avoid_look_alikes),
                t,
            ),
            t,
        ))
        .child(ui::labelled(
            "How many",
            number_field(
                "password-count",
                "How many",
                &p.count_field,
                |s| &mut s.password.count_field,
                |s, _| s.password.count_typed(),
                t,
            ),
            t,
        ));
    ui::tool_card("password-options", "Options", t)
        .gap(16.0)
        .child(length)
        .child(ui::labelled("Characters", switches, t))
        .child(more)
}

fn strength_line(o: &Options, t: &Theme) -> El {
    let Some(strength) = core::strength(o) else {
        return el();
    };
    let w = &t.w;
    let color = match strength.rating {
        Rating::Weak => w.bad,
        Rating::Fair => w.warn_icon,
        Rating::Strong | Rating::VeryStrong => w.ok,
    };
    row()
        .key("password-strength")
        .role("status")
        .label(format!("Strength: {strength}"))
        .gap(8.0)
        .items_center()
        .child(el().w(8.0).h(8.0).radius(4.0).fill(color))
        .child(
            text(strength.to_string())
                .font(ty::BODY_STRONG)
                .color(w.text),
        )
}

fn list_card(s: &State, t: &Theme) -> El {
    let p = &s.password;
    let any = !p.passwords.is_empty();
    let actions = vec![
        strength_line(&p.options, t),
        ui::button(
            "password-again",
            "Generate again",
            p.error.is_none(),
            |s: &mut State| s.password.generate(),
            t,
        ),
        ui::primary_button(
            "password-copy-all",
            if p.copied.is("password-copy-all") {
                "Copied"
            } else {
                "Copy all"
            },
            Some(if p.copied.is("password-copy-all") {
                &icons::CHECK
            } else {
                &icons::COPY
            }),
            any,
            super::copy_all,
            t,
        ),
    ];
    let card = ui::tool_card("password-list-card", "Passwords", t).child(ui::card_header(
        "Passwords",
        actions,
        t,
    ));
    if let Some(error) = p.error {
        return card.child(ui::hint_box("password-none", &error.to_string(), t).h(120.0));
    }
    let count = p.passwords.len();
    let rows: Vec<El> = p
        .passwords
        .iter()
        .enumerate()
        .map(|(i, pw)| {
            let key = copy_key(i);
            let mut line = row()
                .key(format!("password-{i}"))
                .w_full()
                .min_h(40.0)
                .gap(12.0)
                .items_center()
                .child(
                    text(pw.as_str().to_owned())
                        .key(format!("password-{i}-value"))
                        .font(ty::MONO)
                        .color(t.w.text)
                        .wrap_anywhere()
                        .selectable(true)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(ui::copy_button_for(
                    key.clone(),
                    &format!("password {}", i + 1),
                    p.copied.is(&key),
                    true,
                    super::copy_one(i),
                    t,
                ));
            if i + 1 < count {
                line = line.border_sides([0.0, 0.0, 1.0, 0.0], t.w.card_border);
            }
            line
        })
        .collect();
    card.child(
        ui::field_box(t)
            .key("password-list")
            .role("list")
            .label("Passwords")
            .px(12.0)
            .py(4.0)
            .children(rows),
    )
    .child(
        row()
            .key("password-note")
            .w_full()
            .gap(8.0)
            .items_center()
            .child(icon(&icons::INFO, 14.0).color(t.w.warn_icon))
            .child(
                text(super::clipboard_note(s.clear_secrets_after))
                    .font(ty::CAPTION)
                    .color(t.w.muted)
                    .wrap()
                    .grow(1.0)
                    .min_w(0.0),
            ),
    )
}
