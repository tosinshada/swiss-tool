use std::time::{Duration, Instant};

use rune::{Key, Mods, Runtime, SecretState};
use swiss_core::keys::{Format, KeyType};
use swiss_core::pubkey::PublicKey;
use swiss_core::when::DESIGN_NOW;

use super::*;
use crate::prefs::tests::TempDir;
use crate::state::Page;
use crate::tests::{click, click_named, press, runtime_with, tab_to};

fn keys_tool() -> &'static swiss_core::catalog::Tool {
    swiss_core::catalog::find("keys").unwrap()
}

fn page_with(prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(Page::Tool(keys_tool()), DESIGN_NOW);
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

/// Waits for Generate to finish, running frames meanwhile.
fn settle(rt: &mut Runtime<State>) {
    let start = Instant::now();
    rt.frame(0.016);
    while rt.state.keys.is_generating() {
        assert!(start.elapsed() < Duration::from_secs(60), "timed out");
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.016);
    }
    rt.frame(0.016);
}

/// Picks an option in one of the page's selects.
fn choose(rt: &mut Runtime<State>, select: &str, option: &str) {
    click(rt, &format!("{select}-trigger"));
    click_named(rt, "option", option);
}

fn generate(rt: &mut Runtime<State>) {
    click(rt, "keys-generate");
    settle(rt);
}

fn public(rt: &Runtime<State>) -> String {
    rt.state.keys.made.as_ref().unwrap().public.clone()
}

/// Lines of the private text long enough to be distinctive.
fn private_lines(rt: &Runtime<State>) -> Vec<String> {
    let text = rt.state.keys.private_text().unwrap();
    text.lines()
        .filter(|l| l.len() >= 16 && !l.starts_with("-----"))
        .map(str::to_owned)
        .collect()
}

fn disabled(rt: &Runtime<State>, key: &str) -> bool {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key}"))
        .disabled
}

// 6.3 The page.

#[test]
fn the_empty_page_has_the_defaults_and_a_hint() {
    let rt = scene("keys-empty");
    let k = &rt.state.keys;
    assert_eq!(
        (k.kind, k.bits, k.format()),
        (KeyType::Rsa, 3072, Format::Pem)
    );
    assert!(k.made.is_none());
    let tree = tree(&rt);
    assert!(tree.contains("Choose a type and select Generate"));
    assert!(tree.contains("3072 bits") && tree.contains("PEM (PKCS#8)"));
    for name in [
        "Key type", "Size", "Format", "Generate", "RSA", "EC", "Ed25519", "Secret",
    ] {
        assert!(
            tree.contains(&format!("\"name\":\"{name}\"")),
            "{name} is labelled"
        );
    }
    assert!(rt.find("keys-public").is_none() && rt.find("keys-private").is_none());
}

#[test]
fn ed25519_hides_size_and_secret_changes_the_choices() {
    let mut rt = page();
    assert!(rt.find("keys-size-trigger").is_some());
    click(&mut rt, "keys-type-ed25519");
    assert_eq!(rt.state.keys.kind, KeyType::Ed25519);
    assert!(
        rt.find("keys-size-trigger").is_none(),
        "Ed25519 has no size"
    );

    click(&mut rt, "keys-type-secret");
    assert_eq!(
        (rt.state.keys.bits, rt.state.keys.format()),
        (256, Format::Hex)
    );
    click(&mut rt, "keys-size-trigger");
    let options: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|e| e.role == "option")
        .filter_map(|e| e.accessible_name)
        .collect();
    assert_eq!(options, ["128 bits", "256 bits", "512 bits"]);
    press(&mut rt, Key::Escape, Mods::default());
    click(&mut rt, "keys-format-trigger");
    let options: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|e| e.role == "option")
        .filter_map(|e| e.accessible_name)
        .collect();
    assert_eq!(options, ["Hex", "Base64"]);
    press(&mut rt, Key::Escape, Mods::default());

    click(&mut rt, "keys-type-ec");
    assert_eq!(rt.state.keys.bits, 256, "EC selects P-256");
    assert_eq!(
        rt.state.keys.format(),
        Format::Pem,
        "the key pair format is kept"
    );
}

