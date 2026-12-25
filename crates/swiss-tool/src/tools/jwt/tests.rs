use std::time::{Duration, Instant};

use rune::{Key, Mods, Runtime};
use swiss_core::jwt::{KeyKind, Outcome, ParseError};
use swiss_core::when::DESIGN_NOW;

use super::*;
use crate::clock::Clock;
use crate::scenes::fixtures;
use crate::state::Page;
use crate::tests::{click, focused, press, runtime_with, tab_to, typed};

fn page_with(prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(
        Page::Tool(swiss_core::catalog::find("jwt").unwrap()),
        DESIGN_NOW,
    );
    prepare(&mut state);
    runtime_with(state, crate::WINDOW, false)
}

fn page() -> Runtime<State> {
    page_with(|_| {})
}

fn scene(name: &str) -> Runtime<State> {
    let (_, apply) = crate::scenes::SCENES
        .iter()
        .find(|(n, _)| *n == name)
        .unwrap_or_else(|| panic!("scene {name}"));
    let mut state = State::default();
    apply(&mut state);
    runtime_with(state, crate::WINDOW, false)
}

fn tree(rt: &Runtime<State>) -> String {
    rt.accessibility_json().to_string()
}

fn type_into(rt: &mut Runtime<State>, key: &str, text: &str) {
    click(rt, key);
    typed(rt, text);
    rt.frame(0.1);
}

fn wait_for(rt: &mut Runtime<State>, done: impl Fn(&State) -> bool) {
    let start = Instant::now();
    while !done(&rt.state) {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.016);
    }
}

fn verified(s: &State) -> bool {
    matches!(s.jwt.outcome, Outcome::Verified { .. })
}

/// Presses Tab until `reached` holds.
fn tab_until(rt: &mut Runtime<State>, reached: impl Fn(&State) -> bool) {
    for _ in 0..60 {
        if reached(&rt.state) {
            return;
        }
        press(rt, Key::Tab, Mods::default());
    }
    panic!("Tab never got there (stuck on {:?})", focused(rt));
}

// 4.5 The page.

#[test]
fn the_empty_page_hints_and_keeps_the_key_controls() {
    let rt = scene("jwt-empty");
    let tree = tree(&rt);
    assert!(tree.contains("Paste a token to decode it"));
    assert!(rt.find("jwt-banner").is_none() && rt.find("jwt-error").is_none());
    assert!(rt.find("jwt-key").is_some() && rt.find("jwt-key-kind").is_some());
}

#[test]
fn every_control_is_labelled() {
    let mut rt = scene("jwt-expired");
    let labels = [
        "Paste",
        "Clear",
        "Add to favourites",
        "Token",
        "Copy token",
        "Copy header",
        "Copy payload",
        "Key type",
        "Secret",
        "Public key",
        "Change key",
        "Encoded token",
        "Header",
        "Payload",
        "Signature",
    ];
    let tree_text = tree(&rt);
    for label in labels {
        assert!(tree_text.contains(&format!("\"{label}\"")), "{label}");
    }
    click(&mut rt, "jwt-key");
    let tree_text = tree(&rt);
    for label in ["Verification key", "Public key", "Close", "Done"] {
        assert!(
            tree_text.contains(&format!("\"{label}\"")),
            "{label} in the dialog"
        );
    }
    click(&mut rt, "jwt-dialog-kind-secret");
    let tree_text = tree(&rt);
    for label in [
        "Secret",
        "Show",
        "Secret encoding",
        "Text",
        "Base64",
        "Base64url",
    ] {
        assert!(
            tree_text.contains(&format!("\"{label}\"")),
            "{label} for a secret"
        );
    }
}

#[test]
fn the_expired_scene_shows_the_design_time_wording() {
    let rt = scene("jwt-expired");
    let tree = tree(&rt);
    assert!(tree.contains("This token expired 9 hours ago, at 17 Dec 2026, 09:30:00 UTC."));
    assert!(tree.contains("17 Dec, 08:30 · 10 hours ago"));
    assert!(tree.contains("Expired 9 hours ago"));
    assert!(tree.contains("RS256 · JWT") && tree.contains("9 claims"));
    assert!(tree.contains("RS256, checked with the public key for 2026-11-signing (RSA 2048-bit)"));
}

