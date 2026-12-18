# Tasks

## 1. Setup and dependencies

- [ ] 1.1 Add `md-5` and `sha3` from the RustCrypto line already in use (`digest` 0.11), `regex` and `regex-syntax`, `jiff` with `tzdb-bundle-always` and `tz-system`, and `yaml-rust2` as workspace dependencies with only the features in use, plus `rune-url` at the pinned Rune revision; add the optimised dev profiles for `jiff`, `regex-automata` and `sha3`; check each new crate against the RustSec database and add it to `docs/security-advisories.md`; verify `cargo build --workspace` succeeds and `cargo audit` reports nothing
- [ ] 1.2 Decide the HTML entity table: check `htmlize` (with `unescape`) for advisories, size and legacy no-semicolon names; if it falls short, generate the table from WHATWG's `entities.json` into a committed Rust file with a script in `scripts/`; record the choice here and verify a throwaway test decodes `&amp;`, `&hellip;`, `&notin;` and `&amp` without a semicolon
- [ ] 1.3 Commit the JSONTestSuite `y_` and `n_` parsing cases under `crates/swiss-core/tests/fixtures/json/` with their licence, and verify the files are present and listed in the fixtures README

## 2. Shared app pieces

- [ ] 2.1 Add `ui::linked_field`, `ui::result_rows` and `ui::code_pair` (design decision 1), moving Base64's input and output editors into `code_pair` without changing how Base64 looks; verify Base64's headless tests and its scenes are unchanged
- [ ] 2.2 Add `Handoff` and `State::open_with(tool, handoff)` with a `receive` hook on each tool state (no-op for tools not yet built), and the Home branch of the app-root paste handler that does nothing yet; verify a headless test that `open_with` records the tool in recent history and shows its page

## 3. URL

- [ ] 3.1 Implement `url::encode` and `url::decode` (unreserved set, upper-case hex, Form encoding, `%` and UTF-8 errors with positions); verify unit tests for every Encode and Decode scenario in the URL spec, including RFC 3986 examples
- [ ] 3.2 Implement `url::parts` and `url::query` on `rune-url` (all parts, "None", default ports marked, form-decoded parameters in order with repeats and empty values, the not-a-full-URL error); verify unit tests for the Parts and Query parameters scenarios
- [ ] 3.3 Build the URL page (Encode, Decode and Parts, Form encoding, `code_pair` for text, `result_rows` with a hidden password and the parameter table for Parts, Copy everywhere) and `receive`; verify headless tests for typing, each mode, Copy of a part, Show password, and the url-encode, url-parts and url-error scenes

## 4. HTML entities

- [ ] 4.1 Implement `html::encode` (five characters, optional hex references for non-ASCII with one reference per code point) and `html::decode` (named, decimal and hex references, U+FFFD for invalid code points, unknown names left as they are, counts); verify unit tests for every scenario in the HTML entities spec
- [ ] 4.2 Build the HTML entities page (Encode or Decode, the non-ASCII switch, `code_pair`, the status line, Copy and Save as file) and `receive`; verify headless tests for typing and switching, and the html-encode and html-decode scenes

## 5. Hash

- [ ] 5.1 Implement `hash`: the ten algorithms over one streaming loop, Text with LF or CRLF line breaks, HMAC with Text, Hex or Base64 keys, the three output formats, and `compare` (hex with spaces and colons, Base64, length matches); verify unit tests with the FIPS and RFC 4231 values from the Hash spec and the line-break example
- [ ] 5.2 Add file hashing on a worker through `Latest` with a 1 MB buffer, progress through an atomic counter, and cancel; verify a test that a 200 MB generated file hashes without its size in memory and that cancel stops it
- [ ] 5.3 Build the Hash page from the certificate layout (Text or File, drop area, file name and size, results with Copy, the MD5 and SHA-1 note, hidden HMAC key with Show, Expected field with Matches, progress and Cancel, the several-files note) and `receive` for text and for a hash value into Expected; verify headless tests for each spec scenario using `drop_files` and `resolve_file_dialog`, and the hash-text, hash-file-working and hash-hmac-match scenes

## 6. Password generator

