// __NAME__: __DESCRIPTION__
//
// Dockable ScriptUI panel for EffectCraft (Window ▸ __NAME__.jsx).
// Also runs as a floating palette when launched via File ▸ Scripts.
// Author: __AUTHOR__ | License: MIT OR Apache-2.0

(function (thisObj) {
  var ui = thisObj instanceof Panel
    ? thisObj
    : new Window("palette", "__NAME__", undefined, { resizeable: true });
  ui.orientation = "column";
  ui.alignChildren = ["fill", "top"];
  ui.spacing = 6;
  ui.margins = 10;

  var applyBtn = ui.add("button", undefined, "Apply", { name: "apply" });
  var status = ui.add("statictext", undefined, "Select layers in an active comp.", { name: "status" });

  applyBtn.onClick = function () {
    var comp = app.project.activeItem;
    if (!(comp instanceof CompItem)) {
      status.text = "Open or select a composition first.";
      return;
    }
    var layers = comp.selectedLayers;
    if (layers.length === 0) {
      status.text = "Select at least one layer.";
      return;
    }

    app.beginUndoGroup("__NAME__");
    try {
      for (var i = 0; i < layers.length; i++) {
        // Replace with your panel's action.
        layers[i].comment = "__NAME__";
      }
      status.text = "Updated " + layers.length + " layer(s).";
    } finally {
      app.endUndoGroup();
    }
  };

  if (ui instanceof Window) {
    ui.show();
  } else {
    ui.layout.layout(true);
  }
})(this);
