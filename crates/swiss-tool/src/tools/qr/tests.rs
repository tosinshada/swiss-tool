use std::time::{Duration, Instant};

use rune::clipboard::ClipboardImage;
use rune::{ClipboardContent, Key, Mods, Runtime};
use swiss_core::qr::{self as core_qr, Level, Margin};
use swiss_core::when::DESIGN_NOW;

use super::*;
use crate::prefs::tests::TempDir;
use crate::scenes::fixtures;
use crate::state::Page;
use crate::tests::{click, click_named, press, runtime_with, tab_to};

fn qr_tool() -> &'static swiss_core::catalog::Tool {
    swiss_core::catalog::find("qr").unwrap()
}

fn page_with(prepare: impl FnOnce(&mut State)) -> Runtime<State> {
    let mut state = State::default();
    state.go_at(Page::Tool(qr_tool()), DESIGN_NOW);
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

/// Runs frames until `done` holds, for work on a worker.
fn wait_for(rt: &mut Runtime<State>, done: impl Fn(&State) -> bool) {
    let start = Instant::now();
    rt.frame(0.016);
    while !done(&rt.state) {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(5));
        rt.frame(0.016);
    }
    rt.frame(0.016);
}

fn read_settled(rt: &mut Runtime<State>) {
    wait_for(rt, |s| !s.qr.is_reading());
}

fn element(rt: &Runtime<State>, key: &str) -> rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key} on the page"))
}

fn label(rt: &Runtime<State>, key: &str) -> String {
    element(rt, key).accessible_name.unwrap_or_default()
}

fn role(rt: &Runtime<State>, key: &str) -> Option<String> {
    Some(element(rt, key).role.to_owned()).filter(|r| !r.is_empty())
}

fn tree(rt: &Runtime<State>) -> String {
    rt.accessibility_json().to_string()
}

/// Whether the page shows `text`.
fn shows(rt: &Runtime<State>, text: &str) -> bool {
    tree(rt).contains(text)
}

fn disabled(rt: &Runtime<State>, key: &str) -> bool {
    element(rt, key).disabled
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    click(rt, "qr-content");
    rt.key(rune::KeyEvent {
        key: Key::Text(text.into()),
        mods: Mods::default(),
    });
    rt.frame(0.016);
}

fn choose(rt: &mut Runtime<State>, select: &str, option: &str) {
    click(rt, &format!("{select}-trigger"));
    click_named(rt, "option", option);
}

fn png_of(text: &str, size: usize) -> Vec<u8> {
    fixtures::qr_png(text, size)
}

fn decode_png(bytes: &[u8]) -> (u32, u32, Vec<String>) {
    let image = rune::image::png_rgba8(bytes).unwrap();
    let (w, h) = (image.width(), image.height());
    let found = core_qr::read(
        &core_qr::grey_from_rgba(image.as_raw()),
        w as usize,
        h as usize,
    );
    (w, h, found)
}

#[test]
fn the_empty_page_has_the_defaults_and_a_hint() {
    let rt = page();
    assert_eq!(rt.state.qr.mode, Mode::Make);
    assert_eq!(rt.state.qr.level, Level::Medium);
    assert_eq!(rt.state.qr.size, 512);
    assert_eq!(rt.state.qr.margin, Margin::Four);
    assert!(rt.find("qr-preview").is_none());
    assert!(rt.find("qr-preview-hint").is_some());
    assert!(shows(&rt, "0 characters"));
    for key in ["qr-copy-image", "qr-save-png", "qr-save-svg"] {
        assert!(disabled(&rt, key), "{key} is off with nothing to export");
    }
    assert!(shows(
        &rt,
        "Medium survives about 15% damage. Use High for printed codes."
    ));
}

#[test]
fn the_make_scene_labels_every_control_and_describes_the_preview() {
    let rt = scene("qr-make");
    // The editor's text box is keyed `input` inside `qr-content`.
    assert_eq!(label(&rt, "input"), "Content");
    assert_eq!(label(&rt, "qr-level"), "Error correction");
    assert_eq!(label(&rt, "qr-mode"), "Mode");
    assert_eq!(label(&rt, "qr-size-trigger"), "Size");
    assert_eq!(label(&rt, "qr-margin-trigger"), "Margin");
    assert_eq!(role(&rt, "qr-preview").as_deref(), Some("img"));
    assert_eq!(
        label(&rt, "qr-preview"),
        format!("QR code for {}", fixtures::QR_URL)
    );
    assert!(shows(&rt, "47 characters"));
    for key in ["qr-copy-image", "qr-save-png", "qr-save-svg"] {
        assert!(!disabled(&rt, key), "{key} is on");
        assert!(!label(&rt, key).is_empty());
    }
}

