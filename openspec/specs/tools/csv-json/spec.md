# tools/csv-json Specification

## Purpose
The CSV ↔ JSON tool converts CSV to JSON and JSON to CSV with a choice of separator and quoting, and shows the rows as a table, offline and live as the user types.

## Requirements

### Requirement: Direction and input
The page SHALL offer a choice of CSV → JSON and JSON → CSV, and a Swap button that moves the output into the input and switches the direction. It SHALL open with CSV → JSON the first time it is opened in a run, and SHALL keep the direction, options and input while the app stays open. The input SHALL accept typing, Paste, an Open… button and a dropped file. A file that is not valid UTF-8 text or is larger than 10 MB SHALL give an error naming the file, and the input SHALL keep its earlier text. The output SHALL be read-only, with Copy and Save as file buttons, and SHALL update as the user types or changes an option. With empty input, the output SHALL show the hint "Paste or type CSV to convert it", or the same for JSON.

#### Scenario: Defaults
- **WHEN** the user opens CSV ↔ JSON for the first time since the app started
- **THEN** CSV → JSON is selected and the output shows the hint

#### Scenario: Drop a file
- **WHEN** the user drops `orders.csv` on the page
- **THEN** the input holds the file's text and the output shows its rows as JSON

### Requirement: Reading CSV
CSV SHALL be read as RFC 4180 describes: fields may be wrapped in double quotes, which may then contain the separator, line breaks and doubled double quotes. Lines SHALL end with LF, CRLF or CR. A leading byte order mark and blank lines SHALL be ignored. Spaces around a field SHALL be kept. Separator SHALL offer Auto, Comma, Semicolon, Tab and Pipe, with Auto as the default; Auto SHALL choose the separator that splits the first rows most evenly, and the status line SHALL name it.

#### Scenario: Quoted field
- **WHEN** the input has the row `1,"Smith, ""Jo""",x`
- **THEN** its fields are `1`, `Smith, "Jo"` and `x`

#### Scenario: Semicolons found
- **WHEN** Separator is Auto and the input is `id;price` and `1;2,50` on two lines
- **THEN** the status line names Semicolon and the row has the fields `1` and `2,50`

### Requirement: CSV to JSON
CSV → JSON SHALL write an array indented with two spaces. With the First row is a header switch on, the default, each later row SHALL be an object with the header's names as keys, in column order; with it off, each row SHALL be an array. With the Detect numbers and booleans switch on, the default, unquoted fields that are JSON numbers as written, `true` or `false` SHALL be written as such; every other field, including one with a leading zero, a quoted field and an empty field, SHALL be a string. An empty header name SHALL become `column N`, and a repeated one SHALL get a number (`name_2`), with a note.

#### Scenario: Types
- **WHEN** the input is `id,zip,ok` and `7,02134,true` on two lines
- **THEN** the output is an array of one object with `"id": 7`, `"zip": "02134"` and `"ok": true`

#### Scenario: Long number kept
- **WHEN** a field is `12345678901234567890`
- **THEN** the output holds `12345678901234567890`, not a rounded number

#### Scenario: No header
- **WHEN** First row is a header is off and the input is `a,b`
- **THEN** the output is an array holding the array `"a"`, `"b"`

### Requirement: Uneven rows
A row with fewer fields than the header SHALL leave out the missing keys. A row with more SHALL put the extra fields under `column N`. A note SHALL say how many rows had a different number of fields and give the line of the first.

#### Scenario: Short row
- **WHEN** the header has 3 names and line 4 has 2 fields
- **THEN** that object has 2 keys and a note says 1 row has a different number of fields, first on line 4

### Requirement: JSON to CSV
JSON → CSV SHALL accept an array of objects, an array of arrays, an array of plain values, or one object, which becomes one row. For objects, the columns SHALL be every key found, in the order first seen, and the header row SHALL be written while Header row is on, the default. Plain values SHALL go in one column named `value`, also in an array that mixes them with objects. Missing keys and `null` SHALL give empty fields. Numbers SHALL be written as in the JSON. A nested object or array SHALL be written as compact JSON in its field, with a note. A key repeated in one object SHALL give a note. A row of one empty field SHALL be written as `""`, so that it is not read back as an empty line. Separator SHALL offer Comma, Semicolon, Tab and Pipe; Quotes SHALL offer When needed and Always; Line endings SHALL offer CRLF, the default, and LF.

#### Scenario: Different keys
- **WHEN** the input is `[{"a":1},{"b":"x,y","a":2}]`
- **THEN** the output is the lines `a,b`, `1,` and `2,"x,y"`

#### Scenario: Always quoted
- **WHEN** Quotes is Always and the input is `[{"a":1}]`
- **THEN** the output is the lines `"a"` and `"1"`

#### Scenario: Nested value
- **WHEN** the input is `[{"tags":["x","y"]}]`
- **THEN** the field is `"[""x"",""y""]"` and a note says nested values were written as JSON

#### Scenario: Not rows
- **WHEN** the input is `42`
- **THEN** an error says CSV needs an array or an object

### Requirement: Table view
The output SHALL offer a Text or Table choice in both directions, Text by default. Table SHALL show the rows under their column names with a row number, scrolling both ways, with the column names staying in view. Selecting a row and pressing `Ctrl+C` SHALL copy it as it is written in the text output. Tables of more than 200 columns SHALL show the first 200, with a note. Copy and Save as file SHALL always use the whole text output.

#### Scenario: JSON array as a table
- **WHEN** the direction is JSON → CSV, the input is an array of 12 objects and the user chooses Table
- **THEN** 12 numbered rows are shown under the objects' keys

#### Scenario: Many rows
- **WHEN** the input has 100,000 rows and Table is chosen
- **THEN** scrolling to the last row stays smooth

### Requirement: Errors
CSV with a quote that is never closed, or with text after a closing quote, and JSON that is not valid SHALL leave the input unchanged, clear the output, and show an error with the line and column. Choosing the error SHALL move the cursor there.

#### Scenario: Unclosed quote
- **WHEN** line 3 of the CSV starts with `"abc` and the quote is never closed
- **THEN** the error points to line 3, column 1 and says the quote that opens there is never closed

### Requirement: Large input
Input over 1 MB SHALL be converted in the background with a working state, keeping the window responsive, and only the result for the newest input SHALL be shown.

#### Scenario: Large file
- **WHEN** the user opens a 10 MB CSV file
- **THEN** the output shows "Working…" until the result appears, and the window stays responsive
