# Proposal

## Why

Version 0.1.0 exists only as a portable zip built and signed on one PC, and nobody else can download it. People expect a Windows app to have an installer and a public download page, and a release should not depend on one machine. Nothing has been published yet, so this is the cheapest time to change how releases are signed and to add a licence.

## What Changes

**Installer**

- Each release gains `SwissTool-<version>-windows-x64-setup.exe`. It installs for the current user only, without administrator rights, and adds a Start menu entry and an optional desktop shortcut.
- A newer installer replaces the older version in place and asks to close the app if it is open.
- Uninstalling from Windows Settings removes the app. It keeps the user's settings unless they choose to remove them.
- The portable zip stays, and works as before.

**Releases from GitHub Actions**

- Pushing a version tag such as `v0.1.0` tests, builds, signs and packages the release, then creates a **draft** GitHub release. You check the draft and publish it yourself.
- The release holds the installer, the zip and `SHA256SUMS.txt`, and each download gets a GitHub build attestation that shows which commit and workflow built it.
- The workflow does not open the app. You open it from the draft before publishing.

**Signing**

- **BREAKING** (for the certificate only, and nothing has been published with it): a new self-signed `CN=Swiss Tool` certificate replaces the current one, whose key cannot leave this PC. The new key is stored as an encrypted GitHub secret that only an approved run for a version tag can read.
- The app, the installer and the uninstaller are all signed. SmartScreen still warns, as it does now, because Windows does not trust a self-signed certificate.

**Licence**

- Swiss Tool is released under the MIT licence. The licence text is in the repository, the zip and the installed folder.

**Not in this change:** auto-update, winget, a certificate Windows trusts (including SignPath), an MSI or MSIX package, Windows on Arm, and a project home page or repository README.

## Capabilities

### New Capabilities

None. Everything here is about how the app is delivered, which `app/release` already covers.

### Modified Capabilities

- `app/release`:
  - Added: the installer, upgrading, uninstalling, publishing on GitHub, build attestations and the MIT licence.
  - Changed: the zip is one of two downloads and gains `LICENSE.txt`; unsupported systems are refused by the installer; what is left on the PC depends on which download was used; signing covers the installer and uninstaller, and the key may be held as a GitHub secret; the checksum file covers both downloads; and a release is built by pushing a tag.

## Impact

- **Code:** no change to the app itself. The Cargo manifests gain `license = "MIT"`.
- **New files:** `LICENSE`, `.github/workflows/release.yml`, the installer script `release/SwissTool.iss` and the release notes template `release/notes.md`.
- **Changed files:** `scripts/build-release.ps1` is split into a build phase and a package phase, so the workflow and a local run share the same steps. `scripts/new-signing-cert.ps1` creates a key that can be exported once. `release/README.txt`, `release/SwissTool-signing.cer`, `release/signing.json`, `docs/v1-features.md` and `docs/security-advisories.md` are updated.
- **Tools:** Inno Setup 6, which is already on GitHub's Windows runners. You install it on this PC only to build the installer locally. It is a build tool; the installer and uninstaller it produces are part of the download.
- **Your part on GitHub:** you create the `release` environment, with you as its approver, and add the two signing secrets yourself.
- **Privacy:** unchanged. The app and the installer make no network requests. Building contacts a timestamp server, as now, and GitHub's attestation service.
- **Risk:** the tests have never run on a GitHub runner, so the first task is a trial run there. A leaked signing key would let someone sign files as Swiss Tool; see `design.md` for how access is limited.