#[test]
fn a_long_preview_label_is_cut_short() {
    let rt = page_with(|s| s.qr.set_text(&"x".repeat(500)));
    let name = label(&rt, "qr-preview");
    assert!(name.ends_with('…'));
    assert_eq!(name.chars().count(), "QR code for ".len() + 200 + 1);
}

#[test]
fn typing_makes_a_code_and_clearing_removes_it() {
    let mut rt = page();
    type_text(&mut rt, "hello");
    assert!(shows(&rt, "5 characters"));
    let made = rt.state.qr.made.as_ref().expect("a code");
    let side = made.code.width() + 8;
    assert_eq!(made.preview.size().0 as usize, side);
    rt.update(|s, _| s.qr.set_text(""));
    rt.frame(0.016);
    assert!(rt.state.qr.made.is_none());
    assert!(rt.find("qr-preview-hint").is_some());
}

#[test]
fn the_too_long_scene_explains_and_a_lower_level_fixes_it() {
    let mut rt = scene("qr-too-long");
    assert_eq!(role(&rt, "qr-error").as_deref(), Some("alert"));
    assert_eq!(
        rt.state.qr.make_error.as_deref(),
        Some(
            "This is too long for High error correction, which holds up to 1,273 characters. \
             Medium error correction fits it."
        )
    );
    assert!(disabled(&rt, "qr-save-png"));
    click(&mut rt, "qr-level-medium");
    assert!(rt.state.qr.made.is_some());
    assert!(rt.find("qr-error").is_none());
    assert!(!disabled(&rt, "qr-save-png"));
}

#[test]
fn going_over_the_limit_is_announced_once() {
    let mut rt = page_with(|s| s.qr.level = Level::High);
    rt.take_announcements();
    rt.update(|s, tx| {
        s.qr.content.replace_text("a".repeat(1300));
        content_changed(s, tx);
    });
    rt.frame(0.016);
    let said = rt.take_announcements();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].0.starts_with("This is too long for High"));
    rt.update(|s, tx| {
        s.qr.content.replace_text("a".repeat(1301));
        content_changed(s, tx);
    });
    rt.frame(0.016);
    assert!(
        rt.take_announcements().is_empty(),
        "the same error is not repeated"
    );
}

#[test]
fn size_and_margin_change_the_export() {
    let mut rt = scene("qr-make");
    choose(&mut rt, "qr-size", "1024 px");
    choose(&mut rt, "qr-margin", "None");
    assert_eq!(rt.state.qr.size, 1024);
    assert_eq!(rt.state.qr.margin, Margin::None);
    let grey = rt.state.qr.export_grey().unwrap();
    assert_eq!(grey.len(), 1024 * 1024);
    let width = rt.state.qr.made.as_ref().unwrap().code.width();
    assert_eq!(
        rt.state.qr.made.as_ref().unwrap().preview.size().0 as usize,
        width
    );
}

#[test]
fn a_cancelled_save_writes_nothing() {
    let mut rt = scene("qr-make");
    click(&mut rt, "qr-save-png");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("qr-code.png"));
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(0.016);
    assert!(rt.state.qr.save_note.is_none());
}

#[test]
fn a_saved_png_is_the_chosen_size_and_reads_back() {
    let dir = TempDir::new();
    let mut rt = scene("qr-make");
    choose(&mut rt, "qr-size", "256 px");
    click(&mut rt, "qr-save-png");
    let path = dir.0.join("code.png");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(0.016);
    assert_eq!(rt.state.qr.save_note.as_deref(), Some("Saved as code.png."));
    let (w, h, found) = decode_png(&std::fs::read(&path).unwrap());
    assert_eq!((w, h), (256, 256));
    assert_eq!(found, vec![fixtures::QR_URL.to_owned()]);
}

#[test]
fn a_saved_svg_renders_and_reads_back() {
    let dir = TempDir::new();
    let mut rt = scene("qr-make");
    click(&mut rt, "qr-save-svg");
    let (_, options) = rt.file_dialog().expect("a save dialog");
    assert_eq!(options.file_name.as_deref(), Some("qr-code.svg"));
    let path = dir.0.join("qr-code.svg");
    rt.resolve_file_dialog(Some(path.clone())).unwrap();
    rt.frame(0.016);
    let svg = std::fs::read(&path).unwrap();
    let (w, h, rgba) = rune::image::svg_rgba(&svg, 512).unwrap();
    assert_eq!((w, h), (512, 512));
    let found = core_qr::read(&core_qr::grey_from_rgba(&rgba), w as usize, h as usize);
    assert_eq!(found, vec![fixtures::QR_URL.to_owned()]);
}

