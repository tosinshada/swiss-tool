//! UUID v4, UUID v7 and ULID: making them, and reading any UUID or ULID back.

use jiff::Timestamp;

/// IDs per batch.
pub const COUNT: (u32, u32) = (1, 1000);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    V4,
    V7,
    Ulid,
}

impl Kind {
    pub fn is_uuid(self) -> bool {
        self != Kind::Ulid
    }
}

const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Makes `count` IDs at `now_ms`, with random bytes from `fill`. UUID v7 and ULID values are
/// strictly increasing within the batch (design decision 6).
pub fn generate_with(
    kind: Kind,
    count: usize,
    now_ms: u64,
    mut fill: impl FnMut(&mut [u8]),
) -> Vec<[u8; 16]> {
    let mut out = Vec::with_capacity(count);
    let mut ms = now_ms & 0xFFFF_FFFF_FFFF;
    let mut counter: u16 = 0;
    let mut ulid_random: u128 = 0;
    for i in 0..count {
        let mut b = [0u8; 16];
        fill(&mut b);
        match kind {
            Kind::V4 => {
                b[6] = (b[6] & 0x0F) | 0x40;
                b[8] = (b[8] & 0x3F) | 0x80;
            }
            Kind::V7 => {
                // A 12-bit counter in rand_a, seeded with its top bit clear (RFC 9562 method 1).
                let seed = u16::from_be_bytes([b[6], b[7]]) & 0x07FF;
                if i == 0 {
                    counter = seed;
                } else if counter == 0x0FFF {
                    ms += 1;
                    counter = seed;
                } else {
                    counter += 1;
                }
                b[..6].copy_from_slice(&ms.to_be_bytes()[2..]);
                b[6] = 0x70 | (counter >> 8) as u8;
                b[7] = counter as u8;
                b[8] = (b[8] & 0x3F) | 0x80;
            }
            Kind::Ulid => {
                const MAX: u128 = (1 << 80) - 1;
                let random = u128::from_be_bytes(b) & MAX;
                if i == 0 {
                    ulid_random = random;
                } else if ulid_random == MAX {
                    ms += 1;
                    ulid_random = random;
                } else {
                    ulid_random += 1;
                }
                b = ((u128::from(ms) << 80) | ulid_random).to_be_bytes();
            }
        }
        out.push(b);
    }
    out
}

/// Makes `count` IDs now, from the OS's cryptographic random source.
pub fn generate(kind: Kind, count: usize, now_ms: u64) -> Result<Vec<[u8; 16]>, getrandom::Error> {
    let mut failed = None;
    let ids = generate_with(kind, count, now_ms, |b| {
        if let Err(e) = getrandom::fill(b) {
            failed = Some(e);
        }
    });
    failed.map_or(Ok(ids), Err)
}

/// The text of an ID: a UUID in 8-4-4-4-12 form (or 32 digits), or a 26-character ULID.
pub fn format(id: &[u8; 16], kind: Kind, upper: bool, hyphens: bool) -> String {
    let mut s = match kind {
        Kind::Ulid => ulid_text(id),
        _ => {
            let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
            if hyphens {
                format!(
                    "{}-{}-{}-{}-{}",
                    &hex[..8],
                    &hex[8..12],
                    &hex[12..16],
                    &hex[16..20],
                    &hex[20..]
                )
            } else {
                hex
            }
        }
    };
    if upper {
        s.make_ascii_uppercase();
    } else {
        s.make_ascii_lowercase();
    }
    s
}

fn ulid_text(id: &[u8; 16]) -> String {
    let n = u128::from_be_bytes(*id);
    (0..26)
        .map(|i| CROCKFORD[((n >> (125 - i * 5)) & 0x1F) as usize] as char)
        .collect()
}

/// What an inspected ID is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inspected {
    /// "UUID", "ULID", "Nil UUID" or "Max UUID".
    pub kind: &'static str,
    pub canonical: String,
    /// UUIDs only.
    pub version: Option<u8>,
    /// UUIDs only: "RFC 9562", "NCS", "Microsoft" or "Reserved".
    pub variant: Option<&'static str>,
    /// When it was made, in Unix milliseconds, for v1, v6, v7 and ULID.
    pub made_ms: Option<i64>,
}

/// 100-nanosecond intervals from 15 October 1582 to 1 January 1970.
const GREGORIAN_TO_UNIX: u64 = 0x01B2_1DD2_1381_4000;

