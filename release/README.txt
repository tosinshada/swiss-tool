Swiss Tool {version}
====================

Swiss Tool is a set of everyday developer tools for Windows: Base64, JWT,
certificates, keys, hashes, passwords, QR codes, string escapes, JSON, YAML,
CSV, XML and SQL, text compare, timestamps, number bases, UUIDs,
regular expressions and more.

It works entirely offline. Nothing you paste, open or create leaves this PC.


Two ways to run it
------------------

Swiss Tool comes as an installer and as a zip. Both hold the same app, need
no other software, and share the same settings.

Installed, with SwissTool-{version}-windows-x64-setup.exe:

1. Open the installer and choose who to install Swiss Tool for:
   - All users: everyone who uses this PC. It goes in Program Files, and
     Windows asks for an administrator's approval.
   - Me only: just you. It goes in your own programs folder, and needs no
     administrator rights.
2. Follow the rest of the steps, then open Swiss Tool from the Start menu.

To update, run the installer of the newer version. It keeps your settings and
your earlier choice of who to install for. To change that choice, uninstall
Swiss Tool first, then install it again.

To install without any questions, add /VERYSILENT and either /ALLUSERS or
/CURRENTUSER to the installer's command.

Without installing, with SwissTool-{version}-windows-x64.zip (this needs no
administrator rights):

1. Unzip the whole folder anywhere you like, such as your Downloads folder
   or a USB stick.
2. Open SwissTool.exe.

Either way, the app's folder holds:

  SwissTool.exe             the app
  README.txt                this file
  LICENSE.txt               Swiss Tool's own licence (MIT)
  THIRD-PARTY-NOTICES.txt   the open-source libraries it uses, and their licences
  SwissTool-signing.cer     the public certificate the app is signed with

The installed folder also holds the uninstaller (the files starting with
"unins").


The first time you open it
--------------------------

Windows may show a blue "Windows protected your PC" box (Microsoft Defender
SmartScreen) for the installer or the app. To continue, select "More info",
then "Run anyway". On a PC with Smart App Control turned on, Windows may not
let it run at all.

Why it appears: Swiss Tool is signed, but with a certificate made for this
project (self-signed), not one bought from a company that Windows trusts.
The signature still proves the file has not changed since it was signed;
it just doesn't prove who signed it. That is what the checks below are for.

You do not need to add the certificate to Windows' trusted certificates,
and doing so is not recommended.


Checking the download
---------------------

The commands here are for PowerShell, in the folder you downloaded to. They
name the installer; for the zip, use SwissTool-{version}-windows-x64.zip.

The downloads are published with a file named SHA256SUMS.txt. Run:

  Get-FileHash .\SwissTool-{version}-windows-x64-setup.exe -Algorithm SHA256

The hash it prints must match the line for that file in SHA256SUMS.txt. If
it doesn't, the download is damaged or has been changed: delete it and do
not run it.

To check that GitHub built the file from Swiss Tool's public source code,
install the GitHub CLI (https://cli.github.com) and run:

  gh attestation verify .\SwissTool-{version}-windows-x64-setup.exe --repo tosinshada/swiss-tool


Checking the signature
----------------------

The certificate that signs the app, the installer and the uninstaller:

  Subject:                    CN=Swiss Tool
  Thumbprint (SHA-1):         {thumbprint}
  SHA-256 fingerprint:        {sha256}

In File Explorer: right-click the installer or SwissTool.exe, select
Properties, then the Digital Signatures tab. Select "Swiss Tool", then
Details, then View Certificate, then the Details tab. The Thumbprint shown
must match the SHA-1 thumbprint above. Windows also says the certificate is
not trusted: that is expected for a self-signed certificate.

In PowerShell, in the app's folder (or for the installer, use its name):

  $s = Get-AuthenticodeSignature .\SwissTool.exe
  $s.SignerCertificate.Thumbprint
  $s.Status

The thumbprint must match the SHA-1 thumbprint above. The status is
"UnknownError", because Windows does not trust the certificate. If it says
"HashMismatch", the file has been changed since it was signed: delete it.

To check the certificate in the folder is the same one:

  (Get-PfxCertificate .\SwissTool-signing.cer).GetCertHashString('SHA256')

must print the SHA-256 fingerprint above.


Where your settings are kept
----------------------------

The app writes nothing into its own folder, so it runs from a read-only
folder or a USB stick. Your favourites, recent tools, theme and other
settings are kept in:

  %APPDATA%\SwissTool

(paste that into File Explorer's address bar to open it). The installed app
and the unzipped one use the same settings.


Removing everything
-------------------

If you installed it:

1. Close Swiss Tool.
2. Open Settings > Apps > Installed apps, find Swiss Tool and uninstall it.
   If it was installed for all users, Windows asks for an administrator's
   approval.
3. When asked whether to remove the settings too, select Yes. The question
   names the account they belong to. If other people used Swiss Tool on this
   PC, or you approved with a different account, delete %APPDATA%\SwissTool
   in each of those accounts as well.

If you unzipped it:

1. Close Swiss Tool.
2. Delete the Swiss Tool folder you unzipped.
3. Delete %APPDATA%\SwissTool.

Either way, that removes everything Swiss Tool has put on this PC. It never
adds services, scheduled tasks or anything that starts with Windows.


Supported Windows versions
--------------------------

64-bit Windows 11 on x64 PCs. There is no build for Windows on Arm, macOS
or Linux in this version.


Known accessibility gaps
------------------------

Swiss Tool works with the keyboard alone and with Narrator, and its own
colours meet WCAG AA contrast. In this version it does not follow these
Windows settings:

- Contrast themes (Settings > Accessibility > Contrast themes): the app
  keeps its own light or dark colours.
- Text size (Settings > Accessibility > Text size): the app's text stays the
  same size. To make everything larger, use Settings > System > Display >
  Scale, which the app follows.


Licence
-------

Swiss Tool is open source, under the MIT licence in LICENSE.txt. The source
code is at https://github.com/tosinshada/swiss-tool.
