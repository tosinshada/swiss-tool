use std::path::PathBuf;
use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime};
use swiss_core::base64::{Alphabet, Content, ImageFormat};

use super::*;
use crate::tests::click;

// The pure part.

fn ready(output: Output) -> Done {
    match output {
        Output::Ready(done) => done,
        other => panic!("expected a result, got {other:?}"),
    }
}

#[test]
fn encodes_text() {
    let done = ready(compute(
        Direction::Encode,
        Alphabet::Standard,
        Source::Text("foobar".into()),
    ));
    assert_eq!(done.text(), Some("Zm9vYmFy"));
    assert_eq!(done.kind, Kind::Base64);
}

#[test]
fn url_safe_encoding_has_no_padding() {
    let done = ready(compute(
        Direction::Encode,
        Alphabet::UrlSafe,
        Source::Bytes(Arc::from(&[0xfb, 0xff][..])),
    ));
    assert_eq!(done.text(), Some("-_8"));
}

#[test]
fn decodes_json_and_says_so() {
    let input = "eyJhIjogMX0=";
    let done = ready(compute(
        Direction::Decode,
        Alphabet::Standard,
        Source::Text(input.into()),
    ));
    assert_eq!(done.kind, Kind::Decoded(Content::Text { json: true }));
    assert_eq!(done.display.as_deref(), Some("{\"a\": 1}"));
}

#[test]
fn empty_input_has_no_output() {
    assert!(matches!(
        compute(
            Direction::Decode,
            Alphabet::Standard,
            Source::Text(String::new())
        ),
        Output::Empty
    ));
}

#[test]
fn a_bad_alphabet_is_an_error() {
    let output = compute(
        Direction::Decode,
        Alphabet::Standard,
        Source::Text("-_8".into()),
    );
    assert!(matches!(
        output,
        Output::Error(DecodeError::WrongAlphabet {
            suggested: Alphabet::UrlSafe
        })
    ));
}

#[test]
fn images_and_binary_data_get_no_text() {
    let png = crate::scenes::sample_png();
    let done = ready(compute(
        Direction::Decode,
        Alphabet::Standard,
        Source::Text(b64::encode(&png, Alphabet::Standard)),
    ));
    assert_eq!(done.kind, Kind::Decoded(Content::Image(ImageFormat::Png)));
    assert!(done.display.is_none() && done.text().is_none());

    let bytes: Vec<u8> = (0..=255).collect();
    let done = ready(compute(
        Direction::Decode,
        Alphabet::Standard,
        Source::Text(b64::encode(&bytes, Alphabet::Standard)),
    ));
    assert_eq!(done.kind, Kind::Decoded(Content::Binary));
    assert!(
        done.hex
            .as_deref()
            .is_some_and(|h| h.starts_with("00000000"))
    );
}

#[test]
fn long_output_is_shown_truncated_but_kept_whole() {
    let input = "a".repeat(DISPLAY_LIMIT);
    let done = ready(compute(
        Direction::Encode,
        Alphabet::Standard,
        Source::Text(input.clone()),
    ));
    assert!(done.truncated);
    assert_eq!(done.display.as_ref().map(|d| d.len()), Some(DISPLAY_LIMIT));
    assert_eq!(
        done.text().map(str::len),
        Some(b64::encode(input.as_bytes(), Alphabet::Standard).len())
    );
}

#[test]
fn sizes_read_naturally() {
    assert_eq!(view::size_label(1), "1 byte");
    assert_eq!(view::size_label(43), "43 bytes");
    assert_eq!(view::size_label(2560), "2.5 KB");
    assert_eq!(view::size_label(20 * 1024 * 1024), "20.0 MB");
}

// The page, headless.

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("swiss-tool-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn page(size: (f32, f32)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(
        crate::state::Page::Tool(swiss_core::catalog::find("base64").unwrap()),
        0,
    );
    let env = Env {
        system_dark: false,
        scale: 1.0,
    };
    let mut rt = crate::app().with_state(state).headless_runtime(size, env);
    rt.frame(0.0);
    rt
}

/// Replaces the input from outside any handler, as Paste does.
fn set_text(rt: &mut Runtime<State>, text: &str) {
    rt.update(|s, _| s.base64.set_text(text));
    rt.frame(0.016);
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    click(rt, "base64-input");
    rt.key(KeyEvent {
        key: Key::Text(text.into()),
        mods: Mods::default(),
    });
    rt.frame(2.0);
}

