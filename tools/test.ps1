<#
.SYNOPSIS
    Runs automated tests for plugins against cargo test and effectcraft-cli.exe
    inside isolated EFFECTCRAFT_CONFIG_DIR directories.

.EXAMPLE
    .\tools\test.ps1
    .\tools\test.ps1 -Name glow-rings
    .\tools\test.ps1 -Type effects -SkipBuild
#>
[CmdletBinding()]
param(
    [string]$Name = "",

    [ValidateSet("all", "effects", "panels", "scripts", "presets", "bundles", "apps")]
    [string]$Type = "all",

    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot "common.ps1")

$root = Get-RepoRoot
$pluginsDir = Join-Path $root "plugins"

if (-not $SkipBuild) {
    & (Join-Path $PSScriptRoot "build.ps1") -Name $Name -Type $Type
}

function Should-Include {
    param([string]$FolderType, [string]$Slug)
    if ($Type -ne "all" -and $Type -ne $FolderType) { return $false }
    if ($Name -and $Slug -ne $Name) { return $false }
    return $true
}

function Test-RustCrateUnits {
    param([string]$CrateDir)
    Write-Host "  [cargo test] $CrateDir" -ForegroundColor DarkCyan
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        Push-Location $CrateDir
        & cargo test
        $code = $LASTEXITCODE
    } finally {
        Pop-Location
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        throw "cargo test failed in $CrateDir (exit $code)"
    }
}

$tested = 0

# 1. WASM Effects
foreach ($dir in (Get-SubDirectories (Join-Path $root "effects"))) {
    if (-not (Should-Include "effects" $dir.Name)) { continue }
    Write-Host "== Testing WASM effect: $($dir.Name)" -ForegroundColor Cyan
    Test-RustCrateUnits -CrateDir $dir.FullName

    $crateIdent = $dir.Name -replace '-', '_'
    $wasmPath = Join-Path $pluginsDir "effects\$crateIdent.wasm"
    & (Join-Path $PSScriptRoot "catalog-check.ps1") -WasmPath $wasmPath
    $tested++
}

# 2. ScriptUI Panels
foreach ($dir in (Get-SubDirectories (Join-Path $root "panels"))) {
    if (-not (Should-Include "panels" $dir.Name)) { continue }
    Write-Host "== Testing ScriptUI panel: $($dir.Name)" -ForegroundColor Cyan
    $files = @(Get-ChildItem -Path $dir.FullName -File | Where-Object { $_.Extension -in @(".jsx", ".js") })
    if ($files.Count -eq 0) { throw "No .jsx/.js files in $($dir.FullName)" }
    foreach ($f in $files) {
        $staged = Join-Path $pluginsDir "panels\$($f.Name)"
        if (-not (Test-Path $staged)) { throw "Missing staged panel: $staged" }
        $cfg = New-IsolatedConfigDir
        try {
            $out = Invoke-EffectCraftScript -ScriptPath $staged -ConfigDir $cfg
            Write-Host "  [effectcraft-cli script] OK: $($f.Name)" -ForegroundColor Green
            if ($out.Trim()) { Write-Host "    $($out.Trim())" }
        } finally {
            Remove-IsolatedConfigDir -Dir $cfg
        }
    }
    $tested++
}

# 3. Scripts
foreach ($dir in (Get-SubDirectories (Join-Path $root "scripts"))) {
    if (-not (Should-Include "scripts" $dir.Name)) { continue }
    Write-Host "== Testing script: $($dir.Name)" -ForegroundColor Cyan
    $files = @(Get-ChildItem -Path $dir.FullName -File | Where-Object { $_.Extension -in @(".jsx", ".js") })
    if ($files.Count -eq 0) { throw "No .jsx/.js files in $($dir.FullName)" }
    foreach ($f in $files) {
        $staged = Join-Path $pluginsDir "scripts\$($f.Name)"
        if (-not (Test-Path $staged)) { throw "Missing staged script: $staged" }
        $cfg = New-IsolatedConfigDir
        try {
            $out = Invoke-EffectCraftScript -ScriptPath $staged -ConfigDir $cfg
            Write-Host "  [effectcraft-cli script] OK: $($f.Name)" -ForegroundColor Green
            if ($out.Trim()) { Write-Host "    $($out.Trim())" }
        } finally {
            Remove-IsolatedConfigDir -Dir $cfg
        }
    }
    $tested++
}

