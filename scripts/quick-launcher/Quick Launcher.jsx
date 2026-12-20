// Quick Launcher: lightweight searchable popup for effects, animation presets,
// utility actions, favorites, custom aliases, preset saving, and quick frame export.
//
// Install: File ▸ Scripts ▸ Install Script File… (copies to Scripts/ so it appears
// in File ▸ Scripts ▸ Quick Launcher.jsx and can be bound to a hotkey in
// Edit ▸ Keyboard Shortcuts, e.g. Ctrl+Space / Cmd+Space).
//
// Author: Rik-rut | License: MIT OR Apache-2.0
// Settings: app.settings section "Quick Launcher", key "state" (JSON, version 1).

(function quickLauncher(thisObj) {
  var SCRIPT_NAME = "Quick Launcher.jsx";
  var SECTION = "Quick Launcher";
  var KEY = "state";
  var MAX_RESULTS = 16;
  var MAX_RECENT = 12;
  var MAX_ALIAS_LEN = 24;
  var HOTKEY_PRESETS = ["Cmd+Space", "Ctrl+Space", "Cmd+Alt+Space", "Ctrl+Alt+Space"];

  // ------------------------------------------------------------------ state

  function defaultState() {
    return {
      version: 1,
      favorites: [],
      aliases: {},
      userPresetsDir: "",
      hotkey: "Cmd+Space",
      clickToRun: true,
      recent: []
    };
  }

  function cleanAlias(raw) {
    var s = String(raw === undefined || raw === null ? "" : raw).replace(/^\s+|\s+$/g, "").toLowerCase();
    if (!s || s.length > MAX_ALIAS_LEN) return "";
    return s;
  }

  function sanitizeState(doc) {
    var st = defaultState();
    if (!doc || typeof doc !== "object") return st;
    if (doc.favorites instanceof Array) {
      var seenFav = {};
      for (var i = 0; i < doc.favorites.length; i++) {
        var fk = String(doc.favorites[i] || "");
        if (fk && !seenFav["k:" + fk]) {
          seenFav["k:" + fk] = true;
          st.favorites.push(fk);
        }
      }
    }
    if (doc.aliases && typeof doc.aliases === "object") {
      for (var id in doc.aliases) {
        if (Object.prototype.hasOwnProperty.call(doc.aliases, id)) {
          var a = cleanAlias(doc.aliases[id]);
          if (a) st.aliases[id] = a;
        }
      }
    }
    if (typeof doc.userPresetsDir === "string") {
      st.userPresetsDir = doc.userPresetsDir;
    }
    if (typeof doc.hotkey === "string" && doc.hotkey.replace(/^\s+|\s+$/g, "")) {
      st.hotkey = doc.hotkey.replace(/^\s+|\s+$/g, "");
    }
    if (typeof doc.clickToRun === "boolean") {
      st.clickToRun = doc.clickToRun;
    }
    if (doc.recent instanceof Array) {
      var seenRec = {};
      for (var r = 0; r < doc.recent.length && st.recent.length < MAX_RECENT; r++) {
        var rk = String(doc.recent[r] || "");
        if (rk && !seenRec["k:" + rk]) {
          seenRec["k:" + rk] = true;
          st.recent.push(rk);
        }
      }
    }
    return st;
  }

  function loadState() {
    try {
      if (!app.settings.haveSetting(SECTION, KEY)) return defaultState();
      var raw = app.settings.getSetting(SECTION, KEY);
      return sanitizeState(JSON.parse(raw));
    } catch (e) {
      return defaultState();
    }
  }

  function saveState(st) {
    try {
      app.settings.saveSetting(SECTION, KEY, JSON.stringify(st));
    } catch (e) {
      // Non-fatal in read-only sessions.
    }
  }

  function indexOfStr(arr, target) {
    for (var i = 0; i < arr.length; i++) {
      if (arr[i] === target) return i;
    }
    return -1;
  }

  function isFavorite(st, key) {
    return indexOfStr(st.favorites, key) >= 0;
  }

  function toggleFavorite(st, key) {
    var idx = indexOfStr(st.favorites, key);
    if (idx >= 0) {
      st.favorites.splice(idx, 1);
      saveState(st);
      return false;
    }
    st.favorites.unshift(key);
    saveState(st);
    return true;
  }

  function recordRecent(st, key) {
    var idx = indexOfStr(st.recent, key);
    if (idx >= 0) st.recent.splice(idx, 1);
    st.recent.unshift(key);
    if (st.recent.length > MAX_RECENT) st.recent.length = MAX_RECENT;
    saveState(st);
  }

  function setAliasFor(st, key, rawAlias) {
    var alias = cleanAlias(rawAlias);
    if (!alias) {
      delete st.aliases[key];
      saveState(st);
      return { cleared: true, alias: "", conflict: null };
    }
    var conflict = null;
    for (var other in st.aliases) {
      if (Object.prototype.hasOwnProperty.call(st.aliases, other) && other !== key && st.aliases[other] === alias) {
        conflict = other;
        delete st.aliases[other];
      }
    }
    st.aliases[key] = alias;
    saveState(st);
    return { cleared: false, alias: alias, conflict: conflict };
  }

  // ------------------------------------------------------------------ fuzzy search

  function acronymOf(text) {
    var words = String(text || "").split(/[\s\-_\/:&]+/);
    var out = "";
    for (var i = 0; i < words.length; i++) {
      if (words[i].length > 0) out += words[i].charAt(0).toLowerCase();
    }
    return out;
  }

  // Returns -1 if no match, otherwise a higher-is-better integer score.
  function fuzzySubseqScore(query, text) {
    var q = query;
    var t = text;
    var qi = 0;
    var score = 0;
    var prevMatch = -2;
    for (var ti = 0; ti < t.length && qi < q.length; ti++) {
      if (t.charAt(ti) === q.charAt(qi)) {
        var bonus = 10;
        if (ti === 0) bonus += 25;
        else {
          var prev = t.charAt(ti - 1);
          if (prev === " " || prev === "-" || prev === "_" || prev === "/" || prev === ":") bonus += 18;
        }
        if (ti === prevMatch + 1) bonus += 16;
        score += bonus;
        prevMatch = ti;
        qi++;
      }
    }
    if (qi < q.length) return -1;
    // Slightly prefer tighter matches.
    return Math.max(1, score - Math.floor((t.length - q.length) * 0.5));
  }

  function scoreItem(item, query, st) {
    var q = String(query || "").toLowerCase().replace(/^\s+|\s+$/g, "");
    var alias = String(st.aliases[item.key] || "").toLowerCase();
    var fav = isFavorite(st, item.key);
    var recIdx = indexOfStr(st.recent, item.key);
    var boost = (fav ? 250 : 0) + (recIdx >= 0 ? (100 - recIdx * 5) : 0);

    if (!q) {
      var emptyBase = item.kind === "action" ? 40 : item.kind === "user" ? 30 : item.kind === "preset" ? 20 : 10;
      return boost + emptyBase;
    }

    var nameL = item.nameL;
    var catL = item.categoryL;
    var idL = item.idL;
    var acr = item.acronym;
    var base = -1;

    if (alias && alias === q) base = 2000;
    else if (nameL === q) base = 1200;
    else if (alias && alias.indexOf(q) === 0) base = 850;
    else if (nameL.indexOf(q) === 0) base = 620;
    else if (alias && alias.indexOf(q) >= 0) base = 520;
    else if (acr && acr === q) base = 500;
    else if (acr && acr.indexOf(q) === 0) base = 440;
    else {
      var parts = q.split(/\s+/);
      var allInHay = true;
      var hay = nameL + " " + catL + " " + idL + (alias ? " " + alias : "");
      for (var p = 0; p < parts.length; p++) {
        if (hay.indexOf(parts[p]) < 0) {
          allInHay = false;
          break;
        }
      }
      if (allInHay) {
        var idx = nameL.indexOf(parts[0]);
        base = idx >= 0 ? 360 - Math.min(idx, 120) : 180;
      } else {
        var sub = fuzzySubseqScore(q, nameL);
        if (sub >= 0) base = 100 + Math.min(sub, 240);
        else if (alias) {
          var subA = fuzzySubseqScore(q, alias);
          if (subA >= 0) base = 140 + Math.min(subA, 220);
        }
      }
    }

    if (base < 0) return -1;
    return base + boost;
  }

  function makeItem(key, kind, name, category, target, idText) {
    return {
      key: key,
      kind: kind, // "fx" | "preset" | "user" | "action"
      name: String(name || ""),
      nameL: String(name || "").toLowerCase(),
      category: String(category || ""),
      categoryL: String(category || "").toLowerCase(),
      idL: String(idText || target || "").toLowerCase(),
      acronym: acronymOf(name),
      target: target
    };
  }

  // ------------------------------------------------------------------ error helpers

  function errMsg(e) {
    if (!e) return "Unknown error.";
    return String(e.message ? e.message : e);
  }

  function isFileGateError(msg) {
    var m = String(msg || "").toLowerCase();
    return m.indexOf("allow scripts to write files") >= 0 || m.indexOf("permission") >= 0;
  }

  function friendlyError(e) {
    var msg = errMsg(e);
    if (isFileGateError(msg)) {
      return "Enable Settings > Scripting & Expressions > Allow Scripts to Write Files and Access Network.";
    }
    return msg;
  }

  // ------------------------------------------------------------------ actions

  function activeComp() {
    var c = app.project.activeItem;
    return c instanceof CompItem ? c : null;
  }

  function requireActiveComp(statusFn) {
    var c = activeComp();
    if (!c) {
      statusFn("Open or select a composition first.");
      return null;
    }
    return c;
  }

  function requireSelectedLayer(statusFn) {
    var c = requireActiveComp(statusFn);
    if (!c) return null;
    if (c.selectedLayers.length === 0) {
      statusFn("Select at least one layer first.");
      return null;
    }
    return c;
  }

  function ensureExtension(path, ext) {
    var p = String(path || "");
    if (!p) return "";
    if (p.toLowerCase().slice(-ext.length) !== ext.toLowerCase()) return p + ext;
    return p;
  }

  function runCopyFrame(statusFn) {
    if (!requireActiveComp(statusFn)) return false;
    try {
      app.run("comp.copyFrame", {});
      return true;
    } catch (e) {
      statusFn("Copy Frame failed: " + friendlyError(e));
      return false;
    }
  }

  function runSavePng(statusFn) {
    var comp = requireActiveComp(statusFn);
    if (!comp) return false;
    var picked;
    try {
      picked = File.saveDialog("Save current frame as PNG", "*.png");
    } catch (e) {
      statusFn(friendlyError(e));
      return false;
    }
    if (!picked) {
      statusFn("Save PNG cancelled.");
      return false;
    }
    var outPath = ensureExtension(picked.fsName || String(picked), ".png");
    try {
      app.run("comp.saveFrameAs", { path: outPath });
      return true;
    } catch (e) {
      statusFn("Save PNG failed: " + friendlyError(e));
      return false;
    }
  }

  function runSavePreset(statusFn) {
    if (!requireActiveComp(statusFn)) return false;
    var picked;
    try {
      picked = File.saveDialog("Save selected properties/effects as preset", "*.ecpreset");
    } catch (e) {
      statusFn(friendlyError(e));
      return false;
    }
    if (!picked) {
      statusFn("Save Preset cancelled.");
      return false;
    }
    var outPath = ensureExtension(picked.fsName || String(picked), ".ecpreset");
    var baseName = outPath.replace(/^.*[\\/]/, "").replace(/\.ecpreset$/i, "");
    try {
      app.run("anim.savePreset", { path: outPath, name: baseName });
      return true;
    } catch (e) {
      statusFn("Save Preset failed: " + friendlyError(e));
      return false;
    }
  }

  function runEngineCommand(cmdId, params, undoName, needLayer, statusFn) {
    if (needLayer) {
      if (!requireSelectedLayer(statusFn)) return false;
    } else if (cmdId.indexOf("layer.new") === 0 || cmdId.indexOf("comp.") === 0) {
      if (!requireActiveComp(statusFn)) return false;
    }
    app.beginUndoGroup(undoName);
    try {
      app.run(cmdId, params || {});
      return true;
    } catch (e) {
      statusFn(undoName + " failed: " + friendlyError(e));
      return false;
    } finally {
      app.endUndoGroup();
    }
  }

  function executeItem(item, st, statusFn) {
    if (!item) {
      statusFn("Select an item first.");
      return false;
    }
    var ok = false;
    if (item.kind === "fx") {
      ok = runEngineCommand("effect.apply", { effect: item.target }, "Apply " + item.name, true, statusFn);
    } else if (item.kind === "preset") {
      ok = runEngineCommand("anim.applyBuiltinPreset", { preset: item.target }, "Apply " + item.name, true, statusFn);
    } else if (item.kind === "user") {
      ok = runEngineCommand("anim.applyPreset", { path: item.target }, "Apply " + item.name, true, statusFn);
    } else if (item.kind === "action") {
      if (item.target === "__copyFrame__") ok = runCopyFrame(statusFn);
      else if (item.target === "__savePng__") ok = runSavePng(statusFn);
      else if (item.target === "__savePreset__") ok = runSavePreset(statusFn);
      else if (item.target === "__newNull__") ok = runEngineCommand("layer.newNull", {}, "New Null", false, statusFn);
      else if (item.target === "__newAdjustment__") ok = runEngineCommand("layer.newAdjustment", {}, "New Adjustment Layer", false, statusFn);
      else if (item.target === "__newSolid__") ok = runEngineCommand("layer.newSolid", {}, "New Solid", false, statusFn);
      else if (item.target === "__newText__") ok = runEngineCommand("layer.newText", { text: "Text" }, "New Text Layer", false, statusFn);
      else if (item.target === "__newShape__") ok = runEngineCommand("layer.newShape", { kind: "rect" }, "New Shape Layer", false, statusFn);
      else if (item.target === "__precompose__") ok = runEngineCommand("layer.precompose", {}, "Pre-compose", true, statusFn);
      else if (item.target === "__centerAnchor__") ok = runEngineCommand("layer.centerAnchor", {}, "Center Anchor Point", true, statusFn);
      else if (item.target === "__centerLayer__") ok = runEngineCommand("layer.transform", { op: "center" }, "Center Layer", true, statusFn);
      else if (item.target === "__fitComp__") ok = runEngineCommand("layer.transform", { op: "fit" }, "Fit to Comp", true, statusFn);
      else if (item.target === "__resetTransform__") ok = runEngineCommand("layer.transform", { op: "reset" }, "Reset Transform", true, statusFn);
      else if (item.target === "__duplicate__") ok = runEngineCommand("edit.duplicate", {}, "Duplicate", true, statusFn);
      else if (item.target === "__splitLayer__") ok = runEngineCommand("edit.splitLayer", {}, "Split Layer", true, statusFn);
      else if (item.target === "__purge__") {
        try {
          app.run("edit.purge", { what: "all", wait: true });
          ok = true;
        } catch (e) {
          statusFn("Purge failed: " + friendlyError(e));
        }
      }
    }
    if (ok) recordRecent(st, item.key);
    return ok;
  }

  // ------------------------------------------------------------------ catalog builder

  function scanUserPresets(dirPath) {
    var out = [];
    var warning = "";
    if (!dirPath) return { items: out, warning: warning };
    try {
      var root = new Folder(dirPath);
      if (!root.exists) return { items: out, warning: "User presets folder not found." };
      var entries = root.getFiles();
      for (var i = 0; i < entries.length; i++) {
        var entry = entries[i];
        var fs = entry.fsName || String(entry);
        if (entry instanceof Folder) {
          var sub = entry.getFiles("*.ecpreset");
          for (var j = 0; j < sub.length; j++) {
            var sp = sub[j].fsName || String(sub[j]);
            var sn = sp.replace(/^.*[\\/]/, "").replace(/\.ecpreset$/i, "");
            var cat = (fs.replace(/^.*[\\/]/, "")) || "User Presets";
            out.push(makeItem("up:" + sp, "user", sn, cat, sp, sn));
          }
        } else if (/\.ecpreset$/i.test(fs)) {
          var name = fs.replace(/^.*[\\/]/, "").replace(/\.ecpreset$/i, "");
          out.push(makeItem("up:" + fs, "user", name, "User Presets", fs, name));
        }
      }
    } catch (e) {
      warning = friendlyError(e);
    }
    return { items: out, warning: warning };
  }

  function buildCatalog(st) {
    var items = [];
    var warning = "";

    // 1. Utility actions
    items.push(makeItem("act:copyFrame", "action", "Copy Frame to Clipboard", "Export", "__copyFrame__", "copy frame clipboard snapshot"));
    items.push(makeItem("act:savePng", "action", "Save Frame as PNG", "Export", "__savePng__", "save export png image frame"));
    items.push(makeItem("act:savePreset", "action", "Save Selection as Preset", "Preset", "__savePreset__", "save ecpreset preset"));
    items.push(makeItem("act:newNull", "action", "New Null Object", "Layer", "__newNull__", "null"));
    items.push(makeItem("act:newAdjustment", "action", "New Adjustment Layer", "Layer", "__newAdjustment__", "adj adjustment"));
    items.push(makeItem("act:newSolid", "action", "New Solid Layer", "Layer", "__newSolid__", "solid"));
    items.push(makeItem("act:newText", "action", "New Text Layer", "Layer", "__newText__", "text type"));
    items.push(makeItem("act:newShape", "action", "New Shape Layer", "Layer", "__newShape__", "shape rect"));
    items.push(makeItem("act:precompose", "action", "Pre-compose Selected", "Layer", "__precompose__", "precomp precompose"));
    items.push(makeItem("act:centerAnchor", "action", "Center Anchor Point", "Transform", "__centerAnchor__", "anchor center"));
    items.push(makeItem("act:centerLayer", "action", "Center Layer in Comp", "Transform", "__centerLayer__", "center layer"));
    items.push(makeItem("act:fitComp", "action", "Fit Layer to Comp", "Transform", "__fitComp__", "fit comp"));
    items.push(makeItem("act:resetTransform", "action", "Reset Transform", "Transform", "__resetTransform__", "reset transform"));
    items.push(makeItem("act:duplicate", "action", "Duplicate Selected", "Edit", "__duplicate__", "duplicate dup"));
    items.push(makeItem("act:splitLayer", "action", "Split Layer at CTI", "Edit", "__splitLayer__", "split cut"));
    items.push(makeItem("act:purge", "action", "Purge All Memory & Cache", "Memory", "__purge__", "purge cache clear"));

    // 2. All effects (built-in + loaded WASM plug-ins)
    try {
      var fxList = app.run("effect.list", {});
      if (fxList instanceof Array) {
        for (var i = 0; i < fxList.length; i++) {
          var fx = fxList[i];
          if (fx && fx.id && fx.name) {
            items.push(makeItem("fx:" + fx.id, "fx", fx.name, fx.category || "Effect", fx.id, fx.id));
          }
        }
      }
    } catch (e) {
      warning = "Could not load effect list: " + errMsg(e);
    }

    // 3. Built-in animation presets
    try {
      var bpList = app.run("anim.builtinPresets", {});
      if (bpList instanceof Array) {
        for (var j = 0; j < bpList.length; j++) {
          var bp = bpList[j];
          if (bp && bp.id && bp.name) {
            items.push(makeItem("bp:" + bp.id, "preset", bp.name, bp.category || "Preset", bp.id, bp.id));
          }
        }
      }
    } catch (e) {
      // Optional if older build lacks anim.builtinPresets.
    }

    // 4. User .ecpreset files (optional)
    if (st.userPresetsDir) {
      var userScan = scanUserPresets(st.userPresetsDir);
      for (var u = 0; u < userScan.items.length; u++) items.push(userScan.items[u]);
      if (userScan.warning && !warning) warning = userScan.warning;
    }

    return { items: items, warning: warning };
  }

  function formatRow(item, st) {
    var fav = isFavorite(st, item.key) ? "★ " : "";
    var alias = st.aliases[item.key] ? "[" + st.aliases[item.key] + "] " : "";
    var tag = item.kind === "fx" ? "FX" : item.kind === "preset" ? "Preset" : item.kind === "user" ? "User" : "Action";
    return fav + alias + item.name + "  ·  " + tag + (item.category ? " · " + item.category : "");
  }

  // ------------------------------------------------------------------ UI

  var state = loadState();
  var loaded = buildCatalog(state);
  var catalog = loaded.items;
  var currentMatches = [];
  var selectedItem = null;
  var refreshing = false;
  var manageOpen = false;

  var win = new Window("palette", "Quick Launcher", undefined, { resizeable: true });
  win.orientation = "column";
  win.alignChildren = ["fill", "top"];
  win.spacing = 6;
  win.margins = [10, 10, 10, 10];

  // Row 1: Search bar
  var search = win.add("edittext", undefined, "", { name: "search" });
  search.preferredSize = [460, 26];
  search.helpTip = "Type effect, preset, action, or alias (e.g. cc, gb, copy frame)";

  // Row 2: Results list
  var results = win.add("listbox", undefined, [], { name: "results" });
  results.preferredSize = [460, 220];
  results.helpTip = "Click an item to apply (or select to manage when Manage is open)";

  // Row 3: Compact quick toolbar
  var bar = win.add("group");
  bar.orientation = "row";
  bar.alignChildren = ["left", "center"];
  bar.spacing = 4;

  var applyBtn = bar.add("button", undefined, "Apply", { name: "apply" });
  var copyBtn = bar.add("button", undefined, "Copy Frame", { name: "copyFrame" });
  var pngBtn = bar.add("button", undefined, "Save PNG", { name: "savePng" });
  var savePresetBtn = bar.add("button", undefined, "Save Preset", { name: "savePreset" });
  var manageBtn = bar.add("button", undefined, "Manage", { name: "manage" });
  var closeBtn = bar.add("button", undefined, "Close", { name: "close" });

  // Collapsible management drawer (hidden by default)
  var managePanel = win.add("panel", undefined, "Favorites, Aliases & Setup", { name: "managePanel" });
  managePanel.orientation = "column";
  managePanel.alignChildren = ["fill", "top"];
  managePanel.spacing = 6;
  managePanel.margins = [8, 12, 8, 8];
  managePanel.visible = false;

  var favRow = managePanel.add("group");
  favRow.orientation = "row";
  favRow.alignChildren = ["left", "center"];
  favRow.spacing = 6;
  var pinBtn = favRow.add("button", undefined, "Pin Favorite", { name: "pinFavorite" });
  var clickToRunChk = favRow.add("checkbox", undefined, "Single-click runs", { name: "clickToRun" });
  clickToRunChk.value = !!state.clickToRun;

  var aliasRow = managePanel.add("group");
  aliasRow.orientation = "row";
  aliasRow.alignChildren = ["left", "center"];
  aliasRow.spacing = 4;
  aliasRow.add("statictext", undefined, "Alias:");
  var aliasInput = aliasRow.add("edittext", undefined, "", { name: "aliasInput" });
  aliasInput.characters = 10;
  aliasInput.helpTip = "Short keyword for the selected item (e.g. cc)";
  var setAliasBtn = aliasRow.add("button", undefined, "Set", { name: "setAlias" });
  var clearAliasBtn = aliasRow.add("button", undefined, "Clear", { name: "clearAlias" });

  var presetRow = managePanel.add("group");
  presetRow.orientation = "row";
  presetRow.alignChildren = ["left", "center"];
  presetRow.spacing = 4;
  presetRow.add("statictext", undefined, "User Presets:");
  var pickFolderBtn = presetRow.add("button", undefined, "Pick Folder", { name: "pickPresetsFolder" });
  var clearFolderBtn = presetRow.add("button", undefined, "Clear", { name: "clearPresetsFolder" });
  var folderLabel = presetRow.add("statictext", undefined, state.userPresetsDir || "(none)", { name: "presetsFolder" });
  folderLabel.preferredSize = [180, 18];

  var hkRow = managePanel.add("group");
  hkRow.orientation = "row";
  hkRow.alignChildren = ["left", "center"];
  hkRow.spacing = 4;
  hkRow.add("statictext", undefined, "Hotkey:");
  var hkDrop = hkRow.add("dropdownlist", undefined, HOTKEY_PRESETS, { name: "hotkeyChoice" });
  var hkIdx = indexOfStr(HOTKEY_PRESETS, state.hotkey);
  hkDrop.selection = hkIdx >= 0 ? hkIdx : 0;
  var bindHkBtn = hkRow.add("button", undefined, "Bind Hotkey", { name: "bindHotkey" });

  // Status bar
  var status = win.add("statictext", undefined, "", { name: "status" });
  status.alignment = ["fill", "top"];

  function setStatus(msg) {
    status.text = String(msg || "");
  }

  function syncManageControls() {
    if (!selectedItem) {
      pinBtn.text = "Pin Favorite";
      aliasInput.text = "";
      return;
    }
    pinBtn.text = isFavorite(state, selectedItem.key) ? "Unpin Favorite" : "Pin Favorite";
    aliasInput.text = state.aliases[selectedItem.key] || "";
  }

  function refreshList(query) {
    var scored = [];
    for (var i = 0; i < catalog.length; i++) {
      var item = catalog[i];
      var sc = scoreItem(item, query, state);
      if (sc >= 0) scored.push({ item: item, score: sc });
    }
    scored.sort(function (a, b) {
      if (b.score !== a.score) return b.score - a.score;
      return a.item.nameL < b.item.nameL ? -1 : a.item.nameL > b.item.nameL ? 1 : 0;
    });

    currentMatches = [];
    var limit = Math.min(scored.length, MAX_RESULTS);
    for (var k = 0; k < limit; k++) currentMatches.push(scored[k].item);

    refreshing = true;
    results.removeAll();
    for (var m = 0; m < currentMatches.length; m++) {
      results.add("item", formatRow(currentMatches[m], state));
    }
    if (currentMatches.length > 0) {
      selectedItem = currentMatches[0];
      results.selection = 0;
    } else {
      selectedItem = null;
    }
    refreshing = false;
    syncManageControls();

    if (currentMatches.length === 0) {
      setStatus("No matches for \"" + query + "\".");
    } else {
      setStatus(currentMatches.length + " match(es) — " + catalog.length + " indexed.");
    }
  }

  function runAndMaybeClose(item) {
    if (executeItem(item, state, setStatus)) {
      win.close(1);
    }
  }

  // ------------------------------------------------------------------ events

  search.onChanging = function () {
    refreshList(search.text);
  };
  search.onChange = function () {
    refreshList(search.text);
  };

  results.onChange = function () {
    if (refreshing || !results.selection) return;
    var idx = results.selection.index;
    if (idx < 0 || idx >= currentMatches.length) return;
    selectedItem = currentMatches[idx];
    syncManageControls();
    if (!manageOpen && state.clickToRun) {
      runAndMaybeClose(selectedItem);
    } else {
      setStatus("Selected: " + selectedItem.name);
    }
  };

  applyBtn.onClick = function () {
    runAndMaybeClose(selectedItem);
  };

  copyBtn.onClick = function () {
    if (runCopyFrame(setStatus)) win.close(1);
  };

  pngBtn.onClick = function () {
    if (runSavePng(setStatus)) win.close(1);
  };

  savePresetBtn.onClick = function () {
    if (runSavePreset(setStatus)) win.close(1);
  };

  manageBtn.onClick = function () {
    manageOpen = !manageOpen;
    managePanel.visible = manageOpen;
    manageBtn.text = manageOpen ? "Hide Manage" : "Manage";
    win.layout.layout(true);
    setStatus(manageOpen ? "Manage mode: click items to pin or alias." : "Launch mode ready.");
  };

  closeBtn.onClick = function () {
    win.close(2);
  };

  pinBtn.onClick = function () {
    if (!selectedItem) {
      setStatus("Select an item first.");
      return;
    }
    var pinned = toggleFavorite(state, selectedItem.key);
    var prevKey = selectedItem.key;
    refreshList(search.text);
    for (var i = 0; i < currentMatches.length; i++) {
      if (currentMatches[i].key === prevKey) {
        refreshing = true;
        results.selection = i;
        selectedItem = currentMatches[i];
        refreshing = false;
        break;
      }
    }
    syncManageControls();
    setStatus((pinned ? "Pinned " : "Unpinned ") + selectedItem.name + ".");
  };

  clickToRunChk.onClick = function () {
    state.clickToRun = !!clickToRunChk.value;
    saveState(state);
    setStatus(state.clickToRun ? "Single-click runs enabled." : "Use Apply button to run selected item.");
  };

  setAliasBtn.onClick = function () {
    if (!selectedItem) {
      setStatus("Select an item first.");
      return;
    }
    var res = setAliasFor(state, selectedItem.key, aliasInput.text);
    var prevKey = selectedItem.key;
    refreshList(search.text);
    for (var i = 0; i < currentMatches.length; i++) {
      if (currentMatches[i].key === prevKey) {
        refreshing = true;
        results.selection = i;
        selectedItem = currentMatches[i];
        refreshing = false;
        break;
      }
    }
    syncManageControls();
    if (res.cleared) {
      setStatus("Cleared alias for " + selectedItem.name + ".");
    } else {
      setStatus("Alias \"" + res.alias + "\" bound to " + selectedItem.name + (res.conflict ? " (replaced previous)." : "."));
    }
  };

  clearAliasBtn.onClick = function () {
    aliasInput.text = "";
    setAliasBtn.onClick();
  };

  pickFolderBtn.onClick = function () {
    var folder;
    try {
      folder = Folder.selectDialog("Select your User Presets (.ecpreset) folder");
    } catch (e) {
      setStatus(friendlyError(e));
      return;
    }
    if (!folder) return;
    state.userPresetsDir = folder.fsName || String(folder);
    saveState(state);
    folderLabel.text = state.userPresetsDir;
    loaded = buildCatalog(state);
    catalog = loaded.items;
    refreshList(search.text);
    setStatus(loaded.warning ? loaded.warning : "Loaded presets from " + state.userPresetsDir + ".");
  };

  clearFolderBtn.onClick = function () {
    state.userPresetsDir = "";
    saveState(state);
    folderLabel.text = "(none)";
    loaded = buildCatalog(state);
    catalog = loaded.items;
    refreshList(search.text);
    setStatus("Cleared user presets folder.");
  };

  bindHkBtn.onClick = function () {
    var keys = hkDrop.selection ? hkDrop.selection.text : "Cmd+Space";
    try {
      var res = app.run("shortcuts.set", {
        command: "file.runScript",
        params: { name: SCRIPT_NAME },
        keys: keys
      });
      state.hotkey = keys;
      saveState(state);
      var msg = "Bound " + keys + " to " + SCRIPT_NAME + ".";
      if (res && res.conflicts && res.conflicts.length > 0) {
        msg += " (Replaced " + res.conflicts.length + " conflict(s).)";
      }
      setStatus(msg);
    } catch (e) {
      setStatus("Bind failed (install to Scripts/ first): " + errMsg(e));
    }
  };

  refreshList("");
  if (loaded.warning) {
    setStatus(loaded.warning);
  } else {
    setStatus(currentMatches.length + " shown · " + catalog.length + " indexed. Click to apply.");
  }

  win.show();
})(this);
