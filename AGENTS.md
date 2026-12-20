# AGENTS.md — EffectCraft Plugins & Extensions Guide

This is the authoritative guide for AI agents creating, testing, and packaging plugins and extensions in this repository for **EffectCraft v0.27.x** (Plug-in API v2, WebAssembly ABI 1–2, Animation Preset format 4).

> **Read-only reference:** The local `effectcraft/` folder is a gitignored checkout of upstream EffectCraft for reference only. **NEVER** edit files inside `effectcraft/` or commit it.

---

## 1. Identity, Naming & Clean-Room Rules

| Rule | Value / Requirement |
|---|---|
| **GitHub Owner / Author** | `Rik-rut` (`https://github.com/Rik-rut`) |
| **Reverse-Domain ID Prefix** | `io.github.rik-rut.<slug>` (lowercase, letters/digits/`.`/`_`/`-`, max 100 chars, no leading/trailing `.` or `..`) |
| **Reserved Prefix** | `ec.` is reserved for EffectCraft built-ins — **never** use it. |
| **ID Stability** | **Never** change an effect/package `id` after its first release; `.ecproj` files reference effects by `id`. |
| **Folder Slugs** | Lowercase `kebab-case` (e.g., `glow-rings`, `layer-stagger`). |
| **Default License** | `MIT OR Apache-2.0` (both license texts live at the repo root). |
| **Clean-Room Policy** | Write 100% original code and presets from public documentation and EffectCraft's open contracts. **Never** copy Adobe code, `.ffx` presets, icons, assets, or trademarked product/feature names (describe features in plain original words). |
| **Target Platform** | Desktop & CLI (`effectcraft` / `effectcraft-cli` v0.27.x). The browser/WASM web build of EffectCraft does **not** load `.wasm` effect plug-ins or external helpers. |
| **Plugin `README.md`** | **Mandatory for every plugin.** Always create a `README.md` inside `<type>/<slug>/README.md` describing what the plugin does, its features, installation steps, usage/controls, and requirements. |
| **Root `README.md`** | **Mandatory on every new plugin.** Always keep the root `README.md` simple and update its **Plugins** table whenever a plugin is added, renamed, or removed — including its name (linked to `<type>/<slug>/README.md`), type, short description, a hyperlink to its main file, and a hyperlink to its built installer/output in `plugins/`. |

---

## 2. Repository Structure & Staging Model

Plugin **source code** lives in type-organized root folders; **final deliverables** are built and staged into `plugins/` (gitignored binaries, distributed via GitHub Releases):

```text
├── effects/<slug>/          # Standalone Rust WASM crates (ABI 1 or ABI 2)
│   ├── Cargo.toml           # Own [workspace], crate-type = ["cdylib"], panic = "abort"
│   ├── Cargo.lock           # Commit for reproducible Plug-in Library builds
│   ├── rust-toolchain.toml  # Pinned toolchain + wasm32-unknown-unknown
│   ├── catalog-entry.json   # Draft storytold/effectcraft-plugins entry
│   ├── README.md
│   └── src/lib.rs
├── panels/<slug>/           # Dockable ScriptUI panels (<Display Name>.jsx + README.md)
├── scripts/<slug>/          # One-shot / Startup / Shutdown scripts (<Display Name>.jsx + README.md)
├── presets/<slug>/          # Animation presets (<Display Name>.ecpreset + README.md)
├── bundles/<slug>/          # Multi-part bundle: effects/<crate>/ + panels/<Name>.jsx + README.md
├── apps/<slug>/             # Native desktop companion overlay apps + installers (e.g. Quick Launcher)
│   ├── Cargo.toml           # Own [workspace], app binary + single-file installer binary
│   ├── Cargo.lock
│   ├── bridge/<Name> Bridge.jsx  # EffectCraft Startup TCP bridge script
│   ├── README.md
│   └── src/                 # App entry (main.rs) + installer entry (bin/setup.rs)
├── helpers/                 # Reserved for future API 2 native external effect helpers
├── templates/               # Copy-ready starter templates (used by tools/new-plugin.ps1)
├── tools/                   # Windows PowerShell 5.1+ scripts (scaffold, build, test, catalog-check, install)
└── plugins/                 # Final staged deliverables (populated by tools/build.ps1)
    ├── effects/*.wasm
    ├── panels/*.jsx
    ├── scripts/*.jsx
    ├── presets/*.ecpreset
    ├── bundles/<slug>/      # Flat folder of *.wasm + *.jsx ready for effect.plugins.install
    └── apps/<slug>/         # <slug>.exe, <Name>-Setup.exe, and <Name> Bridge.jsx
```

