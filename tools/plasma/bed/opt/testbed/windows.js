// Tells windows.py what KWin knows of its windows, from the lowest to the highest.
var all = workspace.stackingOrder, out = [];
var plain = ["caption", "resourceName", "resourceClass", "desktopFileName", "pid", "active", "minimized", "fullScreen",
  "maximizeMode", "keepAbove", "keepBelow", "skipTaskbar", "skipSwitcher", "skipPager", "modal", "transient", "noBorder",
  "windowType", "layer", "hidden", "dock", "desktopWindow", "normalWindow", "dialog", "utility", "splash", "tooltip",
  "popupWindow", "dropdownMenu", "popupMenu", "onScreenDisplay", "notification", "demandsAttention", "unresponsive",
  "resizeable", "moveable", "minimizable", "maximizable", "closeable", "wantsInput", "excludeFromCapture"];
function box(r) { return [r.x, r.y, r.width, r.height]; }
for (var i = 0; i < all.length; i++) {
  var w = all[i], o = {};
  for (var k = 0; k < plain.length; k++) {
    var v = w[plain[k]];
    if (v !== undefined) o[plain[k]] = v;
  }
  o.object = String(w).replace(/^KWin::/, "").replace(/\(.*$/, "");
  o.id = String(w.internalId);
  o.of = w.transientFor ? String(w.transientFor.internalId) : null;
  o.frame = box(w.frameGeometry);
  o.client = box(w.clientGeometry);
  o.scale = w.output ? w.output.devicePixelRatio : 1;
  o.output = w.output ? w.output.name : null;
  out.push(o);
}
callDBus("org.testbed.Windows", "/", "org.testbed.Windows", "take",
  JSON.stringify({ scale: workspace.screens[0].devicePixelRatio, windows: out }));
