# Design

## Context

See `proposal.md` for why, and `specs/` for behaviour. The pattern for a tool is settled and used by all 16: pure logic in a `swiss-core` module; a page in `swiss-tool/src/tools/<id>/` (`mod.rs`, `view.rs`, `tests.rs`); a catalog entry with a paste detector; work over 1 MB on a worker through `Latest`; scenes rendered in light and dark and checked by the accessibility sweep. `ui/tool.rs` already has `code_pair`, `code_input`, `code_output`, `error_line`, `segmented`, `switch` and the Copy controls.

What shapes this change, checked in the code and in the pinned Rune (`24865d7`):

- **`json::parse`** gives a lossless tree (`Node`) that borrows the input and keeps number and string literals as written.
- **`rune_kit::Tree` / `TreeModel`** is a virtualised tree with keyboard use, `insert_branch` for branches whose children are not loaded, `on_toggle`, `on_menu` and `reveal`. The model stores a `String` ID per node, so filling it with every value of a large document would be costly.
- **`rune_kit::Table`** is virtualised, with a sticky header and row selection.
- **`tools/compare/diff.rs`** already shows two texts with the lines that count as equal substituted.
- **Highlighting** covers `sql` and `xml`; only JSON's syntax colours are set in `ui::syntax_theme`.
- **`jwt::Token`** has three part ranges, and `jwt::parse` rejects two parts. `Algorithm` already covers the 12 algorithms.
- **`TextEdit::set_secure`** masks multi-line text as well as single lines, so a pasted PEM key can be hidden.

## Goals / Non-Goals

**Goals:**

- Never change data silently: each tool keeps literals as written, and says so when something cannot be kept.
- Each tool can be finished, reviewed and released without the others.
- No new dependencies.

**Non-Goals:**

- Checking SQL syntax, or XML against a schema.
- One generic "structured data" layer. The tools share `json`, and otherwise have little in common.
- Editing in the tree or the table.

## Decisions

### 1. Catalog and modules

| Tool | ID | Group, after | `swiss-core` module |
|---|---|---|---|
| String escape | `escape` | Encode and decode, HTML entities | `escape` |
| CSV ↔ JSON | `csv-json` | Data and conversion, JSON ↔ YAML | `csv` |
| XML formatter | `xml` | Data and conversion, CSV ↔ JSON | `xml` |
| SQL formatter | `sql` | Data and conversion, XML formatter | `sql` |
| JSON tree | in `json` | | `json_tree` |
| Create JWT | in `jwt` | | `jwt/sign.rs`, `jwt/private.rs` |

Tree and Create are modes of existing tools, not new ones: they work on the same input, and people look for them there.

### 2. Our own SQL, CSV and XML readers

| Need | Considered | Why not |
|---|---|---|
| SQL | `sqlformat` 0.5.1 | Knows three dialects (generic, PostgreSQL, SQL Server) and we need six. Its formatter leaves `-- fmt: off` comments out of the output, which breaks "the query is never changed". We need our own tokenizer anyway for Minify, `sp_executesql` and error positions |
| SQL | `sqlparser` | Builds a syntax tree, so it rejects queries it does not know and drops comments and original spelling |
| XML | `quick-xml`, `roxmltree` | Neither is made for laying out broken XML, the main request behind this tool. `quick-xml` also has two 2026 denial-of-service advisories (RUSTSEC-2026-0194 and 0195) |
| CSV | `csv` | Made to read as much as possible, while the spec needs an error with a position for an unclosed quote. The reader is about 150 lines |

This follows the JSON formatter and the YAML writer, which are our own for the same reason. The cost is more code to test, covered under Risks.

### 3. SQL: tokens, then layout

`sql::tokenize(text, dialect)` returns tokens that cover the input exactly, so joining them gives the input back. The dialect decides quoting (`[x]`, `` `x` ``, `"x"`), string forms (`N'…'`, `E'…'`, `$tag$…$tag$`, `q'[…]'`, MySQL backslashes), comment forms (`#`, nested `/* */`), parameters and the keyword list.

`sql::format` walks the tokens with a stack of open clauses and parentheses. It writes only the tokens' own text, plus whitespace and keyword case. **The safety check:** a debug assertion and a test over every fixture compare the non-whitespace tokens before and after, ignoring keyword case.

`sql::expand` works on tokens before layout: it finds the call, undoes the quotes of the inner statement, splits the parameter list at commas outside parentheses, matches the values and writes `DECLARE` lines. `DECLARE` keeps each parameter's type, so the query plan and results stay close to the original call. Putting values straight into the query was rejected because it loses the types.

### 4. XML: a tolerant scanner

`xml::scan` returns lossless tokens (tag, text, comment, CDATA, processing instruction, doctype) and never fails: text it cannot read becomes one last raw token. `xml::check` walks the tokens and returns the first problem. `xml::format` lays the tokens out with a stack of open elements.

Because checking and formatting are separate, broken input still formats. Entities are never expanded and nothing is ever opened, so external entities and entity bombs have no effect by design. Names declared in the doctype count as defined.

### 5. CSV

`csv::parse` returns rows of fields as ranges into the input, with a flag for quoted fields, so types are detected only on unquoted ones. Auto tries each separator on the first 20 rows and picks the one giving the same number of columns, above one, in most rows; ties go in menu order.

