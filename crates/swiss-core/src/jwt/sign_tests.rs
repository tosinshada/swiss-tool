use super::*;
use crate::keys::{Format, Generated, KeyPair, KeyType, generate};

fn fixture(path: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(format!("{root}/tests/fixtures/{path}")).unwrap()
}

fn read(alg: &str, text: &str) -> Result<SigningKey, String> {
    read_signing_key(alg, text, SecretEncoding::Text)
}

fn error(alg: &str, text: &str) -> String {
    read(alg, text).unwrap_err()
}

#[test]
fn the_known_hs256_token() {
    let payload =
        claims("{ \"sub\": \"1234567890\",\n \"name\":\"John Doe\",\"iat\":1516239022}").unwrap();
    let key = read("HS256", "your-256-bit-secret").unwrap();
    assert_eq!(
        create("HS256", "JWT", "", &payload, &key).unwrap(),
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
    );
    assert_eq!(describe(&key), "19-byte secret");
    assert_eq!(
        weakness("HS256", &key).unwrap(),
        "The secret is 19 bytes. HS256 needs at least 32 to be safe."
    );
    assert!(weakness("HS256", &read("HS256", &"x".repeat(32)).unwrap()).is_none());
    assert!(weakness("HS512", &read("HS512", &"x".repeat(63)).unwrap()).is_some());
}

/// The private members of the example keys printed in RFC 7515 A.2 and RFC 8037 A.1. The fixtures
/// hold only the public ones.
const RFC7515_A2: [(&str, &str); 3] = [
    (
        "d",
        "Eq5xpGnNCivDflJsRQBXHx1hdR1k6Ulwe2JZD50LpXyWPEAeP88vLNO97IjlA7_GQ5sLKMgvfTeXZx9SE-7YwVol2NXOoAJe46sui395IW_GO-pWJ1O0BkTGoVEn2bKVRUCgu-GjBVaYLU6f3l9kJfFNS3E0QbVdxzubSu3Mkqzjkn439X0M_V51gfpRLI9JYanrC4D4qAdGcopV_0ZHHzQlBjudU2QvXt4ehNYTCBr6XCLQUShb1juUO1ZdiYoFaFQT5Tw8bGUl_x_jTj3ccPDVZFD9pIuhLhBOneufuBiB4cS98l2SR_RQyGWSeWjnczT0QU91p1DhOVRuOopznQ",
    ),
    (
        "p",
        "4BzEEOtIpmVdVEZNCqS7baC4crd0pqnRH_5IB3jw3bcxGn6QLvnEtfdUdiYrqBdss1l58BQ3KhooKeQTa9AB0Hw_Py5PJdTJNPY8cQn7ouZ2KKDcmnPGBY5t7yLc1QlQ5xHdwW1VhvKn-nXqhJTBgIPgtldC-KDV5z-y2XDwGUc",
    ),
    (
        "q",
        "uQPEfgmVtjL0Uyyx88GZFF1fOunH3-7cepKmtH4pxhtCoHqpWmT8YAmZxaewHgHAjLYsp1ZSe7zFYHj7C6ul7TjeLQeZD_YwD66t62wDmpe_HlB-TnBA-njbglfIsRLtXlnDzQkv5dTltRJ11BKBBypeeF6689rjcJIDEz9RWdc",
    ),
];
const RFC8037_A1: [(&str, &str); 1] = [("d", "nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A")];

fn with_members(jwk: &str, members: &[(&str, &str)]) -> String {
    let body = jwk.trim().trim_end_matches('}').trim_end();
    let more: String = members
        .iter()
        .map(|(k, v)| format!(",\"{k}\":\"{v}\""))
        .collect();
    format!("{body}{more}}}")
}

/// The RFC examples have headers that are not written as this app writes them, so their
/// signatures are checked over the RFC's own signing input.
#[test]
fn rfc_signatures() {
    for (alg, key, token) in [
        ("HS256", "rfc/rfc7515-a1.jwk.json", "rfc/rfc7515-a1.jwt"),
        ("RS256", "rfc/rfc7515-a2.jwk.json", "rfc/rfc7515-a2.jwt"),
        ("EdDSA", "rfc/rfc8037-a2.jwk.json", "rfc/rfc8037-a4.jwt"),
    ] {
        let jwk = fixture(key);
        let key = if alg == "HS256" {
            let value = rune_json::parse(&jwk).unwrap().root().to_value();
            let k = value.get("k").and_then(|k| k.as_str()).unwrap().to_owned();
            read_signing_key(alg, &k, SecretEncoding::Base64Url).unwrap()
        } else {
            let private: &[_] = if alg == "RS256" {
                &RFC7515_A2
            } else {
                &RFC8037_A1
            };
            read(alg, &with_members(&jwk, private)).unwrap()
        };
        let token = clean(&fixture(token));
        let (input, signature) = token.rsplit_once('.').unwrap();
        assert_eq!(
            sign::raw(alg, input.as_bytes(), &key),
            crate::base64::decode(signature, crate::base64::Alphabet::UrlSafe).unwrap(),
            "{alg}"
        );
    }
}

