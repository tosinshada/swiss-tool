//! Named states for `--snap --scene NAME`, used to compare the app with the design.

use std::time::{SystemTime, UNIX_EPOCH};

use swiss_core::catalog;

use crate::State;
use crate::shell::search::Search;
use crate::state::Page;
use crate::tools::base64::{Direction, Output};
use swiss_core::base64::Alphabet;

type Scene = (&'static str, fn(&mut State));

pub const SCENES: &[Scene] = &[
    ("home-empty", |_| {}),
    ("home-filled", |s| {
        filled(s);
        s.page = Page::Home;
    }),
    ("favourites", |s| {
        filled(s);
        s.page = Page::Favourites;
    }),
    ("recent", |s| {
        filled(s);
        s.page = Page::Recent;
    }),
    ("settings", |s| {
        filled(s);
        s.page = Page::Settings;
    }),
    ("search-open", |s| {
        filled(s);
        open(s, "base64");
        s.search = Some(Search::default());
    }),
    ("base64-empty", |s| open(s, "base64")),
    ("base64-encode", |s| {
        open(s, "base64");
        s.base64
            .set_text("{\n  \"region\": \"eu-west-2\",\n  \"retries\": 3\n}");
    }),
    ("base64-decode-json", |s| {
        open(s, "base64");
        s.base64.set_direction(Direction::Decode);
        s.base64
            .set_text("ewogICJyZWdpb24iOiAiZXUtd2VzdC0yIiwKICAicmV0cmllcyI6IDMKfQ==");
    }),
    ("base64-error", |s| {
        open(s, "base64");
        s.base64.set_direction(Direction::Decode);
        s.base64.set_text("-_8");
    }),
    ("base64-image", |s| {
        open(s, "base64");
        s.base64.set_direction(Direction::Decode);
        s.base64.set_text(&swiss_core::base64::encode(
            &sample_png(),
            Alphabet::Standard,
        ));
    }),
    ("base64-binary", |s| {
        open(s, "base64");
        s.base64.set_direction(Direction::Decode);
        let bytes: Vec<u8> = (0u32..300)
            .map(|i| (i.wrapping_mul(97) % 256) as u8)
            .collect();
        s.base64
            .set_text(&swiss_core::base64::encode(&bytes, Alphabet::Standard));
    }),
    ("base64-working", |s| {
        open(s, "base64");
        s.base64.set_text("A large input");
        s.base64.output = Output::Working;
    }),
    ("base64-copied", |s| {
        open(s, "base64");
        s.base64.set_text("foobar");
        s.base64.copied_until = Some(f64::MAX);
    }),
    ("base64-narrow", |s| {
        open(s, "base64");
        s.base64.set_text("foobar");
    }),
];

/// A 48 × 32 PNG with a gradient, for the image preview.
pub fn sample_png() -> Vec<u8> {
    let (w, h) = (48u32, 32u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&[(x * 5) as u8, (y * 7) as u8, 180, 255]);
        }
    }
    rune::encode_png_rgba8(w, h, &rgba).unwrap_or_default()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Opens a tool as if chosen in the sidebar.
pub fn open(s: &mut State, id: &str) {
    if let Some(tool) = catalog::find(id) {
        s.go_at(Page::Tool(tool), now());
    }
}

/// Some history: four favourites and tools opened over the last few days.
fn filled(s: &mut State) {
    let now = now();
    for (id, ago) in [
        ("timestamp", 3 * 86_400),
        ("certificate", 86_400 + 3_600),
        ("hash", 3 * 3_600),
        ("jwt", 120),
    ] {
        if let Some(tool) = catalog::find(id) {
            s.go_at(Page::Tool(tool), now - ago);
        }
    }
    for id in ["jwt", "base64", "certificate", "keys"] {
        if let Some(tool) = catalog::find(id) {
            s.toggle_favourite(tool);
        }
    }
    s.page = Page::Home;
}
