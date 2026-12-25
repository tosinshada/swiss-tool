//! The design's own controls: buttons, cards, segmented choices and page headers.

use rune::{El, Icon, IntoPressHandler, col, el, icon, row, text};

use crate::State;
use crate::theme::{Theme, ty};

mod controls;
mod tool;
#[allow(unused_imports)]
pub use controls::*;
#[allow(unused_imports)]
pub use tool::*;

/// A 28-point button: card fill and border, or the accent fill when `primary`.
fn base_button(key: impl Into<String>, label: &str, primary: bool, t: &Theme) -> El {
    let w = &t.w;
    let b = row()
        .key(key.into())
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .items_center()
        .radius(4.0)
        .font(ty::BODY)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 1.0, w.accent)
        .label(label.to_owned());
    if primary {
        b.fill(w.accent)
            .color(w.on_accent)
            .hover_brightness(1.08)
            .press_fill(w.accent.alpha(0.85))
    } else {
        b.fill(w.card)
            .color(w.text)
            .border(1.0, w.card_border)
            .hover_fill(w.sel)
            .press_fill(w.sel)
    }
}

/// A secondary button. A disabled button keeps its place but cannot be used.
pub fn button<M>(
    key: impl Into<String>,
    label: &str,
    enabled: bool,
    on_press: impl IntoPressHandler<M>,
    t: &Theme,
) -> El {
    let label_text = text(label.to_owned()).font(ty::BODY).color(t.w.text);
    finish(
        base_button(key, label, false, t).child(label_text),
        enabled,
        on_press,
    )
}

/// A [`button`] with an icon before its label.
pub fn button_with_icon<M>(
    key: impl Into<String>,
    glyph: &'static Icon,
    label: &str,
    enabled: bool,
    on_press: impl IntoPressHandler<M>,
    t: &Theme,
) -> El {
    finish(
        base_button(key, label, false, t)
            .child(icon(glyph, 16.0).color(t.w.muted))
            .child(text(label.to_owned()).font(ty::BODY).color(t.w.text)),
        enabled,
        on_press,
    )
}

/// The page's main action, with an optional icon before the label.
pub fn primary_button<M>(
    key: impl Into<String>,
    label: &str,
    glyph: Option<&'static Icon>,
    enabled: bool,
    on_press: impl IntoPressHandler<M>,
    t: &Theme,
) -> El {
    let mut b = base_button(key, label, true, t);
    if let Some(glyph) = glyph {
        b = b.child(icon(glyph, 16.0).color(t.w.on_accent));
    }
    finish(
        b.child(text(label.to_owned()).font(ty::BODY).color(t.w.on_accent)),
        enabled,
        on_press,
    )
}

fn finish<M>(b: El, enabled: bool, on_press: impl IntoPressHandler<M>) -> El {
    if enabled {
        b.on_press(on_press)
    } else {
        b.disabled(true).opacity(0.45)
    }
}

/// A square button showing only an icon; `label` names it for screen readers and the tooltip.
pub fn icon_button<M>(
    key: impl Into<String>,
    glyph: &'static Icon,
    label: &str,
    on_press: impl IntoPressHandler<M>,
    t: &Theme,
) -> El {
    icon_button_tinted(key, glyph, t.w.muted, label, on_press, t)
}

/// [`icon_button`] with the icon drawn in `tint`.
pub fn icon_button_tinted<M>(
    key: impl Into<String>,
    glyph: &'static Icon,
    tint: rune::Color,
    label: &str,
    on_press: impl IntoPressHandler<M>,
    t: &Theme,
) -> El {
    let w = &t.w;
    el().key(key.into())
        .size(32.0, 32.0)
        .center()
        .radius(4.0)
        .color(w.muted)
        .hover_fill(w.sel)
        .press_fill(w.sel)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, w.accent)
        .label(label.to_owned())
        .help(label.to_owned())
        .on_press(on_press)
        .child(icon(glyph, 16.0).color(tint))
}

/// A card: the card fill, a hairline border and 8-point corners.
pub fn card(t: &Theme) -> El {
    col()
        .fill(t.w.card)
        .border(1.0, t.w.card_border)
        .radius(8.0)
}

/// A section heading inside a page, 14 points semibold.
pub fn heading(label: &str, t: &Theme) -> El {
    text(label.to_owned())
        .role("heading")
        .font(ty::HEADING)
        .color(t.w.text)
}

/// A short muted note: an empty state or a hint.
pub fn note(label: &str, t: &Theme) -> El {
    text(label.to_owned())
        .font(ty::BODY)
        .color(t.w.muted)
        .wrap()
}

/// The page header: the title, a one-line description, and an optional control at the end.
pub fn page_header(title: &str, description: &str, trailing: Option<El>, t: &Theme) -> El {
    let w = &t.w;
    let mut header = row()
        .key("page-header")
        .w_full()
        .items_center()
        .gap(8.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title.to_owned())
                        .key("page-title")
                        .role("heading")
                        .font(ty::TITLE)
                        .color(w.text),
                )
                .child(
                    text(description.to_owned())
                        .key("page-description")
                        .font(ty::BODY)
                        .color(w.muted)
                        .wrap(),
                ),
        );
    if let Some(trailing) = trailing {
        header = header.child(trailing);
    }
    header
}

/// A row of mutually exclusive choices (a radio group), 32 points tall, as the design draws it.
pub fn segmented(
    key: &str,
    label: &str,
    options: &[&'static str],
    selected: usize,
    on_pick: fn(&mut State, usize, &mut rune::Tx),
    t: &Theme,
) -> El {
    let options: Vec<(String, String)> = options
        .iter()
        .map(|o| (o.to_lowercase().replace(' ', "-"), (*o).to_owned()))
        .collect();
    segmented_named(key, label, &options, selected, on_pick, t)
}

/// [`segmented`] for options whose text changes, such as a filter with counts: each has the end
/// of its element key, then its text.
pub fn segmented_named(
    key: &str,
    label: &str,
    options: &[(String, String)],
    selected: usize,
    on_pick: fn(&mut State, usize, &mut rune::Tx),
    t: &Theme,
) -> El {
    let w = &t.w;
    let mut group = row()
        .key(key.to_owned())
        .role("radiogroup")
        .label(label.to_owned())
        .h(32.0)
        .gap(2.0)
        .padding(2.0)
        .radius(4.0)
        .fill(w.field)
        .border(1.0, w.field_border)
        .focus_group();
    for (i, (name, option)) in options.iter().enumerate() {
        let on = i == selected;
        let mut b = row()
            .key(format!("{key}-{name}"))
            .role("radio")
            .label(option.clone())
            .checked(on)
            .focus_selected(on)
            .h_full()
            .px(14.0)
            .items_center()
            .radius(3.0)
            .focusable(true)
            .press_on_return()
            .focus_ring(2.0, 1.0, w.accent)
            .on_press(move |s: &mut State, tx: &mut rune::Tx| on_pick(s, i, tx))
            .child(
                text(option.clone())
                    .font(if on { ty::BODY_STRONG } else { ty::BODY })
                    .color(if on { w.text } else { w.muted }),
            );
        b = if on {
            b.fill(w.card).border(1.0, w.card_border).color(w.text)
        } else {
            b.color(w.muted).hover_fill(w.sel)
        };
        group = group.child(b);
    }
    group
}
