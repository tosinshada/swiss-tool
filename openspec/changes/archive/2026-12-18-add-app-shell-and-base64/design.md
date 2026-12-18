# Design

## Context

The workspace has two crates. `swiss-core` holds the tool catalog (16 tools in five groups, with tests). `swiss-tool` is a placeholder shell: a `SplitView` with a flat `Sidebar`, a `State` of sidebar width plus current tool, and one test that clicks a sidebar row. Rune is pinned to `24865d7`. The approved Workbench screens (Home, Base64, Settings, sidebar and search) are on the Claude Design canvas and are the visual reference; the requirements are in this change's specs.

Rune facts that shape this design, all checked against the pinned source:

- **Clipboard:** `Tx::copy_then` reports whether a copy succeeded, and `Tx::read_clipboard` reads off the UI thread. `Tx::copy_secret` (an expiring, history-excluded copy) exists for later tools.
- **Files:** native file dialogs (`Tx::open_file`, `Tx::save_file`) need `rune`'s `native-file-dialog` feature, which is off by default. Dropped files arrive as paths through `El::on_drop_files`.
- **Theme:** `Kit::neutral(dark)` builds the kit. `Cx::system_dark()` always reports Windows' mode. `ColorScheme` and `Tx::set_color_scheme` change only the native title bar, so the app chooses light or dark itself.
- **Fonts:** `AppSpec.families` names the text and monospace fonts as CSS-style lists, and installed Windows fonts load on first use. The defaults are the bundled Inter and `ui-monospace` (Cascadia Mono on Windows).
- **Saving:** `rune::prefs::Prefs` stores JSON in `%APPDATA%\<id>\prefs.json` with atomic writes. An unreadable file loads as empty and would be overwritten on the next save. Window placement is not saved automatically: `WindowHandle::placement()` reads it and `WindowOptions.position` and size restore it.
- **Shortcuts:** `App::on_key_capture` sees every key before the focused element, so `Ctrl+K` works while a text field has focus.
- **Missing pieces:** there is no command-palette component, but `Dialog` or `El::modal`, `TextInput` and `PopupList` are the parts. `TextArea` has no monospace option; `CodeEditor` (monospace, `read_only`, `wrap`, `language`) does.
- **Other parts:** `SplitView::main_min_width` with `sidebar_peek` collapses and slides in the sidebar. `ImageCache` decodes PNG, JPEG, GIF and WebP off-thread. `rune::task::spawn` with `AppHandle::update` runs background work.
- **Headless:** `Runtime` offers `find`, `click_by_role`, `key`, `paste`, `drop_files`, `resolve_file_dialog`, `set_system_dark` and `accessibility_json`. The CLI renders scenes with `--snap out.png --scene NAME --theme light|dark`.

## Goals / Non-Goals

**Goals:**

- Set the pattern every later tool copies: where its logic lives, how it registers, how its page is laid out, how it is tested and rendered.
- Keep everything that can be tested without a window in `swiss-core`.
- Confirm Rune can match the approved design, and record any gap in `docs/ui-rules.md` instead of changing the design silently.

**Non-Goals:**

- Smart paste, the "Paste and find the right tool" and "Open a file" search actions, and the Smart paste setting (build step 5).
- The "Clear copied secrets" setting, which arrives with the key generator (step 4).
- Changing the search shortcut, the open-source licences page, and the "Open in JSON formatter" link (it waits for the JSON formatter).
- Building any tool other than Base64.

## Decisions

### 1. Module layout

`swiss-core` gains pure modules, each with unit tests:

- `catalog`: adds `search_terms: &'static [&'static str]` to `Tool` (for Base64: `b64`, `base 64`, `encode`, `decode`, `data uri`).
- `base64`: encode, decode, error mapping and content detection.
- `search`: ranking of tools and actions for a query and tab.
- `history`: the favourites and recent lists (ordering, de-duplication, limit of 10, unknown-ID filtering) and relative-time wording, taking "now" as a parameter so tests are deterministic.

`swiss-tool` is split by responsibility:

- `state.rs`: `State`, `Page`, per-tool state.
- `theme.rs`: Workbench tokens and `Kit` construction.
- `prefs.rs`: loading and saving.
- `shell/`: `sidebar.rs`, `search.rs`, `header.rs`.
- `pages/`: `home.rs`, `favourites.rs`, `recent.rs`, `settings.rs`, `placeholder.rs`.
- `tools/base64.rs`.
- `main.rs`: the `AppSpec`, the key capture and the scenes.

*Alternative:* a crate per tool. This was rejected as premature for 16 small tools, because modules give the same separation.

### 2. Base64 engine: `rune-base64`, wrapped by our own decoder

Use Rune's in-tree `rune-base64` as a git dependency at the pinned revision. It has no dependencies, it is `no_std`, it is already inside the pinned and reviewed tree, and it provides the four engines we need. It is strict: it rejects whitespace and enforces padding per engine. `swiss-core::base64::decode` therefore:

1. Builds a cleaned copy of the input without whitespace, keeping a map from each kept character back to its original position.
2. Strips up to two trailing `=` and checks the padding is consistent with the length.
3. Decodes the body with the `*_NO_PAD` engine for the chosen alphabet.
4. Maps `InvalidByte` and `InvalidLastSymbol` offsets back to the original 1-based character position for the error message.
5. On failure, tries the other alphabet; if that succeeds, returns `DecodeError::WrongAlphabet`, which the page shows with the switch button.

Encoding uses `STANDARD` (padded) or `URL_SAFE_NO_PAD`.

*Alternative:* the `base64` crate. It is well established, but it is a new third-party dependency and it is also strict about whitespace, so our wrapper would be the same. We fall back to it only if `rune-base64` proves unsuitable.

### 3. Content detection is pure and conservative

`swiss-core::base64::inspect(&[u8]) -> Content` returns one of:

- `Text { json: bool }`: valid UTF-8, with no control characters other than tab, carriage return and line feed. `json` is true when the text, after trimming, starts with `{` or `[` and parses.
- `Image(Format)`: detected from the PNG, JPEG, GIF or WebP signature only.
- `Binary`.

It also returns the suggested extension.

The JSON check uses Rune's `rune-json` if it exposes a parser, otherwise `serde_json`; we decide when we write it and check the crate first.

Image decoding happens in the app through `ImageCache`. If decoding fails, the page downgrades the result to binary, as the "Damaged image" scenario requires.

### 4. Live results with a generation counter

Each change to an input bumps `base64.generation`:

- **Small inputs (1 MB or less):** processed synchronously in the event handler, which is well under a frame for this size.
- **Larger inputs and every file read:** go to `rune::task::spawn` with the generation number. The result is applied through `AppHandle::update` only if its generation still matches. This gives "latest wins" without cancellation.
- **Working state:** the page shows it while a job is pending.

The full output is stored in `State`. Display text is truncated to 1 MB at a character boundary, and Copy and Save always use the full value.

### 5. Text areas use `CodeEditor`

Input and output both use `CodeEditor` with `wrap(true)` and no line numbers, because only it is monospace. The output is `read_only(true)` and uses `language("json")` when the content looks like JSON, matching the design's highlighted output. Image previews use `el().pixels_fit(.., SurfaceFit::Fit)`. Binary output uses a read-only `CodeView` of a formatted hex dump.

### 6. Theme: Workbench tokens over `Kit::neutral`

`theme.rs` resolves `dark` from the setting: `System => cx.system_dark()`, `Light => false`, `Dark => true`. It builds a `Kit` by struct update over `Kit::neutral(dark)`, replacing palette colours with the approved hex values from the canvas:

| Design token | Kit field |
|---|---|
| `win` | page |
| `layer` | main area |
| `card` | surface |
| `field` | input background |
| `text`, `muted`, `faint` | text levels |
| `accent` | accent |
| `ok` | success colours |
| `bad` | danger colours |
| `warn` | warning colours |

Tokens the kit has no slot for (`sel`, `kbd`, `scrim`, and the JSON key, string, number and punctuation colours) live in a small `Workbench` struct beside the kit. When the resolved mode changes, the app calls `Tx::set_color_scheme` so the Windows title bar matches. Spacing uses `rune::tok::space`, because the kit has no spacing scale.

*Alternative:* `Kit::from_palette`. Rejected, because it derives colours rather than taking the approved ones.

