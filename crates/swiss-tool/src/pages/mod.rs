//! The pages beside the sidebar.

pub mod favourites;
pub mod home;
pub mod placeholder;
pub mod recent;
pub mod settings;

use rune::{Cx, El, LocalTime, row, text};
use swiss_core::catalog::Tool;
use swiss_core::history::relative_time;

use crate::State;
use crate::theme::{Theme, icons, ty};
use crate::ui;

/// How long ago `then` (Unix seconds) was, in the user's time zone: "2 minutes ago",
/// "Yesterday". Asks for a rebuild when the next minute starts so the text stays true.
pub fn ago(then: i64, cx: &Cx<State>) -> String {
    let now_ms = cx.unix_ms();
    cx.wake_at_unix((now_ms.div_euclid(60_000) + 1) * 60_000);
    let local = |unix_s: i64| unix_s + i64::from(LocalTime::at(unix_s.saturating_mul(1000)).offset);
    relative_time(local(then), local(now_ms.div_euclid(1000)))
}

/// The star in a tool page's header.
pub fn favourite_button(s: &State, tool: &'static Tool, t: &Theme) -> El {
    let on = s.history.is_favourite(tool);
    let (glyph, tint, label) = if on {
        (&icons::STAR_FILLED, t.w.accent, "Remove from favourites")
    } else {
        (&icons::STAR, t.w.muted, "Add to favourites")
    };
    ui::icon_button_tinted(
        "favourite",
        glyph,
        tint,
        label,
        move |s: &mut State| s.toggle_favourite(tool),
        t,
    )
}

/// A list row for a tool: name, group and a trailing note (a time, or nothing), which opens the
/// tool. `last` leaves off the dividing line.
pub fn tool_list_row(
    key: String,
    tool: &'static Tool,
    trailing: Option<String>,
    last: bool,
    t: &Theme,
) -> El {
    let w = &t.w;
    let mut r = row()
        .key(key)
        .w_full()
        .h(32.0)
        .items_center()
        .gap(8.0)
        .font(ty::BODY)
        .color(w.text)
        .radius(4.0)
        .hover_fill(w.sel)
        .press_fill(w.sel)
        .focusable(true)
        .press_on_return()
        .focus_ring(2.0, 0.0, w.accent)
        .label(tool.name)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.go(crate::state::Page::Tool(tool), tx))
        .child(
            text(tool.name)
                .font(ty::BODY)
                .color(w.text)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(tool.group.title())
                .font(ty::BODY)
                .color(w.muted)
                .truncate()
                .w(180.0),
        );
    if let Some(trailing) = trailing {
        r = r.child(
            row()
                .w(110.0)
                .justify_end()
                .child(text(trailing).font(ty::BODY).color(w.faint)),
        );
    }
    if !last {
        r = r.border_sides([0.0, 0.0, 1.0, 0.0], w.card_border);
    }
    r
}
