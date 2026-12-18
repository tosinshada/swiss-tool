//! The time claims: notes beside `iat`, `nbf` and `exp`, and whether the token is current.

use rune_json::Value;

use crate::when;

/// Seconds from 1 Jan 0001 to 31 Dec 9999: the dates this tool can show.
const DATE_RANGE: std::ops::RangeInclusive<i64> = -62_135_596_800..=253_402_300_799;

/// Whether a time claim is usable: `Some(Ok(secs))` for a number of seconds (fractions dropped),
/// `Some(Err(()))` for any other value, `None` when the claim is absent.
pub fn time_claim(payload: &Value, name: &str) -> Option<Result<i64, ()>> {
    let value = payload.get(name)?;
    let secs = match value {
        Value::Int(n) => Some(*n),
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Float(f) if f.is_finite() => Some(f.floor() as i64),
        _ => None,
    };
    Some(secs.filter(|s| DATE_RANGE.contains(s)).ok_or(()))
}

/// A note beside a time claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimNote {
    pub text: String,
    /// The token has expired: shown bold in the error colour.
    pub bad: bool,
}

/// The note beside `iat`, `nbf` or `exp` at time `now`; `None` for other claims.
pub fn claim_note(payload: &Value, name: &str, now: i64) -> Option<ClaimNote> {
    if !matches!(name, "iat" | "nbf" | "exp") {
        return None;
    }
    let note = |text: String, bad| Some(ClaimNote { text, bad });
    match time_claim(payload, name)? {
        Err(()) => note(format!("`{name}` should be a number of seconds"), false),
        Ok(secs) if name == "exp" && secs <= now => {
            note(format!("Expired {}", when::relative(secs, now)), true)
        }
        Ok(secs) if name == "exp" => note(format!("Expires {}", when::relative(secs, now)), false),
        Ok(secs) => note(
            format!("{} · {}", when::short(secs, now), when::relative(secs, now)),
            false,
        ),
    }
}

/// Whether the token is within its time limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    /// No limit is broken, or there are none.
    Current,
    Expired {
        at: i64,
    },
    NotYetValid {
        at: i64,
    },
}

pub fn validity(payload: &Value, now: i64) -> Validity {
    if let Some(Ok(exp)) = time_claim(payload, "exp")
        && exp <= now
    {
        return Validity::Expired { at: exp };
    }
    if let Some(Ok(nbf)) = time_claim(payload, "nbf")
        && nbf > now
    {
        return Validity::NotYetValid { at: nbf };
    }
    Validity::Current
}

impl Validity {
    /// The banner's title and sentence, when there is a banner.
    pub fn banner(self, now: i64) -> Option<(&'static str, String)> {
        match self {
            Validity::Current => None,
            Validity::Expired { at } => Some((
                "Expired",
                format!(
                    "This token expired {}, at {}.",
                    when::relative(at, now),
                    when::full(at)
                ),
            )),
            Validity::NotYetValid { at } => Some((
                "Not valid yet",
                format!(
                    "This token becomes valid {}, at {}.",
                    when::relative(at, now),
                    when::full(at)
                ),
            )),
        }
    }
}
