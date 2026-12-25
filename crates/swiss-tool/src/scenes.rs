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
    ("home-paste-token", |s| {
        filled(s);
        s.page = Page::Home;
        s.smart_paste.show_for_scene(fixtures::CANVAS_TOKEN.trim());
    }),
    ("home-paste-none", |s| {
        filled(s);
        s.page = Page::Home;
        s.smart_paste
            .show_for_scene("Remember to water the plants on Friday.");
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
    ("jwt-no-signature", |s| {
        open(s, "jwt");
        s.jwt
            .set_text("\"eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJ0ZXN0In0\"");
    }),
    // The two key scenes make a fresh key, so the token differs on every render.
    ("jwt-create", |s| {
        create_token(s, 9);
        s.jwt
            .create
            .set_key(&test_key(swiss_core::keys::KeyType::Ec));
        s.jwt.create.kid.replace_text("2026-12-test");
        s.jwt.create.sign();
    }),
    ("jwt-create-weak", |s| {
        create_token(s, 0);
        s.jwt.create.set_key("your-256-bit-secret");
    }),
    ("jwt-create-key-error", |s| {
        create_token(s, 3);
        s.jwt
            .create
            .set_key(&test_key(swiss_core::keys::KeyType::Ec));
        s.jwt.create.dialog_open = true;
    }),
    ("jwt-error", |s| {
        open(s, "jwt");
        s.jwt.set_text("eyJhbGciOiJIUzI1NiJ9");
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
    ("url-encode", |s| {
        open(s, "url");
        s.url.set_text("name=Zoë Ahmed & co/2026?draft");
    }),
    ("url-parts", |s| {
        open(s, "url");
        s.url.set_mode(crate::tools::url::Mode::Parts);
        s.url
            .set_text("https://ana@api.example.com:8443/v1/items?id=42&tag=a%20b&tag=c#top");
    }),
    ("url-error", |s| {
        open(s, "url");
        s.url.set_mode(crate::tools::url::Mode::Decode);
        s.url.set_text("100%");
    }),
    ("html-encode", |s| {
        open(s, "html");
        s.html
            .set_text("<p class=\"note\">Fish & chips for 2 — café prices</p>");
    }),
    ("html-decode", |s| {
        open(s, "html");
        s.html.set_direction(crate::tools::html::Direction::Decode);
        s.html
            .set_text("Tom &amp; Jerry&#39;s &lt;b&gt;show&lt;/b&gt; &hellip; &copy; 2026 &nope;");
    }),
    ("hash-text", |s| {
        open(s, "hash");
        s.hash
            .set_text("The quick brown fox jumps over the lazy dog");
    }),
    ("hash-file-working", |s| {
        open(s, "hash");
        s.hash
            .show_working_for_scene("ubuntu-26.04-desktop-amd64.iso", 6_234_456_064, 0.42);
    }),
    ("hash-hmac-match", |s| {
        open(s, "hash");
        s.hash.set_text("what do ya want for nothing?");
        s.hash.key.replace_text("Jefe");
        s.hash.key_changed();
        s.hash
            .expected
            .replace_text("5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }),
    ("password-default", |s| {
        open(s, "password");
        s.password.show_for_scene(&[
            "q7#Vt2m!Rk9@xB4n&Lw8",
            "Zp3$hN6r^Ty1(Fc8]Gs5",
            "b9!Wd4X&mQ2_vK7#nR6p",
            "J5r@C8x+Lt3{Hn9=Py2s",
            "f6;Mg1#Ub8$Rz4?Ek7*w",
        ]);
    }),
    ("password-none-chosen", |s| {
        open(s, "password");
        let o = &mut s.password.options;
        (o.upper, o.lower, o.digits, o.symbols) = (false, false, false, false);
        s.password.generate();
    }),
    ("json-format", |s| {
        open(s, "json");
        s.json.set_text(
            r#"{"service":"billing","region":"eu-west-2","retries":3,"timeout":2.50,"limits":{"rps":1e3,"burst":null},"owners":["ana@example.com","raj@example.com"],"enabled":true}"#,
        );
    }),
    ("json-tree", |s| browse_order(s)),
    ("json-tree-search", |s| {
        browse_order(s);
        let b = &mut s.json.browse;
        b.query.replace_text("tags");
        b.search();
        b.current = Some(1);
        b.model.select("10");
    }),
    ("json-error", |s| {
        open(s, "json");
        s.json
            .set_text("{\n  \"service\": \"billing\",\n  \"retries\": 3,\n  \"owners\": [\"ana\", \"raj\",]\n}");
    }),
    ("escape-json", |s| {
        open(s, "escape");
        s.escape.set_options(|o| {
            o.quotes = true;
            o.compact = true;
        });
        s.escape
            .set_text("{\n  \"user\": \"Ana\",\n  \"path\": \"C:\\\\temp\"\n}");
    }),
    ("escape-error", |s| {
        open(s, "escape");
        s.escape.set_mode(crate::tools::escape::Mode::Unescape);
        s.escape.set_text("First line\\nSecond line with \\q in it");
    }),
    ("xml-format", |s| {
        open(s, "xml");
        s.xml.set_text(
            r#"<?xml version="1.0"?><order id="1042"><!-- rush --><customer>Ana &amp; Raj</customer><items><item sku="A-1" qty="2"/><item sku="B-7" qty="1"><![CDATA[fragile < 2 kg]]></item></items></order>"#,
        );
    }),
    ("xml-broken", |s| {
        open(s, "xml");
        s.xml.set_text(
            "<order><customer>Ana</customer><items><item>Lamp</item><item>Desk</items></order>",
        );
    }),
    ("csv-to-json", |s| orders(s)),
    ("csv-table", |s| {
        orders(s);
        s.csv_json.view = crate::tools::csv_json::View::Table;
        s.csv_json.table.select("1");
    }),
    ("csv-error", |s| {
        open(s, "csv-json");
        s.csv_json.set_text(
            "order,customer,note\n1042,Ana Ruiz,gift\n1043,\"Smith, Jo,fragile\n1044,Li Wei,",
        );
    }),
    ("sql-format", |s| {
        open(s, "sql");
        s.sql.set_text("select o.id, o.total, c.name as customer from orders o join customers c on c.id = o.customer_id where o.total > 100 and o.status in ('paid', 'sent') order by o.total desc -- newest report");
    }),
    ("sql-executesql", |s| {
        open(s, "sql");
        s.sql
            .set_options(|o| o.format.dialect = swiss_core::sql::Dialect::SqlServer);
        s.sql.set_text("exec sp_executesql N'SELECT * FROM Users WHERE Id = @id AND Name = @name',N'@id int,@name nvarchar(50)',@id=5,@name=N'O''Brien'");
    }),
    ("sql-error", |s| {
        open(s, "sql");
        s.sql.set_text("select id from users where name = 'Ana");
    }),
    ("yaml-to-json", |s| {
        open(s, "json-yaml");
        s.json_yaml
            .set_direction(crate::tools::json_yaml::Direction::YamlToJson);
        s.json_yaml.set_text(
            "service: billing\nregion: eu-west-2\nreplicas: 3\nlimits:\n  rps: 1e3\n  burst: ~\nowners:\n  - ana@example.com\n  - raj@example.com\nmotd: |\n  Maintenance on Sunday.\n  Expect short outages.\n",
        );
    }),
    ("json-yaml-note", |s| {
        open(s, "json-yaml");
        s.json_yaml
            .set_direction(crate::tools::json_yaml::Direction::YamlToJson);
        s.json_yaml.set_text(
            "# Settings for prod\ndefaults: &defaults\n  timeout: 30\n  retries: 3\napi:\n  limits: *defaults\n  enabled: yes\n  debug: off\n",
        );
    }),
    ("timestamp-seconds", |s| {
        open(s, "timestamp");
        s.timestamp.set_zone("America/New_York");
        s.timestamp.set_text("1797496200");
    }),
    ("timestamp-dst-note", |s| {
        open(s, "timestamp");
        s.timestamp.set_zone("America/New_York");
        s.timestamp.set_text("2026-03-08T02:30:00");
    }),
    ("number-base", |s| {
        open(s, "number-base");
        s.number_base
            .set_text(swiss_core::number_base::Base::Decimal, "3735928559");
        s.number_base.toggle_group();
    }),
    ("number-base-error", |s| {
        open(s, "number-base");
        s.number_base
            .set_text(swiss_core::number_base::Base::Binary, "1012");
    }),
    ("uuid-generate", |s| {
        open(s, "uuid");
        s.uuid.kind = swiss_core::id::Kind::V7;
        s.uuid.count = 8;
        s.uuid.count_field.replace_text("8");
        s.uuid.show_for_scene(s.clock.now_ms());
    }),
    ("uuid-inspect", |s| {
        open(s, "uuid");
        s.uuid.mode = crate::tools::uuid::Mode::Inspect;
        s.uuid.set_input("017F22E2-79B0-7CC3-98C4-DC0C0C07398F");
    }),
    ("regex-groups", |s| {
        open(s, "regex");
        s.regex.set_pattern(r"(?P<key>\w+)=(?P<value>[^&\s]*)");
        s.regex.set_text(
            "GET /search?q=rust&page=2&sort= HTTP/1.1\nHost: example.com\nreferer: /home?tab=tools",
        );
    }),
    ("compare-side-by-side", |s| {
        open(s, "compare");
        compare_sample(s);
    }),
    ("compare-inline", |s| {
        open(s, "compare");
        compare_sample(s);
        s.compare.set_layout(crate::tools::compare::Layout::Inline);
    }),
    ("regex-lookaround-error", |s| {
        open(s, "regex");
        s.regex.set_pattern(r"price(?=\s*USD)");
        s.regex.set_text("price USD 40\nprice EUR 35");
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

/// JWT's Create with claims that hold for an hour, and the algorithm at `alg`.
fn create_token(s: &mut State, alg: usize) {
    open(s, "jwt");
    s.jwt.set_mode(crate::tools::jwt::Mode::Create);
    let c = &mut s.jwt.create;
    c.set_payload(r#"{"sub": "user-1042", "name": "Ana Ruiz", "role": "admin"}"#);
    c.set_times(swiss_core::when::DESIGN_NOW);
    c.set_alg(alg);
}

/// A private key made now, as PEM.
fn test_key(kind: swiss_core::keys::KeyType) -> String {
    use swiss_core::keys::{Format, Generated, generate};
    match generate(kind, kind.default_size()) {
        Ok(Generated::Pair(key)) => key.private_text(Format::Pem).unwrap().to_string(),
        _ => String::new(),
    }
}

/// The JSON tree with an order, some of its branches open.
fn browse_order(s: &mut State) {
    open(s, "json");
    s.json
        .set_options(|o| o.mode = crate::tools::json::Mode::Tree);
    s.json.set_text(
        r#"{
  "order": 1042,
  "customer": {
    "name": "Ana Ruiz",
    "tags": ["new", "eu"]
  },
  "items": [
    { "sku": "A-1", "tags": ["fragile"] },
    { "sku": "B-7", "tags": [] }
  ],
  "content-type": "gift",
  "paid": true,
  "note": null
}"#,
    );
    s.json.browse.expand_all();
    for closed in ["10", "12"] {
        s.json.browse.model.set_expanded(closed, false);
    }
    s.json.browse.model.select("7");
}

/// CSV ↔ JSON with a file of orders, as the design draws it.
fn orders(s: &mut State) {
    open(s, "csv-json");
    s.csv_json.set_text(
        "order;customer;total;paid;postcode\n1042;Ana Ruiz;58.50;true;02134\n1043;\"Smith, Jo\";12.00;false;10115\n1044;Li Wei;249.99;true;00184\n1045;Omar Haddad;7.25;true;75001\n1046;Sara Lind;31.40;false;11122\n1047;Tom Okoro;88.00;true;\n1048;Eva Novak;19.95;true;11000",
    );
    s.csv_json.input.file = Some("orders.csv".into());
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

/// The canvas's example: an appsettings.json before and after.
fn compare_sample(s: &mut State) {
    use crate::tools::compare::Which;
    let original = "{\n  \"Logging\": {\n    \"LogLevel\": {\n      \"Default\": \"Information\",\n      \"Microsoft\": \"Warning\"\n    }\n  },\n  \"ConnectionStrings\": {\n    \"Orders\": \"Server=sql01;Db=orders\"\n  },\n  \"Retries\": 3,\n  \"Region\": \"eu-west-1\"\n}\n";
    let changed = "{\n  \"Logging\": {\n    \"LogLevel\": {\n      \"Default\": \"Debug\",\n      \"Microsoft\": \"Warning\"\n    }\n  },\n  \"ConnectionStrings\": {\n    \"Orders\": \"Server=sql02;Db=orders\"\n  },\n  \"Retries\": 5,\n  \"Region\": \"eu-west-2\",\n  \"FeatureFlags\": { \"NewCheckout\": true }\n}\n";
    s.compare.set_text(Which::Original, original);
    s.compare.original.file = Some("appsettings.json".into());
    s.compare.set_text(Which::Changed, changed);
    s.compare.toggle_whitespace();
}