/// Runs frames until `done` holds, for work on a worker.
fn wait_for(rt: &mut Runtime<State>, done: impl Fn(&State) -> bool) {
    let start = Instant::now();
    while !done(&rt.state) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out waiting for background work"
        );
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.016);
    }
}

fn output_text(s: &State) -> Option<String> {
    match &s.base64.output {
        Output::Ready(done) => done.text().map(str::to_owned),
        _ => None,
    }
}

#[test]
fn every_control_is_labelled() {
    let rt = page(crate::WINDOW);
    let tree = rt.accessibility_json().to_string();
    for label in [
        "Direction",
        "Encode",
        "Decode",
        "Alphabet",
        "Standard",
        "URL-safe",
        "Input",
        "Text",
        "File",
        "Paste",
        "Clear",
        "Copy",
        "Save as file",
        "Text to encode",
        "Add to favourites",
    ] {
        assert!(
            tree.contains(&format!("\"{label}\"")),
            "{label} is in the accessibility tree"
        );
    }
}

#[test]
fn output_follows_typing_and_choices() {
    let mut rt = page(crate::WINDOW);
    type_text(&mut rt, "foobar");
    assert_eq!(output_text(&rt.state).as_deref(), Some("Zm9vYmFy"));

    click(&mut rt, "alphabet-url-safe");
    assert_eq!(rt.state.base64.alphabet, Alphabet::UrlSafe);

    click(&mut rt, "direction-decode");
    assert!(
        matches!(rt.state.base64.output, Output::Ready(_)),
        "foobar is valid Base64 too"
    );

    click(&mut rt, "base64-clear");
    assert!(rt.state.base64.input.text.is_empty());
    assert!(matches!(rt.state.base64.output, Output::Empty));
}

#[test]
fn a_wrong_alphabet_offers_the_right_one() {
    let mut rt = page(crate::WINDOW);
    click(&mut rt, "direction-decode");
    type_text(&mut rt, "-_8");
    assert!(rt.find("base64-error").is_some());
    click(&mut rt, "base64-switch-alphabet");
    assert_eq!(rt.state.base64.alphabet, Alphabet::UrlSafe);
    assert!(matches!(rt.state.base64.output, Output::Ready(_)));
}

#[test]
fn paste_and_copy_use_the_clipboard() {
    let board = rune::clipboard::memory();
    let mut rt = page(crate::WINDOW);
    rt.use_clipboard(&board);

    click(&mut rt, "base64-paste");
    wait_for(&mut rt, |s| s.base64.note.is_some());
    assert_eq!(
        rt.state.base64.note.as_deref(),
        Some("There is no text on the clipboard to paste.")
    );

    board.set_text("hello");
    click(&mut rt, "base64-paste");
    wait_for(&mut rt, |s| s.base64.input.text == "hello");
    assert!(rt.state.base64.note.is_none());

    click(&mut rt, "base64-copy");
    wait_for(&mut rt, |s| s.base64.copied_until.is_some());
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("aGVsbG8=")
    );
    assert!(rt.find("base64-copy").is_some());
    rt.frame(2.5);
    assert!(
        rt.state.base64.copied_until.is_none(),
        "and goes back after two seconds"
    );
}

#[test]
fn copy_is_off_for_binary_output() {
    let mut rt = page(crate::WINDOW);
    click(&mut rt, "direction-decode");
    type_text(&mut rt, "AAEC");
    assert!(
        matches!(&rt.state.base64.output, Output::Ready(d) if d.kind == Kind::Decoded(Content::Binary))
    );
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    click(&mut rt, "base64-copy");
    assert!(board.text().is_none());
}

#[test]
fn a_chosen_file_is_encoded() {
    let dir = TempDir::new("choose");
    let path = dir.0.join("hello.txt");
    std::fs::write(&path, "foobar").unwrap();

    let mut rt = page(crate::WINDOW);
    click(&mut rt, "input-mode-file");
    click(&mut rt, "base64-choose-file");
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(Some(path)).unwrap();
    wait_for(&mut rt, |s| s.base64.file.is_some());
    assert_eq!(
        rt.state.base64.file.as_ref().map(|f| f.name.as_str()),
        Some("hello.txt")
    );
    assert_eq!(output_text(&rt.state).as_deref(), Some("Zm9vYmFy"));
    assert_eq!(rt.state.base64.suggested_name(), "hello.txt.b64.txt");
}

