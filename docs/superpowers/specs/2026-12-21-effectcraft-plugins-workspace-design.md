# EffectCraft Plugins Collection — Workspace, Tooling & `AGENTS.md` Design Spec

**Date:** 2026-12-21  
**Author / Owner:** Rik-rut (`https://github.com/Rik-rut`)  
**Target EffectCraft Build:** v0.27.x (installed CLI v0.27.0, reference checkout v0.27.1; Plug-in API v2, WebAssembly ABI 1–2, Animation Preset format 4)  
**Default License:** `MIT OR Apache-2.0`

---

## 1. Goals & Scope

Establish a clean, reproducible, multi-plugin repository for creating, testing, and packaging EffectCraft plugins and extensions, plus an authoritative root `AGENTS.md` guide so AI agents can author valid extensions without guesswork.

### In Scope
1. **Repository & folder layout** separating plugin source code by EffectCraft extension type (`effects/`, `panels/`, `scripts/`, `presets/`, `bundles/`, plus reserved `helpers/`) and staging all final deliverables into `plugins/`.
2. **Root `AGENTS.md`** documenting the exact EffectCraft v0.27.x extension contracts, sandbox/ABI rules, pitfalls, clean-room standards, verification workflow, and Plug-in Library release checklist.
3. **Starter templates (`templates/`)** for WASM ABI 1, WASM ABI 2, ScriptUI panels, scripts, and v4 `.ecpreset` animation presets.
4. **Windows PowerShell automation (`tools/`)** for scaffolding, building/staging into `plugins/`, automated verification via `effectcraft-cli.exe`, local Plug-in Library catalog validation (`library.preview` / `library.install`), and local installation into the user's EffectCraft directories.
5. **Repo hygiene**: `.gitignore` (excluding the local `effectcraft/` reference clone, Rust `target/`, temp test directories, and built binaries in `plugins/`), root `README.md`, `plugins/README.md`, `helpers/README.md`, `LICENSE-MIT`, and `LICENSE-APACHE`.
6. **Local toolchain readiness**: ensuring `wasm32-unknown-unknown` is installed in `rustup` and verifying the full pipeline end-to-end against `C:\Program Files\ArtCraft\EffectCraft\effectcraft-cli.exe`.

### Out of Scope (for this setup phase)
- Authoring actual user-facing plugins (to be added in subsequent tasks once the workspace is ready).
- Building External Effect Helpers (`helpers/*.exe`); only a reserved directory and high-level guidance in `AGENTS.md` are included now.
- Creating GitHub Actions CI workflows or pushing to a remote repository (deferred until the user creates/links the remote repo).

---

## 2. Repository Structure

