# Design

## Context

See `proposal.md` for why. The current state that shapes the approach:

- **The app** is one binary, `swiss-tool` (`crates/swiss-tool`), at version 0.1.0 from the workspace. `main.rs` already sets `windows_subsystem = "windows"` for release builds, so no console window opens. Settings live in `%APPDATA%\SwissTool\prefs.json` (`prefs::Store::open`), and Settings shows `Swiss Tool 0.1.0` from `CARGO_PKG_VERSION`.
- **Headless checks:** about 60 scenes in `scenes.rs`, rendered by `scripts/render-scenes.ps1`. Tests drive a `Runtime<State>` and read `rt.accessibility_json()`. Helpers in `src/tests.rs` (`tree`, `focused`, `tab_to`, `label_of`) already check single labels and focus. There is no sweep across every page yet.
- **Theme tokens** are in `theme.rs` and listed in `docs/ui-rules.md`. A rough check of the listed values already shows one failure: light `field_border` `#d6d6d6` on `field` `#fbfbfb` is about 1.4:1, below the 3:1 that control edges need.
- **Rune at `24865d7`**, checked in the source:
  - **Icon:** `rune::set_app_icon_resource(id)` makes every new window use an icon resource compiled into the `.exe`. `set_app_icon(png)` sets pixels at run time. Rune does not load the `.exe`'s own icon unless told to.
  - **Packaging:** `rune bundle --format win-dir|win-zip` (in `rune-cli`) copies the icon into an `Assets/` folder but does not embed it in the `.exe`, and `rune-cli` is not installed here.
  - **Contrast themes and text size:** Rune reads both Windows settings and reports them to apps (`Cx::system_contrast`, `Cx::system_text_scale`), but the app does not use either. (Corrected during implementation; this first said Rune exposed no contrast theme API.)
- **Tools on this PC:** `signtool` 10.0.26100 is in the Windows SDK (`C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64`). The Visual Studio C++ tools provide `rc.exe`. `cargo-about` is not installed.
- **The repo** has a GitHub remote, but no `README.md` or `LICENSE`.

## Goals / Non-Goals

**Goals:**

- Make accessibility checks part of `cargo test`, so later tools cannot regress them silently.
- Build a release from one script that anyone with this repo and the toolchain can run, and that refuses to produce a zip that has not been tested and signed.
- Keep the release dependency-light: no installer framework, no extra runtime, no tool beyond Rust, the Windows SDK and `cargo-about`.

**Non-Goals:**

- An installer, MSIX, Start menu entries, file associations or auto-update.
- A certificate trusted by Windows (bought from a certificate authority) and getting past SmartScreen.
- Following Windows contrast themes, the Windows text size setting or turning off animation effects, where the app does not follow them already. These are checked and recorded (see the `app/accessibility` spec), not built.
- Publishing the release, such as on GitHub. The script produces the zip and checksums locally, and you decide where to post them.
- Windows on Arm, macOS and Linux builds.

## Decisions

### 1. Accessibility checks: one sweep test over every scene

A new test module, `crates/swiss-tool/src/a11y_tests.rs`, renders every entry in `scenes::SCENES` in light and dark at the scene's size and walks the accessibility tree:

- **Names and roles:** every focusable or actionable node has a role and a non-empty name. Images have a description unless marked decorative. Siblings with the same name and role, such as several "Copy" buttons, fail unless their names differ.
- **States:** nodes with an expandable, selectable, checkable or current role carry that state.
- **Secrets:** in `keys-rsa` and `keys-secret` (hidden), no node's name, value or description contains any part of the generated key.
- **Tab order:** from the top of each tool page, `Tab` is pressed until focus wraps. Each focused node's bounds are recorded, and the test fails if focus skips a focusable node or goes backwards in reading order. Reading order means sorted by row band, then x. Shift+Tab must give the reverse. Search and the dialogs are tested separately, for the focus trap and for return on Escape.
- **Focus visibility:** after each Tab, the focused node's bounds lie inside the visible viewport, so scrolled pages scroll it into view.

