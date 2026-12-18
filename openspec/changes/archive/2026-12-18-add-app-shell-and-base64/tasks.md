# Tasks

## 1. Setup and dependencies

- [x] 1.1 Add `rune-base64` as a git dependency at the pinned revision (same URL and rev as the other Rune lines) and enable `rune`'s `native-file-dialog` feature; check each new crate against the RustSec advisory database (`cargo audit` or the advisory site) and verify `cargo build --workspace` succeeds
- [x] 1.2 Choose the JSON parser for the "looks like JSON" check (`rune-json` if it exposes a parser, otherwise `serde_json` after an advisory check) and verify `cargo build --workspace` succeeds
- [x] 1.3 Split `swiss-tool` into the modules from design decision 1 (`state`, `theme`, `prefs`, `shell/`, `pages/`, `tools/`) with the existing behaviour unchanged, and verify the existing sidebar test still passes

## 2. Core logic in swiss-core

- [x] 2.1 Add `search_terms` to `catalog::Tool`, with terms for every tool and `b64`, `base 64`, `encode`, `decode`, `data uri` for Base64; verify a test that every tool has at least one term and the existing catalog tests pass
- [x] 2.2 Implement `base64::encode` for Standard (padded) and URL-safe (unpadded); verify unit tests with the RFC 4648 section 10 vectors and the spec examples (`fo` → `Zm8=`, `héllo` → `aMOpbGxv`, `ü?>` → `w7w_Pg`)
- [x] 2.3 Implement `base64::decode` with whitespace stripping, optional padding, original-position error mapping, the impossible-length error and the wrong-alphabet detection; verify unit tests for every scenario in the Base64 spec's decode and error requirements
- [x] 2.4 Implement `base64::inspect` (text, JSON flag, PNG/JPEG/GIF/WebP signature, binary), the hex dump of the first 256 bytes, and suggested file names and extensions; verify unit tests for each content kind, a truncated image signature, and name suggestions with and without an input file name
- [x] 2.5 Implement `search::rank` (name prefix, word prefix, search term, group or summary; ties in sidebar order; tab filtering; actions by label); verify unit tests for `base`, `b64`, `zzz`, each tab, and the empty-query ordering with and without recent tools
- [x] 2.6 Implement `history` (favourites in insertion order; recent list with move-to-top, limit of 10, unknown-ID filtering; relative time "Just now", minutes, hours, "Yesterday", weekday, date, with "now" passed in); verify unit tests for each rule and each wording boundary

## 3. Theme and saved settings

- [x] 3.1 Implement `theme.rs`: the Workbench light and dark tokens from the canvas, the `Kit` built over `Kit::neutral`, the extra `Workbench` tokens, the Home and Settings glyphs, and resolution of System, Light and Dark; verify a headless test that `set_system_dark` switches the theme only when the setting is System
- [x] 3.2 Set `AppSpec.families` to `("Segoe UI Variable Text, Segoe UI, Inter", "ui-monospace")` and page titles to `Family::Named("Segoe UI Variable Display, Segoe UI Variable Text, Segoe UI")`; verify by rendering the `base64-encode` scene and confirming the body, title and Base64 text use Segoe UI Variable Text, Segoe UI Variable Display and Cascadia Mono (record in `docs/ui-rules.md` which face titles actually get)
  - Result: body text and titles resolve to the Segoe UI Variable family and code to Cascadia Mono; Rune reports only the family, so the Display optical size is not confirmed. Recorded in `docs/ui-rules.md`.
- [x] 3.3 Call `Tx::set_color_scheme` when the resolved mode changes, so the title bar matches; verify by running the app and switching the theme in Settings (manual check, noted in the PR)
- [x] 3.4 Implement `prefs.rs`: load and save the theme, favourites, recent, open groups and sidebar width under `version: 1`, move an unparseable file aside before opening, and drop unknown tool IDs; verify tests using `RUNE_PREFS_DIR` with a temporary folder for round trip, corrupt file kept as `prefs.bad-*.json`, and unknown IDs ignored
  - Tests use `Store::at` with a temporary folder rather than `RUNE_PREFS_DIR`: setting an environment variable is `unsafe` in edition 2024 and the workspace forbids unsafe code. A damaged file is moved aside by Rune as `prefs.json.bad`, then renamed to `prefs.bad-<time>.json`.