#[test]
fn the_rsa_scene_shows_the_public_key_and_hides_the_private_key() {
    let rt = scene("keys-rsa");
    let tree = tree(&rt);
    assert!(tree.contains("RSA 3072 · made just now"));
    assert!(public(&rt).starts_with("-----BEGIN PUBLIC KEY-----\n"));
    assert!(tree.contains("Private key, hidden") && tree.contains("Hidden"));
    for line in private_lines(&rt) {
        assert!(
            !tree.contains(&line),
            "no part of the private key is in the tree"
        );
    }
    assert!(tree.contains("Copying puts the key on the clipboard for 30 seconds"));
}

#[test]
fn the_secret_scene_is_one_hidden_card() {
    let rt = scene("keys-secret");
    assert!(rt.find("keys-public").is_none());
    let tree = tree(&rt);
    assert!(tree.contains("Secret, hidden"));
    assert!(tree.contains("256-bit secret · made just now"));
    let secret = rt.state.keys.private_text().unwrap();
    assert_eq!(secret.len(), 64);
    assert!(!tree.contains(secret.as_str()));
}

// 6.4 Generating.

#[test]
fn rsa_4096_generates_in_the_background_and_lands_on_another_page() {
    let mut rt = page();
    choose(&mut rt, "keys-size", "4096 bits");
    click(&mut rt, "keys-generate");
    assert!(rt.state.keys.is_generating());
    assert!(tree(&rt).contains("Generating RSA 4096 key"));
    assert!(disabled(&rt, "keys-generate"), "Generate waits for the key");
    let said = rt.take_announcements();
    assert!(said.iter().any(|(m, _)| m == "Generating an RSA 4096 key."));

    // Leave while it runs; the window keeps responding.
    rt.update(|s, _| s.go_at(Page::Home, DESIGN_NOW));
    rt.frame(0.016);
    assert!(rt.find("page-title").is_some());
    settle(&mut rt);
    rt.update(|s, _| s.go_at(Page::Tool(keys_tool()), DESIGN_NOW));
    rt.frame(0.016);
    assert!(tree(&rt).contains("RSA 4096 · made just now"));
    assert!(!disabled(&rt, "keys-generate"));
}

#[test]
fn each_generate_makes_a_new_key() {
    let mut rt = page();
    click(&mut rt, "keys-type-ed25519");
    generate(&mut rt);
    let first = public(&rt);
    generate(&mut rt);
    assert_ne!(first, public(&rt));
}

#[test]
fn a_format_change_keeps_the_same_key() {
    let mut rt = page();
    click(&mut rt, "keys-type-ec");
    generate(&mut rt);
    let pem = public(&rt);
    choose(&mut rt, "keys-format", "JWK");
    let jwk = public(&rt);
    assert!(jwk.contains("\"crv\": \"P-256\""));
    let jwk = rune::rune_json::parse(&jwk).unwrap().root().to_value();
    assert_eq!(
        PublicKey::from_pem(&pem).unwrap(),
        PublicKey::from_jwk(&jwk).unwrap(),
        "the same x and y"
    );
    choose(&mut rt, "keys-format", "OpenSSH");
    assert!(public(&rt).starts_with("ecdsa-sha2-nistp256 "));
}

#[test]
fn a_size_change_clears_the_key() {
    let mut rt = page();
    choose(&mut rt, "keys-size", "2048 bits");
    generate(&mut rt);
    assert!(tree(&rt).contains("RSA 2048 · made just now"));
    choose(&mut rt, "keys-size", "4096 bits");
    assert!(rt.state.keys.made.is_none());
    assert!(tree(&rt).contains("Choose a type and select Generate"));
}

#[test]
fn the_generating_scene_is_a_status() {
    let rt = scene("keys-generating");
    let status = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("keys-generating"))
        .unwrap();
    assert_eq!(status.role, "status");
    assert_eq!(
        status.accessible_name.as_deref(),
        Some("Generating RSA 4096 key")
    );
    assert!(disabled(&rt, "keys-generate"));
}

// 6.5 Reveal, copy and save.

