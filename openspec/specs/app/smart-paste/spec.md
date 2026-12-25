# app/smart-paste Specification

## Purpose

Smart paste lets the user paste anything on Home and get up to three suggested tools for it, best match first, each opening with the pasted text already in its input, without the clipboard being read at any other time.

## Requirements

### Requirement: Pasting on Home
Home SHALL have a smart paste area. Before anything is pasted, the area SHALL show a short hint, "Paste anything (Ctrl+V) to see which tools can use it", and a Paste button. Pressing `Ctrl+V` while Home is shown and focus is not in a text field, or choosing Paste, SHALL read the clipboard once. Text on the clipboard SHALL be taken as it is; an image on the clipboard SHALL be taken as an image. When the clipboard is empty or holds neither text nor an image, the area SHALL say "The clipboard is empty" and keep any earlier paste.

#### Scenario: Paste with the keyboard
- **WHEN** Home is shown, the clipboard holds a JWT and the user presses `Ctrl+V`
- **THEN** the area shows "You pasted" with the number of characters, a Clear button and the suggestions

#### Scenario: Paste button
- **WHEN** the user chooses Paste with the same token on the clipboard
- **THEN** the result is the same as pressing `Ctrl+V`

#### Scenario: Empty clipboard
- **WHEN** the clipboard is empty and the user chooses Paste
- **THEN** the area says "The clipboard is empty" and no suggestions are shown

### Requirement: What was pasted
After a paste, the area SHALL show "You pasted" with a summary of the content ("671 characters from the clipboard", or "an image, 640 × 480 pixels"), never the content itself, and a Clear button. Clear SHALL return the area to its hint and drop the pasted content from memory. The pasted content SHALL be kept in memory only while Home is shown, and SHALL be dropped when the user leaves Home or pastes again. It SHALL never be saved to disk.

#### Scenario: Clear
- **WHEN** a token was pasted and the user chooses Clear
- **THEN** the area shows the hint and the Paste button again, and no suggestions

#### Scenario: Leaving Home drops the paste
- **WHEN** a token was pasted, the user opens Settings and returns to Home
- **THEN** the smart paste area shows its hint, not the earlier paste

#### Scenario: Never saved
- **WHEN** the user pastes a token on Home and closes the app
- **THEN** no part of the token appears in the saved settings file

### Requirement: Suggestions
After a paste, Home SHALL list up to three suggested tools under "Suggested tools", best match first. Each suggestion SHALL show the tool's name, a one-line reason in plain words, and an Open button; the first SHALL be marked "Best match" when it is a specific match. Text SHALL be checked against these patterns, and each match SHALL suggest its tool:

| Pasted text | Suggested tool | Reason, for example |
|---|---|---|
| Three Base64url parts whose first decodes to a JSON object with `alg` | JWT | "Three Base64url parts with a JSON header, signed with RS256" |
| Two such parts, with no signature | JWT | "A token with no signature" |
| A PEM `CERTIFICATE` block | Certificate viewer | "A PEM certificate" |
| A PEM public key block, or a JWK or JWK Set | JWT | "A public key you can verify tokens with" |
| A JSON object or array | JSON formatter, then JSON ↔ YAML | "Valid JSON, 2 KB" |
| A JSON array of objects | CSV ↔ JSON (JSON → CSV), after the two above | "12 objects, to see as a table" |
| A quoted JSON string with at least one escape | String escape | "An escaped string" |
| Text that starts with `<` and is well-formed XML | XML formatter | "Well-formed XML, 4 KB" |
| Text that starts with a SQL statement, such as `SELECT … FROM`, `INSERT INTO`, `UPDATE … SET`, `DELETE FROM`, `CREATE TABLE`, `WITH … AS (` or `EXEC sp_executesql` | SQL formatter | "A SQL query", or "An sp_executesql call to expand" |
| YAML with at least one `key: value` line that is not JSON | JSON ↔ YAML | "YAML with 12 keys" |
| Two or more lines that split into the same number of columns, by comma, semicolon, tab or pipe, with a first line of names not led by spaces, and at least three lines or three columns | CSV ↔ JSON (CSV → JSON) | "CSV with 5 columns" |
| An absolute URL | URL | "A URL with 3 query parameters" |
| Text with percent-encoded sequences such as `%20` | URL | "Percent-encoded text" |
| Text with HTML entities such as `&amp;` or `&#39;` | HTML entities | "Text with 4 HTML entities" |
| A UUID or ULID | UUID | "A UUID v7, made on 17 Dec 2026" |
| A whole number of 9 to 13 digits, or an ISO 8601 date and time | Date and timestamp | "Unix time: 17 Dec 2026, 18:30 UTC" |
| A number with a `0x`, `0o` or `0b` prefix, or 2 to 31 hex digits with at least one digit and one letter `a` to `f` | Number base | "A hexadecimal number" |
| 32, 40, 64 or 128 hex digits | Hash | "Looks like a SHA-256 hash: compare it" |
| Valid Base64 of at least 8 characters that is not one of the above | Base64 | "Base64 that decodes to 43 bytes of text" |
| An image | QR code (Read) | "An image: read a QR code from it" |

