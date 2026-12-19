# Writes THIRD-PARTY-NOTICES.txt for the release: every library built into SwissTool.exe on
# 64-bit Windows, under its licence with the licence's full text, then a Rune section covering
# all of Rune's crates (its unpublished internal ones included) with Rune's licence and the
# notices Rune carries for code and assets it bundles.
#
#   pwsh scripts/make-notices.ps1 [-OutFile target/THIRD-PARTY-NOTICES.txt]
#
# Needs cargo-about (see docs/security-advisories.md for the pinned version). Fails if any
# library is under a licence that release/about.toml does not accept.

param([string]$OutFile = 'target/THIRD-PARTY-NOTICES.txt')

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$target = 'x86_64-pc-windows-msvc'

function Invoke-Checked([string]$what, [scriptblock]$run) {
    $output = & $run
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit $LASTEXITCODE)" }
    $output
}

Invoke-Checked 'cargo about' {
    cargo about generate -c release/about.toml -m crates/swiss-tool/Cargo.toml --locked `
        release/about.hbs -o $OutFile 2>&1 | Where-Object { $_ -match 'ERROR' }
} | ForEach-Object { Write-Host $_ }

# Rune's crates in the release build, by name and version, and the pinned revision.
$tree = Invoke-Checked 'cargo tree' {
    cargo tree -p swiss-tool -e normal --target $target --prefix none -f '{p}' --locked
}
$runeLines = $tree | Where-Object { $_ -match 'github\.com/anomalyco/rune' } | Sort-Object -Unique
if (-not $runeLines) { throw 'No Rune crates found in the release build' }
$revision = [regex]::Match($runeLines[0], 'rev=([0-9a-f]+)').Groups[1].Value
$runeCrates = $runeLines | ForEach-Object {
    if ($_ -match '^(\S+) v(\S+)') { "  $($Matches[1]) $($Matches[2])" }
} | Sort-Object -Unique

# The pinned checkout, found through Cargo rather than a guessed path.
$metadata = Invoke-Checked 'cargo metadata' {
    cargo metadata --format-version 1 --locked --filter-platform $target
} | ConvertFrom-Json
$rune = $metadata.packages | Where-Object { $_.name -eq 'rune' -and $_.source -match 'anomalyco/rune' } |
    Select-Object -First 1
$checkout = Split-Path -Parent (Split-Path -Parent (Split-Path -Parent $rune.manifest_path))
$licence = Get-Content -Raw (Join-Path $checkout 'LICENSE')
$runeNotices = Get-Content -Raw (Join-Path $checkout 'THIRD_PARTY_NOTICES.md')

$rule = '-' * 78
$section = @"
$rule
Rune (MIT)
$rule

Swiss Tool's interface is built on Rune, https://github.com/anomalyco/rune, at revision
$revision. Rune's crates below are under its MIT licence, which follows,
including those it does not publish on their own. After the licence come the notices Rune
carries for code and assets it bundles.

Used by:
$($runeCrates -join "`n")

$licence

$runeNotices
"@

Add-Content -Encoding utf8NoBOM -Path $OutFile -Value $section
Write-Host "Wrote $OutFile ($($runeCrates.Count) Rune crates, revision $($revision.Substring(0, 7)))."
