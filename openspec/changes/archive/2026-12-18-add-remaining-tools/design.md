# Design

## Context

Steps 3 and 4 left a working pattern (see `openspec/changes/archive/2026-12-18-add-app-shell-and-base64/design.md` and `openspec/changes/add-named-tools/design.md`):

- **Logic** lives in `swiss-core`, one module per tool, with unit tests and no interface code. Shared helpers already exist: `when` (UTC dates and relative times, "now" as a parameter), `base64`, `pem`, `pubkey`.
- **Pages** live in `swiss-tool/src/tools/<id>/` as `mod.rs` (state, actions, background work through `Latest`), `view.rs` and `tests.rs`. Shared controls are in `ui/`, tokens in `theme.rs`, the expiring secret copy in `secrets.rs`, and the injectable clock in `clock.rs`.
- **Scenes** in `scenes.rs` are rendered in light and dark by `scripts/render-scenes.ps1`, and `docs/ui-rules.md` records each state.
- **Routing:** `view.rs` sends the 11 unbuilt tools to `pages/placeholder.rs`. The catalog (`swiss-core/src/catalog.rs`) already lists all 16 tools with their ids, groups and search terms.

The canvas draws Home with smart paste ("You pasted · 671 characters from the clipboard · Clear", then "Suggested tools", each with a reason, an Open button and "Best match" on the first). It also draws Text compare (Original and Changed panes with Paste and Open…, Swap sides, Side by side or Inline, Ignore whitespace, Ignore case, and a "4 changed · 1 added" summary). The other nine tools follow the layout of the screen listed for them in `docs/v1-features.md`:

- **Base64 layout (text in, text out):** URL, HTML entities, JSON formatter, JSON ↔ YAML.
- **JWT layout (one input, structured results):** Date and timestamp, Number base, Regex tester.
- **Certificate layout (file input):** Hash.
- **Key generator layout (options, then output):** Password generator, UUID.

Rune facts that shape this design, checked against the pinned source (`24865d7`) and step 4's results:

- **Paste:** Rune delivers `on_paste_content` only to the app root. QR Read already checks there which page is showing, and its Paste button uses `Tx::read_clipboard`. Smart paste reuses both.
- **Text compare:** `rune-kit` re-exports the diff view: `FileDiff::from_texts`, `DiffState` and `DiffView`, with unified (inline) or split (side by side) layouts, word changes and virtual scrolling. `DiffOptions` offers `ignore_edge_whitespace` but not interior whitespace or case.
- **URLs:** `rune-url` is a zero-dependency WHATWG URL parser with percent-encoding and form decoding. It is part of the pinned Rune and not yet a dependency.
- **JSON:** `rune-json` gives errors with byte offset, line and column. However, its `Value` stores numbers as `i64`, `u64` or `f64`, so `1.0` and `12345678901234567890123` would not survive a round trip through it.
- **Time:** `rune-time` has UTC calendar arithmetic but no time zones. `rune-rand` has UUID v4 only.
- **Highlighting:** `rune-highlights` has JSON and YAML lexers for the code editors.

## Goals / Non-Goals

**Goals:**

- Build all 11 tools to their specs, each following the step 3 pattern, so each task group can be finished and reviewed on its own.
- Keep every converter, parser and generator in `swiss-core`, tested against published vectors (RFC 3986, RFC 4231, FIPS 180-4 and 202 examples, RFC 9562, the ULID specification, the HTML entity table).
- Make smart paste a catalog feature: each tool registers its own detector next to its name and search terms, so adding a tool later means adding one entry.

**Non-Goals:**

- Regex replace, other regex syntaxes (PCRE, JavaScript, .NET), and a regex library of saved patterns.
- Negative numbers, two's complement, fixed bit widths and fractions in Number base.
- Multi-document YAML, YAML comments carried into JSON, and JSON5 or JSON with comments.
- UUID versions 1, 3, 5, 6 and 8 for generating (they are recognised when inspecting).
- Three-way merge, directory compare, and patch export in Text compare.
- Smart paste outside Home, and reading the clipboard without a paste.

## Decisions

### 1. Module layout

`swiss-core` gains these pure modules:

| Module | Contents |
|---|---|
| `url` | `encode`, `decode` (with positions for errors), `parts` and `query` built on `rune-url` |
| `html` | `encode` and `decode` with the reference count and the first reference left as it is |
| `hash` | the ten algorithms behind one `Hasher` trait object, HMAC, streaming over `Read`, and `compare` |
| `password` | options, generation and the entropy figure |
| `json` | a lossless tree (decision 3), `format`, `minify`, `sort_keys` and error wording |
| `yaml` | YAML to the `json` tree and back (decision 4) |
| `timestamp` | input reading, unit detection and the result rows over `jiff` (decision 5) |
| `number_base` | parsing and formatting with `u128` |
| `id` | UUID v4 and v7, ULID, parsing and inspection (decision 6) |
| `regex` | compiling with friendly errors, and matching with groups and line and column positions (decision 7) |
| `compare` | the line normalisation for the ignore options (decision 8) |
| `paste` | detectors and ranking (decision 9) |

`swiss-tool` gains one folder per tool under `tools/`, laid out like `tools/base64/`, and `pages/placeholder.rs` is deleted. Where two pages need the same control, it moves into `ui/`:

- `ui::linked_field`: a labelled monospace field with Copy and an error line, used by Number base and Date and timestamp rows.
- `ui::result_rows`: label, value and Copy rows, used by URL parts, Hash, Date and timestamp, and UUID Inspect.
- `ui::code_pair`: the input and output code editors with the working state, taken from Base64, used by JSON formatter, JSON ↔ YAML, URL and HTML entities.

*Alternative:* one crate per tool group. Rejected for the same reason as before: modules give the separation without the overhead.

### 2. Dependencies

Each crate is checked against the RustSec database before it is added, and recorded in `docs/security-advisories.md`.

| Need | Choice | Why |
|---|---|---|
| MD5, SHA-3 | `md-5`, `sha3` | Same RustCrypto release line as `sha1`, `sha2` and `hmac` (`digest` 0.11), so one `Digest` trait covers all ten algorithms |
| Regex | `regex` and `regex-syntax` | The syntax the spec names. `regex-syntax`'s AST parser gives error spans and the `UnsupportedLookAround` and `UnsupportedBackreference` kinds |
| Time zones | `jiff` with `tzdb-bundle-always` and `tz-system` | IANA zones and Windows zone detection with its own mapping, and the same database on every PC. DST handling matches the spec (`Disambiguation::Compatible` gives the earlier time for a fold and moves a gap forward) |
| YAML | `yaml-rust2`, event parser only | Maintained successor to `yaml-rust`. The event API lets us control alias expansion, scalar resolution and markers. `serde_yaml` is unmaintained, and `serde_yml` has an advisory |
| HTML entities | `htmlize` with `unescape` | The full WHATWG named reference table, including the legacy names that may omit `;`. If it fails the advisory or size check, task 1.2 generates the table from WHATWG's `entities.json` into a committed Rust file instead |
| URLs | `rune-url` | Already in the pinned Rune, with zero dependencies |
| Diff | `rune-kit` diff view | Already used by the app |

UUIDs and ULIDs need no crate: `getrandom` (already present) and about 150 lines give v4, v7 and ULID, tested against the RFC 9562 and ULID examples. This avoids the `uuid` and `ulid` crates, which pull in another `rand` and `getrandom` line. `jiff` and `regex` get `[profile.dev.package]` `opt-level = 3`, so tests over large inputs stay quick.

### 3. JSON: a lossless tree of our own

The JSON formatter must keep number and string literals as written, which `rune_json::Value` cannot. `json::parse` therefore builds its own small tree:

```rust
enum Node<'a> { Object(Vec<(Str<'a>, Node<'a>)>), Array(Vec<Node<'a>>), Str(Str<'a>), Num(&'a str), Bool(bool), Null }
struct Str<'a> { raw: &'a str, value: Cow<'a, str> } // raw keeps escapes; value is decoded for sorting and YAML
```