```text
Effect Craft Plugins/
├── AGENTS.md                        # Authoritative playbook for AI agents
├── README.md                        # Collection overview, build commands, end-user install guide
├── .gitignore                       # Excludes effectcraft/, target/, .ec-test-config/, built plugins/ outputs
├── LICENSE-MIT
├── LICENSE-APACHE
├── docs/
│   └── superpowers/specs/           # Design specs
├── effects/                         # Standalone Rust WASM effect plug-ins (ABI 1 & ABI 2)
│   └── <slug>/
│       ├── Cargo.toml               # Own [workspace], crate-type = ["cdylib"], panic = "abort"
│       ├── Cargo.lock               # Committed for reproducible Plug-in Library builds
│       ├── rust-toolchain.toml      # Pinned toolchain + wasm32-unknown-unknown target
│       ├── README.md
│       ├── catalog-entry.json       # Draft storytold/effectcraft-plugins package entry
│       └── src/lib.rs
├── panels/                          # ScriptUI dockable panels (.jsx)
│   └── <slug>/
│       ├── <Display Name>.jsx
│       └── README.md
├── scripts/                         # One-shot / Startup / Shutdown scripts (.jsx)
│   └── <slug>/
│       ├── <Display Name>.jsx
│       └── README.md
├── presets/                         # Animation presets (.ecpreset, format 4 JSON)
│   └── <slug>/
│       ├── <Display Name>.ecpreset
│       └── README.md
├── bundles/                         # Combined plugins (.wasm + .jsx panel in one installable folder)
│   └── <slug>/
│       ├── effects/<crate>/         # Optional Rust WASM crate(s)
│       ├── panels/<Name>.jsx        # Optional paired ScriptUI panel(s)
│       └── README.md
├── helpers/                         # Reserved for future API 2 external effect helpers
│   └── README.md
├── templates/                       # Verified starter templates used by tools/new-plugin.ps1
│   ├── wasm-abi1/
│   ├── wasm-abi2/
│   ├── scriptui-panel/
│   ├── script/
│   └── preset/
├── tools/                           # Windows PowerShell 5.1+ scripts
│   ├── common.ps1                   # Shared helpers (CLI discovery, isolated config dir, file:// URLs)
│   ├── new-plugin.ps1               # Scaffold a new plugin from templates/
│   ├── build.ps1                    # Compile/stage all or one plugin into plugins/
│   ├── test.ps1                     # Unit tests + effectcraft-cli verification
│   ├── catalog-check.ps1            # Local file:// Plug-in Library preview & install check
│   └── install-local.ps1            # Install built outputs to local EffectCraft folders
├── plugins/                         # Final deliverables (README.md committed; built files gitignored)
│   ├── README.md
│   ├── effects/                     #   *.wasm
│   ├── panels/                      #   *.jsx
│   ├── scripts/                     #   *.jsx
│   ├── presets/                     #   *.ecpreset
│   └── bundles/<slug>/              #   flat folder of *.wasm + *.jsx for effect.plugins.install
└── effectcraft/                     # Local gitignored EffectCraft reference repo (read-only)
```

### Naming & Identity Rules
- **Plugin folder slugs:** lowercase `kebab-case` (`[a-z0-9-]+`), e.g. `glow-rings`.
- **WASM crate name & artifact:** `Cargo.toml` `name = "<slug>"` produces `<slug_with_underscores>.wasm` copied to `plugins/effects/<slug_with_underscores>.wasm`.
- **Permanent reverse-domain IDs:** `io.github.rik-rut.<slug>`. Never starts with `ec.` (reserved for built-ins) and never changes after release.
- **Standalone WASM crates:** Each crate under `effects/<slug>/` (and `bundles/<slug>/effects/<crate>/`) declares its own `[workspace]` and commits its own `Cargo.lock` and `rust-toolchain.toml` (`channel = "1.98.1"`, `targets = ["wasm32-unknown-unknown"]`). This matches EffectCraft's Plug-in Library monorepo verification rule (`repo: https://github.com/Rik-rut/<repo>/tree/<tag>/effects/<slug>`).
- **`plugins/` Git policy:** Only `plugins/README.md` is tracked by Git; compiled `.wasm` and staged outputs under `plugins/effects/`, `plugins/panels/`, `plugins/scripts/`, `plugins/presets/`, and `plugins/bundles/` are gitignored and regenerated cleanly via `tools/build.ps1` (and attached to GitHub Releases on release).

---

## 3. Tooling Design (`tools/*.ps1`)

All scripts target **Windows PowerShell 5.1** (and work in PowerShell 7+), use `$ErrorActionPreference = 'Stop'`, and avoid external POSIX dependencies (`jq`, `bash`, `curl`).

