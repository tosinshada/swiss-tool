# app/release Specification

## Purpose

How Swiss Tool is delivered to people: a signed installer and a signed portable package, published on GitHub, with their icon, version details, licence, notices and checksums, what they need to run, and what they leave on the PC.

## Requirements

### Requirement: Portable package
Each release SHALL be one zip file named `SwissTool-<version>-windows-x64.zip`. It SHALL contain a single folder `SwissTool-<version>` holding `SwissTool.exe`, `README.txt`, `THIRD-PARTY-NOTICES.txt` and `SwissTool-signing.cer`, and nothing else. The app SHALL run from that folder, wherever it is unzipped, with no installer, no administrator rights and no other software to install first, including no Visual C++ runtime.

#### Scenario: No runtime to install
- **WHEN** the DLLs that `SwissTool.exe` loads are listed
- **THEN** every one is a system DLL that ships with Windows 11, and none is a Visual C++ runtime DLL

#### Scenario: Run from a download
- **WHEN** the zip is marked as downloaded from the internet, unzipped into the Downloads folder, and `SwissTool.exe` is opened
- **THEN** after the SmartScreen prompt described under "Signed executable", the app opens on Home with no error about a missing DLL or runtime, and without asking for administrator rights

#### Scenario: Package contents
- **WHEN** the zip is listed
- **THEN** it holds exactly `SwissTool-0.1.0/SwissTool.exe`, `SwissTool-0.1.0/README.txt`, `SwissTool-0.1.0/THIRD-PARTY-NOTICES.txt` and `SwissTool-0.1.0/SwissTool-signing.cer`

### Requirement: Supported systems
The release SHALL run on 64-bit x64 Windows 11. Builds for other systems and architectures, including Windows on Arm, macOS and Linux, SHALL NOT be offered in this version.

#### Scenario: Windows 11
- **WHEN** the app from the zip is opened on 64-bit Windows 11
- **THEN** every tool works as it does in the development build

### Requirement: Nothing written beside the app
The app SHALL write nothing into the folder it runs from. Its settings SHALL stay in the per-user settings folder (`%APPDATA%\SwissTool`). It SHALL run from a read-only folder. Deleting the app's folder and `%APPDATA%\SwissTool` SHALL remove everything the app has put on the PC, and the README SHALL say so.

#### Scenario: Read-only folder
- **WHEN** the app's folder is made read-only and the app is opened, a favourite is added and the app is closed
- **THEN** the app works normally, the folder is unchanged, and the favourite is saved in `%APPDATA%\SwissTool`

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
`SwissTool.exe` SHALL carry an Authenticode signature, using SHA-256 and timestamped, from a self-signed code-signing certificate whose subject is `CN=Swiss Tool`. The certificate's public part SHALL be shipped in the zip as `SwissTool-signing.cer`, and its SHA-256 thumbprint SHALL be stated in the README. The certificate's private key SHALL NOT be in the repository, the zip or any build output. The README SHALL explain that the signature shows the file is unchanged since it was signed, that Windows does not trust a self-signed certificate, so SmartScreen warns the first time the app is opened, and how to check the signature and the checksum.

#### Scenario: Signature present
- **WHEN** the signature of `SwissTool.exe` is read, in its Properties or with PowerShell's `Get-AuthenticodeSignature`
- **THEN** the signer is `CN=Swiss Tool`, the digest is SHA-256, the signature is timestamped, and the signer's thumbprint matches the one in the README and in `SwissTool-signing.cer`

#### Scenario: Changed file
- **WHEN** one byte of `SwissTool.exe` is changed and its signature is read again
- **THEN** Windows reports that the signature is not valid for the file

### Requirement: Checksums
Each release SHALL be published with a `SHA256SUMS.txt` beside the zip that holds the SHA-256 hash of the zip, in the format `<hash>  <file name>`.

#### Scenario: Check the download
- **WHEN** the user runs `Get-FileHash` on the downloaded zip
- **THEN** the hash matches the line for that zip in `SHA256SUMS.txt`

### Requirement: Third-party notices
`THIRD-PARTY-NOTICES.txt` SHALL list every third-party library built into `SwissTool.exe`, with its version, its licence and that licence's full text, where the licence requires the text to be included. It SHALL be produced from the same dependency versions as the build.

#### Scenario: Every library listed
- **WHEN** the dependency list of the release build is compared with `THIRD-PARTY-NOTICES.txt`
- **THEN** every third-party library in the build, including Rune and the cryptography libraries, appears with its licence

### Requirement: Release build is complete and checked
A release SHALL be built from a clean checkout of a committed revision with one command. That command SHALL stop without producing a zip if any test or lint fails, if the working tree has uncommitted changes, if signing fails or if the signature does not check out. The release build SHALL open without a console window.

#### Scenario: Failing test
- **WHEN** a test fails during the release build
- **THEN** the build stops, says which step failed, and produces no zip

#### Scenario: No console window
- **WHEN** `SwissTool.exe` from the zip is opened from File Explorer
- **THEN** only the app's window opens, with no console window behind it