**Never** combine all WASM effects into a root Cargo workspace: each effect crate MUST remain standalone with its own `[workspace]` and `Cargo.lock` so Plug-in Library reviewers can reproduce any single release from `https://github.com/Rik-rut/<repo>/tree/<tag>/effects/<slug>`.

---

## 3. Choosing the Right Extension Type

| What the plugin needs to do | Choose | Source Folder | Output Artifact |
|---|---|---|---|
| Per-pixel / spatial visual effect on a single frame | **WASM Effect (ABI 1)** | `effects/<slug>/` | `plugins/effects/<crate>.wasm` |
| Temporal effect needing previous & next frames (trails, temporal smoothing, frame diff) | **WASM Effect (ABI 2)** | `effects/<slug>/` | `plugins/effects/<crate>.wasm` |
| Dockable tool panel in `Window ▸` (rigging, keyframe tools, batch UI) | **ScriptUI Panel** | `panels/<slug>/` | `plugins/panels/<Name>.jsx` |
| One-shot command in `File ▸ Scripts`, or Startup/Shutdown automation | **Script** | `scripts/<slug>/` | `plugins/scripts/<Name>.jsx` |
| Reusable recipe of built-in effects, keyframes, expressions, or text animators | **Animation Preset** | `presets/<slug>/` | `plugins/presets/<Name>.ecpreset` |
| Custom `.wasm` effect(s) paired with a custom `.jsx` ScriptUI control panel | **Bundle** | `bundles/<slug>/` | `plugins/bundles/<slug>/` |
| Cursor-positioned overlay, global hotkeys, keyboard-first popup, tray utility, or native OS integration beyond ScriptUI's limits | **Standalone Companion App** | `apps/<slug>/` | `plugins/apps/<slug>/<Name>-Setup.exe` |
| Effect needing layer-input picker (`type: "layer"`), unbounded padding/bounds expansion, `point3`/`text`/`hidden` params, arbitrary-time frames, or native SIMD/GPU | **External Effect Helper** (API 2, future) | `helpers/<slug>/` | `effectcraft-helper-<name>.exe` |

---

## 4. WebAssembly Effect Plug-ins (ABI 1 & ABI 2)

Reference in local clone:
- Contract & docs: `effectcraft/docs/plugins.md`, `effectcraft/docs/publishing-plugins.md`
- Runtime loader: `effectcraft/crates/plugin/src/wasm.rs`
- Manifest validator: `effectcraft/crates/effects/src/plugin.rs`
- Official example: `effectcraft/examples/plugins/posterize-bands/`

### 4.1 Required Exports (Zero Imports Allowed)

A WASM plug-in **MUST import nothing**. Any import (including WASI, `env`, `wasm-bindgen`) causes EffectCraft to refuse the module immediately.

| Export | Signature | Purpose |
|---|---|---|
| `memory` | linear memory | Shared linear memory (max 1 memory, max 1 GiB) |
| `ec_api_version` | `() -> i32` | `1` for ABI 1 (`ec_render`), `2` for ABI 2 (`ec_render2`) |
| `ec_manifest_ptr` | `() -> i32` | Pointer to UTF-8 JSON manifest in linear memory |
| `ec_manifest_len` | `() -> i32` | Byte length of manifest (max 1 MiB) |
| `ec_alloc` | `(bytes: i32) -> i32` | Returns an 8-byte-aligned buffer of at least `bytes` bytes (may reuse previous buffer) |
| `ec_render` *(ABI 1)* | `(pixels: i32, width: i32, height: i32, params: i32, nparams: i32, time: f64, scale: f64) -> i32` | Process pixels in place; return `0` on success |
| `ec_render2` *(ABI 2)* | `(pixels: i32, width: i32, height: i32, params: i32, nparams: i32, time: f64, scale: f64, prev: i32, prev_time: f64, next: i32, next_time: f64, flags: i32) -> i32` | Same as ABI 1, plus `prev` and `next` frame buffers resampled onto the current grid; return `0` on success |

### 4.2 Buffer & Parameter Memory Layout