**Fonts.** Rune draws text in its bundled Inter unless the app names other fonts. Its monospace default, `ui-monospace`, is already the installed Cascadia Mono on Windows, falling back to Consolas and then Courier New. The app sets:

- `AppSpec.families` to `("Segoe UI Variable Text, Segoe UI, Inter", "ui-monospace")`, so body text uses Windows' own font and falls back to the bundled Inter where it is missing.
- Page titles (28 px) to `Family::Named("Segoe UI Variable Display, Segoe UI Variable Text, Segoe UI")`, matching the design's display face for large text.

Both Segoe UI Variable names are instances of one installed variable font. If Rune does not resolve the Display name, titles fall back to the Text instance, which is a small visual difference recorded in `docs/ui-rules.md`.

*Alternative:* bundling font files with `AppSpec.fonts`. Rejected: Segoe UI and Cascadia Mono ship with Windows 11, and Microsoft's licence does not allow redistributing Segoe UI.

### 7. Navigation state

```
enum Page { Home, Favourites, Recent, Settings, Tool(&'static Tool) }
```

`State` holds:

- `page`
- `sidebar: PaneState`
- `open_groups`
- `favourites: Vec<&'static str>`
- `recent: Vec<(&'static str, SystemTime)>`
- `theme: ThemeSetting`
- `search: Option<SearchState>`
- `base64: Base64State`

Per-tool state lives for the whole run, so returning to a tool keeps its input. A single `State::open(page)` records recent tools, opens the tool's group and closes search, so every entry point behaves the same. The favourite star lives in a shared `tool_header` used by every tool page and the placeholder.

### 8. Search overlay

The search overlay is built from `El::modal` and a key layer, so focus is trapped. It contains a `TextInput` (autofocused), a results list we draw ourselves with `role(option)` rows and the active option exposed, and a `SegmentedControl::as_tabs()` for the five tabs.

- **Shortcuts:** `App::on_key_capture` handles `Ctrl+K` (toggle), `Ctrl+,` (Settings), and, while search is open, `Esc`, `Up`, `Down`, `Enter`, `Ctrl+Tab` and `Ctrl+Shift+Tab`. It returns `true`, so the key never reaches the focused text field.
- **Focus return:** the key of the previously focused element is recorded on open and restored with `Tx::focus` on close.
- **Ranking:** done by `swiss-core::search` (see the search spec), with quick actions passed in as plain labels.

*Alternative:* `Combobox` or `PopupList` alone. Rejected, because neither supports tabs, headings or the action rows the design shows.

### 9. Saving with `rune::prefs`

- **Where:** `Prefs::open("SwissTool")` stores the file at `%APPDATA%\SwissTool\prefs.json`.
- **Keys:** `version` (1), `theme`, `favourites`, `recent` (IDs and Unix seconds), `open_groups`, `sidebar_width` and `window` (placement).
- **Damaged file:** before opening, `prefs.rs` reads the file and checks that it parses as JSON. If it does not, it renames the file to `prefs.bad-<timestamp>.json` first, because `Prefs` would otherwise overwrite it.
- **Unknown values:** tool IDs not in the catalog are dropped on load, so renamed or removed tools never break start-up.
- **When writes happen:** writes go through on user actions, which are small and atomic. Window placement is saved on close and after moves, debounced to one write per second; it is never written during a frame.
- **Tests:** they set `RUNE_PREFS_DIR` to a temporary folder.

Recent tool IDs are saved to disk. `docs/v1-features.md`'s privacy rule is updated to say so, matching the approved Settings design ("Remembers which tools you opened, never what you put in them").

### 10. Window size and narrow layouts

- **Size limits:** `AppSpec.min_size` is 640 × 480, and the first-run size stays 1040 × 720.
- **Collapsing the sidebar:** `SplitView::main_min_width` is set so the sidebar collapses below a window width of 800, and `sidebar_peek` provides the slide-in sidebar behind a "Show navigation" button.
- **Stacking panels:** the Base64 page reads its own width with `Cx::layout_size` and stacks input over output below about 620 points of content width.
- **Restoring placement:** it is applied in `on_ready` through the window handle. If the saved rectangle does not overlap any display, we use the saved size and let Windows centre the window. Whether Rune lists displays is checked during the build; see Risks.