- **Parsing and errors:** a hand-written recursive-descent parser over bytes, with an explicit depth limit of 512. Errors give a byte offset, mapped to line and column by the same counting `rune-json` uses (Unicode scalar values). The parser is about 300 lines and also gives the special messages the spec asks for (comments, trailing commas, single quotes, unquoted keys), which a general-purpose parser does not.
- **Duplicates:** keys found twice in one object are recorded, with the line of the repeat, for the status warning.
- **Writing:** `format` and `minify` write `raw` text, so escapes and numbers come out unchanged. `sort_keys` is a stable sort by `value` code points.
- **JSON ↔ YAML** uses the same tree, so both tools share one notion of JSON and one set of error messages.

*Alternative:* `serde_json` with `preserve_order` and `arbitrary_precision`. Rejected: it rewrites escapes and number forms (`1e3` becomes `1000.0`), and its errors do not explain comments or trailing commas.

### 4. YAML: events in, our own writer out

- **YAML → JSON:** runs `yaml-rust2`'s event parser and builds the `json` tree itself:
  - **Scalars:** plain scalars are resolved with the YAML 1.2 core schema (`null`, `~`, `true`, `false`, integers including `0x` and `0o`, floats). Quoted and block scalars are always strings. Integers and floats are written in JSON's form (`0x1F` becomes `31`), and `.inf` and `.nan` are refused.
  - **Aliases** are expanded by copying the anchored subtree, with a running output-size budget of 10 MB that stops expansion early. This defends against alias bombs.
  - **Keys:** scalar keys become strings. A mapping or sequence as a key is refused.
  - **Notes:** a second `DocumentStart` gives the several-documents error. Custom tags give a note. Comments are found by scanning for `#` at the start of a line or after whitespace, outside the byte ranges of scalars reported by the parser's markers.
- **JSON → YAML:** a small writer of our own (block style, two-space indent, number literals copied as written). A string is quoted with double quotes when plain style would resolve to something else under the core schema, or when it is empty, has leading or trailing spaces, starts with an indicator character, or contains `: ` or ` #`. A string with line breaks is written as a `|` block, with `|-` or `|+` chosen by its trailing line breaks.
- **Tests:** a round-trip property test (JSON → YAML → JSON gives the same tree) runs over the formatter's own test inputs.

*Alternative:* the `yaml-rust2` emitter. Rejected: it cannot keep number literals as written and quotes differently from the spec.

### 5. Date and timestamp on `jiff`

`timestamp::read(input, unit, zone)` returns the instant, how it was read (for the status line), and any DST note:

- **Unix time:** `-?\d+(\.\d+)?`, read as `i128` nanoseconds so decimals stay exact. Unit Auto uses the 100,000,000,000 threshold from the spec.
- **ISO 8601:** `jiff`'s `Timestamp` parser for strings with `Z` or an offset. For strings without, `civil::DateTime` (or `civil::Date` at midnight) is placed in the zone with `Disambiguation::Compatible`, and a note is added when `TimeZone::to_ambiguous_zoned` reports a fold or a gap.
- **Results:** the rows use `jiff` formatting for the readable date (`%A %-d %B %Y, %H:%M:%S %Z`). The relative row reuses `swiss_core::when`, so its wording matches JWT and certificates.
- **Zones:** the PC's zone comes from `jiff::tz::TimeZone::system()`. The zone list comes from `jiff::tz::db().available()`, with UTC pinned first.
- **Time:** the page uses `clock.rs`, fixed at 17 Dec 2026 18:30 UTC in tests and scenes, and refreshes the relative row every 30 seconds with the JWT timer pattern.

### 6. UUIDs and ULIDs without a crate

`id::generate(kind, count, now_ms, rng)` fills random bits from `getrandom`.

- **Ordering in a batch:** UUID v7 uses RFC 9562 method 1: a 12-bit counter in `rand_a`, seeded randomly with its top bit clear and incremented within the same millisecond. ULID adds 1 to the 80-bit random part within the same millisecond, as the ULID specification describes. If the counter overflows, the timestamp is advanced by 1 ms. This keeps a batch of 1,000 strictly increasing.
- **Inspection:** `id::inspect` normalises the input (case, hyphens, braces, `urn:uuid:`) and reads the version and variant bits. It extracts the time for v1 and v6 (100-nanosecond intervals since 15 October 1582), v7 and ULID. Errors name the digit count or the first invalid character, with its position.

