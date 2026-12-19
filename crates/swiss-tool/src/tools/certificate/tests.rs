use std::path::PathBuf;
use std::time::{Duration, Instant};

use rune::{Key, Mods, Runtime};
use swiss_core::when::DESIGN_NOW;

use super::*;
use crate::prefs::tests::TempDir;
use crate::scenes::fixtures;
use crate::state::Page;
use crate::tests::{click, focused, press, runtime_with, typed};

const CERTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../swiss-core/tests/fixtures/certs/"
);

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{CERTS}{name}")).unwrap()
}

/// Copies a fixture into `dir` under `as_name`.
fn place(dir: &TempDir, name: &str, as_name: &str) -> PathBuf {
    let path = dir.0.join(as_name);
    std::fs::write(&path, fixture(name)).unwrap();
    path
}

fn page_with(prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(
        Page::Tool(swiss_core::catalog::find("certificate").unwrap()),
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

fn settle(rt: &mut Runtime<State>) {
    let start = Instant::now();
    rt.frame(0.016);
    while rt.state.certificate.is_working() {
        assert!(start.elapsed() < Duration::from_secs(10), "timed out");
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.016);
    }
    rt.frame(0.016);
}

fn shown_name(rt: &Runtime<State>) -> Option<String> {
    rt.state
        .certificate
        .shown()
        .map(|(_, d)| d.short_name.clone())
}

fn drop_on_page(rt: &mut Runtime<State>, paths: Vec<PathBuf>) {
    let at = rt.find("certificate");
    rt.drop_files(paths, at);
    settle(rt);
}

// 5.4 The page.

#[test]
fn the_empty_page_offers_the_three_ways_in() {
    let rt = scene("cert-empty");
    let tree = tree(&rt);
    for label in ["Open file", "Paste PEM", "Drop a certificate here"] {
        assert!(tree.contains(&format!("\"{label}\"")), "{label}");
    }
    assert!(tree.contains("PEM, DER, CRT, CER, PFX and P12 files"));
    assert!(rt.find("cert-error").is_none());
}

#[test]
fn the_chain_scene_shows_the_end_certificate() {
    let rt = scene("cert-chain");
    let tree = tree(&rt);
    assert!(tree.contains("api.example.com.pfx"));
    assert!(
        tree.contains(
            "4.5 KB · chain of 3 certificates · includes a private key, which is not shown"
        )
    );
    assert_eq!(shown_name(&rt).as_deref(), Some("api.example.com"));
    for text in [
        "Expires in 42 days, on 28 Jan 2027.",
        "CN=api.example.com, O=Example Ltd, C=GB",
        "30 Oct 2026, 00:00 UTC to 28 Jan 2027, 23:59 UTC",
        "RSA 2048-bit · signed with SHA-256 and RSA",
        "2A:BA:9E:07:3F:34:C4:76:4A:84:89:C0:14:9C:E3:AD",
        "Server authentication · not a CA · 4 more",
        "Show all 6",
    ] {
        assert!(tree.contains(text), "{text}");
    }
    for label in [
        "Close",
        "Certificate chain",
        "Example Root CA, self-signed",
        "Example Issuing CA G2",
        "Copy SHA-256",
        "Copy SHA-1",
        "Details",
    ] {
        assert!(tree.contains(&format!("\"{label}\"")), "{label}");
    }
    assert!(!tree.contains("PRIVATE KEY"));
}

#[test]
fn selecting_the_root_shows_it_as_self_signed() {
    let mut rt = scene("cert-chain");
    assert!(rt.find("cert-self-signed").is_none());
    click(&mut rt, "cert-chain-0");
    assert_eq!(shown_name(&rt).as_deref(), Some("Example Root CA"));
    assert!(rt.find("cert-self-signed").is_some());
    assert!(tree(&rt).contains("CN=Example Root CA, O=Example Ltd, C=GB"));
}

#[test]
fn show_all_lists_every_extension() {
    let mut rt = scene("cert-chain");
    click(&mut rt, "cert-extensions-toggle");
    let tree = tree(&rt);
    for name in [
        "Basic constraints · critical",
        "Key usage · critical",
        "Extended key usage",
        "Subject alternative name",
        "Subject key identifier",
        "Authority key identifier",
    ] {
        assert!(tree.contains(name), "{name}");
    }
    assert!(scene("cert-extensions").state.certificate.show_all);
}

#[test]
fn a_fingerprint_copies_with_its_colons() {
    let board = rune::clipboard::memory();
    let mut rt = scene("cert-chain");
    rt.use_clipboard(&board);
    click(&mut rt, "cert-copy-sha256");
    rt.frame(0.1);
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some(
            "34:A1:35:F8:E2:34:F4:1C:CB:85:42:4D:45:97:B0:BD:E1:9C:E7:5A:16:6F:59:A8:E8:93:F1:E5:F7:2C:ED:DC"
        )
    );
    assert!(tree(&rt).contains("\"Copied\""));
}

