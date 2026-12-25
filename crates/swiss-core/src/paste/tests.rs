use super::*;

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn ids(text: &str) -> Vec<&'static str> {
    suggest(&Input::Text(text))
        .items
        .iter()
        .map(|s| s.tool.id)
        .collect()
}

fn best(text: &str) -> (&'static str, String) {
    let s = suggest(&Input::Text(text));
    let first = &s.items[0];
    assert!(first.best, "{text:?} had no specific match: {:?}", s.items);
    (first.tool.id, first.reason.clone())
}

#[test]
fn a_token() {
    let token = fixture("tokens/rs256-test.jwt");
    let s = suggest(&Input::Text(&token));
    let got: Vec<_> = s
        .items
        .iter()
        .map(|i| (i.tool.id, i.reason.as_str(), i.best))
        .collect();
    assert_eq!(
        got,
        [
            (
                "jwt",
                "Three Base64url parts with a JSON header, signed with RS256",
                true
            ),
            ("base64", TOKEN_PARTS, false),
            ("hash", FALLBACK, false),
        ]
    );
    assert_eq!(s.announcement(), "3 suggestions. Best match: JWT");
}

#[test]
fn certificates_and_keys() {
    assert_eq!(
        best(&fixture("certs/leaf-test.cert.pem")),
        ("certificate", "A PEM certificate".into())
    );
    assert_eq!(best(&fixture("certs/chain-test.pem")).0, "certificate");
    for key in [
        "keys/rsa-2048-test.pub.pem",
        "keys/ec-p256-test.pub.pem",
        "keys/rsa-2048-test.jwk.json",
        "keys/jwks-test.json",
    ] {
        assert_eq!(
            best(&fixture(key)),
            ("jwt", "A public key you can verify tokens with".into()),
            "{key}"
        );
    }
    // A JWK is also JSON.
    assert_eq!(ids(&fixture("keys/rsa-2048-test.jwk.json"))[1], "json");
}

#[test]
fn private_keys_suggest_nothing() {
    for key in ["keys/rsa-2048-test.key.pem", "certs/leaf-with-key-test.pem"] {
        let s = suggest(&Input::Text(&fixture(key)));
        assert!(s.private_key, "{key}");
        assert!(s.items.is_empty());
    }
}

#[test]
fn json_and_yaml() {
    let json = r#"{"name": "swiss", "tags": ["a", "b"]}"#;
    let s = suggest(&Input::Text(json));
    let got: Vec<_> = s.items.iter().map(|i| (i.tool.id, i.best)).collect();
    assert_eq!(got, [("json", true), ("json-yaml", false), ("hash", false)]);
    assert_eq!(s.items[0].reason, "Valid JSON, 37 bytes");
    let yaml = "name: swiss\nversion: 2\ntags:\n  - a\n";
    let s = suggest(&Input::Text(yaml));
    assert_eq!(s.items[0].tool.id, "json-yaml");
    assert_eq!(s.items[0].reason, "YAML with 3 keys");
    assert_eq!(s.items[0].target, Target::YamlToJson);
}

#[test]
fn urls_and_entities() {
    assert_eq!(
        best("https://example.com/search?q=rust&page=2&sort=new"),
        ("url", "A URL with 3 query parameters".into())
    );
    assert_eq!(
        best("hello%20world%21"),
        ("url", "Percent-encoded text".into())
    );
    assert_eq!(
        best("Tom &amp; Jerry&#39;s &lt;b&gt;"),
        ("html", "Text with 4 HTML entities".into())
    );
}

#[test]
fn ids_times_numbers_hashes() {
    assert_eq!(
        best("017f22e2-79b0-7cc3-98c4-dc0c0c07398f"),
        ("uuid", "A UUID v7, made on 22 Feb 2022".into())
    );
    assert_eq!(best("01ARYZ6S41TSV4RRFFQ69G5FAV").0, "uuid");
    assert_eq!(
        best("1797532200"),
        ("timestamp", "Unix time: 17 Dec 2026, 18:30 UTC".into())
    );
    assert_eq!(
        best("1797532200000").1,
        "Unix time in milliseconds: 17 Dec 2026, 18:30 UTC"
    );
    assert_eq!(
        best("2026-12-17T18:30:00Z").1,
        "An ISO 8601 date: 17 Dec 2026, 18:30 UTC"
    );
    assert_eq!(best("0xFF"), ("number-base", "A hexadecimal number".into()));
    assert_eq!(best("0b1011").1, "A binary number");
    assert_eq!(best("1f4a"), ("number-base", "A hexadecimal number".into()));
    let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let s = suggest(&Input::Text(sha256));
    assert_eq!(s.items[0].tool.id, "hash");
    assert_eq!(s.items[0].reason, "Looks like a SHA-256 hash: compare it");
    assert_eq!(s.items[0].target, Target::HashExpected);
    // 32 hex digits without hyphens are a hash, not a UUID.
    assert_eq!(
        best("5d41402abc4b2a76b9719d911017c592").1,
        "Looks like an MD5 hash: compare it"
    );
}

