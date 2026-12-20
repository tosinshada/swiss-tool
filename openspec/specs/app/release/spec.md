# app/release Specification

## Purpose

How Swiss Tool is delivered to people: a signed installer and a signed portable package, published on GitHub, with their icon, version details, licence, notices and checksums, what they need to run, and what they leave on the PC.

## Requirements

### Requirement: Portable package
Each release SHALL include one zip file named `SwissTool-<version>-windows-x64.zip`, for running the app without installing it. It SHALL contain a single folder `SwissTool-<version>` holding `SwissTool.exe`, `README.txt`, `LICENSE.txt`, `THIRD-PARTY-NOTICES.txt` and `SwissTool-signing.cer`, and nothing else. The app SHALL run from that folder, wherever it is unzipped, with no installer, no administrator rights and no other software to install first, including no Visual C++ runtime.

#### Scenario: No runtime to install
- **WHEN** the DLLs that `SwissTool.exe` loads are listed
- **THEN** every one is a system DLL that ships with Windows 11, and none is a Visual C++ runtime DLL

#### Scenario: Run from a download
- **WHEN** the zip is marked as downloaded from the internet, unzipped into the Downloads folder, and `SwissTool.exe` is opened
- **THEN** after the SmartScreen prompt described under "Signed executable", the app opens on Home with no error about a missing DLL or runtime, and without asking for administrator rights

#### Scenario: Package contents
- **WHEN** the zip is listed
- **THEN** it holds exactly `SwissTool-0.1.0/SwissTool.exe`, `SwissTool-0.1.0/README.txt`, `SwissTool-0.1.0/LICENSE.txt`, `SwissTool-0.1.0/THIRD-PARTY-NOTICES.txt` and `SwissTool-0.1.0/SwissTool-signing.cer`

### Requirement: Supported systems
The release SHALL run on 64-bit x64 Windows 11. Builds for other systems and architectures, including Windows on Arm, macOS and Linux, SHALL NOT be offered in this version. On an earlier version of Windows, or on a processor that is not x64, the installer SHALL say that the system is not supported and SHALL install nothing.

#### Scenario: Windows 11
- **WHEN** the app from the zip or the installer is opened on 64-bit Windows 11
- **THEN** every tool works as it does in the development build

#### Scenario: Unsupported Windows
- **WHEN** the installer is run on Windows 10
- **THEN** it explains that this version of Windows is not supported, and installs nothing

### Requirement: Nothing written beside the app
The app SHALL write nothing into the folder it runs from, whether it was unzipped or installed. Its settings SHALL stay in the per-user settings folder (`%APPDATA%\SwissTool`), which the portable and the installed app share. It SHALL run from a read-only folder. For the portable app, deleting its folder and `%APPDATA%\SwissTool` SHALL remove everything the app has put on the PC. For the installed app, uninstalling it and choosing to remove the settings SHALL do the same for the account the uninstaller runs as; other accounts' settings SHALL stay until deleted. The README SHALL explain both.

#### Scenario: Read-only folder
- **WHEN** the app's folder is made read-only and the app is opened, a favourite is added and the app is closed
- **THEN** the app works normally, the folder is unchanged, and the favourite is saved in `%APPDATA%\SwissTool`

#### Scenario: Move from the zip to the installer
- **WHEN** a user who has favourites saved from the portable app installs Swiss Tool and opens it
- **THEN** the same favourites are there

### Requirement: App icon
The app SHALL have its own icon, the Swiss Tool logo, in place of Windows' default. The icon SHALL show on `SwissTool.exe` in File Explorer at every view size, in the window's title bar, on the taskbar, in `Alt+Tab` and in Task Manager, and SHALL stay recognisable at 16 by 16 pixels. The icon SHALL be the same in the light and dark themes.

#### Scenario: Explorer and taskbar
- **WHEN** the user views the app's folder in File Explorer with large icons and then opens the app
- **THEN** `SwissTool.exe` shows the Swiss Tool logo, and the same logo shows in the title bar, on the taskbar and in `Alt+Tab`

#### Scenario: Small icon
- **WHEN** File Explorer shows `SwissTool.exe` in Details view, at 16 by 16 pixels
- **THEN** the logo's blue tile and white mark are still distinguishable

### Requirement: Version details
The release version SHALL be 0.1.0. It SHALL be the same in the zip's name, on the Settings page (`Swiss Tool 0.1.0`) and in `SwissTool.exe`'s file properties, which SHALL also show the product name "Swiss Tool", the description "Offline desktop tools for developers" and a copyright line.

#### Scenario: File properties
- **WHEN** the user opens the Properties of `SwissTool.exe` and selects the Details tab
- **THEN** it shows the product name Swiss Tool, product and file version 0.1.0, and the description "Offline desktop tools for developers"

