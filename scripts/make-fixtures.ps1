# Makes the test-only keys, certificates, .pfx files and tokens in crates/swiss-core/tests/fixtures.
#
# Every key made here is a TEST KEY: it is committed to the repository and must never be used
# for anything real. Running the script again replaces every fixture with new keys; the tests
# read expected values (fingerprints, kids) from the files, so they keep passing.
#
# Needs OpenSSL 3 with the legacy provider (Git for Windows ships one). Set $env:OPENSSL to use a
# particular openssl.exe.

[CmdletBinding()]
param(
    [string]$OutDir = (Join-Path $PSScriptRoot '..\crates\swiss-core\tests\fixtures')
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$openssl = $env:OPENSSL
if (-not $openssl) {
    $cmd = Get-Command openssl -ErrorAction SilentlyContinue
    $openssl = if ($cmd) { $cmd.Source } else { 'C:\Program Files\Git\mingw64\bin\openssl.exe' }
}
if (-not (Test-Path $openssl)) { throw "openssl not found; set `$env:OPENSSL" }

function Invoke-OpenSsl {
    $out = & $openssl @args 2>&1
    if ($LASTEXITCODE -ne 0) { throw "openssl $($args -join ' ') failed:`n$out" }
    $out
}

function ConvertTo-Base64Url([byte[]]$bytes) {
    [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
}

function ConvertFrom-Hex([string]$hex) {
    $hex = $hex.Trim()
    if ($hex.Length % 2) { $hex = '0' + $hex }
    [byte[]]$bytes = for ($i = 0; $i -lt $hex.Length; $i += 2) { [Convert]::ToByte($hex.Substring($i, 2), 16) }
    $bytes
}

function Get-Utf8([string]$text) { [Text.Encoding]::UTF8.GetBytes($text) }

# Fresh output folders.
$OutDir = [IO.Path]::GetFullPath($OutDir)
if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
$keys = New-Item -ItemType Directory -Force (Join-Path $OutDir 'keys')
$certs = New-Item -ItemType Directory -Force (Join-Path $OutDir 'certs')
$tokens = New-Item -ItemType Directory -Force (Join-Path $OutDir 'tokens')
$work = New-Item -ItemType Directory -Force (Join-Path ([IO.Path]::GetTempPath()) "swiss-fixtures-$PID")

try {
    # ---- Keys -----------------------------------------------------------------------------
    $k = @{}
    function New-TestKey([string]$name, [string[]]$genArgs) {
        $key = Join-Path $keys "$name-test.key.pem"
        $pub = Join-Path $keys "$name-test.pub.pem"
        Invoke-OpenSsl genpkey @genArgs -out $key | Out-Null
        Invoke-OpenSsl pkey -in $key -pubout -out $pub | Out-Null
        $der = Join-Path $work "$name.pub.der"
        Invoke-OpenSsl pkey -in $key -pubout -outform DER -out $der | Out-Null
        $script:k[$name] = @{ Key = $key; Pub = $pub; PubDer = [IO.File]::ReadAllBytes($der) }
    }
    New-TestKey 'rsa-2048' @('-algorithm', 'RSA', '-pkeyopt', 'rsa_keygen_bits:2048')
    New-TestKey 'ec-p256' @('-algorithm', 'EC', '-pkeyopt', 'ec_paramgen_curve:P-256')
    New-TestKey 'ec-p384' @('-algorithm', 'EC', '-pkeyopt', 'ec_paramgen_curve:P-384')
    New-TestKey 'ed25519' @('-algorithm', 'ED25519')
    Invoke-OpenSsl rsa -pubin -in $k['rsa-2048'].Pub -RSAPublicKey_out -out (Join-Path $keys 'rsa-2048-test.pkcs1.pub.pem') | Out-Null

    # Public JWKs. The kids are fixed so tokens can name them.
    $modulus = (Invoke-OpenSsl rsa -pubin -in $k['rsa-2048'].Pub -modulus -noout) -replace '^Modulus=', ''
    $rsaJwk = [ordered]@{ kty = 'RSA'; kid = '2026-11-signing'; n = ConvertTo-Base64Url (ConvertFrom-Hex $modulus); e = 'AQAB' }
    function Get-EcJwk([string]$name, [string]$crv, [int]$size, [string]$kid) {
        $der = $k[$name].PubDer
        $point = $der[($der.Length - 2 * $size)..($der.Length - 1)]
        [ordered]@{
            kty = 'EC'; kid = $kid; crv = $crv
            x = ConvertTo-Base64Url $point[0..($size - 1)]
            y = ConvertTo-Base64Url $point[$size..(2 * $size - 1)]
        }
    }
    $p256Jwk = Get-EcJwk 'ec-p256' 'P-256' 32 'p256-test'
    $p384Jwk = Get-EcJwk 'ec-p384' 'P-384' 48 'p384-test'
    $edDer = $k['ed25519'].PubDer
    $edJwk = [ordered]@{ kty = 'OKP'; kid = 'ed25519-test'; crv = 'Ed25519'; x = ConvertTo-Base64Url $edDer[($edDer.Length - 32)..($edDer.Length - 1)] }
    $jwks = @{ 'rsa-2048' = $rsaJwk; 'ec-p256' = $p256Jwk; 'ec-p384' = $p384Jwk; 'ed25519' = $edJwk }
    foreach ($name in $jwks.Keys) {
        $jwks[$name] | ConvertTo-Json -Compress | Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $keys "$name-test.jwk.json")
    }
    @{ keys = @($rsaJwk, $p256Jwk, $p384Jwk, $edJwk) } | ConvertTo-Json -Depth 4 |
        Set-Content -Encoding utf8NoBOM (Join-Path $keys 'jwks-test.json')

    # ---- Certificates ---------------------------------------------------------------------
    $rootKey = Join-Path $work 'root.key'
    $issuingKey = Join-Path $work 'issuing.key'
    Invoke-OpenSsl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out $rootKey | Out-Null
    Invoke-OpenSsl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out $issuingKey | Out-Null

    $caExt = Join-Path $work 'ca.cnf'
    @'
[ca]
basicConstraints = critical, CA:TRUE
keyUsage = critical, keyCertSign, cRLSign
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid:always
'@ | Set-Content -Encoding ascii $caExt
    $leafExt = Join-Path $work 'leaf.cnf'
    @'
[leaf]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature, keyEncipherment
extendedKeyUsage = serverAuth
subjectAltName = DNS:api.example.com, DNS:www.api.example.com, DNS:api-eu.example.com
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid:always
'@ | Set-Content -Encoding ascii $leafExt
    $oddExt = Join-Path $work 'odd.cnf'
    @'
[odd]
basicConstraints = critical, CA:FALSE
1.3.6.1.4.1.55555.1 = ASN1:UTF8String:swiss-tool-test
'@ | Set-Content -Encoding ascii $oddExt

    $root = Join-Path $certs 'root-test.cert.pem'
    $issuing = Join-Path $certs 'issuing-test.cert.pem'
    $leaf = Join-Path $certs 'leaf-test.cert.pem'
    Invoke-OpenSsl req -x509 -new -key $rootKey -subj '/C=GB/O=Example Ltd/CN=Example Root CA' `
        -not_before 20260101000000Z -not_after 20360101000000Z -sha256 `
        -config $caExt -extensions ca -out $root | Out-Null
    $issuingCsr = Join-Path $work 'issuing.csr'
    Invoke-OpenSsl req -new -key $issuingKey -subj '/C=GB/O=Example Ltd/CN=Example Issuing CA G2' -out $issuingCsr | Out-Null
    Invoke-OpenSsl x509 -req -in $issuingCsr -CA $root -CAkey $rootKey -set_serial 0x1001 `
        -not_before 20260101000000Z -not_after 20340101000000Z -sha256 `
        -extfile $caExt -extensions ca -out $issuing | Out-Null
    $leafCsr = Join-Path $work 'leaf.csr'
    Invoke-OpenSsl req -new -key $k['rsa-2048'].Key -subj '/C=GB/O=Example Ltd/CN=api.example.com' -out $leafCsr | Out-Null
    Invoke-OpenSsl x509 -req -in $leafCsr -CA $issuing -CAkey $issuingKey -set_serial 0x2ABA9E073F34C4764A8489C0149CE3AD `
        -not_before 20261030000000Z -not_after 20270128235959Z -sha256 `
        -extfile $leafExt -extensions leaf -out $leaf | Out-Null
    Invoke-OpenSsl x509 -in $leaf -outform DER -out (Join-Path $certs 'leaf-test.cert.der') | Out-Null

    # The chain out of order (end certificate, root, issuing CA), with text around the blocks.
    $chain = "Test chain made by scripts/make-fixtures.ps1`r`n" +
        (Get-Content -Raw $leaf) + (Get-Content -Raw $root) + "some text between blocks`n" + (Get-Content -Raw $issuing)
    Set-Content -NoNewline -Encoding ascii (Join-Path $certs 'chain-test.pem') $chain
    Set-Content -NoNewline -Encoding ascii (Join-Path $certs 'leaf-with-key-test.pem') ((Get-Content -Raw $leaf) + (Get-Content -Raw $k['rsa-2048'].Key))

    Invoke-OpenSsl req -x509 -new -key $k['ec-p256'].Key -subj '/CN=ec.example.test' -sha256 `
        -not_before 20260101000000Z -not_after 20360101000000Z -out (Join-Path $certs 'ec-p256-test.cert.pem') | Out-Null
    Invoke-OpenSsl req -x509 -new -key $k['ed25519'].Key -subj '/CN=odd.example.test' `
        -not_before 20260101000000Z -not_after 20360101000000Z `
        -config $oddExt -extensions odd -out (Join-Path $certs 'unknown-extension-test.cert.pem') | Out-Null

    # .pfx files: current defaults (AES-256, PBKDF2), legacy (3DES keys, RC2-40 certificates), empty password.
    $cas = Join-Path $work 'cas.pem'
    Set-Content -NoNewline -Encoding ascii $cas ((Get-Content -Raw $issuing) + (Get-Content -Raw $root))
    $pfxArgs = @('pkcs12', '-export', '-inkey', $k['rsa-2048'].Key, '-in', $leaf, '-certfile', $cas)
    Invoke-OpenSsl @pfxArgs -passout pass:test-password -out (Join-Path $certs 'current-test.pfx') | Out-Null
    Invoke-OpenSsl @pfxArgs -legacy -passout pass:test-password -out (Join-Path $certs 'legacy-test.pfx') | Out-Null
    Invoke-OpenSsl @pfxArgs -passout pass: -out (Join-Path $certs 'empty-password-test.pfx') | Out-Null

    # Fingerprints as OpenSSL prints them, for the tests to compare against.
    $lines = foreach ($file in Get-ChildItem $certs -Filter '*.cert.pem' | Sort-Object Name) {
        foreach ($alg in 'sha256', 'sha1') {
            $fp = (Invoke-OpenSsl x509 -in $file.FullName -noout -fingerprint "-$alg") -replace '^.*Fingerprint=', ''
            "$($file.Name) $alg $fp"
        }
    }
    Set-Content -Encoding ascii (Join-Path $certs 'fingerprints-test.txt') $lines

    # ---- Tokens ---------------------------------------------------------------------------
    $secret = 'swiss-tool-test-secret-not-for-real-use'
    Set-Content -NoNewline -Encoding ascii (Join-Path $tokens 'hs-secret-test.txt') $secret
    $secretHex = ([BitConverter]::ToString((Get-Utf8 $secret))).Replace('-', '')

    # Turns an ECDSA DER signature into the fixed-length r||s that JWS uses.
    function ConvertFrom-EcdsaDer([byte[]]$der, [int]$size) {
        $i = 2
        if ($der[1] -band 0x80) { $i += $der[1] -band 0x7f }
        $out = [byte[]]::new(2 * $size)
        for ($part = 0; $part -lt 2; $part++) {
            $len = $der[$i + 1]; $start = $i + 2
            [byte[]]$int = $der[$start..($start + $len - 1)]
            while ($int.Length -gt $size) { $int = $int[1..($int.Length - 1)] }
            [Array]::Copy($int, 0, $out, $part * $size + ($size - $int.Length), $int.Length)
            $i = $start + $len
        }
        $out
    }

    function New-Token([string]$file, [System.Collections.IDictionary]$header, [System.Collections.IDictionary]$payload, [scriptblock]$sign) {
        $signingInput = (ConvertTo-Base64Url (Get-Utf8 ($header | ConvertTo-Json -Compress))) + '.' +
            (ConvertTo-Base64Url (Get-Utf8 ($payload | ConvertTo-Json -Compress)))
        $in = Join-Path $work 'signing-input'
        $sig = Join-Path $work 'signature'
        [IO.File]::WriteAllBytes($in, (Get-Utf8 $signingInput))
        & $sign $in $sig
        $token = $signingInput + '.' + (ConvertTo-Base64Url ([IO.File]::ReadAllBytes($sig)))
        Set-Content -NoNewline -Encoding ascii (Join-Path $tokens $file) $token
    }

    $claims = [ordered]@{ iss = 'https://auth.example.test/'; sub = 'test-user'; iat = 1797496200; exp = 1797499800 }
    foreach ($bits in 256, 384, 512) {
        New-Token "hs$bits-test.jwt" ([ordered]@{ alg = "HS$bits"; typ = 'JWT' }) $claims {
            param($in, $sig) Invoke-OpenSsl dgst "-sha$bits" -mac HMAC -macopt "hexkey:$secretHex" -binary -out $sig $in | Out-Null
        }
        New-Token "rs$bits-test.jwt" ([ordered]@{ alg = "RS$bits"; typ = 'JWT'; kid = '2026-11-signing' }) $claims {
            param($in, $sig) Invoke-OpenSsl dgst "-sha$bits" -sign $k['rsa-2048'].Key -binary -out $sig $in | Out-Null
        }
        New-Token "ps$bits-test.jwt" ([ordered]@{ alg = "PS$bits"; typ = 'JWT'; kid = '2026-11-signing' }) $claims {
            param($in, $sig) Invoke-OpenSsl dgst "-sha$bits" -sign $k['rsa-2048'].Key -sigopt rsa_padding_mode:pss `
                -sigopt rsa_pss_saltlen:digest -binary -out $sig $in | Out-Null
        }
    }
    foreach ($ec in @(@{ Bits = 256; Name = 'ec-p256'; Kid = 'p256-test'; Size = 32 }, @{ Bits = 384; Name = 'ec-p384'; Kid = 'p384-test'; Size = 48 })) {
        New-Token "es$($ec.Bits)-test.jwt" ([ordered]@{ alg = "ES$($ec.Bits)"; typ = 'JWT'; kid = $ec.Kid }) $claims {
            param($in, $sig)
            Invoke-OpenSsl dgst "-sha$($ec.Bits)" -sign $k[$ec.Name].Key -binary -out "$sig.der" $in | Out-Null
            [IO.File]::WriteAllBytes($sig, (ConvertFrom-EcdsaDer ([IO.File]::ReadAllBytes("$sig.der")) $ec.Size))
        }
    }
    New-Token 'eddsa-test.jwt' ([ordered]@{ alg = 'EdDSA'; typ = 'JWT'; kid = 'ed25519-test' }) $claims {
        param($in, $sig) Invoke-OpenSsl pkeyutl -sign -rawin -inkey $k['ed25519'].Key -in $in -out $sig | Out-Null
    }

    # The canvas example's claims, signed for real with the test RSA key.
    $canvas = [ordered]@{
        iss = 'https://auth.example.com/'; sub = 'user_8f3a2c91'; aud = 'orders-api'
        iat = 1797496200; nbf = 1797496200; exp = 1797499800
        jti = 'b7e1c2d4-5a3f-4e8b-9c6d-1f2a3b4c5d6e'; scope = 'orders:read orders:write'; email = 'ada@example.com'
    }
    New-Token 'canvas-rs256-test.jwt' ([ordered]@{ alg = 'RS256'; typ = 'JWT'; kid = '2026-11-signing' }) $canvas {
        param($in, $sig) Invoke-OpenSsl dgst -sha256 -sign $k['rsa-2048'].Key -binary -out $sig $in | Out-Null
    }

    @'
# Test fixtures

Made by `scripts/make-fixtures.ps1`. Every key, certificate, `.pfx` file and token here is a
**test fixture**, committed on purpose. Never use any of them for anything real.

- `.pfx` passwords: `test-password` (`current-test.pfx`, `legacy-test.pfx`) and empty (`empty-password-test.pfx`).
- HMAC secret for the `hs*` tokens: `tokens/hs-secret-test.txt`.
- `certs/fingerprints-test.txt` holds OpenSSL's own SHA-256 and SHA-1 fingerprints.
'@ | Set-Content -Encoding utf8NoBOM (Join-Path $OutDir 'README.md')

    Write-Host "Fixtures written to $OutDir"
}
finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
