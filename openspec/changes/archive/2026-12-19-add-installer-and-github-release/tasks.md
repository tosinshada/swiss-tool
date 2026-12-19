# Tasks

Tasks marked **(you)** need your GitHub account, your password or your eyes on a real Windows 11 desktop.

## 1. Licence

- [x] 1.1 Add `LICENSE` with the MIT text and "Copyright (c) 2026 Tosin Shada", and `license = "MIT"` in `[workspace.package]`, inherited by both crates; verify `cargo metadata --no-deps` reports MIT for `swiss-core` and `swiss-tool`, and that `scripts/make-notices.ps1` still runs and lists neither of them

## 2. Split the release script

- [x] 2.1 Split `scripts/build-release.ps1` into `-Phase Build` and `-Phase Package` as in design decision 3, with `release.json` passed between them and the private key needed only by `Package`; verify that `-Phase Build` succeeds with no signing key in the store, that `Package` stops when `release.json` names another commit, and that a run with no `-Phase` does both
  - Checked in a temporary clone: with a certificate whose key is not on this PC, Build passes and Package stops at the key check. Package also refuses files staged from another commit, or with uncommitted changes.
- [x] 2.2 Add `LICENSE.txt` to the staged folder and the zip's expected files; verify a trial build (`-AllowDirty`) gives a zip with exactly the five files in the `Portable package` requirement, and that the licence matches `LICENSE`
- [x] 2.3 Add `-SkipAppCheck`, and retry the timestamp call once; verify a local run still opens the app from the zip by default, a run with the switch does not, and an unreachable timestamp server is tried twice before the step fails
  - An unreachable server (`-TimestampUrl http://127.0.0.1:9`) is tried twice, then the step fails and no files are left.
  - Found on the way: the check that accepts only the "untrusted root" error failed at random, because `signtool` writes to two streams whose lines can interleave. It now looks for each part of the message in any order, and still refuses a changed file (`HashMismatch`) and an unsigned one.
- [x] 2.4 Add a tag check that takes the tag name and compares it with the version from `cargo metadata` before building; verify `v0.1.0` passes, and `v0.2.0` stops before compiling with a message naming both versions

## 3. Try the build on GitHub

- [x] 3.1 Add `.github/workflows/release.yml` with only the `build` job from design decision 1: started by `v*` tags and by hand, `windows-2025`, read-only permissions, actions pinned to commit SHAs, `cargo-about` at the version in `docs/security-advisories.md`, and the staged folder uploaded as `unsigned-build` for seven days; verify the file has no reference to any secret
  - The file holds both jobs. The `build` job has no secret and a read-only token. Dependencies are not cached between runs, unlike the first design: a cache from another run could reach a signed release.
- [x] 3.2 Once you agree to push it, run the workflow by hand; verify format, lint, every test, the release build, the DLL check and staging pass on the runner, and record how long it takes
  - Passed first time on 19 December 2026 at commit `b710669`: https://github.com/tosinshada/swiss-tool/actions/runs/50537330048. It took 27 minutes: 3 to install `cargo-about`, 8 for format, lint and tests, 14 for the release build, and 1 to stage. The 90-minute limit stays. The artifact holds the five staged files and `release.json`, and the `release` job was skipped.
- [x] 3.3 Fix whatever depends on this PC (fonts, time zone, graphics, paths), without skipping or weakening a test; verify the run passes on GitHub and `cargo test --workspace` still passes here
  - Nothing needed fixing. The same 527 tests pass on the runner and here, with the same 4 ignored.
- [x] 3.4 Shorten the run, as you asked: run the tests beside the release build in a `test` job that `release` also waits for, and download `cargo-about` ready-made with a SHA-256 check; verify a failing test, a wrong hash and a wrong version each stop their step, and that the run on GitHub is shorter than the 22 to 27 minutes before
  - Run 50548756492 at commit `b69539d` needed approval after 13 minutes: `build` took 12m49s and `test` 7m11s side by side. The `cargo-about` download passed its hash and version checks on the runner. The three failures were each tried here with GitHub's shell wrapper, using a stand-in archive for `cargo-about`.

## 4. Installer

- [x] 4.1 **(you)** Agree to installing Inno Setup 6 on this PC, and record it as a build tool in `docs/security-advisories.md`; verify `ISCC.exe` runs and reports version 6
  - You agreed on 19 December 2026. Installed 6.7.1 for your user with winget, which checked its SHA-256; it is the version on the `windows-2025` runner.
