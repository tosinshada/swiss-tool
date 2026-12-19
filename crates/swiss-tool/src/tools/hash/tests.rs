use super::*;
use crate::tests::{TempDir, click, shown, tool_page, tree, typed, wait_for};

const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn value(rt: &rune::Runtime<State>, algorithm: &str) -> String {
    shown(rt, &format!("hash-{algorithm}-value"))
}

#[test]
fn defaults_show_the_hint() {
    let rt = tool_page("hash", |_| {});
    let h = &rt.state.hash;
    assert_eq!(
        (h.mode, h.format, h.breaks),
        (InputMode::Text, Format::Hex, LineBreaks::Lf)
    );
    assert!(tree(&rt).contains("Type text or open a file to hash it"));
}

#[test]
fn typing_hashes_with_every_algorithm_in_order() {
    let mut rt = tool_page("hash", |_| {});
    click(&mut rt, "hash-input");
    typed(&mut rt, "abc");
    rt.frame(0.1);
    assert_eq!(value(&rt, "md5"), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(value(&rt, "sha-256"), ABC_SHA256);
    assert_eq!(
        value(&rt, "sha3-256"),
        "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"
    );
    let t = tree(&rt);
    let order: Vec<usize> = swiss_core::hash::Algorithm::ALL
        .iter()
        .map(|a| {
            t.find(&format!("\"name\":\"{}\"", a.name()))
                .unwrap_or_else(|| panic!("{}", a.name()))
        })
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "listed in order");
    assert!(t.contains("Not safe for security use"));

    click(&mut rt, "hash-format-base64");
    assert_eq!(
        value(&rt, "sha-256"),
        "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0="
    );
}

#[test]
fn line_breaks_change_the_result() {
    let mut rt = tool_page("hash", |s| s.hash.set_text("a\nb"));
    assert_eq!(
        value(&rt, "sha-256"),
        "7e18f737311b2dc3b2f269dd78396b0351f14fb66efa879f768cb23181883c78"
    );
    click(&mut rt, "hash-breaks-crlf");
    assert_eq!(
        value(&rt, "sha-256"),
        "18745f36a05e29072709042d6062ce54f1b08ff36c27ba80c39f81fb010c8ce2"
    );
}

