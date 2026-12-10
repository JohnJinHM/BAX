#Requires -Version 7.0
# Run immediately after the signed installer build, before building portable.
param([Parameter(Mandatory)][string]$PreviousInstaller, [string]$SevenZip = '7z')
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$version = (Get-Content "$repo/src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json).version
if ((Split-Path $PreviousInstaller -Leaf) -notmatch '^BAX_(\d+\.\d+\.\d+)_x64-setup\.exe$') { throw 'Unexpected base installer name' }
$from = $Matches[1]
if ([version]$from -ge [version]$version) { throw 'Base must be older than the release' }
$PreviousInstaller = (Resolve-Path -LiteralPath $PreviousInstaller).Path
$root = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR, $repo) } else { "$repo/target" }
$nsis = "$root/release/bundle/nsis"
$name = "BAX_${version}_x64-setup.exe"
# Isolate both bundling outputs, even if signing or delta generation fails.
$scratch = Join-Path "$root/release/bundle" ("delta-build-" + [guid]::NewGuid())
if (Test-Path "$nsis/delta-v1.json") { throw 'Use a clean bundle directory for each delta build' }
New-Item -ItemType Directory $scratch | Out-Null
Push-Location $repo
try {
    & $SevenZip e -y "-o$scratch" $PreviousInstaller bax-app.exe
    if ($LASTEXITCODE -or !(Test-Path "$scratch/bax-app.exe")) { throw 'Base extraction failed' }
    if (!(Test-Path "$nsis/$name.sig")) { throw 'Build the signed full installer first' }
    Move-Item -LiteralPath $nsis -Destination "$scratch/full"
    try {
        node node_modules/@tauri-apps/cli/tauri.js bundle --ci --bundles nsis --features installed-updater --config src-tauri/tauri.delta.conf.json
        if ($LASTEXITCODE) { throw 'Delta installer bundle failed' }
        cargo run --locked -p bax-app --example verify-update -- "$nsis/$name"
        if ($LASTEXITCODE) { throw 'Alternate installer signature invalid' }
        node scripts/release-delta.mjs $from "$scratch/bax-app.exe" "$nsis/$name" "$scratch/full"
        if ($LASTEXITCODE) { throw 'Delta generation failed' }
        $patch = "$scratch/full/$name.from-$from.bxd"
        if (Test-Path -LiteralPath $patch) {
            cargo run --locked -p bax-app --example verify-delta -- "$scratch/bax-app.exe" $patch "$nsis/$name"
            if ($LASTEXITCODE) { throw 'Delta round-trip failed' }
        }
    } finally {
        if (Test-Path $nsis) { Move-Item -LiteralPath $nsis -Destination "$scratch/raw" }
        Move-Item -LiteralPath "$scratch/full" -Destination $nsis
    }
    # Only remove this invocation's scratch tree after the full bundle was restored.
    $parent = (Resolve-Path "$root/release/bundle").Path
    $resolved = (Resolve-Path -LiteralPath $scratch).Path
    if ((Split-Path $resolved -Parent) -ne $parent -or (Split-Path $resolved -Leaf) -notmatch '^delta-build-[a-f0-9-]{36}$') { throw 'Unexpected scratch path' }
    Remove-Item -LiteralPath $resolved -Recurse -Force
} finally {
    Pop-Location
}