#[test]
fn an_expired_certificate_says_so_in_red() {
    let rt = page_with(|s| {
        s.clock = crate::clock::Clock::Fixed(DESIGN_NOW + 46 * 86_400);
        s.certificate
            .open_now("leaf.pem", &fixture("leaf-test.cert.pem"), None);
    });
    assert!(tree(&rt).contains("Expired 3 days ago, on 28 Jan 2027."));
}

#[test]
fn close_returns_to_the_empty_page() {
    let mut rt = scene("cert-chain");
    click(&mut rt, "cert-close");
    assert!(rt.state.certificate.file.is_none());
    assert!(rt.find("cert-drop").is_some());
    assert!(!tree(&rt).contains("api.example.com"));
}

// 5.5 Getting files in.

#[test]
fn open_file_reads_a_pem_chain() {
    let dir = TempDir::new();
    let path = place(&dir, "chain-test.pem", "chain.pem");
    let mut rt = page();
    click(&mut rt, "cert-open");
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(Some(path)).unwrap();
    settle(&mut rt);
    let file = rt.state.certificate.file.as_ref().expect("opened");
    assert_eq!(file.name, "chain.pem");
    assert_eq!(file.links.len(), 3);
    assert_eq!(shown_name(&rt).as_deref(), Some("api.example.com"));
}

#[test]
fn a_der_file_named_pem_opens_as_der() {
    let dir = TempDir::new();
    let path = place(&dir, "leaf-test.cert.der", "server.pem");
    let mut rt = page();
    drop_on_page(&mut rt, vec![path]);
    let file = rt.state.certificate.file.as_ref().expect("opened");
    assert_eq!(file.opened.format, swiss_core::certificate::Format::Der);
    assert_eq!(file.name, "server.pem");
}

#[test]
fn several_dropped_files_open_the_first_and_say_so() {
    let dir = TempDir::new();
    let a = place(&dir, "ec-p256-test.cert.pem", "a.pem");
    let b = place(&dir, "root-test.cert.pem", "b.pem");
    let mut rt = page();
    drop_on_page(&mut rt, vec![a, b]);
    assert_eq!(shown_name(&rt).as_deref(), Some("ec.example.test"));
    assert!(tree(&rt).contains("Only one file is used at a time. The first one was opened."));
}

#[test]
fn a_file_that_isnt_a_certificate_keeps_the_open_one() {
    let dir = TempDir::new();
    let path = dir.0.join("notes.txt");
    std::fs::write(&path, "hello").unwrap();
    let mut rt = scene("cert-chain");
    drop_on_page(&mut rt, vec![path]);
    assert_eq!(shown_name(&rt).as_deref(), Some("api.example.com"), "kept");
    let error = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("cert-error"))
        .expect("an error");
    assert_eq!(error.role, "alert");
    assert!(tree(&rt).contains("Open a PEM, DER, CRT, CER, PFX or P12 file."));
}

#[test]
fn a_file_over_ten_megabytes_is_refused() {
    let dir = TempDir::new();
    let path = dir.0.join("big.pem");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(swiss_core::certificate::MAX_BYTES as u64 + 1)
        .unwrap();
    let mut rt = scene("cert-chain");
    drop_on_page(&mut rt, vec![path]);
    assert_eq!(shown_name(&rt).as_deref(), Some("api.example.com"), "kept");
    assert!(tree(&rt).contains("over 10 MB"));
}

#[test]
fn paste_pem_opens_a_pasted_certificate_with_its_key_hidden() {
    let board = rune::clipboard::memory();
    let mut rt = page();
    rt.use_clipboard(&board);
    board.set_text(fixtures::LEAF_WITH_KEY_PEM);
    click(&mut rt, "cert-paste");
    settle(&mut rt);
    let file = rt.state.certificate.file.as_ref().expect("opened");
    assert_eq!(file.name, "Pasted PEM");
    let tree = tree(&rt);
    assert!(tree.contains("includes a private key, which is not shown"));
    assert!(!tree.contains("PRIVATE KEY") && !tree.contains("MIIE"));
}

#[test]
fn paste_without_a_certificate_changes_nothing() {
    let board = rune::clipboard::memory();
    let mut rt = scene("cert-chain");
    rt.use_clipboard(&board);
    board.set_text("not a certificate");
    click(&mut rt, "cert-paste");
    settle(&mut rt);
    assert_eq!(shown_name(&rt).as_deref(), Some("api.example.com"));
    assert!(tree(&rt).contains("There is no PEM certificate on the clipboard."));
    assert!(rt.state.certificate.error.is_none());
}

// 5.6 The password dialog.

