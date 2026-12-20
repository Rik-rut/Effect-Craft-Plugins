// __NAME__: __DESCRIPTION__
//
// EffectCraft script (File ▸ Scripts ▸ __NAME__.jsx).
// Author: __AUTHOR__ | License: MIT OR Apache-2.0

(function () {
  var comp = app.project.activeItem;
  if (!(comp instanceof CompItem)) {
    writeLn("__NAME__: no active composition.");
    return;
  }

  var layers = comp.selectedLayers;
  if (layers.length === 0) {
    writeLn("__NAME__: select at least one layer.");
    return;
  }

  app.beginUndoGroup("__NAME__");
  try {
    for (var i = 0; i < layers.length; i++) {
      // Replace with your script's action.
      layers[i].comment = "__NAME__";
    }
    writeLn("__NAME__: updated " + layers.length + " layer(s).");
  } finally {
    app.endUndoGroup();
  }
})();
