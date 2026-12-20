# Quick Launcher — Design Spec

**Date:** 2026-12-21  
**Author:** Rik-rut  
**Target:** EffectCraft v0.27.x (ScriptUI / ExtendScript, `File ▸ Scripts`)  
**Plugin Path:** `scripts/quick-launcher/Quick Launcher.jsx` → `plugins/scripts/Quick Launcher.jsx`  
**License:** `MIT OR Apache-2.0`

---

## 1. Purpose & Clean-Room Identity

**Quick Launcher** is a lightweight, searchable popup script for EffectCraft that speeds up applying effects, animation presets, and common utility actions — plus managing favorites, custom aliases (e.g., `"cc"` for a favorite color-correction effect), saving `.ecpreset` presets, copying the current frame to the clipboard, and exporting the current frame as PNG.

The name **Quick Launcher** is original and clean-room (no third-party trademarked names).

## 2. Verified EffectCraft v0.27.x Capabilities & Known Limits

### Supported Today
- **Shortcut activation:** Scripts installed in `%APPDATA%\EffectCraft\Scripts\` can be bound to a custom shortcut (such as `Cmd+Space` / `Ctrl+Space` / `Cmd+Alt+Space`, all unbound in EffectCraft Default) via **Edit ▸ Keyboard Shortcuts** or `shortcuts.set`. (`Cmd+Shift+Space` is reserved by built-in **Quick Apply...**.)
- **Live search:** `edittext.onChanging` fires on every keystroke.
- **Full catalog:** `app.run("effect.list", {})` includes all built-in and loaded WASM plug-in effects; `app.run("anim.builtinPresets", {})` returns built-in animation presets.
- **User presets:** `Folder(dir).getFiles("*.ecpreset")` scans user `.ecpreset` files (and one subfolder level) when file access is allowed.
- **Persistence:** `app.settings` stores favorites, aliases, recents, user preset directory, and preferences in `script_settings.json` (section `"Quick Launcher"`, key `"state"`).
- **One-click actions:** `effect.apply`, `anim.applyBuiltinPreset`, `anim.applyPreset`, `anim.savePreset`, `comp.copyFrame`, `comp.saveFrameAs`, `layer.newNull`, `layer.newAdjustment`, `layer.newSolid`, `layer.newText`, `layer.newShape`, `layer.precompose`, `layer.centerAnchor`, `layer.transform`, `edit.duplicate`, `edit.splitLayer`, `edit.purge`.
- **Collapsible UI:** Hidden containers (`visible = false`) are skipped by ScriptUI layout in `scriptui.rs`.

### Honest v0.27.x ScriptUI Limits (Documented in README)
1. Floating ScriptUI windows always open centered (`scriptui_view.rs` line 693 ignores `win.location`); scripts have no mouse-cursor coordinate getter.
2. `scriptui_view.rs` does not yet handle `edittext.active = true`, `defaultElement`/`cancelElement`, or arrow/`Enter`/`Escape` keyboard events inside ScriptUI windows. Users click the search field, type to filter live, and click a result row (single-click-to-run ON by default when the Manage drawer is collapsed).
3. Scanning a user `.ecpreset` folder, saving `.ecpreset` files, and saving PNG frames to disk require **Settings ▸ Scripting & Expressions ▸ Allow Scripts to Write Files and Access Network**.

## 3. Architecture & UI Layout

Single self-contained `.jsx` file with clean internal sections:
1. **State & Persistence:** Versioned JSON in `app.settings` (`"Quick Launcher"` / `"state"`):
   `{ version: 1, favorites: [], aliases: {}, userPresetsDir: "", hotkey: "Cmd+Space", clickToRun: true, recent: [] }`.
   Each catalog item has a stable key: `fx:<effectId>`, `bp:<presetId>`, `up:<normalizedPath>`, `act:<actionId>`.
2. **Catalog Builder:** Collects effects (`effect.list`), built-in presets (`anim.builtinPresets`), user presets (`*.ecpreset` from configured folder, catching permission errors gracefully), and curated utility actions.
3. **Fuzzy Search & Ranking:** Deterministic pure function scoring:
   - Exact alias match (`+2000`) > Exact name (`+1200`) > Alias prefix (`+800`) > Name prefix (`+600`) > Alias contains (`+500`) > Acronym/word-start match (`+450`) > Ordered fuzzy subsequence (`+100..+350`) > Category match (`+80`), plus boosts for favorites (`+250`) and recent items (`+100`).
   - Empty query lists Favorites → Recent → Quick Actions → Effects.
4. **Popup UI (`Window("palette", "Quick Launcher", undefined, { resizeable: true })`):**
   - `search` (`edittext`, live `onChanging` filter)
   - `results` (`listbox`, top 16 matches formatted with `★`, `[alias]`, `[FX|Preset|User|Action]`, name, category)
   - Compact 1-row quick toolbar: `Apply`, `Copy Frame`, `Save PNG`, `Save Preset`, `Manage`, `Close`
   - Collapsible `managePanel` (hidden by default): Pin/Unpin Favorite, Alias editor (`Set Alias` / `Clear Alias` with conflict warning), `Single-click runs` checkbox, User Presets Folder picker (`Pick Folder` / `Clear`), Hotkey Binder (`dropdownlist` + `Bind Hotkey` using `shortcuts.set` with conflict feedback)
   - Single-line `status` feedback text
5. **Execution & Error Handling:**
   - Every project-mutating action is wrapped in `app.beginUndoGroup(...)` / `try { ... } finally { app.endUndoGroup(); }`.
   - Closes immediately (`win.close()`) after any successful launch/export/save action.
   - Missing active comp, missing selected layer, missing selected properties, or disabled file-write preference produce clear status messages instead of throwing.
   - All interactive controls carry explicit `{ name: "..." }` IDs for `scriptui.*` automation and automated CLI testing.

## 4. Verification Plan
- Stage with `.\tools\build.ps1 -Name quick-launcher`.
- Verify with `.\tools\test.ps1 -Name quick-launcher`.
- Run automated headless integration test via `effectcraft-cli.exe run --commands` in an isolated `EFFECTCRAFT_CONFIG_DIR`:
  - Open `Quick Launcher.jsx` via `script.run`
  - Inspect controls via `scriptui.list` / `scriptui.get`
  - Test live search filtering (`scriptui.set` on `search`)
  - Test toggling `manage`, setting an alias (`"cc"`), pinning a favorite, persisting via `app.settings`, and verifying the alias ranks #1 on reload
  - Test applying an effect to a solid layer and verifying the effect exists on the layer + the popup closed
  - Test `copyFrame` utility button on a comp + verifying the popup closed
  - Test graceful error message when saving PNG/preset without permission or without selection.
