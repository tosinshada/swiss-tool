# Design

## Context

See `proposal.md` for why. What shapes the approach:

- **`scripts/build-release.ps1`** already does most of a release in eight steps: clean tree and certificate check, format, lint and tests, release build, DLL check, staging, signing, zip and checksum, then opening the app from the unzipped folder. It runs `cargo` and reads the private key in one process.
- **The signing key** was created with `-KeyExportPolicy NonExportable` in `Cert:\CurrentUser\My` on one PC. It cannot be moved, so GitHub cannot use it. No GitHub release exists, so nothing public is signed with it.
- **The repository** is public with one maintainer, has Actions enabled, and has no workflows, environments, secrets or licence.
- **GitHub's `windows-2025` runner** has Visual Studio with the C++ tools, the Windows SDK, `rustup`, PowerShell 7 and Inno Setup 6.7.1 (image list read on 19 December 2026). It does not have `cargo-about`. Rune runs its own Windows tests on `windows-latest`, drawing with Windows' software renderer, so Swiss Tool's headless tests should work there. They have not been tried.
- **The app** sets no AppUserModelID, stores settings in `%APPDATA%\SwissTool`, and forbids unsafe code across the workspace.

## Goals / Non-Goals

**Goals:**

- Keep one set of build and packaging steps, used both on GitHub and on this PC.
- Keep the signing key away from every step that compiles or runs third-party code.
- Need no change to the app's code.

**Non-Goals:**

- Opening the app, or installing it, on the GitHub runner. You do both from the draft before publishing.
- Byte-for-byte reproducible builds. The attestation records where a file was built instead.
- Running tests on every push or pull request. The workflow is only for releases and trial runs.

## Decisions

### 1. Separate jobs, so the key never meets third-party code

```text
 push tag v0.1.0                      manual run (trial)
        |                                    |
        +-----------------+------------------+
                          |
          +---------------+----------------+
          v                                v
+-- job: test (no secrets) --+  +-- job: build (no secrets) ---+
| contents: read             |  | contents: read               |
| fmt, clippy, every test    |  | tag matches version -> build |
|                            |  | -> DLL check -> stage files  |
|                            |  | -> upload unsigned folder    |
+-------------+--------------+  +--------------+---------------+
              |                                |
              +----------------+---------------+
                               | both passed, version tags only
                               v
                  [ you approve: "release" ]
                               |
                               v
+---------- job: release (environment: release) -----------+
| permissions: contents, id-token, attestations: write     |
| import key -> sign app -> zip -> installer (signed)      |
| -> verify -> SHA256SUMS.txt -> attest -> draft release   |
| always: remove the key                                   |
+----------------------------------------------------------+
```

Tests, build scripts and procedural macros from about 190 crates run in `test` and `build`, which have a read-only token and no secrets. `release` never runs `cargo`. It uses only this repository's scripts, the Windows SDK, Inno Setup and GitHub's own actions.

`test` and `build` run side by side because one after the other took 22 to 27 minutes, of which 6 to 8 were the tests. `release` needs both, so a failing test still stops the release. `cargo-about` is its makers' own build, downloaded from their GitHub release and checked against a SHA-256 hash in the workflow, because compiling it took about three minutes.

A manual run (`workflow_dispatch`) runs only `test` and `build`, so the runner can be tried without a tag or a key. All jobs use the label `windows-2025`, not `windows-latest`, so a runner change is deliberate. Every action is pinned to a full commit SHA, with its version in a comment.

**Alternative:** one job that does everything. Simpler, but any dependency's build script could read the key.

### 2. The key: a password-protected `.pfx` in the `release` environment