#[test]
fn reveal_and_hide_put_the_private_key_in_the_tree_only_while_shown() {
    let mut rt = page();
    click(&mut rt, "keys-type-ec");
    generate(&mut rt);
    let lines = private_lines(&rt);
    assert!(!lines.is_empty());
    let hidden = |rt: &Runtime<State>| {
        let tree = tree(rt);
        lines.iter().all(|l| !tree.contains(l.as_str()))
    };
    assert!(hidden(&rt));
    click(&mut rt, "keys-private-reveal");
    assert!(!hidden(&rt), "shown once revealed");
    assert!(tree(&rt).contains("\"name\":\"Hide private key\""));
    click(&mut rt, "keys-private-reveal");
    assert!(hidden(&rt), "hidden again");
}

#[test]
fn leaving_the_page_or_a_new_key_hides_it_again() {
    let mut rt = page();
    click(&mut rt, "keys-type-ed25519");
    generate(&mut rt);
    click(&mut rt, "keys-private-reveal");
    assert!(rt.state.keys.is_revealed());
    rt.update(|s, _| s.go_at(Page::Home, DESIGN_NOW));
    rt.update(|s, _| s.go_at(Page::Tool(keys_tool()), DESIGN_NOW));
    rt.frame(0.016);
    assert!(!rt.state.keys.is_revealed());
    assert!(tree(&rt).contains("Private key, hidden"));

    click(&mut rt, "keys-private-reveal");
    generate(&mut rt);
    assert!(!rt.state.keys.is_revealed(), "a new key starts hidden");
}

#[test]
fn copy_puts_the_hidden_key_on_the_clipboard_as_a_secret() {
    let board = rune::clipboard::memory();
    let mut rt = page();
    rt.use_clipboard(&board);
    click(&mut rt, "keys-type-ed25519");
    generate(&mut rt);
    rt.take_announcements();
    let private = rt.state.keys.private_text().unwrap();
    click(&mut rt, "keys-private-copy");
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(private.as_str())
    );
    assert!(!rt.state.keys.is_revealed(), "copying does not reveal");
    assert_eq!(
        rt.state.keys.secret_copy.as_ref().map(SecretCopy::state),
        Some(SecretState::Holding)
    );
    assert!(tree(&rt).contains("\"name\":\"Copied private key\""));
    let said = rt.take_announcements();
    assert!(
        said.iter()
            .any(|(m, _)| m == "Copied. The clipboard is emptied after 30 seconds.")
    );
    assert!(
        said.iter()
            .all(|(m, _)| !m.contains(private.lines().nth(1).unwrap()))
    );

    // A public copy is ordinary.
    click(&mut rt, "keys-public-copy");
    rt.frame(0.016);
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(public(&rt).as_str())
    );
    assert_eq!(
        rt.state.keys.secret_copy.as_ref().map(SecretCopy::state),
        Some(SecretState::Replaced),
        "the secret's countdown ends quietly"
    );
}

#[test]
fn the_note_follows_the_setting() {
    let mut rt = scene("keys-rsa");
    rt.update(|s, _| s.set_clear_secrets_after(ClearAfter::TwoMinutes));
    rt.frame(0.016);
    assert!(tree(&rt).contains(
        "Copying puts the key on the clipboard for 2 minutes, then clears it. Nothing is written \
         to disk unless you save."
    ));
    rt.update(|s, _| s.set_clear_secrets_after(ClearAfter::Never));
    rt.frame(0.016);
    assert!(tree(&rt).contains("until you copy something else"));
}

#[test]
fn a_cancelled_save_writes_nothing() {
    let dir = TempDir::new();
    let mut rt = page();
    click(&mut rt, "keys-type-ed25519");
    generate(&mut rt);
    click(&mut rt, "keys-private-save");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("ed25519-private.pem"));
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.016);
    assert!(rt.state.keys.note.is_none());
    assert_eq!(std::fs::read_dir(&dir.0).unwrap().count(), 0);
    assert!(!rt.state.keys.is_revealed());
}

