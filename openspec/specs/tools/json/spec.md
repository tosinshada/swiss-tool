# tools/json Specification

## Purpose

The JSON formatter formats, minifies and validates JSON, optionally sorting keys, while keeping numbers, strings and key order exactly as written, and points to the line and column of any error. It also shows a document as a tree to browse, search and copy from.

## Requirements

### Requirement: Modes and options
The JSON formatter page SHALL offer a choice of Format, Minify and Tree, an Indent choice of 2 spaces, 4 spaces or Tab (for Format), and a Sort keys switch. It SHALL open with Format, 2 spaces and Sort keys off the first time it is opened in a run, and SHALL keep the choices and the input while the app stays open. The input and output SHALL be code editors with JSON highlighting; in Format and Minify the output SHALL be read-only text, with Copy and Save as file buttons, and in Tree it SHALL be the tree view. The output SHALL update as the user types or changes a choice. With empty input, the output SHALL show the hint "Paste or type JSON to format it".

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
Input over 1 MB SHALL be formatted, or read into a tree, in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large file pasted
- **WHEN** the user pastes 20 MB of JSON
- **THEN** the output shows "Working…" until the formatted result appears, and the window stays responsive

### Requirement: Tree view
In Tree, the output SHALL show the document as a tree. Each row SHALL show its key or array index and its value as written, coloured by type; an object or array SHALL show how many members or items it holds (for example `{3 keys}` or `[12 items]`), and long strings SHALL be shortened to one line. The document's first level SHALL be open at first. Each branch SHALL open and close with the mouse and the keyboard, and Expand all and Collapse all buttons SHALL act on the whole tree. When expanding all would show more than 100,000 rows, whole levels SHALL be opened from the top while they fit in that limit, with a note saying so. Sort keys SHALL also order the tree. Invalid JSON SHALL give the same errors as in Format.

#### Scenario: First view
- **WHEN** Tree is selected and the input is `{"user": {"id": 7, "tags": ["a", "b"]}, "ok": true}`
- **THEN** the tree shows `user` closed, marked `{2 keys}`, and `ok` with `true`

#### Scenario: Expand and collapse all
- **WHEN** the user chooses Expand all and then Collapse all
- **THEN** every key and item is shown, and then only the first level

#### Scenario: Keyboard
- **WHEN** focus is on the closed `user` row and the user presses `Right`
- **THEN** `user` opens, and pressing `Left` closes it again

#### Scenario: Very large document
- **WHEN** the user chooses Expand all on a document with 2,000,000 values
- **THEN** the tree opens as many whole levels as fit in 100,000 rows, a note says so, and the window stays responsive

### Requirement: Search in the tree
Tree SHALL have a search field that finds text in keys and in values, ignoring letter case, across the whole document including closed branches. It SHALL show the number of matches and which one is current ("3 of 12"), with Next and Previous buttons; `Enter` SHALL go to the next match and `Shift+Enter` to the previous one. Going to a match SHALL open the branches that hold it, select its row and scroll to it. Matches on screen SHALL be marked.

#### Scenario: Match in a closed branch
- **WHEN** `user` is closed and the user searches for `TAGS` and presses `Enter`
- **THEN** `user` opens, the `tags` row is selected, and the count reads "1 of 1"

#### Scenario: Nothing found
- **WHEN** the user searches for `zzz`
- **THEN** the search says "No matches" and the tree does not change

### Requirement: Copy path and value
The selected row's path SHALL be shown under the tree, with Copy path and Copy value buttons, which SHALL also be in the row's context menu. The path SHALL be a JSONPath: `$` for the document, `.name` for keys made only of letters, digits and underscores that do not start with a digit, `['name']` for other keys, with quotes and backslashes escaped, and `[n]` for array items, counted from 0. Copy value SHALL copy a string's decoded text, any other plain value as written, and an object or array as formatted JSON.

#### Scenario: Path to an item
- **WHEN** the user selects the second item of `tags` in `{"user": {"tags": ["a", "b"]}}` and chooses Copy path
- **THEN** the clipboard holds `$.user.tags[1]`

#### Scenario: Key that needs quotes
- **WHEN** the selected row is the key `content-type` at the top of the document
- **THEN** its path is `$['content-type']`

#### Scenario: Copy a branch
- **WHEN** `tags` is selected and the user chooses Copy value
- **THEN** the clipboard holds the array as JSON indented by the chosen indent
