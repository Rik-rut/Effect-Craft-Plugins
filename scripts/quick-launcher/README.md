# Quick Launcher

A lightweight, searchable popup launcher for EffectCraft that lets you find and apply effects, built-in presets, user `.ecpreset` files, and common utility actions — plus manage favorites, custom aliases (e.g., `cc` for your go-to color correction effect), save custom presets, and copy/export the current frame in one click.

- **Type:** Script (`File ▸ Scripts ▸ Quick Launcher.jsx`)
- **Author:** `Rik-rut`
- **License:** `MIT OR Apache-2.0`
- **Target:** EffectCraft v0.27.x

---

## Install & Hotkey Setup

1. Build/stage and install locally (or copy `plugins/scripts/Quick Launcher.jsx` into `%APPDATA%\EffectCraft\Scripts\`):
   ```powershell
   .\tools\build.ps1 -Name quick-launcher
   .\tools\install-local.ps1 -Name quick-launcher
   ```
2. Open **EffectCraft ▸ File ▸ Scripts ▸ Quick Launcher.jsx**.
3. **Bind a shortcut** (`Ctrl+Space`, `Cmd+Space`, or `Cmd+Alt+Space` — all unbound by default):
   - Either open **Edit ▸ Keyboard Shortcuts**, search for `Quick Launcher.jsx`, and assign your shortcut, **or**
   - Click **Manage** inside Quick Launcher and click **Bind Hotkey**.
   *(Note: `Cmd+Shift+Space` / `Ctrl+Shift+Space` is already used by EffectCraft's built-in **Quick Apply...**.)*

---

## Features

- **Smart fuzzy search** over:
  - All built-in **and loaded WASM plug-in** effects (`effect.list`)
  - Built-in animation presets (`anim.builtinPresets`)
  - Your own `.ecpreset` files (optional folder picker in **Manage**)
  - Utility actions: Copy Frame, Save PNG, Save Preset, New Null/Adjustment/Solid/Text/Shape, Pre-compose, Center Anchor, Center Layer, Fit to Comp, Reset Transform, Duplicate, Split Layer, Purge Cache
- **Favorites & Custom Aliases:** Persisted in `app.settings` (`script_settings.json`, section `"Quick Launcher"`). Exact alias matches (e.g. `cc`) always rank #1; acronym matches (e.g. `gb` → Gaussian Blur) work automatically.
- **One-Click Frame Export & Preset Saving:**
  - **Copy Frame** copies the current comp frame directly to the clipboard (no extra permissions required).
  - **Save PNG** exports the current comp frame via a save dialog.
  - **Save Preset** saves selected properties/effects/text animators as an `.ecpreset` file.
- **Collapsible Manage Drawer:** Keeps the default popup minimal. Toggle **Manage** to pin/unpin favorites, assign/clear aliases, toggle `Single-click runs`, choose your User Presets folder, or bind your hotkey.
- **Instant Auto-Close:** Closes immediately after executing an action, and wraps project edits in clean undo groups.

---

## Permissions & EffectCraft v0.27.x Notes

- **Disk access:** `Save PNG`, `Save Preset`, and scanning a custom **User Presets** folder require **Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network**. Everything else (effects, built-in presets, actions, favorites, aliases, and **Copy Frame**) works with no extra permission.
- **Known EffectCraft v0.27.x ScriptUI limits:**
  - Floating ScriptUI windows currently open at screen center (the host renderer does not yet honor `window.location` or expose mouse-cursor coordinates to scripts).
  - ScriptUI does not yet expose auto-focus (`edittext.active`) or `Enter`/`Up`/`Down`/`Escape` key listeners, so click the search bar to type and click a result row (or **Apply**) to execute.
  - If you want cursor-positioned keyboard-only launching for menus/commands/effects without favorites/aliases/export, EffectCraft's built-in **Quick Apply...** (`Ctrl+Shift+Space`) covers that natively.

---

## Build & Test

```powershell
.\tools\build.ps1 -Name quick-launcher
.\tools\test.ps1 -Name quick-launcher
```