For every render call, EffectCraft calls `ec_alloc(total)` once and writes little-endian bytes:
1. **Parameters (`params`):** `nparams` × `f64` (8 bytes each), flattened in exact manifest declaration order:
   - `slider`, `angle`, `checkbox` (`0.0` or `1.0`), `popup` (0-based integer as `f64`) → **1 `f64`**
   - `point` → **2 `f64`s** (`[x, y]` already converted to **buffer pixels**)
   - `color` → **4 `f64`s** (`[r, g, b, a]` in `0.0..=1.0`)
2. **Current Frame (`pixels`):** `width * height` × `[f32; 4]` (16 bytes/pixel), **premultiplied RGBA**, row-major (row `0` = top).
3. **ABI 2 Neighbours (`prev`, `next`):** Two more `width * height` × `[f32; 4]` buffers placed immediately after `pixels`.
   - Both buffers are always allocated and zeroed when absent (safe to read without null checks).
   - `flags & 1 != 0` means `prev` is a real frame (`prev_time` = layer time in seconds).
   - `flags & 2 != 0` means `next` is a real frame (`next_time` = layer time in seconds).
   - ABI 2 causes EffectCraft to key the layer cache on layer time; use ABI 1 unless you actually read neighbouring frames.

> Always check `nparams < EXPECTED_NPARAMS` and return non-zero (e.g. `1`) on mismatch. Returning non-zero leaves the frame unchanged instead of corrupting it.

### 4.3 Manifest Schema & Validation Rules

```json
{
  "api": 1,
  "id": "io.github.rik-rut.my-effect",
  "name": "My Effect",
  "category": "Stylize",
  "version": "0.1.0",
  "author": "Rik-rut",
  "description": "One or two plain sentences describing what the effect does.",
  "params": [
    {"id": "amount", "name": "Amount", "type": "slider", "default": 50, "min": 0, "max": 100, "sliderMin": 0, "sliderMax": 100, "decimals": 1},
    {"id": "angle", "name": "Angle", "type": "angle", "default": 45},
    {"id": "mode", "name": "Mode", "type": "popup", "options": ["Soft", "Hard"], "default": 0},
    {"id": "center", "name": "Center", "type": "point", "default": [0.5, 0.5]},
    {"id": "tint", "name": "Tint", "type": "color", "default": [1.0, 0.6, 0.2, 1.0]},
    {"id": "invert", "name": "Invert", "type": "checkbox", "default": false}
  ]
}
```

- **`api`:** Set `"api": 1` for WASM manifests (both ABI 1 and ABI 2 modules use `"api": 1` in the manifest; ABI version is reported separately by `ec_api_version()`).
- **WASM-supported parameter types ONLY:** `slider`, `angle`, `checkbox`, `popup`, `point`, `color`.
  - **Refused in WASM:** `point3`, `layer`, `text`, `hidden` (those are native/helper API 2 only).
- **Parameter constraints:**
  - `id`: unique per effect, ASCII `[A-Za-z0-9_]+`.
  - Max **256** parameters (manifest max 1 MiB).
  - `slider`: finite values, `min <= default <= max`, `sliderMin <= sliderMax`.
  - `popup`: non-empty `options`, `default < options.len()`.
  - `point`: `default` is in **normalized fractions of layer size** (`[0.5, 0.5]` = center), even though at render time the host passes `point` values in **buffer pixels**.
- **Built-in Effects & Presets `category` values** (custom categories are allowed and appear alphabetically after these 21):
  `3D Channel`, `Audio`, `Blur & Sharpen`, `Channel`, `Color Correction`, `Distort`, `Expression Controls`, `Generate`, `Immersive Video`, `Keying`, `Matte`, `Noise & Grain`, `Obsolete`, `Paint`, `Perspective`, `Simulation`, `Stylize`, `Text`, `Time`, `Transition`, `Utility`.

### 4.4 Sandbox, Performance & Visual Correctness Pitfalls