**Why a sweep over scenes:** the scenes already put every page into its interesting states, with real data. A sweep covers new tools for free, where per-page tests would each need writing. **Alternative:** Rune's `--tree` dump plus a PowerShell checker. Rejected, because it runs outside `cargo test` and is easy to forget.

Failures are fixed in the shared control (`ui/controls.rs`, `ui/tool.rs`) where possible, and in the page otherwise. Hard-coded names such as "Copy" gain the item they act on ("Copy SHA-256").

### 2. Contrast: computed from the tokens, not from screenshots

A unit test in `theme.rs` lists every foreground and background pair the UI rules use: text, muted and faint on `win`, `layer`, `card`, `field` and `sel`; `accent` as text and as the focus ring on each surface; `on_accent` on `accent`; `bad`, `ok` and `warn` text and icons on their `_bg` boxes; the regex highlight shades under text; the diff tints under text; and control edges on their surfaces. It computes WCAG 2.2 contrast ratios and asserts 4.5:1 for text and 3:1 for edges, icons and focus, in both palettes.

**The text box edge:** Windows 11 text boxes keep a faint outline and add a darker 1-pixel line along the bottom edge. A new token, `field_bottom`, holds that line's colour, chosen to reach at least 3:1 against `layer` and `card` in both themes (around `#8a8a8a` light and `#9a9a9a` dark, tuned by the test). This keeps the canvas's look and meets the rule. The focused 2-point accent line already sits in the same place and replaces it on focus. **Alternative:** darken `field_border` all round. Rejected, because it makes every text box heavier than the approved design and than Windows itself.

Any other token that fails is adjusted by the smallest change that passes. Every change is recorded in `docs/ui-rules.md`, and the scenes are re-rendered for your approval.

**Why tokens rather than pixels:** the colours come only from `theme.rs` (a UI rule), so checking the pairs is exact and fast. Anti-aliased screenshots would need sampling heuristics. Scenes cover what tokens cannot, such as an icon drawn on an unexpected surface, through the scaling pass below and your review.

### 3. Display scaling: rendered, then reviewed

`scripts/render-scenes.ps1` gains a `-Scale` parameter, passed to Rune's `--scale`. The release task renders a smaller set (Home, Settings, search, one scene per layout and every dialog) at 1.5 and 2. The smallest window (640 × 480) is covered at scale 2 through `--size`. A headless test also asserts that no text node's bounds overflow its parent's clip at scale 2 for those scenes. Rune reports text bounds, so clipping is detectable. Overlap is judged by eye in the renders.

### 4. Icon: one `.ico`, embedded at build time

