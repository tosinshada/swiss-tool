//! The Number base page.

use rune::{El, Tx, col, row};
use swiss_core::catalog::Tool;
use swiss_core::number_base::{self as core, Base};

use super::{NumberBase, index};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::Theme;
use crate::ui::{self, LineInput};

type OnEdit = fn(&mut State) -> &mut rune::TextEdit;
type OnChange = fn(&mut State, &mut Tx);

fn handlers(base: Base) -> (OnEdit, OnChange, fn(&mut State, &mut Tx)) {
    match base {
        Base::Binary => (
            |s| &mut s.number_base.fields[0],
            |s, _| s.number_base.typed(Base::Binary),
            |s, tx| super::copy(s, tx, Base::Binary),
        ),
        Base::Octal => (
            |s| &mut s.number_base.fields[1],
            |s, _| s.number_base.typed(Base::Octal),
            |s, tx| super::copy(s, tx, Base::Octal),
        ),
        Base::Decimal => (
            |s| &mut s.number_base.fields[2],
            |s, _| s.number_base.typed(Base::Decimal),
            |s, tx| super::copy(s, tx, Base::Decimal),
        ),
        Base::Hex => (
            |s| &mut s.number_base.fields[3],
            |s, _| s.number_base.typed(Base::Hex),
            |s, tx| super::copy(s, tx, Base::Hex),
        ),
    }
}

fn placeholder(base: Base) -> &'static str {
    match base {
        Base::Binary => "0b1111 1111",
        Base::Octal => "0o377",
        Base::Decimal => "255",
        Base::Hex => "0xFF",
    }
}

pub fn page(s: &State, tool: &'static Tool, t: &Theme) -> El {
    let n = &s.number_base;
    col()
        .key("number-base")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Number base",
            "Convert whole numbers between binary, octal, decimal and hexadecimal.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(fields_card(n, t))
}

fn fields_card(n: &NumberBase, t: &Theme) -> El {
    let options = row()
        .gap(20.0)
        .items_center()
        .child(ui::switch(
            "number-base-group",
            "Group digits",
            n.group,
            |s, _| s.number_base.toggle_group(),
            t,
        ))
        .child(ui::switch(
            "number-base-upper",
            "Upper case hex",
            n.upper,
            |s, _| s.number_base.toggle_upper(),
            t,
        ));
    let mut card = ui::tool_card("number-base-card", "Number", t).child(ui::card_header(
        "Number",
        vec![options],
        t,
    ));
    // Examples only while every field is empty, so they never read as results.
    let fresh = n.fields.iter().all(|f| f.text.is_empty());
    for base in Base::ALL {
        let id = base.label().to_ascii_lowercase();
        let key = format!("number-base-{id}");
        let copy_key = format!("{key}-copy");
        let (on_edit, on_change, on_copy) = handlers(base);
        let error = n.error.as_ref().filter(|(b, _)| *b == base);
        let input = ui::line_input(
            LineInput {
                key: &key,
                label: base.label(),
                placeholder: if fresh { placeholder(base) } else { "" },
                edit: &n.fields[index(base)],
                on_edit,
                on_change,
                mono: true,
                invalid: error.is_some(),
            },
            t,
        );
        let copy = ui::copy_button_for(
            copy_key.clone(),
            base.label(),
            n.copied.is(&copy_key),
            !n.fields[index(base)].text.is_empty() && error.is_none(),
            on_copy,
            t,
        );
        let error = error.map(|(_, e)| ui::error_line(format!("{key}-error"), e, None, t));
        card = card.child(ui::linked_field(base.label(), input, copy, error, t));
    }
    let status = n.value.map(core::size).unwrap_or_default();
    card.child(ui::status("number-base-status", status, t))
}