# 4. Animation Presets (.ecpreset)
foreach ($dir in (Get-SubDirectories (Join-Path $root "presets"))) {
    if (-not (Should-Include "presets" $dir.Name)) { continue }
    Write-Host "== Testing animation preset: $($dir.Name)" -ForegroundColor Cyan
    $files = @(Get-ChildItem -Path $dir.FullName -File -Filter "*.ecpreset")
    if ($files.Count -eq 0) { throw "No .ecpreset files in $($dir.FullName)" }
    foreach ($f in $files) {
        $staged = Join-Path $pluginsDir "presets\$($f.Name)"
        if (-not (Test-Path $staged)) { throw "Missing staged preset: $staged" }

        $json = (Get-Content -Raw -Path $staged) | ConvertFrom-Json
        if ([int]$json.effectcraftAnimationPreset -ne 4) {
            throw "Preset '$($f.Name)' must declare effectcraftAnimationPreset: 4 (found: $($json.effectcraftAnimationPreset))"
        }

        $cfg = New-IsolatedConfigDir
        try {
            $res = Invoke-EffectCraftCommands -ConfigDir $cfg -Empty -Commands @(
                @{ command = "comp.new";        params = @{ name = "TestComp"; width = 320; height = 180; frameRate = 30; duration = 2 } },
                @{ command = "layer.newSolid";  params = @{ name = "TestSolid"; color = "#ff8844" } },
                @{ command = "anim.applyPreset"; params = @{ path = $staged } }
            )
            Write-Host "  [anim.applyPreset] OK: $($f.Name)" -ForegroundColor Green
        } finally {
            Remove-IsolatedConfigDir -Dir $cfg
        }
    }
    $tested++
}

# 5. Bundles
foreach ($dir in (Get-SubDirectories (Join-Path $root "bundles"))) {
    if (-not (Should-Include "bundles" $dir.Name)) { continue }
    Write-Host "== Testing bundle: $($dir.Name)" -ForegroundColor Cyan

    foreach ($crate in (Get-SubDirectories (Join-Path $dir.FullName "effects"))) {
        Test-RustCrateUnits -CrateDir $crate.FullName
    }

    $bundleDir = Join-Path $pluginsDir "bundles\$($dir.Name)"
    if (-not (Test-Path $bundleDir)) { throw "Missing staged bundle folder: $bundleDir" }

    foreach ($wasm in @(Get-ChildItem -Path $bundleDir -File -Filter "*.wasm")) {
        & (Join-Path $PSScriptRoot "catalog-check.ps1") -WasmPath $wasm.FullName
    }

    $cfg = New-IsolatedConfigDir
    try {
        # Note: in EffectCraft v0.27.x, headless effectcraft-cli has no Session.config for
        # effect.plugins.install (which works in desktop / --bridge); verify folder loading via
        # effect.plugins.load and each bundled panel via effectcraft-cli script.
        $res = Invoke-EffectCraftCommands -ConfigDir $cfg -Empty -Commands @(
            @{ command = "effect.plugins.load"; params = @{ folder = $bundleDir } }
        )
        $step = if ($res -is [System.Array]) { $res[0] } else { $res }
        $body = if ($step -and $step.PSObject.Properties['result']) { $step.result } else { $step }
        if ($body -and $body.PSObject.Properties['errors'] -and $body.errors.Count -gt 0) {
            throw "Bundle folder load reported errors: $($body.errors | ConvertTo-Json -Compress)"
        }
        Write-Host "  [effect.plugins.load folder] OK: $($dir.Name)" -ForegroundColor Green

        foreach ($jsx in @(Get-ChildItem -Path $bundleDir -File | Where-Object { $_.Extension -in @(".jsx", ".js") })) {
            $out = Invoke-EffectCraftScript -ScriptPath $jsx.FullName -ConfigDir $cfg
            Write-Host "  [effectcraft-cli script] OK: $($jsx.Name)" -ForegroundColor Green
            if ($out.Trim()) { Write-Host "    $($out.Trim())" }
        }
    } finally {
        Remove-IsolatedConfigDir -Dir $cfg
    }
    $tested++
}

# 6. Native Companion Apps & Installers (apps/<slug>/)
foreach ($dir in (Get-SubDirectories (Join-Path $root "apps"))) {
    if (-not (Should-Include "apps" $dir.Name)) { continue }
    Write-Host "== Testing native companion app: $($dir.Name)" -ForegroundColor Cyan
    Test-RustCrateUnits -CrateDir $dir.FullName

    $appOut = Join-Path $pluginsDir "apps\$($dir.Name)"
    $bridgeDir = Join-Path $dir.FullName "bridge"
    if (Test-Path $bridgeDir) {
        foreach ($f in @(Get-ChildItem -Path $bridgeDir -File | Where-Object { $_.Extension -in @(".jsx", ".js") })) {
            $staged = Join-Path $appOut $f.Name
            if (-not (Test-Path $staged)) { throw "Missing staged bridge script: $staged" }
            $cfg = New-IsolatedConfigDir
            try {
                $out = Invoke-EffectCraftScript -ScriptPath $staged -ConfigDir $cfg
                Write-Host "  [effectcraft-cli script bridge] OK: $($f.Name)" -ForegroundColor Green
                if ($out.Trim()) { Write-Host "    $($out.Trim())" }
            } finally {
                Remove-IsolatedConfigDir -Dir $cfg
            }
        }
    }
    $tested++
}

if ($tested -eq 0) {
    Write-Host "No plugins matched for testing." -ForegroundColor Yellow
} else {
    Write-Host "`nAll $tested plugin target(s) passed verification." -ForegroundColor Green
}