Only the first match in the table SHALL be marked "Best match"; other rows that also match follow it in table order. A token SHALL also suggest Base64, second, with "Decode each part on its own". A PEM private key SHALL suggest no tool, and the area SHALL say that private keys are never suggested to a tool, and that one can be pasted into JWT's Create to sign a token. When fewer than three tools match text, Hash SHALL be offered last with "Get a SHA-256 of the text", unless it is already listed. Detection SHALL take less than 50 milliseconds for text up to 1 MB; for longer text, only the first 1 MB SHALL be examined.

#### Scenario: A token
- **WHEN** the user pastes a JWT signed with RS256
- **THEN** the suggestions are JWT, marked "Best match", with "Three Base64url parts with a JSON header, signed with RS256", then Base64 with "Decode each part on its own", then Hash with "Get a SHA-256 of the text"

#### Scenario: A certificate
- **WHEN** the user pastes a PEM certificate
- **THEN** Certificate viewer is the best match

#### Scenario: A timestamp
- **WHEN** the user pastes `1797532200`
- **THEN** Date and timestamp is the best match, with a reason that gives 17 Dec 2026, 18:30 UTC

#### Scenario: A UUID
- **WHEN** the user pastes `017f22e2-79b0-7cc3-98c4-dc0c0c07398f`
- **THEN** UUID is the best match, with a reason naming UUID v7

#### Scenario: A query
- **WHEN** the user pastes `SELECT id FROM users WHERE id = 1`
- **THEN** SQL formatter is the best match

#### Scenario: A CSV export
- **WHEN** the user pastes three lines, `id,name`, `1,Ann` and `2,Bo`
- **THEN** CSV ↔ JSON is the best match, with the reason "CSV with 2 columns"

#### Scenario: Prose with commas
- **WHEN** the user pastes two lines, `Hello, world` and `Goodbye, moon`
- **THEN** CSV ↔ JSON is not suggested

#### Scenario: An API response
- **WHEN** the user pastes a JSON array of 12 objects
- **THEN** the suggestions are JSON formatter, marked "Best match", JSON ↔ YAML and CSV ↔ JSON

#### Scenario: XML with entities
- **WHEN** the user pastes `<a>x &amp; y</a>`
- **THEN** XML formatter is the best match and HTML entities follows it

#### Scenario: A private key
- **WHEN** the user pastes a PEM private key
- **THEN** no tool is suggested, and the area says one can be pasted into JWT's Create to sign a token

#### Scenario: Plain text
- **WHEN** the user pastes `Hello, world` and no pattern matches
- **THEN** the area says no tool recognises this text and offers Hash with "Get a SHA-256 of the text", not marked "Best match"

#### Scenario: A screenshot
- **WHEN** the clipboard holds an image and the user pastes
- **THEN** QR code is suggested, with the reason "An image: read a QR code from it"

### Requirement: Opening a suggestion
Choosing a suggestion SHALL open its tool with the pasted content already in the tool's input, set up so the result shows at once, and SHALL record the tool as recently opened. The pasted content SHALL replace what the tool's input held before. The tool SHALL then treat the content exactly as if the user had pasted it there. Specifically:

- **Base64:** Decode with Text input, and the alphabet that the content is valid in.
- **URL:** Parts for an absolute URL, otherwise Decode.
- **HTML entities:** Decode.
- **Hash:** Text input; for a pasted hash value, the Expected field instead of the input.
- **JSON formatter, JSON ↔ YAML, CSV ↔ JSON:** the matching direction (YAML → JSON for YAML, CSV → JSON for CSV). CSV ↔ JSON SHALL show the Table view for an array of objects.
- **String escape:** Unescape, with JSON.
- **SQL formatter:** Format, with SQL Server chosen for an `sp_executesql` call and otherwise the dialect left as it was.
- **XML formatter:** the main input.
- **Date and timestamp, Number base, UUID (Inspect), JWT, Certificate viewer:** the tool's main input; JWT in Decode.
- **QR code:** Read, with the pasted image opened.

#### Scenario: Open JWT
- **WHEN** a token was pasted and the user chooses Open on JWT
- **THEN** the JWT page opens with the token in its input, the header and claims decoded, and JWT at the top of the recent tools

#### Scenario: Open Hash with a hash value
- **WHEN** the user pastes `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` and opens Hash
- **THEN** the Hash page opens with that value in the Expected field, not in the input

#### Scenario: Replaces earlier input
- **WHEN** the Base64 input holds `hello`, the user pastes `Zm9vYmFy` on Home and opens Base64
- **THEN** Base64 shows Decode with the input `Zm9vYmFy` and the output `foobar`

### Requirement: Smart paste is accessible
The Paste button and each suggestion's Open button SHALL be reachable with `Tab` and labelled with the tool's name ("Open JWT"). When suggestions appear, a polite announcement SHALL say how many tools were suggested and name the best match.

#### Scenario: Announcement
- **WHEN** the user pastes a token
- **THEN** screen readers hear "3 suggestions. Best match: JWT"