CSV → JSON writes a detected number's own text. JSON → CSV reads through `json::parse`. Both directions fill one `Rows` value (names and cells), which the text output and the table share.

### 6. JSON tree: a flat index, loaded as it opens

`json_tree::Index` is built once, on the worker for large input. It holds one small record per value: parent, key and value ranges into an `Arc<str>` of the input, kind, child count and the position of its next sibling.

- **Opening a branch** adds its children to the `TreeModel` at that moment (`insert_branch` and `on_toggle`), with the record number as the ID. A document with a million values costs what is open.
- **Search** scans the index on a worker, not the model, so closed branches are found. Going to a match loads its ancestors, then calls `reveal`.
- **Expand all** counts rows level by level first and stops at 100,000.
- **Paths** are built from the parents when needed.

*Alternative:* fill `TreeModel` with everything. Rejected because of memory and start-up time on the large documents people ask for this tool to handle.

### 7. JSON compare (removed)

Built, then removed on 25 December 2026: the user judged it too close to Text compare to be a tool of its own. `Pane` and its file handling stay in the shared module, which Text compare and CSV ↔ JSON use.

### 8. JWT signing

- **Keys:** `jwt::private::read` accepts PKCS#8, PKCS#1 and SEC1 PEM, and private JWKs, into a `SigningKey` with the same variants as `keys::KeyPair`, wiped on drop. Encrypted PEM is recognised by its label and refused. Supporting it would mean a password step and another feature of `pkcs8`, and can follow if asked for.
- **Signing:** RS uses PKCS#1 v1.5 with blinding (`RandomizedSigner`), PS uses a random salt the length of the hash, ES uses deterministic ECDSA (RFC 6979) with fixed-width signatures, and EdDSA and HMAC are deterministic. Randomness comes from `getrandom`.
- **Payload:** `json::parse` then `json::minify`, so claims are signed as written. Set times edits the tree and writes it formatted.
- **Speed:** RSA signing runs on a worker through `Latest`, so typing stays smooth with 4096-bit keys.
- **Advisory:** `docs/security-advisories.md` excuses RSA because the app "never decrypts or signs". Signing now happens on the user's own PC, on their action and with blinding, and RUSTSEC-2023-0071 is fixed in the version in use. The entry is rewritten and `cargo audit` run again.
- **Copying the token** uses the normal copy, like the token card in Decode. The key itself has no Copy button.

**Tokens without a signature.** `Token::parts[2]` becomes an empty range at the end, and a new `Outcome::NoSignature` is checked before any key. `jwt::clean` strips matching quotes.

### 9. Smart paste

The table order in the spec fixes the ranks, so the rank constants are renumbered with room for XML, escaped strings and SQL after JSON, and CSV after YAML. CSV comes after YAML because `key: a, b` lines also split evenly.

Every new detector looks at the first characters before doing more, and SQL and CSV examine only the first 64 KB, as YAML does. That keeps the 50 ms limit, which the existing timing test checks.

`Target` gains `CsvToJson` and `JsonToCsvTable`. JWT's `receive` always switches to Decode.

### 10. Design before pages

The JSON tree, JWT Create and the CSV table are not drawn on the canvas. They are designed on the [Swiss Tool: screens](https://claude.ai/artifact/CNfTeTEhVb3VoaJHiRWvnz) canvas in light and dark and approved before their pages are built. String escape, SQL and XML follow the Base64 layout and need no drawing. Logic does not wait for the design.

Scenes: `escape-json`, `escape-error`, `json-tree`, `json-tree-search`, `jwt-create`, `jwt-create-weak`, `jwt-create-key-error`, `jwt-no-signature`, `sql-format`, `sql-executesql`, `sql-error`, `csv-to-json`, `csv-table`, `csv-error`, `xml-format`, `xml-broken`.

## Risks / Trade-offs

- **[The SQL layout may look odd on syntax we did not foresee]** → It can only affect whitespace and keyword case, which the token check enforces. Fixtures cover each dialect, with common table expressions, window functions, `MERGE`, `CASE`, stored procedures and Profiler output.
- **[A dialect's keyword list may change the case of a name]** → Keep is the default, and the lists hold only words that are reserved in that dialect.
- **[Our own readers may be wrong in edge cases]** → XML is tested against well-formed and not-well-formed cases from the W3C XML test suite, once its licence is confirmed to allow committing them. CSV is tested with the RFC 4180 examples and round trips. All three have a test that joined tokens equal the input.
- **[Signing means people paste real private keys]** → Hidden by default, memory only, wiped on drop, never in the element tree while hidden, and covered by the settings-file test. The page suggests a test key from the key generator.
- **[Large tables and trees may be slow]** → Both draw only visible rows. Tests check the number of loaded nodes and rows rather than timing.
- **[The change is large]** → Groups 2 to 8 of the tasks depend only on group 1. Smart paste comes after the tools it opens.

## Migration Plan

No settings change, so there is nothing to migrate and an older version reads the same settings file. An unknown tool ID in favourites or recent tools, after going back to 0.1.0, must be ignored; a test confirms the store already does this. The tools can ship in one release or several, and `docs/v1-features.md` records which.
