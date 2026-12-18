//! The certificate viewer: open PEM, DER and PKCS#12 files from a picker, a drop or the
//! clipboard, and show the chain and the selected certificate's details.
//!
//! Files are read and opened on a worker through [`Latest`]. A `.pfx` password lives only in the
//! dialog's secure field, which wipes it, and in a `Zeroizing` copy that goes to the worker and
//! is dropped once the file has opened or failed. Nothing is saved to disk.

mod view;

pub use view::page;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use rune::{ClipboardContent, FileDialogOptions, Latest, LiveRegion, TextEdit, Tx, Waker};
use swiss_core::certificate::{self as cert, Details, Link, OpenError, Opened};
use zeroize::Zeroizing;

use crate::State;

/// How long a Copy button says Copied.
const COPIED_FOR: f64 = 2.0;

/// The name shown for a pasted certificate.
pub const PASTED: &str = "Pasted PEM";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fingerprint {
    Sha256,
    Sha1,
}

/// A source that opened.
#[derive(Clone, Debug)]
pub struct OpenFile {
    pub name: String,
    pub size: usize,
    pub opened: Opened,
    /// Chain order, root first, then leftovers.
    pub links: Vec<Link>,
    /// Details by index into `opened.certificates`.
    pub details: Vec<Details>,
}

impl OpenFile {
    fn new(name: String, size: usize, opened: Opened) -> Option<OpenFile> {
        let details = opened
            .certificates
            .iter()
            .map(|der| cert::details(der))
            .collect::<Option<Vec<_>>>()?;
        Some(OpenFile {
            name,
            size,
            links: cert::chain(&opened.certificates),
            opened,
            details,
        })
    }

    /// "4.1 KB · chain of 3 certificates · includes a private key, which is not shown".
    pub fn summary(&self) -> String {
        let n = self.links.len();
        let count = match n {
            1 => "1 certificate".to_owned(),
            _ if self.links.iter().all(|l| l.in_chain) => format!("chain of {n} certificates"),
            _ => format!("{n} certificates"),
        };
        let mut parts = vec![size_text(self.size), count];
        if self.opened.has_private_key {
            parts.push("includes a private key, which is not shown".to_owned());
        }
        parts.join(" · ")
    }
}

/// "812 bytes", "4.1 KB", "2.3 MB".
pub fn size_text(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} {}", if bytes == 1 { "byte" } else { "bytes" })
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{:.1} MB", b / (KB * KB))
    }
}

/// A `.pfx` waiting for its password.
#[derive(Clone, Debug)]
pub struct Locked {
    pub name: String,
    pub bytes: Arc<[u8]>,
}

/// What the worker was asked to do.
enum Job {
    Read(PathBuf),
    Unlock {
        locked: Locked,
        password: Zeroizing<String>,
    },
    Text(String),
}

/// What came back.
enum Landed {
    Opened(OpenFile),
    NeedsPassword(Locked),
    WrongPassword,
    Failed(String),
}

pub struct Certificate {
    pub file: Option<OpenFile>,
    /// Position in `file.links` of the certificate shown.
    pub selected: usize,
    /// All extensions are listed rather than the summary.
    pub show_all: bool,
    /// Shown under the buttons and announced: a file that didn't open.
    pub error: Option<String>,
    /// A quieter note: several files dropped, no PEM on the clipboard.
    pub note: Option<String>,
    pub drop_hover: bool,
    pub copied: Option<(Fingerprint, f64)>,
    /// The `.pfx` the password dialog is for.
    pub locked: Option<Locked>,
    pub password: TextEdit,
    /// The dialog's message after a wrong password.
    pub password_error: Option<String>,
    jobs: Latest<Landed>,
}

impl Default for Certificate {
    fn default() -> Self {
        let mut password = TextEdit::default();
        password.set_secure(true);
        Certificate {
            file: None,
            selected: 0,
            show_all: false,
            error: None,
            note: None,
            drop_hover: false,
            copied: None,
            locked: None,
            password,
            password_error: None,
            jobs: Latest::default(),
        }
    }
}