#[test]
fn copy_image_puts_the_code_on_the_clipboard() {
    let board = rune::clipboard::memory();
    let mut rt = scene("qr-make");
    rt.use_clipboard(&board);
    click(&mut rt, "qr-copy-image");
    wait_for(&mut rt, |s| s.qr.copied.is_some());
    assert_eq!(label(&rt, "qr-copy-image"), "Copied");
    let image = board
        .content()
        .and_then(|c| c.image().cloned())
        .expect("an image");
    assert_eq!(image.size(), (512, 512));
    let (_, _, found) = decode_png(image.png());
    assert_eq!(found, vec![fixtures::QR_URL.to_owned()]);
    rt.frame(2.5);
    assert!(
        rt.state.qr.copied.is_none(),
        "and goes back after two seconds"
    );
}

#[test]
fn the_read_empty_scene_offers_open_and_paste() {
    let rt = scene("qr-read-empty");
    assert!(rt.find("qr-drop").is_some());
    assert_eq!(label(&rt, "qr-open"), "Open image");
    assert_eq!(label(&rt, "qr-paste"), "Paste image");
    assert!(rt.find("qr-content").is_none());
}

#[test]
fn the_read_result_scene_shows_the_text_with_copy() {
    let mut rt = scene("qr-read-result");
    assert!(shows(&rt, "menu-qr.png"));
    assert_eq!(label(&rt, "qr-image"), "menu-qr.png");
    assert!(shows(&rt, "https://example.com/menu"));
    let board = rune::clipboard::memory();
    rt.use_clipboard(&board);
    click(&mut rt, "qr-result-copy-0");
    wait_for(&mut rt, |s| s.qr.read_copied.is_some());
    assert_eq!(
        board.text().as_deref().map(String::as_str),
        Some("https://example.com/menu")
    );
    assert_eq!(label(&rt, "qr-result-copy-0"), "Copied");
}

#[test]
fn dropping_an_image_on_make_switches_to_read() {
    let dir = TempDir::new();
    let (a, b) = (dir.0.join("a.png"), dir.0.join("b.png"));
    std::fs::write(&a, png_of("first", 300)).unwrap();
    std::fs::write(&b, png_of("second", 300)).unwrap();
    let mut rt = scene("qr-make");
    rt.take_announcements();
    let at = rt.find("qr-content-card");
    rt.drop_files(vec![a, b], at);
    read_settled(&mut rt);
    assert_eq!(rt.state.qr.mode, Mode::Read);
    let opened = rt.state.qr.opened.as_ref().expect("an image");
    assert_eq!(opened.name, "a.png");
    assert_eq!(opened.found, vec!["first".to_owned()]);
    assert_eq!(
        rt.state.qr.read_note.as_deref(),
        Some("Only one image is read at a time. The first one was used.")
    );
    let said = rt.take_announcements();
    assert!(
        said.iter().any(|(m, _)| m == "Found 1 QR code."),
        "{said:?}"
    );
    assert_eq!(
        rt.state.qr.content.text,
        fixtures::QR_URL,
        "Make keeps its content"
    );
}

#[test]
fn two_codes_in_one_image_are_both_listed() {
    let left = core_qr::raster(
        &core_qr::make("left", Level::Medium).unwrap(),
        300,
        Margin::Four,
    );
    let right = core_qr::raster(
        &core_qr::make("right", Level::Medium).unwrap(),
        300,
        Margin::Four,
    );
    let mut rgba = Vec::with_capacity(600 * 300 * 4);
    for y in 0..300 {
        for g in left[y * 300..(y + 1) * 300]
            .iter()
            .chain(&right[y * 300..(y + 1) * 300])
        {
            rgba.extend_from_slice(&[*g, *g, *g, 255]);
        }
    }
    let png = rune::image::encode_png_rgba8(600, 300, &rgba).unwrap();
    let mut rt = page_with(|s| s.qr.read_now("two.png", png));
    rt.frame(0.016);
    let mut found = rt.state.qr.opened.as_ref().unwrap().found.clone();
    found.sort();
    assert_eq!(found, vec!["left".to_owned(), "right".to_owned()]);
    assert!(rt.find("qr-result-1").is_some());
}

#[test]
fn an_image_without_a_code_keeps_the_image_and_suggests_what_to_try() {
    let blank = rune::image::encode_png_rgba8(200, 200, &[255; 200 * 200 * 4]).unwrap();
    let rt = page_with(|s| s.qr.read_now("blank.png", blank));
    assert!(rt.find("qr-image").is_some());
    assert_eq!(role(&rt, "qr-no-code").as_deref(), Some("status"));
    assert!(shows(&rt, "Try cropping closer to the code"));
}

