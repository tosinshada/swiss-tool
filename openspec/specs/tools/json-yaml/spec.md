# tools/json-yaml Specification

## Purpose

The JSON ↔ YAML tool converts JSON to YAML and YAML to JSON, keeping key order and explaining anything that cannot be carried across, offline and live as the user types.

## Requirements

### Requirement: Direction
The page SHALL offer a choice of JSON → YAML and YAML → JSON, and a Swap button that moves the output into the input and switches the direction. It SHALL open with JSON → YAML the first time it is opened in a run, and SHALL keep the direction and input while the app stays open. The input and output SHALL be code editors with highlighting for their language; the output SHALL be read-only, with Copy and Save as file buttons. The output SHALL update as the user types or changes the direction.

#### Scenario: Defaults
- **WHEN** the user opens JSON ↔ YAML for the first time since the app started
- **THEN** JSON → YAML is selected and the output shows the hint "Paste or type JSON to convert it"

#### Scenario: Swap
- **WHEN** the input is `{"a": 1}`, the output is `a: 1`, and the user chooses Swap
- **THEN** the direction is YAML → JSON, the input is `a: 1`, and the output is the JSON object with `"a": 1`

### Requirement: JSON to YAML
JSON → YAML SHALL write block-style YAML 1.2 with two-space indents, keeping key order and number literals as written. Strings SHALL be written without quotes unless they would read as another type or contain characters that need quoting, in which case they SHALL be quoted. Strings containing line breaks SHALL be written as literal blocks (`|`). Empty objects and arrays SHALL be written as `{}` and `[]`. JSON errors SHALL be reported as in the JSON formatter, with line and column, leaving the input unchanged.

#### Scenario: Nested object
- **WHEN** the input is `{"name": "api", "ports": [80, 443], "tls": {"enabled": true}}`
- **THEN** the output is `name: api`, then `ports:` with `- 80` and `- 443` indented two spaces, then `tls:` with `enabled: true` indented two spaces

#### Scenario: Strings that look like other types
- **WHEN** the input is `{"a": "true", "b": "123", "c": "", "d": "null"}`
- **THEN** each of the four values is quoted in the output, so it reads back as a string

#### Scenario: Multi-line string
- **WHEN** a value is `"line one\nline two"`
- **THEN** it is written as a `|` block with the two lines

### Requirement: YAML to JSON
YAML → JSON SHALL read YAML 1.2 using the core schema and write JSON indented with two spaces, keeping key order. Anchors and aliases SHALL be expanded. Keys that are numbers, booleans or null SHALL become strings. A note SHALL say when comments were dropped, when custom tags were ignored, and that values such as `yes`, `no` and `on` stay strings in YAML 1.2. YAML errors SHALL leave the input unchanged and give the line and column of the problem.

#### Scenario: Simple mapping
- **WHEN** the input is `name: api` and `replicas: 3` on two lines
- **THEN** the output is the JSON object with `"name": "api"` and `"replicas": 3`, in that order

#### Scenario: Aliases expanded
- **WHEN** the input defines `base: &b {x: 1}` and `copy: *b`
- **THEN** the output has `"copy"` equal to `{"x": 1}`

#### Scenario: Comments dropped
- **WHEN** the input contains `# replicas for prod`
- **THEN** the output has no comment and a note says comments are not kept in JSON

#### Scenario: YAML 1.1 booleans
- **WHEN** the input is `enabled: yes`
- **THEN** the output has `"enabled": "yes"` and the note explains that YAML 1.2 reads `yes` as a string

### Requirement: What cannot be converted
YAML → JSON SHALL refuse, with an error naming the line, input that has more than one document, a key that is a mapping or sequence, or a value of `.inf`, `-.inf` or `.nan`. Input whose expanded aliases would make output larger than 10 MB SHALL be refused with an error saying so, rather than expanded.

#### Scenario: Several documents
- **WHEN** the input has two documents separated by `---`
- **THEN** the error says the YAML has 2 documents and that one is converted at a time

#### Scenario: Not a number
- **WHEN** the input is `ratio: .nan`
- **THEN** the error says JSON has no value for not-a-number, on line 1

#### Scenario: Alias bomb
- **WHEN** the input nests aliases so that it would expand past 10 MB
- **THEN** the conversion stops with an error saying the expanded result is too large, and the window stays responsive