- [x] 3.5 Save the window placement on close and after moves (debounced), restore it in `on_ready`, and handle a position that is off every display (display list if Rune has one, otherwise the fallback in design decision 10, with the choice noted here); verify by moving the window, restarting, and seeing the same placement (manual check)
  - Built with `App::on_placement` (writes at most once a second, flushed on close) and `App::window_placement`. Rune checks the saved position against the displays itself and keeps only the size when it is off every display, so the fallback in design decision 10 is Rune's. Checked by hand: placement was kept across a restart.
- [x] 3.6 Verify no tool input is written: a test types into Base64, saves the prefs, and asserts the prefs file does not contain the typed text

## 4. App shell and navigation

- [x] 4.1 Implement `State`, `Page` and `State::open` (records recent tools, opens the tool's group, closes search) and start on Home; verify headless tests for the starting page, recent ordering when tools are opened, and the group opening for the current tool
- [x] 4.2 Build the Workbench sidebar: app name with search button, Home, Favourites, Recent and Settings links, the "Tools" heading, collapsible groups with expanded state, and the current item marked; verify headless tests that click a group heading and a tool, and an `accessibility_json` check for the current page and expanded states
- [x] 4.3 Build the shared tool header (heading, description, favourite star with matching label) and the placeholder page for tools not yet built; verify a headless test that the star toggles the favourite and its label, and that opening Hash shows the placeholder
- [x] 4.4 Build the Home page (favourite cards, up to five recent rows with relative time, empty messages, no clipboard access); verify headless tests for the first-run and filled states and that a card opens its tool
- [x] 4.5 Build the Favourites and Recent pages with their empty states and remove action; verify headless tests for removing a favourite (reflected on Home and the star) and for the 10-tool limit
- [x] 4.6 Add `Ctrl+,` for Settings and keyboard activation of every sidebar item; verify a headless test that opens Base64 using only `Tab` and `Enter`, and that `Ctrl+,` opens Settings
- [x] 4.7 Set the 640 × 480 minimum size and configure `SplitView::main_min_width` with `sidebar_peek` for windows narrower than 800; verify a headless test with `set_viewport(700, 600)` that the sidebar is hidden, the "Show navigation" button is labelled, and choosing a page hides the slide-in sidebar again
  - Narrow windows use the app's own slide-in drawer (`view::narrow_layout`) rather than `SplitView::sidebar_peek`, so the drawer, scrim and focus behave like search. The test builds the runtime at 700 × 600.

## 5. Search

- [x] 5.1 Build the search overlay (modal dialog labelled "Search", labelled query field, results with headings and group names, active option exposed, five tabs) using `search::rank`; verify headless tests for the empty-query lists, typing `base`, and the Favourites tab
- [x] 5.2 Wire `App::on_key_capture` for `Ctrl+K` (toggle, even while typing), `Esc`, `Up`, `Down`, `Enter`, `Ctrl+Tab` and `Ctrl+Shift+Tab`, with focus return on close; verify headless tests that `Ctrl+K` in the Base64 input types no `k`, that `Esc` returns focus to the input, and that `Down` then `Enter` opens the second result
  - The query field uses `El::on_key_preview` so `Up`, `Down` and `Enter` reach search before the text field takes them.
- [x] 5.3 Add the quick actions (Go to Home, Open Settings, Add to or Remove from favourites for the open tool) and close on outside click; verify headless tests for toggling a favourite with `fav` and `Enter`, and that clicking the scrim closes search without activating the page behind
- [x] 5.4 Trap focus inside search; verify a headless test that repeated `Tab` never focuses an element outside the dialog

## 6. Settings page

- [x] 6.1 Build the Settings page (Theme select, read-only `Ctrl+K`, offline statement, Clear history with a "History cleared" message and disabled when empty, version line); verify headless tests that choosing Dark switches the theme immediately, and that Clear history empties the recent list but keeps favourites

## 7. Base64 tool

- [x] 7.1 Build the Base64 page layout from the canvas: header, the three labelled radio groups, input and output cards with `CodeEditor`, status lines, and the empty-state hint; verify the `base64-empty` scene renders and a headless test checks every control's label in `accessibility_json`
- [x] 7.2 Wire live encoding and decoding for text input with the generation counter, synchronous up to 1 MB and on a worker above it, with the working state; verify headless tests for typing, choice changes, the stale-result scenario and the working state
- [x] 7.3 Show decode errors beside the input with the input unchanged, including the "switch to URL-safe" button; verify headless tests for the invalid character, wrong alphabet (button selects URL-safe and shows output) and the error clearing once fixed
- [x] 7.4 Show decoded output by kind: text with JSON highlighting and the `looks like JSON` status, image preview through `ImageCache` with format and size (falling back to binary when decoding fails), and the binary hex view; verify headless tests with JSON, a small PNG fixture, a damaged PNG and random bytes
- [x] 7.5 Add File input: Choose file through `Tx::open_file`, drop through `El::on_drop_files` (switches to File, first file only with a note), the 50 MB size check before reading, reads on a worker, and unreadable-file errors; verify headless tests with `resolve_file_dialog` and `drop_files` using fixtures, plus the too-large and several-files cases
- [x] 7.6 Add Paste and Clear (`Tx::read_clipboard`, with the no-text note); verify headless tests using the runtime's clipboard support where available, and a manual check of Paste in the real app
- [x] 7.7 Add Copy (`Tx::copy_then`, Copied for about two seconds, unavailable with a tooltip for images and binary data) and Save as file (`Tx::save_file_with_filter`, suggested name, worker write, cancel does nothing); verify headless tests for the copied state, the disabled state and a saved PNG that matches byte for byte, plus a manual check of Copy and Save in the real app
- [x] 7.8 Cap the output display at 1 MB with a truncation note while Copy and Save use the full output; verify a headless test that encodes a 5 MB fixture and saves the complete text
- [x] 7.9 Stack input over output when the content area is narrow; verify the `base64-narrow` scene at 700 × 600 shows stacked cards

## 8. Design match, rules and docs

- [x] 8.1 Register the scenes listed in design decision 13 and add a script in `scripts/` that renders each in light and dark into `target/snaps/`; verify the script runs headlessly and produces 30 images
- [x] 8.2 Compare the rendered Home, Base64, Settings and Search scenes with the approved canvas, fix visible differences or record each accepted gap (fonts, control styling) in `docs/ui-rules.md`, and get your approval of the comparison
  - Approved by you on 18 December 2026; accepted gaps are listed in `docs/ui-rules.md`.
- [x] 8.3 Write `docs/ui-rules.md`: colour tokens, type sizes, spacing, focus indicator, and the empty, error, working and copied states as built for Base64; verify every state shown in the scenes is described
- [x] 8.4 Update `docs/v1-features.md`: build status (step 3 done), the favourites star as a design addition, the privacy rule naming recent tool IDs among what is saved, and the result of the clipboard, file picker and drag-and-drop checks; verify the document reads correctly and mentions each of these

## 9. Final checks

- [x] 9.1 Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`, and verify all pass
- [x] 9.2 Run the app on Windows and complete the main task by hand: encode text, decode a pasted string, drop a PNG to encode it, decode that output back to an image preview and save it, switch theme, use `Ctrl+K`, restart, and check favourites, recent tools, theme and window placement were kept; record the result in the PR description
  - Done by hand on 18 December 2026: every step worked.
- [x] 9.3 Run `openspec validate add-app-shell-and-base64 --strict` and verify it passes
