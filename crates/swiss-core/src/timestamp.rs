//! Date and timestamp: reads Unix time or ISO 8601 and gives the same instant in every form.

use jiff::civil::{Date, DateTime};
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, ZonedDateTime};

use crate::when;

/// With Unit on Auto, numbers this large or larger are milliseconds.
pub const MILLISECONDS_FROM: i128 = 100_000_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Auto,
    Seconds,
    Milliseconds,
}

pub const NOT_A_DATE: &str =
    "Enter Unix time, such as 1797532200, or an ISO 8601 date, such as 2026-12-17T18:30:00Z.";
pub const OUT_OF_RANGE: &str = "Dates must fall between year 1 and year 9999.";

/// An instant read from the input, how it was read, and any daylight saving note.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub at: Timestamp,
    pub how: String,
    pub note: Option<String>,
}

/// The time zone names to choose from, UTC first.
pub fn zones() -> Vec<String> {
    let mut names: Vec<String> = jiff::tz::db()
        .available()
        .map(|n| n.as_str().to_owned())
        .filter(|n| n != "UTC")
        .collect();
    names.sort();
    names.insert(0, "UTC".to_owned());
    names
}

/// The PC's time zone name, or UTC when Windows' zone has no IANA name.
pub fn system_zone() -> String {
    TimeZone::system()
        .iana_name()
        .map_or_else(|| "UTC".to_owned(), str::to_owned)
}

/// A zone by name, or UTC.
pub fn zone(name: &str) -> TimeZone {
    TimeZone::get(name).unwrap_or(TimeZone::UTC)
}

fn in_range(at: Timestamp) -> Result<Timestamp, String> {
    let year = at.to_zoned_datetime(TimeZone::UTC).year();
    if (1..=9999).contains(&year) {
        Ok(at)
    } else {
        Err(OUT_OF_RANGE.into())
    }
}

/// Unix time as nanoseconds, if `text` is a whole or decimal number.
fn unix(text: &str, unit: Unit) -> Option<Result<(Timestamp, Unit), String>> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !number(whole) || (digits.contains('.') && !number(fraction)) {
        return None;
    }
    let Some(whole_value) = whole
        .trim_start_matches('0')
        .parse::<i128>()
        .ok()
        .or_else(|| whole.bytes().all(|b| b == b'0').then_some(0))
    else {
        return Some(Err(OUT_OF_RANGE.into()));
    };
    let unit = match unit {
        Unit::Auto if whole_value >= MILLISECONDS_FROM => Unit::Milliseconds,
        Unit::Auto => Unit::Seconds,
        u => u,
    };
    let (scale, places) = match unit {
        Unit::Milliseconds => (1_000_000i128, 6),
        _ => (1_000_000_000i128, 9),
    };
    let mut frac: String = fraction.chars().take(places).collect();
    while frac.len() < places {
        frac.push('0');
    }
    let nanos = whole_value
        .checked_mul(scale)
        .and_then(|n| n.checked_add(frac.parse::<i128>().unwrap_or(0)))
        .map(|n| if negative { -n } else { n });
    let at = nanos.and_then(|n| Timestamp::from_nanosecond(n).ok());
    Some(match at {
        Some(at) => in_range(at).map(|at| (at, unit)),
        None => Err(OUT_OF_RANGE.into()),
    })
}