### 7. Regex: friendly errors, positions in characters

`regex::compile(pattern, flags)`:

1. **Parse first:** runs `regex_syntax::ast::parse::ParserBuilder` with the flags, so an error carries a span. Look-around and backreferences get the sentence from the spec, and other error kinds get a short rewording of `regex-syntax`'s message.
2. **Build:** only then is `regex::RegexBuilder` built, with a `size_limit` of 10 MB. A size error gives the "too large" message.

`regex::find_all(re, text, limit)` iterates `captures_iter` and maps byte offsets to line and column (characters) with one pass over line starts. It keeps the first 1,000 matches in full and only counts the rest, though all are still highlighted from a cheap `find_iter` over the visible range.

On the page, matching runs through `Latest` when the text is over 1 MB. Highlights are drawn as background spans on the `CodeEditor`, in two shades of the accent at low alpha. An empty match is drawn as a 2-point bar.

### 8. Text compare on the `rune-kit` diff view

The page holds two `CodeEditor`s and a `DiffState`, and recomputes with `FileDiff::from_texts` on each change. Above 10,000 lines this runs through `Latest`. Side by side and Inline map to the diff view's split and unified layouts. Below 720 points of content width, the layout is forced to unified.

**Ignore options.** `DiffOptions::ignore_edge_whitespace` only covers whitespace at the ends of lines, so both options are done by normalising instead:

1. `compare::normalise` builds a key for each line (runs of spaces and tabs removed for Ignore whitespace, lower-cased for Ignore case).
2. The two lists of keys are diffed.
3. The result is mapped back to the original lines, which works because normalising is one line to one line.

Equal lines are shown with the Changed side's text, as the spec says. Task 13.1 confirms whether `FileDiff` can be built from a line alignment that we supply, or whether the texts must be substituted (see Risks).

**Files.** Open… and dropped files are read on a worker, with a 10 MB limit and a UTF-8 check. The label shows the file name. Paste fills the pane from `Tx::read_clipboard`.

### 9. Smart paste: detectors in the catalog

