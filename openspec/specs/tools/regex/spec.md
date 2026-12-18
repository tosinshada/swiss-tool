# tools/regex Specification

## Purpose

The Regex tester checks a regular expression in Rust regex syntax against sample text, highlighting matches as the user types and listing each match with its capture groups and positions.

## Requirements

### Requirement: Pattern, flags and text
The page SHALL have a Pattern field, flag switches for Ignore case (`i`), Multi-line (`m`, so `^` and `$` match at line breaks), Dot matches line breaks (`s`) and Verbose (`x`, ignoring whitespace and `#` comments in the pattern), all off by default, and a Test text editor. A caption under the pattern SHALL say that the syntax is Rust's regex syntax. The page SHALL keep the pattern, flags and text while the app stays open. Matches SHALL update as the user types or changes a flag.

#### Scenario: Defaults
- **WHEN** the user opens Regex tester for the first time since the app started
- **THEN** the four flags are off and the match list shows the hint "Type a pattern and some text to test it"

### Requirement: Highlighted matches
Every match in the test text SHALL be highlighted, alternating between two shades so neighbouring matches can be told apart. An empty match SHALL be shown as a thin marker at its position. The status line SHALL give the number of matches ("3 matches", "No matches").

#### Scenario: Several matches
- **WHEN** the pattern is `\d+` and the text is `a1 b22 c333`
- **THEN** `1`, `22` and `333` are highlighted and the status says "3 matches"

#### Scenario: Ignore case
- **WHEN** the pattern is `error`, the text is `Error and ERROR`, and Ignore case is on
- **THEN** both words are highlighted

### Requirement: Match list
Beside or under the text, a list SHALL show each match in order with its number, its text, and its position as line and column. Under each match, its capture groups SHALL be listed by number and, where named, by name, with their text, or "did not take part" for a group that did not match. Choosing a match SHALL select it in the test text and scroll it into view. At most 1,000 matches SHALL be listed, with a note when there are more.

#### Scenario: Named groups
- **WHEN** the pattern is `(?P<key>\w+)=(?P<value>\w*)` and the text is `a=1 b=`
- **THEN** match 1 is `a=1` at line 1, column 1 with `key` = `a` and `value` = `1`, and match 2 is `b=` at line 1, column 5 with `key` = `b` and `value` empty

#### Scenario: Optional group
- **WHEN** the pattern is `(a)|(b)` and the text is `b`
- **THEN** group 1 says it did not take part and group 2 is `b`

#### Scenario: Many matches
- **WHEN** the pattern is `.` and the text has 5,000 characters
- **THEN** the status says "5,000 matches" and the list shows the first 1,000 with a note that the rest are highlighted but not listed

### Requirement: Pattern errors
An invalid pattern SHALL leave the pattern unchanged, clear the highlights, and show an error under the pattern that says what is wrong and marks its position. Look-around (`(?=`, `(?!`, `(?<=`, `(?<!`) and backreferences (`\1`) SHALL get an error explaining that Rust regex does not support them because it guarantees matching in linear time. A pattern too large to compile SHALL get an error saying so.

#### Scenario: Unclosed group
- **WHEN** the pattern is `(abc`
- **THEN** the error says the group opened at character 1 is not closed

#### Scenario: Look-ahead
- **WHEN** the pattern is `foo(?=bar)`
- **THEN** the error says look-around is not supported in Rust regex syntax, unlike JavaScript and .NET

### Requirement: Large text stays responsive
Matching on text over 1 MB SHALL run in the background with a working state, and only the result for the newest pattern and text SHALL be shown.

#### Scenario: Large text
- **WHEN** the test text is 10 MB and the user types in the pattern
- **THEN** the window stays responsive and the highlights update when matching finishes