- [ ] 6.1 Implement `password::generate` (unbiased rejection sampling, one of each chosen type then a shuffle, look-alikes removed) and `password::strength`; verify unit tests that 10,000 passwords always hold every chosen type and no excluded character, a chi-squared check on character frequencies, and the strength figures from the spec
- [ ] 6.2 Build the Password generator page from the key generator layout (Length slider and field in step, four type switches, Avoid look-alikes, How many, strength line, the list with Copy and Copy all through `secrets::copy_secret`, the clipboard note, the nothing-chosen message), dropping passwords on leaving the page and remaking them on return; verify headless tests for the defaults, field correction on blur, Generate again, the secret copy following Settings, leaving and returning, and the password-default and password-none-chosen scenes

## 7. JSON formatter

- [ ] 7.1 Implement `json::parse` into the lossless tree (design decision 3) with line and column errors, the plain-language messages for comments, trailing commas, single quotes and unquoted keys, duplicate key records, a BOM skip and a depth limit; verify unit tests for each error scenario and that every JSONTestSuite `y_` file parses and every `n_` file is rejected
- [ ] 7.2 Implement `json::format`, `json::minify` and `json::sort_keys` keeping raw literals; verify unit tests for the Format, Minify, Numbers kept as written and Nested sort scenarios
- [ ] 7.3 Build the JSON formatter page (Format or Minify, Indent, Sort keys, `code_pair` with JSON highlighting, Valid JSON status, the error that moves the cursor, the duplicate key warning, background work above 1 MB) and `receive`; verify headless tests for each spec scenario and the json-format and json-error scenes

## 8. JSON ↔ YAML

- [ ] 8.1 Implement `yaml::to_json` on `yaml-rust2` events: core schema resolution, alias expansion with the 10 MB budget, string keys, the refusals (several documents, complex keys, `.inf`, `.nan`), and the notes for comments, custom tags and YAML 1.1 booleans; verify unit tests for every YAML → JSON and cannot-convert scenario, including an alias bomb that stops quickly
- [ ] 8.2 Implement `yaml::from_json`, the block-style writer with the quoting rules and `|` blocks; verify unit tests for the JSON → YAML scenarios and a round-trip test (JSON → YAML → JSON gives the same tree) over every JSON fixture
- [ ] 8.3 Build the JSON ↔ YAML page (direction, Swap, `code_pair` with JSON and YAML highlighting, notes, errors with line and column) and `receive`; verify headless tests for each spec scenario and the yaml-to-json and json-yaml-note scenes

## 9. Date and timestamp