- **Source:** `assets/logo/swiss-tool-light.svg`, the white mark on the accent tile, which reads on both light and dark taskbars. One icon, as the spec says, so no light and dark pair.
- **Rasterising:** `scripts/make-icon.ps1` renders the SVG at 16, 20, 24, 32, 40, 48, 64 and 256 pixels and packs them into `assets/logo/swiss-tool.ico` as 32-bit bitmaps with alpha. It uses a small dev-only Rust example, `crates/swiss-tool/examples/make_icon.rs`, built on Rune's own SVG rasteriser (`rune_svg::render_svg_rgba`), so no new image tool is needed. The `.ico` container is a few lines of byte writing, not a library. The `.ico` is committed, so normal builds do not rasterise. If 16 or 20 pixels blur, the mark's strokes are thickened in a hand-tuned `swiss-tool-small.svg` used for those sizes only.
- **Embedding:** `crates/swiss-tool/build.rs` uses `winresource` (build-only, Windows-only) to compile the `.ico` as icon resource 1, together with a `VERSIONINFO` block (product name, file description from the crate's `description`, version from `CARGO_PKG_VERSION`, and a copyright line). `main.rs` calls `rune::set_app_icon_resource(1)` before `run()`, for both the real run and the headless `--` run, so windows take the same icon.

**Alternatives:** `embed-resource` with a hand-written `.rc` file. It works too, but needs the `VERSIONINFO` block written by hand, where `winresource` fills it from Cargo. `rune bundle` alone does not embed the icon.

### 5. Self-contained `.exe`: static C runtime

`.cargo/config.toml` sets `-C target-feature=+crt-static` for `x86_64-pc-windows-msvc`, so `SwissTool.exe` does not need `VCRUNTIME140.dll`. Applying it to every build keeps debug and release builds alike. `build-release.ps1` checks the result with `dumpbin /dependents` and fails if any `VCRUNTIME*` or `MSVCP*` DLL is listed.

**Fallback** (see Risks): if a dependency will not link statically, ship `vcruntime140.dll` and `vcruntime140_1.dll` app-local in the folder, as Microsoft allows. The `Portable package` requirement would then need its file list amended, so this would come back to you first.

### 6. Signing: self-signed certificate in the user store, `signtool` by thumbprint

- **Creating the certificate, once,** with `scripts/new-signing-cert.ps1`, run during apply once you give the go-ahead, because it adds a signing identity to your Windows certificate store (no admin rights needed, and nothing is added to the trusted roots): `New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=Swiss Tool" -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -NotAfter (5 years) -CertStoreLocation Cert:\CurrentUser\My`. Its public part is exported to `release/SwissTool-signing.cer`, which is committed. The private key is non-exportable and stays in the store, so it cannot leak through the repo. The thumbprint goes in `release/signing.json` (thumbprint and subject only), which the build reads.
- **Signing:** `signtool sign /fd SHA256 /sha1 <thumbprint> /s My /tr http://timestamp.digicert.com /td SHA256 SwissTool.exe`. Timestamping keeps the signature valid after the certificate expires. It needs the network at build time only, and sends only a hash.
- **Checking:** `Get-AuthenticodeSignature` reports `UnknownError` for a self-signed root. That status is expected, so the script instead checks that `SignerCertificate.Thumbprint` matches `signing.json`, that a `TimeStamperCertificate` is present, and that `signtool verify /pa` fails *only* with the untrusted-root error. A tampered file gives `HashMismatch`, which the script treats as fatal.

**Alternatives:** keep the certificate as a `.pfx` with a password in an environment variable. Rejected, because a key file on disk is easier to leak than a non-exportable store key. Use `rune bundle --sign`: it wraps the same `signtool` call, but would bring in `rune-cli` only for this.

### 7. Release script: plain PowerShell, not `rune bundle`

`scripts/build-release.ps1` runs these steps in order and stops at the first failure:

1. Check that the working tree is clean and `HEAD` is committed, and read the version from `cargo metadata`.
2. Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace --locked`.
3. Run `cargo build -p swiss-tool --release --locked`.
4. Check the `.exe` has no dynamic C runtime dependency (`dumpbin`).
5. Stage `target/release-staging/SwissTool-<version>/`: copy the `.exe` as `SwissTool.exe`, plus `release/README.txt` (with the version and thumbprint filled in), `THIRD-PARTY-NOTICES.txt` and `release/SwissTool-signing.cer`.
6. Sign `SwissTool.exe` and check the signature (decision 6).
7. Zip the staged folder to `target/release/SwissTool-<version>-windows-x64.zip`, with entries in a fixed order and fixed timestamps, then write `SHA256SUMS.txt`.
8. Unzip into a temporary folder, list the contents against the expected four files, and open `SwissTool.exe` from there as a smoke test: its window must appear within 30 seconds, respond, and close normally with exit code 0, leaving its folder and your own settings unchanged. `%APPDATA%` points at a temporary folder for that run. (Changed during implementation: this first ran `--list-scenes`, but Rune leaves its headless tools out of release builds. Its `tooling` feature would add them back along with an inspection socket, which does not belong in an app that handles private keys.)

**Why not `rune bundle --format win-zip`:** it does not embed the icon, needs `rune-cli` built from the pinned revision, and its zip layout (`Assets/`) differs from the spec's. A 100-line script is easier to read and audit. It can move to `rune bundle` later if an installer or MSIX is wanted.

### 8. Third-party notices: `cargo-about`

`cargo-about` (pinned version, installed with `cargo install --locked`) generates `THIRD-PARTY-NOTICES.txt` from `about.toml` and a plain-text template (`release/about.hbs`), for the `swiss-tool` package and target `x86_64-pc-windows-msvc`, so only libraries actually built in are listed. `about.toml` lists the accepted licences (MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, MPL-2.0 and others the dependency tree needs). Any library under a licence not on the list fails the build. Rune's own `THIRD_PARTY_NOTICES.md` from the pinned checkout is appended, because it covers code that Rune vendors without a crate (fonts, tables). The generated file is not committed. It is made fresh on each release build, so it always matches `Cargo.lock`.

### 9. README for the zip

`release/README.txt` is a template with `{version}` and `{thumbprint}` placeholders. It covers: what the app is and that it works offline; how to run it (unzip, open `SwissTool.exe`); the SmartScreen prompt ("More info", then "Run anyway") and why it appears; how to check the checksum (`Get-FileHash`) and the signature (Properties, then Digital Signatures, and compare the thumbprint); where settings are kept and how to remove everything; supported Windows versions; and the known accessibility gaps.

### 10. Release checks on this PC

The finished zip is checked on this PC rather than on a separate clean machine:

- **Imports:** `dumpbin /imports SwissTool.exe` lists every DLL, and each is checked against Windows' own system DLLs (in `C:\Windows\System32`, signed by Microsoft). Any Visual C++ runtime DLL, or any DLL that is not part of Windows, fails the check.
- **As a download:** the zip gets a `Zone.Identifier` stream (`ZoneId=3`), the mark Windows puts on files from the internet. It is unzipped with Explorer's Extract All, which carries the mark onto the `.exe`, and opened, so the real SmartScreen prompt shows. The app must start without asking for administrator rights.
- **Read-only folder:** the extracted folder is made read-only, a favourite is added, and the folder is compared before and after.

## Risks / Trade-offs

- [Static C runtime fails to link with a Rune or crypto dependency] → Tried first, in task 1. Fallback: app-local `vcruntime` DLLs, which changes the package's file list, so it comes back to you before going ahead.
- [Self-signed signature gives users little assurance, and SmartScreen still warns] → Accepted, as you chose. The README is honest about it, and the checksum and thumbprint give a way to confirm the download. A trusted certificate can replace it later without changing the script, by swapping the thumbprint.
- [Timestamp server unreachable at build time] → The script retries once, then fails with a clear message. `-NoTimestamp` builds an unsigned-time signature for local testing only, and the script refuses to write `SHA256SUMS.txt` in that mode, so it cannot be mistaken for a release.
- [The `field_bottom` line and any other token changes alter approved screens] → Changes are kept minimal, recorded in `docs/ui-rules.md`, and re-rendered for your approval before the release is cut.
- [The tab-order heuristic (row band, then x) misjudges a layout, such as a two-column card grid] → A per-scene allow list in the test names the expected exceptions, each with a comment. Your Narrator pass is the final check.
- [This PC has Visual Studio and the Visual C++ runtime installed, so a missing runtime would not show up by running the app here] → The build checks the `.exe`'s imports instead (decision 5), and the release check (decision 10) confirms every imported DLL ships with Windows. No clean VM is needed: Windows Sandbox and Hyper-V are not available on Windows 11 Home.
- [`winresource` or `cargo-about` carries an advisory] → Checked with `cargo audit` and recorded in `docs/security-advisories.md` before adoption, as with every earlier dependency. `winresource` is build-time only and never ships in the `.exe`.

## Migration Plan

Nothing to migrate: settings, their location and their format are unchanged, so a user who ran a development build keeps their favourites. To roll back a bad release, remove its zip and checksum line wherever it was posted. Nothing is installed, so nothing needs uninstalling beyond deleting the folder.

## Open Questions

- **Swiss Tool's own licence.** The repo has no `LICENSE`. The zip's file list in the spec does not include one, and third-party notices do not depend on it. If you choose a licence later, it is added to the package and the spec's file list in a follow-up.
- **Where to publish** the zip and `SHA256SUMS.txt` (for example a GitHub release on `tosinshada/swiss-tool`). This is your step after the build and does not change the build.