#[test]
fn base64_only_when_nothing_else_matches() {
    assert_eq!(
        best("Zm9vYmFyIQ=="),
        ("base64", "Base64 that decodes to 7 bytes of text".into())
    );
    assert!(!ids("1797532200").contains(&"base64"));
    // Plain words and numbers are valid Base64, but are not suggested as it.
    assert!(!suggest(&Input::Text("password")).recognised());
    assert!(!suggest(&Input::Text("12345678")).recognised());
}

#[test]
fn images() {
    let s = suggest(&Input::Image {
        width: 640,
        height: 480,
    });
    let got: Vec<_> = s
        .items
        .iter()
        .map(|i| (i.tool.id, i.reason.as_str()))
        .collect();
    assert_eq!(got, [("qr", "An image: read a QR code from it")]);
    assert_eq!(
        summary(&Input::Image {
            width: 640,
            height: 480
        }),
        "an image, 640 × 480 pixels"
    );
}

#[test]
fn plain_text_offers_hash() {
    let s = suggest(&Input::Text("Hello, world"));
    assert!(!s.recognised());
    assert_eq!(s.items.len(), 1);
    assert_eq!(
        (
            s.items[0].tool.id,
            s.items[0].reason.as_str(),
            s.items[0].best
        ),
        ("hash", FALLBACK, false)
    );
    assert_eq!(s.announcement(), "1 suggestion.");
}

#[test]
fn near_misses() {
    // A phone number, a short hex word without digits, a URL with spaces, a sentence.
    for text in [
        "07911123456",
        "+44 7911 123456",
        "cafe",
        "https://example.com/a file",
        "password is long",
    ] {
        let s = suggest(&Input::Text(text));
        let first = s.items[0].tool.id;
        assert!(
            !s.recognised() || !["timestamp", "number-base", "url"].contains(&first),
            "{text:?}: {first}"
        );
    }
    assert!(!suggest(&Input::Text("cafe")).recognised());
    assert!(!suggest(&Input::Text("07911123456")).recognised());
}

#[test]
fn summaries() {
    assert_eq!(
        summary(&Input::Text(&"x".repeat(671))),
        "671 characters from the clipboard"
    );
    assert_eq!(
        summary(&Input::Text(&"x".repeat(1200))),
        "1,200 characters from the clipboard"
    );
    assert_eq!(summary(&Input::Text("a")), "1 character from the clipboard");
}

#[test]
fn only_the_first_megabyte_is_examined() {
    let text = "é".repeat(EXAMINED);
    let cut = examined(&text);
    assert!(cut.len() <= EXAMINED && cut.len() > EXAMINED - 4);
}

/// Run with `cargo test --release -p swiss-core -- --ignored suggest_is_fast`.
#[test]
#[ignore = "timing: run in a release build"]
fn suggest_is_fast() {
    let samples = [
        "a".repeat(EXAMINED),
        format!("[{}1]", "1,".repeat(EXAMINED / 2)),
        "key: value\n".repeat(EXAMINED / 11),
        "&amp; %20 ".repeat(EXAMINED / 10),
        "QUJD".repeat(EXAMINED / 4),
        "a,b,c\n".repeat(EXAMINED / 6),
        format!("SELECT {}1 FROM t", "a, ".repeat(EXAMINED / 3 - 10)),
        format!("<a>{}</a>", "<b/>".repeat(EXAMINED / 4 - 2)),
        format!("\"{}\"", "\\n".repeat(EXAMINED / 2 - 1)),
        format!("[{}{{}}]", "{\"a\":1},".repeat(EXAMINED / 8 - 1)),
    ];
    for text in &samples {
        let start = std::time::Instant::now();
        let _ = suggest(&Input::Text(text));
        let _ = detect_csv(&Input::Text(text));
        let took = start.elapsed();
        assert!(
            took.as_millis() < 50,
            "{} ms for {:?}…",
            took.as_millis(),
            &text[..12]
        );
    }
}