### 11. Files, clipboard and drop

- **Dependency:** enable `native-file-dialog` on the `rune` dependency.
- **Choose file:** `Tx::open_file`.
- **Save as file:** `Tx::save_file_with_filter`, with the suggested name from `inspect`. The write runs on a worker with `std::fs::write` to a temporary file followed by a rename.
- **Drop:** `El::on_drop_files` on the Base64 page root takes the first path, shows the "one file at a time" note when there are more, checks the size with `metadata` before reading (the 50 MB limit), and reads on a worker.
- **Paste:** `Tx::read_clipboard`.
- **Copy:** `Tx::copy_then`, whose result drives a two-second "Copied" state on the button (a timestamp in state, cleared by a frame tick).

### 12. Icons

Icons come from `rune_kit::glyphs`: SEARCH, STAR, STAR_FILLED, CLOCK, COPY, FILE, CHEVRON_*, WARNING and CIRCLE_X. Home and Settings have no glyph there, so we add two small path glyphs in `theme.rs` in the same 16-pixel, 1.4-stroke style as the design. We don't take a dependency on `rune-theme-opencode` for two icons.

### 13. Checking the work

- **Logic:** unit tests in `swiss-core`, using RFC 4648 section 10 test vectors plus the scenarios in the Base64 spec.
- **Flows:** `Runtime` tests in `swiss-tool` cover:
  - navigation and recent tools
  - favourites through the star and through search
  - `Ctrl+K` while typing, `Esc` and focus return
  - live decoding, the wrong-alphabet switch, and a file drop through `drop_files`
  - Choose file and Save through `resolve_file_dialog`
  - theme override with `set_system_dark`
  - labels through `accessibility_json`
- **Scenes:** home-empty, home-filled, favourites, recent, settings, search-open, base64-empty, base64-encode, base64-decode-json, base64-error, base64-image, base64-binary, base64-working, base64-copied and base64-narrow. Each is rendered in light and dark with the CLI `--snap`. A script in `scripts/` renders them all into `target/snaps/` for comparison with the canvas.
- **Manual check in the real app:** clipboard, the file picker, drag and drop, and window placement across restarts.

## Risks / Trade-offs

- **[Rune may not find "Segoe UI Variable Display" by that name]** → Titles then use the Text instance (decision 6). Task 3.2 checks which face is drawn, and the result goes in `docs/ui-rules.md`.
- **[On a machine without Segoe UI Variable (Windows 10, or a bare CI machine), text falls back to Segoe UI or Inter, so rendered scenes differ]** → Render and compare scenes on this Windows 11 PC. Fallbacks keep the app usable everywhere else.
- **[Kit components may not reach the design's exact look (segmented control style, card borders, the 2-pixel accent underline on focused fields)]** → Prefer kit components and style them through tokens. Draw a custom element only where the gap is visible in the side-by-side comparison, and note it in the rules.
- **[First use of clipboard, dialogs and drop on Windows]** → Headless tests cover the state logic. Each feature is checked once in the real app. If one fails, Base64 still works through the others, and the gap is written in `docs/v1-features.md`'s risks.
- **[`native-file-dialog` pulls in `desktop-shell` and `dbus` features and lengthens builds]** → Accepted. It is needed for v1.
- **[Display list for off-screen placement may not exist in Rune]** → If not, clamp the position to the bounds of the primary display reported at start-up, or skip restoring the position and keep only the size. Note which in the tasks.
- **[Synchronous processing up to 1 MB could stutter on slow PCs]** → The threshold is one constant. Lower it if a scripted run shows long frames.
- **[`CodeEditor` with very long single lines may be slow]** → The 1 MB display cap bounds it. Base64 output is wrapped, never one unbroken layout line, if the editor's wrap allows breaking anywhere. Otherwise insert soft breaks every 76 characters for display only.

## Migration Plan

This is the first release, so there is no data to migrate. The prefs file starts at `version: 1`. Later versions read older keys or fall back to defaults.

## Open Questions

- Exact wording of empty-state hints and error messages beyond the examples in the specs, which we settle while rendering the scenes and record in `docs/ui-rules.md`.
