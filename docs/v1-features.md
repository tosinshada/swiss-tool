# Swiss Tool: version 1 features

Status: steps 1 and 2 of the build order (foundation and UI design) are done; the first complete tool is next. Updated 18 December 2026.

Swiss Tool is a desktop app for the small developer jobs that usually mean pasting data into a website: decoding a token, reading a certificate, making a key. It works offline, so tokens and keys stay on your machine.

It is inspired by [DevToys](https://github.com/DevToys-app/DevToys) and built in Rust with [Rune](https://github.com/anomalyco/rune).

## Decisions

Agreed on 17 December 2026:

| Question | Decision |
|---|---|
| Should the JWT tool also create and sign tokens? | No, v1 decodes and verifies. Changed on 24 December 2026: it now creates and signs too |
| Should the certificate viewer open password-protected `.pfx` / `.p12` files? | Yes |
| Should the app sit in the system tray and open with a global shortcut? | No, v1 is a normal window |
| Is "Swiss Tool" the final name? | Yes |
| Should there be a UI design phase? | Yes, before any tool is built |

## Tools in version 1

The tools marked ★ are the ones you named. They get built first.

### Encode and decode

| Tool | What it does in v1 |
|---|---|
| ★ Base64 | Encodes and decodes text and files, in standard and URL-safe form. Shows a preview when the decoded data is an image. |
| URL | Encodes and decodes text. Splits a URL into its parts, with query parameters in a table. |
| HTML entities | Encodes and decodes text. |

### Security

| Tool | What it does in v1 |
|---|---|
| ★ JWT | Shows the header and claims, with dates in readable form (in UTC) and expired tokens flagged. Verifies signatures with a secret or public key (HS, RS, PS, ES and EdDSA families). |
| ★ Certificate viewer | Opens PEM (pasted or from a file), DER, and password-protected `.pfx` / `.p12` files, including chains. Shows subject, issuer, validity, alternative names, key details, extensions, and SHA-1 and SHA-256 fingerprints. For `.pfx` files, says whether a private key is included but does not display it. |
| ★ Key generator | Creates RSA (2048, 3072, 4096), EC (P-256, P-384) and Ed25519 key pairs. Exports PEM (PKCS#8), OpenSSH or JWK format. Also creates random secrets in hex or Base64. |
| Hash | MD5, SHA-1, SHA-2 and SHA-3 for text and files, with optional HMAC. Compares the result against an expected value. |
| Password generator | Sets length and character types, and creates several at once. |

### QR codes

| Tool | What it does in v1 |
|---|---|
| ★ QR code | **Generate:** from text or a URL, with size and error correction options, saved as PNG or SVG. **Read:** from an image file, a dropped image or a pasted screenshot. |

### Data and conversion

| Tool | What it does in v1 |
|---|---|
| JSON formatter | Formats, minifies and validates, pointing to the line of any error. Optionally sorts keys. |
| JSON ↔ YAML | Converts in both directions. |
| Date and timestamp | Converts between Unix time (seconds or milliseconds), ISO 8601 and local time, in any time zone. |
| Number base | Converts between binary, octal, decimal and hexadecimal. |
| UUID | Creates UUID v4 and v7 and ULID, singly or in bulk. Inspects an existing ID. |

### Text

| Tool | What it does in v1 |
|---|---|
| Regex tester | Highlights matches as you type and lists capture groups. Uses Rust regex syntax, which differs slightly from JavaScript and .NET. |
| Text compare | Shows differences side by side or inline. |

## Added after version 1

Ranks 1 to 6 of the [feature ideas](feature-ideas.md), built in December 2026. Swiss Tool now has 20 tools. JSON compare was left out, because it is too close to Text compare.

| Tool | What it does |
|---|---|
| String escape | Escapes and unescapes text for JSON, C#, JavaScript, SQL, CSV and regex, with a choice of line ending. |
| JSON formatter: Tree | Shows JSON as a tree: expand and collapse all, search keys and values, and copy a value or its path. A document with a million values opens at its first level only. |
| JWT: Create | Builds a token from claims and signs it with a secret or private key, for the 12 algorithms the tool verifies. Warns about short keys. Decode also reads tokens with no signature or with quotes around them. |
| SQL formatter | Formats and minifies queries for the main dialects, and expands `sp_executesql` calls into SQL you can run. |
| CSV ↔ JSON | Converts both ways, with a choice of separator, and shows the rows as a table. |
| XML formatter | Formats, minifies and checks XML, pointing to the line of an error, and still formats what it can when the XML is broken. |

## How the app works

- **Favourites:** every tool page has a star beside its title that adds it to Favourites. The star is an addition to the approved design, made in step 3.
- **Finding a tool:** the sidebar has links to Home, Favourites, Recent and Settings, then the tools in folders grouped as above. The search button or `Ctrl+K` opens a search box over the app, with quick actions, recent tools, and tabs to narrow the results.
- **Smart paste:** paste anything on the home screen (`Ctrl+V` or the Paste button) and the app suggests up to three tools, best match first, each with a one-line reason, such as JWT for a token, then Base64 to decode each part, then Hash. Open takes you to the tool with the pasted text already in its input, replacing what was there; an image opens in QR code's Read mode. Text no tool recognises is offered to Hash. A private key is never suggested to a tool; the page says it can be pasted into JWT under Create. Home shows only a summary of what you pasted ("723 characters from the clipboard"), never the content, and drops it when you leave Home. It reads the clipboard only when you paste: never when Home opens or the window regains focus.
- **Live results:** output updates as you type. Slow work, such as RSA keys and large files, runs in the background.
- **Input and output:** every tool supports paste and copy. Tools that take files also accept drag and drop.
- **Errors:** invalid input gets a short explanation beside the field, and your input stays in place.
- **Dates:** shown in UTC, with a relative time such as "2 hours ago" where it helps. The Date and timestamp tool starts in this PC's time zone. The time zone database is bundled into the app, so conversions work the same on every PC and need no download.
- **Appearance:** light and dark themes that follow Windows, with a manual override.
- **Keyboard and screen readers:** every tool works without a mouse, and controls are labelled.

## Privacy rules

- The app makes no network requests.
- It saves only settings (theme, open sidebar groups, sidebar width, and when to clear copied secrets), favourites, recent tools (the tool's ID and when you opened it) and window position. Tool inputs and outputs are never saved unless you export them. Tests check that text typed into Base64, text pasted on Home, generated passwords, and the signing keys, claims and tokens of JWT's Create never reach the settings file.
- Passwords for `.pfx` files are used once to open the file and never saved.
- Private keys and secrets are hidden until you reveal them, and are copied using Rune's expiring clipboard option. Generated passwords are shown, as you chose, but are copied the same expiring way and dropped when you leave the page.

## Not in version 1

**Next candidates:**

- Certificate signing requests
- System tray and global shortcut
- JSONPath tester
- GZip, text case and statistics
- Cron expressions, Markdown preview, image conversion, colour tools, lorem ipsum

**Further out:** fetching a certificate from a live site (this needs network access), plugins, a command-line version, auto-update, and macOS or Linux releases. Rune supports both systems, so we should avoid Windows-only code where we can.

**Blocked by Rune:** opening a certificate by double-clicking it in Explorer. Rune does not yet pass opened files to apps on Windows, so v1 uses drag and drop or the file picker.

## Technical approach

**Structure:** tool logic lives in a plain Rust library with no interface code, so it can be tested alone. The Rune app sits on top, and each tool registers its name, group, search terms and paste detector in one place.

**Interface:** Rune's component library, `rune-kit`, already has the sidebar, code editor with syntax highlighting, diff view, tables and form controls we need.

**Libraries:** we use established Rust libraries for cryptography, certificates and QR codes. Candidates are `x509-parser`, `p12-keystore`, the RustCrypto family, `ssh-key`, `qrcode` and `rqrr`. We check each for security advisories before adopting it.

### Checking the work headlessly

Rune can render the app to an image and drive it with scripted input, without opening a window. A tool is done when:

1. Its logic passes tests against published examples, such as those in the JWT and Base64 standards.
2. Generated keys are accepted by `openssl` or `ssh-keygen`, and generated QR codes read back correctly.
3. `.pfx` files made with both older and current encryption open correctly, and a wrong password gives a clear error (certificate viewer only).
4. Its empty, filled and error states have been rendered in light and dark, and match the approved design.
5. A scripted run completes its main task, and its controls have labels in the element tree.

A few things still need a check in the real app: clipboard, drag and drop, and file pickers.

## UI design phase (done)

This phase settles how the app looks and works before any tool is built. The screens are designed in Claude Design, on a canvas called [Swiss Tool: screens](https://claude.ai/artifact/CNfTeTEhVb3VoaJHiRWvnz) (private to you until you share it). Each screen is 1040 × 720 pixels, with sample data, in light and dark. Because the canvas is not drawn by Rune, the first complete tool (step 3 of the build order) is where we confirm Rune can match the design.

**1. Direction (done).** Three directions for the JWT tool. You chose **Workbench**: calm and native to Windows 11, with a grouped sidebar and the search box described in [How the app works](#how-the-app-works). The other two, Inspector and Console, are kept on the canvas's Archive page.

**2. Key screens (done, approved 18 December 2026).** The Workbench direction applied to screens that cover every layout the 16 tools need. The sidebar and search are one shared component, so every screen uses the same navigation:

| Screen | Layout it settles | Also used by |
|---|---|---|
| Home | Sidebar, favourites, search, smart paste | Whole app |
| Base64 | Text in, text out | URL, HTML entities, JSON formatter, JSON ↔ YAML |
| JWT | One input, structured results | Timestamp, number base, regex tester |
| Certificate viewer | File input, password prompt, long details | Hash (files) |
| Key generator | Options, then generated output | Password, UUID |
| QR code | Image input and output, two modes | |
| Text compare | Side-by-side content | |
| Settings | Forms and preferences | |

**3. States and rules (moved to the build).** Empty, error, working and copied states, narrow window sizes, keyboard focus, and a short set of rules for colour, type and spacing. These were not drawn in this phase. Each is settled with the first tool that needs it, starting with Base64.

**Done when** you have approved the key screens in light and dark. The canvas and the rules are the reference for the build.

## Build order

1. **Foundation (done):** install Rust, get Rune's `hello` example rendering headlessly, and create the project.
2. **UI design (done):** the phase above, ending with your approval.
3. **First complete tool (done, 18 December 2026):** app shell, navigation and theme, with Base64 working end to end. This sets the pattern for the rest. The rules it settled are in [UI rules](ui-rules.md), and you approved the rendered screens against the canvas.
4. **Your named tools (done, 18 December 2026):** JWT, certificate viewer, key generator and QR code. You approved the rendered screens against the canvas, with the gaps listed in [UI rules](ui-rules.md), and checked them by hand in the real app.
5. **Remaining tools (done, 18 December 2026):** the other 11, then smart paste. All 16 tools now open their own working page. You approved the rendered screens against the canvas, with the gaps listed in [UI rules](ui-rules.md), and checked them by hand in the real app: smart paste with a token, a certificate and a screenshot, opening each suggestion; hashing and cancelling a file over 1 GB; a copied password left out of Windows clipboard history (`Win+V`) and cleared after the chosen time; Date and timestamp starting in this PC's time zone; and two files dropped into Text compare. All passed.
6. **Release (done, 19 December 2026):** accessibility pass, icon, and a portable Windows build, version 0.1.0. You approved the rendered screens and checked the zipped app by hand, and all checks passed: the main tasks with Narrator and the keyboard alone, a contrast theme, animation effects off, text size at 150%, the icon, and opening a downloaded copy past SmartScreen.

## Releasing

**What a release is.** A GitHub release with three files:

- `SwissTool-<version>-windows-x64-setup.exe`, the installer. It first asks who to install for: all
  users (the default), in Program Files with an administrator prompt, or the current user only, in
  their own programs folder without one. It adds a Start menu entry and an optional desktop shortcut.
- `SwissTool-<version>-windows-x64.zip`, the portable app in one folder.
- `SHA256SUMS.txt`, with the hash of both.

Both hold the same five files: `SwissTool.exe`, `README.txt`, `LICENSE.txt`,
`THIRD-PARTY-NOTICES.txt` and `SwissTool-signing.cer`. There is nothing else to install: the C
runtime is linked in (`.cargo/config.toml`). The app writes nothing beside itself. Settings stay
in `%APPDATA%\SwissTool`, shared by the installed and the portable app; the uninstaller asks
whether to remove them, and keeps them by default. It runs on 64-bit x64 Windows 11, and the
installer refuses anything else.

**Making one.**

1. Set the version in `Cargo.toml`, commit, and push.
2. Push the tag: `git tag v0.1.0`, then `git push origin v0.1.0`. The tag must match the version.
3. `.github/workflows/release.yml` runs the tests and the release build side by side. When both
   have passed, it waits for you: approve the `release` environment in the run's page on GitHub.
4. It signs the app, builds the installer, records build attestations and creates a **draft**
   release.
5. Download the draft's files on Windows 11. Install, open and uninstall the app, once for all
   users and once for you only, and open the one in the zip: the workflow never opens it. Then
   publish the draft.

If a draft is bad, delete it and the tag, fix the problem and tag again. Never replace a
published release; release a new version. Running the workflow by hand (**Run workflow**) only
tests and builds, without a tag, a key or a release.

**Trying a build on this PC.** Commit everything, then run:

```powershell
pwsh scripts/build-release.ps1
```

It runs the same steps as the workflow: it checks the tree is clean, runs `cargo fmt --check`,
clippy and every test, builds, checks the `.exe` loads only Windows' own DLLs, stages the files
(filling in the README and generating the notices with `scripts/make-notices.ps1`), signs and
checks the app, zips it, and builds, signs and checks the installer. Unlike the workflow, it then
opens the app from the zip for a few seconds, with its settings in a temporary folder. It stops
at the first failure and leaves no release files. `-AllowDirty` and `-NoTimestamp` make a trial
build with no `SHA256SUMS.txt`. The output is in `target/release/`. Publish only what the
workflow built, because only that has an attestation.

It needs Rust, the Windows SDK (`signtool`), the Visual Studio C++ tools (`dumpbin`),
`cargo-about` and Inno Setup 6 (versions in [Security advisories](security-advisories.md)). The
notices are made fresh for each release from `Cargo.lock`, and a library under a licence not
listed in `release/about.toml` stops the build.

**The signature and its limits.** The app, the installer and the uninstaller are signed with a
self-signed certificate, `CN=Swiss Tool`. Only its public part (`release/SwissTool-signing.cer`)
and its thumbprint (`release/signing.json`) are in the repository. Signing is timestamped, so a
release stays valid after the certificate expires in five years. The signature proves the file is
unchanged since it was signed; it does not prove who signed it, because Windows does not trust a
self-signed certificate. So SmartScreen warns ("More info", then "Run anyway"), and the README
and release notes show how to check the checksum, the attestation and the certificate's
thumbprint instead. The SignPath Foundation offers open source projects a trusted certificate for
free, but asks for an established reputation first.

**The signing key.** `scripts/new-signing-cert.ps1` makes the certificate and writes its private
key to a password-protected `.pfx` outside the repository. Three copies exist: the `.pfx` in your
password manager, a non-exportable one in `Cert:\CurrentUser\My` on the PC that made it, and the
secrets `SIGNING_PFX_BASE64` and `SIGNING_PFX_PASSWORD` in the repository's `release` environment.
That environment needs your approval and allows only `v*` tags. The workflow reads the key in a
separate job that runs no third-party code apart from Inno Setup, the Windows SDK and GitHub's own
actions.

If the key leaks, or the certificate is about to expire:

1. Run `scripts/new-signing-cert.ps1` with `-Replace` and a new `.pfx` path.
2. Replace both secrets, and commit the new `release/SwissTool-signing.cer` and
   `release/signing.json`.
3. Release a new version. After a leak, say in its notes, and in those of earlier releases, that
   the old thumbprint must no longer be trusted.

**Known accessibility gaps** are listed in [UI rules](ui-rules.md#known-accessibility-gaps) and
in the README.

## Risks and prerequisites

- **Rune builds and renders headlessly on this PC**, using Rust 1.99.1 and the Visual Studio C++ tools. Scripted clicks work too.
- **Clipboard, drag and drop, and file pickers** are covered by headless tests in step 3 (Paste and Copy through Rune's in-memory clipboard, Choose file and Save through scripted dialogs, drops through `drop_files`). They were also checked by hand in the real app on Windows on 18 December 2026, and all worked: paste and copy, the file picker, saving, dragging in a PNG and previewing it after decoding, the theme following into the title bar, and favourites, recent tools, theme and window position kept across a restart.
- **Step 4 was checked by hand in the real app on Windows on 18 December 2026, and all checks passed:** a token verified with a pasted public key; a password-protected `.pfx` opened and a DER file dropped; a private key generated and copied, which Windows clipboard history (`Win+V`) did not list and which was cleared after the chosen time; a QR image copied into another app; a screenshot of a QR code pasted into Read; and PNG and SVG saved.
- **Rune is pre-release.** We pin one revision and upgrade deliberately. The pinned revision is `24865d7eb2e6c1168c1eeab3ee1dbe8d1cfbaa7a`.