fn csv_reason(text: &str) -> Option<(String, Target)> {
    detect_csv(&Input::Text(text)).map(|m| (m.reason, m.target))
}

#[test]
fn a_token_with_no_signature() {
    let token = fixture("tokens/rs256-test.jwt");
    let (cut, _) = token.trim().rsplit_once('.').unwrap();
    for text in [cut.to_owned(), format!("{cut}."), format!("\"{cut}\"")] {
        assert_eq!(
            best(&text),
            ("jwt", "A token with no signature".into()),
            "{text}"
        );
    }
    assert!(!suggest(&Input::Text("example.com")).recognised());
}

#[test]
fn escaped_strings() {
    assert_eq!(
        best(r#""{\"a\":\"b\"}""#),
        ("escape", "An escaped string".into())
    );
    assert!(!ids(r#""plain""#).contains(&"escape"));
    assert!(!ids(r#""a\qb""#).contains(&"escape"));
}

#[test]
fn xml_text() {
    assert_eq!(best("<a>x</a>"), ("xml", "Well-formed XML, 8 bytes".into()));
    assert_eq!(ids("<a>x &amp; y</a>")[..2], ["xml", "html"]);
    for text in [
        "<p>a<br>b</p>",
        "<b>one</b> two",
        "< 5",
        "<div class=x>a</div>",
    ] {
        assert!(!ids(text).contains(&"xml"), "{text}");
    }
}

#[test]
fn sql_queries() {
    for text in [
        "SELECT id FROM users WHERE id = 1",
        "select * from [dbo].[Users]",
        "-- newest\nSELECT u.id, count(*) FROM users u",
        "/* a */ select distinct name from (select 1) x",
        "INSERT INTO t (a) VALUES (1)",
        "UPDATE t SET a = 1",
        "update u set u.a = 1 from users u",
        "DELETE FROM t WHERE a = 1",
        "delete from t;",
        "CREATE TABLE t (id int)",
        "CREATE UNIQUE INDEX i ON t (a)",
        "create table if not exists t (id int)",
        "ALTER TABLE t ADD c int",
        "DROP TABLE t",
        "WITH x AS (SELECT 1) SELECT * FROM x",
        "with recursive x(n) as (select 1) select n from x",
        "MERGE INTO t USING s ON t.id = s.id WHEN MATCHED THEN DELETE",
        "DECLARE @id int = 5",
        "EXEC dbo.GetUser @id = 5",
    ] {
        assert_eq!(best(text), ("sql", "A SQL query".into()), "{text}");
    }
    for text in [
        "exec sp_executesql N'SELECT 1'",
        "EXEC sys.sp_executesql @stmt = N'SELECT 1'",
    ] {
        assert_eq!(best(text).1, "An sp_executesql call to expand");
    }
}

#[test]
fn sentences_are_not_sql() {
    for text in [
        "Select an item from the list",
        "Select the best option from our menu",
        "Select items from the list, then save",
        "Update the settings and set a password",
        "Update your profile",
        "Insert into the slot",
        "Delete from the list",
        "Create a table for the report",
        "Create table reservations online",
        "With the new version, as (almost) always, comes work",
        "Drop the table",
        "Declare your income",
    ] {
        assert!(!ids(text).contains(&"sql"), "{text}");
    }
}

#[test]
fn csv_text() {
    assert_eq!(
        csv_reason("id,name\n1,Ann\n2,Bo"),
        Some(("CSV with 2 columns".into(), Target::CsvToJson))
    );
    assert!(csv_reason("id;name;price\n1;Ann;2,50").is_some());
    assert!(csv_reason("a\tb\n1\t2\n3\t4").is_some());
    for text in [
        "Hello, world\nGoodbye, moon",
        "Hello, world\nGoodbye, moon\nSo long, sun",
        "a,b\n1,2",
        "colors: red, blue\nsizes: s, m\ncuts: a, b",
        "1,2\n3,4\n5,6",
        "id,name\n1,Ann\n2",
        "int a;\nint b;\nint c;",
        "",
    ] {
        assert_eq!(csv_reason(text), None, "{text:?}");
    }
    let rows = format!("[{}]", [r#"{"a":1}"#; 12].join(","));
    assert_eq!(
        csv_reason(&rows),
        Some((
            "12 objects, to see as a table".into(),
            Target::JsonToCsvTable
        ))
    );
    assert_eq!(csv_reason("[{\"a\":1},2]"), None);
}