/// Reads `input` as Unix time or ISO 8601, placing local times in `zone_name`.
pub fn read(input: &str, unit: Unit, zone_name: &str) -> Result<Read, String> {
    let text = input.trim();
    if let Some(result) = unix(text, unit) {
        let (at, unit) = result?;
        let how = match unit {
            Unit::Milliseconds => "Read as Unix milliseconds",
            _ => "Read as Unix seconds",
        };
        return Ok(Read {
            at,
            how: how.into(),
            note: None,
        });
    }
    if let Ok(at) = text.parse::<Timestamp>() {
        return Ok(Read {
            at: in_range(at)?,
            how: "Read as ISO 8601 with offset".into(),
            note: None,
        });
    }
    let tz = zone(zone_name);
    let date_only = !text.contains(['T', 't', ' ']);
    let (dt, how) = if let Some(date) = date_only.then(|| text.parse::<Date>().ok()).flatten() {
        (
            date.to_datetime(jiff::civil::Time::midnight()),
            format!("Read as midnight in {zone_name}"),
        )
    } else if let Ok(dt) = text.parse::<DateTime>() {
        (dt, format!("Read as a local time in {zone_name}"))
    } else {
        // jiff reads years outside its range as errors; say which range we accept.
        let year: Option<i64> = text.split('-').next().and_then(|y| y.parse().ok());
        return Err(
            if year.is_some_and(|y| !(1..=9999).contains(&y)) && text.len() >= 10 {
                OUT_OF_RANGE.into()
            } else {
                NOT_A_DATE.into()
            },
        );
    };
    if !(1..=9999).contains(&dt.year()) {
        return Err(OUT_OF_RANGE.into());
    }
    let ambiguous = tz.to_ambiguous_zoned_datetime(dt);
    let note = match ambiguous.offset() {
        AmbiguousOffset::Unambiguous { .. } => None,
        AmbiguousOffset::Fold { .. } => Some(format!(
            "This time occurs twice in {zone_name} on that day, when the clocks go back. The first is shown."
        )),
        AmbiguousOffset::Gap { before, after } => {
            let gap = (after.seconds() - before.seconds()).unsigned_abs();
            Some(format!(
                "{} does not exist in {zone_name} on that day, because the clocks go forward. It was moved forward by {}.",
                dt.strftime("%H:%M"),
                when::duration(i64::from(gap)),
            ))
        }
    };
    let zoned = ambiguous
        .compatible()
        .map_err(|_| OUT_OF_RANGE.to_string())?;
    Ok(Read {
        at: in_range(zoned.timestamp())?,
        how,
        note,
    })
}

/// One result row's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rows {
    pub seconds: String,
    pub milliseconds: String,
    pub utc: String,
    pub zoned: String,
    pub readable: String,
    pub relative: String,
    pub week: String,
}

/// `2026-12-17T13:30:00` with `.200` when there are milliseconds.
fn iso(z: &ZonedDateTime) -> String {
    let mut out = z.strftime("%Y-%m-%dT%H:%M:%S").to_string();
    let ms = z.subsec_nanosecond() / 1_000_000;
    if ms != 0 {
        out.push_str(&format!(".{ms:03}"));
    }
    out
}

