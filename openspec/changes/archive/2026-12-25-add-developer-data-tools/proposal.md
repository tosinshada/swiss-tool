# Proposal

## Why

Version 0.1.0 covers 16 tools, but several common jobs still send people to a website, often with private data: escaping a string, browsing a large JSON response, signing a test token, formatting a query, or turning a CSV export into JSON. `docs/feature-ideas.md` ranks what DevToys users ask for; this change builds ranks 1 to 6, all of which work fully offline.

## What Changes

Four new tools, which brings the app to 20, and two improvements:

1. **String escape** (new tool). Turn text into an escaped string and back, for JSON, C#, JavaScript, SQL, CSV and regex. Choose LF or CRLF line endings, whether to include the quotes, and whether to compact JSON first.
2. **JSON tree** (JSON formatter). A third mode, Tree, beside Format and Minify: open and close branches, expand or collapse all, search keys and values, and copy the path to a value or the value itself.
3. **Create and sign JWTs** (JWT). A Create mode builds a token from claims and signs it with a secret or private key, for the same 12 algorithms the tool verifies. Decode also accepts tokens in quotes and tokens with no signature.
4. **SQL formatter** (new tool). Format and minify queries for six dialects, without ever changing what the query says. Expand `sp_executesql` calls into runnable SQL.
5. **CSV ↔ JSON** (new tool). Convert both ways with a choice of separator and quoting, and view either result as a table.
6. **XML formatter** (new tool). Format, minify and check XML, pointing to the line of an error, and still format broken XML as far as it can be read.

Smart paste learns to suggest the new tools for SQL, XML, CSV, escaped strings and arrays of objects.

**Reverses a version 1 decision:** `docs/v1-features.md` records "Should the JWT tool also create and sign tokens? No". Item 3 changes that, so the JWT tool now accepts private keys.

**Left out:** JSON compare, which was built and then removed on 25 December 2026 because it is too close to Text compare; JSON repair, JSON with comments, JSONPath queries, JSON to code, XSD and XSLT, JSON ↔ XML, Excel files, encrypted tokens (JWE), and password-protected signing keys. Most have their own rank in `docs/feature-ideas.md`.

## Capabilities

### New Capabilities

- `tools/escape`: escaping and unescaping strings for JSON, C#, JavaScript, SQL, CSV and regex.
- `tools/sql`: formatting and minifying SQL by dialect, and expanding `sp_executesql` calls.
- `tools/csv-json`: converting between CSV and JSON, and showing the rows as a table.
- `tools/xml`: formatting, minifying and checking XML, including XML that is broken.

### Modified Capabilities

- `tools/json`: a Tree mode with search and path copying.
- `tools/jwt`: creating and signing tokens; decoding quoted tokens and tokens with no signature.
- `app/smart-paste`: suggestions for the new tools, and a new message for private keys, which JWT can now use.
- `app/navigation`: the catalog has 20 working tools instead of 16.

## Impact

- **Code:** `swiss-core` gains `escape`, `json_tree`, `sql`, `csv` and `xml` modules and `jwt` signing. `swiss-tool` gains four tool pages, a tree view in the JSON formatter and a Create mode in JWT. The catalog, paste detectors, routes and scenes are extended.
- **Dependencies:** none added. The SQL, CSV and XML readers are written in `swiss-core`, for the reasons given in the design. The tree, table and diff views come from `rune-kit`, and signing uses the crypto crates already present.
- **Security:** the app signs with private keys for the first time. Keys are hidden by default, held in memory only and never saved. `docs/security-advisories.md` says today that Swiss Tool never signs with RSA, so that entry is reviewed and corrected.
- **Settings file:** no new settings. Tool inputs, keys and tokens are still never saved.
- **Design:** the JSON tree, JWT Create and the CSV table are new layouts, so they are drawn on the Claude Design canvas and approved before their pages are built.
- **Docs:** README, `release/README.txt`, `docs/v1-features.md`, `docs/ui-rules.md` and `docs/feature-ideas.md`.
- **Risk:** this is a large change. Each tool is its own task group and can be built, reviewed and released separately.
