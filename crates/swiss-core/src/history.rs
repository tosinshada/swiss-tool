//! Favourite and recently opened tools, and how long ago something happened.
//!
//! Only tool identifiers and times are kept here, never anything a tool was given.

use crate::catalog::{self, Tool};

/// How many recent tools are kept.
pub const RECENT_LIMIT: usize = 10;

/// A tool and when it was last opened, in seconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    pub tool: &'static Tool,
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    favourites: Vec<&'static Tool>,
    recent: Vec<Visit>,
}

impl History {
    /// Rebuilds history from saved identifiers, dropping any that are no longer tools and any
    /// repeats, and keeping at most [`RECENT_LIMIT`] recent tools.
    pub fn from_saved<'a>(
        favourites: impl IntoIterator<Item = &'a str>,
        recent: impl IntoIterator<Item = (&'a str, i64)>,
    ) -> History {
        let mut history = History::default();
        for tool in favourites.into_iter().filter_map(catalog::find) {
            if !history.is_favourite(tool) {
                history.favourites.push(tool);
            }
        }
        for (tool, at) in recent
            .into_iter()
            .filter_map(|(id, at)| Some((catalog::find(id)?, at)))
        {
            if history.recent.len() < RECENT_LIMIT && !history.recent.iter().any(|v| v.tool == tool)
            {
                history.recent.push(Visit { tool, at });
            }
        }
        history
    }

    /// Favourite tools, in the order they were added.
    pub fn favourites(&self) -> &[&'static Tool] {
        &self.favourites
    }

    pub fn is_favourite(&self, tool: &Tool) -> bool {
        self.favourites.contains(&tool)
    }

    /// Adds `tool` to the end of the favourites, or removes it. Returns whether it is now one.
    pub fn toggle_favourite(&mut self, tool: &'static Tool) -> bool {
        if self.is_favourite(tool) {
            self.remove_favourite(tool);
            false
        } else {
            self.favourites.push(tool);
            true
        }
    }

    pub fn remove_favourite(&mut self, tool: &Tool) {
        self.favourites.retain(|t| *t != tool);
    }

    /// Recent tools, most recent first.
    pub fn recent(&self) -> &[Visit] {
        &self.recent
    }

    /// Records that `tool` was opened at `at`, moving it to the top.
    pub fn record_visit(&mut self, tool: &'static Tool, at: i64) {
        self.recent.retain(|v| v.tool != tool);
        self.recent.insert(0, Visit { tool, at });
        self.recent.truncate(RECENT_LIMIT);
    }

    pub fn clear_recent(&mut self) {
        self.recent.clear();
    }
}

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const DAY: i64 = 24 * 60 * 60;

/// How long ago `then` was, as of `now`, for people: "Just now", "5 minutes ago", "3 hours ago",
/// "Yesterday", a weekday within the last week, then a date such as "4 Dec 2026".
///
/// Both times are local: seconds since the Unix epoch plus the local offset from UTC at that
/// moment, so that day boundaries fall at local midnight.
pub fn relative_time(then: i64, now: i64) -> String {
    let elapsed = now - then;
    if elapsed < 60 {
        return "Just now".to_owned();
    }
    if elapsed < 60 * 60 {
        return plural(elapsed / 60, "minute");
    }
    let days_back = now.div_euclid(DAY) - then.div_euclid(DAY);
    match days_back {
        0 => plural(elapsed / (60 * 60), "hour"),
        1 => "Yesterday".to_owned(),
        2..=6 => WEEKDAYS[weekday(then.div_euclid(DAY))].to_owned(),
        _ => {
            let (year, month, day) = civil_from_days(then.div_euclid(DAY));
            format!("{day} {} {year}", MONTHS[(month - 1) as usize])
        }
    }
}

fn plural(n: i64, unit: &str) -> String {
    if n == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{n} {unit}s ago")
    }
}

/// 0 is Sunday. 1 January 1970 was a Thursday.
fn weekday(days: i64) -> usize {
    (days + 4).rem_euclid(7) as usize
}