#[test]
fn the_other_scenes_render() {
    assert!(verified(&scene("jwt-verified").state));
    assert!(scene("jwt-key-dialog").find("jwt-dialog").is_some());
    assert!(scene("jwt-error").find("jwt-error").is_some());
}

// 4.6 Decoding.

#[test]
fn typing_decodes_as_you_go() {
    let mut rt = page();
    type_into(&mut rt, "jwt-input", fixtures::HS256_TOKEN.trim());
    assert!(rt.state.jwt.decoded.is_ok());
    assert!(rt.find("jwt-payload-card").is_some());
    assert_eq!(rt.state.jwt.key_kind, KeyKind::Secret, "follows the alg");
    assert!(tree(&rt).contains("Not checked"));
}

#[test]
fn paste_reads_the_clipboard_and_clear_empties_the_page() {
    let board = rune::clipboard::memory();
    let mut rt = page();
    rt.use_clipboard(&board);
    click(&mut rt, "jwt-paste");
    wait_for(&mut rt, |s| s.jwt.note.is_some());

    board.set_text(&format!("Bearer {}", fixtures::RS256_TOKEN));
    click(&mut rt, "jwt-paste");
    wait_for(&mut rt, |s| s.jwt.decoded.is_ok());
    assert!(rt.state.jwt.note.is_none());
    assert_eq!(rt.state.jwt.key_kind, KeyKind::PublicKey);

    click(&mut rt, "jwt-clear");
    assert!(rt.state.jwt.input.text.is_empty());
    assert_eq!(rt.state.jwt.decoded, Err(ParseError::Empty));
    assert!(rt.find("jwt-payload-card").is_none() && rt.find("jwt-banner").is_none());
    assert!(tree(&rt).contains("Paste a token to decode it"));
}

#[test]
fn copy_gives_the_token_as_entered_and_the_payload_indented() {
    let board = rune::clipboard::memory();
    let mut rt = page_with(|s| s.jwt.set_text(&format!("Bearer {}", fixtures::HS256_TOKEN)));
    rt.use_clipboard(&board);
    click(&mut rt, "jwt-copy-token");
    wait_for(&mut rt, |s| s.jwt.copied.is_some());
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(format!("Bearer {}", fixtures::HS256_TOKEN).as_str())
    );
    assert!(tree(&rt).contains("\"Copied\""));
    rt.frame(2.5);
    assert!(
        rt.state.jwt.copied.is_none(),
        "Copied lasts about two seconds"
    );

    click(&mut rt, "jwt-payload-copy");
    wait_for(&mut rt, |s| {
        s.jwt.copied.is_some_and(|(c, _)| c == Copied::Payload)
    });
    let text = board.text().unwrap().to_string();
    assert!(text.starts_with("{\n  \"iss\": "), "{text}");
}

#[test]
fn a_one_part_input_explains_itself_and_clears_when_fixed() {
    let mut rt = page();
    let one = "eyJhbGciOiJIUzI1NiJ9";
    type_into(&mut rt, "jwt-input", one);
    assert_eq!(rt.state.jwt.input.text, one, "the input is kept");
    assert!(
        tree(&rt).contains("A token has three parts separated by dots. This input has one part.")
    );
    assert!(rt.find("jwt-payload-card").is_none());

    typed(&mut rt, ".eyJzdWIiOiJ4In0");
    rt.frame(0.1);
    // Two parts are a token whose signature is missing: nothing to check, so no key entry.
    assert_eq!(rt.state.jwt.outcome.title(), "No signature");
    assert!(tree(&rt).contains("can be read but not trusted"));
    assert!(rt.find("jwt-key").is_none());
    typed(&mut rt, ".c2ln");
    rt.frame(0.1);
    assert!(rt.find("jwt-error").is_none());
    assert!(rt.find("jwt-payload-card").is_some());
}

// 4.7 The signature and the key dialog.

