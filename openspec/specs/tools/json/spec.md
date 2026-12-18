# tools/json Specification

## Purpose

The JSON formatter formats, minifies and validates JSON, optionally sorting keys, while keeping numbers, strings and key order exactly as written, and points to the line and column of any error.

## Requirements

### Requirement: Modes and options
The JSON formatter page SHALL offer a choice of Format and Minify, an Indent choice of 2 spaces, 4 spaces or Tab (for Format), and a Sort keys switch. It SHALL open with Format, 2 spaces and Sort keys off the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The input and output SHALL be code editors with JSON highlighting; the output SHALL be read-only, with Copy and Save as file buttons. The output SHALL update as the user types or changes a choice. With empty input, the output SHALL show the hint "Paste or type JSON to format it".

#### Scenario: Defaults
- **WHEN** the user opens JSON formatter for the first time since the app started
- **THEN** Format, 2 spaces and Sort keys off are selected and the output shows the hint

### Requirement: Format and minify
Format SHALL write each object member and array element on its own line, indented by the chosen indent per level, with `": "` between key and value. Empty objects and arrays SHALL be written as `{}` and `[]`. Minify SHALL remove all whitespace outside strings. Both SHALL keep the key order, number literals and string literals (including their escapes) exactly as written. A leading byte order mark SHALL be ignored.

#### Scenario: Format
- **WHEN** the input is `{"b":1,"a":[true,null,{}],"c":"x\u00e9"}` and the indent is 2 spaces
- **THEN** the output is that object with `"b": 1`, then `"a"` with its array on three indented lines and `{}` inside it, then `"c": "x\u00e9"`, each member on its own line indented by two spaces

#### Scenario: Numbers kept as written
- **WHEN** the input is `[1.0, 1e3, 12345678901234567890123]`
- **THEN** the formatted output contains `1.0`, `1e3` and `12345678901234567890123` unchanged

#### Scenario: Minify
- **WHEN** Minify is selected and the input is the formatted object above
- **THEN** the output is `{"b":1,"a":[true,null,{}],"c":"x\u00e9"}`

### Requirement: Sort keys
With Sort keys on, the members of every object, at every depth, SHALL be ordered by key in Unicode code point order. Members with the same key SHALL keep their relative order.

#### Scenario: Nested sort
- **WHEN** Sort keys is on and the input is `{"b":{"z":1,"y":2},"a":0}`
- **THEN** the output lists `"a"` before `"b"`, and inside `"b"`, `"y"` before `"z"`

### Requirement: Validation and errors
Input SHALL be checked as strict JSON (RFC 8259). The status line SHALL say "Valid JSON" with the input's size when it is valid. Invalid input SHALL leave the input unchanged, clear the output, and show an error beside the input that gives the line and column of the first problem and says what was expected in plain words. Choosing the error SHALL move the cursor in the input to that position. Comments, trailing commas, single-quoted strings and unquoted keys SHALL be reported with a sentence saying that JSON does not allow them.

#### Scenario: Missing comma
- **WHEN** the input is `{"a": 1` followed by a line break and `"b": 2}`
- **THEN** the error says line 2, column 1: expected `,` or `}`

#### Scenario: Trailing comma
- **WHEN** the input is `[1, 2,]`
- **THEN** the error points to line 1, column 7 and says JSON does not allow a comma before `]`

#### Scenario: Error clears when fixed
- **WHEN** the user corrects the input so it is valid
- **THEN** the error disappears and the output appears without any other action

### Requirement: Duplicate keys
When an object has the same key more than once, the output SHALL keep every member, and the status line SHALL warn which key is repeated and on which line it first repeats.

#### Scenario: Repeated key
- **WHEN** the input is `{"id": 1, "id": 2}`
- **THEN** the output keeps both members and the status warns that `id` appears more than once, on line 1

### Requirement: Large input
Input over 1 MB SHALL be formatted in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large file pasted
- **WHEN** the user pastes 20 MB of JSON
- **THEN** the output shows "Working…" until the formatted result appears, and the window stays responsive
