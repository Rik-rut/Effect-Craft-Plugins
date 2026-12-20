<#
.SYNOPSIS
    Validates a built WASM effect plug-in against a local file:// Plug-in Library catalog.
    Runs library.refresh, library.list, library.preview, and library.install in an isolated config dir.

.EXAMPLE
    .\tools\catalog-check.ps1 -Name glow-rings
    .\tools\catalog-check.ps1 -WasmPath .\plugins\effects\glow_rings.wasm
#>
[CmdletBinding()]
param(
    [string]$Name = "",
    [string]$WasmPath = ""
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot "common.ps1")

$root = Get-RepoRoot
if (-not $WasmPath) {
    if (-not $Name) {
        throw "Provide either -Name <slug> or -WasmPath <path-to-wasm>."
    }
    $crateIdent = $Name -replace '-', '_'
    $WasmPath = Join-Path $root "plugins\effects\$crateIdent.wasm"
}

if (-not (Test-Path $WasmPath -PathType Leaf)) {
    throw "WASM file not found: $WasmPath (run .\tools\build.ps1 first)."
}
$resolvedWasm = (Resolve-Path $WasmPath).Path
$size = (Get-Item $resolvedWasm).Length
$sha256 = Get-FileSha256Lower -Path $resolvedWasm

$cfg1 = New-IsolatedConfigDir
$cfg2 = New-IsolatedConfigDir
try {
    # Step 1: Load once in an isolated session to read manifest metadata (id, name, version, api).
    $loadResult = Invoke-EffectCraftCommands -ConfigDir $cfg1 -Empty -Commands @(
        @{ command = "effect.plugins.load"; params = @{ path = $resolvedWasm } }
    )
    $meta = $null
    if ($loadResult -is [System.Array]) {
        $first = $loadResult[0]
        $meta = if ($first.PSObject.Properties['result']) { $first.result } else { $first }
    } elseif ($loadResult.PSObject.Properties['result']) {
        $meta = $loadResult.result
    } else {
        $meta = $loadResult
    }

    # effect.plugins.load returns { loaded: [ { id, name, category, version, api, params } ], errors: [] }
    # or a direct object depending on version; handle both cleanly.
    $effectObj = $null
    if ($meta -and $meta.PSObject.Properties['loaded'] -and $meta.loaded.Count -gt 0) {
        $effectObj = $meta.loaded[0]
    } elseif ($meta -and $meta.PSObject.Properties['id']) {
        $effectObj = $meta
    }
    if (-not $effectObj -or -not $effectObj.id) {
        throw "effect.plugins.load did not return effect metadata. Output: $($loadResult | ConvertTo-Json -Depth 8 -Compress)"
    }

    $effectId = [string]$effectObj.id
    $effectName = [string]$effectObj.name
    $effectVer = if ($effectObj.version -and ([string]$effectObj.version -match '^[0-9]+(\.[0-9]+)*$')) { [string]$effectObj.version } else { "0.1.0" }
    $effectApi = if ($effectObj.api) { [int]$effectObj.api } else { 1 }

    # Step 2: Build a local file:// Plug-in Library catalog in $cfg2 (clean session, no pre-loaded effect).
    $wasmUrl = ConvertTo-FileUrl -Path $resolvedWasm
    $catalogPath = Join-Path $cfg2 "index.json"
    $catalogObj = @{
        schema = 1
        packages = @(
            @{
                id          = $effectId
                name        = $effectName
                author      = "Rik-rut"
                description = "Local catalog validation entry for $effectName."
                license     = "MIT OR Apache-2.0"
                versions    = @(
                    @{
                        version = $effectVer
                        api     = $effectApi
                        url     = $wasmUrl
                        sha256  = $sha256
                        size    = $size
                        effects = @($effectId)
                    }
                )
            }
        )
    }
    Write-Utf8NoBom -Path $catalogPath -Content ($catalogObj | ConvertTo-Json -Depth 12)
    $catalogUrl = ConvertTo-FileUrl -Path $catalogPath

    $libResults = Invoke-EffectCraftCommands -ConfigDir $cfg2 -Empty -Commands @(
        @{ command = "library.refresh"; params = @{ catalog = $catalogUrl; wait = $true } },
        @{ command = "library.list";    params = @{} },
        @{ command = "library.preview"; params = @{ id = $effectId; wait = $true } },
        @{ command = "library.install"; params = @{ id = $effectId; wait = $true } }
    )

    # Extract preview result (index 2) if available.
    $previewObj = $null
    if ($libResults -is [System.Array] -and $libResults.Count -ge 3) {
        $pStep = $libResults[2]
        $previewObj = if ($pStep.PSObject.Properties['result']) { $pStep.result } else { $pStep }
    }

    Write-Host "Catalog check PASSED: $effectId ($effectName v$effectVer)" -ForegroundColor Green
    Write-Host "  WASM:   $resolvedWasm"
    Write-Host "  Size:   $size bytes"
    Write-Host "  SHA256: $sha256"

    if ($previewObj) {
        $changes = if ($previewObj.PSObject.Properties['changes']) { $previewObj.changes } else { $null }
        $animated = if ($previewObj.PSObject.Properties['animated']) { $previewObj.animated } else { $null }
        Write-Host "  Preview: changes=$changes, animated=$animated"
        if ($changes -eq $false) {
            Write-Warning "library.preview reported changes=false! Default parameters should visibly alter the 320x180 sample frame."
        }
    }
} finally {
    Remove-IsolatedConfigDir -Dir $cfg1
    Remove-IsolatedConfigDir -Dir $cfg2
}
