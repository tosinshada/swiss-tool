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
    ("jwt-empty", |s| open(s, "jwt")),
    ("jwt-expired", |s| {
        open(s, "jwt");
        s.jwt.public.replace_text(fixtures::JWKS);
        s.jwt.set_text(fixtures::CANVAS_TOKEN);
    }),
    ("jwt-verified", |s| {
        open(s, "jwt");
        s.jwt.secret.replace_text(fixtures::HS_SECRET.trim());
        s.jwt.set_text(fixtures::HS256_TOKEN);
    }),
    ("jwt-key-dialog", |s| {
        open(s, "jwt");
        s.jwt.public.replace_text(fixtures::JWKS);
        s.jwt.set_text(fixtures::CANVAS_TOKEN);
        s.jwt.dialog_open = true;
    }),
    ("jwt-error", |s| {
        open(s, "jwt");
        s.jwt.set_text("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0");
    }),
    ("cert-empty", |s| open(s, "certificate")),
    ("cert-chain", |s| {
        open(s, "certificate");
        s.certificate.open_now(
            fixtures::PFX_NAME,
            fixtures::PFX,
            Some(fixtures::PFX_PASSWORD),
        );
    }),
    ("cert-extensions", |s| {
        open(s, "certificate");
        s.certificate.open_now(
            fixtures::PFX_NAME,
            fixtures::PFX,
            Some(fixtures::PFX_PASSWORD),
        );
        s.certificate.show_all = true;
    }),
    ("cert-password", |s| {
        open(s, "certificate");
        s.certificate
            .open_now(fixtures::PFX_NAME, fixtures::PFX, None);
    }),
    ("cert-wrong-password", |s| {
        open(s, "certificate");
        s.certificate
            .open_now(fixtures::PFX_NAME, fixtures::PFX, None);
        s.certificate.password.replace_text("not-the-password");
        s.certificate.unlock_now();
    }),
    // The key scenes make fresh keys, so the key text differs on every render.
    ("keys-empty", |s| open(s, "keys")),
    ("keys-rsa", |s| {
        open(s, "keys");
        s.keys.generate_now(s.clock.now());
    }),
    ("keys-revealed", |s| {
        open(s, "keys");
        s.keys.set_kind(swiss_core::keys::KeyType::Ec);
        s.keys.generate_now(s.clock.now());
        s.keys.reveal();
    }),
    ("keys-generating", |s| {
        open(s, "keys");
        s.keys.show_generating(swiss_core::keys::KeyType::Rsa, 4096);
    }),
    ("keys-secret", |s| {
        open(s, "keys");
        s.keys.set_kind(swiss_core::keys::KeyType::Secret);
        s.keys.generate_now(s.clock.now());
    }),
    ("qr-make", |s| {
        open(s, "qr");
        s.qr.set_text(fixtures::QR_URL);
    }),
    ("qr-too-long", |s| {
        open(s, "qr");
        s.qr.level = swiss_core::qr::Level::High;
        s.qr.set_text(&"a".repeat(2000));
    }),
    ("qr-read-empty", |s| {
        open(s, "qr");
        s.qr.mode = crate::tools::qr::Mode::Read;
    }),
    ("qr-read-result", |s| {
        open(s, "qr");
        s.qr.read_now(
            "menu-qr.png",
            fixtures::qr_png("https://example.com/menu", 480),
        );
    }),
];

/// Test-only tokens and public keys from `swiss-core/tests/fixtures`, for the scenes. None of them
/// is private: the secret is the fixtures' published test secret.
pub mod fixtures {
    macro_rules! fixture {
        ($path:literal) => {
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../swiss-core/tests/fixtures/",
                $path
            ))
        };
    }
    /// The canvas's QR code content.
    pub const QR_URL: &str = "https://status.example.com/incidents/2026-12-18";

    /// A PNG of a QR code for `text`, `size` pixels square, as a saved code would be.
    pub fn qr_png(text: &str, size: usize) -> Vec<u8> {
        use swiss_core::qr;
        let code = qr::make(text, qr::Level::Medium).unwrap();
        let grey = qr::raster(&code, size, qr::Margin::Four);
        let rgba: Vec<u8> = grey.iter().flat_map(|&g| [g, g, g, 255]).collect();
        rune::image::encode_png_rgba8(size as u32, size as u32, &rgba).unwrap()
    }

    pub const CANVAS_TOKEN: &str = fixture!("tokens/canvas-rs256-test.jwt");
    pub const HS256_TOKEN: &str = fixture!("tokens/hs256-test.jwt");
    pub const HS_SECRET: &str = fixture!("tokens/hs-secret-test.txt");
    #[cfg(test)]
    pub const RS256_TOKEN: &str = fixture!("tokens/rs256-test.jwt");
    #[cfg(test)]
    pub const ES256_TOKEN: &str = fixture!("tokens/es256-test.jwt");
    pub const JWKS: &str = fixture!("keys/jwks-test.json");
    #[cfg(test)]
    pub const P384_PUBLIC: &str = fixture!("keys/ec-p384-test.pub.pem");
    /// The `.pfx` with the end certificate, its chain and its private key, under the name the
    /// design shows.
    pub const PFX: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../swiss-core/tests/fixtures/certs/current-test.pfx"
    ));
    pub const PFX_NAME: &str = "api.example.com.pfx";
    pub const PFX_PASSWORD: &str = "test-password";
    #[cfg(test)]
    pub const LEAF_WITH_KEY_PEM: &str = fixture!("certs/leaf-with-key-test.pem");
}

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
