<#
.SYNOPSIS
    Builds and stages EffectCraft plugins from source folders into plugins/.

.EXAMPLE
    .\tools\build.ps1
    .\tools\build.ps1 -Name glow-rings
    .\tools\build.ps1 -Type effects -Clean
#>
[CmdletBinding()]
param(
    [string]$Name = "",

    [ValidateSet("all", "effects", "panels", "scripts", "presets", "bundles")]
    [string]$Type = "all",

    [switch]$Clean
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot "common.ps1")

$root = Get-RepoRoot
$pluginsDir = Join-Path $root "plugins"

if ($Clean) {
    Get-ChildItem -Path $pluginsDir -Exclude "README.md" -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force
}

$wasmChecked = $false
$builtItems = New-Object System.Collections.Generic.List[object]

function Build-WasmCrate {
    param(
        [string]$CrateDir,
        [string]$OutDir
    )
    if (-not $script:wasmChecked) {
        Assert-WasmTarget
        $script:wasmChecked = $true
    }
    $cargoToml = Join-Path $CrateDir "Cargo.toml"
    if (-not (Test-Path $cargoToml)) {
        throw "Missing Cargo.toml in $CrateDir"
    }
    $tomlText = Get-Content -Raw -Path $cargoToml
    if ($tomlText -notmatch '(?m)^\s*name\s*=\s*"([^"]+)"') {
        throw "Could not parse package name from $cargoToml"
    }
    $pkgName = $Matches[1]
    $wasmName = ($pkgName -replace '-', '_') + ".wasm"

    Write-Host "Building WASM crate: $pkgName ($CrateDir)" -ForegroundColor Cyan
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        Push-Location $CrateDir
        & cargo build --release --target wasm32-unknown-unknown
        $code = $LASTEXITCODE
    } finally {
        Pop-Location
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        throw "cargo build failed for $pkgName (exit $code)"
    }

    $srcWasm = Join-Path $CrateDir "target\wasm32-unknown-unknown\release\$wasmName"
    if (-not (Test-Path $srcWasm)) {
        throw "Expected compiled WASM artifact not found: $srcWasm"
    }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    $destWasm = Join-Path $OutDir $wasmName
    Copy-Item -Force -Path $srcWasm -Destination $destWasm

    $size = (Get-Item $destWasm).Length
    $sha = Get-FileSha256Lower -Path $destWasm
    $script:builtItems.Add([pscustomobject]@{
        Type   = "wasm"
        Output = $destWasm.Substring($root.Length + 1)
        Bytes  = $size
        Sha256 = $sha
    })
}

function Should-Include {
    param([string]$FolderType, [string]$Slug)
    if ($Type -ne "all" -and $Type -ne $FolderType) { return $false }
    if ($Name -and $Slug -ne $Name) { return $false }
    return $true
}

# 1. Effects (.wasm)
foreach ($dir in (Get-SubDirectories (Join-Path $root "effects"))) {
    if (-not (Should-Include "effects" $dir.Name)) { continue }
    Build-WasmCrate -CrateDir $dir.FullName -OutDir (Join-Path $pluginsDir "effects")
}

# 2. Panels (.jsx / .js)
foreach ($dir in (Get-SubDirectories (Join-Path $root "panels"))) {
    if (-not (Should-Include "panels" $dir.Name)) { continue }
    $outDir = Join-Path $pluginsDir "panels"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $files = @(Get-ChildItem -Path $dir.FullName -File | Where-Object { $_.Extension -in @(".jsx", ".js") })
    foreach ($f in $files) {
        $dest = Join-Path $outDir $f.Name
        Copy-Item -Force -Path $f.FullName -Destination $dest
        $builtItems.Add([pscustomobject]@{
            Type   = "panel"
            Output = $dest.Substring($root.Length + 1)
            Bytes  = (Get-Item $dest).Length
            Sha256 = "-"
        })
    }
}

# 3. Scripts (.jsx / .js)
foreach ($dir in (Get-SubDirectories (Join-Path $root "scripts"))) {
    if (-not (Should-Include "scripts" $dir.Name)) { continue }
    $outDir = Join-Path $pluginsDir "scripts"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $files = @(Get-ChildItem -Path $dir.FullName -File | Where-Object { $_.Extension -in @(".jsx", ".js") })
    foreach ($f in $files) {
        $dest = Join-Path $outDir $f.Name
        Copy-Item -Force -Path $f.FullName -Destination $dest
        $builtItems.Add([pscustomobject]@{
            Type   = "script"
            Output = $dest.Substring($root.Length + 1)
            Bytes  = (Get-Item $dest).Length
            Sha256 = "-"
        })
    }
}

# 4. Presets (.ecpreset)
foreach ($dir in (Get-SubDirectories (Join-Path $root "presets"))) {
    if (-not (Should-Include "presets" $dir.Name)) { continue }
    $outDir = Join-Path $pluginsDir "presets"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $files = @(Get-ChildItem -Path $dir.FullName -File -Filter "*.ecpreset")
    foreach ($f in $files) {
        $dest = Join-Path $outDir $f.Name
        Copy-Item -Force -Path $f.FullName -Destination $dest
        $builtItems.Add([pscustomobject]@{
            Type   = "preset"
            Output = $dest.Substring($root.Length + 1)
            Bytes  = (Get-Item $dest).Length
            Sha256 = "-"
        })
    }
}

# 5. Bundles (flat folder of *.wasm + *.jsx for effect.plugins.install)
foreach ($dir in (Get-SubDirectories (Join-Path $root "bundles"))) {
    if (-not (Should-Include "bundles" $dir.Name)) { continue }
    $bundleOut = Join-Path $pluginsDir "bundles\$($dir.Name)"
    if (Test-Path $bundleOut) {
        Remove-Item -Recurse -Force -Path $bundleOut
    }
    New-Item -ItemType Directory -Force -Path $bundleOut | Out-Null

    foreach ($crate in (Get-SubDirectories (Join-Path $dir.FullName "effects"))) {
        Build-WasmCrate -CrateDir $crate.FullName -OutDir $bundleOut
    }

    $panelsSrc = Join-Path $dir.FullName "panels"
    if (Test-Path $panelsSrc) {
        $jsxFiles = @(Get-ChildItem -Path $panelsSrc -File | Where-Object { $_.Extension -in @(".jsx", ".js") })
        foreach ($f in $jsxFiles) {
            $dest = Join-Path $bundleOut $f.Name
            Copy-Item -Force -Path $f.FullName -Destination $dest
            $builtItems.Add([pscustomobject]@{
                Type   = "bundle-panel"
                Output = $dest.Substring($root.Length + 1)
                Bytes  = (Get-Item $dest).Length
                Sha256 = "-"
            })
        }
    }
}

if ($builtItems.Count -eq 0) {
    if ($Name) {
        throw "No plugin matching '$Name' (Type: '$Type') was found."
    }
    Write-Host "No plugins found to build yet. Scaffold one with .\tools\new-plugin.ps1." -ForegroundColor Yellow
    exit 0
}

Write-Host "`nStaged outputs in plugins/:" -ForegroundColor Green
$builtItems | Format-Table Type, Output, Bytes, Sha256 -AutoSize