#[test]
fn saved_files_hold_the_shown_text_under_the_suggested_names() {
    let dir = TempDir::new();
    let mut rt = page();
    click(&mut rt, "keys-type-ed25519");
    choose(&mut rt, "keys-format", "OpenSSH");
    generate(&mut rt);

    click(&mut rt, "keys-private-save");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("id_ed25519"));
    let private_path = dir.0.join("id_ed25519");
    rt.resolve_file_dialog(Some(private_path.clone())).unwrap();
    rt.frame(0.016);
    let private = rt.state.keys.private_text().unwrap();
    assert_eq!(std::fs::read_to_string(&private_path).unwrap(), *private);
    assert_eq!(rt.state.keys.note.as_deref(), Some("Saved as id_ed25519."));

    click(&mut rt, "keys-public-save");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("id_ed25519.pub"));
    let public_path = dir.0.join("id_ed25519.pub");
    rt.resolve_file_dialog(Some(public_path.clone())).unwrap();
    rt.frame(0.016);
    let saved = std::fs::read_to_string(&public_path).unwrap();
    assert_eq!(saved, public(&rt));
    assert!(saved.starts_with("ssh-ed25519 "));

    // A secret is saved as secret.txt.
    click(&mut rt, "keys-type-secret");
    choose(&mut rt, "keys-format", "Base64");
    generate(&mut rt);
    click(&mut rt, "keys-private-save");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("secret.txt"));
    let path = dir.0.join("secret.txt");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(0.016);
    let secret = std::fs::read_to_string(&path).unwrap();
    assert_eq!(secret.len(), 44);
    assert!(secret.ends_with('='));
}

#[test]
fn the_revealed_scene_shows_the_private_key() {
    let rt = scene("keys-revealed");
    let tree = tree(&rt);
    assert!(tree.contains("BEGIN PRIVATE KEY"));
    assert!(tree.contains("\"name\":\"Hide private key\""));
    assert!(tree.contains("EC P-256 · made just now"));
}

#[test]
fn keyboard_only() {
    let mut rt = page();
    let mut passed = Vec::new();
    let note = |rt: &Runtime<State>, passed: &mut Vec<(Option<String>, Option<String>)>| {
        let el = rt.elements().into_iter().find(|e| e.focused).unwrap();
        passed.push((el.key.clone(), el.accessible_name.clone()));
    };
    tab_to(&mut rt, "keys-type-rsa");
    note(&rt, &mut passed);
    press(&mut rt, Key::Right, Mods::default());
    press(&mut rt, Key::Right, Mods::default());
    assert_eq!(
        rt.state.keys.kind,
        KeyType::Ed25519,
        "arrows select the type"
    );
    note(&rt, &mut passed);
    tab_to(&mut rt, "keys-format-trigger");
    note(&rt, &mut passed);
    press(&mut rt, Key::Down, Mods::default());
    assert_eq!(
        rt.state.keys.format(),
        Format::OpenSsh,
        "arrows step the format"
    );
    tab_to(&mut rt, "keys-generate");
    note(&rt, &mut passed);
    rt.take_announcements();
    press(&mut rt, Key::Enter, Mods::default());
    settle(&mut rt);
    assert!(public(&rt).starts_with("ssh-ed25519 "));
    let said = rt.take_announcements();
    assert!(said.iter().any(|(m, _)| m == "Made an Ed25519 key pair."));
    let private = rt.state.keys.private_text().unwrap();
    let body = private.lines().nth(1).unwrap().to_owned();
    assert!(
        said.iter().all(|(m, _)| !m.contains(&body)),
        "no private material is read out"
    );

    // Then the public key's actions, then the private key's.
    tab_to(&mut rt, "keys-public-copy");
    note(&rt, &mut passed);
    tab_to(&mut rt, "keys-public-save");
    note(&rt, &mut passed);
    tab_to(&mut rt, "keys-private-reveal");
    note(&rt, &mut passed);
    tab_to(&mut rt, "keys-private-copy");
    note(&rt, &mut passed);
    tab_to(&mut rt, "keys-private-save");
    note(&rt, &mut passed);
    for (key, name) in &passed {
        assert!(
            name.as_deref().is_some_and(|n| !n.is_empty()),
            "{key:?} has a label"
        );
    }
}