1. **Zero imports:** Never call `println!`, `eprintln!`, `dbg!`, `std::time::*`, `getrandom`, default `rand`, or `wasm-bindgen`. Keep `Cargo.toml` release profile with `panic = "abort"`, `lto = true`, `opt-level = "s"` (or `"3"` for hot math loops if size stays modest; max `.wasm` is 64 MiB).
2. **Deterministic randomness:** Derive noise/hashes purely from `(x, y, time, seed)` using integer bit-mixing (e.g., splitmix/PCG/FNV hash). Same inputs MUST produce bit-identical output across machines and threads.
3. **Premultiplied RGBA `f32`:**
   - Check `let a = c[3]; if a <= 0.0 { continue; }` (or handle zero-alpha pixels explicitly for generators).
   - Un-premultiply before color/luminance math (`r = c[0] / a`, etc.), then re-premultiply (`c[0] = r_out * a_out`).
   - **32 bpc HDR:** Channel values may exceed `1.0` in 32 bpc projects. Avoid clamping RGB to `1.0` unless mathematically required by the effect (clamping negative values with `.max(0.0)` is usually appropriate).
4. **Resolution independence (`scale`):** `scale` is buffer pixels per layer pixel (e.g., `0.5` at Half preview resolution). Multiply pixel-distance parameters (blur radius, stroke width, displacement amplitude, kernel step) by `scale as f32` so Half/Quarter preview matches Full render.
5. **No output padding in WASM:** You cannot expand `width × height`. Clamp sample coordinates to `0..width` / `0..height` (or treat out-of-bounds as `[0.0; 4]`) and document if an effect pairs well with a built-in Grow Bounds effect above it.
6. **Fuel budget & `wasmi` speed:**
   - Fuel per frame = `50_000_000 + 20_000 * (width * height)` (3× for ABI 2).
   - WASM runs in the `wasmi` interpreter (not JIT). Avoid O(R²) 2D convolutions in a single pass — use separable 1D passes (H then V), prefix sums/box approximations, or bounded sample counts so 1080p/4K frames render quickly and never exhaust fuel.
   - Reuse scratch buffers in `thread_local!` `RefCell<Vec<...>>` if your effect needs a copy of the input frame (e.g. for spatial blurs/warps); do not reallocate every frame, and stay well under the 1 GiB memory cap.
7. **Live Preview Defaults:** EffectCraft's Plug-in Library renders a 2-second, 12 fps Before/After preview on a built-in 320×180 sample frame using **default parameters**. Default parameters MUST produce a clear, immediate visual change (`changes: true` in `library.preview`) and render fast. *(Note for ABI 2: `library.preview` calls `render()` with `flags == 0` [no neighbour frames], so ABI 2 effects should either produce a meaningful visual effect or graceful preview fallback when `flags == 0`.)*
8. **Testable Rust Architecture:** Put all rendering math in a pure Rust function (`pub fn render_pixels(...)`) with unit tests (`#[cfg(test)] mod tests`) covering normal pixels, zero-alpha pixels, HDR values (>1.0), edge dimensions (1×1), and determinism. Keep `unsafe` strictly inside the tiny `ec_render` / `ec_render2` slice-borrowing wrapper.

---

## 5. Scripts & ScriptUI Panels (`.jsx`)

Reference in local clone:
- `effectcraft/docs/plugins.md` (Scripts & ScriptUI panels)
- `effectcraft/docs/scripting-parity.md`
- `effectcraft/crates/script/src/lib.rs`
- Worked example: `effectcraft/extensions/scriptui-panels/Ease Presets.jsx`

### 5.1 Mandatory Patterns

1. **Undo Groups:** Wrap every project mutation in `app.beginUndoGroup("<Action>")` with a `try { ... } finally { app.endUndoGroup(); }` so errors never leave an open undo group.
2. **Dual-Mode ScriptUI Panels:** Always support both docking (`Window ▸ <Name>.jsx`, where `this` is a `Panel`) and direct execution (`File ▸ Scripts`, where `this` is not a `Panel`):
   ```js
   (function myPanel(thisObj) {
     var ui = thisObj instanceof Panel
       ? thisObj
       : new Window("palette", "My Panel", undefined, { resizeable: true });
     ui.orientation = "column";
     ui.alignChildren = ["fill", "top"];
     // ... build controls ...
     if (ui instanceof Window) ui.show();
     else ui.layout.layout(true);
   })(this);
   ```
3. **Named Controls for Agent Automation:** Give interactive controls `{ name: "<id>" }` so both users and AI agents can inspect/click them via `scriptui.list`, `scriptui.get`, `scriptui.click`, `scriptui.set` (automation id: `scriptui.<window>.<name>`).
4. **Guards:** Always verify `var comp = app.project.activeItem; if (!(comp instanceof CompItem)) { ... return; }` before touching layers or properties.
5. **Persistence:** Store user preferences/presets via `app.settings.haveSetting(section, key)` / `getSetting` / `saveSetting` as versioned JSON (stored in `script_settings.json`), never by writing unrequested files to disk.

