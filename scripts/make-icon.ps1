# Makes assets/logo/swiss-tool.ico from the logo SVG, with PNG previews of each size in
# target/icon-preview/. The .ico is committed, so this only needs running when the logo changes.
#
#   pwsh scripts/make-icon.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$logo = 'assets/logo/swiss-tool-light.svg'
# Sizes up to 24 pixels use a version with thicker strokes, when there is one.
$small = 'assets/logo/swiss-tool-small.svg'
if (-not (Test-Path $small)) { $small = $logo }

cargo run -p swiss-tool --example make_icon --quiet -- $logo $small 'assets/logo/swiss-tool.ico' 'target/icon-preview'
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