### 3.1 `tools/common.ps1`
Shared helper functions dot-sourced by the other scripts:
- `Get-RepoRoot`: resolves the collection root directory.
- `Resolve-EffectCraftCli`: checks `$env:EFFECTCRAFT_CLI`, then `C:\Program Files\ArtCraft\EffectCraft\effectcraft-cli.exe`, then `$env:LOCALAPPDATA\Programs\ArtCraft\EffectCraft\effectcraft-cli.exe`, then `PATH`. Throws an actionable error if missing.
- `Assert-WasmTarget`: runs `rustup target list --installed` and fails with `rustup target add wasm32-unknown-unknown` if absent.
- `ConvertTo-FileUrl`: converts a Windows path (`E:\...`) to an EffectCraft-valid `file:///E:/...` URL with spaces percent-encoded as `%20` and forward slashes only (matching EffectCraft's strict URL parser in `publishing-plugins.md`).
- `New-IsolatedConfigDir` / `Remove-IsolatedConfigDir`: creates and cleans up temporary `EFFECTCRAFT_CONFIG_DIR` directories under `<repo>/.ec-test-config/<guid>` so tests never mutate `%APPDATA%\EffectCraft`.

### 3.2 `tools/new-plugin.ps1`
- Parameters: `-Type <wasm-abi1|wasm-abi2|panel|script|preset|bundle>`, `-Slug <kebab-case>`, `-Name <Display Name>`, optional `-Category <Effects & Presets category, default "Stylize">`, optional `-Description <string>`.
- Validates slug format (`^[a-z0-9][a-z0-9-]*$`), rejects collisions, copies the matching template from `templates/`, replaces template tokens (`__SLUG__`, `__CRATE_IDENT__`, `__ID__`, `__NAME__`, `__CATEGORY__`, `__DESCRIPTION__`, `__AUTHOR__`), and prints next steps.

### 3.3 `tools/build.ps1`
- Parameters: optional `-Name <slug>` (build a single plugin across any source folder), optional `-Type <all|effects|panels|scripts|presets|bundles>` (default `all`), optional `-Clean` (wipe staged outputs in `plugins/` first).
- Behavior:
  - `effects/*`: verifies `Cargo.toml`, builds `cargo build --release --target wasm32-unknown-unknown`, copies `target/wasm32-unknown-unknown/release/<crate>.wasm` → `plugins/effects/<crate>.wasm`.
  - `panels/*`: copies top-level `*.jsx` / `*.js` → `plugins/panels/`.
  - `scripts/*`: copies top-level `*.jsx` / `*.js` → `plugins/scripts/`.
  - `presets/*`: copies top-level `*.ecpreset` → `plugins/presets/`.
  - `bundles/*`: creates `plugins/bundles/<slug>/`, builds any `effects/*` crates into that flat bundle folder, and copies any `panels/*.jsx` into the same flat folder (matching `effect.plugins.install {"folder": ...}` which only installs top-level `.wasm` and `.jsx` files).
- Prints a summary table with output paths, byte sizes, and SHA-256 hashes for `.wasm` files.

### 3.4 `tools/test.ps1`
- Parameters: optional `-Name <slug>`, optional `-Type <all|effects|panels|scripts|presets|bundles>`, optional `-SkipBuild`.
- Runs `tools/build.ps1` unless `-SkipBuild` is set, then verifies each target inside a clean isolated `EFFECTCRAFT_CONFIG_DIR`:
  - **WASM effects:**
    1. `cargo test` in the crate folder (runs pure-Rust pixel unit tests on the host target).
    2. `effectcraft-cli exec effect.plugins.load '{"path":"..."}'` (proves valid WASM, zero imports, valid manifest, valid ABI exports).
    3. Invokes `tools/catalog-check.ps1` on the built `.wasm` (verifies `library.preview` succeeds, reports `changes` / `animated`, and `library.install` succeeds).
  - **Panels & Scripts:**
    - Runs `effectcraft-cli script <file>` against a minimal temporary `.ecproj` (or fresh project) and checks exit code / JSON error output.
  - **Presets:**
    - Parses JSON, verifies `effectcraftAnimationPreset == 4`, creates a throwaway comp + solid/text layer via `effectcraft-cli`, and executes `anim.applyPreset` against it.
  - **Bundles:**
    - Executes `effectcraft-cli exec effect.plugins.install '{"folder":"..."}'` in a fresh isolated config dir and asserts zero `errors`.
- Returns exit code `0` only if every check passes; fails clearly with diagnostic output otherwise.

### 3.5 `tools/catalog-check.ps1`
- Parameters: `-WasmPath <path>` (or `-Name <slug>` resolving `plugins/effects/<crate>.wasm`), optional `-CatalogEntry <path>`.
- Computes exact SHA-256 (lowercase 64 hex chars) and byte size, reads the manifest returned by `effect.plugins.load`, constructs a temporary local `index.json` (`schema: 1`) with `file:///` URLs, and runs inside an isolated `EFFECTCRAFT_CONFIG_DIR`:
  1. `effectcraft-cli exec library.refresh '{"catalog":"file:///...","wait":true}'`
  2. `effectcraft-cli exec library.list`
  3. `effectcraft-cli exec library.preview '{"id":"...","wait":true}'` — warns if `changes` is `false` (meaning defaults produce no visible change in the Plug-in Library preview).
  4. `effectcraft-cli exec library.install '{"id":"...","wait":true}'`
- Prints the exact `sha256` and `size` values ready to paste into `catalog-entry.json` when publishing a GitHub Release.

### 3.6 `tools/install-local.ps1`
- Parameters: optional `-Name <slug>`, optional `-Type <all|effects|panels|scripts|presets|bundles>`, optional `-Force` (overwrite existing installed files of the same name).
- Copies built outputs from `plugins/` to the user's real local EffectCraft directories:
  - `plugins/effects/*.wasm` → `%APPDATA%\EffectCraft\Plug-ins\`
  - `plugins/panels/*.jsx` → `%APPDATA%\EffectCraft\Scripts\ScriptUI Panels\`
  - `plugins/scripts/*.jsx` → `%APPDATA%\EffectCraft\Scripts\`
  - `plugins/presets/*.ecpreset` → `~/Documents/EffectCraft/User Presets\` (or `$env:EC_PRESETS_DIR`)
  - `plugins/bundles/<slug>/` → copies `.wasm` to `Plug-ins\` and `.jsx` to `Scripts\ScriptUI Panels\` (or reminds user of `effect.plugins.install`).
- Safety default: without `-Force`, refuses to overwrite existing files (matching EffectCraft's own non-clobbering install semantics).

---

## 4. `AGENTS.md` Specification

The root `AGENTS.md` serves as the single self-contained guide for AI agents working in this repo. It will include:
1. **Project Identity & Ground Rules** (`Rik-rut`, `io.github.rik-rut.<slug>`, `MIT OR Apache-2.0`, clean-room policy, read-only rule for `effectcraft/`, target build v0.27.x).
2. **Extension Type Decision Matrix** (WASM ABI 1 vs WASM ABI 2 vs ScriptUI Panel vs Script vs `.ecpreset` vs Bundle vs future External Helper).
3. **WASM Effect Contract (ABI 1 & ABI 2)**:
   - Required exports, exact signatures, linear memory layout (`params` `f64`s → `pixels` premultiplied RGBA `f32`s → ABI 2 `prev`/`next` + `flags` bitmask).
   - Manifest schema, all 6 WASM parameter types (`slider`, `angle`, `checkbox`, `popup`, `point`, `color`), exact 21 built-in Effects & Presets category names (`3D Channel`, `Audio`, `Blur & Sharpen`, `Channel`, `Color Correction`, `Distort`, `Expression Controls`, `Generate`, `Immersive Video`, `Keying`, `Matte`, `Noise & Grain`, `Obsolete`, `Paint`, `Perspective`, `Simulation`, `Stylize`, `Text`, `Time`, `Transition`, `Utility`).
   - Hard limits: 0 imports, 256 params max, 1 MiB manifest max, 64 MiB `.wasm` max, 1 GiB linear memory max, fuel budget `50_000_000 + 20_000 * pixels` (3× for ABI 2), no padding/bounds expansion, no `point3`/`layer`/`text`/`hidden` params in WASM.
   - Rendering correctness rules: un-premultiply/re-premultiply alpha (`a <= 0.0` guard), preserve >1.0 HDR values in 32 bpc unless intentionally tone-mapping, scale pixel distances by `scale`, deterministic math (hash-based noise only), and visible default parameters for the 320×180 live preview.
   - Code architecture: separate pure Rust `render_pixels(...)` from thin `unsafe` FFI wrapper so `cargo test` validates behavior on the host before WASM build.
4. **Scripts & ScriptUI Panels Contract**:
   - `app.beginUndoGroup` / `try ... finally { app.endUndoGroup(); }` requirement.
   - Dockable panel vs floating palette boilerplate (`thisObj instanceof Panel`).
   - Supported controls, layout, `onDraw`, mouse events, `app.settings` JSON storage, automation control naming (`{ name: "..." }`), `#include` / `$.evalFile`, and security gates (file/network prefs, no `.jsxbin`).
5. **Animation Presets (`.ecpreset`) Contract**:
   - Format 4 JSON structure (`effectcraftAnimationPreset: 4`, `name`, `properties`, `effects`, `textAnimators`), `Value` serde format (`{"t": "Scalar", "v": ...}`), relative keyframe `Tick` units (`254_016_000_000` ticks/second), and CLI generation/testing via `anim.savePreset` / `anim.applyPreset`.
6. **Bundles & Plug-in Library Release Workflow**:
   - Bundle install semantics, reproducible build checklist (`Cargo.lock`, `rust-toolchain.toml`, `--locked`), GitHub Release asset rules, and `storytold/effectcraft-plugins` catalog schema rules.
7. **Command Reference & Reference Paths in `effectcraft/`**:
   - Exact PowerShell invocations for `tools/*.ps1`, `effectcraft-cli.exe` commands, live UI control (`--control 9877` / `--bridge 9877`), and pointer table to key files inside `effectcraft/`.

---

## 5. Starter Templates (`templates/`)

Each template is minimal, clean-room, and directly runnable through `tools/test.ps1` once instantiated:
- **`templates/wasm-abi1/`**: standalone Rust crate (`Cargo.toml`, `rust-toolchain.toml`, `src/lib.rs`, `README.md`, `catalog-entry.json`) implementing a clean tint/exposure stub with separated pure `render_pixels` function and Rust unit tests.
- **`templates/wasm-abi2/`**: standalone Rust crate implementing `ec_api_version() -> 2` and `ec_render2(...)`, reading `prev`/`next` frames guarded by `flags & 1` / `flags & 2`, with unit tests.
- **`templates/scriptui-panel/`**: dockable ScriptUI panel + palette fallback with named controls, undo group, and status line.
- **`templates/script/`**: undo-grouped one-shot ExtendScript template.
- **`templates/preset/`**: valid format 4 `.ecpreset` JSON template (e.g. a clean eased fade-in on `transform/opacity`).

---

## 6. Verification Plan (End-to-End Proof of Setup)

Before claiming the workspace setup is complete:
1. Ensure `wasm32-unknown-unknown` target is installed via `rustup`.
2. Smoke-test the full pipeline in a temporary scratch instantiation (or scaffold → build → test → catalog-check → clean up scratch plugin so no junk plugin is left in the repo):
   - Scaffold one ABI 1 WASM effect, one ABI 2 WASM effect, one ScriptUI panel, one script, and one `.ecpreset` preset using `tools/new-plugin.ps1`.
   - Run `tools/build.ps1` and verify outputs land cleanly in `plugins/`.
   - Run `tools/test.ps1` and verify all 5 pass against `C:\Program Files\ArtCraft\EffectCraft\effectcraft-cli.exe` (including `library.preview` showing `changes: true` and `library.install` succeeding in an isolated config dir).
   - Remove the temporary smoke-test plugins and clean `plugins/` so the repository starts clean and ready for the user's real plugins.
3. Verify `git status` shows a clean repository with `effectcraft/` and build artifacts properly ignored.
