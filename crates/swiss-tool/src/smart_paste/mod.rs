//! Smart paste on Home: what was pasted, held only while Home is shown, and the tools for it.

use std::sync::Arc;

use rune::{ClipboardContent, LiveRegion, Tx};
use swiss_core::paste::{self, Input, Suggestions};
use zeroize::Zeroizing;

use crate::State;
use crate::handoff::Handoff;

pub const EMPTY: &str = "The clipboard is empty";

/// What was pasted. Never saved, and dropped when Home is left.
pub enum Pasted {
    Text(Zeroizing<String>),
    Image { png: Arc<[u8]>, size: (u32, u32) },
}

impl Pasted {
    fn input(&self) -> Input<'_> {
        match self {
            Pasted::Text(text) => Input::Text(text),
            Pasted::Image { size, .. } => Input::Image {
                width: size.0,
                height: size.1,
            },
        }
    }
}

#[derive(Default)]
pub struct SmartPaste {
    pub pasted: Option<Pasted>,
    pub suggestions: Suggestions,
    /// The last paste found nothing on the clipboard.
    pub empty: bool,
}

impl SmartPaste {
    /// "671 characters from the clipboard".
    pub fn summary(&self) -> Option<String> {
        self.pasted.as_ref().map(|p| paste::summary(&p.input()))
    }

    /// Takes what the clipboard held. An empty clipboard keeps the earlier paste.
    pub fn take(&mut self, content: &ClipboardContent, tx: &mut Tx) {
        let pasted = if !content.text().is_empty() {
            Pasted::Text(Zeroizing::new(content.text().to_owned()))
        } else if let Some(image) = content.image() {
            Pasted::Image {
                png: image.png().into(),
                size: image.size(),
            }
        } else {
            self.empty = true;
            tx.announce(EMPTY, LiveRegion::Polite);
            return;
        };
        self.empty = false;
        self.suggestions = paste::suggest(&pasted.input());
        self.pasted = Some(pasted);
        let said = if self.suggestions.private_key {
            paste::PRIVATE_KEY.to_owned()
        } else {
            self.suggestions.announcement()
        };
        tx.announce(said, LiveRegion::Polite);
    }

    /// Shows `text` as pasted, without reading the clipboard: for scenes.
    pub fn show_for_scene(&mut self, text: &str) {
        let pasted = Pasted::Text(Zeroizing::new(text.to_owned()));
        self.suggestions = paste::suggest(&pasted.input());
        self.pasted = Some(pasted);
        self.empty = false;
    }

    /// Drops the paste and its suggestions.
    pub fn clear(&mut self) {
        *self = SmartPaste::default();
    }

    /// The content for suggestion `i`, as its tool receives it.
    fn handoff(&self, i: usize) -> Option<(&'static swiss_core::catalog::Tool, Handoff)> {
        let suggestion = self.suggestions.items.get(i)?;
        let handoff = match self.pasted.as_ref()? {
            Pasted::Text(text) => Handoff::Text {
                text: text.to_string(),
                target: suggestion.target,
            },
            Pasted::Image { png, .. } => Handoff::Image(png.clone()),
        };
        Some((suggestion.tool, handoff))
    }
}

// Handlers for the area's controls.

pub fn paste(_: &mut State, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut State, content: &ClipboardContent, tx: &mut Tx| {
        s.smart_paste.take(content, tx)
    });
}

/// Opens suggestion `i` with the pasted content. Leaving Home drops the paste.
pub fn open(s: &mut State, i: usize, tx: &mut Tx) {
    if let Some((tool, handoff)) = s.smart_paste.handoff(i) {
        s.open_with(tool, handoff, tx);
    }
}

#[cfg(test)]
mod tests;
