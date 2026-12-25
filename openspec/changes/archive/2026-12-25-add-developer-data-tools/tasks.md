# Tasks

Groups 2 to 8 are independent of each other once group 1 is done. Their order follows the ranking in `docs/feature-ideas.md`.

## 1. Setup and design

- [x] 1.1 Draw the four new layouts (JSON tree with search, JWT Create with its key dialog, JSON compare's list and filter, the CSV table) on the Claude Design canvas in light and dark, following `docs/ui-rules.md`; verify by recording your approval here before tasks 3.3, 4.5, 6.3 and 7.4 start (approved on 24 Dec 2026: canvas page "Data tools", all four layouts and the key dialog)
- [x] 1.2 Set syntax colours for SQL and XML in `ui::syntax_theme` from the existing tokens; verify with the contrast test in `theme.rs`, and that the scenes of existing tools render as before
- [x] 1.3 Move `Pane` and its file reading from `tools/compare` into a shared module that Text compare and CSV ↔ JSON can use, with the tool's own wording for errors; verify that Text compare's tests pass unchanged
- [x] 1.4 Add a test that a settings file naming a tool the app does not have loads without it and keeps the rest; verify it passes, and fix the store if it does not

## 2. String escape (rank 1)

- [x] 2.1 Implement `escape::escape` for the six formats with line endings, quotes, non-ASCII and Compact JSON first; verify with unit tests for each escaping scenario in the spec
- [x] 2.2 Implement `escape::unescape` for the six formats with errors that give line and column; verify with unit tests for each unescaping and error scenario, and a round-trip test over generated text for every format
- [x] 2.3 Add the catalog entry, state, route and page (Escape or Unescape, Format, options, Swap, background work above 1 MB) and `receive` into Unescape; verify with headless tests for Defaults, Swap, the error's cursor move and large input, and the `escape-json` and `escape-error` scenes

## 3. JSON tree (rank 2)

- [x] 3.1 Implement `json_tree::Index`, member counts, sorting and the JSONPath of a value; verify with unit tests for each path scenario, escaped keys, and an index over every JSON fixture that parses
- [x] 3.2 Implement search over the index and the row count for Expand all; verify with unit tests for matches in keys and values, letter case, and the 100,000-row limit
- [x] 3.3 Add Tree to the JSON formatter: branches loaded as they open, Expand all and Collapse all, search with Next and Previous, the selected path, Copy path and Copy value with the context menu; verify with headless tests for each scenario in the spec, that opening a document with 1,000,000 values loads only its first level, and the `json-tree` and `json-tree-search` scenes

## 4. Create and sign JWTs (rank 3)

- [x] 4.1 Accept quoted tokens and tokens with no signature in `jwt::parse`, with the No signature result; verify with unit tests for the new and changed Decode scenarios, and that the other JWT tests still pass
- [x] 4.2 Implement `jwt::private::read` for PKCS#8, PKCS#1 and SEC1 PEM and private JWKs, with errors for public, encrypted and mismatched keys; verify with unit tests over the key fixtures and keys from the key generator in each of its formats
- [x] 4.3 Implement `jwt::sign` for the 12 algorithms, the header, the payload rules and the weak key warnings; verify with the known HS256 token in the spec, the RFC 7515 A.1 and A.2 and RFC 8037 A.4 signatures, and a test that every algorithm's token passes `jwt::check`
- [x] 4.4 Implement Set times on the payload tree; verify with unit tests for adding, replacing in place and leaving other claims as written
- [x] 4.5 Build Decode or Create on the JWT page: payload editor, Algorithm, Type, Key ID, Set times, the signing key dialog (hidden, Show, hidden again on leaving), the coloured token, Copy, Open in Decode, and RSA signing on a worker; verify with headless tests for each Create scenario, that a hidden key is not in the element tree, and the `jwt-create`, `jwt-create-weak`, `jwt-create-key-error` and `jwt-no-signature` scenes
- [x] 4.6 Check a created token of each family with an independent tool (`openssl` for RS, PS, ES and EdDSA; Python's `hmac` for HS) in an ignored-by-default test beside the key generator's; verify it passes with `--ignored`
- [x] 4.7 Extend the settings-file test to signing keys, claims and created tokens, and rewrite the `rsa` entry in `docs/security-advisories.md` now that the app signs; verify the test passes and `cargo audit` reports nothing

## 5. SQL formatter (rank 4)

- [x] 5.1 Implement `sql::tokenize` for the six dialects with the unclosed-text errors; verify with unit tests for each quoting, string, comment and parameter form, and that joined tokens equal the input for every fixture
- [x] 5.2 Implement `sql::format` with keyword case, indent and comma position; verify with unit tests for each Format scenario, and over fixtures for every dialect that the tokens are unchanged and that formatting twice gives the same result
- [x] 5.3 Implement `sql::minify` and the unbalanced parenthesis warning; verify with unit tests for the Minify and warning scenarios, and that minified fixtures keep the same tokens apart from comments
- [x] 5.4 Implement `sql::expand` for `sp_executesql`; verify with unit tests for each expansion scenario, values given by position, `OUTPUT` parameters, and several calls in one script
- [x] 5.5 Add the catalog entry, state, route and page (modes, Dialect, Keywords, Indent, Commas, the expand switch, notes, the "does not check" line) and `receive`; verify with headless tests for Defaults, the switch showing only for SQL Server, the error's cursor move and large input, and the `sql-format`, `sql-executesql` and `sql-error` scenes

## 6. JSON compare, removed

Built, then removed on 25 December 2026 at the user's request, because it is too close to Text compare.

## 7. CSV ↔ JSON (rank 5)

- [x] 7.1 Implement `csv::parse` and separator detection with positioned errors; verify with unit tests for the RFC 4180 examples, each line ending, a byte order mark, and each Reading and Errors scenario
- [x] 7.2 Implement CSV → JSON with headers, types and uneven rows; verify with unit tests for each scenario
- [x] 7.3 Implement JSON → CSV with separators, quoting and nested values; verify with unit tests for each scenario, and a round trip of flat rows through both directions
- [x] 7.4 Add the catalog entry, state, route and page (direction, Swap, options, Open… and drop, Text or Table, notes, background work above 1 MB) and `receive`; verify with headless tests for each page scenario, that 100,000 rows draw only the visible ones, and the `csv-to-json`, `csv-table` and `csv-error` scenes

## 8. XML formatter (rank 6)

- [x] 8.1 Write well-formed and not-well-formed XML cases equivalent to those of the W3C XML test suite, which is not downloaded or committed; verify the fixtures README records the choice
- [x] 8.2 Implement `xml::scan` and `xml::check`; verify that joined tokens equal the input for every fixture, that the well-formed cases pass and the others report an error, and unit tests for each error scenario
- [x] 8.3 Implement `xml::format` and `xml::minify`, including broken input; verify with unit tests for each Format, Minify, broken XML and entity scenario, and that only whitespace between tags changes for every fixture
- [x] 8.4 Add the catalog entry, state, route and page (modes, Indent, the error with its cursor move, the best-effort note, background work above 1 MB) and `receive`; verify with headless tests for each page scenario and the `xml-format` and `xml-broken` scenes

## 9. Smart paste and navigation

- [x] 9.1 Add detectors for the new tools and for tokens with no signature, renumber the ranks, and change the private key message; verify with unit tests for each row and scenario in the smart paste spec, near-misses (prose with commas, `key: a, b` lines, HTML fragments, sentences that start with "Select" or "Update"), and the 50 ms timing test in a release build
- [x] 9.2 Wire Open on each new suggestion to the mode the spec names; verify with headless tests for a token, a query, an `sp_executesql` call, a CSV export, an array of objects, an escaped string and XML
- [x] 9.3 Update the navigation test to the full catalog; verify that all 20 tools open their own page

## 10. Design match, rules and docs

- [x] 10.1 Add every new scene to `scripts/render-scenes.ps1`, and one per new page and dialog to `SCALE_SCENES`; verify the script renders them in light and dark and at scale 2, and that the accessibility sweep passes
- [x] 10.2 Compare the new scenes with the canvas, fix differences or list them under Accepted gaps in `docs/ui-rules.md`; verify by recording your approval here (approved on 25 Dec 2026, with the gaps listed there)
- [x] 10.3 Add the new states to `docs/ui-rules.md` (tree and search, Create and its key, list of differences, table, best-effort result); verify every new scene is described
- [x] 10.4 Update `docs/v1-features.md` (the signing decision, the new tools and what is no longer a next candidate), the tool lists in `README.md`, `release/README.txt` and `release/notes.md`, and mark ranks 1 to 6 as built in `docs/feature-ideas.md`; verify each file names the new tools
- [x] 10.5 Update the Purpose of `openspec/specs/tools/jwt/spec.md`, which says the tool never creates or signs tokens, and of `openspec/specs/tools/json/spec.md` to mention the tree; verify neither contradicts this change before it is archived

## 11. Final checks

- [x] 11.1 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo test --workspace -- --ignored` and `cargo audit`; verify all pass
- [x] 11.2 Check in the real app on Windows and record the results here: sign a token with a pasted private key and verify it with its public key; browse and search a JSON file of over 5 MB; open a CSV exported from Excel and scroll its table; expand a real `sp_executesql` call; format a broken XML file; and complete each new tool's main task with the keyboard and Narrator (checked by the user on 25 Dec 2026: all passed)
- [x] 11.3 Run `openspec validate add-developer-data-tools --strict` and verify it passes
