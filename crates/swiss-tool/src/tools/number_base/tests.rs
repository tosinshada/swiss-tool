use super::*;
use crate::tests::{click, tool_page, tree, typed};

fn fields(n: &NumberBase) -> [&str; 4] {
    Base::ALL.map(|b| n.field(b))
}

#[test]
fn typing_decimal_fills_the_others() {
    let mut rt = tool_page("number-base", |_| {});
    click(&mut rt, "number-base-decimal");
    typed(&mut rt, "255");
    rt.frame(0.1);
    assert_eq!(
        fields(&rt.state.number_base),
        ["11111111", "377", "255", "FF"]
    );
    assert!(tree(&rt).contains("8 bits · 1 byte"));
}

#[test]
fn typing_hex_in_either_case_with_a_prefix() {
    let mut rt = tool_page("number-base", |_| {});
    click(&mut rt, "number-base-hexadecimal");
    typed(&mut rt, "1f");
    rt.frame(0.1);
    assert_eq!(fields(&rt.state.number_base), ["11111", "37", "31", "1f"]);
    rt.update(|s, _| s.number_base.set_text(Base::Hex, "0xDEAD_BEEF"));
    assert_eq!(rt.state.number_base.field(Base::Decimal), "3735928559");
    rt.update(|s, _| s.number_base.set_text(Base::Hex, &"f".repeat(32)));
    assert_eq!(
        rt.state.number_base.field(Base::Decimal),
        "340282366920938463463374607431768211455"
    );
}

#[test]
fn errors_clear_the_other_fields() {
    let rt = tool_page("number-base", |s| {
        s.number_base.set_text(Base::Decimal, "5");
        s.number_base.set_text(Base::Binary, "102");
    });
    assert!(tree(&rt).contains("Character 3, `2`, is not a binary digit."));
    assert_eq!(fields(&rt.state.number_base), ["102", "", "", ""]);
    let rt = tool_page("number-base", |s| {
        s.number_base.set_text(Base::Hex, &"1".repeat(40))
    });
    assert!(tree(&rt).contains("Numbers up to 128 bits are supported."));
    let rt = tool_page("number-base", |s| {
        s.number_base.set_text(Base::Decimal, "-5")
    });
    assert!(tree(&rt).contains("Only whole numbers from 0 are supported."));
}

#[test]
fn clearing_a_field_clears_all_four() {
    let mut rt = tool_page("number-base", |s| {
        s.number_base.set_text(Base::Decimal, "255")
    });
    rt.update(|s, _| s.number_base.set_text(Base::Octal, ""));
    assert_eq!(fields(&rt.state.number_base), ["", "", "", ""]);
}

#[test]
fn grouping_upper_case_and_copy() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("number-base", |s| {
        s.number_base.set_text(Base::Decimal, "3735928559")
    });
    rt.use_clipboard(&board);
    click(&mut rt, "number-base-group");
    let n = &rt.state.number_base;
    assert_eq!(n.field(Base::Hex), "DEAD BEEF");
    assert_eq!(n.field(Base::Decimal), "3 735 928 559");
    assert!(tree(&rt).contains("32 bits · 4 bytes"));
    click(&mut rt, "number-base-upper");
    assert_eq!(rt.state.number_base.field(Base::Hex), "dead beef");
    click(&mut rt, "number-base-hexadecimal-copy");
    crate::tests::wait_for(&mut rt, |s| {
        s.number_base.copied.is("number-base-hexadecimal-copy")
    });
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("dead beef")
    );
}

#[test]
fn receive_picks_the_field() {
    let mut rt = tool_page("number-base", |_| {});
    rt.update(|s, _| s.number_base.receive(crate::handoff::Handoff::text("0xff")));
    assert_eq!(rt.state.number_base.field(Base::Decimal), "255");
}
