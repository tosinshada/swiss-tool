# Proposal

## Why

Steps 3 and 4 built Base64 and the four tools you named, and left a pattern each new tool can copy: logic in `swiss-core`, a page in `swiss-tool`, headless tests, and rendered scenes. Step 5 of the build order is the rest of version 1: the other 11 tools, which still open the placeholder page, and smart paste on Home. Once it is done, every tool in `docs/v1-features.md` works and step 6 (release) can start.

## What Changes

**Encode and decode**

- **URL.** Encode and decode text with percent-encoding. Split a URL into its parts (scheme, user, host, port, path, query and fragment), with the query parameters decoded in a table. Each part can be copied.
- **HTML entities.** Encode and decode text. Decoding understands every named entity in the HTML standard, as well as decimal and hexadecimal references. Encoding can optionally turn every non-ASCII character into a numeric reference.

**Security**

- **Hash.** Hash text or a file with MD5, SHA-1, SHA-2 (224, 256, 384, 512) and SHA-3 (224, 256, 384, 512), all shown at once, as hex or Base64. An optional key turns them into HMACs. Paste an expected value and the matching row is marked, or the page says that nothing matches. Large files are hashed in the background with progress.
- **Password generator.** Choose the length (4 to 128), the character types and whether to avoid look-alike characters, and make 1 to 50 passwords at once. Each one has at least one character of every chosen type, and the page shows its strength in bits. Passwords are shown when made, as you chose, but they are copied with the expiring secret copy and cleared when you leave the page.

**Data and conversion**

- **JSON formatter.** Format with 2 spaces, 4 spaces or tabs, or minify. Validate, pointing to the line and column of the first error. Optionally sort keys. Numbers and key order are kept exactly as written.
- **JSON ↔ YAML.** Convert in both directions, keeping key order. Comments, anchors and other features of YAML that JSON lacks are explained in a note rather than silently lost.
- **Date and timestamp.** Convert between Unix time (seconds or milliseconds, detected and overridable), ISO 8601 and readable dates, in any time zone. The time zone of the PC is the default, and a Now button fills in the current time.
- **Number base.** Convert whole numbers between binary, octal, decimal and hexadecimal, up to 128 bits, with `0x`, `0o` and `0b` prefixes and digit separators accepted.
- **UUID.** Create UUID v4 and v7 and ULIDs, one or up to 1,000 at once, in upper or lower case and with or without hyphens. Inspect an existing ID to see its version and variant, and the time it was made where it holds one.

**Text**

- **Regex tester.** Highlight matches as you type and list each match with its capture groups (numbered and named) and positions, using Rust regex syntax, with the case-insensitive, multi-line, dot-all and verbose flags. The page explains in a note how Rust syntax differs from JavaScript and .NET (no look-around or backreferences).
- **Text compare.** Compare two texts side by side or inline, with word changes highlighted, an option to ignore whitespace at the ends of lines, and counts of added and removed lines.

**App**

- **Smart paste.** Paste on Home (with `Ctrl+V` or a Paste button) and Home suggests up to three matching tools, best match first, such as JWT for a token or Certificate viewer for a PEM certificate. Choosing one opens that tool with the pasted text already in its input, as you chose. Home reads the clipboard only when you paste, and the pasted text is never saved.
- **No more placeholder page.** Every tool in the catalog is built, so the "arrives in a later build" page goes away.

**States.** Each tool gets empty, filled and error states, rendered in light and dark as scenes and compared with the canvas screen whose layout it shares (see the table in `docs/v1-features.md`). Text compare and Home have their own canvas screens.

## Capabilities

### New Capabilities

- `tools/url`: percent-encoding and decoding, and splitting a URL into its parts and query parameters.
- `tools/html`: encoding and decoding HTML entities.
- `tools/hash`: hashing text and files with the supported algorithms, HMAC, and comparing against an expected value.
- `tools/password`: generating passwords with the chosen length, character types and count, their strength, and secret copies.
- `tools/json`: formatting, minifying, validating and sorting JSON, and its error positions.
- `tools/json-yaml`: converting between JSON and YAML in both directions, and what is lost or changed.
- `tools/timestamp`: converting between Unix time, ISO 8601 and readable dates in any time zone.
- `tools/number-base`: converting whole numbers between binary, octal, decimal and hexadecimal.
- `tools/uuid`: generating UUID v4, UUID v7 and ULIDs, singly or in bulk, and inspecting existing IDs.
- `tools/regex`: testing Rust regular expressions with highlighted matches and capture groups.
- `tools/compare`: comparing two texts side by side or inline.
- `app/smart-paste`: pasting on Home, detecting what the text is, suggesting tools and opening them with the text.

### Modified Capabilities

- `app/navigation`: the Home page gains the smart paste area and reads the clipboard when the user pastes (it is currently required never to read it), and the requirement for a page shown by tools not yet built is removed.

## Impact

- **Code:** `swiss-core` gains `url`, `html`, `hash`, `password`, `json`, `yaml`, `timestamp`, `number_base`, `id`, `regex` and `paste` modules (pure logic, no interface code). The catalog gains a paste detector for each tool that has one. `swiss-tool` gains 11 tool pages under `tools/`, the smart paste area on Home, and new scenes. `pages/placeholder.rs` is removed.
- **Dependencies:** `md-5` and `sha3` from the same RustCrypto release line as the step 4 crates; `regex`; a YAML library (`saphyr` or `yaml-rust2`); `jiff` with its bundled time zone database; and possibly a crate for the HTML named entity table. Each is checked for security advisories and recorded in `docs/security-advisories.md` before it is added. URL parsing uses `rune-url` and the diff uses `rune-kit`'s diff view, which are already part of Rune.
- **Settings file:** no changes. Passwords and pasted text are never saved; the existing test that checks Base64 input never reaches the settings file is extended to smart paste and the password generator.
- **Docs:** `docs/v1-features.md` (build status, smart paste behaviour) and `docs/ui-rules.md` (states these tools add, such as the regex match highlights, hash comparison and smart paste suggestions).
- **Risk:** this is the largest step so far, with 11 tools. Each tool is a separate task group that can be finished, tested and reviewed on its own, and smart paste is built last, once every tool it suggests exists.