#[test]
fn hmac_with_a_hidden_key() {
    let mut rt = tool_page("hash", |s| s.hash.set_text("what do ya want for nothing?"));
    click(&mut rt, "hash-key");
    typed(&mut rt, "Jefe");
    rt.frame(0.1);
    assert!(rt.state.hash.key.is_masked(), "hidden as typed");
    assert!(!tree(&rt).contains("Jefe"));
    assert!(tree(&rt).contains("\"name\":\"HMAC\""));
    assert_eq!(
        value(&rt, "sha-256"),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    click(&mut rt, "hash-key-show");
    assert!(!rt.state.hash.key.is_masked());
}

#[test]
fn a_bad_hex_key_clears_the_results() {
    let mut rt = tool_page("hash", |s| s.hash.set_text("abc"));
    click(&mut rt, "hash-key-format-hex");
    click(&mut rt, "hash-key");
    typed(&mut rt, "xyz");
    rt.frame(0.1);
    assert!(tree(&rt).contains("The key is not valid hex."));
    assert!(rt.state.hash.results().is_none());
    assert!(rt.find("hash-sha-256-value").is_none());
}

#[test]
fn expected_marks_the_match() {
    let mut rt = tool_page("hash", |s| s.hash.set_text("abc"));
    click(&mut rt, "hash-expected");
    typed(
        &mut rt,
        "BA:78:16:BF:8F:01:CF:EA:41:41:40:DE:5D:AE:22:23:B0:03:61:A3:96:17:7A:9C:B4:10:FF:61:F2:00:15:AD",
    );
    rt.frame(0.1);
    assert_eq!(shown(&rt, "hash-sha-256-badge"), "Matches");
    assert!(tree(&rt).contains("Matches SHA-256."));

    rt.update(|s, _| s.hash.expected.replace_text("0".repeat(64)));
    rt.frame(0.1);
    assert!(tree(&rt).contains("Matches neither SHA-256 nor SHA3-256."));
    assert!(rt.find("hash-sha-256-badge").is_none());
}

#[test]
fn an_opened_file_hashes_like_its_text() {
    let dir = TempDir::new("hash");
    let path = dir.0.join("abc.txt");
    std::fs::write(&path, "abc").unwrap();
    let mut rt = tool_page("hash", |_| {});
    click(&mut rt, "hash-input-mode-file");
    click(&mut rt, "hash-open");
    rt.take_announcements();
    rt.resolve_file_dialog(Some(path)).unwrap();
    wait_for(&mut rt, |s| s.hash.file_results.is_some());
    rt.frame(0.1);
    let said = rt.take_announcements();
    assert!(
        said.iter()
            .any(|(m, r)| m == "Hashes ready" && matches!(r, rune::LiveRegion::Polite)),
        "a finished file is announced: {said:?}"
    );
    assert_eq!(value(&rt, "sha-256"), ABC_SHA256);
    assert_eq!(shown(&rt, "hash-file-name"), "abc.txt");
    assert_eq!(shown(&rt, "hash-file-size"), "3 bytes");
}

#[test]
fn dropping_two_files_hashes_the_first() {
    let dir = TempDir::new("hash-drop");
    let a = dir.0.join("a.txt");
    let b = dir.0.join("b.txt");
    std::fs::write(&a, "abc").unwrap();
    std::fs::write(&b, "xyz").unwrap();
    let mut rt = tool_page("hash", |s| s.hash.drop_files(&[a, b]));
    wait_for(&mut rt, |s| s.hash.file_results.is_some());
    rt.frame(0.1);
    assert_eq!(value(&rt, "sha-256"), ABC_SHA256);
    assert!(tree(&rt).contains("Only one file is hashed at a time."));
}

#[test]
fn an_unreadable_file_names_itself() {
    let dir = TempDir::new("hash-missing");
    let rt = tool_page("hash", |s| s.hash.load_path(&dir.0.join("gone.bin")));
    assert!(tree(&rt).contains("gone.bin could not be read."));
    assert!(rt.state.hash.results().is_none());
}

#[test]
fn a_slow_file_shows_progress_and_cancel_stops_it() {
    let dir = TempDir::new("hash-big");
    let path = dir.0.join("big.bin");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(200 << 20)
        .unwrap();
    let mut rt = tool_page("hash", |s| s.hash.load_path(&path));
    rt.frame(0.1);
    // A second of window time later, progress and Cancel show.
    rt.frame(1.2);
    rt.frame(1.3);
    assert!(
        rt.state.hash.progress().is_some(),
        "progress shows after a second"
    );
    assert!(rt.find("hash-progress-bar").is_some());
    let progress = rt.state.hash.job.as_ref().unwrap().progress.clone();
    click(&mut rt, "hash-cancel");
    assert!(rt.state.hash.job.is_none());
    let stopped_at = progress.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(200));
    let later = progress.load(Ordering::Relaxed);
    assert!(
        later - stopped_at <= 2 * swiss_core::hash::BUFFER as u64,
        "the worker stopped"
    );
    assert!(later < 200 << 20, "it did not read the whole file");
    rt.frame(1.5);
    assert!(rt.state.hash.file_results.is_none());
    assert!(tree(&rt).contains("Hashing was cancelled."));
}

#[test]
fn receive_puts_a_hash_into_expected() {
    let mut h = Hash::default();
    h.receive(Handoff::Text {
        text: ABC_SHA256.into(),
        target: Target::HashExpected,
    });
    assert_eq!(h.expected.text, ABC_SHA256);
    h.receive(Handoff::text("abc"));
    assert_eq!(h.mode, InputMode::Text);
    assert_eq!(
        h.comparison(),
        Comparison::Matches(swiss_core::hash::Algorithm::Sha256)
    );
}