#[test]
fn a_secret_entered_in_the_dialog_verifies_hs256_and_stays_hidden() {
    let mut rt = page_with(|s| s.jwt.set_text(fixtures::HS256_TOKEN));
    assert!(tree(&rt).contains("Add key"));
    click(&mut rt, "jwt-key");
    assert!(rt.state.jwt.dialog_open);
    type_into(&mut rt, "jwt-secret", fixtures::HS_SECRET.trim());
    assert!(verified(&rt.state), "{:?}", rt.state.jwt.outcome);
    let shown = tree(&rt);
    assert!(
        !shown.contains("swiss-tool-test-secret"),
        "hidden until Show"
    );
    assert!(shown.contains("Signature verified. HS256, checked with the secret you entered"));

    click(&mut rt, "jwt-dialog-done");
    assert!(!rt.state.jwt.dialog_open);
    assert!(tree(&rt).contains("Change key"));
}

#[test]
fn a_public_key_verifies_rs256() {
    let mut rt = page_with(|s| {
        s.jwt.set_text(fixtures::RS256_TOKEN);
        s.jwt.public.replace_text(fixtures::JWKS);
        s.jwt.recheck();
    });
    assert!(verified(&rt.state));
    assert!(tree(&rt).contains("the public key for 2026-11-signing (RSA 2048-bit)"));
    rt.frame(0.1);
}

#[test]
fn a_curve_mismatch_cant_be_checked() {
    let rt = page_with(|s| {
        s.jwt.set_text(fixtures::ES256_TOKEN);
        s.jwt.public.replace_text(fixtures::P384_PUBLIC);
        s.jwt.recheck();
    });
    assert!(matches!(rt.state.jwt.outcome, Outcome::CantCheck(_)));
    assert!(tree(&rt).contains("ES256 needs a P-256 key."));
}

#[test]
fn the_key_is_kept_after_visiting_another_tool() {
    let mut rt = page_with(|s| {
        s.jwt.secret.replace_text(fixtures::HS_SECRET.trim());
        s.jwt.set_text(fixtures::HS256_TOKEN);
    });
    assert!(verified(&rt.state));
    rt.update(|s, _| {
        s.go_at(
            Page::Tool(swiss_core::catalog::find("base64").unwrap()),
            DESIGN_NOW,
        )
    });
    rt.frame(0.1);
    assert!(rt.find("jwt").is_none(), "another tool is open");
    click(&mut rt, "tool-jwt");
    assert!(verified(&rt.state));
    assert_eq!(rt.state.jwt.secret.text, fixtures::HS_SECRET.trim());
}

#[test]
fn an_unsigned_token_offers_no_key_entry() {
    let rt = page_with(|s| s.jwt.set_text("eyJhbGciOiJub25lIn0.e30."));
    assert!(tree(&rt).contains("Not signed"));
    assert!(rt.find("jwt-key").is_none());
}

// 4.8 Time moves on.