`catalog::Tool` gains `detect: Option<fn(&paste::Input) -> Option<paste::Match>>`. `Match` holds a rank (the row order in the spec's table), a reason string and a `Handoff`. `paste::Input` is either text (cut to its first 1 MB) or an image (its pixel size only).

- **Ranking:** `paste::suggest(input)` runs every detector, sorts by rank, adds the second Base64 suggestion for tokens and the Hash fallback, and keeps three.
- **Speed:** detectors reuse the tools' own parsers on the first 1 MB, such as `jwt::parse`, `pem` and `json::parse` with a depth limit. A unit test asserts that `suggest` takes under 50 milliseconds on a 1 MB input in a release build.
- **Reading the clipboard:** the existing app-root `on_paste_content` handler gains a Home branch, used when Home is showing and focus is not in a text field. The Paste button calls `Tx::read_clipboard`, as QR Read does. Home never calls either at any other time, which a headless test checks with a clipboard spy.
- **Handing over:** `Handoff` is `Text(String)` or `Image(Vec<u8>)` with a target such as `Base64Decode { alphabet }`, `HashExpected` or `QrRead`. `State::open_with(tool, handoff)` calls the tool's `receive(handoff)` before `go`. Each tool module implements `receive`, which replaces its input and sets its mode, as the spec's list describes.
- **Lifetime:** the pasted content sits in `HomeState` as `Zeroizing<String>` (or the image bytes) and is cleared when `State::go_at` leaves Home. Prefs never see it, and the existing settings-file test gains a smart paste case.

### 10. Password generator

- **Characters:** chosen with rejection sampling over `getrandom` bytes into the allowed alphabet, so there is no modulo bias.
- **Every type present:** one character is drawn from each chosen type, the rest from the full alphabet, and the result is shuffled with a Fisher–Yates shuffle driven by the same unbiased source. The entropy figure in the spec ignores this small constraint, as most generators do.
- **Holding and copying:** passwords are held as `Vec<Zeroizing<String>>`, dropped in `State::go_at` when leaving the page, and remade on return. Copy and Copy all go through `secrets::copy_secret`. They are shown, as you chose, so they do appear in the element tree, unlike private keys.

### 11. Hash: streaming in the background

The ten hashers sit behind `Box<dyn DynDigest>` (or `Mac` for HMAC) and are all fed from one read loop with a 1 MB buffer.

- **Files:** the loop runs on a worker through `Latest`. It reports progress through an `Arc<AtomicU64>` that the page polls each frame while working, and stops when a cancel flag is set. Files are never fully loaded into memory.
- **Text:** hashed synchronously up to 1 MB and on a worker above that, like Base64. The line-break choice rewrites line breaks while feeding the hashers rather than copying the text.
- **Compare:** the Expected value is normalised (spaces and colons removed). It is tried as hex, then as Base64, and compared in constant time against each result's bytes.

### 12. Layout and scenes

Each page follows the canvas screen its layout comes from (see Context), and the narrow rules follow Base64 (cards stack below 720 points of content width). Scenes, each rendered in light and dark:

- **URL:** url-encode, url-parts, url-error
- **HTML entities:** html-encode, html-decode
- **Hash:** hash-text, hash-file-working, hash-hmac-match
- **Password generator:** password-default, password-none-chosen
- **JSON formatter:** json-format, json-error
- **JSON ↔ YAML:** yaml-to-json, json-yaml-note
- **Date and timestamp:** timestamp-seconds, timestamp-dst-note
- **Number base:** number-base, number-base-error
- **UUID:** uuid-generate, uuid-inspect
- **Regex tester:** regex-groups, regex-lookaround-error
- **Text compare:** compare-side-by-side (the canvas example), compare-inline
- **Home:** home-paste-token (the canvas example) and home-paste-none

`compare-side-by-side` and `home-paste-token` are compared directly with their canvas screens. The others are reviewed against the canvas screen whose layout they share.

## Risks / Trade-offs

- **[The diff view may not accept our own line alignment for the ignore options]** → Fall back to diffing the normalised texts and then substituting the Changed side's original lines into the displayed hunks. If neither is possible, Ignore whitespace uses `ignore_edge_whitespace` only, Ignore case is left out, and the spec and canvas gap are recorded in `docs/ui-rules.md` for your approval.
- **[Our own JSON parser could disagree with RFC 8259 in edge cases]** → Run it against the JSONTestSuite `y_` and `n_` cases (committed as test fixtures). It must accept every `y_` file and reject every `n_` file.
- **[`jiff`'s bundled time zone database grows the binary by about 200 KB and can go out of date]** → Accepted for offline use. It is updated when `jiff` is upgraded, and the version is noted in `docs/security-advisories.md`.
- **[`yaml-rust2` resolves some YAML 1.1 forms or loses scalar style]** → We resolve plain scalars ourselves from the event's style, so the library's resolution is not used. Tests cover `yes`, `on`, `0o17`, `0x1F`, `~` and `.inf`.
- **[Smart paste detectors might misfire, such as hex words read as numbers]** → The spec's table fixes the order and the narrow patterns. The detector tests include near-misses (a 10-digit phone number, `cafe`, a URL with spaces), and Hash is always a safe fallback.
- **[Eleven tools is a long change]** → Task groups are independent after the shared setup (groups 1 and 2), so each can be finished and reviewed in turn, and smart paste comes last.
- **[Passwords appear in the element tree]** → This is your chosen behaviour. They are still never saved, are dropped on leaving the page, and are copied with the expiring secret copy.

## Migration Plan

- **Settings:** no changes to the settings file.
- **Spec:** the navigation spec's "Opening tools" requirement is replaced by "Opening a tool" (without the placeholder page), and the Home requirement now allows reading the clipboard on paste.
- **Rollback:** reverting the change restores the placeholder page for the 11 tools and removes smart paste.

## Open Questions

- Whether `htmlize` passes the advisory and size check, or the entity table is generated instead (task 1.2). Either way the behaviour is the same.
- The exact scene list for each tool may grow if a state needs its own picture during review.
