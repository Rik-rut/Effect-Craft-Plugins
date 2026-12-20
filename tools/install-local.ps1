<#
.SYNOPSIS
    Installs staged plugins from plugins/ into your local EffectCraft desktop folders.
    Refuses to overwrite existing files unless -Force is specified.

.EXAMPLE
    .\tools\install-local.ps1
    .\tools\install-local.ps1 -Name glow-rings -Force
#>
[CmdletBinding()]
param(
    [string]$Name = "",

    [ValidateSet("all", "effects", "panels", "scripts", "presets", "bundles")]
    [string]$Type = "all",

    [switch]$Force
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot "common.ps1")

$root = Get-RepoRoot
$pluginsDir = Join-Path $root "plugins"

$settingsRoot = if ($env:EFFECTCRAFT_CONFIG_DIR) {
    $env:EFFECTCRAFT_CONFIG_DIR
} else {
    Join-Path $env:APPDATA "EffectCraft"
}
$presetsRoot = if ($env:EC_PRESETS_DIR) {
    $env:EC_PRESETS_DIR
} else {
    Join-Path ([Environment]::GetFolderPath("MyDocuments")) "EffectCraft\User Presets"
}

$destEffects = Join-Path $settingsRoot "Plug-ins"
$destPanels  = Join-Path $settingsRoot "Scripts\ScriptUI Panels"
$destScripts = Join-Path $settingsRoot "Scripts"

$installed = 0

function Copy-SafeInstall {
    param(
        [string]$Source,
        [string]$DestDir
    )
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    $leaf = Split-Path -Leaf $Source
    $target = Join-Path $DestDir $leaf
    if ((Test-Path $target) -and -not $Force) {
        throw "Already installed: $target (pass -Force to overwrite, or delete it first)."
    }
    Copy-Item -Force -Path $Source -Destination $target
    Write-Host "Installed: $target" -ForegroundColor Green
    $script:installed++
}

function Should-Include {
    param([string]$FolderType, [string]$Slug)
    if ($Type -ne "all" -and $Type -ne $FolderType) { return $false }
    if ($Name -and $Slug -ne $Name) { return $false }
    return $true
}

# Effects
foreach ($dir in (Get-SubDirectories (Join-Path $root "effects"))) {
    if (-not (Should-Include "effects" $dir.Name)) { continue }
    $crateIdent = $dir.Name -replace '-', '_'
    $src = Join-Path $pluginsDir "effects\$crateIdent.wasm"
    if (-not (Test-Path $src)) { throw "Not built yet: $src (run .\tools\build.ps1)" }
    Copy-SafeInstall -Source $src -DestDir $destEffects
}

# Panels
foreach ($dir in (Get-SubDirectories (Join-Path $root "panels"))) {
    if (-not (Should-Include "panels" $dir.Name)) { continue }
    foreach ($f in @(Get-ChildItem -Path $dir.FullName -File | Where-Object { $_.Extension -in @(".jsx", ".js") })) {
        $src = Join-Path $pluginsDir "panels\$($f.Name)"
        if (-not (Test-Path $src)) { throw "Not staged yet: $src (run .\tools\build.ps1)" }
        Copy-SafeInstall -Source $src -DestDir $destPanels
    }
}

# Scripts
foreach ($dir in (Get-SubDirectories (Join-Path $root "scripts"))) {
    if (-not (Should-Include "scripts" $dir.Name)) { continue }
    foreach ($f in @(Get-ChildItem -Path $dir.FullName -File | Where-Object { $_.Extension -in @(".jsx", ".js") })) {
        $src = Join-Path $pluginsDir "scripts\$($f.Name)"
        if (-not (Test-Path $src)) { throw "Not staged yet: $src (run .\tools\build.ps1)" }
        Copy-SafeInstall -Source $src -DestDir $destScripts
    }
}

# Presets
foreach ($dir in (Get-SubDirectories (Join-Path $root "presets"))) {
    if (-not (Should-Include "presets" $dir.Name)) { continue }
    foreach ($f in @(Get-ChildItem -Path $dir.FullName -File -Filter "*.ecpreset")) {
        $src = Join-Path $pluginsDir "presets\$($f.Name)"
        if (-not (Test-Path $src)) { throw "Not staged yet: $src (run .\tools\build.ps1)" }
        Copy-SafeInstall -Source $src -DestDir $presetsRoot
    }
}

# Bundles
foreach ($dir in (Get-SubDirectories (Join-Path $root "bundles"))) {
    if (-not (Should-Include "bundles" $dir.Name)) { continue }
    $bundleDir = Join-Path $pluginsDir "bundles\$($dir.Name)"
    if (-not (Test-Path $bundleDir)) { throw "Not built yet: $bundleDir (run .\tools\build.ps1)" }
    foreach ($f in @(Get-ChildItem -Path $bundleDir -File -Filter "*.wasm")) {
        Copy-SafeInstall -Source $f.FullName -DestDir $destEffects
    }
    foreach ($f in @(Get-ChildItem -Path $bundleDir -File | Where-Object { $_.Extension -in @(".jsx", ".js") })) {
        Copy-SafeInstall -Source $f.FullName -DestDir $destPanels
    }
}

if ($installed -eq 0) {
    Write-Host "Nothing installed (no matching built plugins found)." -ForegroundColor Yellow
} else {
    Write-Host "`nInstalled $installed file(s). Restart EffectCraft if replacing already-loaded WASM effects." -ForegroundColor Cyan
}