#[test]
fn every_algorithm_verifies() {
    let payload = claims(r#"{"sub":"é","n":1.0}"#).unwrap();
    for alg in ALGORITHMS {
        let (private, public) = match &alg[..2] {
            "HS" => (fixture("tokens/hs-secret-test.txt"), None),
            "RS" | "PS" => (
                fixture("keys/rsa-2048-test.key.pem"),
                Some(fixture("keys/rsa-2048-test.pub.pem")),
            ),
            "ES" => {
                let bits = &alg[2..];
                (
                    fixture(&format!("keys/ec-p{bits}-test.key.pem")),
                    Some(fixture(&format!("keys/ec-p{bits}-test.pub.pem"))),
                )
            }
            _ => (
                fixture("keys/ed25519-test.key.pem"),
                Some(fixture("keys/ed25519-test.pub.pem")),
            ),
        };
        let key = read(alg, &private).unwrap();
        let text = create(alg, "JWT", "", &payload, &key).unwrap();
        let token = parse(&text).unwrap();
        assert_eq!(token.alg(), Some(alg));
        let input = match &public {
            Some(pem) => KeyInput::Public(pem),
            None => KeyInput::Secret {
                text: &private,
                encoding: SecretEncoding::Text,
            },
        };
        let outcome = check(&token, input);
        assert!(
            matches!(outcome, Outcome::Verified { .. }),
            "{alg}: {outcome:?}"
        );
    }
}

#[test]
fn headers() {
    assert_eq!(
        header("RS256", "JWT", "2026-12-test"),
        r#"{"alg":"RS256","typ":"JWT","kid":"2026-12-test"}"#
    );
    assert_eq!(header("HS256", " ", ""), r#"{"alg":"HS256"}"#);
    assert_eq!(
        header("HS256", "", "a\"b"),
        r#"{"alg":"HS256","kid":"a\"b"}"#
    );
}

#[test]
fn claims_are_kept_as_written() {
    assert_eq!(
        claims("{ \"b\" : 1.50,\n \"a\" : \"x \\u00e9\" }").unwrap(),
        "{\"b\":1.50,\"a\":\"x \\u00e9\"}"
    );
    let e = claims("\n [1, 2]").unwrap_err();
    assert_eq!((e.line, e.column), (2, 2));
    assert_eq!(e.message, "the claims must be a JSON object.");
    let e = claims("{\"a\": {\"b\": 1,\n  \"b\": 2}}").unwrap_err();
    assert_eq!((e.line, e.column), (2, 3));
    assert_eq!(e.message, "the claim `b` is given twice.");
    assert!(claims("{\"a\": 1,}").is_err());
}

#[test]
fn times() {
    let set = |text: &str| claims(&set_times(text, 1_797_532_200, 3600).unwrap()).unwrap();
    assert_eq!(
        set(r#"{"sub": "test"}"#),
        r#"{"sub":"test","iat":1797532200,"exp":1797535800}"#
    );
    // Replaced where they are; the rest as written.
    assert_eq!(
        set(r#"{"exp": 1, "n": 1.50, "iat": "x", "s": "\u0041"}"#),
        r#"{"exp":1797535800,"n":1.50,"iat":1797532200,"s":"\u0041"}"#
    );
    assert_eq!(set("  "), r#"{"iat":1797532200,"exp":1797535800}"#);
    assert!(set_times("[]", 0, 0).is_err());
}

#[test]
fn private_key_fixtures() {
    for (alg, file, name) in [
        ("RS256", "rsa-2048-test.key.pem", "RSA 2048-bit private key"),
        (
            "PS256",
            "rsa-2048-test.jwk.json",
            "RSA 2048-bit private key",
        ),
        ("ES256", "ec-p256-test.key.pem", "P-256 private key"),
        ("ES384", "ec-p384-test.key.pem", "P-384 private key"),
        ("EdDSA", "ed25519-test.key.pem", "Ed25519 private key"),
    ] {
        let text = fixture(&format!("keys/{file}"));
        match read(alg, &text) {
            Ok(key) => assert_eq!(describe(&key), name),
            // The JWK fixtures hold public keys only.
            Err(e) => assert!(
                file.ends_with(".json") && e.contains("public key"),
                "{file}: {e}"
            ),
        }
    }
}

#[test]
fn keys_from_the_generator_in_each_format() {
    for (alg, kind, bits) in [
        ("RS256", KeyType::Rsa, 2048),
        ("ES256", KeyType::Ec, 256),
        ("ES384", KeyType::Ec, 384),
        ("EdDSA", KeyType::Ed25519, 255),
    ] {
        let Generated::Pair(pair) = generate(kind, bits).unwrap() else {
            panic!("a pair")
        };
        let public = pair.public_text(Format::Pem).unwrap();
        for format in [Format::Pem, Format::OpenSsh, Format::Jwk] {
            let key = read(alg, &pair.private_text(format).unwrap()).unwrap();
            let token = parse(&create(alg, "JWT", "", "{}", &key).unwrap()).unwrap();
            let outcome = check(&token, KeyInput::Public(&public));
            assert!(
                matches!(outcome, Outcome::Verified { .. }),
                "{alg} {format:?}"
            );
        }
        for format in [Format::Pem, Format::Jwk] {
            assert!(
                error(alg, &pair.public_text(format).unwrap())
                    .contains("Signing needs the private key")
            );
        }
        let (Some(pkcs1_or_sec1), label) = (match &pair {
            KeyPair::Rsa(k) => {
                use rsa::pkcs1::EncodeRsaPrivateKey;
                (
                    Some(k.to_pkcs1_der().unwrap().as_bytes().to_vec()),
                    "RSA PRIVATE KEY",
                )
            }
            KeyPair::P256(k) => (Some(k.to_sec1_der().unwrap().to_vec()), "EC PRIVATE KEY"),
            KeyPair::P384(k) => (Some(k.to_sec1_der().unwrap().to_vec()), "EC PRIVATE KEY"),
            KeyPair::Ed25519(_) => (None, ""),
        }) else {
            continue;
        };
        let pem = crate::pem::encode(label, &pkcs1_or_sec1);
        assert!(read(alg, &pem).is_ok(), "{alg} {label}");
    }
}

#[test]
fn keys_that_cannot_sign() {
    let p384 = fixture("keys/ec-p384-test.key.pem");
    assert_eq!(
        error("ES256", &p384),
        "ES256 needs a P-256 key. This is a P-384 private key."
    );
    assert_eq!(
        error("RS256", &p384),
        "RS256 needs an RSA private key. This is a P-384 private key."
    );
    assert!(error("RS256", &fixture("keys/rsa-2048-test.pub.pem")).contains("public key"));
    assert!(error("RS256", &fixture("certs/leaf-test.cert.pem")).contains("public key"));
    let locked = "-----BEGIN ENCRYPTED PRIVATE KEY-----\nAAAA\n-----END ENCRYPTED PRIVATE KEY-----";
    assert!(error("RS256", locked).contains("Decrypt the key first"));
    let old = "-----BEGIN RSA PRIVATE KEY-----\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,00\n\nAAAA\n-----END RSA PRIVATE KEY-----";
    assert!(error("RS256", old).contains("Decrypt the key first"));
    assert!(error("RS256", "hello").contains("not a private key"));
    assert!(error("RS256", r#"{"kty":"oct","k":"AA"}"#).contains("shared secret"));
    let broken = fixture("keys/ec-p256-test.key.pem").replace("-----END", "x-----END");
    assert!(read("ES256", &broken).is_err());
    assert!(read_signing_key("HS256", "%%", SecretEncoding::Base64).is_err());
    assert!(read("none", "x").is_err());
}

#[test]
fn a_jwk_with_another_keys_public_half() {
    let jwk = || match generate(KeyType::Ec, 256).unwrap() {
        Generated::Pair(p) => p.private_text(Format::Jwk).unwrap().to_string(),
        Generated::Secret(_) => String::new(),
    };
    let (a, b) = (jwk(), jwk());
    let d = |s: &str| s.split("\"d\": \"").nth(1).unwrap()[..43].to_owned();
    let mixed = a.replace(&d(&a), &d(&b));
    assert!(error("ES256", &mixed).contains("do not belong together"));
}
