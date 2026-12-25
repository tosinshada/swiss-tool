use rune_json::Value;
use zeroize::Zeroizing;

use super::*;
use crate::base64::{self, Alphabet};
use crate::pubkey::{KeyError, PublicKey};
use crate::when::DESIGN_NOW;

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/tests/fixtures/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn token(path: &str) -> Token {
    parse(&fixture(path)).unwrap()
}

fn b64(s: &str) -> String {
    base64::encode(s.as_bytes(), Alphabet::UrlSafe)
}

/// A token from JSON text, with a signature that is not checked.
fn made(header: &str, payload: &str) -> String {
    format!("{}.{}.c2ln", b64(header), b64(payload))
}

fn json(s: &str) -> Value {
    rune_json::parse(s).unwrap().root().to_value()
}

fn secret() -> String {
    fixture("tokens/hs-secret-test.txt").trim().to_owned()
}

fn with_secret(t: &Token, text: &str) -> Outcome {
    check(
        t,
        KeyInput::Secret {
            text,
            encoding: SecretEncoding::Text,
        },
    )
}

fn with_public(t: &Token, path: &str) -> Outcome {
    check(t, KeyInput::Public(&fixture(path)))
}

fn verified(o: &Outcome) -> bool {
    matches!(o, Outcome::Verified { .. })
}

// 4.1 Parsing.

#[test]
fn decodes_the_canvas_token_keeping_key_order() {
    let t = token("tokens/canvas-rs256-test.jwt");
    assert_eq!(t.header_summary(), "RS256 · JWT");
    assert_eq!(t.payload_summary(), "9 claims");
    assert_eq!(t.kid(), Some("2026-11-signing"));
    let keys: Vec<&str> = t
        .payload
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(&keys[..4], ["iss", "sub", "aud", "iat"]);
}

#[test]
fn bearer_prefix_and_line_breaks_are_ignored() {
    let one_line = fixture("tokens/hs256-test.jwt");
    let one_line = one_line.trim();
    let (a, rest) = one_line.split_at(20);
    let (b, c) = rest.split_at(30);
    let messy = format!("BEARER  {a}\r\n{b}\n\t{c}\n");
    assert_eq!(parse(&messy).unwrap(), parse(one_line).unwrap());
    assert_eq!(clean("bearer abc"), "abc");
}

#[test]
fn empty_input() {
    assert_eq!(parse("  \n"), Err(ParseError::Empty));
}

#[test]
fn wrong_number_of_parts() {
    let err = parse("a.b.c.d").unwrap_err();
    assert_eq!(err, ParseError::PartCount { found: 4 });
    assert_eq!(
        err.to_string(),
        "A token has three parts separated by dots. This input has four."
    );
    assert_eq!(
        parse("abc").unwrap_err(),
        ParseError::PartCount { found: 1 }
    );
}

#[test]
fn five_parts_is_an_encrypted_token() {
    let err = parse("a.b.c.d.e").unwrap_err();
    assert_eq!(err, ParseError::Encrypted);
    assert!(err.to_string().contains("encrypted token (JWE)"));
}

