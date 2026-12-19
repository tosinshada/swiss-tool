#Requires -Version 7
# Creates Swiss Tool's self-signed code-signing certificate, once. No administrator rights are
# needed and nothing is added to the trusted roots.
#
#   pwsh scripts/new-signing-cert.ps1 -PfxPath <a file outside this repository>
#
# It asks for a password, then writes:
#   <PfxPath>                      the private key, protected by the password. Keep it and the
#                                  password in your password manager: GitHub's release build signs
#                                  with a copy, and GitHub never shows a secret again.
#   release/SwissTool-signing.cer  the certificate's public part, shipped in both downloads
#   release/signing.json           its thumbprint and subject, which build-release.ps1 reads
#
# Your own certificate store (Cert:\CurrentUser\My) gets a copy that cannot be exported, so
# build-release.ps1 can sign on this PC too.
#
# Refuses to run if a Swiss Tool signing certificate is already in the store, so a second run
# never makes a second identity by accident. With -Replace it makes a new one anyway, and leaves
# the old one in the store for you to delete.
#
# -Subject, -OutFolder and -Password are for trying the script without touching the real files.

param(
    [Parameter(Mandatory)]
    [string]$PfxPath,
    [switch]$Replace,
    [string]$Subject = 'CN=Swiss Tool',
    [string]$OutFolder,
    [securestring]$Password
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $OutFolder) { $OutFolder = Join-Path $root 'release' }

# The private key must never be able to reach a commit.
$pfx = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($PfxPath)
$inside = [System.IO.Path]::GetFullPath($pfx).StartsWith(
    [System.IO.Path]::GetFullPath($root).TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)
if ($inside) { throw "$pfx is inside the repository. Choose a path outside it." }
if (Test-Path -LiteralPath $pfx) { throw "$pfx already exists. Nothing was changed." }
if (-not (Test-Path -LiteralPath (Split-Path -Parent $pfx))) { throw "The folder for $pfx does not exist." }

$existing = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert | Where-Object { $_.Subject -eq $Subject }
if ($existing) {
    $list = ($existing | ForEach-Object { "$($_.Thumbprint) (expires $($_.NotAfter.ToString('d MMM yyyy')))" }) -join ', '
    if (-not $Replace) {
        throw "A '$Subject' signing certificate is already in Cert:\CurrentUser\My: $list. Nothing was changed. Use -Replace to make a new one."
    }
    Write-Warning "Replacing $list. It stays in Cert:\CurrentUser\My until you delete it."
}

if (-not $Password) {
    $Password = Read-Host -AsSecureString 'Password for the .pfx (at least 16 characters)'
    $again = Read-Host -AsSecureString 'The same password again'
    if ((ConvertFrom-SecureString $Password -AsPlainText) -cne (ConvertFrom-SecureString $again -AsPlainText)) {
        throw 'The passwords differ. Nothing was changed.'
    }
}
if ($Password.Length -lt 16) { throw 'Use a password of at least 16 characters. Nothing was changed.' }

$cert = New-SelfSignedCertificate `
    -Type CodeSigningCert `
    -Subject $Subject `
    -KeyAlgorithm RSA `
    -KeyLength 3072 `
    -HashAlgorithm SHA256 `
    -KeyExportPolicy Exportable `
    -NotAfter (Get-Date).AddYears(5) `
    -CertStoreLocation Cert:\CurrentUser\My
$stored = "Cert:\CurrentUser\My\$($cert.Thumbprint)"

try {
    Export-PfxCertificate -Cert $cert -FilePath $pfx -Password $Password -CryptoAlgorithmOption AES256_SHA256 | Out-Null
} finally {
    # The exportable copy never stays in the store, even if writing the .pfx failed.
    Remove-Item $stored -DeleteKey
}
# Without -Exportable, the key cannot be taken out of the store again.
Import-PfxCertificate -FilePath $pfx -Password $Password -CertStoreLocation Cert:\CurrentUser\My | Out-Null

New-Item -ItemType Directory -Force $OutFolder | Out-Null
Export-Certificate -Cert (Get-Item $stored) -FilePath (Join-Path $OutFolder 'SwissTool-signing.cer') -Type CERT | Out-Null
[ordered]@{
    subject    = $cert.Subject
    thumbprint = $cert.Thumbprint
} | ConvertTo-Json | Set-Content -Encoding utf8NoBOM (Join-Path $OutFolder 'signing.json')

Write-Host "Created $Subject, thumbprint $($cert.Thumbprint), valid until $($cert.NotAfter.ToString('d MMM yyyy'))."
Write-Host "Wrote SwissTool-signing.cer and signing.json in $OutFolder, and the private key in $pfx."
Write-Host @"

Next:
1. Keep $pfx and its password in your password manager.
2. Add both to the 'release' environment on GitHub. The second command asks for the password:

   [Convert]::ToBase64String([IO.File]::ReadAllBytes('$pfx')) | gh secret set SIGNING_PFX_BASE64 --env release
   gh secret set SIGNING_PFX_PASSWORD --env release

3. Delete $pfx from this PC once it is in your password manager.
4. Commit release/SwissTool-signing.cer and release/signing.json.
"@
