// Quick Launcher Bridge: lightweight localhost TCP bridge installed in
// %APPDATA%\EffectCraft\Scripts\Startup\ so the native Quick Launcher overlay
// app can query live selection/effects and apply actions in normal EffectCraft
// launches (requires Settings ▸ Scripting & Expressions ▸ Allow Scripts to
// Write Files and Access Network).
//
// Author: Rik-rut | License: MIT OR Apache-2.0

(function quickLauncherBridge() {
  var SECTION = "Quick Launcher Bridge";
  var KEY = "connection";

  // Generate a random 32-char hex per-launch session token (no external deps).
  function makeToken() {
    var hex = "0123456789abcdef";
    var out = "";
    var seed = (new Date().getTime() ^ 0x5f3759df) >>> 0;
    for (var i = 0; i < 32; i++) {
      seed = (Math.imul ? Math.imul(seed ^ (seed >>> 15), 2246822519) : ((seed * 1664525 + 1013904223) >>> 0)) >>> 0;
      var mix = (seed ^ Math.floor(Math.random() * 65536)) & 15;
      out += hex.charAt(mix);
    }
    return out;
  }

  var server;
  try {
    server = new Socket();
  } catch (e) {
    // Scripting network access is disabled — fail quietly so EffectCraft starts cleanly.
    return;
  }

  if (!server.listen(0, "UTF-8") || !server.port) {
    return;
  }

  var TOKEN = makeToken();
  var PORT = server.port;

  try {
    app.settings.saveSetting(SECTION, KEY, JSON.stringify({
      version: 1,
      port: PORT,
      token: TOKEN
    }));
  } catch (e) {
    try { server.close(); } catch (e2) {}
    return;
  }

  function activeComp() {
    var c = app.project.activeItem;
    return c instanceof CompItem ? c : null;
  }

  function handleRequest(req) {
    if (!req || typeof req !== "object") return { ok: false, error: "Invalid request" };
    if (req.token !== TOKEN) return { ok: false, error: "Unauthorized" };
    var op = String(req.op || "");
    var p = req.params || {};

    try {
      if (op === "ping") {
        return { ok: true, result: { pong: true, version: app.version } };
      }
      if (op === "state") {
        var c = activeComp();
        return {
          ok: true,
          result: {
            hasComp: !!c,
            compName: c ? c.name : "",
            selectedLayers: c ? c.selectedLayers.length : 0
          }
        };
      }
      if (op === "catalog") {
        var effects = [];
        try {
          var fx = app.run("effect.list", {});
          if (fx instanceof Array) {
            for (var i = 0; i < fx.length; i++) {
              if (fx[i] && fx[i].id && fx[i].name) {
                effects.push({ id: fx[i].id, name: fx[i].name, category: fx[i].category || "Effect" });
              }
            }
          }
        } catch (eFx) {}

        var presets = [];
        try {
          var bp = app.run("anim.builtinPresets", {});
          if (bp instanceof Array) {
            for (var j = 0; j < bp.length; j++) {
              if (bp[j] && bp[j].id && bp[j].name) {
                presets.push({ id: bp[j].id, name: bp[j].name, category: bp[j].category || "Preset" });
              }
            }
          }
        } catch (eBp) {}

        return { ok: true, result: { effects: effects, presets: presets } };
      }
      if (op === "exec") {
        var cmdId = String(p.command || "");
        var cmdParams = p.params || {};
        var undoName = p.undo ? String(p.undo) : "";
        if (!cmdId) return { ok: false, error: "Missing command" };
        var res;
        if (undoName) {
          app.beginUndoGroup(undoName);
          try {
            res = app.run(cmdId, cmdParams);
          } finally {
            app.endUndoGroup();
          }
        } else {
          res = app.run(cmdId, cmdParams);
        }
        return { ok: true, result: res === undefined ? null : res };
      }
      return { ok: false, error: "Unknown op: " + op };
    } catch (err) {
      return { ok: false, error: String(err && err.message ? err.message : err) };
    }
  }

  // Expose poll function on global scope for app.scheduleTask (isolated per Startup script).
  this.__qlBridgePoll = function () {
    for (var n = 0; n < 8; n++) {
      var client = server.poll();
      if (!client) break;
      try {
        client.encoding = "UTF-8";
        client.timeout = 2;
        var line = client.readln();
        var reply;
        if (!line) {
          reply = { ok: false, error: "Empty request" };
        } else {
          var req = JSON.parse(line);
          reply = handleRequest(req);
        }
        client.writeln(JSON.stringify(reply));
      } catch (e) {
        try {
          client.writeln(JSON.stringify({ ok: false, error: String(e && e.message ? e.message : e) }));
        } catch (e2) {}
      } finally {
        try { client.close(); } catch (e3) {}
      }
    }
  };

  app.scheduleTask("__qlBridgePoll()", 50, true);

  // Auto-launch the background Quick Launcher overlay helper installed in
  // %APPDATA%\EffectCraft\helpers\effectcraft-helper-quick-launcher.exe.
  // EffectCraft owns its child process and closes it automatically on exit.
  try {
    app.run("effect.helpers.scan", {});
  } catch (eScan) {}
})();