### 5.2 Supported ScriptUI & Scripting Capabilities / Limits

- **Supported controls:** `panel`, `group`, `button`, `iconbutton`, `statictext`, `edittext`, `checkbox`, `radiobutton`, `slider`, `scrollbar`, `progressbar`, `dropdownlist`, `listbox`, `tabbedpanel`, `tab`, `image`.
- **Layout & Events:** `orientation`, `alignChildren`, `alignment`, `margins`, `spacing`, `preferredSize`, resource strings, `onClick`, `onChange`, `onChanging`, `onClose`, `onResize`, `onDraw` (`ScriptUIGraphics`: `newPen`, `newBrush`, `rectPath`, `ellipsePath`, `moveTo`, `lineTo`, `fillPath`, `strokePath`, `drawString`, `measureString`), and `addEventListener("mousedown"|"mouseup"|"mousemove"|"mouseover"|"mouseout"|"click", fn, capture?)`.
- **File dialogs & tasks:** `File.openDialog`, `File.saveDialog`, `Folder.selectDialog`, `app.scheduleTask` / `cancelTask` (min 50 ms repeat, max 64 pending).
- **Directives:** `#include` / `//@include` / `#includepath` work (relative to script, max depth 32, under file gate); `#target`, `#targetengine`, `#strict` are ignored.
- **Limits:**
  - Plain `.jsx` / `.js` only — **no `.jsxbin`** support.
  - `File` writes and `Socket` network access require the user to enable **Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network**.
  - Startup/Shutdown scripts each run in their own global scope (do not rely on globals shared between separate scripts).
  - Installed scripts/panels in `Scripts/` or `Scripts/ScriptUI Panels/` should be self-contained single `.jsx` files unless bundled with relative helpers explicitly documented.

---

## 6. Animation Presets (`.ecpreset`)

Reference in local clone: `effectcraft/crates/engine/src/cmd/animation.rs` and `effectcraft/crates/keyframe/src/`.

- **Format:** JSON with top-level `"effectcraftAnimationPreset": 4`:
  ```json
  {
    "effectcraftAnimationPreset": 4,
    "name": "Fade In Smooth",
    "properties": [
      {
        "path": "transform/opacity",
        "value": { "t": "Scalar", "v": 0.0 },
        "keys": [
          {
            "time": 0,
            "value": { "t": "Scalar", "v": 0.0 },
            "in_interp": "Bezier",
            "out_interp": "Bezier",
            "in_ease": [{ "speed": 0.0, "influence": 0.3333333333333333 }],
            "out_ease": [{ "speed": 0.0, "influence": 0.3333333333333333 }]
          },
          {
            "time": 127008000000,
            "value": { "t": "Scalar", "v": 100.0 },
            "in_interp": "Bezier",
            "out_interp": "Bezier",
            "in_ease": [{ "speed": 0.0, "influence": 0.3333333333333333 }],
            "out_ease": [{ "speed": 0.0, "influence": 0.3333333333333333 }]
          }
        ],
        "expression": null
      }
    ],
    "effects": [],
    "textAnimators": []
  }
  ```
- **Time unit (`Tick`):** `254_016_000_000` ticks = 1.0 second. Keyframe times are **relative to the earliest key** (`0` = CTI when applied).
- **`Value` serde format:** Tagged `{"t": "<Variant>", "v": ...}` — `Scalar(f64)`, `Vec2([f64; 2])`, `Vec3([f64; 3])`, `Color([f64; 4])`, `Bool(bool)`, `Enum(u32)`, `Str(String)`.
- **Best practice for complex presets (effects / text animators):** Build the rig via `effectcraft-cli` (or the app), select the properties/effects/animators, and export cleanly with `anim.savePreset {"path": "presets/<slug>/<Name>.ecpreset", "name": "<Name>"}` so UIDs, match paths, and `PropGroup` structures match EffectCraft v0.27.x verbatim.

---

## 7. Standalone Desktop Companion Apps (`apps/<slug>/`)

Reference implementation in this repository: `apps/quick-launcher/`.