/// Every form of `at`, with the zone's rows in `zone_name` and the relative row against `now`.
pub fn rows(at: Timestamp, zone_name: &str, now: i64) -> Rows {
    // Millisecond precision.
    let at = Timestamp::from_millisecond(at.as_millisecond()).unwrap_or(at);
    let utc = at.to_zoned_datetime(TimeZone::UTC);
    let zoned = at.to_zoned_datetime(zone(zone_name));
    let seconds = at.as_millisecond().div_euclid(1000);
    let relative = if (seconds - now).abs() < 60 {
        "Just now".to_owned()
    } else {
        when::relative(seconds, now)
    };
    let date = zoned.date();
    Rows {
        seconds: seconds.to_string(),
        milliseconds: at.as_millisecond().to_string(),
        utc: format!("{}Z", iso(&utc)),
        zoned: format!("{}{}", iso(&zoned), zoned.strftime("%:z")),
        readable: zoned.strftime("%A %-d %B %Y, %H:%M:%S %Z").to_string(),
        relative,
        week: format!(
            "Week {} · day {}",
            date.iso_week_date().week(),
            date.day_of_year()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = when::DESIGN_NOW;

    fn rows_of(input: &str, unit: Unit, zone: &str) -> (Read, Rows) {
        let r = read(input, unit, zone).unwrap();
        let rows = rows(r.at, zone, NOW);
        (r, rows)
    }

    #[test]
    fn seconds_and_milliseconds_detected() {
        let (r, rows) = rows_of("1797532200", Unit::Auto, "UTC");
        assert_eq!(r.how, "Read as Unix seconds");
        assert_eq!(rows.utc, "2026-12-17T18:30:00Z");
        assert_eq!(rows.relative, "Just now");
        let (r, rows) = rows_of("1797532200000", Unit::Auto, "UTC");
        assert_eq!(r.how, "Read as Unix milliseconds");
        assert_eq!(rows.utc, "2026-12-17T18:30:00Z");
        assert_eq!(rows.milliseconds, "1797532200000");
        assert_eq!(rows.seconds, "1797532200");
    }

    #[test]
    fn override_unit() {
        let (_, rows) = rows_of("1797532200", Unit::Milliseconds, "UTC");
        assert_eq!(rows.utc, "1970-01-21T19:18:52.200Z");
        assert_eq!(
            read("1797532200000", Unit::Seconds, "UTC").unwrap_err(),
            OUT_OF_RANGE
        );
    }

    #[test]
    fn decimals_and_negatives() {
        let (_, rows) = rows_of("1.5", Unit::Auto, "UTC");
        assert_eq!(rows.utc, "1970-01-01T00:00:01.500Z");
        assert_eq!(rows.milliseconds, "1500");
        let (_, rows) = rows_of("-1.5", Unit::Auto, "UTC");
        assert_eq!(rows.utc, "1969-12-31T23:59:58.500Z");
        assert_eq!(rows.seconds, "-2");
    }

    #[test]
    fn not_a_date_and_out_of_range() {
        assert_eq!(
            read("next tuesday", Unit::Auto, "UTC").unwrap_err(),
            NOT_A_DATE
        );
        assert_eq!(
            read("99999999999999999", Unit::Auto, "UTC").unwrap_err(),
            OUT_OF_RANGE
        );
        assert_eq!(
            read("-62135596801", Unit::Seconds, "UTC").unwrap_err(),
            OUT_OF_RANGE
        );
        assert!(
            read("-62135596800", Unit::Seconds, "UTC").is_ok(),
            "1 January of year 1"
        );
        assert_eq!(
            read("1".repeat(60).as_str(), Unit::Auto, "UTC").unwrap_err(),
            OUT_OF_RANGE
        );
    }

    #[test]
    fn new_york_and_tokyo() {
        let (r, rows) = rows_of("2026-12-17T18:30:00Z", Unit::Auto, "America/New_York");
        assert_eq!(r.how, "Read as ISO 8601 with offset");
        assert_eq!(rows.zoned, "2026-12-17T13:30:00-05:00");
        assert_eq!(rows.readable, "Thursday 17 December 2026, 13:30:00 EST");
        assert_eq!(rows.week, "Week 51 · day 351");
        let (_, rows) = rows_of("2026-12-17T18:30:00Z", Unit::Auto, "Asia/Tokyo");
        assert_eq!(rows.zoned, "2026-12-18T03:30:00+09:00");
        let (_, rows) = rows_of("2026-12-17T13:30:00.25-05:00", Unit::Auto, "UTC");
        assert_eq!(rows.utc, "2026-12-17T18:30:00.250Z");
    }

    #[test]
    fn local_times_and_dates() {
        let (r, rows) = rows_of("2026-12-17T13:30:00", Unit::Auto, "America/New_York");
        assert_eq!(r.how, "Read as a local time in America/New_York");
        assert_eq!(rows.utc, "2026-12-17T18:30:00Z");
        let (r, rows) = rows_of("2026-12-17", Unit::Auto, "Europe/London");
        assert_eq!(r.how, "Read as midnight in Europe/London");
        assert_eq!(rows.zoned, "2026-12-17T00:00:00+00:00");
        assert_eq!(rows.relative, "18 hours ago");
    }

    #[test]
    fn repeated_and_skipped_hours() {
        let (r, rows) = rows_of("2026-11-01T01:30:00", Unit::Auto, "America/New_York");
        assert_eq!(rows.zoned, "2026-11-01T01:30:00-04:00");
        assert!(r.note.unwrap().contains("occurs twice in America/New_York"));
        let (r, rows) = rows_of("2026-03-08T02:30:00", Unit::Auto, "America/New_York");
        assert_eq!(rows.zoned, "2026-03-08T03:30:00-04:00");
        assert_eq!(
            r.note.unwrap(),
            "02:30 does not exist in America/New_York on that day, because the clocks go forward. It was moved forward by 1 hour."
        );
    }

    #[test]
    fn zone_list() {
        let z = zones();
        assert_eq!(z[0], "UTC");
        assert!(z.iter().any(|n| n == "Asia/Tokyo"));
        assert!(z.len() > 300);
        assert!(!system_zone().is_empty());
    }
}
