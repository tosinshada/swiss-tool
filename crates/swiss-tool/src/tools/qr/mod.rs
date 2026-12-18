//! The QR code tool: Make draws a code as the user types and exports it as an image, PNG or SVG;
//! Read finds and decodes codes in an opened, dropped or pasted image.
//!
//! Making is quick, so it runs on the UI thread. Reading decodes the image (scaled to at most
//! 2,000 pixels on the longest side) and searches it on a worker through [`Latest`]. Nothing is
//! saved except by Save, and decoded links are never opened.

mod view;

pub use view::page;

use std::path::{Path, PathBuf};
use std::time::Duration;

use rune::image::{ImageLimits, Pixels, raster_rgba_contain};
use rune::{
    ClipboardContent, FileDialogOptions, ImageCache, Latest, LiveRegion, TextEdit, Tx, Waker,
};
use rune_kit::SelectState;
use swiss_core::qr::{self, Code, Level, Margin};

use crate::State;

/// How long a Copy button says Copied.
const COPIED_FOR: f64 = 2.0;

pub const SIZES: [usize; 3] = [256, 512, 1024];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Make,
    Read,
}

/// The code made from the content.
pub struct Made {
    pub code: Code,
    /// One pixel per module, with the margin, drawn with nearest filtering.
    pub preview: Pixels,
}

/// An image that was read.
pub struct Opened {
    pub name: String,
    /// The image as read, at most 2,000 pixels on the longest side.
    pub preview: Pixels,
    pub found: Vec<String>,
}

enum ReadJob {
    Path(PathBuf),
    Bytes { name: String, bytes: Vec<u8> },
}

struct ReadDone {
    name: String,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    found: Vec<String>,
}

pub struct Qr {
    pub mode: Mode,
    pub content: TextEdit,
    pub level: Level,
    pub size: usize,
    pub margin: Margin,
    pub made: Option<Made>,
    /// Why there is no code for the content.
    pub make_error: Option<String>,
    pub copied: Option<f64>,
    /// What the last Save did.
    pub save_note: Option<String>,
    pub size_picker: SelectState,
    pub margin_picker: SelectState,
    pub opened: Option<Opened>,
    /// An image that could not be read; what was open stays.
    pub read_error: Option<String>,
    /// A quieter note: several files dropped, no image on the clipboard.
    pub read_note: Option<String>,
    pub read_copied: Option<(usize, f64)>,
    pub drop_hover: bool,
    reads: Latest<Result<ReadDone, String>>,
    images: Option<ImageCache>,
}

impl Default for Qr {
    fn default() -> Self {
        Qr {
            mode: Mode::Make,
            content: TextEdit::default(),
            level: Level::Medium,
            size: 512,
            margin: Margin::Four,
            made: None,
            make_error: None,
            copied: None,
            save_note: None,
            size_picker: SelectState::default(),
            margin_picker: SelectState::default(),
            opened: None,
            read_error: None,
            read_note: None,
            read_copied: None,
            drop_hover: false,
            reads: Latest::default(),
            images: None,
        }
    }
}

