# Quick Launcher (Native Windows Overlay App & Installer) — Design Spec

**Date:** 2026-12-21  
**Author:** Rik-rut (`https://github.com/Rik-rut`)  
**Target:** EffectCraft v0.27.x (Windows x64 desktop)  
**Source Path:** `apps/quick-launcher/`  
**Staged Outputs:** `plugins/apps/quick-launcher/quick-launcher.exe`, `plugins/apps/quick-launcher/QuickLauncher-Setup.exe`, `plugins/apps/quick-launcher/Quick Launcher Bridge.jsx`  
**License:** `MIT OR Apache-2.0`

---

## 1. Purpose

Replace the ScriptUI-limited `scripts/quick-launcher/` script with a native Windows overlay companion app + single-file installer that delivers a true keyboard-first, cursor-positioned, click-outside-to-close launcher sitting cleanly on top of EffectCraft.

## 2. Architecture

### 2.1 Dual-Bridge Client (`src/bridge.rs`)
Connects to the running EffectCraft window automatically in priority order:
1. **Official Control Channel (`%APPDATA%\EffectCraft\control\<port>.token`):** Localhost TCP `127.0.0.1:<port>`, JSON-lines, `auth {"token": ...}` → `engine.execute`.
2. **Startup Script Socket Bridge (`%APPDATA%\EffectCraft\Scripts\Startup\Quick Launcher Bridge.jsx`):**
   - Installed automatically by `QuickLauncher-Setup.exe`.
   - Opens a non-blocking localhost TCP listener (`new Socket().listen(0, "UTF-8")`) on `127.0.0.1` with a random per-launch token, writes `{port, token, version}` to `app.settings` (`script_settings.json`, section `"Quick Launcher Bridge"`, key `"connection"`), and polls via `app.scheduleTask(..., 50, true)`.
   - Accepts newline-delimited JSON `{token, op, params}` requests (`ping`, `state`, `catalog`, `exec`, `applyEffect`, `applyBuiltinPreset`, `applyUserPreset`, `copyFrame`, `savePng`, `savePreset`) and returns `{ok, result | error}`.
   - Works with 100% normal EffectCraft launches once *Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network* is enabled.

### 2.2 Win32 Focus-Scoped Hotkey, Cursor Placement & Tray (`src/win_hook.rs`, `src/main.rs`)
- Runs silently in the Windows System Tray (menu: *Show Quick Launcher*, *Settings*, *Launch at Windows startup*, *Exit*).
- Watches foreground window process (`GetForegroundWindow` → `QueryFullProcessImageNameW`). Registers global hotkey (default `Ctrl+Space`, customizable) **only while `effectcraft.exe` is foreground** and unregisters immediately when focus leaves EffectCraft so other apps are never interrupted.
- Spawns borderless, always-on-top overlay window at `GetCursorPos()` clamped cleanly into the active monitor's `MONITORINFO.rcWork`.
- On open: immediately focuses the search input so typing begins with zero clicks.
- Keyboard controls: `ArrowDown` / `ArrowUp` move selection; `Enter` executes the selected item, hides the popup, and restores foreground focus back to EffectCraft (`SetForegroundWindow`); `Escape` or losing window focus (clicking outside) hides the popup cleanly.

### 2.3 Frameless Dark UI (`src/ui.rs`)
- **Layer selected mode (`~420 × 44` px collapsed):**
  - Top sleek dark bar (`#121214`, thin light border): `[ 🔍 | auto-focused search input | Camera | Image | Save | Gear | Blue Accent ]`.
  - Results remain hidden while search text is empty.
  - Typing expands results smoothly underneath with `• Effects` (blue dot header) and vibrant blue (`#1C7ED6`) highlighted selection row.
- **No-layer-selected mode (`~220 × 72` px):**
  - Hides search input and shows `[ Camera | Image | Save | Gear | Blue Accent ]` with **`No layer is selected.`** (or **`No active composition.`**) warning strip underneath; Camera (`Copy Frame`), Image (`Save PNG`), Gear (Settings), and Blue Accent remain active.
- **Gear (Settings / Manage) drawer:**
  - Favorites pinning, custom aliases (e.g., `cc`), User Presets folder picker (natively scanned in Rust), hotkey selector (`Ctrl+Space`, `Ctrl+Alt+Space`, `Alt+Space`), launch-at-startup toggle, and live bridge status.

### 2.4 Single-File Installer (`src/bin/setup.rs` → `QuickLauncher-Setup.exe`)
- Embeds compiled `quick-launcher.exe` and `Quick Launcher Bridge.jsx`.
- Interactive GUI installer (plus `--silent` and `--uninstall` CLI flags):
  - Installs to `%LOCALAPPDATA%\Programs\EffectCraft Quick Launcher\`.
  - Installs `Quick Launcher Bridge.jsx` to `%APPDATA%\EffectCraft\Scripts\Startup\`.
  - Optional toggles: Launch at Windows startup (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), Start Menu shortcut, and enabling `allow_scripts_write_files` in `%APPDATA%\EffectCraft\prefs.json` (when EffectCraft is closed).
  - Registers clean Windows Add/Remove Programs uninstall entry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\EffectCraftQuickLauncher`).
  - Launches `quick-launcher.exe` on completion.

## 3. Verification Plan
- `cargo test` in `apps/quick-launcher/` (fuzzy ranker, alias priority, monitor clamping, config persistence, bridge protocol framing).
- `effectcraft-cli.exe script` syntax/load verification on `Quick Launcher Bridge.jsx`.
- Release build of `quick-launcher.exe` followed by release build of `QuickLauncher-Setup.exe` embedding it, staged cleanly into `plugins/apps/quick-launcher/` via `tools/build.ps1`.
- End-to-end installer smoke check (`--help` / unit tests on install/uninstall path helpers) and verification that old `scripts/quick-launcher/` is removed.
