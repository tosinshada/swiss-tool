#Requires -Version 7
# Builds the Swiss Tool release from a clean, committed checkout:
#
#   pwsh scripts/build-release.ps1
#
# produces target/release/SwissTool-<version>-windows-x64.zip and SHA256SUMS.txt beside it.
# It stops at the first failure, says which step failed, and leaves no zip behind.
#
#   -NoTimestamp   sign without the timestamp server, for an offline trial run
#   -AllowDirty    build with uncommitted changes, for a trial run
#
# A trial run still builds, signs and checks the zip, but writes no SHA256SUMS.txt, so it can't
# be mistaken for a release.
#
# Needs: Rust, the Windows SDK (signtool), the Visual Studio C++ tools (dumpbin), cargo-about,
# and the signing certificate that scripts/new-signing-cert.ps1 creates in your store.

param(
    [switch]$NoTimestamp,
    [switch]$AllowDirty
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$trial = $NoTimestamp -or $AllowDirty
$timestampUrl = 'http://timestamp.digicert.com'
$outDir = Join-Path $root 'target/release'
$expectedFiles = 'SwissTool.exe', 'README.txt', 'THIRD-PARTY-NOTICES.txt', 'SwissTool-signing.cer'

function Step([string]$name) {
    $script:step = $name
    Write-Host "`n== $name" -ForegroundColor Cyan
}

function Fail([string]$why) {
    throw "Step '$script:step' failed: $why"
}

# Runs a native command, streaming its output, and fails the step if it exits non-zero.
function Run([string]$exe, [string[]]$arguments) {
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) { Fail "$exe $($arguments -join ' ') exited with $LASTEXITCODE" }
}

function Find-Signtool {
    $kits = 'C:\Program Files (x86)\Windows Kits\10\bin'
    $found = Get-ChildItem $kits -Directory -Filter '10.*' -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
        Where-Object { Test-Path $_ } |
        Select-Object -First 1
    if (-not $found) { Fail 'signtool.exe not found; install the Windows SDK' }
    $found
}

function Find-Dumpbin {
    $vswhere = 'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -products '*' -find 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe' |
            Select-Object -First 1
    }
    if (-not $found) { Fail 'dumpbin.exe not found; install the Visual Studio C++ tools' }
    $found
}