- [x] 4.2 Write `release/SwissTool.iss` with the settings in design decision 4, and build it from the `Package` phase; verify a trial build gives `SwissTool-0.1.0-windows-x64-setup.exe`, and that a missing Inno Setup, or another major version, stops the script with a clear message
- [x] 4.3 Sign the installer and uninstaller, and check both signatures the way the app's is checked; verify the installer and the installed `unins000.exe` show signer `CN=Swiss Tool` with the thumbprint in `signing.json`, SHA-256 and a timestamp
- [x] 4.4 Add the uninstall steps in design decision 5 (check the app is closed, then ask about settings); verify each scenario in the `Uninstall` requirement, and that a silent uninstall keeps the settings and stops with an error while the app is open
  - Checked by driving the real windows: with the app open, Cancel leaves everything in place and Retry asks again. No is the default and keeps the settings unchanged; Yes removes `%APPDATA%\SwissTool`. A silent uninstall keeps the settings, and with the app open it exits with 1 and removes nothing.
- [x] 4.5 Test install and upgrade on this PC, with your own `%APPDATA%\SwissTool` backed up first; verify every scenario in `Installer` and `Upgrade in place`, using a trial installer with a higher version number, and that no file, shortcut or registry entry from the installer is left after uninstalling
  - Installed without elevation to `%LOCALAPPDATA%\Programs\Swiss Tool`. A trial 0.1.1 installer replaced 0.1.0 and left one Installed apps entry. After uninstalling, the folder, shortcuts and entry are gone. Windows keeps its own record in `AppListBackup`.
  - With the app open, Windows lists it by its file description, "Offline desktop tools for developers", so the installer's message now says that it is Swiss Tool and that open work will be lost. A silent install stops instead of closing the app.
  - An unsupported Windows was simulated by raising the minimum version above this PC's: the installer says the version is not supported and exits.
- [x] 4.6 Write the installer and zip hashes to `SHA256SUMS.txt`, and remove both files when a run fails; verify `Get-FileHash` matches both lines, and that a failing test leaves no zip, installer or checksum file
  - Checked from a clean commit in a temporary clone: all tests passed and both lines match. A deliberately failing test leaves no zip, installer, notes or checksum file. The file uses plain line feeds, so `sha256sum -c` can read it too.

## 5. Signing key

- [x] 5.1 Change `scripts/new-signing-cert.ps1` as in design decision 2: exportable key, password prompt, a `.pfx` path that must be outside the repository, the store copy made non-exportable, and `-Replace`; verify with a throwaway subject that the `.pfx` opens only with its password, the store copy cannot be exported, a path inside the repository is refused, and an existing certificate stops it without `-Replace`; then remove the throwaway certificate
- [x] 5.2 **(you)** Run the script with `-Replace` to create the real certificate, and keep the `.pfx` and its password in your password manager; verify `release/SwissTool-signing.cer` and `release/signing.json` hold the new thumbprint, and `git status` shows no `.pfx`
  - Done on 19 December 2026. Both files hold the new thumbprint, no `.pfx` is in the repository, and the stored key cannot be exported. Keeping the `.pfx` safe is your own check.
- [x] 5.3 **(you)** Create the `release` environment (your approval required, only `v*` tags, administrators cannot skip it) and add `SIGNING_PFX_BASE64` and `SIGNING_PFX_PASSWORD` to it; verify `gh secret list --env release` lists both names and `gh secret list` lists neither
  - Done on 19 December 2026. The environment was created with `gh api` and its settings read back. Both secrets are listed for `release` and neither for the repository. Whether the key matches the certificate is first checked by the import step in 8.3.

## 6. Release job

- [x] 6.1 Write `release/notes.md`: which download to choose, SmartScreen and Smart App Control, how to check the checksum, signature and attestation, and the certificate's thumbprint and SHA-256 fingerprint; verify it covers everything in `Published on GitHub` and that the build stops on an unfilled placeholder
- [x] 6.2 Add the `release` job from design decision 1: check that the tag has no release, import the key, run `-Phase Package -SkipAppCheck`, attest both downloads, create the draft with `gh`, and always remove the key; verify by reading the file that the secrets reach only the import step, the job never runs `cargo`, it runs only for tags, and every action is pinned to a commit SHA
  - Checked by reading and parsing the file. It first runs for real in 8.2 and 8.3.

