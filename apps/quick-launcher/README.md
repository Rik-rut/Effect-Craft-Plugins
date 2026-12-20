# EffectCraft Quick Launcher (Native Windows Overlay App & Installer)

A lightweight, native Rust Windows overlay launcher that sits cleanly on top of **EffectCraft v0.27.x** — built as a standalone companion app + single-file installer (`QuickLauncher-Setup.exe`) to overcome ScriptUI's v0.27.x limits.

- **Author:** `Rik-rut`
- **License:** `MIT OR Apache-2.0`
- **Platform:** Windows x64 (EffectCraft Desktop v0.27.x)

---

## Features

- **EffectCraft-scoped global hotkey (`Ctrl+Space` default, customizable):** Automatically activates only while `effectcraft.exe` is the foreground window — never hijacks `Ctrl+Space` in VS Code, browsers, or other apps.
- **Opens right at your mouse cursor** (clamped cleanly inside your active monitor's work area).
- **100% keyboard-first:** Instant focus on search input on open (start typing immediately without clicking), `↑`/`↓` arrows to select, `Enter` to apply & hide (restoring focus straight back to EffectCraft), `Esc` or **click anywhere outside** to close immediately.
- **Two compact frameless modes:**
  - **Layer selected:** Sleek dark single bar (`[ 🔍 | search | Camera | Image | Save | Gear | Blue Accent ]`); results stay hidden until you type, then expand smoothly with a blue highlight bar.
  - **No layer selected / no comp:** Compact icon bar (`[ Camera | Image | Save | Gear | Blue Accent ]`) with a **`No layer is selected.`** warning strip underneath; Camera (`Copy Frame`), Image (`Save PNG`), Gear, and Close stay usable.
- **Smart fuzzy search + favorites + custom aliases:** Searches all built-in + loaded WASM effects, built-in animation presets, your local `.ecpreset` folder, and 16 utility actions. Pin favorites and assign aliases like `cc` in the Gear drawer.
- **One-click quick export & preset saving:** Copy current frame to clipboard, save PNG via native Windows dialog, or save selected effects/properties as `.ecpreset`.
- **Dual-bridge auto-connect:**
  1. Official EffectCraft Control Channel (`EFFECTCRAFT_CONTROL_PORT` / `--control <port>`) if active.
  2. Automatic Startup Script Bridge (`%APPDATA%\EffectCraft\Scripts\Startup\Quick Launcher Bridge.jsx`) installed by `QuickLauncher-Setup.exe` so normal EffectCraft launches work seamlessly.

---

## Install (End Users)

1. Build or download **`plugins/apps/quick-launcher/QuickLauncher-Setup.exe`**.
2. Double-click **`QuickLauncher-Setup.exe`** and click **Install**.
   - Installs `quick-launcher.exe` to `%LOCALAPPDATA%\Programs\EffectCraft Quick Launcher\`.
   - Installs `Quick Launcher Bridge.jsx` to `%APPDATA%\EffectCraft\Scripts\Startup\`.
   - Optionally enables *Allow Scripts to Write Files and Access Network* in EffectCraft `prefs.json`, configures auto-start with Windows, creates a Start Menu shortcut, and registers an Add/Remove Programs uninstaller.
   - Launches **Quick Launcher** directly into the system tray.
3. If EffectCraft was already open, restart EffectCraft once so the Startup bridge loads, then press **`Ctrl+Space`** inside EffectCraft!

### Uninstall
Use **Windows Settings ▸ Installed Apps ▸ EffectCraft Quick Launcher ▸ Uninstall**, or run:
```powershell
.\QuickLauncher-Setup.exe --uninstall
```

---

## Build & Test (Developers)

```powershell
# From repository root:
.\tools\build.ps1 -Name quick-launcher
.\tools\test.ps1 -Name quick-launcher
```

Staged deliverables in `plugins/apps/quick-launcher/`:
- `QuickLauncher-Setup.exe` (single-file installer embedding app + bridge)
- `quick-launcher.exe` (portable binary)
- `Quick Launcher Bridge.jsx`