### 7.1 When to Build a Standalone Companion App
EffectCraft v0.27.x ScriptUI windows (`effectcraft/crates/ui-egui/src/panels/scriptui_view.rs`) always open centered, ignore `window.location`, lack `edittext.active` auto-focus, do not deliver arrow/`Enter`/`Esc` keyboard events, cannot dismiss on outside click, and cannot register global OS hotkeys. Choose a standalone companion app in `apps/<slug>/` whenever a plugin needs any of those capabilities or a single-file desktop installer.

### 7.2 Structure, Lifecycle & Two-Stage Build
Each companion app is its own standalone Rust workspace (`[workspace]` in `apps/<slug>/Cargo.toml`) producing two Windows GUI binaries (`#![windows_subsystem = "windows"]`):
1. **Main App (`src/main.rs` → `<slug>.exe`):** Lightweight native background overlay UI (`eframe`/`glow` + `windows-sys`) with **no system tray icon** and **no taskbar button**.
   - **Auto-start & auto-close with EffectCraft (Recommended Lifecycle):** Install the binary into `%APPDATA%\EffectCraft\helpers\effectcraft-helper-<slug>.exe` and handle `--effectcraft-helper` by speaking EffectCraft's External Helper Protocol v1 (`hello` → `{"op":"hello","version":1,...}`, `describe` → `{"op":"effects","effects":[],"errors":[]}`, `ping` → `pong`, `shutdown`/stdin EOF → clean exit) on a background stdin thread started before OpenGL initializes. Have `bridge/<Name> Bridge.jsx` call `app.run("effect.helpers.scan", {})` at EffectCraft startup so EffectCraft automatically spawns the app on open and terminates it cleanly on exit (with zero background process when EffectCraft is closed). Also watch `effectcraft.exe` via Win32 `CreateToolhelp32Snapshot` as a secondary auto-exit guard for standalone runs.