#[test]
fn unsupported_and_damaged_files_say_why_and_keep_what_was_open() {
    let dir = TempDir::new();
    let pdf = dir.0.join("menu.pdf");
    std::fs::write(&pdf, b"%PDF-1.7\n").unwrap();
    let mut rt = scene("qr-read-result");
    rt.update(|s, _| s.qr.load_path(&pdf));
    read_settled(&mut rt);
    assert_eq!(
        rt.state.qr.read_error.as_deref(),
        Some("Only PNG, JPEG, GIF and WebP images can be read.")
    );
    assert_eq!(role(&rt, "qr-read-error").as_deref(), Some("alert"));
    assert_eq!(rt.state.qr.opened.as_ref().unwrap().name, "menu-qr.png");

    let broken = dir.0.join("broken.png");
    let mut bytes = png_of("x", 200);
    bytes.truncate(60);
    std::fs::write(&broken, bytes).unwrap();
    rt.update(|s, _| s.qr.load_path(&broken));
    read_settled(&mut rt);
    assert_eq!(
        rt.state.qr.read_error.as_deref(),
        Some("broken.png could not be read. The file may be damaged.")
    );
}

#[test]
fn an_image_over_64_megapixels_is_too_large() {
    // A PNG header saying 10,000 × 7,000 is turned away before any decoding.
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&10_000u32.to_be_bytes());
    png.extend_from_slice(&7_000u32.to_be_bytes());
    let rt = page_with(|s| s.qr.read_now("huge.png", png));
    assert_eq!(
        rt.state.qr.read_error.as_deref(),
        Some("This image is too large to read. Images up to 50 MB and 64 megapixels can be read.")
    );
}

#[test]
fn open_image_reads_the_chosen_file() {
    let dir = TempDir::new();
    let path = dir.0.join("code.png");
    std::fs::write(&path, png_of("opened", 400)).unwrap();
    let mut rt = scene("qr-read-empty");
    click(&mut rt, "qr-open");
    assert!(rt.file_dialog().is_some(), "an open dialog");
    rt.resolve_file_dialog(Some(path)).unwrap();
    read_settled(&mut rt);
    assert_eq!(
        rt.state.qr.opened.as_ref().unwrap().found,
        vec!["opened".to_owned()]
    );
}

#[test]
fn paste_image_reads_the_clipboard_image() {
    let board = rune::clipboard::memory();
    let mut rt = scene("qr-read-empty");
    rt.use_clipboard(&board);

    click(&mut rt, "qr-paste");
    wait_for(&mut rt, |s| s.qr.read_note.is_some());
    assert_eq!(
        rt.state.qr.read_note.as_deref(),
        Some("There is no image on the clipboard.")
    );

    let image = ClipboardImage::from_png(png_of("pasted", 300)).unwrap();
    board.set_content(ClipboardContent::default().with_image(image));
    click(&mut rt, "qr-paste");
    wait_for(&mut rt, |s| s.qr.opened.is_some());
    let opened = rt.state.qr.opened.as_ref().unwrap();
    assert_eq!(opened.name, "Pasted image");
    assert_eq!(opened.found, vec!["pasted".to_owned()]);
    assert!(rt.state.qr.read_note.is_none());
}

#[test]
fn ctrl_v_with_an_image_on_make_switches_to_read() {
    let board = rune::clipboard::memory();
    let image = ClipboardImage::from_png(png_of("shortcut", 300)).unwrap();
    board.set_content(ClipboardContent::default().with_image(image));
    let mut rt = page();
    rt.use_clipboard(&board);
    press(
        &mut rt,
        Key::Text("v".into()),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    wait_for(&mut rt, |s| s.qr.opened.is_some());
    assert_eq!(rt.state.qr.mode, Mode::Read);
    assert_eq!(
        rt.state.qr.opened.as_ref().unwrap().found,
        vec!["shortcut".to_owned()]
    );
}

#[test]
fn keyboard_only() {
    let mut rt = page();
    tab_to(&mut rt, "input");
    rt.key(rune::KeyEvent {
        key: Key::Text("tab-typed".into()),
        mods: Mods::default(),
    });
    rt.frame(0.016);
    assert!(rt.state.qr.made.is_some());
    tab_to(&mut rt, "qr-level-medium");
    press(&mut rt, Key::Right, Mods::default());
    assert_eq!(rt.state.qr.level, Level::Quartile);
    tab_to(&mut rt, "qr-size-trigger");
    press(&mut rt, Key::Down, Mods::default());
    assert_eq!(rt.state.qr.size, 1024);
    tab_to(&mut rt, "qr-mode-make");
    press(&mut rt, Key::Right, Mods::default());
    assert_eq!(rt.state.qr.mode, Mode::Read);
    tab_to(&mut rt, "qr-open");
    press(&mut rt, Key::Enter, Mods::default());
    assert!(rt.file_dialog().is_some());
}
