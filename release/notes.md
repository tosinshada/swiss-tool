Swiss Tool is a set of everyday developer tools for Windows that work entirely offline: Base64, JWT, certificates, keys, hashes, passwords, QR codes, JSON, YAML, CSV, XML and SQL, timestamps, regular expressions and more.

## New tools

- **String escape** turns text into an escaped string and back, for JSON, C#, JavaScript, SQL, CSV and regex.
- **JSON formatter** has a Tree view: browse, search, and copy the path to a value.
- **JWT** can create and sign tokens, and reads tokens with no signature or with quotes around them. Your key stays in memory and is never saved.
- **SQL formatter** formats and minifies queries, and expands `sp_executesql` calls.
- **CSV ↔ JSON** converts both ways and shows the rows as a table.
- **XML formatter** formats, minifies and checks XML, and formats what it can when the XML is broken.

## Which download

- **`SwissTool-{version}-windows-x64-setup.exe`** installs Swiss Tool, with a Start menu entry. Choose **all users** to put it in Program Files, which needs an administrator's approval, or **me only**, which doesn't.
- **`SwissTool-{version}-windows-x64.zip`** runs without installing. Unzip it anywhere and open `SwissTool.exe`.

Both need 64-bit Windows 11 on an x64 PC, and both keep your settings in the same place.

If you installed 0.1.0, uninstall it first if you want Swiss Tool in Program Files: an update keeps the installation as it was.

## The first time you open it

Windows may show "Windows protected your PC". Select **More info**, then **Run anyway**. It appears because Swiss Tool is signed with a certificate made for this project, not one bought from a company that Windows trusts. On a PC with Smart App Control turned on, Windows may not let it run at all.

## Checking your download

Each check is optional. Run the commands in PowerShell, in the folder you downloaded to. For the zip, use its file name instead.

**It is the file published here.** The hash must match the file's line in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\SwissTool-{version}-windows-x64-setup.exe -Algorithm SHA256
```

**It was built from this repository by GitHub.** This needs the [GitHub CLI](https://cli.github.com):

```powershell
gh attestation verify .\SwissTool-{version}-windows-x64-setup.exe --repo tosinshada/swiss-tool
```

**It has not changed since it was signed.** The thumbprint must match the one below. For the zip, check `SwissTool.exe` inside it. The status is `UnknownError`, because Windows does not trust the certificate; `HashMismatch` means the file was changed, so delete it:

```powershell
Get-AuthenticodeSignature .\SwissTool-{version}-windows-x64-setup.exe | Format-List Status, SignerCertificate
```

The signing certificate is `CN=Swiss Tool`:

- Thumbprint (SHA-1): `{thumbprint}`
- SHA-256 fingerprint: `{sha256}`

You do not need to add it to Windows' trusted certificates, and doing so is not recommended.

## Removing it

If you installed it, uninstall it from **Settings > Apps > Installed apps**. If you unzipped it, delete its folder. Your settings are in `%APPDATA%\SwissTool`; the uninstaller asks whether to remove them, for the account it runs as.