/// Reads and opens on the worker.
fn work(job: Job) -> Landed {
    match job {
        Job::Read(path) => {
            let name = file_name(&path);
            match std::fs::metadata(&path) {
                Ok(meta) if meta.len() > cert::MAX_BYTES as u64 => {
                    return Landed::Failed(OpenError::TooLarge.to_string());
                }
                Ok(_) => {}
                Err(_) => return Landed::Failed(unreadable(&name)),
            }
            match std::fs::read(&path) {
                Ok(bytes) => land(name, bytes.into(), None),
                Err(_) => Landed::Failed(unreadable(&name)),
            }
        }
        Job::Unlock { locked, password } => {
            let Locked { name, bytes } = locked;
            land(name, bytes, Some(&password))
        }
        Job::Text(text) => land(PASTED.to_owned(), text.into_bytes().into(), None),
    }
}

fn land(name: String, bytes: Arc<[u8]>, password: Option<&str>) -> Landed {
    match cert::open(&bytes, password) {
        Ok(opened) => match OpenFile::new(name, bytes.len(), opened) {
            Some(file) => Landed::Opened(file),
            None => Landed::Failed(OpenError::NotACertificate.to_string()),
        },
        Err(OpenError::NeedsPassword) => Landed::NeedsPassword(Locked { name, bytes }),
        Err(OpenError::WrongPassword) => Landed::WrongPassword,
        Err(err) => Landed::Failed(err.to_string()),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn unreadable(name: &str) -> String {
    format!("{name} could not be read. It may be open in another program.")
}

impl Certificate {
    pub fn setup(&mut self, waker: Waker) {
        self.jobs.set_waker(waker);
    }

    pub fn is_working(&self) -> bool {
        self.jobs.is_busy()
    }

    /// Lands worker results. Returns whether anything changed.
    pub fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(landed) = self.jobs.take() {
            let (message, region) = self.settle(landed);
            tx.announce(message, region);
            changed = true;
        }
        if self.copied.is_some_and(|(_, until)| clock >= until) {
            self.copied = None;
            changed = true;
        }
        changed
    }

    /// Applies a result, returning what to announce.
    fn settle(&mut self, landed: Landed) -> (String, LiveRegion) {
        match landed {
            Landed::Opened(file) => {
                self.selected = cert::end_position(&file.links);
                self.show_all = false;
                self.copied = None;
                self.error = None;
                self.close_password();
                let message = format!("Opened {}. {}", file.name, file.summary());
                self.file = Some(file);
                (message, LiveRegion::Polite)
            }
            Landed::NeedsPassword(locked) => {
                let message = format!("{} needs a password.", locked.name);
                self.locked = Some(locked);
                self.password_error = None;
                self.password.replace_text("");
                (message, LiveRegion::Polite)
            }
            Landed::WrongPassword => {
                let message = OpenError::WrongPassword.to_string();
                self.password_error = Some(message.clone());
                (message, LiveRegion::Assertive)
            }
            Landed::Failed(message) => {
                self.error = Some(message.clone());
                (message, LiveRegion::Assertive)
            }
        }
    }

    /// Opens `bytes` at once rather than on the worker, for scenes and tests.
    pub fn open_now(&mut self, name: &str, bytes: &[u8], password: Option<&str>) {
        let landed = land(name.to_owned(), bytes.into(), password);
        self.settle(landed);
    }

    /// Starts reading `path`. What is open stays until the new file opens.
    pub fn load_path(&mut self, path: &Path) {
        self.error = None;
        self.note = None;
        self.jobs.request(Job::Read(path.to_path_buf()), work);
    }

    /// Takes dropped files: the first one.
    pub fn drop_files(&mut self, paths: &[PathBuf]) {
        self.drop_hover = false;
        let Some(first) = paths.first() else { return };
        self.load_path(first);
        if paths.len() > 1 {
            self.note = Some("Only one file is used at a time. The first one was opened.".into());
        }
    }

    /// Takes a PEM certificate handed over by smart paste.
    pub fn receive(&mut self, handoff: crate::handoff::Handoff) {
        if let crate::handoff::Handoff::Text { text, .. } = handoff {
            self.paste_text(&text);
        }
    }

    /// Opens pasted text, or says there is no PEM certificate in it.
    pub fn paste_text(&mut self, text: &str) {
        self.error = None;
        self.note = None;
        if cert::has_pem_certificate(text) {
            self.jobs.request(Job::Text(text.to_owned()), work);
        } else {
            self.note = Some("There is no PEM certificate on the clipboard.".into());
        }
    }

    /// Tries the password in the dialog.
    pub fn unlock(&mut self) {
        let Some(locked) = self.locked.clone() else {
            return;
        };
        let password = Zeroizing::new(self.password.text.clone());
        self.password_error = None;
        self.jobs.request(Job::Unlock { locked, password }, work);
    }

    /// [`Self::unlock`] at once rather than on the worker, for scenes and tests.
    pub fn unlock_now(&mut self) {
        let Some(locked) = self.locked.clone() else {
            return;
        };
        let password = Zeroizing::new(self.password.text.clone());
        let landed = land(locked.name, locked.bytes, Some(&password));
        self.settle(landed);
    }

    /// Closes the password dialog and wipes the password. What was open stays.
    pub fn close_password(&mut self) {
        self.locked = None;
        self.password_error = None;
        self.password.replace_text("");
        self.password.set_revealed(false);
    }

    /// Back to the empty state.
    pub fn close(&mut self) {
        self.file = None;
        self.selected = 0;
        self.show_all = false;
        self.copied = None;
        self.error = None;
        self.note = None;
    }

    pub fn select(&mut self, position: usize) {
        if self.file.as_ref().is_some_and(|f| position < f.links.len()) {
            self.selected = position;
            self.copied = None;
        }
    }

    /// The certificate shown.
    pub fn shown(&self) -> Option<(&Link, &Details)> {
        let file = self.file.as_ref()?;
        let link = file.links.get(self.selected)?;
        Some((link, &file.details[link.index]))
    }
}

// Handlers for the page's controls.

pub fn choose_file(_: &mut State, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Open a certificate".into(),
        add_to_recent: false,
        ..Default::default()
    }
    .filter("Certificates", &["pem", "crt", "cer", "der", "pfx", "p12"])
    .filter("All files", &["*"]);
    tx.open_file(
        options,
        |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => s.certificate.load_path(&path),
            Ok(None) => {}
            Err(_) => s.certificate.error = Some("The file picker could not be opened.".into()),
        },
    );
}

pub fn paste(_: &mut State, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut State, content: &ClipboardContent, tx: &mut Tx| {
        s.certificate.paste_text(content.text());
        if let Some(note) = &s.certificate.note {
            tx.announce(note.clone(), LiveRegion::Polite);
        }
    });
}

pub fn copy(which: Fingerprint) -> impl Fn(&mut State, &mut Tx) + Clone + 'static {
    move |s: &mut State, tx: &mut Tx| {
        let Some((_, details)) = s.certificate.shown() else {
            return;
        };
        let text = match which {
            Fingerprint::Sha256 => details.sha256.clone(),
            Fingerprint::Sha1 => details.sha1.clone(),
        };
        tx.copy_then(text, move |s: &mut State, result, tx: &mut Tx| {
            if result.is_ok() {
                s.certificate.copied = Some((which, tx.clock() + COPIED_FOR));
                tx.wake_after(Duration::from_secs_f64(COPIED_FOR));
                tx.announce("Copied", LiveRegion::Polite);
            }
        });
    }
}

pub fn toggle_password_shown(s: &mut State) {
    let shown = s.certificate.password.is_revealed();
    s.certificate.password.set_revealed(!shown);
}

#[cfg(test)]
mod tests;
