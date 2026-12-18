# Swiss Tool: UI rules

These rules describe the app as built in step 3 (the app shell and Base64). Every later tool
follows them. The reference design is the [Swiss Tool: screens](https://claude.ai/artifact/CNfTeTEhVb3VoaJHiRWvnz)
canvas; where the build differs from it, the difference is listed under [Accepted gaps](#accepted-gaps).

The tokens live in `crates/swiss-tool/src/theme.rs` and the shared controls in
`crates/swiss-tool/src/ui.rs`. Use them rather than new colours or one-off controls.

## Colour

Two palettes, light and dark. The theme follows Windows unless Settings overrides it.

| Token | Light | Dark | Used for |
|---|---|---|---|
| `win` | `#f3f3f3` | `#202020` | Window background and sidebar |
| `layer` | `#f9f9f9` | `#272727` | The page surface beside the sidebar |
| `layer_border` | `#e5e5e5` | `#1c1c1c` | Edge of the page surface |
| `card` | `#ffffff` | `#2d2d2d` | Cards, secondary buttons, the selected segment |
| `card_border` | `#e5e5e5` | `#383838` | Card and button outlines |
| `field` | `#fbfbfb` | `#1f1f1f` | Text boxes, output boxes, segmented controls |
| `field_border` | `#d6d6d6` | `#3d3d3d` | Their outlines |
| `sel` | `#eaeaea` | `#353535` | Current sidebar item, hover on rows and buttons |
| `text` | `#1b1b1b` | `#ffffff` | Body text |
| `muted` | `#5c5c5c` | `#c8c8c8` | Descriptions, icons, hints |
| `faint` | `#6e6e6e` | `#a0a0a0` | Status lines, placeholders, trailing details |
| `accent` | `#005fb8` | `#60cdff` | Primary button, current-page bar, focus ring, favourite star |
| `on_accent` | `#ffffff` | `#003049` | Text and icons on the accent |
| `bad` / `bad_bg` | `#c42b1c` / `#fde7e9` | `#ff99a4` / `#442726` | Error icon and error box |
| `json_key`, `json_string`, `json_number`, `json_punct` | `#0451a5`, `#a31515`, `#098658`, `#6e6e6e` | `#9cdcfe`, `#ce9178`, `#b5cea8`, `#a0a0a0` | JSON highlighting |
| `scrim` | black at 22% | black at 45% | Behind search and the narrow-window navigation |
| `pop` / `pop_border` | `#ffffff` / `#e5e5e5` | `#2c2c2c` / `#3d3d3d` | Search dialog and menus |

Text colour and font are set on every `text()` and `icon()`; Rune does not inherit them from
the parent row.

## Type

| Style | Size / weight | Used for |
|---|---|---|
| `TITLE` | 28 / 600, line 36 | Page titles |
| `APP_NAME` | 18 / 600 | "Swiss Tool" in the sidebar |
| `NAV`, `NAV_STRONG` | 14 / 400, 14 / 600 | Sidebar rows, search results, settings labels |
| `HEADING` | 14 / 600 | Card headings ("Text", "Base64", "Output") |
| `BODY`, `BODY_STRONG` | 13 / 400, 13 / 600 | Descriptions, buttons, notes, the selected segment |
| `SECTION` | 13 / 600 | The sidebar's "Tools" heading and settings groups |
| `CAPTION` | 12 / 400 | Status lines, hints, "Output updates as you type" |
| `MONO` | 12 / 400, line 20 | Input and output text, hex view |
| `QUERY` | 16 / 400 | The search field |

**Faces.** The sans family list is `"Segoe UI Variable", "Segoe UI Variable Text", "Segoe UI", Inter`.
Monospace is `ui-monospace`. Titles ask for `"Segoe UI Variable Display"` first.

What Rune draws on this PC (Windows 11, checked by the test
`text_uses_the_sans_chain_and_code_a_monospace_face` and the rendered scenes):

- Body text, buttons and titles all resolve to the **Segoe UI Variable** family. Rune reports the
  typographic family, so it does not say which optical size is used. Titles look like the canvas
  at 28 points, so no change is needed. On Windows 10, text falls back to Segoe UI.
- Monospace resolves to **Cascadia Mono**.

## Spacing and shape

- The page content has 22 points above it and 28 at the sides.
- Gaps: 14 between the page's main blocks and between cards; 10 inside a card; 8 between buttons.
- Cards: 16 × 14 padding, radius 8, `card` fill with a `card_border` outline.
- Text boxes: radius 4, `field` fill with a `field_border` outline, 12 × 10 padding.
- Buttons: 28 tall, 10 at the sides, radius 4.
- Segmented controls: 32 tall, with a `field` track and the selected option on `card` in `BODY_STRONG`.
- Sidebar rows: 34 tall for Home to Settings, 32 for tools; radius 6. The current row has `sel` fill
  and a 3 × 16 accent bar at its left edge.

## Focus

Every control can be reached with Tab and shows a 2-point accent focus ring. Sidebar rows,
buttons and segments activate with Enter or Space. Search traps focus while open and returns it
to where it was when it closes. A focused text box draws a 2-point accent line along its bottom edge.

## States, as built for Base64

| State | What shows | Scene |
|---|---|---|
| Empty | The output box shows a centred hint, such as "Type or paste text to encode". Copy and Save as file are disabled. Status lines are blank. | `base64-empty` |
| Result | The output in `MONO`. Status lines give a count and a description, such as "60 characters · valid standard Base64" and "43 bytes · UTF-8 · looks like JSON". | `base64-encode`, `base64-decode-json` |
| Error | A `bad_bg` box with an error icon under the input, with the reason in plain words. The input is left as typed. The output says "Fix the input to see the output". A wrong alphabet adds a "Switch to …" button. | `base64-error` |
| Working | Inputs over 1 MB run in the background. The output box shows "Working…" and Copy and Save are disabled until it lands. | `base64-working` |
| Copied | The Copy button reads "Copied" with a check mark for two seconds, and screen readers hear "Copied". | `base64-copied` |
| Image | Decoded PNG, JPEG, GIF or WebP shows as a preview, with format, pixel size and file size. A damaged image falls back to the binary view. Copy is disabled with a tooltip. | `base64-image` |
| Binary | A hex view of the first 256 bytes, which scrolls sideways. Copy is disabled with a tooltip. | `base64-binary` |
| Truncated | Output over 1 MB shows its first 1 MB with a note. Copy and Save use all of it. | (tested headlessly) |
| Narrow | Under 720 points of content width, input and output stack and the page scrolls. Under 800 points of window width, the sidebar hides behind a "Show navigation" button. | `base64-narrow` |
| Notes | Short notes for a refused file, an empty clipboard or several dropped files appear under the input and are announced politely. | (tested headlessly) |

## Accepted gaps

- **Segmented controls** are drawn by the app (`ui::segmented`) rather than a kit component, to
  match the canvas's look. They are a radio group to screen readers.
- **Narrow windows** use the app's own slide-in navigation (`view::narrow_layout`) rather than
  `SplitView::sidebar_peek`, so the drawer, its scrim and its focus behave like search.
- **Disabled primary buttons** are the accent at 45% opacity rather than a grey fill.
