//! The UUID page.

use rune::{El, Tx, col, row, text};
use swiss_core::catalog::Tool;
use swiss_core::id::{self as core, Kind};
use swiss_core::when;

use super::{Mode, Uuid};
use crate::State;
use crate::pages::favourite_button;
use crate::theme::{Theme, icons, ty};
use crate::ui::{self, LineInput, ResultRow};

pub fn page(s: &State, tool: &'static Tool, t: &Theme) -> El {
    let u = &s.uuid;
    let mode = ui::segmented(
        "uuid-mode",
        "Mode",
        &["Generate", "Inspect"],
        u.mode as usize,
        |s, i, _| {
            s.uuid.mode = if i == 0 {
                Mode::Generate
            } else {
                Mode::Inspect
            }
        },
        t,
    );
    let mut page = col()
        .key("uuid")
        .w_full()
        .gap(14.0)
        .child(ui::page_header(
            "UUID",
            "Make UUIDs and ULIDs, or inspect one to see its version and when it was made.",
            Some(favourite_button(s, tool, t)),
            t,
        ))
        .child(row().child(mode));
    page = match u.mode {
        Mode::Generate => page.child(options_card(u, t)).child(list_card(u, t)),
        Mode::Inspect => page.child(inspect_card(s, t)),
    };
    page
}

fn copy(u: &Uuid, key: String, item: &str, value: String, t: &Theme) -> El {
    let press_key = key.clone();
    ui::copy_button_for(
        key.clone(),
        item,
        u.copied.is(&key),
        true,
        move |s: &mut State, tx: &mut Tx| super::copy_value(s, tx, &press_key, value.clone()),
        t,
    )
}

fn options_card(u: &Uuid, t: &Theme) -> El {
    let kind = ui::segmented(
        "uuid-type",
        "Type",
        &["UUID v4", "UUID v7", "ULID"],
        u.kind as usize,
        |s, i, _| {
            super::set_kind(
                s,
                match i {
                    0 => Kind::V4,
                    1 => Kind::V7,
                    _ => Kind::Ulid,
                },
            )
        },
        t,
    );
    let count = ui::line_input(
        LineInput {
            key: "uuid-count",
            label: "How many",
            placeholder: "",
            edit: &u.count_field,
            on_edit: |s| &mut s.uuid.count_field,
            on_change: |s, _| super::count_typed(s),
            mono: false,
            invalid: false,
        },
        t,
    )
    .w(80.0)
    .min_w(80.0)
    .grow(0.0);
    let mut switches = row().gap(20.0).items_center().child(ui::switch(
        "uuid-upper",
        "Upper case",
        u.upper,
        |s, _| {
            s.uuid.upper = !s.uuid.upper;
            super::regenerate(s);
        },
        t,
    ));
    if u.kind.is_uuid() {
        switches = switches.child(ui::switch(
            "uuid-hyphens",
            "Hyphens",
            u.hyphens,
            |s, _| {
                s.uuid.hyphens = !s.uuid.hyphens;
                super::regenerate(s);
            },
            t,
        ));
    }
    let controls = row()
        .w_full()
        .gap(20.0)
        .items_end()
        .flex_wrap()
        .child(ui::labelled("Type", kind, t))
        .child(ui::labelled("How many", count, t))
        .child(switches.h(40.0));
    ui::tool_card("uuid-options-card", "Options", t)
        .child(ui::card_header("Options", vec![], t))
        .child(controls)
}