#[test]
fn dropped_files_load_the_first_and_say_so() {
    let dir = TempDir::new("drop");
    let (a, b) = (dir.0.join("a.bin"), dir.0.join("b.bin"));
    std::fs::write(&a, [1, 2, 3]).unwrap();
    std::fs::write(&b, [4]).unwrap();

    let mut rt = page(crate::WINDOW);
    let at = rt.find("base64-input-card");
    rt.drop_files(vec![a, b], at);
    wait_for(&mut rt, |s| s.base64.file.is_some());
    assert_eq!(rt.state.base64.mode, InputMode::File);
    assert_eq!(
        rt.state.base64.file.as_ref().map(|f| f.name.as_str()),
        Some("a.bin")
    );
    assert!(
        rt.state
            .base64
            .note
            .as_deref()
            .is_some_and(|n| n.starts_with("Only one file"))
    );
}

#[test]
fn files_over_50_mb_are_refused() {
    let dir = TempDir::new("large");
    let path = dir.0.join("big.bin");
    std::fs::File::create(&path)
        .unwrap()
        .set_len(FILE_LIMIT + 1)
        .unwrap();

    let mut rt = page(crate::WINDOW);
    type_text(&mut rt, "keep me");
    let at = rt.find("base64-input-card");
    rt.drop_files(vec![path], at);
    rt.frame(4.0);
    assert!(rt.state.base64.file.is_none());
    assert_eq!(rt.state.base64.input.text, "keep me", "the input is kept");
    assert!(
        rt.state
            .base64
            .note
            .as_deref()
            .is_some_and(|n| n.contains("50 MB"))
    );
}

#[test]
fn save_as_file_writes_the_full_output() {
    let dir = TempDir::new("save");
    let path = dir.0.join("out.txt");

    let mut rt = page(crate::WINDOW);
    type_text(&mut rt, "foobar");
    click(&mut rt, "base64-save");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("encoded.txt"));
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    wait_for(&mut rt, |s| s.base64.output_note.is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "Zm9vYmFy");
    assert_eq!(
        rt.state.base64.output_note.as_deref(),
        Some("Saved as out.txt.")
    );
}

#[test]
fn large_input_is_worked_out_in_the_background() {
    let mut rt = page(crate::WINDOW);
    set_text(&mut rt, &"a".repeat(SYNC_LIMIT + 3));
    assert!(matches!(rt.state.base64.output, Output::Working));
    wait_for(&mut rt, |s| matches!(s.base64.output, Output::Ready(_)));
    assert!(output_text(&rt.state).is_some_and(|t| t.starts_with("YWFh")));
}

#[test]
fn narrow_windows_stack_the_cards() {
    let rt = page((700.0, 600.0));
    let (_, input_y) = rt.find("base64-input-card").unwrap();
    let (_, output_y) = rt.find("base64-output-card").unwrap();
    assert!(output_y > input_y + 100.0, "output sits below input");
}

#[test]
fn a_stale_background_result_never_lands() {
    let mut rt = page(crate::WINDOW);
    set_text(&mut rt, &"a".repeat(SYNC_LIMIT + 3));
    set_text(&mut rt, "foo");
    assert_eq!(output_text(&rt.state).as_deref(), Some("Zm9v"));
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(10));
        rt.frame(0.016);
    }
    assert_eq!(
        output_text(&rt.state).as_deref(),
        Some("Zm9v"),
        "the large input's result was dropped"
    );
}

#[test]
fn errors_keep_the_input_and_clear_once_fixed() {
    let mut rt = page(crate::WINDOW);
    click(&mut rt, "direction-decode");
    type_text(&mut rt, "Zm9v$");
    assert!(matches!(rt.state.base64.output, Output::Error(_)));
    assert_eq!(
        rt.state.base64.input.text, "Zm9v$",
        "the input is left as typed"
    );
    assert!(rt.find("base64-error").is_some());

    set_text(&mut rt, "Zm9v");
    rt.frame(0.016);
    assert!(rt.find("base64-error").is_none());
    assert_eq!(output_text(&rt.state).as_deref(), Some("foo"));
}

