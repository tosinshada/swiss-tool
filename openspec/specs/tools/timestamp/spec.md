# tools/timestamp Specification

## Purpose

The Date and timestamp tool converts between Unix time, ISO 8601 and readable dates in any time zone, so a time pasted in one form can be read and copied in all the others.

## Requirements

### Requirement: Input
The page SHALL have one input field that accepts:
- **Unix time:** a whole or decimal number, optionally negative. With the Unit choice on Auto, a number whose absolute value is at least 100,000,000,000 SHALL be read as milliseconds and any other as seconds. The Unit choice SHALL also offer Seconds and Milliseconds to override this.
- **ISO 8601 / RFC 3339:** a date and time with `Z` or an offset (`2026-12-17T18:30:00Z`, `2026-12-17T13:30:00-05:00`), with optional fractional seconds; a date and time without an offset, read in the selected time zone; or a date alone, read as midnight in the selected time zone.
A status line under the field SHALL say how the input was read ("Read as Unix seconds", "Read as ISO 8601 with offset", "Read as a local time in Europe/London"). The page SHALL keep the input and choices while the app stays open. Results SHALL update as the user types or changes a choice.

#### Scenario: Seconds detected
- **WHEN** the input is `1797532200` and Unit is Auto
- **THEN** the status says "Read as Unix seconds" and the UTC result is `2026-12-17T18:30:00Z`

#### Scenario: Milliseconds detected
- **WHEN** the input is `1797532200000` and Unit is Auto
- **THEN** the status says "Read as Unix milliseconds" and the UTC result is `2026-12-17T18:30:00Z`

#### Scenario: Override
- **WHEN** the input is `1797532200` and Unit is Milliseconds
- **THEN** the UTC result is `1970-01-21T19:18:52.200Z`

#### Scenario: Not a date
- **WHEN** the input is `next tuesday`
- **THEN** an error beside the field says it expects Unix time or an ISO 8601 date, the input stays as typed, and the results are cleared

### Requirement: Time zone
The page SHALL have a Time zone choice listing the IANA time zones, searchable by name, with UTC at the top. It SHALL default to the PC's time zone. The choice SHALL be kept while the app stays open and SHALL NOT be saved.

#### Scenario: Default zone
- **WHEN** the PC's time zone is (UTC-05:00) Eastern Time and the user opens the page
- **THEN** the Time zone shows America/New_York

#### Scenario: Search zones
- **WHEN** the user types `tok` in the Time zone choice
- **THEN** Asia/Tokyo is listed

### Requirement: Results
For a valid input, the page SHALL show these rows, each with a Copy button:
- Unix seconds, and Unix milliseconds;
- ISO 8601 in UTC (`2026-12-17T18:30:00Z`);
- ISO 8601 in the selected zone with its offset (`2026-12-17T13:30:00-05:00`);
- a readable date in the selected zone with its abbreviation ("Thursday 17 December 2026, 13:30:00 EST");
- the time relative to now ("2 hours ago", "in 3 days"), refreshed every 30 seconds;
- the ISO week and day of the year ("Week 51 · day 351").
Fractional seconds SHALL be kept to millisecond precision. Dates from year 1 to 9999 SHALL be supported; others SHALL give an error that gives the range.

#### Scenario: New York
- **WHEN** the input is `2026-12-17T18:30:00Z` and the zone is America/New_York
- **THEN** the zone row is `2026-12-17T13:30:00-05:00` and the readable row is "Thursday 17 December 2026, 13:30:00 EST"

#### Scenario: Tokyo
- **WHEN** the same input and the zone is Asia/Tokyo
- **THEN** the zone row is `2026-12-18T03:30:00+09:00`

#### Scenario: Out of range
- **WHEN** the input is `99999999999999999`
- **THEN** an error says dates must fall between year 1 and 9999

### Requirement: Now
A Now button SHALL fill the input with the current Unix time in seconds.

#### Scenario: Now
- **WHEN** the user chooses Now
- **THEN** the input holds the current Unix seconds and the relative row says "Just now"

### Requirement: Daylight saving changes
A local time without an offset that occurs twice in the selected zone SHALL be read as the earlier one, with a note saying it occurs twice. A local time that does not exist in the zone SHALL be moved forward by the length of the gap, with a note saying so.

#### Scenario: Repeated hour
- **WHEN** the zone is America/New_York and the input is `2026-11-01T01:30:00`
- **THEN** the result is `2026-11-01T01:30:00-04:00` and a note says this time occurs twice in this zone and the first is shown

#### Scenario: Skipped hour
- **WHEN** the zone is America/New_York and the input is `2026-03-08T02:30:00`
- **THEN** the result is `2026-03-08T03:30:00-04:00` and a note says 02:30 does not exist in this zone on that day