#[test]
fn bad_base64url_names_the_character_and_its_place_in_the_token() {
    let header = b64(r#"{"alg":"HS256"}"#);
    let input = format!("{header}.eyJh*IjoxfQ.c2ln");
    let err = parse(&input).unwrap_err();
    let position = header.len() + 1 + 5;
    assert_eq!(
        err,
        ParseError::BadCharacter {
            part: Part::Payload,
            ch: '*',
            position
        }
    );
    assert_eq!(
        err.to_string(),
        format!(
            "The payload is not valid Base64url: character {position} of the token, `*`, is not allowed."
        )
    );
    // Standard Base64's `+` is not Base64url either.
    assert!(matches!(
        parse(&format!("{header}.ab+c.c2ln")),
        Err(ParseError::BadCharacter { ch: '+', .. })
    ));
}

#[test]
fn a_part_of_impossible_length() {
    let header = b64(r#"{"alg":"HS256"}"#);
    assert_eq!(
        parse(&format!("{header}.abcde.c2ln")),
        Err(ParseError::BadLength {
            part: Part::Payload
        })
    );
}

#[test]
fn payload_that_is_not_a_json_object() {
    let header = b64(r#"{"alg":"HS256"}"#);
    for payload in ["not json", "[1,2]", "\"text\""] {
        let err = parse(&format!("{header}.{}.c2ln", b64(payload))).unwrap_err();
        assert_eq!(
            err,
            ParseError::NotObject {
                part: Part::Payload
            }
        );
        assert_eq!(err.to_string(), "The payload is not a JSON object.");
    }
    let err = parse(&made("nope", "{}")).unwrap_err();
    assert_eq!(err, ParseError::NotObject { part: Part::Header });
}

// 4.2 Time claims.

#[test]
fn notes_for_the_canvas_token_at_the_design_time() {
    let t = token("tokens/canvas-rs256-test.jwt");
    let note = |name| claim_note(&t.payload, name, DESIGN_NOW);
    assert_eq!(
        note("iat"),
        Some(ClaimNote {
            text: "17 Dec, 08:30 · 10 hours ago".into(),
            bad: false
        })
    );
    assert_eq!(note("nbf").unwrap().text, "17 Dec, 08:30 · 10 hours ago");
    assert_eq!(
        note("exp"),
        Some(ClaimNote {
            text: "Expired 9 hours ago".into(),
            bad: true
        })
    );
    assert_eq!(note("sub"), None);

    let v = validity(&t.payload, DESIGN_NOW);
    assert_eq!(v, Validity::Expired { at: 1_797_499_800 });
    assert_eq!(
        v.banner(DESIGN_NOW),
        Some((
            "Expired",
            "This token expired 9 hours ago, at 17 Dec 2026, 09:30:00 UTC.".to_owned()
        ))
    );
}

#[test]
fn not_valid_yet() {
    let payload = json(&format!(r#"{{"nbf":{}}}"#, DESIGN_NOW + 7200));
    let v = validity(&payload, DESIGN_NOW);
    assert_eq!(
        v,
        Validity::NotYetValid {
            at: DESIGN_NOW + 7200
        }
    );
    let (title, text) = v.banner(DESIGN_NOW).unwrap();
    assert_eq!(title, "Not valid yet");
    assert_eq!(
        text,
        "This token becomes valid in 2 hours, at 17 Dec 2026, 20:30:00 UTC."
    );
}

#[test]
fn current_token_has_no_banner() {
    let payload = json(&format!(
        r#"{{"nbf":{},"exp":{}}}"#,
        DESIGN_NOW - 60,
        DESIGN_NOW + 3 * 3600
    ));
    assert_eq!(validity(&payload, DESIGN_NOW), Validity::Current);
    assert_eq!(Validity::Current.banner(DESIGN_NOW), None);
    assert_eq!(
        claim_note(&payload, "exp", DESIGN_NOW).unwrap().text,
        "Expires in 3 hours"
    );
}

#[test]
fn fractional_seconds_are_accepted() {
    let payload = json(r#"{"iat":1797496200.75}"#);
    assert_eq!(time_claim(&payload, "iat"), Some(Ok(1_797_496_200)));
}

#[test]
fn a_date_claim_as_text_gets_a_note_and_no_banner() {
    let payload = json(r#"{"exp":"2026-12-17"}"#);
    assert_eq!(
        claim_note(&payload, "exp", DESIGN_NOW),
        Some(ClaimNote {
            text: "`exp` should be a number of seconds".into(),
            bad: false
        })
    );
    assert_eq!(validity(&payload, DESIGN_NOW), Validity::Current);
}

#[test]
fn expiry_follows_the_clock() {
    let payload = json(&format!(r#"{{"exp":{}}}"#, DESIGN_NOW + 60));
    assert_eq!(validity(&payload, DESIGN_NOW), Validity::Current);
    assert!(matches!(
        validity(&payload, DESIGN_NOW + 120),
        Validity::Expired { .. }
    ));
}

#[test]
fn absurd_dates_are_not_shown_as_dates() {
    let payload = json(r#"{"exp":99999999999999999}"#);
    assert_eq!(time_claim(&payload, "exp"), Some(Err(())));
}

// 4.3 Keys.

#[test]
fn secrets_as_text_and_base64() {
    assert_eq!(&*secret_bytes("abc", SecretEncoding::Text).unwrap(), b"abc");
    assert_eq!(
        &*secret_bytes("-_8", SecretEncoding::Base64).unwrap(),
        &[0xfb, 0xff]
    );
    assert_eq!(
        &*secret_bytes("+/8=", SecretEncoding::Base64Url).unwrap(),
        &[0xfb, 0xff]
    );
    assert!(secret_bytes("*", SecretEncoding::Base64).is_err());
}

#[test]
fn every_public_key_form_is_read() {
    for path in [
        "keys/rsa-2048-test.pub.pem",
        "keys/rsa-2048-test.pkcs1.pub.pem",
        "certs/leaf-test.cert.pem",
        "keys/rsa-2048-test.jwk.json",
    ] {
        let keys = read_public(&fixture(path)).unwrap();
        let Key::Public { key, .. } = choose(keys, Some("2026-11-signing")).unwrap() else {
            panic!("a public key from {path}");
        };
        assert_eq!(key.describe(), "RSA 2048-bit", "{path}");
    }
}

#[test]
fn a_set_is_chosen_by_kid() {
    let keys = read_public(&fixture("keys/jwks-test.json")).unwrap();
    let Key::Public { key, name } = choose(keys, Some("p384-test")).unwrap() else {
        panic!()
    };
    assert_eq!(key.describe(), "EC P-384");
    assert_eq!(name, "the public key for p384-test (EC P-384)");
}

#[test]
fn a_set_without_the_kid_lists_what_it_has() {
    let keys = read_public(&fixture("keys/jwks-test.json")).unwrap();
    assert_eq!(
        choose(keys, Some("2027-01-signing")).unwrap_err(),
        "The key set has no key with kid \"2027-01-signing\". Its keys have kid \"2026-11-signing\", \"p256-test\", \"p384-test\" and \"ed25519-test\"."
    );
    let keys = read_public(&fixture("keys/jwks-test.json")).unwrap();
    assert!(choose(keys, None).unwrap_err().contains("no kid"));
}

#[test]
fn private_jwk_members_are_ignored() {
    let keys = read_public(&fixture("rfc/rfc7515-a2.jwk.json")).unwrap();
    let Key::Public { key, .. } = choose(keys, None).unwrap() else {
        panic!()
    };
    assert_eq!(key.describe(), "RSA 2048-bit");
}

#[test]
fn unreadable_key_text() {
    assert_eq!(read_public("hello"), Err(KeyError::NotRecognised));
    assert_eq!(read_public(r#"{"a":1}"#), Err(KeyError::NotRecognised));
    let t = token("tokens/rs256-test.jwt");
    assert!(matches!(
        check(&t, KeyInput::Public("hello")),
        Outcome::NotChecked { problem: Some(_) }
    ));
}

#[test]
fn an_oct_jwk_says_to_use_secret() {
    let t = token("tokens/hs256-test.jwt");
    let outcome = with_public(&t, "rfc/rfc7515-a1.jwk.json");
    let Outcome::CantCheck(why) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(why.contains("Choose Secret"), "{why}");
}

// 4.4 Verification.

fn rfc(name: &str) -> (String, Value) {
    let token = fixture(&format!("rfc/{name}.jwt")).trim().to_owned();
    let jwk_name = if name == "rfc8037-a4" {
        "rfc8037-a2".to_owned()
    } else {
        name.to_owned()
    };
    (token, json(&fixture(&format!("rfc/{jwk_name}.jwk.json"))))
}

/// Verifies below the token parser: two RFC examples have payloads that are not JSON.
fn verify_raw(token: &str, key: &Key) -> Outcome {
    let (input, sig) = token.rsplit_once('.').unwrap();
    let header = input.split('.').next().unwrap();
    let header =
        json(std::str::from_utf8(&base64::decode(header, Alphabet::UrlSafe).unwrap()).unwrap());
    let sig = base64::decode(sig, Alphabet::UrlSafe).unwrap();
    verify(
        header.get("alg").and_then(Value::as_str).unwrap(),
        input.as_bytes(),
        &sig,
        key,
    )
}

fn public(jwk: &Value) -> Key {
    Key::Public {
        key: PublicKey::from_jwk(jwk).unwrap(),
        name: "the key".into(),
    }
}

#[test]
fn rfc_7515_hs256() {
    let (token, jwk) = rfc("rfc7515-a1");
    let k = jwk.get("k").and_then(Value::as_str).unwrap();
    let t = parse(&token).unwrap();
    let outcome = check(
        &t,
        KeyInput::Secret {
            text: k,
            encoding: SecretEncoding::Base64Url,
        },
    );
    assert!(verified(&outcome), "{outcome:?}");
}

#[test]
fn rfc_7515_rs256() {
    let (token, jwk) = rfc("rfc7515-a2");
    assert!(verified(&verify_raw(&token, &public(&jwk))));
    let t = parse(&token).unwrap();
    assert!(verified(&check(
        &t,
        KeyInput::Public(&fixture("rfc/rfc7515-a2.jwk.json"))
    )));
}

#[test]
fn rfc_7515_es256() {
    let (token, jwk) = rfc("rfc7515-a3");
    assert!(verified(&verify_raw(&token, &public(&jwk))));
}

#[test]
fn rfc_7515_es512_cant_be_checked() {
    let (token, _) = rfc("rfc7515-a4");
    let key = Key::Secret(Zeroizing::new(vec![1]));
    assert_eq!(
        verify_raw(&token, &key),
        Outcome::CantCheck("ES512 is not supported in this version.".into())
    );
}

#[test]
fn rfc_8037_eddsa() {
    let (token, jwk) = rfc("rfc8037-a4");
    assert!(verified(&verify_raw(&token, &public(&jwk))));
}

#[test]
fn every_fixture_token_verifies() {
    for alg in ["hs256", "hs384", "hs512"] {
        let t = token(&format!("tokens/{alg}-test.jwt"));
        let outcome = with_secret(&t, &secret());
        assert_eq!(
            outcome,
            Outcome::Verified {
                alg: alg.to_uppercase(),
                key: "the secret you entered".into()
            }
        );
    }
    for alg in ["rs256", "rs384", "rs512", "ps256", "ps384", "ps512"] {
        let t = token(&format!("tokens/{alg}-test.jwt"));
        for key in ["keys/rsa-2048-test.pub.pem", "keys/jwks-test.json"] {
            let outcome = with_public(&t, key);
            assert!(verified(&outcome), "{alg} with {key}: {outcome:?}");
        }
    }
    for (alg, key) in [
        ("es256", "keys/ec-p256-test.pub.pem"),
        ("es384", "keys/ec-p384-test.jwk.json"),
        ("eddsa", "keys/ed25519-test.pub.pem"),
    ] {
        let t = token(&format!("tokens/{alg}-test.jwt"));
        assert!(verified(&with_public(&t, key)), "{alg}");
        assert!(
            verified(&with_public(&t, "keys/jwks-test.json")),
            "{alg} from the set"
        );
    }
}

#[test]
fn the_canvas_token_names_its_key() {
    let t = token("tokens/canvas-rs256-test.jwt");
    let outcome = with_public(&t, "keys/jwks-test.json");
    assert_eq!(
        outcome.explanation(),
        "RS256, checked with the public key for 2026-11-signing (RSA 2048-bit)"
    );
    let outcome = with_public(&t, "certs/leaf-test.cert.pem");
    assert_eq!(
        outcome.explanation(),
        "RS256, checked with the public key (RSA 2048-bit)"
    );
}

/// The token with one character of its payload changed, the JSON still valid.
fn tampered(path: &str) -> Token {
    let text = fixture(path);
    let parts: Vec<&str> = text.trim().split('.').collect();
    let payload = base64::decode(parts[1], Alphabet::UrlSafe).unwrap();
    let payload = String::from_utf8(payload)
        .unwrap()
        .replacen("test-user", "test-usex", 1);
    assert!(payload.contains("test-usex"));
    parse(&format!("{}.{}.{}", parts[0], b64(&payload), parts[2])).unwrap()
}

#[test]
fn a_tampered_payload_does_not_match() {
    for (alg, key) in [
        ("rs256", "keys/rsa-2048-test.pub.pem"),
        ("ps256", "keys/rsa-2048-test.pub.pem"),
        ("es256", "keys/ec-p256-test.pub.pem"),
        ("eddsa", "keys/ed25519-test.pub.pem"),
    ] {
        let outcome = with_public(&tampered(&format!("tokens/{alg}-test.jwt")), key);
        assert!(
            matches!(outcome, Outcome::Mismatch { .. }),
            "{alg}: {outcome:?}"
        );
    }
    assert!(matches!(
        with_secret(&tampered("tokens/hs256-test.jwt"), &secret()),
        Outcome::Mismatch { .. }
    ));
}

#[test]
fn a_wrong_secret_does_not_match() {
    let t = token("tokens/hs256-test.jwt");
    assert!(matches!(with_secret(&t, "wrong"), Outcome::Mismatch { .. }));
}

#[test]
fn wrong_key_pairings_cant_be_checked() {
    let cases = [
        (
            "es256",
            "keys/ec-p384-test.pub.pem",
            "ES256 needs a P-256 key.",
        ),
        (
            "es384",
            "keys/ec-p256-test.pub.pem",
            "ES384 needs a P-384 key.",
        ),
        (
            "rs256",
            "keys/ec-p256-test.pub.pem",
            "RS256 needs an RSA public key.",
        ),
        (
            "eddsa",
            "keys/rsa-2048-test.pub.pem",
            "EdDSA needs an Ed25519 key.",
        ),
        (
            "hs256",
            "keys/rsa-2048-test.pub.pem",
            "HS256 needs a shared secret.",
        ),
    ];
    for (alg, key, start) in cases {
        let t = token(&format!("tokens/{alg}-test.jwt"));
        // A key without a kid, so it is used whatever the token's kid.
        let Outcome::CantCheck(why) = with_public(&t, key) else {
            panic!("{alg} with {key}")
        };
        assert!(why.starts_with(start), "{why}");
    }
    let t = token("tokens/rs256-test.jwt");
    assert!(matches!(with_secret(&t, &secret()), Outcome::CantCheck(_)));
}

#[test]
fn an_rsa_key_never_verifies_an_hs256_token() {
    // The classic confusion attack: HMAC keyed with the public key's PEM text.
    use hmac::{Hmac, KeyInit, Mac};
    let pem = fixture("keys/rsa-2048-test.pub.pem");
    let input = format!("{}.{}", b64(r#"{"alg":"HS256"}"#), b64(r#"{"sub":"x"}"#));
    let mut mac = <Hmac<sha2::Sha256> as KeyInit>::new_from_slice(pem.as_bytes()).unwrap();
    mac.update(input.as_bytes());
    let sig = base64::encode(&mac.finalize().into_bytes(), Alphabet::UrlSafe);
    let t = parse(&format!("{input}.{sig}")).unwrap();
    assert!(matches!(
        check(&t, KeyInput::Public(&pem)),
        Outcome::CantCheck(_)
    ));
}

#[test]
fn a_random_secret_in_base64url_with_base64_chosen() {
    use hmac::{Hmac, KeyInit, Mac};
    let raw: Vec<u8> = (0u8..32)
        .map(|i| i.wrapping_mul(37).wrapping_add(250))
        .collect();
    let input = format!("{}.{}", b64(r#"{"alg":"HS256"}"#), b64(r#"{"sub":"x"}"#));
    let mut mac = <Hmac<sha2::Sha256> as KeyInit>::new_from_slice(&raw).unwrap();
    mac.update(input.as_bytes());
    let sig = base64::encode(&mac.finalize().into_bytes(), Alphabet::UrlSafe);
    let t = parse(&format!("{input}.{sig}")).unwrap();
    let text = base64::encode(&raw, Alphabet::UrlSafe);
    assert!(
        text.contains(['-', '_']),
        "the test secret needs URL-safe characters"
    );
    assert!(verified(&check(
        &t,
        KeyInput::Secret {
            text: &text,
            encoding: SecretEncoding::Base64
        }
    )));
}

#[test]
fn unsigned_and_unsupported() {
    let t = parse(&made(r#"{"alg":"none"}"#, "{}")).unwrap();
    assert_eq!(with_secret(&t, ""), Outcome::NotSigned);
    let t = parse(&made(r#"{"alg":"ES512"}"#, "{}")).unwrap();
    assert_eq!(
        with_secret(&t, ""),
        Outcome::CantCheck("ES512 is not supported in this version.".into())
    );
    let t = parse(&made(r#"{"typ":"JWT"}"#, "{}")).unwrap();
    assert!(matches!(with_secret(&t, "x"), Outcome::CantCheck(_)));
}

#[test]
fn no_key_yet() {
    let t = token("tokens/rs256-test.jwt");
    assert_eq!(
        check(&t, KeyInput::Public("  ")),
        Outcome::NotChecked { problem: None }
    );
    assert_eq!(
        Algorithm::from_alg(t.alg()).unwrap().key_kind(),
        Some(KeyKind::PublicKey)
    );
}

#[test]
fn quotes_around_a_token_are_ignored() {
    let text = fixture("tokens/rs256-test.jwt");
    let plain = clean(&text);
    for quoted in [
        format!("\"{plain}\""),
        format!("'{plain}'"),
        format!(" `{plain}` \n"),
        format!("\\\"{plain}\\\""),
        format!("\"Bearer {plain}\""),
        format!("bearer \"{plain}\""),
    ] {
        assert_eq!(clean(&quoted), plain, "{quoted}");
    }
    // Only matching quotes, so the error can name what is left.
    assert!(clean(&format!("\"{plain}'")).starts_with('"'));
}

#[test]
fn a_token_without_its_signature() {
    let full = clean(&fixture("tokens/rs256-test.jwt"));
    let (cut, _) = full.rsplit_once('.').unwrap();
    let whole = parse(&full).unwrap();
    for text in [cut.to_owned(), format!("{cut}.")] {
        let t = parse(&text).unwrap();
        assert_eq!((&t.header, &t.payload), (&whole.header, &whole.payload));
        assert_eq!(t.signing_input(), cut);
        assert!(t.compact[t.parts[2].clone()].is_empty());
        let outcome = with_public(&t, "keys/rsa-2048-test.pub.pem");
        assert_eq!(outcome, Outcome::NoSignature);
        assert_eq!(outcome.title(), "No signature");
    }
    let unsigned = made(r#"{"alg":"none"}"#, "{}");
    let unsigned = unsigned
        .trim_end_matches(|c| c != '.')
        .trim_end_matches('.');
    assert_eq!(
        with_secret(&parse(unsigned).unwrap(), "x"),
        Outcome::NotSigned
    );
}
