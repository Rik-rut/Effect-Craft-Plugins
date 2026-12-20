<#
.SYNOPSIS
    Scaffolds a new EffectCraft plugin or extension from templates/.

.EXAMPLE
    .\tools\new-plugin.ps1 -Type wasm-abi1 -Slug glow-rings -Name "Glow Rings" -Category "Stylize"
    .\tools\new-plugin.ps1 -Type wasm-abi2 -Slug echo-trails -Name "Echo Trails" -Category "Time"
    .\tools\new-plugin.ps1 -Type panel     -Slug layer-stagger -Name "Layer Stagger"
    .\tools\new-plugin.ps1 -Type script    -Slug clean-names -Name "Clean Names"
    .\tools\new-plugin.ps1 -Type preset    -Slug fade-in-smooth -Name "Fade In Smooth"
    .\tools\new-plugin.ps1 -Type bundle    -Slug retro-suite -Name "Retro Suite" -Category "Stylize"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet("wasm-abi1", "wasm-abi2", "panel", "script", "preset", "bundle")]
    [string]$Type,

    [Parameter(Mandatory = $true)]
    [string]$Slug,

    [Parameter(Mandatory = $true)]
    [string]$Name,

    [string]$Category = "Stylize",
    [string]$Description = "",
    [string]$Author = "Rik-rut"
)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot "common.ps1")

if ($Slug -notmatch '^[a-z0-9][a-z0-9-]*$') {
    throw "Slug '$Slug' must be lowercase kebab-case (e.g. 'glow-rings')."
}
if (-not $Name.Trim()) {
    throw "Name cannot be empty."
}
if (-not $Description.Trim()) {
    $Description = "$Name extension for EffectCraft."
}

$root = Get-RepoRoot
$templatesDir = Join-Path $root "templates"
$crateIdent = $Slug -replace '-', '_'
$effectId = "io.github.rik-rut.$Slug"

$tokens = @{
    "__SLUG__"        = $Slug
    "__CRATE_IDENT__" = $crateIdent
    "__ID__"          = $effectId
    "__NAME__"        = $Name
    "__CATEGORY__"    = $Category
    "__DESCRIPTION__" = $Description
    "__AUTHOR__"      = $Author
}

function Copy-TemplateTree {
    param(
        [string]$SourceDir,
        [string]$DestDir,
        [hashtable]$TokenMap
    )
    if (Test-Path $DestDir) {
        throw "Destination already exists: $DestDir"
    }
    New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
    $files = Get-ChildItem -Path $SourceDir -Recurse -File
    foreach ($f in $files) {
        $rel = $f.FullName.Substring($SourceDir.Length).TrimStart('\', '/')
        $relReplaced = $rel
        foreach ($k in $TokenMap.Keys) {
            $relReplaced = $relReplaced.Replace($k, $TokenMap[$k])
        }
        $targetPath = Join-Path $DestDir $relReplaced
        $content = [System.IO.File]::ReadAllText($f.FullName, [System.Text.Encoding]::UTF8)
        foreach ($k in $TokenMap.Keys) {
            $content = $content.Replace($k, $TokenMap[$k])
        }
        Write-Utf8NoBom -Path $targetPath -Content $content
    }
}

switch ($Type) {
    "wasm-abi1" {
        $dest = Join-Path $root "effects\$Slug"
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "wasm-abi1") -DestDir $dest -TokenMap $tokens
    }
    "wasm-abi2" {
        $dest = Join-Path $root "effects\$Slug"
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "wasm-abi2") -DestDir $dest -TokenMap $tokens
    }
    "panel" {
        $dest = Join-Path $root "panels\$Slug"
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "scriptui-panel") -DestDir $dest -TokenMap $tokens
    }
    "script" {
        $dest = Join-Path $root "scripts\$Slug"
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "script") -DestDir $dest -TokenMap $tokens
    }
    "preset" {
        $dest = Join-Path $root "presets\$Slug"
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "preset") -DestDir $dest -TokenMap $tokens
    }
    "bundle" {
        $dest = Join-Path $root "bundles\$Slug"
        if (Test-Path $dest) {
            throw "Destination already exists: $dest"
        }
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "wasm-abi1") -DestDir (Join-Path $dest "effects\$Slug") -TokenMap $tokens
        Copy-TemplateTree -SourceDir (Join-Path $templatesDir "scriptui-panel") -DestDir (Join-Path $dest "panels") -TokenMap $tokens
        Remove-Item -Force -Path (Join-Path $dest "panels\README.md") -ErrorAction SilentlyContinue

        $bundleReadme = @"
# $Name (Bundle)

$Description

- **Effect ID:** ``$effectId``
- **Type:** Bundle (WASM effect + ScriptUI panel)
- **Author:** ``$Author``
- **License:** ``MIT OR Apache-2.0``

## Build & Test

``````powershell
.\tools\build.ps1 -Name $Slug
.\tools\test.ps1 -Name $Slug
.\tools\install-local.ps1 -Name $Slug
``````

Built flat bundle folder: ``plugins\bundles\$Slug\`` (ready for ``effect.plugins.install``).
"@
        Write-Utf8NoBom -Path (Join-Path $dest "README.md") -Content $bundleReadme
    }
}

Write-Host "Scaffolded $Type plugin at: $dest" -ForegroundColor Green
Write-Host "Next steps:"
Write-Host "  .\tools\build.ps1 -Name $Slug"
Write-Host "  .\tools\test.ps1  -Name $Slug"
