// What a menu command a script runs sees, and what the script sees right after it.
var OUT = [];
function line(s) { OUT.push(s); }
function r(v) { if (v instanceof Array) { var o = []; for (var i = 0; i < v.length; i++) o.push(r(v[i])); return o.join(","); } return typeof v === "number" ? String(Math.round(v * 1000) / 1000) : String(v); }
function quad(k, l) { var o = new Shape(); o.vertices = [[k, k], [k + l, k], [k + l, k + l], [k, k + l]]; o.closed = true; return o; }
var SW = ["enabled", "audioEnabled", "solo", "locked", "shy", "quality", "samplingQuality", "blendingMode", "threeDLayer", "adjustmentLayer", "guideLayer", "motionBlur", "effectsActive", "collapseTransformation", "frameBlendingType", "preserveTransparency", "trackMatteType", "timeRemapEnabled", "label", "startTime", "inPoint", "outPoint", "stretch", "threeDPerChar"];
function key(p) { var o = p.numKeys + "k", n = p.numKeys; for (var k = 1; k <= n; k++) if (n < 5 || k === 1 || k === n) o += " " + r(p.keyTime(k)) + "=" + r(p.keyValue(k)) + "/" + p.keyInInterpolationType(k) % 10 + p.keyOutInterpolationType(k) % 10; return o; }
function brief(p) { return p.name.indexOf("Part") === 0 ? p.name : p.matchName.replace("ADBE ", "").replace("Vector ", "").replace("Mask Atom", "Mask " + p.name.replace(/\D/g, "")); }
function rows(g, deep) { var o = []; if (g) for (var i = 1; i <= g.numProperties; i++) { var p = g.property(i), s = brief(p); if (deep && p.property("ADBE Vectors Group")) s += "(" + rows(p.property("ADBE Vectors Group"), true) + ")"; o.push(s); } return o.join(";"); }
function mode(v) { for (var k in BlendingMode) if (BlendingMode[k] === v) return k; return v; }
function facts(l) {
  var f = {}, i, t = l.transform;
  for (i = 0; i < SW.length; i++) { var v; try { v = l[SW[i]]; } catch (e) { v = "-"; } if (SW[i] === "blendingMode") v = mode(v); if (v !== undefined) f[SW[i]] = r(v); }
  f.at = l.index; f.kind = l.matchName;
  var T = ["anchorPoint", "position", "scale", "rotation", "opacity"]; for (i = 0; i < T.length; i++) { var p = t[T[i]]; try { f[T[i]] = (p.numKeys ? key(p) : r(p.value)) + (p.expression ? " expr " + p.expression + " " + p.expressionEnabled : ""); if (p.isSeparationLeader && p.dimensionsSeparated) f[T[i]] += " separated"; } catch (e) { f[T[i]] = "-"; } }
  // (Of a layer in space it is the turn around Z, which has a name of its own.)
  if (l.threeDLayer) delete f.rotation;
  var m = l.property("ADBE Mask Parade"); if (m) { f.masks = ""; for (i = 1; i <= m.numProperties; i++) { var a = m.property(i); f.masks += brief(a) + ":" + a.maskMode % 100 + (a.inverted ? "i" : "") + (a.locked ? "l" : "") + (a.rotoBezier ? "r" : "") + " " + a.property("ADBE Mask Shape").value.vertices.length + (a.property("ADBE Mask Shape").value.closed ? "c" : "o") + ";"; } }
  f.effects = rows(l.property("ADBE Effect Parade")); f.markers = l.property("ADBE Marker") ? l.property("ADBE Marker").numKeys : 0;
  if (l.property("ADBE Root Vectors Group")) f.contents = rows(l.property("ADBE Root Vectors Group"), true);
  var x = l.property("ADBE Text Properties"); if (x) { x = x.property("ADBE Text Animators"); f.animators = ""; for (i = 1; i <= x.numProperties; i++) f.animators += "(" + rows(x.property(i).property("ADBE Text Selectors")) + ")"; }
  return f;
}
function all(c) { var o = []; for (var i = 1; i <= c.numLayers; i++) o.push([c.layer(i), facts(c.layer(i))]); return o; }
function same(a, b) { return a === b || a.id === b.id; }
function told(c, before) {
  var now = all(c), o = [], i, j, k;
  var names = [], news = 0, usual = {enabled: "true", audioEnabled: "true", solo: "false", locked: "false", shy: "false", quality: "4614", samplingQuality: "4812", blendingMode: "NORMAL", threeDLayer: "false", adjustmentLayer: "false", guideLayer: "false", motionBlur: "false", effectsActive: "true", frameBlendingType: "4012", preserveTransparency: "false", trackMatteType: "5012", timeRemapEnabled: "false", startTime: "0", inPoint: "0", outPoint: "4", stretch: "100", threeDPerChar: "false", rotation: "0", opacity: "100", scale: "100,100,100", at: 1};
  function called(l) { for (var n = 0; n < names.length; n++) if (names[n][0] === l.id) return names[n][1]; return "?"; }
  for (i = 0; i < before.length; i++) names.push([before[i][2], before[i][3]]);
  for (i = 0; i < before.length; i++) { for (j = 0; j < now.length && before[i][2] !== now[j][0].id; j++) {} if (j === now.length) o.push("-" + before[i][3]); }
  for (j = 0; j < now.length; j++) {
    for (i = 0; i < before.length && before[i][2] !== now[j][0].id; i++) {}
    var f = now[j][1], d = [];
    if (i === before.length) { names.push([now[j][0].id, "new" + ++news]); for (k in f) if (f[k] !== "" && f[k] !== "-" && f[k] !== 0 && k !== "at" && k !== "collapseTransformation" && f[k] !== usual[k]) d.push(k + " " + f[k]); o.push("+new" + news + " {" + d.join(", ") + "}"); }
    else { for (k in f) if (k !== "at" && f[k] !== before[i][1][k]) d.push(k + " " + before[i][1][k] + " > " + f[k]); if (d.length) o.push(called(now[j][0]) + " {" + d.join(", ") + "}"); }
  }
  var order = []; for (j = 0; j < now.length; j++) order.push(called(now[j][0])); o.push("order " + order.join("/"));
  var s = [], L = c.selectedLayers, P = c.selectedProperties; for (i = 0; i < L.length; i++) s.push(called(L[i])); var props = []; for (i = 0; i < P.length; i++) { var q = P[i], n = brief(q); try { if (q.selectedKeys && q.selectedKeys.length) n += "[" + q.selectedKeys.join(",") + "]"; } catch (e) {} props.push("." + n); }
  s = s.concat(props.sort());
  o.push("selected " + s.join(" "));
  return o.join(" | ");
}
var C = null, N = 0;
function comp() {
  if (C) { try { C.remove(); } catch (e) {} } N++;
  var inner = app.project.items.addComp("Inner", 100, 60, 1, 4, 25); inner.layers.addSolid([0, 1, 0], "in", 50, 30, 1);
  var c = C = app.project.items.addComp("Commands", 400, 300, 1, 4, 25);
  var o = {c: c}; o.pre = c.layers.add(inner); o.pre.name = "pre";
  o.solid = c.layers.addSolid([1, 0, 0], "solid", 100, 80, 1);
  o.shape = c.layers.addShape(); o.shape.name = "shape"; var R = o.shape.property("ADBE Root Vectors Group"), g;
  for (var i = 1; i <= 2; i++) { g = R.addProperty("ADBE Vector Group"); g.name = "Part " + i; g = R.property(i); g.property("ADBE Vectors Group").addProperty("ADBE Vector Shape - Rect"); g.property("ADBE Vectors Group").addProperty("ADBE Vector Graphic - Fill"); }
  o.text = c.layers.addText("Two words"); o.text.name = "text";
  var D = o.text.property("Source Text"), d = D.value; d.font = "ArialMT"; d.fontSize = 40; d.applyStroke = false; d.applyFill = true; d.fillColor = [1, 1, 1]; D.setValue(d);
  var M = o.solid.property("ADBE Mask Parade"); M.addProperty("ADBE Mask Atom").property("ADBE Mask Shape").setValue(quad(10, 40)); M.addProperty("ADBE Mask Atom").property("ADBE Mask Shape").setValue(quad(20, 30));
  o.solid.property("ADBE Effect Parade").addProperty("ADBE Slider Control"); o.solid.property("ADBE Effect Parade").addProperty("ADBE Gaussian Blur 2");
  var s = o.solid.transform.scale; s.setValueAtTime(0, [50, 50]); s.setValueAtTime(1, [100, 100]); s.setValueAtTime(3, [80, 20]);
  o.solid.transform.opacity.expression = "50 + time * 10";
  c.openInViewer(); c.time = 1; none(c); return o;
}
function none(c) { var P = c.selectedProperties, i; for (i = P.length - 1; i >= 0; i--) try { P[i].selected = false; } catch (e) {} var L = c.selectedLayers; for (i = L.length - 1; i >= 0; i--) L[i].selected = false; }
var PICK = {
  nothing: function (o) {},
  text: function (o) { o.text.selected = true; }, solid: function (o) { o.solid.selected = true; }, shape: function (o) { o.shape.selected = true; }, pre: function (o) { o.pre.selected = true; },
  two: function (o) { o.text.selected = true; o.solid.selected = true; },
  mask: function (o) { o.solid.property("ADBE Mask Parade").property(1).selected = true; },
  effect: function (o) { o.solid.property("ADBE Effect Parade").property(1).selected = true; },
  group: function (o) { o.shape.property("ADBE Root Vectors Group").property(1).selected = true; },
  groups: function (o) { o.shape.property("ADBE Root Vectors Group").property(1).selected = true; o.shape.property("ADBE Root Vectors Group").property(2).selected = true; },
  position: function (o) { o.solid.transform.position.selected = true; }, opacity: function (o) { o.solid.transform.opacity.selected = true; },
  keys: function (o) { o.solid.transform.scale.setSelectedAtKey(1, true); o.solid.transform.scale.setSelectedAtKey(2, true); }
};
function one(id, name, pick) {
  try {
    var o = comp(), b = all(o.c), i; for (i = 0; i < b.length; i++) { b[i][2] = b[i][0].id; b[i][3] = b[i][0].name; }
    var items = app.project.numItems, queued = app.project.renderQueue.numItems;
    PICK[pick](o); app.findMenuCommandId("Duplicate"); app.executeCommand(id);
    var s = told(o.c, b); if (app.project.numItems !== items) { s += " | items +" + (app.project.numItems - items); }
    if (app.project.renderQueue.numItems !== queued) s += " | queued +" + (app.project.renderQueue.numItems - queued);
    s += " | comp " + o.c.width + "x" + o.c.height + " " + r(o.c.duration) + " work " + r(o.c.workAreaStart) + "+" + r(o.c.workAreaDuration) + " at " + r(o.c.time) + (!(app.project.activeItem instanceof CompItem) || app.project.activeItem.id === o.c.id ? "" : " front " + app.project.activeItem.name);
    line(id + " " + name + " @" + pick + ": " + s);
  } catch (e) { line(id + " " + name + " @" + pick + " ERROR " + e.message + " line " + e.line); }
}
var LIST = [
  [3781, "Create Shapes from Text", "text"], [2933, "Create Masks from Text", "text"], [2767, "Null Object", "solid"], [2767, "Null Object", "nothing"], [3736, "Shape Layer", "solid"], [2279, "Adjustment Layer", "nothing"], [2279, "Adjustment Layer", "solid"],
  [2367, "New Mask", "solid"], [2448, "Reset Mask", "mask"], [2368, "Remove Mask", "mask"], [2369, "Remove All Masks", "solid"], [2443, "Mask Subtract", "mask"], [2052, "Mask Inverted", "mask"], [2454, "Mask Locked", "mask"], [2455, "Lock Other Masks", "mask"], [3053, "RotoBezier", "mask"], [2374, "Closed", "mask"],
  [3741, "Group Shapes", "groups"], [3742, "Ungroup Shapes", "group"],
  [2044, "Draft", "two"], [2042, "Wireframe", "solid"], [10208, "Bicubic", "solid"], [2054, "Hide Other Video", "solid"], [10451, "Disable Expressions", "solid"], [2113, "Shy", "two"], [2114, "Lock", "solid"], [2059, "Video", "two"], [2566, "Solo", "solid"], [2062, "Effect", "solid"], [2160, "Collapse", "pre"], 
  [2605, "Reset", "solid"], [3766, "Flip Horizontal", "two"], [3767, "Flip Vertical", "shape"], [3819, "Center In View", "pre"], [10312, "Center Anchor Point", "text"], [2156, "Fit to Comp", "pre"], [2732, "Fit to Comp Width", "pre"], [2733, "Fit to Comp Height", "pre"],
  [2153, "Enable Time Remapping", "pre"], [2135, "Time-Reverse Layer", "solid"], [3695, "Freeze Frame", "pre"], [4027, "Freeze On Last Frame", "pre"], [2291, "Frame Mix", "pre"], [2541, "3D Layer", "two"], [3081, "Guide Layer", "solid"], [2157, "Add Marker", "solid"], [2190, "Preserve Transparency", "solid"], [2781, "Next Blending Mode", "solid"], [2782, "Previous Blending Mode", "solid"],
  [2016, "Bring to Front", "solid"], [2018, "Bring Forward", "solid"], [2019, "Send Backward", "text"], [2017, "Send to Back", "text"],
  [2072, "Remove All effects", "solid"], [2701, "Set Keyframe", "position"], [2226, "Toggle Hold", "keys"], [2509, "Easy Ease", "keys"], [2510, "Easy Ease In", "keys"], [4215, "Exponential Scale", "keys"], [3693, "Time-Reverse Keyframes", "keys"], [2639, "Convert Expression to Keyframes", "opacity"], [3764, "Separate Dimensions", "position"],
  [3737, "Per-character 3D", "text"], [3020, "Animate Position", "text"], [3042, "Animate Opacity", "text"], [3698, "Animate Blur", "text"], [3041, "Wiggly", "text"],
  [21, "Clear", "text"], [21, "Clear", "mask"], [21, "Clear", "effect"], [21, "Clear", "keys"], [21, "Clear", "group"], [2080, "Duplicate", "two"], [2080, "Duplicate", "mask"], [2080, "Duplicate", "effect"], [2080, "Duplicate", "group"], [2158, "Split Layer", "two"], [2613, "Lift Work Area", "solid"], [2614, "Extract Work Area", "solid"], [23, "Select All", "nothing"], [2004, "Deselect All", "two"], [2436, "Select Label Group", "solid"],
  [2012, "Set Poster Time", "nothing"], [2360, "Trim Comp to Work Area", "nothing"], [4170, "Crop Comp to Selected Layer Bounds", "solid"], [2161, "Add to Render Queue", "nothing"], [4153, "Protected Region", "nothing"], [2139, "New Folder", "nothing"]
];
var FROM = typeof CMDS_FROM === "number" ? CMDS_FROM : 0, TO = typeof CMDS_TO === "number" ? CMDS_TO : LIST.length;
for (var n = FROM; n < TO && n < LIST.length; n++) one(LIST[n][0], LIST[n][1], LIST[n][2]);
OUT.join("\n");