- **Creating it, once, by you:** `scripts/new-signing-cert.ps1` is changed to create an exportable key, ask for a password, and write a `.pfx` to a path you give. It refuses a path inside the repository. It then replaces the copy in your store with a non-exportable one, so local builds can still sign. It writes the new public `release/SwissTool-signing.cer` and `release/signing.json` as before. The subject, algorithm and five-year life stay the same.
- **The old certificate:** the script still refuses to make a second identity by accident. A `-Replace` switch allows it, names the old thumbprint, and leaves the old certificate in your store for you to delete. Signing picks the certificate by thumbprint, so the two cannot be confused.
- **Storing it, by you:** two secrets in the `release` environment, `SIGNING_PFX_BASE64` and `SIGNING_PFX_PASSWORD`, set with `gh secret set --env release`. They are never repository-wide secrets. You also keep the `.pfx` and password in a password manager, because GitHub never shows a secret again.
- **Who can read it:** the environment requires your approval, allows only tags matching `v*`, and does not let administrators skip the rule. Workflows from forks cannot use it.
- **In the job:** the `.pfx` is decoded to the runner's temporary folder, imported into `Cert:\CurrentUser\My` without the exportable flag, and deleted at once. Its thumbprint must match `release/signing.json`. A final step that always runs removes the certificate. The secrets are passed as environment variables to the import step only, never on a command line.

**Alternatives:** keeping the current key and signing on this PC, which needs your PC for every release. Azure Artifact Signing, which is paid and open to individuals only in the US and Canada. SignPath Foundation, which is free but asks for a reputation the project does not have yet; it can replace this step later.

### 3. One script, three phases

`scripts/build-release.ps1` gains `-Phase Test`, `-Phase Build`, `-Phase Package` and, by default, all of them in that order:

| Phase | Steps | Needs |
|---|---|---|
| Test | Format, lint and every test | Rust |
| Build | Clean tree, public certificate matches `signing.json`, release build, DLL check, staging with the README and notices filled in | Rust, `dumpbin`, `cargo-about` |
| Package | Sign and verify the app, zip, build and verify the installer, write `SHA256SUMS.txt` | The key, `signtool`, Inno Setup |

`Build` also writes `release.json` beside the staged folder with the version, commit and commit time. `Package` reads it instead of calling `cargo`, and stops if its commit is not the one checked out. The check for the private key moves to `Package`.

The check that opens the app from the unzipped folder stays in a local run and is skipped on GitHub with `-SkipAppCheck`. `-AllowDirty` and `-NoTimestamp` keep their meaning: a trial run that writes no `SHA256SUMS.txt`. The timestamp call is retried once, since a release should not fail on one slow reply.

Files built locally are for trying things out. Only files built by the workflow are published, because only they have an attestation.

**Alternative:** putting the steps in the workflow file. Rejected, because the steps could then not be run or debugged on this PC.

### 4. Installer: Inno Setup 6

`release/SwissTool.iss`, compiled by `ISCC.exe` with the version and staged folder passed in. Main settings:

| Setting | Value | Why |
|---|---|---|
| `AppId` | A fixed GUID, never changed | Lets a new version replace the old one |
| `PrivilegesRequired` | `lowest` | Current user only, no administrator prompt |
| `DefaultDirName` | `{autopf}\Swiss Tool` | Becomes the user's own programs folder in this mode |
| `ArchitecturesAllowed` | `x64os` | Refuses Windows on Arm, which the spec does not support |
| `MinVersion` | `10.0.22000` | Refuses anything before Windows 11 |
| `CloseApplications` | `yes` | Asks to close Swiss Tool when it is open |
| `RestartApplications` | `no` | The finish page offers to open the app instead |
| `SignTool`, `SignedUninstaller` | set, `yes` | Signs the installer and the uninstaller with the same key |

The installed files are the five in the zip, plus Inno Setup's own uninstaller files. Windows names an open app by its file description ("Offline desktop tools for developers"), so the installer's own message says that it is Swiss Tool and that open work will be lost. A silent install has nobody to ask, so it stops while the app is open instead of closing it. The app's icon is used for the installer and for the Installed apps entry.

The script requires Inno Setup 6 and prints the exact version it used. Inno Setup 7 exists, but the runner has 6, and using the same one in both places avoids differences.

**Alternatives:**

