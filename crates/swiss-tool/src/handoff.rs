//! Opening a tool with content already in it, as smart paste on Home does.

use std::sync::Arc;

pub use swiss_core::paste::Target;

/// What a tool receives when it is opened with content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Handoff {
    Text {
        text: String,
        target: Target,
    },
    /// A PNG, as pasted images arrive.
    Image(Arc<[u8]>),
}

impl Handoff {
    pub fn text(text: impl Into<String>) -> Handoff {
        Handoff::Text {
            text: text.into(),
            target: Target::Input,
        }
    }
}