/// Decodes and searches an image on the worker.
fn read_job(job: ReadJob) -> Result<ReadDone, String> {
    let (name, bytes) = match job {
        ReadJob::Path(path) => {
            let name = file_name(&path);
            match std::fs::metadata(&path) {
                Ok(meta) if meta.len() > qr::READ_MAX_BYTES as u64 => {
                    return Err(qr::ImageError::TooLarge.to_string());
                }
                Ok(_) => {}
                Err(_) => return Err(unreadable(&name)),
            }
            let bytes = std::fs::read(&path).map_err(|_| unreadable(&name))?;
            (name, bytes)
        }
        ReadJob::Bytes { name, bytes } => (name, bytes),
    };
    qr::check_image(&bytes).map_err(|e| e.to_string())?;
    let side = qr::READ_MAX_SIDE as u32;
    let limits = ImageLimits::new()
        .with_max_source_side(65_535)
        .with_max_source_pixels(qr::READ_MAX_PIXELS)
        .with_max_source_alloc(qr::READ_MAX_PIXELS * 4);
    let (width, height, rgba) = raster_rgba_contain(&bytes, side, side, limits)
        .map_err(|_| format!("{name} could not be read. The file may be damaged."))?;
    let found = qr::read(&qr::grey_from_rgba(&rgba), width as usize, height as usize);
    Ok(ReadDone {
        name,
        width,
        height,
        rgba,
        found,
    })
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn unreadable(name: &str) -> String {
    format!("{name} could not be read. It may be open in another program.")
}

/// Greyscale pixels as opaque RGBA.
fn rgba_from_grey(grey: &[u8]) -> Vec<u8> {
    grey.iter().flat_map(|&g| [g, g, g, 255]).collect()
}

/// "47 characters".
pub fn character_count(text: &str) -> String {
    match text.chars().count() {
        1 => "1 character".to_owned(),
        n => format!("{n} characters"),
    }
}

/// What a read says.
pub fn found_message(found: usize) -> String {
    match found {
        0 => "No QR code was found. Try cropping closer to the code or using a sharper image."
            .to_owned(),
        1 => "Found 1 QR code.".to_owned(),
        n => format!("Found {n} QR codes."),
    }
}

impl Qr {
    pub fn setup(&mut self, waker: Waker) {
        self.reads.set_waker(waker.clone());
        self.images = Some(ImageCache::new(waker));
    }

    pub fn is_reading(&self) -> bool {
        self.reads.is_busy()
    }

    /// Makes the code again from the content and options. Returns a new error to announce.
    pub fn remake(&mut self) -> Option<String> {
        let before = self.make_error.clone();
        self.copied = None;
        self.save_note = None;
        let text = self.content.text.clone();
        if text.is_empty() {
            self.made = None;
            self.make_error = None;
            return None;
        }
        match qr::make(&text, self.level) {
            Ok(code) => {
                let side = code.width() + 2 * self.margin.modules();
                let grey = qr::raster(&code, side, self.margin);
                let preview = Pixels::from_rgba(side as u32, side as u32, rgba_from_grey(&grey));
                self.made = Some(Made { code, preview });
                self.make_error = None;
            }
            Err(err) => {
                self.made = None;
                self.make_error = Some(err.to_string());
            }
        }
        (self.make_error != before)
            .then(|| self.make_error.clone())
            .flatten()
    }

    pub fn set_text(&mut self, text: &str) {
        self.content.replace_text(text);
        self.remake();
    }

    pub fn set_level(&mut self, level: Level) -> Option<String> {
        self.level = level;
        self.remake()
    }

    pub fn set_size(&mut self, size: usize) {
        if SIZES.contains(&size) {
            self.size = size;
            self.remake();
        }
    }

    pub fn set_margin(&mut self, margin: Margin) {
        self.margin = margin;
        self.remake();
    }

    /// The code at the chosen size, as greyscale.
    pub fn export_grey(&self) -> Option<Vec<u8>> {
        let made = self.made.as_ref()?;
        Some(qr::raster(&made.code, self.size, self.margin))
    }

    pub fn png_bytes(&self) -> Option<Vec<u8>> {
        let grey = self.export_grey()?;
        let size = self.size as u32;
        rune::image::encode_png_rgba8(size, size, &rgba_from_grey(&grey)).ok()
    }

    pub fn svg_text(&self) -> Option<String> {
        Some(qr::svg(&self.made.as_ref()?.code, self.size, self.margin))
    }

    /// Lands a read. Returns whether anything changed.
    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(result) = self.reads.take() {
            let (message, region) = self.settle(result);
            tx.announce(message, region);
            changed = true;
        }
        if self.copied.is_some_and(|until| clock >= until) {
            self.copied = None;
            changed = true;
        }
        if self.read_copied.is_some_and(|(_, until)| clock >= until) {
            self.read_copied = None;
            changed = true;
        }
        changed
    }

    fn settle(&mut self, result: Result<ReadDone, String>) -> (String, LiveRegion) {
        match result {
            Ok(done) => {
                let message = found_message(done.found.len());
                self.read_error = None;
                self.read_copied = None;
                self.opened = Some(Opened {
                    name: done.name,
                    preview: Pixels::from_rgba(done.width, done.height, done.rgba),
                    found: done.found,
                });
                (message, LiveRegion::Polite)
            }
            Err(message) => {
                self.read_error = Some(message.clone());
                (message, LiveRegion::Assertive)
            }
        }
    }

    fn start_read(&mut self, job: ReadJob) {
        self.mode = Mode::Read;
        self.read_error = None;
        self.read_note = None;
        self.reads.request(job, read_job);
    }

    pub fn load_path(&mut self, path: &Path) {
        self.start_read(ReadJob::Path(path.to_path_buf()));
    }

    /// Reads `bytes` at once rather than on the worker, for scenes and tests.
    pub fn read_now(&mut self, name: &str, bytes: Vec<u8>) {
        self.mode = Mode::Read;
        let result = read_job(ReadJob::Bytes {
            name: name.to_owned(),
            bytes,
        });
        self.settle(result);
    }

    /// Takes dropped files: the first one. Dropping in Make switches to Read.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        self.drop_hover = false;
        let Some(first) = paths.first() else { return };
        self.load_path(first);
        if paths.len() > 1 {
            self.read_note =
                Some("Only one image is read at a time. The first one was used.".into());
        }
    }

    /// Takes an image handed over by smart paste: Read, with the image opened.
    pub fn receive(&mut self, handoff: crate::handoff::Handoff) {
        if let crate::handoff::Handoff::Image(png) = handoff {
            self.mode = Mode::Read;
            self.start_read(ReadJob::Bytes {
                name: "Pasted image".into(),
                bytes: png.to_vec(),
            });
        }
    }

    /// Takes what was pasted: an image is read; without one, Read says so.
    pub fn paste(&mut self, content: &ClipboardContent) {
        match content.image() {
            Some(image) => self.start_read(ReadJob::Bytes {
                name: "Pasted image".into(),
                bytes: image.png().to_vec(),
            }),
            None if self.mode == Mode::Read => {
                self.read_note = Some("There is no image on the clipboard.".into());
            }
            None => {}
        }
    }
}