fn list_card(u: &Uuid, t: &Theme) -> El {
    let has = !u.ids.is_empty();
    let heading = if u.kind == Kind::Ulid {
        "ULIDs"
    } else {
        "UUIDs"
    };
    let actions = vec![
        ui::button("uuid-again", "Generate again", true, super::regenerate, t),
        ui::button("uuid-save", "Save as file", has, super::save, t),
        ui::primary_button(
            "uuid-copy-all",
            if u.copied.is("uuid-copy-all") {
                "Copied"
            } else {
                "Copy all"
            },
            Some(if u.copied.is("uuid-copy-all") {
                &icons::CHECK
            } else {
                &icons::COPY
            }),
            has,
            super::copy_all,
            t,
        ),
    ];
    let mut card =
        ui::tool_card("uuid-list-card", heading, t).child(ui::card_header(heading, actions, t));
    if let Some(e) = &u.error {
        return card.child(ui::error_line("uuid-error", e, None, t));
    }
    let count = u.ids.len();
    let rows: Vec<El> = u
        .ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let key = format!("uuid-{i}");
            let mut line = row()
                .key(key.clone())
                .w_full()
                .min_h(40.0)
                .gap(12.0)
                .items_center()
                .child(
                    text(id.clone())
                        .key(format!("{key}-value"))
                        .font(ty::MONO)
                        .color(t.w.text)
                        .selectable(true)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(copy(
                    u,
                    format!("{key}-copy"),
                    &format!("ID {}", i + 1),
                    id.clone(),
                    t,
                ));
            if i + 1 < count {
                line = line.border_sides([0.0, 0.0, 1.0, 0.0], t.w.card_border);
            }
            line
        })
        .collect();
    card = card.child(
        ui::field_box(t)
            .key("uuid-list")
            .role("list")
            .label(heading)
            .px(12.0)
            .py(4.0)
            .children(rows),
    );
    if let Some(note) = &u.note {
        card = card.child(ui::note_line("uuid-note", note, t));
    }
    card.child(ui::status(
        "uuid-status",
        if count == 1 {
            "1 ID".into()
        } else {
            format!("{} IDs", ui::thousands(count as u64))
        },
        t,
    ))
}

fn inspect_card(s: &State, t: &Theme) -> El {
    let u = &s.uuid;
    let invalid = matches!(u.inspected, Some(Err(_)));
    let field = ui::line_input(
        LineInput {
            key: "uuid-input",
            label: "UUID or ULID",
            placeholder: "A UUID or ULID, such as 017f22e2-79b0-7cc3-98c4-dc0c0c07398f",
            edit: &u.input,
            on_edit: |s| &mut s.uuid.input,
            on_change: |s, _| s.uuid.inspect(),
            mono: true,
            invalid,
        },
        t,
    );
    let card = ui::tool_card("uuid-inspect-card", "Inspect", t)
        .child(ui::card_header("UUID or ULID", vec![], t))
        .child(field);
    let found = match &u.inspected {
        None => {
            return card.child(ui::hint_box(
                "uuid-hint",
                "Paste a UUID or ULID to inspect it",
                t,
            ));
        }
        Some(Err(e)) => return card.child(ui::error_line("uuid-error", e, None, t)),
        Some(Ok(found)) => found,
    };
    let mut rows: Vec<(&str, &str, String, bool)> = vec![
        ("kind", "Kind", found.kind.to_owned(), false),
        (
            "canonical",
            "Canonical form",
            found.canonical.clone(),
            false,
        ),
    ];
    if let Some(v) = found.version {
        rows.push(("version", "Version", v.to_string(), false));
    }
    if let Some(v) = found.variant {
        rows.push(("variant", "Variant", v.to_owned(), false));
    }
    match found.made_ms {
        Some(ms) => {
            rows.push(("made", "Made", core::made_text(ms), false));
            let secs = ms.div_euclid(1000);
            rows.push((
                "relative",
                "Relative",
                when::relative(secs, s.clock.now()),
                false,
            ));
        }
        None if found.kind == "UUID" => {
            rows.push(("made", "Made", "This version holds no time.".into(), true));
        }
        None => {}
    }
    let count = rows.len();
    let items = rows
        .into_iter()
        .enumerate()
        .map(|(i, (id, label, value, muted))| {
            let key = format!("uuid-{id}");
            let mut r = ResultRow::new(&key, label, &value);
            r.muted = muted;
            let actions = if muted {
                vec![]
            } else {
                vec![copy(u, format!("{key}-copy"), label, value.clone(), t)]
            };
            ui::result_row(r, actions, i + 1 == count, t)
        })
        .collect();
    card.child(ui::result_rows("uuid-results", "Results", items, t))
}
