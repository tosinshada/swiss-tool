# Creates Swiss Tool's self-signed code-signing certificate, once, in your own certificate store
# (Cert:\CurrentUser\My). No administrator rights are needed and nothing is added to the trusted
# roots. The private key is created non-exportable, so it cannot be copied out of the store or
# leak through the repository.
#
#   pwsh scripts/new-signing-cert.ps1
#
# Writes two public files for the repository:
#   release/SwissTool-signing.cer  the certificate's public part, shipped in the zip
#   release/signing.json           its thumbprint and subject, which build-release.ps1 reads
#
# Refuses to run if a Swiss Tool signing certificate is already in the store, so a second run
# never makes a second identity.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$subject = 'CN=Swiss Tool'
$release = Join-Path $root 'release'

$existing = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $subject }
if ($existing) {
    $list = ($existing | ForEach-Object { "$($_.Thumbprint) (expires $($_.NotAfter.ToString('d MMM yyyy')))" }) -join ', '
    Write-Error "A '$subject' signing certificate is already in Cert:\CurrentUser\My: $list. Nothing was changed."
}

$cert = New-SelfSignedCertificate `
    -Type CodeSigningCert `
    -Subject $subject `
    -KeyAlgorithm RSA `
    -KeyLength 3072 `
    -HashAlgorithm SHA256 `
    -KeyExportPolicy NonExportable `
    -NotAfter (Get-Date).AddYears(5) `
    -CertStoreLocation Cert:\CurrentUser\My

New-Item -ItemType Directory -Force $release | Out-Null
Export-Certificate -Cert $cert -FilePath (Join-Path $release 'SwissTool-signing.cer') -Type CERT | Out-Null

[ordered]@{
    subject    = $cert.Subject
    thumbprint = $cert.Thumbprint
} | ConvertTo-Json | Set-Content -Encoding utf8NoBOM (Join-Path $release 'signing.json')

Write-Host "Created $subject, thumbprint $($cert.Thumbprint), valid until $($cert.NotAfter.ToString('d MMM yyyy'))."
Write-Host 'Wrote release/SwissTool-signing.cer and release/signing.json. The private key stays in your store.'
