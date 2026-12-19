//! The Date and timestamp page.

use std::sync::OnceLock;

use rune::{El, Tx, col, row};
use rune_kit::{Combobox, ComboboxOption};
use swiss_core::catalog::Tool;
use swiss_core::timestamp::{self as core, Unit};

use super::{Outcome, Timestamp};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::Theme;
use crate::ui::{self, LineInput, ResultRow};

fn zone_options() -> &'static [ComboboxOption] {
    static ZONES: OnceLock<Vec<ComboboxOption>> = OnceLock::new();
    ZONES.get_or_init(|| {
        core::zones()
            .into_iter()
            .map(|z| ComboboxOption::new(z.clone(), z))
            .collect()
    })
}

pub fn page(s: &State, tool: &'static Tool, t: &Theme, overlays: &mut Vec<El>) -> El {
    let ts = &s.timestamp;
    col()
        .key("timestamp")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "Date and timestamp",
            "Convert between Unix time, ISO 8601 and readable dates in any time zone.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(input_card(ts, t, overlays))
        .child(results_card(s, t))
}

fn input_card(ts: &Timestamp, t: &Theme, overlays: &mut Vec<El>) -> El {
    let field = ui::line_input(
        LineInput {
            key: "timestamp-input",
            label: "Date or time",
            placeholder: "Unix time or ISO 8601, such as 1797532200 or 2026-12-17T18:30:00Z",
            edit: &ts.input,
            on_edit: |s| &mut s.timestamp.input,
            on_change: |s, _| s.timestamp.recompute(),
            mono: true,
            invalid: matches!(ts.outcome, Outcome::Error(_)),
        },
        t,
    );
    let entry = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(field)
        .child(ui::button(
            "timestamp-paste",
            "Paste",
            true,
            super::paste,
            t,
        ))
        .child(ui::button("timestamp-now", "Now", true, super::now, t));
    let unit = ui::segmented(
        "timestamp-unit",
        "Unit",
        &["Auto", "Seconds", "Milliseconds"],
        ts.unit as usize,
        |s, i, _| {
            s.timestamp.set_unit(match i {
                0 => Unit::Auto,
                1 => Unit::Seconds,
                _ => Unit::Milliseconds,
            })
        },
        t,
    );
    let zone = Combobox::new(
        "timestamp-zone",
        &ts.zone_picker,
        zone_options(),
        |s: &mut State| &mut s.timestamp.zone_picker,
    )
    .label("Time zone")
    .current(Some(&ts.zone))
    .search_placeholder("Search time zones")
    .empty_message("No time zone matches")
    .width(280.0)
    .on_choose(|s: &mut State, id: &str, _: &mut Tx| s.timestamp.set_zone(id))
    .build(&t.k, overlays);
    let choices = row()
        .w_full()
        .gap(16.0)
        .items_start()
        .flex_wrap()
        .child(ui::labelled("Unit", unit, t))
        .child(ui::labelled("Time zone", zone, t));
    let mut card = ui::tool_card("timestamp-input-card", "Input", t)
        .child(ui::card_header("Date or time", vec![], t))
        .child(entry);
    match &ts.outcome {
        Outcome::Error(e) => card = card.child(ui::error_line("timestamp-error", e, None, t)),
        Outcome::Read(r) => {
            card = card.child(ui::status("timestamp-status", r.how.clone(), t));
            if let Some(note) = &r.note {
                card = card.child(ui::info_line("timestamp-dst", note, t));
            }
        }
        Outcome::Empty => {}
    }
    if let Some(note) = &ts.note {
        card = card.child(ui::note_line("timestamp-note", note, t));
    }
    card.child(choices)
}

fn results_card(s: &State, t: &Theme) -> El {
    let ts = &s.timestamp;
    let card = ui::tool_card("timestamp-results-card", "Results", t).child(ui::card_header(
        "Results",
        vec![],
        t,
    ));
    let Outcome::Read(read) = &ts.outcome else {
        return card.child(ui::hint_box(
            "timestamp-hint",
            "Type a Unix time or an ISO 8601 date, or choose Now",
            t,
        ));
    };
    let r = core::rows(read.at, &ts.zone, s.clock.now());
    let zoned_label = format!("In {}", ts.zone);
    let rows: [(&str, &str, &str); 7] = [
        ("seconds", "Unix seconds", &r.seconds),
        ("milliseconds", "Unix milliseconds", &r.milliseconds),
        ("utc", "UTC", &r.utc),
        ("zoned", &zoned_label, &r.zoned),
        ("readable", "Readable", &r.readable),
        ("relative", "Relative", &r.relative),
        ("week", "Week and day", &r.week),
    ];
    let count = rows.len();
    let items = rows
        .into_iter()
        .enumerate()
        .map(|(i, (id, label, value))| {
            let key = format!("timestamp-{id}");
            let copy_key = format!("{key}-copy");
            let press_key = copy_key.clone();
            let value_owned = value.to_owned();
            let copy = ui::copy_button_for(
                copy_key.clone(),
                label,
                ts.copied.is(&copy_key),
                true,
                move |s: &mut State, tx: &mut Tx| {
                    super::copy_value(s, tx, &press_key, value_owned.clone())
                },
                t,
            );
            ui::result_row(
                ResultRow::new(&key, label, value),
                vec![copy],
                i + 1 == count,
                t,
            )
        })
        .collect();
    card.child(ui::result_rows("timestamp-rows", "Results", items, t))
}