- [ ] 9.1 Implement `timestamp::read` and the result rows on `jiff` (Unix seconds and milliseconds with the Auto threshold, ISO 8601 with and without offsets, dates alone, the range error, the DST fold and gap notes, the ISO week and day of the year); verify unit tests for every scenario in the Date and timestamp spec, using fixed zones
- [ ] 9.2 Build the Date and timestamp page from the JWT layout (input with status line, Unit choice, searchable Time zone choice defaulting to the PC's zone, `result_rows` with Copy, Now, the 30-second refresh through `clock.rs`) and `receive`; verify headless tests for typing, overriding the unit, choosing Asia/Tokyo by search, Now at the fixed clock, and the timestamp-seconds and timestamp-dst-note scenes

## 10. Number base

- [ ] 10.1 Implement `number_base` parsing and formatting on `u128` (prefixes, separators, either case, the wrong-digit, too-large and negative errors, grouping, upper or lower case hex, bits and bytes); verify unit tests for every scenario in the Number base spec
- [ ] 10.2 Build the Number base page (four `linked_field`s updating each other, the errors beside the field being typed in, Group digits, Upper case hex, the status line) and `receive`; verify headless tests for each spec scenario and the number-base and number-base-error scenes

## 11. UUID

- [ ] 11.1 Implement `id::generate` for UUID v4, UUID v7 (with the counter from design decision 6) and ULID, with the case and hyphen options; verify unit tests for the formats, that 1,000 v7 and ULID values made in the same millisecond are strictly increasing, and counter overflow
- [ ] 11.2 Implement `id::inspect` (input forms, version, variant, times for v1, v6, v7 and ULID, nil and max, length and character errors); verify unit tests with the RFC 9562 Appendix A examples, the ULID specification example and every Inspect scenario
- [ ] 11.3 Build the UUID page from the key generator layout (Generate or Inspect, Type, How many, Upper case, Hyphens, the ID list with Copy all, single Copy and Save as file, Inspect rows with Copy) and `receive` into Inspect; verify headless tests for the default v4 on opening, a bulk batch, each Inspect scenario, and the uuid-generate and uuid-inspect scenes

## 12. Regex tester

- [ ] 12.1 Implement `regex::compile` (AST parse first for spans, the look-around and backreference sentence, the size limit) and `regex::find_all` (matches with numbered and named groups, "did not take part", line and column in characters, the 1,000 limit with a full count); verify unit tests for every scenario in the Regex tester spec
- [ ] 12.2 Build the Regex tester page from the JWT layout (Pattern with the syntax caption, four flag switches, Test text with alternating highlights and empty-match markers, the match list that selects and scrolls, the error under the pattern, background work above 1 MB); verify headless tests for each spec scenario and the regex-groups and regex-lookaround-error scenes

## 13. Text compare

- [ ] 13.1 Find out whether `rune-kit`'s `FileDiff` accepts a line alignment we supply or display text substituted after diffing, implement `compare::normalise` and the mapping for Ignore whitespace and Ignore case (design decision 8), and record which route was taken here, or apply the fallback in the design's Risks; verify unit tests for the Whitespace and Case scenarios
- [ ] 13.2 Build the Text compare page from the canvas (Original and Changed panes with Paste, Open… and drop, source labels, Swap sides, Side by side or Inline with the narrow-window rule, Ignore whitespace and Ignore case, the summary, background work above 10,000 lines, the not-text and too-large errors); verify headless tests for each spec scenario using `drop_files` and `resolve_file_dialog`, and the compare-side-by-side and compare-inline scenes

## 14. Smart paste and the end of the placeholder page

- [ ] 14.1 Add `detect` to `catalog::Tool` and implement `paste::suggest` with a detector for each row of the smart paste table, the extra Base64 suggestion for tokens, the private-key message and the Hash fallback; verify unit tests for every row, each Suggestions scenario, the near-misses from the design's Risks, and that `suggest` takes under 50 ms on 1 MB of text in a release build
- [ ] 14.2 Build the smart paste area on Home from the canvas (hint and Paste, `Ctrl+V` through the app-root handler when focus is not in a text field, "You pasted" with the summary and Clear, Suggested tools with Best match, reasons and Open buttons labelled with the tool name, the empty-clipboard message, the polite announcement), with the paste held in memory and dropped on leaving Home; verify headless tests for each smart paste scenario, and that Home reads the clipboard only on paste by spying on clipboard reads while opening Home and refocusing the window
- [ ] 14.3 Wire Open on each suggestion through `State::open_with` so each tool receives the content as the spec lists; verify headless tests for Open JWT, Open Hash with a hash value, Replaces earlier input, and an image opening in QR Read
- [ ] 14.4 Remove `pages/placeholder.rs` and its route, update the navigation tests to the new "Opening a tool" requirement, and extend the settings-file test so pasted text and generated passwords never reach it; verify headless tests that each of the 16 tools opens its own page, and the home-paste-token and home-paste-none scenes

## 15. Design match, rules and docs

- [ ] 15.1 Register the scenes from design decision 12 in `scenes.rs` and `scripts/render-scenes.ps1`; verify the script renders every scene in light and dark into `target/snaps/`
- [ ] 15.2 Compare home-paste-token and compare-side-by-side with their canvas screens, and every other new scene with the canvas screen whose layout it shares; fix visible differences or record each accepted gap in `docs/ui-rules.md`, and get your approval of the comparison
- [ ] 15.3 Update `docs/ui-rules.md` with the states these tools add (smart paste suggestions, regex highlights and empty-match markers, hash progress and Matches, linked fields, DST and YAML notes, shown passwords copied as secrets); verify every new scene's state is described
- [ ] 15.4 Update `docs/v1-features.md`: build status (step 5 done), how smart paste behaves, the time zone database being bundled, and the result of the manual checks in 16.2; verify the document mentions each of these

## 16. Final checks

- [ ] 16.1 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --workspace -- --ignored` and `cargo audit`, and verify all pass
- [ ] 16.2 Check in the real app on Windows: paste a token, a certificate and a screenshot on Home and open each suggestion; hash a file of over 1 GB and cancel one; copy a password and confirm Windows clipboard history (`Win+V`) does not list it and it is cleared after the chosen time; confirm the Date and timestamp page defaults to this PC's time zone; open two files in Text compare by drag and drop; record the results here
- [ ] 16.3 Run `openspec validate add-remaining-tools --strict` and verify it passes
