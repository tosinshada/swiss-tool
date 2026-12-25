# Swiss Tool: UI rules

These rules describe the app as built in step 3 (the app shell and Base64). Every later tool
follows them. The reference design is the [Swiss Tool: screens](https://claude.ai/artifact/CNfTeTEhVb3VoaJHiRWvnz)
canvas; where the build differs from it, the difference is listed under [Accepted gaps](#accepted-gaps).

The tokens live in `crates/swiss-tool/src/theme.rs` and the shared controls in
`crates/swiss-tool/src/ui/`. Use them rather than new colours or one-off controls.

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
| `field_bottom` | `#8b8b8b` | `#7a7a7a` | The bottom edge of a text box, where its outline darkens as in Windows 11 (3:1 against the surface and the fill). The 2-point accent line replaces it on focus. Output boxes keep the plain outline. |
| `sel` | `#eaeaea` | `#353535` | Current sidebar item, hover on rows and buttons |
| `text` | `#1b1b1b` | `#ffffff` | Body text |
| `muted` | `#5c5c5c` | `#c8c8c8` | Descriptions, icons, hints |
| `faint` | `#696969` | `#a0a0a0` | Status lines, placeholders, trailing details |
| `accent` | `#005fb8` | `#60cdff` | Primary button, current-page bar, focus ring, favourite star |
| `on_accent` | `#ffffff` | `#003049` | Text and icons on the accent |
| `bad` / `bad_bg` | `#c42b1c` / `#fde7e9` | `#ff99a4` / `#442726` | Error icon and error box |
| `json_key`, `json_string`, `json_number`, `json_punct` | `#0451a5`, `#a31515`, `#088557`, `#6e6e6e` | `#9cdcfe`, `#ce9178`, `#b5cea8`, `#a0a0a0` | JSON highlighting |
| `match_shades` | accent at 22% and 40% | accent at 22% and 32% | Alternating regex match highlights behind text |
| `scrim` | black at 22% | black at 45% | Behind search and the narrow-window navigation |
| `pop` / `pop_border` | `#ffffff` / `#e5e5e5` | `#2c2c2c` / `#3d3d3d` | Search dialog and menus |

Text colour and font are set on every `text()` and `icon()`; Rune does not inherit them from
the parent row.

Every pair above meets WCAG 2.2 AA in both palettes: 4.5:1 for text, 3:1 for edges, icons and
the focus ring. `every_colour_pair_meets_wcag_aa` in `theme.rs` checks them, so a new colour or
pairing goes in that test too. For release 0.1.0, `faint` (light), `json_number` (light) and the
second dark match shade were darkened or lightened by the smallest step that passes, and
`field_bottom` was added.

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

## Accessibility

These rules were set in release 0.1.0 and are checked by `cargo test` (`src/a11y_tests.rs` and
the contrast test in `theme.rs`) on every scene in `scenes.rs`. A new tool or scene is checked
as soon as it is added to `scenes.rs`.

- **Names.** Every control has a name that starts with its visible text. A button that acts on
  one of several things says which: "Copy private key", "Save… public key", "Remove Hash",
  "Copy parameter 2 (tag)". Use `ui::acting_on` and `ui::copy_button_for` for these. Icon-only
  buttons are named by what they do. Images are described by what they show ("Decoded PNG
  image, 64 × 64 pixels"), and hidden secrets never appear in the accessibility tree.
- **Focus order.** Tab visits every control once, in reading order (top to bottom, then left to
  right), and scrolls each into view. A radio or tab group is one stop, entered on its selected
  item. Shift+Tab visits the same stops backwards.
- **Where focus goes.** Opening a page moves focus to the first control at its top, and the
  page's main region carries the page's name, so Narrator says where you are. With the keyboard
  the focus ring shows; with a click it doesn't. Closing a dialog or search returns focus to
  what opened it. In a text box, Tab moves on rather than typing a tab.
- **Announcements.** Results that appear without focus moving ("Hashes ready", "Copied
  private key", "1 changed · 2 added") are polite; errors (a wrong `.pfx` password) are
  assertive. A row that announces needs a role (`status`, or `alert` for errors): a role-less
  row is left out of the tree and is never read.
- **Contrast.** Text meets 4.5:1 and edges, icons and the focus ring 3:1 against every surface
  they sit on, in both palettes (see [Colour](#colour)). Text boxes have a darker bottom edge,
  `field_bottom`, drawn with `ui::input_edge`, so their shape meets 3:1 even where the outline
  is light.
- **Scaling.** At 200% display scale, in the default window and in the smallest (640 × 480),
  no text is cut off or overlaps: long values wrap. The only shortened text is Home's favourite
  card descriptions, which are shown in full on the tool's page and in the Tools list. A table too wide for the window scrolls sideways.
- **Animation.** With Windows' animation effects off, Rune stops scroll glides and caret
  blinking. Pass `cx.is_reduced_motion()` to any kit component that moves, as the sidebar does.

## Known accessibility gaps

Windows settings the app does not follow in 0.1.0, with their effect. None stops a keyboard or
Narrator user from completing a tool's main task.

- **Contrast themes** (Settings > Accessibility > Contrast themes): the app keeps its own light
  or dark colours, which meet AA contrast. Rune reports the theme (`Cx::system_contrast`), so a
  later version can follow it.
- **Text size** (Settings > Accessibility > Text size): the app's text stays the same size.
  Display scale (Settings > System > Display > Scale) is followed. Rune reports the setting
  (`Cx::system_text_scale`).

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

## States, as built for JWT, certificates, keys and QR codes

These pages reuse the Base64 states above (empty hints, Copied for two seconds, notes announced
politely, cards stacking under 720 points of content width): `jwt-empty` is the Base64 empty
state, with "Paste a token to decode it". The `settings` scene adds one row, Clear copied secrets,
whose choice the hidden-secret note below follows. These states are new.

| State | What shows | Scene |
|---|---|---|
| Validity banner | Above a decoded token, or as the certificate's status line. An expired or not-yet-valid token gets a warning banner with a clock icon, such as "Expired" and "This token expired 2 hours ago, at …". A token that is current gets no banner. A certificate always shows a status box: "Valid" with "Expires in 41 days, on 28 Jan 2027." on `ok_bg` with a check, or "Expired" or "Not valid yet" on `bad_bg` with an error icon. Dates are in UTC. | `jwt-expired`, `cert-chain` |
| Signature results | The JWT signature card shows one of six results, as a status: **Signature verified** (`ok_bg`, shield check), **Signature does not match** (`bad_bg`, shield cross, "The token was changed or signed with another key."), **Not checked** (`sel`, key icon, "Add the secret or public key to check the signature"), **Can't check** (`warn_bg`, with the reason) **No signature** (`warn_bg`, for a token without its third part) and **Not signed** (`warn_bg`, "The algorithm is none, so anyone could have written this token"). | `jwt-verified`, `jwt-expired`, `jwt-error`, `jwt-no-signature` |
| Key dialog | A modal dialog labelled "Verification key", with a Secret or Public key choice. A secret field is masked. The key is kept in memory and never saved; Escape closes it and focus returns to Add key. | `jwt-key-dialog` |
| Hidden secrets | Private keys and secrets show as a card with a "Hidden" status and no text. Show reveals the text in `MONO`; the status changes to "Shown". Leaving the page or making a new key hides it again. Copy works while hidden and uses the expiring secret copy; a note under the cards says when the clipboard clears, following Settings. | `keys-rsa`, `keys-revealed`, `keys-secret` |
| Password dialog | A modal dialog labelled "Enter the password", saying "{file} is protected. The password is used once to open it and is never saved." A wrong password keeps the dialog open with "That password didn't open the file." as an alert. Escape or Cancel closes it and focus returns to Open file. | `cert-password`, `cert-wrong-password` |
| Drop area | A dashed box with a file icon, a title ("Drop a certificate here", "Drop an image here"), the accepted formats and the Open and Paste buttons. While files are dragged over the page its border turns accent and 2 points wide. Several files open the first, with a note. | `cert-empty`, `qr-read-empty` |
| Generating | RSA 4096 and other slow keys show a card with the status "Generating RSA 4096 key" and a short explanation. Generate is disabled until it lands; changing the type or size cancels it. The result is announced, without any key material. | `keys-generating` |
| Empty key | Before the first Generate, one card says "Choose a type and select Generate". | `keys-empty` |
| QR preview | The code is drawn black on a white box in both themes, scaled without smoothing, and described to screen readers as "QR code for …". With no content the box shows "Type text or a URL to make a code" and the exports are disabled. | `qr-make` |
| Too long | An error under the content says how much the chosen error correction holds and which level fits, such as "This is too long for High error correction, which holds up to 1,273 characters. Medium error correction fits it." The preview says "No preview". | `qr-too-long` |
| QR results | The opened image beside a Results card listing each decoded text with its own Copy. With no code found, the image stays and a status suggests cropping closer or a sharper image. An unsupported or damaged file is an alert, and the image that was open stays. | `qr-read-result` |
| Extensions | Certificate extensions show the first few with "Show all N" to expand. | `cert-extensions` |

## States, as built for the remaining tools and smart paste

The eleven pages added in step 5 reuse the states above: text-in, text-out pages (URL, HTML
entities, JSON formatter, JSON ↔ YAML) follow Base64, and one-input pages with structured results
(Date and timestamp, Number base, Regex tester) follow JWT. Errors are the `bad_bg` box under the
input, with the output saying "Fix the input to see the result". These states are new.

| State | What shows | Scene |
|---|---|---|
| Smart paste | Home's first card. Before a paste: "Paste anything (Ctrl+V) to see which tools can use it" and a Paste button. After a paste: "You pasted" with a summary such as "723 characters from the clipboard" or "an image, 300 × 300 pixels", never the content, and Clear. "Suggested tools" lists up to three rows, each with the tool's name, a one-line reason and Open. The best match is tinted `accent_soft`, says "Best match" in the accent and has the primary Open. Unrecognised text says "No tool recognises this text." above Hash; a private key says private keys are never suggested to a tool, that one can be pasted into JWT under Create, and lists nothing; an empty clipboard says "The clipboard is empty" and keeps any earlier paste. The suggestion count and best match are announced politely. | `home-paste-token`, `home-paste-none` |
| Regex highlights | Matches in the test text are tinted in two alternating accent shades so neighbours stay apart; an empty match is a 2-point accent caret. The Matches card lists each match with its line and column and its groups ("(empty)" for an empty group, "did not take part" for one that took no part). Past 1,000 matches the list stops with the note "The first 1,000 matches are listed. The rest are highlighted but not listed."; past 100,000 the highlights stop, with a second note. A pattern error shows the pattern again with a `^` under the character at fault. | `regex-groups`, `regex-lookaround-error` |
| Hash progress | A file being hashed shows its name and size, a progress bar with "Hashing… 41%", and Cancel. The Hashes card says "Hashing…" until it lands. | `hash-file-working` |
| Matches | A value in Expected is compared with every result. A match shows "Matches SHA-256." in `ok` with a check under the field, and the matching result is badged "Matches"; no match says so in the text colour with an info icon. Both are announced politely. | `hash-hmac-match` |
| Linked fields | Number base has one field per base; editing one rewrites the others. A field with a bad digit turns its border `bad`, shows the error under it, and empties the other fields. | `number-base`, `number-base-error` |
| DST note | A local time that does not exist (clocks go forward) or exists twice (clocks go back) gets a warning line under the input saying what was chosen, such as "02:30 does not exist in America/New_York on that day, because the clocks go forward. It was moved forward by 1 hour." | `timestamp-dst-note` |
| YAML notes | Under the JSON output, warning lines say what YAML had that JSON cannot keep: comments left out, custom tags ignored, and YAML 1.1 words such as `yes` kept as text. | `json-yaml-note` |
| Shown passwords | Generated passwords are shown in `MONO`, each with its own Copy. Copy and Copy all use the expiring secret copy, and a note under the list says when the clipboard clears, following Settings. With no kind of character chosen the list says "Choose at least one kind of character" and Generate again and Copy all are disabled. | `password-default`, `password-none-chosen` |
| Diff marks | Removed lines have a `bad` bar at the left edge and a `bad_bg` tint, added lines an `ok` bar and an added tint; the words that differ within a changed line are tinted more strongly. The summary reads "4 changed · 1 added", changed and removed counts in `bad`, added in `ok`. | `compare-side-by-side`, `compare-inline` |

## States, as built for the developer data tools

String escape, the SQL formatter and the XML formatter follow Base64: options, then input beside
output, with the `bad_bg` box and Go to error (`escape-json`, `escape-error`, `sql-format`,
`sql-error`, `xml-format`). JSON formatter's Tree, JWT's Create and CSV ↔ JSON are
drawn on the canvas's "Data tools" page. These states are new.

| State | What shows | Scene |
|---|---|---|
| Expanded call | An `sp_executesql` call becomes its declarations and the query, ready to run, in the output. | `sql-executesql` |
| Best-effort result | Broken XML still gets an output, formatted as far as it can be read, under a warning that says so. The error and its place stay under the input. | `xml-broken` |
| Tree | Rows are 26 points tall and indent by 18, in `MONO`: the key in `json_key`, then the value in its syntax colour, or a faint `{2 keys}` or `[2 items]`. A chevron opens a branch, and its children load as it opens. The selected row has `sel` fill and a 3 × 14 accent bar, and its paler colours darken so they stay readable. Its path and Copy path and Copy value are in the bar under the tree and in its context menu. When Expand all would show over 100,000 rows, it opens the levels that fit and a note says so. | `json-tree` |
| Tree search | The count sits inside the search box: "3 matches" while typing, then "2 of 3" once you go to one, or "No matches". Matching text is marked on `warn_bg`. Enter and Next, or Shift+Enter and Previous, go round the matches, opening the branches that hold them. | `json-tree-search` |
| Create a token | The payload beside the signing key and the signed token, whose parts have the same colours as in Decode. Notes under the payload say when it expires, or that it never does. While something is missing, the output says what, such as "Add claims and a key to create a token". While an RSA key signs, the last token stays with the status "Signing…". | `jwt-create` |
| Weak key | A `warn_bg` strip with the length the key has and the length it should have. The token is still made. | `jwt-create-weak` |
| Signing key | A modal dialog labelled "Signing key". The text is masked, and the mask of a private key is the same for every key, so it does not show its length. Under it, a status with a check describes the key that was read ("P-256 private key"), or with an error icon says what the algorithm needs. Show reveals the text; Done, Escape and leaving the page hide it. There is no Copy. | `jwt-create-key-error` |
| Table | Rows 29 points tall on `field`, with a fixed row number and header. It scrolls both ways and draws only what is on screen. Ctrl+C copies the selected row. | `csv-table` |
| CSV | The status names the separator that was found. An error names the row and column. | `csv-to-json`, `csv-error` |

## Accepted gaps

- **Segmented controls** are drawn by the app (`ui::segmented`) rather than a kit component, to
  match the canvas's look. They are a radio group to screen readers.
- **Narrow windows** use the app's own slide-in navigation (`view::narrow_layout`) rather than
  `SplitView::sidebar_peek`, so the drawer, its scrim and its focus behave like search.
- **Disabled primary buttons** are the accent at 45% opacity rather than a grey fill.

Approved with the step 4 screens on 18 December 2026:

- **Dark success background** (`ok_bg`, behind Signature verified and a valid certificate) is not
  the exact colour of the dark canvas.
- **Certificate expiry** in `cert-chain` reads "41 days" where the canvas says 42, and the `.pfx`
  size reads 4.5 KB where the canvas shows another size: the app shows what the test fixture
  really holds.
- **Dialogs** (the verification key and password dialogs) are centred on the whole window.
- **Size and Format menus** on the key generator and QR code pages are Rune's 28-point field
  select, centred in a 32-point row, rather than 32 points tall.
- **QR too long** suggests the highest lower level that fits, such as Medium for 2,000
  characters at High.
- **Screens the canvas did not draw** follow the patterns of the drawn ones: the key dialog
  (`jwt-key-dialog`), the empty certificate viewer (`cert-empty`) and QR Read (`qr-read-empty`,
  `qr-read-result`).

Approved with the step 5 screens (the remaining tools and smart paste) on 18 December 2026:

- **Home's paste preview**: the canvas shows the start of the pasted text in a field; the app
  shows only its summary, because the smart paste spec says the content is never shown.
- **Tool icons**: suggestion rows have no tool icon, as the app's favourites cards have none.
  The rows' text sits 10 points in from "Suggested tools" so the best match's tint has room.
- **Text compare panes**: the canvas draws the diff inside the two panes. The app keeps the panes
  as editors (Rune's text editor cannot tint lines) and shows the diff in a Differences card
  below, with the summary in its header rather than in the choices row.
- **Diff marks**: a coloured bar and tint, not `−` and `+` characters, as you chose.
- **Previous and Next change** buttons are not built: the spec does not ask for them, and the
  diff view scrolls.
- **Ignore whitespace and Ignore case** are switches, like every other on/off choice in the app,
  rather than check boxes; Swap sides sits at the end of the choices row rather than in the header.
- **Screens the canvas did not draw** (the nine other tools) follow the layouts listed in
  `docs/v1-features.md`, as shown in their scenes.

Approved with the release screens on 19 December 2026:

- **Text boxes** have a darker bottom edge (`field_bottom`), which the canvas does not draw, so
  that their shape meets 3:1 contrast.
- **`faint`, `json_number`** (light) **and the second match shade** (dark) differ slightly from the
  canvas, for the same reason.
- **Long decoded claims** wrap rather than being cut.

Approved with the developer data tools screens on 25 December 2026:

- **Card sections** have the app's usual gaps and boxed fields, where the canvas divides a card
  with hairlines.
- **JWT time notes** are worded as in Decode ("Expires in 1 hour"), as the spec asks, where the
  canvas gives the date as well.
- **The masked private key** is one short row of dots, where the canvas fills the box.
- **The `jwt-create` scenes** use a P-256 key made for each render and a short secret, where the
  canvas shows a 1024-bit RSA key.