#[test]
fn the_banner_appears_when_the_token_expires_without_editing_it() {
    let soon = format!(
        "{}.{}.c2ln",
        swiss_core::base64::encode(br#"{"alg":"HS256"}"#, swiss_core::base64::Alphabet::UrlSafe),
        swiss_core::base64::encode(
            format!(r#"{{"exp":{}}}"#, DESIGN_NOW + 60).as_bytes(),
            swiss_core::base64::Alphabet::UrlSafe
        )
    );
    let mut rt = page_with(|s| s.jwt.set_text(&soon));
    assert!(rt.find("jwt-banner").is_none());
    assert!(tree(&rt).contains("Expires in 1 minute"));
    assert!(rt.state.jwt.refresh_at.is_some(), "a refresh is scheduled");

    rt.update(|s, _| s.clock = Clock::Fixed(DESIGN_NOW + 120));
    rt.frame(31.0);
    assert!(rt.find("jwt-banner").is_some());
    assert!(tree(&rt).contains("Expired 1 minute ago"));
}

// 4.9 Keyboard and screen readers.

#[test]
fn keyboard_only() {
    let mut rt = page();
    let mut passed = Vec::new();
    let mut note = |rt: &Runtime<State>| {
        let el = rt.elements().into_iter().find(|e| e.focused).unwrap();
        passed.push((el.key.clone(), el.accessible_name.clone()));
    };
    tab_until(&mut rt, |s| s.jwt.input.focused);
    note(&rt);
    typed(&mut rt, fixtures::HS256_TOKEN.trim());
    tab_to(&mut rt, "jwt-key");
    note(&rt);
    press(&mut rt, Key::Enter, Mods::default());
    rt.frame(0.1);
    assert!(rt.state.jwt.dialog_open);
    tab_until(&mut rt, |s| s.jwt.secret.focused);
    note(&rt);
    typed(&mut rt, fixtures::HS_SECRET.trim());
    press(&mut rt, Key::Escape, Mods::default());
    rt.frame(0.1);
    assert!(!rt.state.jwt.dialog_open, "Esc closes the dialog");
    assert!(verified(&rt.state));
    // Rune's element list leaves out a secure field's label; screen readers get it from the
    // accessibility tree, so the secret is checked there.
    rt.update(|s, _| s.jwt.dialog_open = true);
    rt.frame(0.1);
    let json = tree(&rt);
    for (key, name) in &passed {
        let named = name.as_deref().is_some_and(|n| !n.is_empty())
            || key.as_deref().is_some_and(|k| {
                json.find(&format!("\"key\":\"{k}\""))
                    .is_some_and(|i| json[i..].split('}').next().unwrap().contains("\"name\":\""))
            });
        assert!(named, "{key:?} has a label");
    }
    assert!(json.contains(
        "\"name\":\"Secret\",\"placeholder\":\"The shared secret\",\"role\":\"password-input\""
    ));
    let result = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("jwt-signature-result"))
        .unwrap();
    assert_eq!(result.role, "status", "the result is a live status");
}

// Create.

use super::create::Signed;
use swiss_core::jwt::ALGORITHMS;

fn fixture(path: &str) -> String {
    let root = env!("CARGO_MANIFEST_DIR");
    std::fs::read_to_string(format!("{root}/../swiss-core/tests/fixtures/{path}")).unwrap()
}

fn alg(name: &str) -> usize {
    ALGORITHMS.iter().position(|a| *a == name).unwrap()
}

fn create_page(prepare: impl FnOnce(&mut create::Create)) -> Runtime<State> {
    page_with(|s| {
        s.clock = Clock::DESIGN;
        s.jwt.set_mode(Mode::Create);
        prepare(&mut s.jwt.create);
    })
}

fn made(s: &State) -> Option<&str> {
    match &s.jwt.create.signed {
        Signed::Token(token) => Some(token),
        _ => None,
    }
}

fn decoded(part: &str) -> Vec<u8> {
    swiss_core::base64::decode(part, swiss_core::base64::Alphabet::UrlSafe).unwrap()
}

fn header_of(s: &State) -> String {
    let part = made(s).unwrap().split('.').next().unwrap();
    let bytes = decoded(part);
    String::from_utf8(bytes).unwrap()
}

#[test]
fn create_starts_with_hs256_and_says_what_is_missing() {
    let mut rt = page();
    assert_eq!(rt.state.jwt.mode, Mode::Decode);
    click(&mut rt, "jwt-mode-create");
    let c = &rt.state.jwt.create;
    assert_eq!(
        (c.alg(), c.typ.text.as_str(), c.lifetime),
        ("HS256", "JWT", 1)
    );
    assert!(c.payload.text.is_empty());
    let shown = tree(&rt);
    assert!(shown.contains("Add claims and a key to create a token"));
    assert!(!ALGORITHMS.contains(&"none"));
    assert!(rt.find("jwt-paste").is_none(), "Decode's Paste is not here");
}

#[test]
fn each_mode_keeps_its_own_input() {
    let mut rt = page_with(|s| {
        s.jwt.secret.replace_text(fixtures::HS_SECRET.trim());
        s.jwt.set_text(fixtures::HS256_TOKEN);
    });
    assert!(verified(&rt.state));
    click(&mut rt, "jwt-mode-create");
    type_into(&mut rt, "jwt-claims", "{}");
    click(&mut rt, "jwt-mode-decode");
    assert!(verified(&rt.state));
    assert!(tree(&rt).contains("Signature verified"));
    click(&mut rt, "jwt-mode-create");
    assert_eq!(rt.state.jwt.create.payload.text, "{}");
}

#[test]
fn a_known_token_as_typed() {
    let mut rt = create_page(|_| {});
    click(&mut rt, "jwt-claims");
    typed(
        &mut rt,
        r#"{"sub":"1234567890","name":"John Doe","iat":1516239022}"#,
    );
    rt.frame(0.1);
    assert!(tree(&rt).contains("Add a key to create a token"));
    click(&mut rt, "jwt-signing-open");
    type_into(&mut rt, "jwt-signing-key", "your-256-bit-secret");
    click(&mut rt, "jwt-signing-done");
    rt.frame(0.1);
    assert_eq!(
        made(&rt.state),
        Some(
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
        )
    );
    let shown = tree(&rt);
    assert!(shown.contains("SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"));
    assert!(shown.contains("The secret is 19 bytes. HS256 needs at least 32 to be safe."));
    assert!(shown.contains("19-byte secret · hidden"));
    assert!(shown.contains("signed with HS256"));
    assert!(shown.contains("this token never expires"));
    let token = made(&rt.state).unwrap().to_owned();
    let copied = crate::tests::copied_by(&mut rt, |rt| click(rt, "jwt-create-copy"));
    assert_eq!(copied, token);
}

#[test]
fn claims_that_cannot_be_signed() {
    let mut rt = create_page(|c| {
        c.set_key("a secret");
        c.set_payload("[1, 2]");
    });
    let shown = tree(&rt);
    assert!(shown.contains("the claims must be a JSON object"));
    assert!(shown.contains("Fix the claims to create a token"));
    assert!(rt.find("jwt-signed").is_none());

    rt.update(|s, _| {
        s.jwt.create.set_payload("{\"a\": 1,\n\"a\": 2}");
    });
    rt.frame(0.1);
    assert!(tree(&rt).contains("Line 2, column 1"));
    click(&mut rt, "jwt-claims-error-go");
    let edit = &rt.state.jwt.create.payload;
    assert!(edit.focused);
    assert_eq!(edit.focus, 9);
}

#[test]
fn key_id_and_type_go_into_the_header() {
    let mut rt = create_page(|c| {
        c.set_alg(alg("RS256"));
        c.set_payload("{}");
        c.set_key(&fixture("keys/rsa-2048-test.key.pem"));
    });
    type_into(&mut rt, "jwt-kid", "2026-12-test");
    wait_for(&mut rt, |s| made(s).is_some());
    assert_eq!(
        header_of(&rt.state),
        r#"{"alg":"RS256","typ":"JWT","kid":"2026-12-test"}"#
    );
    rt.update(|s, _| {
        s.jwt.create.typ.replace_text("");
        s.jwt.create.kid.replace_text("");
        s.jwt.create.sign();
    });
    wait_for(&mut rt, |s| made(s).is_some());
    assert_eq!(header_of(&rt.state), r#"{"alg":"RS256"}"#);
}

#[test]
fn set_times_adds_or_replaces_them() {
    let mut rt = create_page(|c| c.set_payload(r#"{"sub": "test"}"#));
    assert!(tree(&rt).contains("this token never expires"));
    click(&mut rt, "jwt-set-times");
    let text = &rt.state.jwt.create.payload.text;
    assert_eq!(
        swiss_core::jwt::claims(text).unwrap(),
        r#"{"sub":"test","iat":1797532200,"exp":1797535800}"#
    );
    let shown = tree(&rt);
    assert!(shown.contains("Expires in 1 hour"));
    assert!(!shown.contains("this token never expires"));

    rt.update(|s, _| s.jwt.create.lifetime = 3);
    click(&mut rt, "jwt-set-times");
    assert!(rt.state.jwt.create.payload.text.contains("1800124200"));
}

/// No line of the key's text is anywhere the screen or a screen reader can show it.
fn assert_not_shown(rt: &Runtime<State>, key: &str) {
    let shown = tree(rt);
    let elements = format!("{:?}", rt.elements());
    for line in key.lines().filter(|l| l.len() > 20 && !l.contains("KEY")) {
        assert!(!shown.contains(line) && !elements.contains(line), "{line}");
    }
}

#[test]
fn a_private_key_stays_hidden_until_show() {
    let key = fixture("keys/ec-p256-test.key.pem");
    let mut rt = create_page(|c| {
        c.set_alg(alg("ES256"));
        c.set_payload("{}");
    });
    click(&mut rt, "jwt-signing-open");
    let board = rune::clipboard::memory();
    board.set_content(ClipboardContent::new(key.as_str()));
    rt.use_clipboard(&board);
    click(&mut rt, "jwt-signing-paste");
    wait_for(&mut rt, |s| s.jwt.create.has_key());
    rt.frame(0.1);
    assert_eq!(
        rt.state.jwt.create.private.text, key,
        "line breaks are kept"
    );
    assert!(tree(&rt).contains("P-256 private key"));
    assert!(made(&rt.state).is_some());
    assert_not_shown(&rt, &key);

    click(&mut rt, "jwt-signing-show");
    assert!(rt.state.jwt.create.private.is_revealed());
    click(&mut rt, "jwt-signing-done");
    assert!(
        rt.state.jwt.create.private.is_masked(),
        "hidden with the dialog"
    );
    assert_not_shown(&rt, &key);

    // Hidden again on leaving the page, and in the other mode.
    rt.update(|s, _| {
        s.jwt.create.private.set_revealed(true);
        s.go_at(Page::Home, DESIGN_NOW);
    });
    assert!(rt.state.jwt.create.private.is_masked());
    rt.update(|s, _| {
        s.jwt.create.private.set_revealed(true);
        s.jwt.set_mode(Mode::Decode);
    });
    assert!(rt.state.jwt.create.private.is_masked());
}

#[test]
fn keys_that_do_not_suit_the_algorithm() {
    for (algorithm, key, said) in [
        ("RS256", "keys/rsa-2048-test.pub.pem", "private key"),
        ("ES256", "keys/ec-p384-test.key.pem", "ES256 needs a P-256"),
    ] {
        let rt = create_page(|c| {
            c.set_alg(alg(algorithm));
            c.set_payload("{}");
            c.set_key(&fixture(key));
        });
        let shown = tree(&rt);
        assert!(shown.contains(said), "{algorithm}: {said}");
        assert!(shown.contains("Fix the signing key to create a token"));
        assert!(made(&rt.state).is_none());
    }
    let rt = create_page(|c| {
        c.set_alg(alg("RS256"));
        c.set_payload("{}");
        c.set_key(
            "-----BEGIN ENCRYPTED PRIVATE KEY-----\nAAAA\n-----END ENCRYPTED PRIVATE KEY-----",
        );
    });
    assert!(tree(&rt).to_lowercase().contains("password-protected"));
}

/// Every algorithm, opened in Decode with the matching secret or public key.
#[test]
fn every_algorithm_verifies_in_decode() {
    for name in ALGORITHMS {
        let (private, public) = match name {
            "ES256" => ("keys/ec-p256-test.key.pem", "keys/ec-p256-test.pub.pem"),
            "ES384" => ("keys/ec-p384-test.key.pem", "keys/ec-p384-test.pub.pem"),
            "EdDSA" => ("keys/ed25519-test.key.pem", "keys/ed25519-test.pub.pem"),
            _ if name.starts_with("HS") => ("tokens/hs-secret-test.txt", ""),
            _ => ("keys/rsa-2048-test.key.pem", "keys/rsa-2048-test.pub.pem"),
        };
        let mut rt = create_page(|c| {
            c.set_alg(alg(name));
            c.set_payload(r#"{"sub": "test"}"#);
            c.set_key(fixture(private).trim());
        });
        rt.update(|s, _| {
            s.jwt.secret.replace_text(fixtures::HS_SECRET.trim());
            if !public.is_empty() {
                s.jwt.public.replace_text(fixture(public));
            }
        });
        wait_for(&mut rt, |s| made(s).is_some());
        rt.frame(0.1);
        let token = made(&rt.state).unwrap().to_owned();
        click(&mut rt, "jwt-open-in-decode");
        assert_eq!(rt.state.jwt.mode, Mode::Decode, "{name}");
        assert_eq!(rt.state.jwt.input.text, token);
        assert!(verified(&rt.state), "{name}: {:?}", rt.state.jwt.outcome);
        assert!(tree(&rt).contains("Signature verified"));
    }
}

#[test]
fn only_the_newest_rsa_token_is_kept() {
    let mut rt = create_page(|c| {
        c.set_alg(alg("PS256"));
        c.set_key(&fixture("keys/rsa-2048-test.key.pem"));
        for i in 0..5 {
            c.set_payload(&format!("{{\"n\": {i}}}"));
        }
    });
    wait_for(&mut rt, |s| made(s).is_some());
    let payload = made(&rt.state)
        .unwrap()
        .split('.')
        .nth(1)
        .unwrap()
        .to_owned();
    let bytes = decoded(&payload);
    assert_eq!(bytes, br#"{"n":4}"#);
    // The last token stays on screen while the next one is signed.
    rt.update(|s, _| s.jwt.create.set_payload("{}"));
    assert!(matches!(
        &rt.state.jwt.create.signed,
        Signed::Working(Some(_))
    ));
}

#[test]
fn a_handed_over_token_opens_in_decode() {
    let mut rt = create_page(|_| {});
    rt.update(|s, _| {
        s.jwt
            .receive(crate::handoff::Handoff::text(fixtures::HS256_TOKEN));
    });
    assert_eq!(rt.state.jwt.mode, Mode::Decode);
    assert!(rt.state.jwt.decoded.is_ok());
}

#[test]
fn the_signing_dialog_works_with_the_keyboard() {
    let mut rt = create_page(|_| {});
    tab_to(&mut rt, "jwt-signing-open");
    press(&mut rt, Key::Enter, Mods::default());
    rt.frame(0.1);
    assert!(rt.state.jwt.create.dialog_open);
    assert_eq!(focused(&rt).as_deref(), Some("jwt-signing-paste"));
    tab_to(&mut rt, "jwt-signing-key");
    typed(&mut rt, "secret");
    press(&mut rt, Key::Escape, Mods::default());
    rt.frame(0.1);
    assert!(!rt.state.jwt.create.dialog_open);
    assert_eq!(focused(&rt).as_deref(), Some("jwt-signing-open"));
    assert!(tree(&rt).contains("Change key"));
}

#[test]
fn nothing_about_a_new_token_is_saved() {
    let dir = crate::prefs::tests::TempDir::new();
    let store = crate::prefs::Store::at(dir.file());
    let path = std::path::PathBuf::from(store.path().expect("a file-backed store"));
    let mut state = State::from_saved(store.load(), store);
    state.go_at(
        Page::Tool(swiss_core::catalog::find("jwt").unwrap()),
        DESIGN_NOW,
    );
    let key = fixture("keys/ec-p256-test.key.pem");
    let mut tokens = Vec::new();
    for (name, key) in [("HS256", "a-shared-secret-for-this-test"), ("ES256", &key)] {
        let c = &mut state.jwt.create;
        c.set_alg(alg(name));
        c.set_payload(r#"{"sub": "someone-private"}"#);
        c.kid.replace_text("a-key-id");
        c.set_key(key);
        tokens.push(made(&state).unwrap().to_owned());
    }
    state.go_at(Page::Home, DESIGN_NOW);
    state.on_close();
    let saved = std::fs::read_to_string(path).unwrap();
    assert!(saved.contains("jwt"), "the visit was saved");
    let mut private = vec!["a-shared-secret", "someone-private", "a-key-id"];
    private.extend(key.lines().filter(|l| l.len() > 20 && !l.contains("KEY")));
    private.extend(tokens.iter().flat_map(|t| t.split('.')).map(|p| &p[..16]));
    for part in private {
        assert!(!saved.contains(part), "{part} is saved");
    }
}