// Handlers for the page's controls.

pub fn set_mode(s: &mut State, i: usize, _tx: &mut Tx) {
    s.qr.mode = if i == 0 { Mode::Make } else { Mode::Read };
}

pub fn content_changed(s: &mut State, tx: &mut Tx) {
    if let Some(error) = s.qr.remake() {
        tx.announce(error, LiveRegion::Polite);
    }
}

pub fn pick_level(s: &mut State, i: usize, tx: &mut Tx) {
    if let Some(error) = s.qr.set_level(Level::ALL[i]) {
        tx.announce(error, LiveRegion::Polite);
    }
}

pub fn copy_image(s: &mut State, tx: &mut Tx) {
    let (Some(grey), Some(images)) = (s.qr.export_grey(), &s.qr.images) else {
        return;
    };
    let size = s.qr.size as u32;
    let image = images.rgba(size, size, rgba_from_grey(&grey));
    // Raw pixels are ready at once; waiting keeps Copy from reporting "still decoding".
    let _ = image.wait();
    tx.copy_image_then(&image, |s: &mut State, result, tx: &mut Tx| match result {
        Ok(()) => {
            s.qr.copied = Some(tx.clock() + COPIED_FOR);
            tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
            tx.announce("Copied", LiveRegion::Polite);
        }
        Err(_) => {
            s.qr.save_note = Some("The image could not be copied.".into());
            tx.announce("The image could not be copied.", LiveRegion::Assertive);
        }
    });
}

fn save(s: &mut State, tx: &mut Tx, extension: &'static str) {
    if s.qr.made.is_none() {
        return;
    }
    let options = FileDialogOptions {
        title: format!("Save the QR code as {}", extension.to_uppercase()),
        file_name: Some(format!("qr-code.{extension}")),
        add_to_recent: false,
        ..Default::default()
    }
    .filter(format!("{} image", extension.to_uppercase()), &[extension])
    .filter("All files", &["*"]);
    tx.save_file(options, move |s: &mut State, result, tx: &mut Tx| {
        let path = match result {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(_) => {
                s.qr.save_note = Some("The save dialog could not be opened.".into());
                return;
            }
        };
        let bytes = match extension {
            "png" => s.qr.png_bytes(),
            _ => s.qr.svg_text().map(String::into_bytes),
        };
        let name = file_name(&path);
        let message = match bytes.map(|b| std::fs::write(&path, b)) {
            Some(Ok(())) => format!("Saved as {name}."),
            _ => format!("Could not save {name}. Check the folder can be written to."),
        };
        s.qr.save_note = Some(message.clone());
        tx.announce(message, LiveRegion::Polite);
    });
}

pub fn save_png(s: &mut State, tx: &mut Tx) {
    save(s, tx, "png");
}

pub fn save_svg(s: &mut State, tx: &mut Tx) {
    save(s, tx, "svg");
}

pub fn open_image(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Open an image".into(),
        add_to_recent: false,
        ..Default::default()
    }
    .filter("Images", &["png", "jpg", "jpeg", "gif", "webp"])
    .filter("All files", &["*"]);
    tx.open_file(
        options,
        |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => s.qr.load_path(&path),
            Ok(None) => {}
            Err(_) => s.qr.read_error = Some("The file picker could not be opened.".into()),
        },
    );
}

/// Paste image reads the clipboard directly, as Base64's Paste does. Ctrl+V outside a text
/// field arrives at the app root's paste handler instead.
pub fn paste_image(s: &mut State, tx: &mut Tx) {
    s.qr.read_note = None;
    tx.read_clipboard(|s: &mut State, content: &ClipboardContent, _tx: &mut Tx| {
        s.qr.mode = Mode::Read;
        s.qr.paste(content);
    });
}

pub fn copy_result(i: usize) -> impl Fn(&mut State, &mut Tx) + Clone + 'static {
    move |s: &mut State, tx: &mut Tx| {
        let Some(text) = s.qr.opened.as_ref().and_then(|o| o.found.get(i)).cloned() else {
            return;
        };
        tx.copy_then(text, move |s: &mut State, result, tx: &mut Tx| {
            if result.is_ok() {
                s.qr.read_copied = Some((i, tx.clock() + COPIED_FOR));
                tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
                tx.announce("Copied", LiveRegion::Polite);
            }
        });
    }
}

#[cfg(test)]
mod tests;
