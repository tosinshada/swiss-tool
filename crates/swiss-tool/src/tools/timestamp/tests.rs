use super::*;
use crate::tests::{click, press, shown, tool_page, tree, typed};

fn nyc(s: &mut State) {
    s.timestamp.set_zone("America/New_York");
}

#[test]
fn opens_in_the_pcs_zone_with_the_hint() {
    let rt = tool_page("timestamp", |_| {});
    assert_eq!(rt.state.timestamp.zone, core::system_zone());
    assert_eq!(rt.state.timestamp.unit, Unit::Auto);
    assert!(tree(&rt).contains("Type a Unix time or an ISO 8601 date"));
}

#[test]
fn typing_seconds_shows_every_row() {
    let mut rt = tool_page("timestamp", nyc);
    click(&mut rt, "timestamp-input");
    typed(&mut rt, "1797532200");
    rt.frame(0.1);
    assert!(tree(&rt).contains("Read as Unix seconds"));
    assert_eq!(shown(&rt, "timestamp-utc-value"), "2026-12-17T18:30:00Z");
    assert_eq!(
        shown(&rt, "timestamp-zoned-value"),
        "2026-12-17T13:30:00-05:00"
    );
    assert_eq!(
        shown(&rt, "timestamp-readable-value"),
        "Thursday 17 December 2026, 13:30:00 EST"
    );
    assert_eq!(shown(&rt, "timestamp-relative-value"), "Just now");
    assert_eq!(shown(&rt, "timestamp-week-value"), "Week 51 · day 351");
}

#[test]
fn overriding_the_unit() {
    let mut rt = tool_page("timestamp", |s| s.timestamp.set_text("1797532200"));
    click(&mut rt, "timestamp-unit-milliseconds");
    assert_eq!(
        shown(&rt, "timestamp-utc-value"),
        "1970-01-21T19:18:52.200Z"
    );
}

#[test]
fn not_a_date_keeps_the_input_and_clears_the_results() {
    let rt = tool_page("timestamp", |s| s.timestamp.set_text("next tuesday"));
    assert!(tree(&rt).contains("Enter Unix time"));
    assert_eq!(rt.state.timestamp.input.text, "next tuesday");
    assert!(rt.find("timestamp-utc").is_none());
    let rt = tool_page("timestamp", |s| s.timestamp.set_text("99999999999999999"));
    assert!(tree(&rt).contains("between year 1 and year 9999"));
}

#[test]
fn choosing_tokyo_by_search() {
    let mut rt = tool_page("timestamp", |s| {
        s.timestamp.set_zone("UTC");
        s.timestamp.set_text("2026-12-17T18:30:00Z");
    });
    click(&mut rt, "timestamp-zone-trigger");
    typed(&mut rt, "tok");
    rt.frame(0.1);
    assert!(tree(&rt).contains("Asia/Tokyo"), "Tokyo is listed");
    press(&mut rt, rune::Key::Enter, rune::Mods::default());
    rt.frame(0.1);
    assert_eq!(rt.state.timestamp.zone, "Asia/Tokyo");
    assert_eq!(
        shown(&rt, "timestamp-zoned-value"),
        "2026-12-18T03:30:00+09:00"
    );
}

#[test]
fn now_fills_the_fixed_clock() {
    let mut rt = tool_page("timestamp", nyc);
    click(&mut rt, "timestamp-now");
    assert_eq!(rt.state.timestamp.input.text, "1797532200");
    assert_eq!(shown(&rt, "timestamp-relative-value"), "Just now");
}

#[test]
fn daylight_saving_notes() {
    let rt = tool_page("timestamp", |s| {
        nyc(s);
        s.timestamp.set_text("2026-11-01T01:30:00");
    });
    assert_eq!(
        shown(&rt, "timestamp-zoned-value"),
        "2026-11-01T01:30:00-04:00"
    );
    assert!(tree(&rt).contains("occurs twice in America/New_York"));
    let rt = tool_page("timestamp", |s| {
        nyc(s);
        s.timestamp.set_text("2026-03-08T02:30:00");
    });
    assert_eq!(
        shown(&rt, "timestamp-zoned-value"),
        "2026-03-08T03:30:00-04:00"
    );
    assert!(tree(&rt).contains("02:30 does not exist in America/New_York"));
}

#[test]
fn copy_a_row() {
    let board = rune::clipboard::memory();
    let mut rt = tool_page("timestamp", |s| s.timestamp.set_text("1797532200"));
    rt.use_clipboard(&board);
    click(&mut rt, "timestamp-milliseconds-copy");
    crate::tests::wait_for(&mut rt, |s| {
        s.timestamp.copied.is("timestamp-milliseconds-copy")
    });
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("1797532200000")
    );
}