try {
    # Nothing from an earlier run may survive a failed one.
    $version = $null
    Get-ChildItem $outDir -Filter 'SwissTool-*-windows-x64.zip' -ErrorAction SilentlyContinue | Remove-Item
    Remove-Item (Join-Path $outDir 'SHA256SUMS.txt') -ErrorAction SilentlyContinue

    # 1. A clean, committed tree, and the version from Cargo.
    Step '1. Check the working tree and the signing certificate'
    $head = git rev-parse --verify HEAD 2>$null
    if ($LASTEXITCODE -ne 0) { Fail 'there is no commit to build' }
    $dirty = git status --porcelain
    if ($dirty) {
        if (-not $AllowDirty) {
            Fail "the working tree has uncommitted changes:`n$($dirty -join "`n")"
        }
        Write-Warning 'Building with uncommitted changes (-AllowDirty): a trial build, not a release.'
    }
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { Fail 'cargo metadata failed' }
    $version = ($metadata.packages | Where-Object name -eq 'swiss-tool').version
    $commitTime = [DateTimeOffset]::Parse((git log -1 --format=%cI HEAD))
    Write-Host "Swiss Tool $version at $($head.Substring(0, 12))"

    # The signing certificate: the public file in the repo must match the key in your store.
    $signing = Get-Content -Raw 'release/signing.json' -ErrorAction SilentlyContinue | ConvertFrom-Json
    if (-not $signing) { Fail 'release/signing.json is missing; run scripts/new-signing-cert.ps1 once' }
    $thumbprint = $signing.thumbprint
    $cer = Get-PfxCertificate 'release/SwissTool-signing.cer'
    if ($cer.Thumbprint -ne $thumbprint -or $cer.Subject -ne $signing.subject) {
        Fail 'release/SwissTool-signing.cer does not match release/signing.json'
    }
    $stored = Get-Item "Cert:\CurrentUser\My\$thumbprint" -ErrorAction SilentlyContinue
    if (-not $stored -or -not $stored.HasPrivateKey) {
        Fail "the signing certificate $thumbprint and its private key are not in Cert:\CurrentUser\My"
    }
    if ($stored.NotAfter -lt (Get-Date)) { Fail "the signing certificate expired on $($stored.NotAfter)" }
    $sha256 = $cer.GetCertHashString('SHA256')
    Write-Host "Signing with $($signing.subject), $thumbprint"

    # 2. Format, lints and every test.
    Step '2. Format, lint and test'
    Run 'cargo' @('fmt', '--all', '--check')
    Run 'cargo' @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
    Run 'cargo' @('test', '--workspace', '--locked')

    # 3. The release executable.
    Step '3. Build'
    Run 'cargo' @('build', '-p', 'swiss-tool', '--release', '--locked')
    $built = Join-Path $root 'target/release/swiss-tool.exe'

    # 4. Only Windows' own DLLs, and no Visual C++ runtime.
    Step '4. Check the DLLs it loads'
    $dumpbin = Find-Dumpbin
    $report = & $dumpbin /nologo /dependents $built
    if ($LASTEXITCODE -ne 0) { Fail 'dumpbin failed' }
    $dlls = $report | Where-Object { $_ -match '^\s+(\S+\.dll)\s*$' } | ForEach-Object { $Matches[1] }
    if (-not $dlls) { Fail 'dumpbin listed no DLLs' }
    $system32 = Join-Path $env:SystemRoot 'System32'
    foreach ($dll in $dlls) {
        if ($dll -match '^(vcruntime|msvcp|ucrtbase|concrt|api-ms-win-crt-)') {
            Fail "$dll is part of the Visual C++ runtime, which must be linked statically"
        }
        $isApiSet = $dll -match '^(api|ext)-ms-'
        if (-not $isApiSet -and -not (Test-Path (Join-Path $system32 $dll))) {
            Fail "$dll is not a Windows system DLL"
        }
    }
    Write-Host "Loads $($dlls.Count) Windows DLLs: $($dlls -join ', ')"

    # 5. The folder that becomes the zip.
    Step '5. Stage the release folder'
    $folder = "SwissTool-$version"
    $staging = Join-Path $root "target/release-staging/$folder"
    Remove-Item (Split-Path -Parent $staging) -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $staging | Out-Null
    Copy-Item $built (Join-Path $staging 'SwissTool.exe')
    Copy-Item 'release/SwissTool-signing.cer' $staging
    $readme = (Get-Content -Raw 'release/README.txt').
        Replace('{version}', $version).
        Replace('{thumbprint}', $thumbprint).
        Replace('{sha256}', $sha256) -replace "`r?`n", "`r`n"
    if ($readme -match '\{[a-z0-9]+\}') { Fail "README.txt has an unfilled placeholder: $($Matches[0])" }
    Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $staging 'README.txt') $readme
    & (Join-Path $PSScriptRoot 'make-notices.ps1') -OutFile (Join-Path $staging 'THIRD-PARTY-NOTICES.txt')
    $exe = Join-Path $staging 'SwissTool.exe'

    # 6. Sign, then check the signature is ours, intact and timestamped.
    Step '6. Sign and check the signature'
    $signtool = Find-Signtool
    $signArgs = @('sign', '/fd', 'SHA256', '/sha1', $thumbprint, '/s', 'My')
    if (-not $NoTimestamp) { $signArgs += @('/tr', $timestampUrl, '/td', 'SHA256') }
    Run $signtool ($signArgs + $exe)
    $signature = Get-AuthenticodeSignature $exe
    if ($signature.Status -in 'NotSigned', 'HashMismatch', 'NotSupportedFileFormat') {
        Fail "the signature status is $($signature.Status)"
    }
    if ($signature.SignerCertificate.Thumbprint -ne $thumbprint) {
        Fail "signed by $($signature.SignerCertificate.Thumbprint), not $thumbprint"
    }
    if (-not $NoTimestamp -and -not $signature.TimeStamperCertificate) { Fail 'the signature has no timestamp' }
    # Windows does not trust a self-signed root, so verification may fail only for that reason.
    # signtool wraps its messages, so join the lines before looking for that reason.
    $verify = & $signtool verify /pa $exe 2>&1
    $verified = $LASTEXITCODE -eq 0
    $said = ($verify -join ' ') -replace '\s+', ' '
    $onlyUntrusted = $said -match 'Number of errors: 1 ' -and $said -match 'root certificate which is not trusted'
    if (-not $verified -and -not $onlyUntrusted) {
        Fail "signtool verify failed for a reason other than the untrusted root:`n$($verify -join "`n")"
    }
    $stamped = if ($signature.TimeStamperCertificate) { 'timestamped' } else { 'not timestamped' }
    Write-Host "Signed by $($signature.SignerCertificate.Subject) ($thumbprint), status $($signature.Status), $stamped"

    # 7. The zip: entries in a fixed order with the commit's time, then its checksum.
    Step '7. Zip'
    New-Item -ItemType Directory -Force $outDir | Out-Null
    $zipName = "SwissTool-$version-windows-x64.zip"
    $zipPath = Join-Path $outDir $zipName
    $zip = [System.IO.Compression.ZipFile]::Open($zipPath, 'Create')
    try {
        foreach ($file in $expectedFiles) {
            $entry = $zip.CreateEntry("$folder/$file", [System.IO.Compression.CompressionLevel]::Optimal)
            $entry.LastWriteTime = $commitTime
            $source = [System.IO.File]::OpenRead((Join-Path $staging $file))
            $target = $entry.Open()
            try { $source.CopyTo($target) } finally { $target.Dispose(); $source.Dispose() }
        }
    } finally {
        $zip.Dispose()
    }
    $hash = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()

    # 8. Unzip it fresh, check exactly the four files, and open the app from there.
    Step '8. Check the zip and run it'
    $check = Join-Path ([System.IO.Path]::GetTempPath()) "swisstool-release-check-$PID"
    Remove-Item $check -Recurse -Force -ErrorAction SilentlyContinue
    try {
        [System.IO.Compression.ZipFile]::ExtractToDirectory($zipPath, $check)
        $listed = Get-ChildItem $check -Recurse -File | ForEach-Object {
            [System.IO.Path]::GetRelativePath($check, $_.FullName).Replace('\', '/')
        }
        $wanted = $expectedFiles | ForEach-Object { "$folder/$_" }
        if (Compare-Object @($listed | Sort-Object) @($wanted | Sort-Object)) {
            Fail "the zip holds $($listed -join ', ') instead of $($wanted -join ', ')"
        }
        # Rune leaves its headless tools out of release builds, so open the real app for a moment,
        # with its settings in a temporary folder, then close it as a user would.
        $prefs = Join-Path $env:APPDATA 'SwissTool/prefs.json'
        $before = if (Test-Path $prefs) { (Get-FileHash $prefs).Hash }
        $appFolder = Join-Path $check $folder
        $filesBefore = Get-ChildItem $appFolder -File | Get-FileHash | ForEach-Object { "$($_.Path) $($_.Hash)" }
        $realAppData = $env:APPDATA
        $tempAppData = Join-Path $check 'appdata'
        New-Item -ItemType Directory $tempAppData | Out-Null
        try {
            $env:APPDATA = $tempAppData
            $app = Start-Process (Join-Path $appFolder 'SwissTool.exe') -PassThru
        } finally {
            $env:APPDATA = $realAppData
        }
        try {
            $deadline = (Get-Date).AddSeconds(30)
            while (-not $app.HasExited -and $app.MainWindowTitle -ne 'Swiss Tool' -and (Get-Date) -lt $deadline) {
                Start-Sleep -Milliseconds 200
                $app.Refresh()
            }
            if ($app.HasExited) { Fail "SwissTool.exe closed by itself with exit code $($app.ExitCode)" }
            if ($app.MainWindowTitle -ne 'Swiss Tool') { Fail 'SwissTool.exe opened no window within 30 seconds' }
            Start-Sleep -Seconds 2
            $app.Refresh()
            if (-not $app.Responding) { Fail 'the Swiss Tool window is not responding' }
            $null = $app.CloseMainWindow()
            if (-not $app.WaitForExit(15000)) { Fail 'SwissTool.exe did not close within 15 seconds' }
            if ($app.ExitCode -ne 0) { Fail "SwissTool.exe exited with $($app.ExitCode)" }
        } finally {
            if (-not $app.HasExited) { $app.Kill(); $app.WaitForExit() }
        }
        $after = if (Test-Path $prefs) { (Get-FileHash $prefs).Hash }
        if ($before -ne $after) { Fail 'the check changed your own settings file' }
        $filesAfter = Get-ChildItem $appFolder -File | Get-FileHash | ForEach-Object { "$($_.Path) $($_.Hash)" }
        if (Compare-Object $filesBefore $filesAfter) { Fail 'the app changed the folder it runs from' }
        $wrote = Get-ChildItem $tempAppData -Recurse -File | ForEach-Object { [System.IO.Path]::GetRelativePath($tempAppData, $_.FullName) }
        Write-Host "The zip holds the four files. The app opened from it, closed normally, and left its folder unchanged. Settings written: $(@($wrote) -join ', ')"
    } finally {
        Remove-Item $check -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($trial) {
        Write-Warning "Trial build: no SHA256SUMS.txt written. $zipPath is not for publishing."
    } else {
        Set-Content -Encoding utf8NoBOM (Join-Path $outDir 'SHA256SUMS.txt') "$hash  $zipName"
        Write-Host "`nRelease ready:`n  $zipPath`n  $(Join-Path $outDir 'SHA256SUMS.txt')`n  SHA-256 $hash" -ForegroundColor Green
    }
} catch {
    # A failed run leaves no zip and no checksum file.
    Get-ChildItem $outDir -Filter 'SwissTool-*-windows-x64.zip' -ErrorAction SilentlyContinue | Remove-Item
    Remove-Item (Join-Path $outDir 'SHA256SUMS.txt') -ErrorAction SilentlyContinue
    Write-Host "`n$($_.Exception.Message)" -ForegroundColor Red
    Write-Host 'No zip was produced.' -ForegroundColor Red
    exit 1
}
