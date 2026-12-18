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
fn a_two_part_input_explains_itself_and_clears_when_fixed() {
    let mut rt = page();
    let two = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJ4In0";
    type_into(&mut rt, "jwt-input", two);
    assert_eq!(rt.state.jwt.input.text, two, "the input is kept");
    assert!(tree(&rt).contains("A token has three parts separated by dots. This input has two."));
    assert!(rt.find("jwt-payload-card").is_none());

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