### Requirement: Signed executable
`SwissTool.exe`, the installer and the uninstaller SHALL each carry an Authenticode signature, using SHA-256 and timestamped, from the same self-signed code-signing certificate, whose subject is `CN=Swiss Tool`. The certificate's public part SHALL be shipped in the zip and the installed folder as `SwissTool-signing.cer`, and its SHA-256 thumbprint SHALL be stated in the README and the release notes. The certificate's private key SHALL NOT be in the repository, a download, a log or any build output. Where the release build needs it, the key SHALL be held as an encrypted secret that only a run for a version tag, approved by the maintainer, can read. The README SHALL explain that the signature shows the file is unchanged since it was signed, that Windows does not trust a self-signed certificate, so SmartScreen warns the first time the installer or the app is opened, and how to check the signature and the checksum.

#### Scenario: Signature present
- **WHEN** the signature of `SwissTool.exe`, the installer or the installed uninstaller is read, in its Properties or with PowerShell's `Get-AuthenticodeSignature`
- **THEN** the signer is `CN=Swiss Tool`, the digest is SHA-256, the signature is timestamped, and the signer's thumbprint matches the one in the README and in `SwissTool-signing.cer`

#### Scenario: Changed file
- **WHEN** one byte of `SwissTool.exe` is changed and its signature is read again
- **THEN** Windows reports that the signature is not valid for the file

#### Scenario: Key not available without approval
- **WHEN** a workflow runs for a branch or a pull request, or a run for a version tag has not been approved
- **THEN** it cannot read the private key or its password

### Requirement: Checksums
Each release SHALL be published with a `SHA256SUMS.txt` beside the installer and the zip that holds the SHA-256 hash of each, one line per file, in the format `<hash>  <file name>`.

#### Scenario: Check the download
- **WHEN** the user runs `Get-FileHash` on the downloaded installer or zip
- **THEN** the hash matches the line for that file in `SHA256SUMS.txt`

### Requirement: Third-party notices
`THIRD-PARTY-NOTICES.txt` SHALL list every third-party library built into `SwissTool.exe`, with its version, its licence and that licence's full text, where the licence requires the text to be included. It SHALL be produced from the same dependency versions as the build.

#### Scenario: Every library listed
- **WHEN** the dependency list of the release build is compared with `THIRD-PARTY-NOTICES.txt`
- **THEN** every third-party library in the build, including Rune and the cryptography libraries, appears with its licence

### Requirement: Release build is complete and checked
A release SHALL be built on GitHub from the committed revision that its version tag names, started by pushing that tag. The build SHALL stop without creating a release if the tag does not match the app's version, if any test or lint fails, if the app needs a DLL that does not ship with Windows, if signing fails or if a signature does not check out. The same checks and packaging SHALL be available as one local command, for trying a build before tagging it. That command SHALL stop without producing a zip or an installer on the same failures, or if the working tree has uncommitted changes, unless the user asks for a trial build. The release build of the app SHALL open without a console window.

#### Scenario: Failing test
- **WHEN** a test fails during the release build
- **THEN** the build stops, says which step failed, and creates no release

#### Scenario: Tag does not match the version
- **WHEN** the tag `v0.2.0` is pushed while the app's version is 0.1.0
- **THEN** the build stops before building anything, names both versions, and creates no release

#### Scenario: Local failure
- **WHEN** a test fails during the local command
- **THEN** it stops, says which step failed, and leaves no zip or installer

#### Scenario: No console window
- **WHEN** `SwissTool.exe` from the zip is opened from File Explorer, or the installed app is opened from the Start menu
- **THEN** only the app's window opens, with no console window behind it

### Requirement: Installer
Each release SHALL include an installer named `SwissTool-<version>-windows-x64-setup.exe`. It SHALL ask whether to install Swiss Tool for all users or for the current Windows user only, with all users as the default. For all users, it SHALL ask Windows for administrator rights and SHALL install in Program Files by default. For the current user only, it SHALL NOT ask for administrator rights and SHALL install in that user's own programs folder by default. When that folder is changed to one the user cannot write to, it SHALL explain why and how to install there, and SHALL install nothing in it. A silent install SHALL accept the choice on its command line. It SHALL need no other software and no network connection. It SHALL install the same files as the portable zip. It SHALL add a Start menu entry named "Swiss Tool", SHALL offer a desktop shortcut that is off by default, and SHALL offer to open the app when it finishes. It SHALL list Swiss Tool in Windows' Installed apps with its icon, its version and the publisher "Tosin Shada". It SHALL NOT add services, scheduled tasks, file associations or anything that starts with Windows.

#### Scenario: Install for all users
- **WHEN** the user runs the installer, chooses to install for all users, approves the administrator prompt and accepts the defaults
- **THEN** Swiss Tool is installed in `C:\Program Files\Swiss Tool`, every user's Start menu has a "Swiss Tool" entry that opens the app on Home, and no desktop shortcut is added