fn open_locked(name: &str) -> Runtime<State> {
    let dir = TempDir::new();
    let path = place(&dir, name, "api.example.com.pfx");
    let mut rt = page();
    drop_on_page(&mut rt, vec![path]);
    assert!(rt.state.certificate.locked.is_some(), "the dialog opens");
    rt
}

#[test]
fn the_dialog_names_the_file_and_promises_not_to_keep_the_password() {
    let rt = open_locked("current-test.pfx");
    let tree = tree(&rt);
    assert!(tree.contains("\"Enter the password\""));
    assert!(tree.contains(
        "api.example.com.pfx is protected. The password is used once to open it and is never saved."
    ));
    assert!(
        rt.state.certificate.password.focused,
        "focus starts in the field"
    );
}

#[test]
fn the_right_password_opens_current_and_legacy_files() {
    for name in ["current-test.pfx", "legacy-test.pfx"] {
        let mut rt = open_locked(name);
        typed(&mut rt, fixtures::PFX_PASSWORD);
        press(&mut rt, Key::Enter, Mods::default());
        settle(&mut rt);
        assert!(
            rt.state.certificate.locked.is_none(),
            "{name}: the dialog closed"
        );
        assert!(
            rt.state.certificate.password.text.is_empty(),
            "the password is wiped"
        );
        assert_eq!(
            shown_name(&rt).as_deref(),
            Some("api.example.com"),
            "{name}"
        );
        assert_eq!(focused(&rt).as_deref(), Some("cert-open"), "focus returns");
    }
}

#[test]
fn a_wrong_password_keeps_the_dialog_open() {
    let mut rt = open_locked("current-test.pfx");
    typed(&mut rt, "nope");
    rt.take_announcements();
    click(&mut rt, "cert-password-open");
    settle(&mut rt);
    // Said at once, interrupting, because it stops the task.
    let said = rt.take_announcements();
    assert!(
        said.iter()
            .any(|(m, r)| m == "That password didn't open the file."
                && matches!(r, rune::LiveRegion::Assertive)),
        "{said:?}"
    );
    assert!(rt.state.certificate.locked.is_some());
    assert!(rt.state.certificate.file.is_none());
    assert!(tree(&rt).contains("That password didn't open the file."));
    assert!(
        scene("cert-wrong-password")
            .state
            .certificate
            .password_error
            .is_some()
    );
}

#[test]
fn cancel_and_escape_keep_what_was_open() {
    let mut rt = scene("cert-chain");
    let dir = TempDir::new();
    let path = place(&dir, "legacy-test.pfx", "other.pfx");
    drop_on_page(&mut rt, vec![path.clone()]);
    typed(&mut rt, "half-typed");
    click(&mut rt, "cert-password-cancel");
    assert!(rt.state.certificate.locked.is_none());
    assert!(
        rt.state.certificate.password.text.is_empty(),
        "the password is wiped"
    );
    assert_eq!(
        rt.state.certificate.file.as_ref().unwrap().name,
        "api.example.com.pfx"
    );

    drop_on_page(&mut rt, vec![path]);
    press(&mut rt, Key::Escape, Mods::default());
    rt.frame(0.1);
    assert!(rt.state.certificate.locked.is_none(), "Esc cancels");
    assert_eq!(
        rt.state.certificate.file.as_ref().unwrap().name,
        "api.example.com.pfx"
    );
}

#[test]
fn tab_stays_in_the_dialog() {
    let mut rt = open_locked("current-test.pfx");
    let inside = [
        "cert-password",
        "cert-password-show",
        "cert-password-open",
        "cert-password-cancel",
    ];
    for _ in 0..8 {
        press(&mut rt, Key::Tab, Mods::default());
        let now = focused(&rt).unwrap_or_default();
        assert!(
            inside.iter().any(|k| now.contains(k)) || rt.state.certificate.password.focused,
            "focus left the dialog for {now}"
        );
    }
}

#[test]
fn show_reveals_the_password_and_it_is_never_saved() {
    let prefs = TempDir::new();
    let dir = TempDir::new();
    let path = place(&dir, "current-test.pfx", "api.example.com.pfx");
    let mut rt = page_with(|s| s.store = crate::prefs::Store::at(prefs.file()));
    drop_on_page(&mut rt, vec![path]);
    typed(&mut rt, "visible-password");
    click(&mut rt, "cert-password-show");
    assert!(!rt.state.certificate.password.is_masked());
    assert!(tree(&rt).contains("\"Hide\""));
    click(&mut rt, "cert-password-open");
    settle(&mut rt);
    rt.state.store.flush();
    let saved = std::fs::read_to_string(prefs.file()).unwrap_or_default();
    assert!(!saved.contains("visible-password"));
    assert!(
        !saved.contains("api.example.com"),
        "nothing about the file is saved"
    );
}
