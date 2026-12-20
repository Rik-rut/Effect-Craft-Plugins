# Quick Launcher

A compact, dark searchable launcher bar for EffectCraft that only expands results when you start typing — with custom vector icon buttons for quick frame copy, PNG export, preset saving, favorites/aliases settings, and one-click run/close.

- **Type:** Script (`File ▸ Scripts ▸ Quick Launcher.jsx`)
- **Author:** `Rik-rut`
- **License:** `MIT OR Apache-2.0`
- **Target:** EffectCraft v0.27.x

---

## Install & Automatic Hotkey (`Ctrl+Space` / `Cmd+Space`)

```powershell
.\tools\build.ps1 -Name quick-launcher
.\tools\install-local.ps1 -Name quick-launcher -Force
```

Run **File ▸ Scripts ▸ Quick Launcher.jsx** once:
- It **automatically binds `Cmd+Space`** (`Ctrl+Space` on Windows/Linux, `⌘+Space` on macOS) if it has no shortcut assigned yet and `Cmd+Space` has no conflicts.
- You only need to run it once — after that, pressing **`Ctrl+Space`** (or **`⌘+Space`**) launches it directly.
- You can rebind it anytime via the **Gear** icon drawer or **Edit ▸ Keyboard Shortcuts**.

---

## UI & Behavior

- **Compact single bar on open:** `[ 🔍 | search input | Camera | Image | Save | Gear | Blue Arrow/X ]`
  - **Camera:** Copy current frame to clipboard (`comp.copyFrame` — no file-write permission needed)
  - **Image:** Save current frame as PNG (`comp.saveFrameAs`)
  - **Save:** Save selected properties/effects/text animators as `.ecpreset` (`anim.savePreset`)
  - **Gear:** Toggle compact **Manage** drawer (pin favorites, assign aliases like `cc`, pick User Presets folder, toggle `Single-click runs`, rebind hotkey)
  - **Blue Arrow / X:** Runs the top match when typing, or closes when empty
- **Results appear only when typing:** Starts collapsed (`resultsPanel.visible = false`); typing reveals matching effects, built-in presets, user `.ecpreset` files, and utility actions ranked by exact alias → name → acronym → fuzzy subsequence (with favorites & recents boosted).
- **No-layer-selected compact warning mode:** When there is no selected layer (or no active comp), hides the search input and shows the slim icon bar (`[ Camera | Image | Save | Gear | Blue X ]`) with a **`No layer is selected.`** (or **`No active composition.`**) warning strip underneath — Camera, Image, Gear, and Close stay usable!
- **Auto-closes immediately** after executing an action.

---

## Permissions & Known EffectCraft v0.27.x Limits

- **Disk access:** `Save PNG`, `Save Preset`, and scanning a custom **User Presets** folder require **Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network**. Everything else works with no extra permission.
- **Host limitations in EffectCraft v0.27.x (`scriptui_view.rs` / `scriptui.rs`):** A `.jsx` ScriptUI plugin cannot implement these until EffectCraft adds them to the host renderer:
  - **Auto-focus on open** (`search.active = true` is set as a forward-compatible hint, but `scriptui_view.rs` does not yet call `request_focus()` on `EditText`).
  - **Arrow keys (`Up`/`Down`) & `Enter` / `Escape` inside ScriptUI windows** (`scriptui_view.rs` forwards no keyboard events to ScriptUI windows yet).
  - **Click outside to auto-close** (`scriptui_view.rs` does not detect outside clicks or fire `onDeactivate` for floating palettes).
  - **Opening at the mouse cursor** (`scriptui_view.rs:693` hardcodes `.default_pos(screen.center() - size / 2.0)` and scripts have no cursor-coordinate API).

---

## Build & Test

```powershell
.\tools\build.ps1 -Name quick-launcher
.\tools\test.ps1 -Name quick-launcher
```
