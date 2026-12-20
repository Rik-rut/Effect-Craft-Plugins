# EffectCraft Plugins Collection

A collection of open-source plug-ins, ScriptUI panels, scripts, animation presets, and bundles for [EffectCraft](https://github.com/storytold/effectcraft) (targeting **v0.27.x** — Plug-in API v2, WebAssembly ABI 1–2, Animation Preset format 4).

- **Author:** [Rik-rut](https://github.com/Rik-rut)
- **License:** `MIT OR Apache-2.0`
- **Plugin ID Namespace:** `io.github.rik-rut.<slug>`

---

## Included Plugins

| Name | Type | Source | Output | Summary |
|---|---|---|---|---|
| **Quick Launcher** | Companion App & Installer (`.exe`) | [apps/quick-launcher/](apps/quick-launcher/) | `plugins/apps/quick-launcher/QuickLauncher-Setup.exe` | Native Windows cursor-positioned overlay launcher (`Ctrl+Space` scoped to EffectCraft) with instant keyboard search, arrow/Enter navigation, click-outside close, favorites, aliases, preset saving, and quick frame export. |

---

## Repository Layout

```text
├── AGENTS.md        # Authoritative playbook for AI agents building plugins in this repo
├── effects/         # Standalone Rust WebAssembly effect plug-ins (ABI 1 & ABI 2)
├── panels/          # Dockable ScriptUI panels (.jsx)
├── scripts/         # One-shot / Startup / Shutdown scripts (.jsx)
├── presets/         # Animation presets (.ecpreset, format 4 JSON)
├── bundles/         # Multi-part plugins combining .wasm effects + .jsx ScriptUI panels
├── helpers/         # Reserved for future API 2 native external effect helpers
├── templates/       # Verified starter templates used by tools/new-plugin.ps1
├── tools/           # Windows PowerShell build, test, catalog-check, and install scripts
└── plugins/         # Staged final deliverables (built locally via tools/build.ps1)
```

---

## Prerequisites (Developers)

- **Rust** (`stable` 1.95+) with the WebAssembly target:
  ```powershell
  rustup target add wasm32-unknown-unknown
  ```
- **EffectCraft Desktop & CLI** (v0.27.x). Scripts auto-detect `C:\Program Files\ArtCraft\EffectCraft\effectcraft-cli.exe` (or override via `$env:EFFECTCRAFT_CLI`).

---

## Developer Workflow (Windows PowerShell)

```powershell
# 1. Scaffold a new plugin (types: wasm-abi1, wasm-abi2, panel, script, preset, bundle)
.\tools\new-plugin.ps1 -Type wasm-abi1 -Slug my-effect -Name "My Effect" -Category "Stylize"

# 2. Build and stage all plugins into plugins/ (or pass -Name <slug>)
.\tools\build.ps1

# 3. Run unit tests + automated verification against effectcraft-cli.exe
.\tools\test.ps1

# 4. Validate a WASM effect against a local Plug-in Library catalog (preview + install + SHA-256)
.\tools\catalog-check.ps1 -Name my-effect

# 5. Install staged outputs from plugins/ into your local EffectCraft directories
.\tools\install-local.ps1
```

---

## Installing Plugins (End Users)

Download artifacts from the repository's **GitHub Releases** (or build them locally into `plugins/`):

| Artifact | How to Install in EffectCraft |
|---|---|
| **WASM Effect (`.wasm`)** | `Effect ▸ Install Effect Plug-in…` (or copy to `%APPDATA%\EffectCraft\Plug-ins\`), or install from `Settings ▸ Plug-in Library` once published. |
| **ScriptUI Panel (`.jsx`)** | `File ▸ Scripts ▸ Install ScriptUI Panel…` (or copy to `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels\`), then open from the bottom of the `Window` menu. |
| **Script (`.jsx`)** | `File ▸ Scripts ▸ Install Script File…` (or copy to `%APPDATA%\EffectCraft\Scripts\`), then run from `File ▸ Scripts`. |
| **Animation Preset (`.ecpreset`)** | Copy to `~/Documents/EffectCraft/User Presets\` (or `$env:EC_PRESETS_DIR`), then apply from **Effects & Presets**. |
| **Bundle Folder** | Run `effect.plugins.install {"folder": "<path>"}` via CLI/MCP, or copy its `.wasm` files to `Plug-ins\` and `.jsx` files to `Scripts\ScriptUI Panels\`. |

See [plugins/README.md](plugins/README.md) for full platform paths (Windows, macOS, Linux).
