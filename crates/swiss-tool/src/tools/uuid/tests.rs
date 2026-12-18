use super::*;
use crate::tests::{click, press, shown, tool_page, tree, typed};

#[test]
fn opens_with_one_v4() {
    let rt = tool_page("uuid", |_| {});
    let u = &rt.state.uuid;
    assert_eq!(
        (u.mode, u.kind, u.count, u.upper, u.hyphens),
        (Mode::Generate, Kind::V4, 1, false, true)
    );
    assert_eq!(u.ids.len(), 1);
    assert_eq!(&u.ids[0][14..15], "4");
    assert_eq!(shown(&rt, "uuid-0-value"), u.ids[0]);
}

#[test]
fn a_bulk_v7_batch_in_order() {
    let mut rt = tool_page("uuid", |_| {});
    click(&mut rt, "uuid-type-uuid-v7");
    click(&mut rt, "uuid-count");
    press(
        &mut rt,
        rune::Key::Text("a".into()),
        rune::Mods {
            ctrl: true,
            ..rune::Mods::default()
        },
    );
    typed(&mut rt, "1000");
    rt.frame(0.1);
    let ids = &rt.state.uuid.ids;
    assert_eq!(ids.len(), 1000);
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(&sorted, ids);
    assert!(ids.iter().all(|id| &id[14..15] == "7"));
    assert!(tree(&rt).contains("1,000 IDs"));
}

#[test]
fn hyphens_off_upper_case_and_ulid() {
    let mut rt = tool_page("uuid", |_| {});
    click(&mut rt, "uuid-hyphens");
    click(&mut rt, "uuid-upper");
    let id = rt.state.uuid.ids[0].clone();
    assert_eq!(id.len(), 32);
    assert!(
        id.chars()
            .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
    );
    click(&mut rt, "uuid-type-ulid");
    assert!(rt.find("uuid-hyphens").is_none(), "Hyphens is for UUIDs");
    let id = &rt.state.uuid.ids[0];
    assert_eq!(id.len(), 26);
    assert!(
        id.chars()
            .all(|c| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c))
    );
}

#[test]
fn generate_again_and_copy_all() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("uuid", |_| {});
    rt.use_clipboard(&board);
    let first = rt.state.uuid.ids[0].clone();
    click(&mut rt, "uuid-again");
    assert_ne!(rt.state.uuid.ids[0], first);
    click(&mut rt, "uuid-copy-all");
    crate::tests::wait_for(&mut rt, |s| s.uuid.copied.is("uuid-copy-all"));
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(rt.state.uuid.ids[0].as_str())
    );
}

fn inspected(input: &str) -> rune::Runtime<State> {
    tool_page("uuid", |s| {
        s.uuid.mode = Mode::Inspect;
        s.uuid.set_input(input);
    })
}

#[test]
fn inspect_v7_v4_ulid_and_nil() {
    let rt = inspected("017F22E2-79B0-7CC3-98C4-DC0C0C07398F");
    assert_eq!(shown(&rt, "uuid-kind-value"), "UUID");
    assert_eq!(shown(&rt, "uuid-version-value"), "7");
    assert_eq!(shown(&rt, "uuid-variant-value"), "RFC 9562");
    assert_eq!(
        shown(&rt, "uuid-canonical-value"),
        "017f22e2-79b0-7cc3-98c4-dc0c0c07398f"
    );
    assert_eq!(shown(&rt, "uuid-made-value"), "22 Feb 2022, 19:22:22 UTC");
    assert_eq!(shown(&rt, "uuid-relative-value"), "4 years ago");

    let rt = inspected("{919108F7-52D1-4320-9BAC-F847DB4148A8}");
    assert_eq!(shown(&rt, "uuid-version-value"), "4");
    assert_eq!(shown(&rt, "uuid-made-value"), "This version holds no time.");

    let rt = inspected("01ARYZ6S41TSV4RRFFQ69G5FAV");
    assert_eq!(shown(&rt, "uuid-kind-value"), "ULID");
    assert_eq!(
        shown(&rt, "uuid-made-value"),
        "30 Jul 2016, 22:36:16.385 UTC"
    );

    let rt = inspected("00000000-0000-0000-0000-000000000000");
    assert_eq!(shown(&rt, "uuid-kind-value"), "Nil UUID");
}

#[test]
fn not_an_id() {
    let rt = inspected("919108f7-52d1-4320-9bac");
    assert!(tree(&rt).contains("A UUID has 32 hex digits and this has 20."));
    assert_eq!(rt.state.uuid.input.text, "919108f7-52d1-4320-9bac");
}

#[test]
fn receive_goes_to_inspect() {
    let mut rt = tool_page("uuid", |_| {});
    rt.update(|s, _| {
        s.uuid
            .receive(crate::handoff::Handoff::text("01ARYZ6S41TSV4RRFFQ69G5FAV"))
    });
    rt.frame(0.1);
    assert_eq!(rt.state.uuid.mode, Mode::Inspect);
    assert_eq!(shown(&rt, "uuid-kind-value"), "ULID");
}