/// Howard Hinnant's `civil_from_days`: days since 1970-01-01 to (year, month, day).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::find;

    fn tool(id: &str) -> &'static Tool {
        find(id).expect("tool exists")
    }

    fn ids(history: &History) -> Vec<&'static str> {
        history.recent().iter().map(|v| v.tool.id).collect()
    }

    #[test]
    fn favourites_keep_insertion_order_and_toggle() {
        let mut h = History::default();
        assert!(h.toggle_favourite(tool("jwt")));
        assert!(h.toggle_favourite(tool("base64")));
        let favs: Vec<_> = h.favourites().iter().map(|t| t.id).collect();
        assert_eq!(favs, ["jwt", "base64"]);
        assert!(!h.toggle_favourite(tool("jwt")));
        assert!(!h.is_favourite(tool("jwt")));
        assert!(h.is_favourite(tool("base64")));
    }

    #[test]
    fn reopening_moves_a_tool_to_the_top() {
        let mut h = History::default();
        h.record_visit(tool("base64"), 1);
        h.record_visit(tool("jwt"), 2);
        assert_eq!(ids(&h), ["jwt", "base64"]);
        h.record_visit(tool("base64"), 3);
        assert_eq!(ids(&h), ["base64", "jwt"]);
        assert_eq!(h.recent()[0].at, 3);
    }

    #[test]
    fn recent_keeps_the_ten_most_recent() {
        let mut h = History::default();
        for (i, t) in catalog::TOOLS.iter().take(11).enumerate() {
            h.record_visit(t, i as i64);
        }
        assert_eq!(h.recent().len(), RECENT_LIMIT);
        assert_eq!(h.recent()[0].tool.id, catalog::TOOLS[10].id);
        assert!(!h.recent().iter().any(|v| v.tool.id == catalog::TOOLS[0].id));
    }

    #[test]
    fn clearing_recent_keeps_favourites() {
        let mut h = History::default();
        h.toggle_favourite(tool("jwt"));
        h.record_visit(tool("jwt"), 1);
        h.clear_recent();
        assert!(h.recent().is_empty());
        assert!(h.is_favourite(tool("jwt")));
    }

    #[test]
    fn saved_history_drops_unknown_and_repeated_tools() {
        let h = History::from_saved(
            ["jwt", "gone", "jwt", "base64"],
            [("hash", 5), ("removed", 4), ("hash", 3), ("qr", 2)],
        );
        let favs: Vec<_> = h.favourites().iter().map(|t| t.id).collect();
        assert_eq!(favs, ["jwt", "base64"]);
        assert_eq!(ids(&h), ["hash", "qr"]);
    }

    // Thursday 17 December 2026, 15:00 local.
    const NOW: i64 = 1_797_519_600;
    const HOUR: i64 = 60 * 60;

    #[test]
    fn minutes_and_hours() {
        assert_eq!(relative_time(NOW, NOW), "Just now");
        assert_eq!(relative_time(NOW - 59, NOW), "Just now");
        assert_eq!(relative_time(NOW + 30, NOW), "Just now");
        assert_eq!(relative_time(NOW - 60, NOW), "1 minute ago");
        assert_eq!(relative_time(NOW - 2 * 60, NOW), "2 minutes ago");
        assert_eq!(relative_time(NOW - 59 * 60, NOW), "59 minutes ago");
        assert_eq!(relative_time(NOW - HOUR, NOW), "1 hour ago");
        assert_eq!(relative_time(NOW - 15 * HOUR, NOW), "15 hours ago");
    }

    #[test]
    fn days_follow_local_midnight() {
        // 23:59 the day before is "Yesterday", even though it was only 15 hours ago.
        assert_eq!(relative_time(NOW - 15 * HOUR - 60, NOW), "Yesterday");
        assert_eq!(relative_time(NOW - 2 * DAY, NOW), "Tuesday");
        assert_eq!(relative_time(NOW - 6 * DAY, NOW), "Friday");
        assert_eq!(relative_time(NOW - 7 * DAY, NOW), "10 Dec 2026");
        assert_eq!(relative_time(NOW - 400 * DAY, NOW), "12 Nov 2025");
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(NOW / DAY), (2026, 12, 17));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(weekday(0), 4);
        assert_eq!(WEEKDAYS[weekday(NOW / DAY)], "Thursday");
    }
}
