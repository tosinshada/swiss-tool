#Requires -Version 7
# Builds the Swiss Tool release from a clean, committed checkout:
#
#   pwsh scripts/build-release.ps1
#
# produces, in target/release:
#   SwissTool-<version>-windows-x64-setup.exe   the installer
#   SwissTool-<version>-windows-x64.zip         the portable app
#   SHA256SUMS.txt                              the SHA-256 hash of each
# It stops at the first failure, says which step failed, and leaves none of them behind.
#
# Published releases are built by .github/workflows/release.yml, which runs this script in three
# phases. Test and Build run side by side to save time. Package is separate so that nothing that
# compiles or runs third-party code can reach the signing key:
#
#   -Phase Test     check the format, the lints and every test.
#   -Phase Build    build, then stage the unsigned files. Needs no key, and runs no tests.
#   -Phase Package  sign the staged files and package them. Runs no cargo.
#
# Other switches:
#   -Tag v0.1.0     stop before building if the tag does not match the app's version
#   -SkipAppCheck   do not open the app from the finished zip
#   -NoTimestamp    sign without the timestamp server, for an offline trial run
#   -AllowDirty     build with uncommitted changes, for a trial run
#
# A trial run still builds, signs and checks everything, but writes no SHA256SUMS.txt, so it
# can't be mistaken for a release.
#
# Test needs Rust. Build needs Rust, the Visual Studio C++ tools (dumpbin) and cargo-about. Package
# needs the Windows SDK (signtool), Inno Setup 6, and the signing certificate that
# scripts/new-signing-cert.ps1 creates.

param(
    [ValidateSet('All', 'Test', 'Build', 'Package')]
    [string]$Phase = 'All',
    [string]$Tag,
    [switch]$SkipAppCheck,
    [switch]$NoTimestamp,
    [switch]$AllowDirty,
    [string]$TimestampUrl = 'http://timestamp.digicert.com'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$outDir = Join-Path $root 'target/release'
$stagingRoot = Join-Path $root 'target/release-staging'
$handoff = Join-Path $stagingRoot 'release.json'
$expectedFiles = 'SwissTool.exe', 'README.txt', 'LICENSE.txt', 'THIRD-PARTY-NOTICES.txt', 'SwissTool-signing.cer'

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

function Find-Iscc {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
        'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
    )
    $found = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $found) { Fail 'Inno Setup 6 not found; install it (see docs/security-advisories.md)' }
    # Only its standard output: the usage text goes to the other stream, and can arrive first.
    $banner = & $found '/?' 2>$null | Select-Object -First 1
    if ("$banner" -notmatch '^Inno Setup 6 ') { Fail "Inno Setup 6 is needed, but $found says '$banner'" }
    $found
}

# Removes the downloads of this and earlier runs, so a failed run never leaves one behind.
function Remove-Outputs {
    Get-ChildItem $outDir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^SwissTool-.+-windows-x64(\.zip|-setup\.exe)$|^SHA256SUMS\.txt$|^release-notes\.md$' } |
        Remove-Item
}

# The public half of the signing certificate, as committed to the repository.
function Read-Signing {
    $signing = Get-Content -Raw 'release/signing.json' -ErrorAction SilentlyContinue | ConvertFrom-Json
    if (-not $signing) { Fail 'release/signing.json is missing; run scripts/new-signing-cert.ps1 once' }
    $cer = Get-PfxCertificate 'release/SwissTool-signing.cer'
    if ($cer.Thumbprint -ne $signing.thumbprint -or $cer.Subject -ne $signing.subject) {
        Fail 'release/SwissTool-signing.cer does not match release/signing.json'
    }
    [pscustomobject]@{
        Subject    = $signing.subject
        Thumbprint = $signing.thumbprint
        Sha256     = $cer.GetCertHashString('SHA256')
    }
}

# Fills in a template from release/, failing on a placeholder it does not know.
function Expand-Template([string]$template, [string]$version, $signing) {
    $text = (Get-Content -Raw $template).
        Replace('{version}', $version).
        Replace('{thumbprint}', $signing.Thumbprint).
        Replace('{sha256}', $signing.Sha256)
    if ($text -match '\{[a-z0-9]+\}') { Fail "$template has an unfilled placeholder: $($Matches[0])" }
    $text
}

function Get-SignArguments($signing) {
    $arguments = @('sign', '/fd', 'SHA256', '/sha1', $signing.Thumbprint, '/s', 'My')
    if (-not $NoTimestamp) { $arguments += @('/tr', $TimestampUrl, '/td', 'SHA256') }
    $arguments
}

# Signs a file. The timestamp server is asked twice before giving up.
function Invoke-Sign([string]$signtool, $signing, [string]$file) {
    $attempts = if ($NoTimestamp) { 1 } else { 2 }
    foreach ($attempt in 1..$attempts) {
        & $signtool @(Get-SignArguments $signing) $file | Out-Host
        if ($LASTEXITCODE -eq 0) { return }
        if ($attempt -lt $attempts) {
            Write-Warning 'Signing failed; trying once more in 5 seconds.'
            Start-Sleep -Seconds 5
        }
    }
    Fail "signtool could not sign $(Split-Path -Leaf $file) (tried $attempts times)"
}

