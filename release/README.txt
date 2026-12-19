Swiss Tool {version}
====================

Swiss Tool is a set of everyday developer tools for Windows: Base64, JWT,
certificates, keys, hashes, passwords, QR codes, JSON and YAML, timestamps,
number bases, UUIDs, regular expressions, text compare and more.

It works entirely offline. Nothing you paste, open or create leaves this PC.


Running it
----------

1. Unzip the whole folder anywhere you like, such as your Downloads folder
   or a USB stick.
2. Open SwissTool.exe.

There is nothing to install, no administrator rights are needed, and no
other software is required. The folder holds:

  SwissTool.exe             the app
  README.txt                this file
  THIRD-PARTY-NOTICES.txt   the open-source libraries it uses, and their licences
  SwissTool-signing.cer     the public certificate the app is signed with


The first time you open it
--------------------------

Windows may show a blue "Windows protected your PC" box (Microsoft Defender
SmartScreen). To open the app, select "More info", then "Run anyway".

Why it appears: SwissTool.exe is signed, but with a certificate made for this
project (self-signed), not one bought from a company that Windows trusts.
The signature still proves the file has not changed since it was signed;
it just doesn't prove who signed it. That is what the checks below are for.

You do not need to add the certificate to Windows' trusted certificates,
and doing so is not recommended.


Checking the download
---------------------

The zip is published with a file named SHA256SUMS.txt. In PowerShell, in
the folder you downloaded to, run:

  Get-FileHash .\SwissTool-{version}-windows-x64.zip -Algorithm SHA256

The hash it prints must match the line for SwissTool-{version}-windows-x64.zip
in SHA256SUMS.txt. If it doesn't, the download is damaged or has been
changed: delete it and do not run the app.


Checking the signature
----------------------

The certificate that signs this release:

  Subject:                    CN=Swiss Tool
  Thumbprint (SHA-1):         {thumbprint}
  SHA-256 fingerprint:        {sha256}

In File Explorer: right-click SwissTool.exe, select Properties, then the
Digital Signatures tab. Select "Swiss Tool", then Details, then View
Certificate, then the Details tab. The Thumbprint shown must match the
SHA-1 thumbprint above. Windows also says the certificate is not trusted:
that is expected for a self-signed certificate.

In PowerShell, in the app's folder:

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

(paste that into File Explorer's address bar to open it).


Removing everything
-------------------

1. Close Swiss Tool.
2. Delete the Swiss Tool folder you unzipped.
3. Delete %APPDATA%\SwissTool.

That removes everything the app has put on this PC. It adds no Start menu
entries, registry settings, services or scheduled tasks.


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
