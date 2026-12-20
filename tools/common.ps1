# Shared helpers for EffectCraft Plugins Collection PowerShell tools.
# Compatible with Windows PowerShell 5.1+ and PowerShell 7+.

Set-StrictMode -Version Latest

function Get-RepoRoot {
    return (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
}

function Write-Utf8NoBom {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Content
    )
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    $enc = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Content, $enc)
}

function Get-FileSha256Lower {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -Path $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function ConvertTo-FileUrl {
    param([Parameter(Mandatory = $true)][string]$Path)
    $full = (Resolve-Path $Path).Path
    $slash = $full -replace '\\', '/'
    # Percent-encode characters EffectCraft's file:// parser rejects (spaces, #, ?, %).
    $encoded = $slash -replace '%', '%25' -replace ' ', '%20' -replace '#', '%23' -replace '\?', '%3F'
    if ($encoded.StartsWith('/')) {
        return "file://$encoded"
    }
    return "file:///$encoded"
}

function Resolve-EffectCraftCli {
    $candidates = @()
    if ($env:EFFECTCRAFT_CLI) {
        $candidates += $env:EFFECTCRAFT_CLI
    }
    $candidates += "C:\Program Files\ArtCraft\EffectCraft\effectcraft-cli.exe"
    if ($env:LOCALAPPDATA) {
        $candidates += (Join-Path $env:LOCALAPPDATA "Programs\ArtCraft\EffectCraft\effectcraft-cli.exe")
    }
    $cmd = Get-Command "effectcraft-cli" -ErrorAction SilentlyContinue
    if ($cmd) {
        $candidates += $cmd.Source
    }

    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c -PathType Leaf)) {
            return (Resolve-Path $c).Path
        }
    }

    throw "Could not find effectcraft-cli.exe. Install EffectCraft or set `$env:EFFECTCRAFT_CLI to its full path."
}

function Assert-WasmTarget {
    if (-not (Get-Command "rustup" -ErrorAction SilentlyContinue)) {
        throw "rustup was not found on PATH. Install Rust from https://rustup.rs/."
    }
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $targets = & rustup target list --installed 2>&1
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        throw "Failed to query installed rustup targets: $($targets -join "`n")"
    }
    if (-not ($targets -contains "wasm32-unknown-unknown")) {
        throw "Rust target 'wasm32-unknown-unknown' is not installed. Run: rustup target add wasm32-unknown-unknown"
    }
}

function New-IsolatedConfigDir {
    $root = Get-RepoRoot
    $base = Join-Path $root ".ec-test-config"
    $dir = Join-Path $base ([Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    return $dir
}

function Remove-IsolatedConfigDir {
    param([string]$Dir)
    if ($Dir -and (Test-Path $Dir)) {
        Remove-Item -Recurse -Force -Path $Dir -ErrorAction SilentlyContinue
    }
    $base = Join-Path (Get-RepoRoot) ".ec-test-config"
    if ((Test-Path $base) -and -not (Get-ChildItem -Path $base -Force -ErrorAction SilentlyContinue)) {
        Remove-Item -Force -Path $base -ErrorAction SilentlyContinue
    }
}

function Invoke-EffectCraftCommands {
    param(
        [Parameter(Mandatory = $true)][object[]]$Commands,
        [Parameter(Mandatory = $true)][string]$ConfigDir,
        [switch]$Empty,
        [string]$ProjectPath
    )

    $cli = Resolve-EffectCraftCli
    $cmdFile = Join-Path $ConfigDir ("commands-" + [Guid]::NewGuid().ToString("N") + ".jsonl")

    # Write JSON Lines (one command per line) to avoid PowerShell 5.1 native-argument quoting issues.
    $lines = New-Object System.Collections.Generic.List[string]
    foreach ($c in $Commands) {
        $lines.Add(($c | ConvertTo-Json -Depth 12 -Compress))
    }
    Write-Utf8NoBom -Path $cmdFile -Content ($lines -join "`n")

    $argsList = @("run", "--commands", $cmdFile, "--json")
    if ($ProjectPath) {
        $argsList += @("--project", $ProjectPath)
    } elseif ($Empty) {
        $argsList += "--empty"
    }

    $oldCfg = $env:EFFECTCRAFT_CONFIG_DIR
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $env:EFFECTCRAFT_CONFIG_DIR = $ConfigDir
        $rawOut = & $cli @argsList 2>&1
        $exitCode = $LASTEXITCODE
    } finally {
        if ($null -eq $oldCfg) {
            Remove-Item Env:EFFECTCRAFT_CONFIG_DIR -ErrorAction SilentlyContinue
        } else {
            $env:EFFECTCRAFT_CONFIG_DIR = $oldCfg
        }
        $ErrorActionPreference = $prevPref
        Remove-Item -Force -Path $cmdFile -ErrorAction SilentlyContinue
    }

    $text = ($rawOut | ForEach-Object { $_.ToString() }) -join "`n"
    if ($exitCode -ne 0) {
        throw "effectcraft-cli failed (exit $exitCode):`n$text"
    }

    $trimmed = $text.Trim()
    if (-not $trimmed) {
        return $null
    }
    try {
        return ($trimmed | ConvertFrom-Json)
    } catch {
        # Fallback: try parsing line-by-line JSON objects if output is NDJSON.
        $parsed = @()
        foreach ($line in ($trimmed -split "`r?`n")) {
            $l = $line.Trim()
            if ($l.StartsWith("{") -or $l.StartsWith("[")) {
                try {
                    $parsed += ($l | ConvertFrom-Json)
                } catch {
                    # Ignore non-JSON diagnostic lines when exit code was 0.
                }
            }
        }
        if ($parsed.Count -gt 0) {
            return $parsed
        }
        return $trimmed
    }
}

function Invoke-EffectCraftScript {
    param(
        [Parameter(Mandatory = $true)][string]$ScriptPath,
        [Parameter(Mandatory = $true)][string]$ConfigDir
    )

    $cli = Resolve-EffectCraftCli
    $oldCfg = $env:EFFECTCRAFT_CONFIG_DIR
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $env:EFFECTCRAFT_CONFIG_DIR = $ConfigDir
        $rawOut = & $cli "script" $ScriptPath "--empty" 2>&1
        $exitCode = $LASTEXITCODE
    } finally {
        if ($null -eq $oldCfg) {
            Remove-Item Env:EFFECTCRAFT_CONFIG_DIR -ErrorAction SilentlyContinue
        } else {
            $env:EFFECTCRAFT_CONFIG_DIR = $oldCfg
        }
        $ErrorActionPreference = $prevPref
    }

    $text = ($rawOut | ForEach-Object { $_.ToString() }) -join "`n"
    if ($exitCode -ne 0) {
        throw "effectcraft-cli script failed (exit $exitCode) for '$ScriptPath':`n$text"
    }
    return $text
}

function Get-SubDirectories {
    param([string]$Path)
    if (-not (Test-Path $Path)) {
        return @()
    }
    return @(Get-ChildItem -Path $Path -Directory | Sort-Object Name)
}
