//! Copying private material: the "Clear copied secrets" setting and the one way tools copy a
//! private key, password or secret.
//!
//! Every secret goes through Rune's `Tx::copy_secret`, which keeps the copy out of Windows
//! clipboard history and cloud sync and empties the clipboard after the delay if it still holds
//! the copy. Public material (a public key, a token, a fingerprint) is copied with `copy_then`.

use std::time::Duration;

use rune::{SecretCopy, Tx};

/// How long a copied secret stays on the clipboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClearAfter {
    TenSeconds,
    #[default]
    ThirtySeconds,
    TwoMinutes,
    /// Kept out of clipboard history, but left on the clipboard until something replaces it.
    Never,
}

impl ClearAfter {
    pub const ALL: [ClearAfter; 4] = [
        ClearAfter::TenSeconds,
        ClearAfter::ThirtySeconds,
        ClearAfter::TwoMinutes,
        ClearAfter::Never,
    ];

    /// The identifier saved in settings.
    pub fn id(self) -> &'static str {
        match self {
            ClearAfter::TenSeconds => "10s",
            ClearAfter::ThirtySeconds => "30s",
            ClearAfter::TwoMinutes => "2m",
            ClearAfter::Never => "never",
        }
    }

    pub fn from_id(id: &str) -> Option<ClearAfter> {
        ClearAfter::ALL.into_iter().find(|c| c.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            ClearAfter::TenSeconds => "After 10 seconds",
            ClearAfter::ThirtySeconds => "After 30 seconds",
            ClearAfter::TwoMinutes => "After 2 minutes",
            ClearAfter::Never => "Never",
        }
    }

    /// The delay given to Rune. Never is the longest possible delay: Rune arms no alarm for a
    /// time it cannot represent, so the copy is held (and kept out of history) until replaced.
    pub fn delay(self) -> Duration {
        match self {
            ClearAfter::TenSeconds => Duration::from_secs(10),
            ClearAfter::ThirtySeconds => Duration::from_secs(30),
            ClearAfter::TwoMinutes => Duration::from_secs(120),
            ClearAfter::Never => Duration::MAX,
        }
    }

    /// The end of a sentence after "Copied.": how long it stays.
    pub fn sentence(self) -> &'static str {
        match self {
            ClearAfter::TenSeconds => "The clipboard is emptied after 10 seconds.",
            ClearAfter::ThirtySeconds => "The clipboard is emptied after 30 seconds.",
            ClearAfter::TwoMinutes => "The clipboard is emptied after 2 minutes.",
            ClearAfter::Never => "It stays on the clipboard until you copy something else.",
        }
    }
}

/// Copies private material with the chosen setting. Keep the handle to show Copied while it
/// holds.
pub fn copy_secret(tx: &mut Tx, text: impl Into<String>, setting: ClearAfter) -> SecretCopy {
    tx.copy_secret(text.into(), setting.delay())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use rune::{Env, Runtime, SecretState, col};

    use super::*;

    #[test]
    fn ids_round_trip_and_default_is_thirty_seconds() {
        for c in ClearAfter::ALL {
            assert_eq!(ClearAfter::from_id(c.id()), Some(c));
        }
        assert_eq!(ClearAfter::from_id("5m"), None);
        assert_eq!(ClearAfter::default(), ClearAfter::ThirtySeconds);
    }

    fn runtime(board: &rune::clipboard::MemoryClipboard) -> Runtime<Option<SecretCopy>> {
        fn view(_: &Option<SecretCopy>, _: &mut rune::Cx<Option<SecretCopy>>) -> rune::El {
            col()
        }
        let mut rt = Runtime::new(None, view, (100.0, 100.0), Env::new(false, 1.0));
        rt.use_clipboard(board);
        rt.frame(0.0);
        rt
    }

    fn wait_for(copy: &SecretCopy, state: SecretState) {
        let start = Instant::now();
        while copy.state() != state {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{state:?} in time"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_secret_is_held_then_cleared_after_the_delay() {
        let board = rune::clipboard::memory();
        let mut rt = runtime(&board);
        rt.update(|s, tx| {
            *s = Some(tx.copy_secret("hunter2".to_owned(), Duration::from_millis(50)))
        });
        let copy = rt.state.clone().unwrap();
        assert_eq!(copy.state(), SecretState::Holding);
        assert_eq!(board.text().as_deref().map(String::as_str), Some("hunter2"));
        wait_for(&copy, SecretState::Cleared);
        assert_eq!(board.text(), None);
    }

    #[test]
    fn never_holds_until_replaced() {
        let board = rune::clipboard::memory();
        let mut rt = runtime(&board);
        rt.update(|s, tx| *s = Some(copy_secret(tx, "hunter2", ClearAfter::Never)));
        let copy = rt.state.clone().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(copy.state(), SecretState::Holding);
        assert_eq!(board.text().as_deref().map(String::as_str), Some("hunter2"));
        rt.update(|_, tx| tx.copy("something else"));
        wait_for(&copy, SecretState::Replaced);
    }
}