# Checks that a file's signature is ours, intact and timestamped.
function Assert-Signature([string]$signtool, $signing, [string]$file) {
    $name = Split-Path -Leaf $file
    $signature = Get-AuthenticodeSignature $file
    if ($signature.Status -in 'NotSigned', 'HashMismatch', 'NotSupportedFileFormat') {
        Fail "the signature status of $name is $($signature.Status)"
    }
    if ($signature.SignerCertificate.Thumbprint -ne $signing.Thumbprint) {
        Fail "$name is signed by $($signature.SignerCertificate.Thumbprint), not $($signing.Thumbprint)"
    }
    if (-not $NoTimestamp -and -not $signature.TimeStamperCertificate) { Fail "the signature of $name has no timestamp" }
    # Windows does not trust a self-signed root, so verification may fail only for that reason.
    # signtool wraps that message over two lines and writes its count to another stream, so the
    # lines can arrive in any order: look for each part, and for there being only one error.
    $verify = & $signtool verify /pa $file 2>&1 | ForEach-Object { "$_" }
    $verified = $LASTEXITCODE -eq 0
    $onlyUntrusted = @($verify -match 'SignTool Error:').Count -eq 1 -and
        ($verify -match 'terminated in a root') -and
        ($verify -match 'certificate which is not trusted by the trust provider') -and
        ($verify -match 'Number of errors: 1\s*$')
    if (-not $verified -and -not $onlyUntrusted) {
        Fail "signtool verify failed for $name for a reason other than the untrusted root:`n$($verify -join "`n")"
    }
    $stamped = if ($signature.TimeStamperCertificate) { 'timestamped' } else { 'not timestamped' }
    Write-Host "$name is signed by $($signature.SignerCertificate.Subject) ($($signing.Thumbprint)), status $($signature.Status), $stamped"
}

# 2. Format, lints and every test.
function Invoke-Test {
    Step '2. Format, lint and test'
    Run 'cargo' @('fmt', '--all', '--check')
    Run 'cargo' @('clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')
    Run 'cargo' @('test', '--workspace', '--locked')
}

function Invoke-Build {
    # 1. A clean, committed tree, and the version from Cargo.
    Step '1. Check the working tree, the version and the public certificate'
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
    if ($Tag -and $Tag -cne "v$version") {
        Fail "the tag is $Tag, but the app's version is $version (expected the tag v$version)"
    }
    $signing = Read-Signing
    Write-Host "Swiss Tool $version at $($head.Substring(0, 12))"

    if ($Phase -eq 'All') { Invoke-Test }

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

    # 5. The files that go into both downloads, not signed yet.
    Step '5. Stage the release files'
    Remove-Item $stagingRoot -Recurse -Force -ErrorAction SilentlyContinue
    $staging = Join-Path $stagingRoot "SwissTool-$version"
    New-Item -ItemType Directory -Force $staging | Out-Null
    Copy-Item $built (Join-Path $staging 'SwissTool.exe')
    Copy-Item 'release/SwissTool-signing.cer' $staging
    $readme = (Expand-Template 'release/README.txt' $version $signing) -replace "`r?`n", "`r`n"
    Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $staging 'README.txt') $readme
    $licence = (Get-Content -Raw 'LICENSE') -replace "`r?`n", "`r`n"
    Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $staging 'LICENSE.txt') $licence
    & (Join-Path $PSScriptRoot 'make-notices.ps1') -OutFile (Join-Path $staging 'THIRD-PARTY-NOTICES.txt')
    # What Package needs to know, so that it never has to run cargo.
    [ordered]@{
        version    = $version
        commit     = $head
        commitTime = "$(git log -1 --format=%cI HEAD)"
        dirty      = [bool]$dirty
    } | ConvertTo-Json | Set-Content -Encoding utf8NoBOM $handoff
    Write-Host "Staged $($expectedFiles.Count) files in $staging"
}

function Invoke-Package {
    # 6. What Build staged, for this very commit, and the key to sign it with.
    Step '6. Check the staged files and the signing key'
    if (-not (Test-Path $handoff)) { Fail 'nothing is staged; run -Phase Build first' }
    # Read the time as text: ConvertFrom-Json would turn it into this PC's local time.
    $release = [System.Text.Json.JsonDocument]::Parse((Get-Content -Raw $handoff)).RootElement
    $version = $release.GetProperty('version').GetString()
    $commit = $release.GetProperty('commit').GetString()
    $commitTime = [DateTimeOffset]::Parse($release.GetProperty('commitTime').GetString())
    $dirty = $release.GetProperty('dirty').GetBoolean()
    $head = git rev-parse --verify HEAD
    if ($commit -ne $head) { Fail "the staged files are from commit $commit, but $head is checked out" }
    if ($dirty -and -not $AllowDirty) { Fail 'the staged files were built with uncommitted changes' }
    if ($Tag -and $Tag -cne "v$version") { Fail "the tag is $Tag, but the staged version is $version" }
    $trial = $NoTimestamp -or $AllowDirty
    $folder = "SwissTool-$version"
    $staging = Join-Path $stagingRoot $folder
    $staged = Get-ChildItem $staging -Recurse -File | ForEach-Object Name
    if (Compare-Object @($staged) $expectedFiles) {
        Fail "the staged folder holds $($staged -join ', ') instead of $($expectedFiles -join ', ')"
    }
    $signing = Read-Signing
    if ((Get-FileHash (Join-Path $staging 'SwissTool-signing.cer')).Hash -ne (Get-FileHash 'release/SwissTool-signing.cer').Hash) {
        Fail 'the staged certificate is not the one in release/'
    }
    $stored = Get-Item "Cert:\CurrentUser\My\$($signing.Thumbprint)" -ErrorAction SilentlyContinue
    if (-not $stored -or -not $stored.HasPrivateKey) {
        Fail "the signing certificate $($signing.Thumbprint) and its private key are not in Cert:\CurrentUser\My"
    }
    if ($stored.NotAfter -lt (Get-Date)) { Fail "the signing certificate expired on $($stored.NotAfter)" }
    $signtool = Find-Signtool
    $iscc = Find-Iscc
    Write-Host "Swiss Tool $version at $($commit.Substring(0, 12)), signing with $($signing.Subject), $($signing.Thumbprint)"
    Write-Host "Using $signtool and $iscc"

    # 7. Sign the app, then check the signature is ours, intact and timestamped.
    Step '7. Sign the app'
    $exe = Join-Path $staging 'SwissTool.exe'
    Invoke-Sign $signtool $signing $exe
    Assert-Signature $signtool $signing $exe

    # 8. The zip: entries in a fixed order with the commit's time.
    Step '8. Zip'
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

    # 9. The installer. Inno Setup signs it and its uninstaller with the command given here, where
    # $q is a quote and $f the file to sign.
    Step '9. Build the installer'
    $setupBase = "SwissTool-$version-windows-x64-setup"
    $setupPath = Join-Path $outDir "$setupBase.exe"
    $signCommand = '$q' + $signtool + '$q ' + ((Get-SignArguments $signing) -join ' ') + ' $f'
    Run $iscc @(
        '/Q'
        "/DAppVersion=$version"
        "/DStaged=$staging"
        "/Sswisstool=$signCommand"
        "/O$outDir"
        "/F$setupBase"
        (Join-Path $root 'release\SwissTool.iss')
    )
    Assert-Signature $signtool $signing $setupPath

    # 10. Unzip it fresh, check exactly the expected files, and open the app from there.
    Step '10. Check the zip'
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
        Write-Host "The zip holds exactly the $($expectedFiles.Count) expected files."
        if ($SkipAppCheck) {
            Write-Host 'Not opening the app (-SkipAppCheck). Open it from the download before publishing.'
        } else {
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
            Write-Host "The app opened from it, closed normally, and left its folder unchanged. Settings written: $(@($wrote) -join ', ')"
        }
    } finally {
        Remove-Item $check -Recurse -Force -ErrorAction SilentlyContinue
    }

    # 11. The release notes and the checksums of both downloads.
    Step '11. Release notes and checksums'
    $notes = Expand-Template 'release/notes.md' $version $signing
    Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $outDir 'release-notes.md') $notes
    if ($trial) {
        Write-Warning "Trial build: no SHA256SUMS.txt written. The files in $outDir are not for publishing."
    } else {
        $sums = foreach ($path in $setupPath, $zipPath) {
            "$((Get-FileHash $path -Algorithm SHA256).Hash.ToLowerInvariant())  $(Split-Path -Leaf $path)"
        }
        # With plain line feeds, so that sha256sum -c can read it too.
        Set-Content -NoNewline -Encoding utf8NoBOM (Join-Path $outDir 'SHA256SUMS.txt') "$($sums -join "`n")`n"
        Write-Host "`nRelease files ready in ${outDir}:`n$($sums -join "`n")" -ForegroundColor Green
    }
}

try {
    Remove-Outputs
    if ($Phase -eq 'Test') { Invoke-Test }
    if ($Phase -in 'All', 'Build') { Invoke-Build }
    if ($Phase -in 'All', 'Package') { Invoke-Package }
} catch {
    # A failed run leaves no downloads and no checksum file.
    Remove-Outputs
    Write-Host "`n$($_.Exception.Message)" -ForegroundColor Red
    Write-Host 'No release files were produced.' -ForegroundColor Red
    exit 1
}
# signtool verify ends with 1 for a self-signed certificate. Without this, GitHub's shell takes that
# leftover code as the script's own.
exit 0