#### Scenario: Install for the current user only
- **WHEN** a user without administrator rights runs the installer, chooses to install for themselves only and accepts the defaults
- **THEN** Swiss Tool is installed in `%LOCALAPPDATA%\Programs\Swiss Tool` with no administrator prompt, the Start menu has a "Swiss Tool" entry that opens the app on Home, and no desktop shortcut is added

#### Scenario: Protected folder without administrator rights
- **WHEN** the user chooses to install for themselves only and changes the folder to `C:\Program Files\Swiss Tool`
- **THEN** the installer explains that the folder needs administrator rights and that installing for all users allows it, and stays on the folder page

#### Scenario: Desktop shortcut chosen
- **WHEN** the user turns on the desktop shortcut option during installation
- **THEN** a "Swiss Tool" shortcut on the desktop opens the app

#### Scenario: Installed apps
- **WHEN** the user opens Settings > Apps > Installed apps after installing version 0.1.0
- **THEN** Swiss Tool is listed with its icon, version 0.1.0 and publisher Tosin Shada

### Requirement: Upgrade in place
Running the installer of another version while Swiss Tool is installed SHALL replace the installed version in the same folder, for the same users, without asking again who to install for, leaving one entry in Installed apps and one Start menu entry. The user's settings SHALL be kept. When the app is open, the installer SHALL say so and offer to close it before replacing any file, and SHALL NOT close it without the user's agreement.

#### Scenario: Install a newer version
- **WHEN** version 0.1.0 is installed with a favourite saved and the user runs the installer for a newer version
- **THEN** only the newer version is installed and listed, and the favourite is still there when the app opens

#### Scenario: App is open
- **WHEN** Swiss Tool is open and the user runs a newer installer
- **THEN** the installer names Swiss Tool as open and asks whether to close it, and the app stays open until the user agrees

### Requirement: Uninstall
Swiss Tool SHALL be removable from Windows' Installed apps. Removing it SHALL need administrator rights only when it was installed with them. Uninstalling SHALL remove every file, shortcut and registry entry that the installer added. It SHALL ask whether to remove the settings in `%APPDATA%\SwissTool` of the account it runs as, naming that account, with keeping them as the default. It SHALL NOT remove other accounts' settings. A silent uninstall SHALL keep them without asking. When the app is open, the uninstaller SHALL ask the user to close it first and SHALL NOT leave the app partly removed.

#### Scenario: Keep settings
- **WHEN** the user uninstalls Swiss Tool and accepts the default answer about settings
- **THEN** the app's folder, shortcuts and Installed apps entry are gone, and `%APPDATA%\SwissTool` is unchanged

#### Scenario: Remove settings
- **WHEN** the user uninstalls Swiss Tool and chooses to remove the settings
- **THEN** `%APPDATA%\SwissTool` is removed as well

#### Scenario: App is open
- **WHEN** Swiss Tool is open and the user starts to uninstall it
- **THEN** the uninstaller asks the user to close the app, and removes nothing until it is closed or the user cancels

### Requirement: Published on GitHub
Each release SHALL be published as a GitHub release on the project's repository, named "Swiss Tool <version>" and attached to the tag `v<version>`. It SHALL hold exactly three files: the installer, the portable zip and `SHA256SUMS.txt`. Its notes SHALL say which download to choose, why SmartScreen warns and how to continue, and how to check a download. The release SHALL be created as a draft, and SHALL become public only when the maintainer publishes it.

#### Scenario: Draft created
- **WHEN** the release build for tag `v0.1.0` succeeds
- **THEN** a draft release "Swiss Tool 0.1.0" holds `SwissTool-0.1.0-windows-x64-setup.exe`, `SwissTool-0.1.0-windows-x64.zip` and `SHA256SUMS.txt`, and people without write access to the repository cannot see it

#### Scenario: Release already exists
- **WHEN** a release build runs for a tag that already has a release, draft or published
- **THEN** the build fails, says so, and leaves the existing release unchanged

### Requirement: Build attestation
The installer and the portable zip of each release SHALL each have a GitHub build attestation that ties the file to the project's repository, the commit and the workflow that built it. The release notes SHALL show how to check it.

#### Scenario: Genuine download
- **WHEN** the user runs `gh attestation verify` on a downloaded installer or zip against the project's repository
- **THEN** the check passes and names the repository and the release workflow

#### Scenario: Changed download
- **WHEN** one byte of a downloaded file is changed and the check is run again
- **THEN** the check fails

### Requirement: Open source licence
Swiss Tool SHALL be released under the MIT licence, with the copyright line "Copyright (c) 2026 Tosin Shada". The licence text SHALL be in the repository as `LICENSE` and SHALL be included as `LICENSE.txt` in the portable zip and in the installed folder.

#### Scenario: Licence in the repository
- **WHEN** someone opens the repository on GitHub
- **THEN** GitHub shows its licence as MIT

#### Scenario: Licence in a download
- **WHEN** the portable zip is unzipped or the app is installed
- **THEN** the folder holds `LICENSE.txt` with the same text as `LICENSE` in the repository
