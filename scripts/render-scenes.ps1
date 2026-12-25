# Renders every design scene in light and dark into target/snaps/, for comparison with the
# canvas. Runs headlessly: no window opens and the user's settings file is never read.
#
#   pwsh scripts/render-scenes.ps1
#   pwsh scripts/render-scenes.ps1 -Scale 1.5
#   pwsh scripts/render-scenes.ps1 -Scale 2
#
# With -Scale, renders the display-scaling set instead (Home, Settings, search, one scene of
# each tool page and every dialog, as `SCALE_SCENES` in a11y_tests.rs lists them) at that
# Windows display scale into target/snaps/scale-<n>/, in light. At scale 2 it also renders
# them in the smallest window, 640 x 480.

param([double]$Scale = 1)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build -p swiss-tool
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exe = Join-Path $root 'target/debug/swiss-tool.exe'
$out = Join-Path $root 'target/snaps'
New-Item -ItemType Directory -Force $out | Out-Null

# Scene name and window size. base64-narrow checks the stacked layout.
$scenes = [ordered]@{
    'home-empty'         = '1040x720'
    'home-filled'        = '1040x720'
    'favourites'         = '1040x720'
    'recent'             = '1040x720'
    'settings'           = '1040x720'
    'search-open'        = '1040x720'
    'base64-empty'       = '1040x720'
    'base64-encode'      = '1040x720'
    'base64-decode-json' = '1040x720'
    'base64-error'       = '1040x720'
    'base64-image'       = '1040x720'
    'base64-binary'      = '1040x720'
    'base64-working'     = '1040x720'
    'base64-copied'      = '1040x720'
    'base64-narrow'      = '700x600'
    'jwt-empty'          = '1040x720'
    'jwt-expired'        = '1040x720'
    'jwt-verified'       = '1040x720'
    'jwt-key-dialog'     = '1040x720'
    'jwt-error'          = '1040x720'
    'jwt-no-signature'   = '1040x720'
    'jwt-create'         = '1040x720'
    'jwt-create-weak'    = '1040x720'
    'jwt-create-key-error' = '1040x720'
    'cert-empty'         = '1040x720'
    'cert-chain'         = '1040x720'
    'cert-extensions'    = '1040x720'
    'cert-password'      = '1040x720'
    'cert-wrong-password' = '1040x720'
    'keys-empty'         = '1040x720'
    'keys-rsa'           = '1040x720'
    'keys-revealed'      = '1040x720'
    'keys-generating'    = '1040x720'
    'keys-secret'        = '1040x720'
    'qr-make'            = '1040x720'
    'qr-too-long'        = '1040x720'
    'qr-read-empty'      = '1040x720'
    'qr-read-result'     = '1040x720'
    'url-encode'         = '1040x720'
    'url-parts'          = '1040x720'
    'url-error'          = '1040x720'
    'html-encode'        = '1040x720'
    'html-decode'        = '1040x720'
    'hash-text'          = '1040x720'
    'hash-file-working'  = '1040x720'
    'hash-hmac-match'    = '1040x720'
    'password-default'   = '1040x720'
    'password-none-chosen' = '1040x720'
    'json-format'        = '1040x720'
    'json-error'         = '1040x720'
    'json-tree'          = '1040x720'
    'json-tree-search'   = '1040x720'
    'csv-to-json'        = '1040x720'
    'csv-table'          = '1040x720'
    'csv-error'          = '1040x720'
    'escape-json'         = '1040x720'
    'escape-error'        = '1040x720'
    'xml-format'          = '1040x720'
    'xml-broken'          = '1040x720'
    'sql-format'          = '1040x720'
    'sql-executesql'      = '1040x720'
    'sql-error'           = '1040x720'
    'yaml-to-json'       = '1040x720'
    'json-yaml-note'     = '1040x720'
    'timestamp-seconds'  = '1040x720'
    'timestamp-dst-note' = '1040x720'
    'number-base'        = '1040x720'
    'number-base-error'  = '1040x720'
    'uuid-generate'      = '1040x720'
    'uuid-inspect'       = '1040x720'
    'regex-groups'       = '1040x720'
    'compare-side-by-side' = '1040x720'
    'compare-inline'     = '1040x720'
    'home-paste-token'   = '1040x720'
    'home-paste-none'    = '1040x720'
    'regex-lookaround-error' = '1040x720'
}

if ($Scale -ne 1) {
    $scaleScenes = 'home-filled', 'settings', 'search-open', 'base64-encode', 'jwt-verified',
        'jwt-key-dialog', 'jwt-create', 'jwt-create-key-error', 'cert-chain', 'cert-password', 'keys-rsa', 'qr-make', 'url-parts',
        'html-encode', 'hash-hmac-match', 'password-default', 'json-format',
        'json-tree-search', 'csv-table', 'escape-json',
        'xml-format', 'sql-executesql', 'yaml-to-json',
        'timestamp-seconds', 'number-base', 'uuid-generate', 'regex-groups',
        'compare-side-by-side'
    $sizes = @('1040x720')
    if ($Scale -ge 2) { $sizes += '640x480' }
    $dir = Join-Path $out "scale-$Scale"
    New-Item -ItemType Directory -Force $dir | Out-Null
    $count = 0
    foreach ($scene in $scaleScenes) {
        foreach ($size in $sizes) {
            $file = Join-Path $dir "$scene-$size.png"
            & $exe --snap $file --scene $scene --theme light --size $size --scale $Scale 2>&1 | Out-Null
            if ($LASTEXITCODE -ne 0 -or -not (Test-Path $file)) {
                Write-Error "Rendering $scene at $size, scale $Scale failed"
            }
            $count++
        }
    }
    Write-Host "Rendered $count images into $dir"
    exit 0
}

$count = 0
foreach ($scene in $scenes.Keys) {
    foreach ($theme in 'light', 'dark') {
        $file = Join-Path $out "$scene-$theme.png"
        & $exe --snap $file --scene $scene --theme $theme --size $scenes[$scene] 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path $file)) {
            Write-Error "Rendering $scene ($theme) failed"
        }
        $count++
    }
}
Write-Host "Rendered $count images into $out"