## 7. Documentation

- [x] 7.1 Update `release/README.txt` for both downloads: installing, running without installing, uninstalling each, the shared settings folder, checking the installer, the attestation command and the licence; verify each README point in the `app/release` spec is present, and the commands work in PowerShell 7 and Windows PowerShell 5.1
- [x] 7.2 Update `docs/v1-features.md` (Releasing: the workflow, the draft check, the new key, where it is kept and what to do if it leaks, and the installer moved out of "Further out"), `docs/security-advisories.md`, and the Purpose of `openspec/specs/app/release/spec.md`, which still describes only a portable package; verify they match the scripts and the workflow

## 8. First release

- [x] 8.1 Run the full local build from a clean commit; verify it passes with the new certificate and the zip, installer and checksums check out
  - Passed on 19 December 2026 from a clean commit in a temporary clone, with the new certificate `40DDAE01CB1DA6ED24016FA00D437F9190921FD4`. The app and installer are signed and timestamped, both checksums match, the app opened from the zip, and the README and release notes show the new thumbprint.
- [x] 8.2 Once you agree, push the tag `v0.1.0`; verify the `release` job waits for you and cannot start signing before you approve
  - Pushed on 19 December 2026 at commit `8a71212`: https://github.com/tosinshada/swiss-tool/actions/runs/50544188122. The build passed in 22 minutes. The `release` job then waited for approval with none of its steps started, and no release existed.
- [x] 8.3 **(you)** Approve the run; verify the draft "Swiss Tool 0.1.0" holds exactly the three files, and that the job's log shows no part of the key or password
  - Second try, 19 December 2026, run 50548756492 at commit `b69539d`: every step passed, in 42 seconds. The draft holds the installer, the zip and `SHA256SUMS.txt`, and GitHub's own hashes of both downloads match the ones the job printed. The log shows both secrets as `***` and has no long run of encoded text.
  - First try, 19 December 2026, run 50544188122: you approved it. The key matched the certificate, and the app, zip and installer were signed and checked. The job then stopped before the attestation and the draft, so nothing was released. Found and fixed:
    - `build-release.ps1` finished, but left behind the exit code 1 that `signtool verify` gives for a self-signed certificate, and GitHub's shell used it as the step's result. The script now ends with `exit 0`; a real failure still gives 1.
    - The step that removes the key failed, because `-DeleteKey` does not work on piped input. The key went with the runner, which GitHub deletes after each job.
    - The Inno Setup version check failed 22 times in 40 here, because `ISCC` prints to two streams in no fixed order. It now reads only the one with the name, which was right 200 times in 200.
    - The import, package and remove steps now pass five times out of five here, run from the workflow file the way GitHub runs them, with a throwaway certificate.
- [x] 8.4 Download the three files from the draft and check them; verify the checksums, all signatures and `gh attestation verify` for both downloads, and that a copy with one byte changed fails each check
  - Checked on 19 December 2026. Both checksums match, and both attestations verify for this repository, the tag `v0.1.0`, commit `b69539d` and this workflow. The installer and `SwissTool.exe` are signed with `40DDAE01CB1DA6ED24016FA00D437F9190921FD4` and timestamped. The zip holds the five expected files. Copies with one byte changed fail the checksum and the attestation, and the changed `.exe` files give `HashMismatch`. The uninstaller's signature was checked on a local build in 4.3, not on this one.
- [x] 8.5 **(you)** Install from the downloaded installer, past SmartScreen; open the app from the Start menu, use a tool, close it, uninstall it, then run the zip version; verify no administrator prompt, no console window and no missing DLL error
  - You tried the published downloads on 19 December 2026 and reported that it all worked.
- [x] 8.6 **(you)** Publish the draft; verify the release page and downloads open in a browser that is not signed in, and GitHub shows the licence as MIT
  - Published on 19 December 2026 at 22:53 UTC, marked as a pre-release and before 8.5 was done: https://github.com/tosinshada/swiss-tool/releases/tag/v0.1.0. The page and all three downloads open without signing in, the files are the ones checked in 8.4, and GitHub shows the licence as MIT.