2. **Single-File Installer (`src/bin/setup.rs` → `<Name>-Setup.exe`):** Embeds the compiled `<slug>.exe` and `bridge/<Name> Bridge.jsx` via `include_bytes!`.
   - `tools/build.ps1` compiles the app binary first, then compiles the installer so the embedded bytes are always fresh, and stages `<slug>.exe`, `<Name>-Setup.exe`, and `<Name> Bridge.jsx` into `plugins/apps/<slug>/`.
   - The installer writes the helper binary to `%APPDATA%\EffectCraft\helpers\effectcraft-helper-<slug>.exe`, installs the bridge script to `%APPDATA%\EffectCraft\Scripts\Startup\`, optionally sets `scripting.allowScriptsWriteFiles: true` in `%APPDATA%\EffectCraft\prefs.json`, registers an Add/Remove Programs `Uninstall` entry, and supports `--silent` and `--uninstall` CLI flags.

### 7.3 Dual-Bridge Connection to EffectCraft
Support both connection channels so the app works whether EffectCraft was launched normally or with `--control`:
1. **Official Control Channel (priority 1):** Reads `%APPDATA%\EffectCraft\control\<port>.token` (when `EFFECTCRAFT_CONTROL_PORT` or `--control <port>` is active).
2. **Startup Script TCP Bridge (priority 2, zero-config default):** `bridge/<Name> Bridge.jsx` runs at EffectCraft startup, opens a localhost-only non-blocking TCP listener (`new Socket().listen(0, "UTF-8")`), stores `{ version, port, token }` in `app.settings` (`%APPDATA%\EffectCraft\script_settings.json`), and polls via `app.scheduleTask("__<prefix>Poll()", 50, true)`.
   - Authenticate every request with the per-session random token.
   - Wrap every project mutation inside the bridge in `app.beginUndoGroup(...)` / `try { ... } finally { app.endUndoGroup(); }`.

### 7.4 Windows Overlay (`eframe` + Win32) Mandatory Patterns & Pitfalls
1. **Single-Instance Guard (with Helper Takeover):** Acquire a Win32 named mutex (`CreateMutexW` with `Local\EffectCraft<Name>SingleInstance`) at startup. When launched with `--effectcraft-helper`, close any earlier standalone instance (`PostMessageW(hwnd, WM_CLOSE, 0, 0)`) and wait briefly for the mutex so the EffectCraft-owned helper process always wins.
2. **EffectCraft-Scoped Hotkeys (PID-Safe Self Check):** Check the foreground window's executable name (`effectcraft.exe`) and match self by `pid == std::process::id()` (never hardcode the `.exe` filename, since installed helpers are named `effectcraft-helper-<slug>.exe`) so global shortcuts like `Ctrl+Space` never hijack other applications.
3. **Suppress `eframe` 0.31 Startup Black Bar:** `eframe` 0.31 unconditionally calls `window.set_visible(true)` after frame 0 even with `.with_visible(false)`. Start the viewport off-screen (`[-32000.0, -32000.0]`) and enforce `SetWindowPos(..., SWP_HIDEWINDOW)` across startup frames until explicitly shown.
4. **Wake Hidden Windows Directly from Win32:** Hiding a window with `SW_HIDE` stops `WM_PAINT`, so `ctx.request_repaint()` alone will not wake `eframe`. Inside the Win32 hotkey/tray handler, immediately position and wake the window with `AllowSetForegroundWindow` + `ShowWindow(SW_SHOW)` + `SetForegroundWindow` + `InvalidateRect`, and remember the previous EffectCraft `HWND` so focus returns cleanly when the overlay hides.
5. **Flicker-Free Dynamic Card Without Black Boxes:**
   - Do **not** resize the OpenGL/WGL window (`ViewportCommand::InnerSize`) on every keystroke — that triggers WGL/DWM flicker.
   - Do **not** rely on `with_transparent(true)` on Windows `eframe`/`glow` — WGL renders transparent `[0, 0, 0, 0]` pixels as an opaque black rectangle.
   - **Correct pattern:** Allocate one fixed-size opaque OpenGL canvas large enough for the maximum expanded overlay, and call Win32 `SetWindowRgn(hwnd, CreateRectRgn(0, 0, phys_w, phys_h), 1)` whenever the visible card bounds change so the OS hardware-clips the window cleanly with zero flicker and zero black background.
6. **Reliable Auto-Hide (Focus Loss + Click Outside):** Track `had_focus` via `GetForegroundWindow()` before closing on focus loss (preventing premature dismissal on the first frame), combine with Win32 `GetAsyncKeyState` outside-click checks, and restore focus to EffectCraft on close.
7. **Verification Note:** `.\tools\test.ps1 -Name <slug>` builds the app + installer, runs `cargo test`, and validates `bridge/*.jsx` through `effectcraft-cli script`. Verify the `--effectcraft-helper` stdin/stdout protocol handshake (`hello`, `describe`, `ping`, `shutdown`) directly against the built binary in tests as well.

---

## 8. Bundles & Plug-in Library Release Checklist

### 8.1 Bundles (`bundles/<slug>/`)
- `tools/build.ps1` flattens all `.wasm` crates in `bundles/<slug>/effects/*` and `.jsx` panels in `bundles/<slug>/panels/*.jsx` directly into `plugins/bundles/<slug>/`.
- EffectCraft's `effect.plugins.install {"folder": "<path>"}` (available in the desktop app or via `--bridge 9877`; headless `effectcraft-cli` has no `Session.config`) installs **only top-level** `.wasm` files (into `Plug-ins/`) and `.jsx` files (into `Scripts/ScriptUI Panels/`), skips hidden files and non-`.wasm`/`.jsx` files, refuses overwrites, and rolls back any `.wasm` that fails sandbox loading.
- Headless verification (`tools/test.ps1`) tests bundles with `cargo test`, `catalog-check.ps1`, `effect.plugins.load {"folder": "..."}`, and `effectcraft-cli script` for each bundled `.jsx` panel.

### 8.2 Publishing a WASM Effect to `storytold/effectcraft-plugins`
Before tagging a GitHub Release and submitting a PR to `storytold/effectcraft-plugins`:
1. Pin an exact Rust version in `effects/<slug>/rust-toolchain.toml` (e.g. `channel = "1.98.1"`, `targets = ["wasm32-unknown-unknown"]`) and commit `Cargo.lock`.
2. Build reproducibly: `cargo build --release --locked --target wasm32-unknown-unknown`.
3. Run `.\tools\test.ps1 -Name <slug>` and confirm `library.preview` reports `changes: true` and `library.install` succeeds.
4. Tag (`git tag <slug>-v1.0.0`) and publish a GitHub Release on `https://github.com/Rik-rut/<repo>` with `<crate>.wasm` attached as a release asset. **Never** overwrite a published release asset — bump the version instead.
5. Update `effects/<slug>/catalog-entry.json` with:
   - `repo`: `"https://github.com/Rik-rut/<repo>/tree/<tag>/effects/<slug>"`
   - `url`: `"https://github.com/Rik-rut/<repo>/releases/download/<tag>/<crate>.wasm"`
   - `version`: dotted numbers only (`"1.0.0"`, no `v`, no `-beta`)
   - `sha256` (64 lowercase hex digits) and `size` (exact bytes) from `.\tools\catalog-check.ps1`
   - `effects`: array containing the manifest's exact `id`.

---

## 9. Documentation, Workspace Commands & Verification Loop

### 9.1 Mandatory Documentation Checklist (Every New Plugin)
Before marking any new plugin complete, you **MUST** verify both documentation files are in place:
1. **Plugin `README.md`:** Create `<type>/<slug>/README.md` documenting what the plugin does, its key features, installation instructions, usage/controls/shortcuts, and requirements.
2. **Root `README.md`:** Add a row to the **Plugins** table in the root `README.md` with:
   - Plugin name hyperlinked to `<type>/<slug>/README.md`
   - Extension type (e.g., `WASM Effect`, `ScriptUI Panel`, `Script`, `Animation Preset`, `Bundle`, `Companion App`)
   - Short 1-sentence description
   - Hyperlink to its **main file** (`src/lib.rs`, `src/main.rs`, `<Name>.jsx`, `<Name>.ecpreset`, etc.)
   - Hyperlink to its **installer / built output** (`plugins/apps/<slug>/<Name>-Setup.exe`, `plugins/effects/<crate>.wasm`, `plugins/panels/<Name>.jsx`, etc.)

### 9.2 Verification Commands
Always run verification before claiming any plugin is complete:

```powershell
# 1. Scaffold a new plugin
.\tools\new-plugin.ps1 -Type wasm-abi1 -Slug my-effect -Name "My Effect" -Category "Stylize" -Description "Does something cool."

# 2. Build & stage into plugins/
.\tools\build.ps1 -Name my-effect       # or .\tools\build.ps1 for everything

# 3. Full automated verification (cargo test + effectcraft-cli load/preview/install/script/preset/bundle)
.\tools\test.ps1 -Name my-effect        # or .\tools\test.ps1 for everything

# 4. Local Plug-in Library check & SHA-256 / byte-size report (for WASM effects)
.\tools\catalog-check.ps1 -Name my-effect

# 5. Install staged plugins into your local EffectCraft desktop app (add -Force to replace)
.\tools\install-local.ps1 -Name my-effect
```

### Driving EffectCraft Directly (CLI & Live App)
- **CLI path:** Auto-detected at `C:\Program Files\ArtCraft\EffectCraft\effectcraft-cli.exe` (override with `$env:EFFECTCRAFT_CLI`).
- **PowerShell 5.1 JSON quoting rule:** Always pass command batches via `effectcraft-cli run --commands <utf8-no-bom-file.json>` (using `Invoke-EffectCraftCommands` in `tools/common.ps1`) rather than inline JSON arguments on the command line.
- **Live window testing:** Start EffectCraft with `effectcraft --control 9877` and pass `--bridge 9877` to `effectcraft-cli` to preview a local catalog or inspect ScriptUI panels inside the running GUI.

### Quick Reference Paths in Local `effectcraft/` Clone
- `effectcraft/docs/plugins.md` — full plugin, ScriptUI, and ABI 1/2 specification
- `effectcraft/docs/publishing-plugins.md` — Plug-in Library rules & local catalog testing
- `effectcraft/docs/external-helpers.md` — API 2 external helper protocol (for future `helpers/`)
- `effectcraft/docs/scripting-parity.md` — ExtendScript / ScriptUI support matrix
- `effectcraft/crates/plugin/src/wasm.rs` — exact `wasmi` host loader, limits, fuel, ABI 1 & 2 implementation
- `effectcraft/crates/effects/src/plugin.rs` — `PluginManifest` validation & `PluginParamKind`
- `effectcraft/crates/engine/src/cmd/animation.rs` — `.ecpreset` format 4 save/apply logic
- `effectcraft/examples/plugins/posterize-bands/` — official ABI 1 Rust WASM reference plug-in
- `effectcraft/extensions/scriptui-panels/Ease Presets.jsx` — official full-featured ScriptUI reference panel
- `effectcraft/examples/plugin-catalog/schema.json` — exact Plug-in Library JSON Schema
