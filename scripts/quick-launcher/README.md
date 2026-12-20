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
- **Selected-layer guard:** Refuses to open if there is no active composition or no selected layer (still performs the one-time automatic `Ctrl+Space` binding first!).
- **Auto-closes immediately** after executing an action.

---

## Permissions & Known EffectCraft v0.27.x Limits

- **Disk access:** `Save PNG`, `Save Preset`, and scanning a custom **User Presets** folder require **Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network**. Everything else works with no extra permission.
- **Cursor-position popup (EffectCraft v0.27.x host limit):** Floating ScriptUI windows are currently hardcoded to open centered in EffectCraft's host renderer (`effectcraft/crates/ui-egui/src/panels/scriptui_view.rs:693` uses `.default_pos(screen.center() - size / 2.0)`), and `effectcraft-script` exposes no mouse-cursor coordinate API to `.jsx` scripts. This cannot be overridden from inside a script plugin until EffectCraft adds pointer-positioned ScriptUI windows upstream.
- **Keyboard auto-focus / arrow keys (EffectCraft v0.27.x host limit):** `scriptui_view.rs` does not yet handle `edittext.active = true`, `defaultElement`/`cancelElement`, or `Enter`/`Up`/`Down`/`Escape` inside ScriptUI windows, so click the search input to type and click a result (or the blue arrow button) to apply.

---

## Build & Test

```powershell
.\tools\build.ps1 -Name quick-launcher
.\tools\test.ps1 -Name quick-launcher
```
