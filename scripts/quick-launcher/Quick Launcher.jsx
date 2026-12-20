// Quick Launcher: compact, dark searchable launcher bar for effects, animation
// presets, favorites, aliases, preset saving, and quick frame export.
//
// Auto-hotkey: on first run once installed in Scripts/, automatically binds
// Cmd+Space (Ctrl+Space on Windows/Linux, Cmd+Space on macOS) if unbound and
// conflict-free. You can also change or rebind it inside the Gear (Manage) drawer
// or in Edit ▸ Keyboard Shortcuts.
//
// Author: Rik-rut | License: MIT OR Apache-2.0
// Settings: app.settings section "Quick Launcher", key "state" (JSON, version 1).

(function quickLauncher(thisObj) {
  var SCRIPT_NAME = "Quick Launcher.jsx";
  var SECTION = "Quick Launcher";
  var KEY = "state";
  var MAX_RESULTS = 10;
  var MAX_RECENT = 12;
  var MAX_ALIAS_LEN = 24;
  var DEFAULT_HOTKEY = "Cmd+Space"; // Cmd = Ctrl on Windows/Linux, Cmd on macOS
  var HOTKEY_PRESETS = ["Cmd+Space", "Ctrl+Space", "Cmd+Alt+Space", "Ctrl+Alt+Space"];

  // ------------------------------------------------------------------ state

  function defaultState() {
    return {
      version: 1,
      favorites: [],
      aliases: {},
      userPresetsDir: "",
      hotkey: DEFAULT_HOTKEY,
      clickToRun: true,
      autoBound: false,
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
    if (typeof doc.autoBound === "boolean") {
      st.autoBound = doc.autoBound;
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

  // ------------------------------------------------------------------ auto-bind hotkey

  // Automatically binds Cmd+Space (Ctrl+Space on Windows/Linux) the first time
  // the installed script runs, as long as it has no binding yet and the chord
  // has no conflicts. Safe to call repeatedly; never clobbers user shortcuts.
  function ensureAutoHotkey(st) {
    if (st.autoBound) return;
    try {
      var mine = app.run("shortcuts.list", { query: SCRIPT_NAME });
      if (!mine || !mine.commands || mine.commands.length === 0) {
        // Script is not yet installed inside Scripts/ (cannot be shortcut-bound).
        return;
      }
      var existing = mine.commands[0].keys;
      if (existing instanceof Array && existing.length > 0) {
        st.hotkey = String(existing[0]);
        st.autoBound = true;
        saveState(st);
        return;
      }
      var check = app.run("shortcuts.list", { keys: DEFAULT_HOTKEY });
      if (check && check.count === 0) {
        app.run("shortcuts.set", {
          command: "file.runScript",
          params: { name: SCRIPT_NAME },
          keys: DEFAULT_HOTKEY
        });
        st.hotkey = DEFAULT_HOTKEY;
        st.autoBound = true;
        saveState(st);
      }
    } catch (e) {
      // Non-fatal: user can bind manually via Gear drawer or Edit > Keyboard Shortcuts.
    }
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

  function fuzzySubseqScore(query, text) {
    var qi = 0;
    var score = 0;
    var prevMatch = -2;
    for (var ti = 0; ti < text.length && qi < query.length; ti++) {
      if (text.charAt(ti) === query.charAt(qi)) {
        var bonus = 10;
        if (ti === 0) bonus += 25;
        else {
          var prev = text.charAt(ti - 1);
          if (prev === " " || prev === "-" || prev === "_" || prev === "/" || prev === ":") bonus += 18;
        }
        if (ti === prevMatch + 1) bonus += 16;
        score += bonus;
        prevMatch = ti;
        qi++;
      }
    }
    if (qi < query.length) return -1;
    return Math.max(1, score - Math.floor((text.length - query.length) * 0.5));
  }

  function scoreItem(item, query, st) {
    var q = String(query || "").toLowerCase().replace(/^\s+|\s+$/g, "");
    if (!q) return -1;
    var alias = String(st.aliases[item.key] || "").toLowerCase();
    var fav = isFavorite(st, item.key);
    var recIdx = indexOfStr(st.recent, item.key);
    var boost = (fav ? 250 : 0) + (recIdx >= 0 ? (100 - recIdx * 5) : 0);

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

  function requireSelectedLayer(statusFn) {
    var c = activeComp();
    if (!c) {
      statusFn("Open a composition first.");
      return null;
    }
    if (c.selectedLayers.length === 0) {
      statusFn("Select a layer first.");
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
    if (!activeComp()) {
      statusFn("Open a composition first.");
      return false;
    }
    try {
      app.run("comp.copyFrame", {});
      return true;
    } catch (e) {
      statusFn("Copy Frame failed: " + friendlyError(e));
      return false;
    }
  }

  function runSavePng(statusFn) {
    if (!activeComp()) {
      statusFn("Open a composition first.");
      return false;
    }
    var picked;
    try {
      picked = File.saveDialog("Save current frame as PNG", "*.png");
    } catch (e) {
      statusFn(friendlyError(e));
      return false;
    }
    if (!picked) {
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
    if (!requireSelectedLayer(statusFn)) return false;
    var picked;
    try {
      picked = File.saveDialog("Save selected properties/effects as preset", "*.ecpreset");
    } catch (e) {
      statusFn(friendlyError(e));
      return false;
    }
    if (!picked) {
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
    } else if (!activeComp()) {
      statusFn("Open a composition first.");
      return false;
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
    if (!item) return false;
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
      warning = "Could not load effects: " + errMsg(e);
    }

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
      // Optional on older builds.
    }

    if (st.userPresetsDir) {
      var userScan = scanUserPresets(st.userPresetsDir);
      for (var u = 0; u < userScan.items.length; u++) items.push(userScan.items[u]);
      if (userScan.warning && !warning) warning = userScan.warning;
    }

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

    return { items: items, warning: warning };
  }

  function formatRow(item, st) {
    var fav = isFavorite(st, item.key) ? "★ " : "";
    var alias = st.aliases[item.key] ? "[" + st.aliases[item.key] + "] " : "";
    var suffix = item.kind === "fx" ? "" : item.kind === "preset" ? "  (Preset)" : item.kind === "user" ? "  (User)" : "  (Action)";
    return fav + alias + item.name + suffix;
  }

  // ------------------------------------------------------------------ vector icons (onDraw)

  function fillBox(g, x, y, w, h, color) {
    var b = g.newBrush(g.BrushType.SOLID_COLOR, color);
    g.newPath();
    g.rectPath(x, y, w, h);
    g.fillPath(b);
  }

  function strokeBox(g, x, y, w, h, color, width) {
    var p = g.newPen(g.PenType.SOLID_COLOR, color, width || 1);
    g.newPath();
    g.rectPath(x, y, w, h);
    g.strokePath(p);
  }

  function drawSearchIcon(g, w, h) {
    fillBox(g, 0, 0, w, h, [0.06, 0.06, 0.07, 1.0]);
    var cx = w * 0.44;
    var cy = h * 0.44;
    var r = 6.2;
    var pen = g.newPen(g.PenType.SOLID_COLOR, [0.92, 0.92, 0.94, 1.0], 2.2);
    g.newPath();
    g.ellipsePath(cx - r, cy - r, r * 2, r * 2);
    g.strokePath(pen);
    g.newPath();
    g.moveTo(cx + r * 0.68, cy + r * 0.68);
    g.lineTo(w - 6, h - 6);
    g.strokePath(pen);
  }

  function drawCameraIcon(g, w, h) {
    fillBox(g, 0, 0, w, h, [0.06, 0.06, 0.07, 1.0]);
    var col = [0.76, 0.76, 0.80, 1.0];
    var bg = [0.06, 0.06, 0.07, 1.0];
    // Body + top hump
    fillBox(g, 7, 11, 18, 12, col);
    fillBox(g, 12, 8, 8, 4, col);
    // Lens cutout
    var brush = g.newBrush(g.BrushType.SOLID_COLOR, bg);
    g.newPath();
    g.ellipsePath(12.5, 13.5, 7, 7);
    g.fillPath(brush);
    var dot = g.newBrush(g.BrushType.SOLID_COLOR, col);
    g.newPath();
    g.ellipsePath(14.5, 15.5, 3, 3);
    g.fillPath(dot);
  }

  function drawImageIcon(g, w, h) {
    fillBox(g, 0, 0, w, h, [0.06, 0.06, 0.07, 1.0]);
    var col = [0.76, 0.76, 0.80, 1.0];
    strokeBox(g, 7, 9, 18, 14, col, 1.6);
    var b = g.newBrush(g.BrushType.SOLID_COLOR, col);
    // Mountain peaks
    g.newPath();
    g.moveTo(9, 21);
    g.lineTo(14, 14);
    g.lineTo(18, 18);
    g.lineTo(20.5, 15.5);
    g.lineTo(23, 21);
    g.closePath();
    g.fillPath(b);
    // Sun dot
    g.newPath();
    g.ellipsePath(17.5, 11.5, 2.8, 2.8);
    g.fillPath(b);
  }

  function drawSaveIcon(g, w, h) {
    fillBox(g, 0, 0, w, h, [0.06, 0.06, 0.07, 1.0]);
    var col = [0.76, 0.76, 0.80, 1.0];
    var pen = g.newPen(g.PenType.SOLID_COLOR, col, 2.0);
    // Down arrow
    g.newPath();
    g.moveTo(16, 8);
    g.lineTo(16, 17);
    g.strokePath(pen);
    g.newPath();
    g.moveTo(11.5, 13.5);
    g.lineTo(16, 18);
    g.lineTo(20.5, 13.5);
    g.strokePath(pen);
    // Tray
    g.newPath();
    g.moveTo(8, 18);
    g.lineTo(8, 22);
    g.lineTo(24, 22);
    g.lineTo(24, 18);
    g.strokePath(pen);
  }

  function drawGearIcon(g, w, h, active) {
    fillBox(g, 0, 0, w, h, active ? [0.16, 0.16, 0.19, 1.0] : [0.06, 0.06, 0.07, 1.0]);
    var col = active ? [0.95, 0.95, 0.98, 1.0] : [0.76, 0.76, 0.80, 1.0];
    var cx = w * 0.5;
    var cy = h * 0.5;
    var b = g.newBrush(g.BrushType.SOLID_COLOR, col);
    // 8 teeth
    var pen = g.newPen(g.PenType.SOLID_COLOR, col, 3.0);
    for (var i = 0; i < 8; i++) {
      var a = (i * Math.PI) / 4;
      g.newPath();
      g.moveTo(cx + Math.cos(a) * 4.5, cy + Math.sin(a) * 4.5);
      g.lineTo(cx + Math.cos(a) * 8.0, cy + Math.sin(a) * 8.0);
      g.strokePath(pen);
    }
    g.newPath();
    g.ellipsePath(cx - 5.2, cy - 5.2, 10.4, 10.4);
    g.fillPath(b);
    var hole = g.newBrush(g.BrushType.SOLID_COLOR, active ? [0.16, 0.16, 0.19, 1.0] : [0.06, 0.06, 0.07, 1.0]);
    g.newPath();
    g.ellipsePath(cx - 2.6, cy - 2.6, 5.2, 5.2);
    g.fillPath(hole);
  }

  function drawAccentIcon(g, w, h, hasQuery) {
    // Sleek dark-tinted corner tile with crisp cyan-blue chevron/close mark.
    fillBox(g, 0, 0, w, h, [0.09, 0.11, 0.14, 1.0]);
    var blue = [0.20, 0.65, 0.96, 1.0];
    if (hasQuery) {
      // Crisp play/launch triangle (matches the reference accent icon feel)
      var pen = g.newPen(g.PenType.SOLID_COLOR, blue, 2.0);
      g.newPath();
      g.moveTo(11, 9);
      g.lineTo(23, 16);
      g.lineTo(11, 23);
      g.closePath();
      g.strokePath(pen);
    } else {
      // Clean X to dismiss when search is empty
      var xpen = g.newPen(g.PenType.SOLID_COLOR, blue, 2.0);
      g.newPath();
      g.moveTo(11, 11);
      g.lineTo(21, 21);
      g.strokePath(xpen);
      g.newPath();
      g.moveTo(21, 11);
      g.lineTo(11, 21);
      g.strokePath(xpen);
    }
  }

  // ------------------------------------------------------------------ startup guards

  var state = loadState();
  // Auto-bind Ctrl+Space / Cmd+Space once installed in Scripts/ (even if no layer selected).
  ensureAutoHotkey(state);

  var startComp = activeComp();
  var hasComp = !!startComp;
  var hasLayer = !!(startComp && startComp.selectedLayers.length > 0);
  var loaded = hasLayer ? buildCatalog(state) : { items: [], warning: "" };
  var catalog = loaded.items;
  var currentMatches = [];
  var selectedItem = null;
  var refreshing = false;
  var manageOpen = false;
  var hasQuery = false;

  // ------------------------------------------------------------------ compact UI

  var win = new Window("palette", "Quick Launcher", undefined, { resizeable: false });
  win.orientation = "column";
  win.alignChildren = ["fill", "top"];
  win.spacing = 0;
  win.margins = [0, 0, 0, 0];

  // Top bar:
  //   With layer selected: [🔍 | search input | camera | image | save | gear | accent]
  //   Without layer:       [camera | image | save | gear | accent] + warning strip below
  var topBar = win.add("group", undefined, { name: "topBar" });
  topBar.orientation = "row";
  topBar.alignChildren = ["fill", "center"];
  topBar.spacing = 0;
  topBar.margins = [4, 4, 4, 4];
  topBar.onDraw = function () {
    var g = this.graphics;
    var sz = this.size;
    fillBox(g, 0, 0, sz.width, sz.height, [0.06, 0.06, 0.07, 1.0]);
    strokeBox(g, 0, 0, sz.width, sz.height, [0.42, 0.42, 0.46, 1.0], 1);
  };

  var searchIcon = topBar.add("group");
  searchIcon.preferredSize = [30, 32];
  searchIcon.alignment = ["left", "center"];
  searchIcon.visible = hasLayer;
  searchIcon.onDraw = function () {
    drawSearchIcon(this.graphics, this.size.width, this.size.height);
  };

  var search = topBar.add("edittext", undefined, "", { name: "search" });
  search.preferredSize = [220, 26];
  search.alignment = ["fill", "center"];
  search.visible = hasLayer;
  search.helpTip = "Type an effect, preset, action, or alias (e.g. cc, gb, blur)";

  var copyBtn = topBar.add("button", undefined, "", { name: "copyFrame" });
  copyBtn.preferredSize = [32, 32];
  copyBtn.alignment = [hasLayer ? "right" : "left", "center"];
  copyBtn.helpTip = "Copy current frame to clipboard";
  copyBtn.onDraw = function () {
    drawCameraIcon(this.graphics, this.size.width, this.size.height);
  };

  var pngBtn = topBar.add("button", undefined, "", { name: "savePng" });
  pngBtn.preferredSize = [32, 32];
  pngBtn.alignment = [hasLayer ? "right" : "left", "center"];
  pngBtn.helpTip = "Save current frame as PNG";
  pngBtn.onDraw = function () {
    drawImageIcon(this.graphics, this.size.width, this.size.height);
  };

  var savePresetBtn = topBar.add("button", undefined, "", { name: "savePreset" });
  savePresetBtn.preferredSize = [32, 32];
  savePresetBtn.alignment = [hasLayer ? "right" : "left", "center"];
  savePresetBtn.helpTip = "Save selected properties/effects as .ecpreset";
  savePresetBtn.onDraw = function () {
    drawSaveIcon(this.graphics, this.size.width, this.size.height);
  };

  var manageBtn = topBar.add("button", undefined, "", { name: "manage" });
  manageBtn.preferredSize = [32, 32];
  manageBtn.alignment = [hasLayer ? "right" : "left", "center"];
  manageBtn.helpTip = "Favorites, aliases, presets folder, and hotkey";
  manageBtn.onDraw = function () {
    drawGearIcon(this.graphics, this.size.width, this.size.height, manageOpen);
  };

  var accentBtn = topBar.add("button", undefined, "", { name: "apply" });
  accentBtn.preferredSize = [34, 32];
  accentBtn.alignment = [hasLayer ? "right" : "left", "center"];
  accentBtn.helpTip = hasLayer ? "Apply top match (or close when search is empty)" : "Close";
  accentBtn.onDraw = function () {
    drawAccentIcon(this.graphics, this.size.width, this.size.height, hasLayer && hasQuery);
  };

  // Collapsible results container (HIDDEN until user starts typing!)
  var resultsPanel = win.add("group", undefined, { name: "resultsPanel" });
  resultsPanel.orientation = "column";
  resultsPanel.alignChildren = ["fill", "top"];
  resultsPanel.spacing = 2;
  resultsPanel.margins = [6, 4, 6, 6];
  resultsPanel.visible = false;
  resultsPanel.onDraw = function () {
    var g = this.graphics;
    var sz = this.size;
    fillBox(g, 0, 0, sz.width, sz.height, [0.10, 0.10, 0.12, 1.0]);
    strokeBox(g, 0, 0, sz.width, sz.height, [0.36, 0.36, 0.40, 1.0], 1);
  };

  var sectionHeader = resultsPanel.add("group");
  sectionHeader.preferredSize = [400, 18];
  sectionHeader.onDraw = function () {
    var g = this.graphics;
    var blue = g.newBrush(g.BrushType.SOLID_COLOR, [0.20, 0.65, 0.96, 1.0]);
    g.newPath();
    g.ellipsePath(4, 6, 6, 6);
    g.fillPath(blue);
    var labelPen = g.newPen(g.PenType.SOLID_COLOR, [0.62, 0.64, 0.68, 1.0], 1);
    var label = currentMatches.length > 0 ? "Effects & Actions" : "No matches";
    g.drawString(label, labelPen, 16, 2, g.font);
  };

  var results = resultsPanel.add("listbox", undefined, [], { name: "results" });
  results.preferredSize = [400, 160];
  results.helpTip = "Click to apply (or select to manage when Settings is open)";

  // Collapsible Manage / Settings drawer (hidden by default)
  var managePanel = win.add("group", undefined, { name: "managePanel" });
  managePanel.orientation = "column";
  managePanel.alignChildren = ["fill", "top"];
  managePanel.spacing = 5;
  managePanel.margins = [8, 8, 8, 8];
  managePanel.visible = false;
  managePanel.onDraw = function () {
    var g = this.graphics;
    var sz = this.size;
    fillBox(g, 0, 0, sz.width, sz.height, [0.11, 0.11, 0.13, 1.0]);
    strokeBox(g, 0, 0, sz.width, sz.height, [0.36, 0.36, 0.40, 1.0], 1);
  };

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
  aliasInput.characters = 8;
  aliasInput.helpTip = "Short keyword for the selected item (e.g. cc)";
  var setAliasBtn = aliasRow.add("button", undefined, "Set", { name: "setAlias" });
  var clearAliasBtn = aliasRow.add("button", undefined, "Clear", { name: "clearAlias" });

  var presetRow = managePanel.add("group");
  presetRow.orientation = "row";
  presetRow.alignChildren = ["left", "center"];
  presetRow.spacing = 4;
  presetRow.add("statictext", undefined, "Presets:");
  var pickFolderBtn = presetRow.add("button", undefined, "Pick Folder", { name: "pickPresetsFolder" });
  var clearFolderBtn = presetRow.add("button", undefined, "Clear", { name: "clearPresetsFolder" });
  var folderLabel = presetRow.add("statictext", undefined, state.userPresetsDir || "(none)", { name: "presetsFolder" });
  folderLabel.preferredSize = [160, 18];

  var hkRow = managePanel.add("group");
  hkRow.orientation = "row";
  hkRow.alignChildren = ["left", "center"];
  hkRow.spacing = 4;
  hkRow.add("statictext", undefined, "Hotkey:");
  var hkDrop = hkRow.add("dropdownlist", undefined, HOTKEY_PRESETS, { name: "hotkeyChoice" });
  var hkIdx = indexOfStr(HOTKEY_PRESETS, state.hotkey);
  hkDrop.selection = hkIdx >= 0 ? hkIdx : 0;
  var bindHkBtn = hkRow.add("button", undefined, "Bind Hotkey", { name: "bindHotkey" });

  // Compact status / warning strip (used for "No layer is selected." and errors)
  var statusRow = win.add("group", undefined, { name: "statusRow" });
  statusRow.orientation = "row";
  statusRow.alignChildren = ["fill", "center"];
  statusRow.margins = [10, 6, 10, 6];
  statusRow.visible = false;
  statusRow.onDraw = function () {
    var g = this.graphics;
    var sz = this.size;
    fillBox(g, 0, 0, sz.width, sz.height, [0.30, 0.30, 0.31, 1.0]);
    strokeBox(g, 0, 0, sz.width, sz.height, [0.52, 0.52, 0.55, 1.0], 1);
  };
  var status = statusRow.add("statictext", undefined, "", { name: "status" });
  status.alignment = ["fill", "center"];
  status.preferredSize = [hasLayer ? 380 : 150, 16];

  function setStatus(msg) {
    var text = String(msg || "");
    status.text = text;
    statusRow.visible = text.length > 0;
    win.layout.layout(true);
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
    var q = String(query || "").replace(/^\s+|\s+$/g, "");
    hasQuery = q.length > 0;

    if (!hasQuery) {
      currentMatches = [];
      selectedItem = null;
      refreshing = true;
      results.removeAll();
      refreshing = false;
      resultsPanel.visible = false;
      syncManageControls();
      win.layout.layout(true);
      return;
    }

    var scored = [];
    for (var i = 0; i < catalog.length; i++) {
      var item = catalog[i];
      var sc = scoreItem(item, q, state);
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
      results.visible = true;
      resultsPanel.visible = true;
    } else {
      selectedItem = null;
      results.visible = false;
      resultsPanel.visible = true;
    }
    refreshing = false;
    syncManageControls();
    win.layout.layout(true);
  }

  function runAndClose(item) {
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
      runAndClose(selectedItem);
    } else {
      setStatus("Selected: " + selectedItem.name);
    }
  };

  accentBtn.onClick = function () {
    if (hasQuery && selectedItem) {
      runAndClose(selectedItem);
    } else {
      win.close(2);
    }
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
    win.layout.layout(true);
    if (manageOpen) {
      setStatus(hasLayer ? "Settings open — type to search, click items to pin/alias." : "Settings open — select a layer to apply effects.");
    } else if (!hasComp) {
      setStatus("No active composition.");
    } else if (!hasLayer) {
      setStatus("No layer is selected.");
    } else {
      setStatus("");
    }
  };

  pinBtn.onClick = function () {
    if (!selectedItem) {
      setStatus("Type and select an item first.");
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
    setStatus(state.clickToRun ? "Single-click runs enabled." : "Click blue arrow to run selected.");
  };

  setAliasBtn.onClick = function () {
    if (!selectedItem) {
      setStatus("Type and select an item first.");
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
    var keys = hkDrop.selection ? hkDrop.selection.text : DEFAULT_HOTKEY;
    try {
      var res = app.run("shortcuts.set", {
        command: "file.runScript",
        params: { name: SCRIPT_NAME },
        keys: keys
      });
      state.hotkey = keys;
      state.autoBound = true;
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

  if (!hasComp) {
    setStatus("No active composition.");
  } else if (!hasLayer) {
    setStatus("No layer is selected.");
  } else if (loaded.warning) {
    setStatus(loaded.warning);
  }

  // Forward-compatible focus hint (honored once EffectCraft adds ScriptUI focus support).
  if (hasLayer) {
    try { search.active = true; } catch (e) {}
  }

  win.show();
})(this);
