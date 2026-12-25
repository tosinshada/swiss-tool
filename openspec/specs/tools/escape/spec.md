# tools/escape Specification

## Purpose
The String escape tool turns text into an escaped string for JSON, C#, JavaScript, SQL, CSV or regex, and turns an escaped string back into plain text, offline and live as the user types.

## Requirements

### Requirement: Modes and options
The String escape page SHALL offer a choice of Escape and Unescape, a Format choice of JSON, C#, JavaScript, SQL, CSV and Regex, and, in Escape, these options:

- **Line endings:** LF or CRLF, for how line breaks in the input are written.
- **Include quotes:** a switch, not offered for Regex.
- **Escape non-ASCII:** a switch, offered for JSON, C# and JavaScript.
- **Compact JSON first:** a switch, not offered for Regex.

It SHALL open with Escape, JSON, LF, and every switch off the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The output SHALL be read-only, with Copy and Save as file buttons, and SHALL update as the user types or changes a choice. A Swap button SHALL move the output into the input and switch the mode. With empty input, the output SHALL show the hint "Type or paste text to escape", or "Type or paste an escaped string" in Unescape.

#### Scenario: Defaults
- **WHEN** the user opens String escape for the first time since the app started
- **THEN** Escape, JSON and LF are selected, every switch is off and the output shows the hint

#### Scenario: Swap
- **WHEN** the format is JSON, the input is `say "hi"` and the user chooses Swap
- **THEN** the mode is Unescape, the input is `say \"hi\"` and the output is `say "hi"`

### Requirement: Escaping for JSON, C# and JavaScript
For JSON, C# and JavaScript, Escape SHALL write double quotes, backslashes and control characters as escapes, using the short form where the language has one (such as `\n`, `\r` and `\t`) and `\u` with four hex digits otherwise. All other characters SHALL be kept, unless Escape non-ASCII is on, which SHALL write each as `\u` escapes, with a surrogate pair above U+FFFF. C# and JavaScript SHALL also escape U+2028 and U+2029, which end a line in those languages. With Include quotes on, the output SHALL be wrapped in double quotes.

#### Scenario: Quotes and backslashes
- **WHEN** the format is JSON and the input is `C:\temp "x"`
- **THEN** the output is `C:\\temp \"x\"`

#### Scenario: Line breaks as LF
- **WHEN** the format is JSON, line endings are LF and the input is two lines, `a` and `b`
- **THEN** the output is `a\nb`

#### Scenario: Line breaks as CRLF
- **WHEN** the format is C#, line endings are CRLF and the input is two lines, `a` and `b`
- **THEN** the output is `a\r\nb`

#### Scenario: Non-ASCII
- **WHEN** Escape non-ASCII is on and the input is `é😀`
- **THEN** the output is `\u00e9\ud83d\ude00`

### Requirement: Escaping for SQL, CSV and regex
For SQL, Escape SHALL double each single quote and, with Include quotes on, wrap the result in single quotes. For CSV, Escape SHALL treat the input as one field: it SHALL double each double quote and wrap the field in double quotes when the field contains a comma, a double quote or a line break, when it starts or ends with a space, or when Include quotes is on. For both, line breaks SHALL stay as line breaks, written as the chosen line ending. For Regex, Escape SHALL put a backslash before each of `\ ^ $ . | ? * + ( ) [ ] { }` and write line breaks and tabs as `\n`, `\r` and `\t`, so that the pattern matches exactly the input.

#### Scenario: SQL
- **WHEN** the format is SQL, Include quotes is on and the input is `O'Brien`
- **THEN** the output is `'O''Brien'`

#### Scenario: CSV field that needs quotes
- **WHEN** the format is CSV and the input is `{"a": 1}`
- **THEN** the output is `"{""a"": 1}"`

#### Scenario: CSV field that does not
- **WHEN** the format is CSV, Include quotes is off and the input is `plain`
- **THEN** the output is `plain`

#### Scenario: Regex
- **WHEN** the format is Regex and the input is `a.b(c)?`
- **THEN** the output is `a\.b\(c\)\?`

### Requirement: Compact JSON first
With Compact JSON first on, input that is valid JSON SHALL have the whitespace outside its strings removed before it is escaped, keeping numbers, strings and key order as written. Input that is not valid JSON SHALL be escaped as it is, with a note saying so.

#### Scenario: JSON into a string
- **WHEN** the format is JSON, Compact JSON first and Include quotes are on, and the input is `{ "test": "123" }`
- **THEN** the output is `"{\"test\":\"123\"}"`

#### Scenario: Not JSON
- **WHEN** Compact JSON first is on and the input is `hello`
- **THEN** the output is `hello` and a note says the input is not JSON, so it was not compacted

### Requirement: Unescaping
Unescape SHALL turn an escaped string back into plain text, accepting it with or without its surrounding quotes and ignoring spaces and line breaks outside those quotes. Each format SHALL accept:

- **JSON:** the escapes in RFC 8259.
- **C#:** the simple escapes including `\0`, `\a`, `\e`, `\f` and `\v`, `\x` with one to four hex digits, `\u` with four and `\U` with eight, and verbatim strings that start with `@"`.
- **JavaScript:** the simple escapes, `\x` with two hex digits, `\u` with four, `\u{…}`, octal escapes up to `\377`, a backslash before a line break, a backslash before any other character, and strings in double quotes, single quotes or backticks.
- **SQL:** a doubled single quote, and an `N` before the opening quote.
- **CSV:** a doubled double quote inside a quoted field.
- **Regex:** a backslash before punctuation, and `\n`, `\r`, `\t`, `\f` and `\v`.

#### Scenario: Quoted JSON string
- **WHEN** the format is JSON and the input is `"{\"a\":1}"`
- **THEN** the output is `{"a":1}`

#### Scenario: C# hex escape
- **WHEN** the format is C# and the input is `\x41\e`
- **THEN** the output is `A` followed by the escape character, U+001B

#### Scenario: Round trip
- **WHEN** any text with LF line breaks is escaped as Regex, or as another format with Include quotes on, and the output is unescaped with the same format
- **THEN** the result is the original text

### Requirement: Unescape errors
An escape that the chosen format does not allow, an incomplete escape, an unpaired surrogate or a missing closing quote SHALL leave the input unchanged, clear the output and show an error beside the input that gives the line and column and says what is wrong in plain words. Choosing the error SHALL move the cursor there. In Regex, an escape that matches more than one character, such as `\d`, SHALL give an error saying that the input is a pattern, not an escaped string.

#### Scenario: Unknown escape
- **WHEN** the format is JSON and the input is `ab\q`
- **THEN** the error points to line 1, column 3 and says JSON has no escape `\q`

#### Scenario: Pattern
- **WHEN** the format is Regex and the input is `\d+`
- **THEN** the error points to line 1, column 1 and says `\d` matches any digit, so this is a pattern rather than an escaped string

### Requirement: Large input
Input over 1 MB SHALL be processed in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large text
- **WHEN** the user pastes 20 MB of text
- **THEN** the output shows "Working…" until the result appears, and the window stays responsive
