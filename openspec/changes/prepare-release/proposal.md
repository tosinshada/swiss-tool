# Proposal

## Why

Steps 1 to 5 of the build order are done: all 16 tools work and have been checked by hand. What is left is step 6, the release: an accessibility pass, an icon, and a portable Windows build. The app has never been checked as a whole for screen reader labels, keyboard order or colour contrast. It still shows Windows' default icon. And it only exists as a `cargo` build on this PC.

## What Changes

**Accessibility pass**

- **Every page is checked headlessly.** A test walks every scene (about 60 of them, light and dark) and fails if an interactive element has no name, if an image such as the QR preview has no description, or if a control hides its state (expanded, selected, checked, current, disabled).
- **Keyboard order is checked on every page.** Tab reaches every control in reading order (top to bottom, then left to right). Only search and the dialogs keep focus inside them. Escape closes them, and focus goes back where it was.
- **Colour contrast is checked from the theme tokens.** Text meets WCAG AA (4.5:1, or 3:1 for large text) on every surface it is drawn on, in both themes. Control edges and the focus ring meet 3:1. A known failure: text box borders (`field_border`) are about 1.4:1 in light. The fix follows Windows 11, with a darker line along each box's bottom edge, and you approve the re-rendered screens.
- **Scaling.** The main scenes are rendered at 150% and 200% display scale and checked for clipped or overlapping text.
- **Checks by hand.** You go through a short Narrator script (open a tool, encode in Base64, verify a token, open a `.pfx`, copy a key, smart paste). You also try Windows contrast themes, turning off animation effects and the Windows text size setting. Whatever Rune cannot yet follow, such as contrast themes, goes in `docs/ui-rules.md` as a known gap, as you chose. It does not hold up the release.

**Icon**

- **The existing logo becomes the app icon** (`assets/logo/swiss-tool-light.svg`, a white mark on the accent blue tile). It shows on the `.exe` in Explorer, in the title bar, on the taskbar and in `Alt+Tab`, at every size Windows asks for from 16 to 256 pixels. The small sizes are checked for legibility, and the mark is simplified at 16 if it blurs.

**Portable Windows build**

- **One zip, no installer.** `SwissTool-0.1.0-windows-x64.zip` holds `SwissTool.exe`, `README.txt`, `THIRD-PARTY-NOTICES.txt` and the public signing certificate. Unzip it anywhere and run it. It needs no install, no admin rights and no Visual C++ runtime. Settings stay in `%APPDATA%\SwissTool` as they do now, so the app writes nothing beside the `.exe`.
- **Version 0.1.0**, as you chose, shown in Settings (already) and in the `.exe`'s file properties with the product name and description.
- **Signed with a self-signed certificate**, as you chose. The `.exe` carries an Authenticode signature (SHA-256, timestamped) from `CN=Swiss Tool`. The zip includes the certificate's public part, and a `SHA256SUMS.txt` is published beside the zip. A self-signed signature proves the file has not changed since it was signed. It does **not** make Windows trust it, so SmartScreen still warns on first run on other PCs. The README explains this and how to check the signature and checksum.
- **One script builds it.** `scripts/build-release.ps1` runs the tests and clippy, builds the release `.exe`, signs it, gathers the notices, then zips and hashes the result. It stops at the first failure.

**Docs**: `docs/v1-features.md` (step 6 done, how to build a release), `docs/ui-rules.md` (accessibility rules and known gaps), and a `README.txt` for the zip.

## Capabilities

### New Capabilities

- `app/accessibility`: app-wide rules for screen reader names and states, keyboard order and focus, colour contrast, announcements and display scaling, and how they are checked.
- `app/release`: the portable Windows package: its contents, the icon, version details, signing, checksums, what it needs to run and what it leaves on the PC.

### Modified Capabilities

None. The keyboard rules in `app/navigation` (Tab, Enter, `Ctrl+K`, `Ctrl+,`) and the saving rules in `app/settings` stay as they are. The new accessibility rules apply to every page on top of them.

## Impact

- **Code:** `swiss-tool` gains a `build.rs` that puts the icon and version details into the `.exe`. `main.rs` points Rune at that icon (`rune::set_app_icon_resource`). `theme.rs` gains a bottom-edge token for text boxes, and any token that fails contrast is adjusted. A new headless test module checks names, states, tab order and contrast across every scene. Fixes the pass finds go in the page or control that fails.
- **Build:** a `.cargo/config.toml` links the C runtime statically for the release build, so the `.exe` runs on a clean PC. New scripts: `scripts/build-release.ps1` and `scripts/make-icon.ps1`, which produces `assets/logo/swiss-tool.ico` from the SVG.
- **Dependencies:** `winresource`, a build-only dependency, for the icon and version resource. `cargo-about` is installed as a tool for the third-party notices. Both are checked for advisories and recorded in `docs/security-advisories.md`. `signtool` from the Windows SDK signs the `.exe`.
- **Certificate:** a self-signed code-signing certificate is created once in your Windows certificate store (`Cert:\CurrentUser\My`). Its private key never leaves the store and is never committed. Only the public `.cer` goes in the repo and the zip.
- **Settings file and privacy:** no changes. The release build makes no network requests. Building does: timestamping the signature contacts a public timestamp server, and the build sends it only a hash of the `.exe`.
- **Risk:** linking the C runtime statically may not work with every Rune dependency. If it fails, the zip ships the runtime DLLs Microsoft allows apps to redistribute (app-local) instead. The contrast fix changes the look of every text box, so the approved screens are re-rendered for you to approve again.