/// Reads a UUID (any case, hyphens, braces, `urn:uuid:`) or a ULID.
pub fn inspect(input: &str) -> Result<Inspected, String> {
    let trimmed = input.trim();
    let lead = input.len() - input.trim_start().len();
    let mut body = trimmed;
    let mut skipped = input[..lead].chars().count();
    if body.len() >= 9 && body[..9].eq_ignore_ascii_case("urn:uuid:") {
        body = &body[9..];
        skipped += 9;
    }
    if let Some(inner) = body.strip_prefix('{').and_then(|b| b.strip_suffix('}')) {
        body = inner;
        skipped += 1;
    }
    if body.is_empty() {
        return Err("Enter a UUID or a ULID.".into());
    }
    if body.chars().count() == 26 && body.chars().all(|c| crockford(c).is_some()) {
        return ulid(body);
    }
    let mut digits = String::with_capacity(32);
    for (i, c) in body.chars().enumerate() {
        if c == '-' {
            continue;
        }
        if !c.is_ascii_hexdigit() {
            return Err(format!(
                "Character {}, `{c}`, is not a hex digit.",
                skipped + i + 1
            ));
        }
        digits.push(c.to_ascii_lowercase());
    }
    if digits.len() != 32 {
        return Err(format!(
            "A UUID has 32 hex digits and this has {}.",
            digits.len()
        ));
    }
    let n = u128::from_str_radix(&digits, 16).map_err(|e| e.to_string())?;
    let b = n.to_be_bytes();
    let canonical = format(&b, Kind::V4, false, true);
    if n == 0 || n == u128::MAX {
        return Ok(Inspected {
            kind: if n == 0 { "Nil UUID" } else { "Max UUID" },
            canonical,
            version: None,
            variant: None,
            made_ms: None,
        });
    }
    let version = b[6] >> 4;
    let variant = match b[8] {
        v if v & 0x80 == 0 => "NCS",
        v if v & 0xC0 == 0x80 => "RFC 9562",
        v if v & 0xE0 == 0xC0 => "Microsoft",
        _ => "Reserved",
    };
    let made_ms = if variant != "RFC 9562" {
        None
    } else {
        let time_hi = u64::from(u16::from_be_bytes([b[6], b[7]]) & 0x0FFF);
        let gregorian =
            |ticks: u64| (ticks.wrapping_sub(GREGORIAN_TO_UNIX) as i64).div_euclid(10_000);
        match version {
            7 => Some((n >> 80) as i64),
            1 => {
                let low = u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
                let mid = u64::from(u16::from_be_bytes([b[4], b[5]]));
                Some(gregorian(time_hi << 48 | mid << 32 | low))
            }
            6 => {
                let high = u64::from(u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
                let mid = u64::from(u16::from_be_bytes([b[4], b[5]]));
                Some(gregorian(high << 28 | mid << 12 | time_hi))
            }
            _ => None,
        }
    };
    Ok(Inspected {
        kind: "UUID",
        canonical,
        version: Some(version),
        variant: Some(variant),
        made_ms,
    })
}

fn crockford(c: char) -> Option<u8> {
    let c = c.to_ascii_uppercase() as u8;
    CROCKFORD.iter().position(|&d| d == c).map(|i| i as u8)
}

fn ulid(body: &str) -> Result<Inspected, String> {
    let mut n: u128 = 0;
    for (i, c) in body.chars().enumerate() {
        let d = crockford(c).unwrap_or(0);
        if i == 0 && d > 7 {
            return Err("This ULID is too large: its first character must be 0 to 7.".into());
        }
        n = (n << 5) | u128::from(d);
    }
    Ok(Inspected {
        kind: "ULID",
        canonical: body.to_ascii_uppercase(),
        version: None,
        variant: None,
        made_ms: Some((n >> 80) as i64),
    })
}

/// "22 Feb 2022, 19:22:22 UTC", with milliseconds when there are any.
pub fn made_text(ms: i64) -> String {
    let Ok(at) = Timestamp::from_millisecond(ms) else {
        return "Out of range".into();
    };
    let utc = at.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let mut s = utc.strftime("%-d %b %Y, %H:%M:%S").to_string();
    let rest = ms.rem_euclid(1000);
    if rest != 0 {
        s.push_str(&format!(".{rest:03}"));
    }
    s.push_str(" UTC");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_797_532_200_000;

    fn real(kind: Kind, n: usize) -> Vec<String> {
        generate(kind, n, NOW)
            .unwrap()
            .iter()
            .map(|b| format(b, kind, kind == Kind::Ulid, true))
            .collect()
    }

    #[test]
    fn v4_format() {
        for id in real(Kind::V4, 50) {
            let b = id.as_bytes();
            assert_eq!(id.len(), 36);
            assert_eq!(b[14], b'4', "{id}");
            assert!(b"89ab".contains(&b[19]), "{id}");
            assert!(
                id.chars()
                    .all(|c| c == '-' || c.is_ascii_digit() || ('a'..='f').contains(&c))
            );
        }
        let b = generate(Kind::V4, 1, NOW).unwrap()[0];
        let s = format(&b, Kind::V4, true, false);
        assert_eq!(s.len(), 32);
        assert!(
            s.chars()
                .all(|c| c.is_ascii_digit() || ('A'..='F').contains(&c))
        );
    }

    #[test]
    fn v7_and_ulid_increase_in_a_batch() {
        for kind in [Kind::V7, Kind::Ulid] {
            let ids = real(kind, 1000);
            let mut sorted = ids.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted, ids, "{kind:?} strictly increasing");
        }
        for id in real(Kind::V7, 10) {
            assert_eq!(&id[14..15], "7");
            assert_eq!(inspect(&id).unwrap().made_ms, Some(NOW as i64));
        }
        for id in real(Kind::Ulid, 10) {
            assert_eq!(id.len(), 26);
            assert!(id.bytes().all(|c| CROCKFORD.contains(&c)));
            assert_eq!(inspect(&id).unwrap().made_ms, Some(NOW as i64));
        }
    }

    #[test]
    fn counter_overflow_moves_to_the_next_millisecond() {
        let ones = |b: &mut [u8]| b.fill(0xFF);
        let ids = generate_with(Kind::V7, 3000, NOW, ones);
        let ms = |b: &[u8; 16]| (u128::from_be_bytes(*b) >> 80) as u64;
        assert_eq!(ms(&ids[0]), NOW);
        assert_eq!(ms(&ids[2999]), NOW + 1);
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        let ids = generate_with(Kind::Ulid, 3, NOW, ones);
        assert_eq!(ms(&ids[0]), NOW);
        assert_eq!(ms(&ids[1]), NOW + 1, "all-ones random overflows at once");
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn rfc_9562_examples() {
        let v7 = inspect("017F22E2-79B0-7CC3-98C4-DC0C0C07398F").unwrap();
        assert_eq!(
            (v7.kind, v7.version, v7.variant),
            ("UUID", Some(7), Some("RFC 9562"))
        );
        assert_eq!(v7.canonical, "017f22e2-79b0-7cc3-98c4-dc0c0c07398f");
        assert_eq!(made_text(v7.made_ms.unwrap()), "22 Feb 2022, 19:22:22 UTC");
        for v in [
            "C232AB00-9414-11EC-B3C8-9F6BDECED846",
            "1EC9414C-232A-6B00-B3C8-9F6BDECED846",
        ] {
            let i = inspect(v).unwrap();
            assert_eq!(
                made_text(i.made_ms.unwrap()),
                "22 Feb 2022, 19:22:22 UTC",
                "{v}"
            );
        }
        let v4 = inspect("{919108F7-52D1-4320-9BAC-F847DB4148A8}").unwrap();
        assert_eq!(
            (v4.version, v4.variant, v4.made_ms),
            (Some(4), Some("RFC 9562"), None)
        );
        let urn = inspect("urn:uuid:919108f752d143209bacf847db4148a8").unwrap();
        assert_eq!(urn.canonical, "919108f7-52d1-4320-9bac-f847db4148a8");
    }

    #[test]
    fn ulid_example() {
        // The ULID specification: ulid(1469918176385) is 01ARYZ6S41TSV4RRFFQ69G5FAV.
        let u = inspect("01ARYZ6S41TSV4RRFFQ69G5FAV").unwrap();
        assert_eq!(u.kind, "ULID");
        assert_eq!(u.made_ms, Some(1_469_918_176_385));
        assert_eq!(
            made_text(u.made_ms.unwrap()),
            "30 Jul 2016, 22:36:16.385 UTC"
        );
        assert_eq!(inspect("01aryz6s41tsv4rrffq69g5fav").unwrap(), u);
        let at = generate_with(Kind::Ulid, 1, 1_469_918_176_385, |b| b.fill(0))[0];
        assert!(format(&at, Kind::Ulid, true, true).starts_with("01ARYZ6S41"));
        assert!(
            inspect("81ARZ3NDEKTSV4RRFFQ69G5FAV")
                .unwrap_err()
                .contains("too large")
        );
    }

    #[test]
    fn nil_max_and_errors() {
        assert_eq!(
            inspect("00000000-0000-0000-0000-000000000000")
                .unwrap()
                .kind,
            "Nil UUID"
        );
        assert_eq!(
            inspect("FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF")
                .unwrap()
                .kind,
            "Max UUID"
        );
        assert_eq!(
            inspect("919108f7-52d1-4320-9bac").unwrap_err(),
            "A UUID has 32 hex digits and this has 20."
        );
        assert_eq!(
            inspect("919108g7-52d1-4320-9bac-f847db4148a8").unwrap_err(),
            "Character 7, `g`, is not a hex digit."
        );
        assert_eq!(
            inspect("{919108g7-52d1-4320-9bac-f847db4148a8}").unwrap_err(),
            "Character 8, `g`, is not a hex digit."
        );
        let microsoft = inspect("919108f7-52d1-4320-cbac-f847db4148a8").unwrap();
        assert_eq!(microsoft.variant, Some("Microsoft"));
    }
}
