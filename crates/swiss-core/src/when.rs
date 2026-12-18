//! Dates and durations for people, in UTC: "17 Dec 2026, 09:30:00 UTC", "9 hours ago", "in 41
//! days". "Now" is always passed in, so results are the same in every test run.
//!
//! Times are seconds since the Unix epoch. Tokens and certificates carry UTC times, and the tools
//! show them in UTC (see the add-named-tools design, decision 4).

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
const YEAR: i64 = 365 * DAY;

/// A UTC date and time broken into its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utc {
    pub year: i64,
    /// 1 to 12.
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Utc {
    pub fn at(secs: i64) -> Utc {
        let days = secs.div_euclid(DAY);
        let rest = secs.rem_euclid(DAY);
        let (year, month, day) = civil_from_days(days);
        Utc {
            year,
            month,
            day,
            hour: (rest / HOUR) as u32,
            minute: (rest % HOUR / MINUTE) as u32,
            second: (rest % MINUTE) as u32,
        }
    }

    fn month_name(&self) -> &'static str {
        MONTHS[(self.month - 1) as usize]
    }
}

/// "17 Dec 2026, 09:30:00 UTC".
pub fn full(secs: i64) -> String {
    let t = Utc::at(secs);
    format!(
        "{} {} {}, {:02}:{:02}:{:02} UTC",
        t.day,
        t.month_name(),
        t.year,
        t.hour,
        t.minute,
        t.second
    )
}

/// "30 Oct 2026, 00:00 UTC".
pub fn minute(secs: i64) -> String {
    let t = Utc::at(secs);
    format!(
        "{} {} {}, {:02}:{:02} UTC",
        t.day,
        t.month_name(),
        t.year,
        t.hour,
        t.minute
    )
}

/// "17 Dec, 08:30", with the year added when it is not the year of `now`: "17 Dec 2025, 08:30".
pub fn short(secs: i64, now: i64) -> String {
    let t = Utc::at(secs);
    if t.year == Utc::at(now).year {
        format!(
            "{} {}, {:02}:{:02}",
            t.day,
            t.month_name(),
            t.hour,
            t.minute
        )
    } else {
        format!(
            "{} {} {}, {:02}:{:02}",
            t.day,
            t.month_name(),
            t.year,
            t.hour,
            t.minute
        )
    }
}

/// "28 Jan 2027".
pub fn date(secs: i64) -> String {
    let t = Utc::at(secs);
    format!("{} {} {}", t.day, t.month_name(), t.year)
}

/// A length of time in its largest whole unit, rounded down: "less than a minute", "1 minute",
/// "9 hours", "41 days", "2 years". The sign is ignored.
pub fn duration(secs: i64) -> String {
    let secs = secs.unsigned_abs() as i64;
    if secs < MINUTE {
        return "less than a minute".to_owned();
    }
    let (n, unit) = if secs < HOUR {
        (secs / MINUTE, "minute")
    } else if secs < DAY {
        (secs / HOUR, "hour")
    } else if secs < YEAR {
        (secs / DAY, "day")
    } else {
        (secs / YEAR, "year")
    };
    if n == 1 {
        format!("1 {unit}")
    } else {
        format!("{n} {unit}s")
    }
}

/// How far `then` is from `now`: "9 hours ago" or "in 41 days".
pub fn relative(then: i64, now: i64) -> String {
    if then <= now {
        format!("{} ago", duration(now - then))
    } else {
        format!("in {}", duration(then - now))
    }
}

/// Howard Hinnant's `civil_from_days`: days since 1970-01-01 to (year, month, day).
pub(crate) fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The fixed "now" used by tests and scenes: 17 Dec 2026, 18:30:00 UTC, the moment the approved
/// JWT design assumes (its token expired 9 hours earlier).
pub const DESIGN_NOW: i64 = 1_797_532_200;

#[cfg(test)]
mod tests {
    use super::*;

    const IAT: i64 = 1_797_496_200;
    const EXP: i64 = 1_797_499_800;

    #[test]
    fn design_now_is_17_december_18_30() {
        assert_eq!(full(DESIGN_NOW), "17 Dec 2026, 18:30:00 UTC");
    }

    #[test]
    fn canvas_values() {
        assert_eq!(full(EXP), "17 Dec 2026, 09:30:00 UTC");
        assert_eq!(short(IAT, DESIGN_NOW), "17 Dec, 08:30");
        assert_eq!(relative(IAT, DESIGN_NOW), "10 hours ago");
        assert_eq!(relative(EXP, DESIGN_NOW), "9 hours ago");
    }

    #[test]
    fn certificate_values() {
        let not_before = 1_793_318_400; // 30 Oct 2026 00:00:00
        let not_after = 1_801_180_799; // 28 Jan 2027 23:59:59
        assert_eq!(minute(not_before), "30 Oct 2026, 00:00 UTC");
        assert_eq!(minute(not_after), "28 Jan 2027, 23:59 UTC");
        assert_eq!(date(not_after), "28 Jan 2027");
        // The canvas says 41 days: it was drawn a day later than the JWT screen.
        assert_eq!(relative(not_after, DESIGN_NOW), "in 42 days");
    }

    #[test]
    fn short_adds_the_year_when_it_differs() {
        let last_year = IAT - 365 * DAY;
        assert_eq!(short(last_year, DESIGN_NOW), "17 Dec 2025, 08:30");
    }

    #[test]
    fn unit_boundaries() {
        assert_eq!(duration(0), "less than a minute");
        assert_eq!(duration(59), "less than a minute");
        assert_eq!(duration(60), "1 minute");
        assert_eq!(duration(119), "1 minute");
        assert_eq!(duration(HOUR - 1), "59 minutes");
        assert_eq!(duration(HOUR), "1 hour");
        assert_eq!(duration(DAY - 1), "23 hours");
        assert_eq!(duration(DAY), "1 day");
        assert_eq!(duration(YEAR - 1), "364 days");
        assert_eq!(duration(YEAR), "1 year");
        assert_eq!(duration(3 * YEAR), "3 years");
        assert_eq!(duration(-2 * HOUR), "2 hours");
    }

    #[test]
    fn relative_both_ways() {
        assert_eq!(relative(DESIGN_NOW, DESIGN_NOW), "less than a minute ago");
        assert_eq!(relative(DESIGN_NOW + 2 * HOUR, DESIGN_NOW), "in 2 hours");
        assert_eq!(relative(DESIGN_NOW - 3 * DAY, DESIGN_NOW), "3 days ago");
    }

    #[test]
    fn dates_before_1970_and_far_ahead() {
        assert_eq!(date(-DAY), "31 Dec 1969");
        assert_eq!(date(253_402_300_799), "31 Dec 9999");
    }
}