- **MSI with WiX:** better for company-wide deployment and for SignPath, which can sign an MSI and its contents together. It needs more work for a per-user install, a desktop shortcut option and the question about settings. Moving later is possible, but users would uninstall the Inno Setup version first.
- **MSIX:** Windows refuses to install a package whose certificate it does not trust, so a self-signed one would need users to trust the certificate. The README advises against that.
- **`rune bundle --format win-setup`:** needs Rune's new `rune-update` crate inside the app, and the installer holds a full copy of the 56 MB app as well as the zip.

### 5. Uninstalling: ask about settings, and check the app is closed

Inno Setup does not check for an open app when uninstalling, and Windows will not delete a running `.exe`. Before removing anything, a few lines of Pascal in the `.iss` try to open `SwissTool.exe` for writing. If that fails, the user is asked to close the app, with Retry and Cancel. A silent uninstall stops with an error instead. This needs no mutex in the app, which would mean unsafe code or a new dependency.

The settings question comes next, with No (keep) as the default. A silent uninstall keeps them. Yes removes `%APPDATA%\SwissTool` and nothing above it.

### 6. Draft release, created with `gh`

- **Tag check:** `build` compares the tag with `v` plus the version from `cargo metadata`, before compiling.
- **Existing release:** `release` checks before signing, and stops if the tag already has one. To redo a failed draft you delete it and run the job again. A published release is never replaced; a fix gets a new version.
- **Creation:** `gh release create v<version> --draft --verify-tag` with the three files. GitHub adds its own source code archives to every release, which are not among the three. Its notes come from `release/notes.md`, with the version, thumbprint and SHA-256 fingerprint filled in by the same code as the README.
- **Attestation:** `actions/attest` runs on the installer and the zip before the release is created, so no draft exists without one.

No third-party action is used to create the release, because that job can write to the repository and read the key.

### 7. Licence

`LICENSE` holds the standard MIT text with "Copyright (c) 2026 Tosin Shada", matching the copyright in the `.exe`. `license = "MIT"` goes in `[workspace.package]`, and both crates inherit it. Staging copies it as `LICENSE.txt` with Windows line endings. All of the app's dependencies are under permissive licences, which `cargo-about` already enforces, so MIT raises no conflict.

## Risks / Trade-offs

- [The tests or lints fail on the runner because of fonts, time zone, graphics or memory] → The first task is a manual run of `build`. A test that depends on this PC is fixed to not depend on it. Tests are not skipped to get a release out.
- [The secret leaks and someone signs a file as Swiss Tool] → Access is limited as in decision 2. If it happens: delete the secrets, make a new certificate, publish a new release with its thumbprint, and say so in the release notes. A self-signed certificate cannot be revoked by an authority, so users rely on the notes and the attestation, which a stolen key cannot fake.
- [The attestation and checksum prove origin, but SmartScreen still warns, for the installer too] → Accepted. The release notes and README explain it. PCs with Smart App Control on may refuse to run the app, and the notes say so.
- [An app that crashes only as a signed release build reaches the draft] → You install and open it from the draft before publishing, with the checks listed in `tasks.md`.
- [The unsigned build passed between the jobs can be downloaded by signed-in GitHub users] → It holds nothing secret, is named `unsigned-build`, and is deleted after seven days.
- [A runner update changes Inno Setup or the SDK] → The script checks for Inno Setup 6, and prints every tool version. If version 6 is removed from the image, the build stops with a clear message.
- [The release build is slow on a four-core runner] → The tests run beside it, so a run takes about as long as the release build, 13 to 15 minutes. Nothing is cached between runs: a cache filled by another run could reach a signed release, and GitHub deletes caches unused for seven days, so most releases would not find one. The time limits are 45 minutes for `test` and 60 for `build`.

## Migration Plan

1. Merge the licence, scripts and workflow. Nothing is released by merging.
2. Run the workflow by hand to try `build` on the runner.
3. You create the new certificate, the `release` environment and the two secrets, and commit the new public certificate files.
4. Push `v0.1.0`, approve the run, check the draft and publish it.

**Rollback:** before publishing, delete the draft and the tag. After publishing, mark the release as withdrawn in its notes and publish a fixed version. Anyone who ran a copy built earlier on this PC keeps their settings, because the settings folder does not change.