#[test]
fn a_damaged_image_falls_back_to_binary() {
    let mut damaged = b"\x89PNG\r\n\x1a\n".to_vec();
    damaged.extend_from_slice(&[7; 40]);
    let mut rt = page(crate::WINDOW);
    click(&mut rt, "direction-decode");
    set_text(&mut rt, &b64::encode(&damaged, Alphabet::Standard));
    wait_for(&mut rt, |s| {
        s.base64.image.as_ref().is_some_and(|i| i.error().is_some())
    });
    rt.frame(0.016);
    assert!(rt.find("base64-hex").is_some());
    assert!(rt.find("base64-image").is_none());
}

#[test]
fn a_good_image_is_previewed() {
    let mut rt = page(crate::WINDOW);
    click(&mut rt, "direction-decode");
    set_text(
        &mut rt,
        &b64::encode(&crate::scenes::sample_png(), Alphabet::Standard),
    );
    wait_for(&mut rt, |s| {
        s.base64.image.as_ref().is_some_and(|i| i.size().is_some())
    });
    rt.frame(0.016);
    assert!(rt.find("base64-image").is_some());
    assert_eq!(
        rt.state.base64.image.as_ref().and_then(|i| i.size()),
        Some([48, 32])
    );
}

#[test]
fn a_saved_image_matches_byte_for_byte() {
    let dir = TempDir::new("save-png");
    let path = dir.0.join("picture.png");
    let png = crate::scenes::sample_png();

    let mut rt = page(crate::WINDOW);
    click(&mut rt, "direction-decode");
    set_text(&mut rt, &b64::encode(&png, Alphabet::Standard));
    rt.frame(0.016);
    click(&mut rt, "base64-save");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("decoded.png"));
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    wait_for(&mut rt, |s| s.base64.output_note.is_some());
    assert_eq!(std::fs::read(&path).unwrap(), png);
}

#[test]
fn cancelling_save_does_nothing() {
    let mut rt = page(crate::WINDOW);
    type_text(&mut rt, "foobar");
    click(&mut rt, "base64-save");
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.016);
    assert!(rt.state.base64.output_note.is_none());
}

#[test]
fn five_megabytes_show_truncated_and_save_whole() {
    let dir = TempDir::new("save-large");
    let path = dir.0.join("large.txt");
    let input = "a".repeat(5 * 1024 * 1024);

    let mut rt = page(crate::WINDOW);
    set_text(&mut rt, &input);
    wait_for(&mut rt, |s| matches!(s.base64.output, Output::Ready(_)));
    rt.frame(0.016);
    assert!(rt.find("base64-truncated").is_some());
    click(&mut rt, "base64-save");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    wait_for(&mut rt, |s| s.base64.output_note.is_some());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        b64::encode(input.as_bytes(), Alphabet::Standard)
    );
}

#[test]
fn typed_input_is_never_saved() {
    let dir = TempDir::new("privacy");
    let store = crate::prefs::Store::at(dir.0.join("prefs.json"));
    let path = store.path().map(PathBuf::from);
    let mut state = State::from_saved(Default::default(), store);
    state.go_at(
        crate::state::Page::Tool(swiss_core::catalog::find("base64").unwrap()),
        0,
    );
    let env = Env {
        system_dark: false,
        scale: 1.0,
    };
    let mut rt = crate::app()
        .with_state(state)
        .headless_runtime(crate::WINDOW, env);
    rt.frame(0.0);
    type_text(&mut rt, "secret-input-7731");
    rt.state
        .toggle_favourite(swiss_core::catalog::find("base64").unwrap());
    rt.state.on_close();
    let saved = std::fs::read_to_string(path.expect("a file-backed store")).unwrap();
    assert!(
        saved.contains("base64"),
        "the visit and favourite were saved"
    );
    assert!(!saved.contains("secret-input-7731"));
    assert!(!saved.contains(&b64::encode(b"secret-input-7731", Alphabet::Standard)));
}

#[test]
fn text_uses_the_sans_chain_and_code_a_monospace_face() {
    let mut rt = page(crate::WINDOW);
    type_text(&mut rt, "foobar");
    let family = |key: &str| {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key) && e.text_style.is_some())
            .and_then(|e| e.text_style.and_then(|t| t.family))
            .unwrap_or_else(|| panic!("{key} has text"))
    };
    let sans = ["Segoe UI Variable", "Segoe UI", "Inter"];
    assert!(sans.contains(&family("page-title").as_str()));
    assert!(sans.contains(&family("page-description").as_str()));
    let mono = family("input");
    assert!(
        !sans.contains(&mono.as_str()),
        "Base64 text is monospace, got {mono}"
    );
}
