// One effect in many ways: as it comes, with every value moved, and once with each entry of each of its menus and switches.
// NAME (the effect's matchName), OUT (a folder), AT (seconds), STEP (how far values are moved, 1 or less), FROM and MANY (which pictures: a script may only run for 30 seconds)
// are set before it runs. Returns a line "file<TAB>what" for each picture; "MORE" as the last one when there are more.
var W = 160, H = 120, told = [], MOST = 60, nth = 0;
function item(name) { for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name === name) return app.project.item(i); return null; }
function shape(l, kind, size, at, color) {
  var g = l.property("ADBE Root Vectors Group").addProperty("ADBE Vector Group"), v = g.property("ADBE Vectors Group");
  v.addProperty("ADBE Vector Shape - " + kind).property("ADBE Vector " + kind + " Size").setValue(size);
  v.addProperty("ADBE Vector Graphic - Fill").property("ADBE Vector Fill Color").setValue(color); g.property("ADBE Vector Transform Group").property("ADBE Vector Position").setValue(at);
}
// Colours of every kind with hard edges, letters, a grey ramp; nothing in the outer 12 pixels.
function material(name, f) {
  var c = item(name); if (c) return c; c = app.project.items.addComp(name, W, H, 1, 2, 25); var l = c.layers.addShape(), x, y;
  shape(l, "Ellipse", [40, 40], [26, -10], [1, 1, 1]); shape(l, "Ellipse", [30, 50], [-30, 12], [0.02, 0.1, 0.02]); shape(l, "Rect", [40, 14], [44, 36], [0.1, 0.8, 0.2]); for (x = 0; x < 6; x++) shape(l, "Rect", [14, 14], [x * 14 - 60, 38], [x / 5, x / 5, x / 5]);
  for (y = 0; y < 6; y++) for (x = 0; x < 8; x++) shape(l, "Rect", [17.5, 16.5], [x * 17 - 59.5, y * 16 - 40], f(x / 7, y / 5));
  return c;
}
var picture = material("_picture", function (x, y) { return [x, y, (1 - x) * (0.3 + 0.7 * y)]; }), map = material("_map", function (x, y) { return [y, y * 0.5 + x * 0.5, x * x]; });
function draw(what, change) {
  var me = nth++; if (me < FROM || me >= MOST || me >= FROM + MANY) return; var c = app.project.items.addComp("fx", W, H, 1, 2, 25), l = null, e, file;
  try {
    var b = c.layers.add(map); b.enabled = false; l = c.layers.add(picture);
    var m = l.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"), s = new Shape(); s.vertices = [[30, 25], [130, 40], [110, 95], [40, 90]]; s.closed = true; m.property("ADBE Mask Shape").setValue(s); m.maskMode = MaskMode.NONE;
    e = l.property("ADBE Effect Parade").addProperty(NAME); link(e); if (change) change(e);
    file = me + ".png"; c.saveFrameToPng(AT, new File(OUT + "/" + file)); told.push(file + "\t" + what);
  } catch (x) { told.push("-\t" + what + "\t" + x.toString()); }
  c.remove();
}
function every(g, f) { for (var i = 1; i <= g.numProperties; i++) { var p = g.property(i); if (p.matchName === "ADBE Effect Built In Params") continue; if (p.numProperties) every(p, f); else if (p.propertyType === PropertyType.PROPERTY) f(p, i); } }
// The second layer and the mask where the effect asks for one.
function link(e) { every(e, function (p) { try { if (p.propertyValueType === PropertyValueType.LAYER_INDEX) p.setValue(2); else if (p.propertyValueType === PropertyValueType.MASK_INDEX) p.setValue(1); } catch (x) {} }); }
// A percentage goes from 0 to 1 as a switch does; only the percentage keeps 0.35.
function percent(p) { if (p.minValue !== 0 || p.maxValue !== 1) return false; var v = p.value, k; p.setValue(0.35); k = p.value; p.setValue(v); return Math.abs(k - 0.35) < 0.01; }
function menu(p) { return p.propertyValueType === PropertyValueType.OneD && p.hasMin && p.hasMax && p.maxValue - p.minValue <= 40 && p.minValue >= 0 && p.minValue <= 1 && p.maxValue % 1 === 0 && p.minValue % 1 === 0 && p.value % 1 === 0 && (p.minValue === 1 || p.maxValue === 1) && !percent(p); }
function moved(e) {
  every(e, function (p) {
    try {
      var v = p.value, t = p.propertyValueType, r;
      if (t === PropertyValueType.OneD && !menu(p)) { r = p.hasMin && p.hasMax ? p.maxValue - p.minValue : 1e9; if (/Threshold/.test(p.name)) r = r > 1 ? 10 : 0.05; r = STEP * (r > 400 ? Math.max(12, Math.abs(v) * 0.5) : (r > 1 ? r * 0.3 : r * 0.4)); p.setValue(p.hasMax && v + r > p.maxValue ? Math.max(p.minValue, v - r) : v + r); }
      else if (t === PropertyValueType.TwoD_SPATIAL || t === PropertyValueType.TwoD) p.setValue([v[0] - (v[0] * 0.2 + 5) * STEP, v[1] + 11 * STEP]);
      else if (t === PropertyValueType.COLOR) p.setValue([1 - v[0] * 0.7, 0.4 + 0.3 * v[1], 0.05 + 0.1 * v[2], 1]);
    } catch (x) {}
  });
}
draw("as it comes"); draw("moved", moved);
(function () {
  var c = app.project.items.addComp("ask", W, H, 1, 2, 25), l = c.layers.add(picture), n = 0, list = [], e = l.property("ADBE Effect Parade").addProperty(NAME);
  every(e, function (p) { if (menu(p)) list.push([n, p.name, p.minValue, p.maxValue, p.value]); n++; }); c.remove();
  for (var i = 0; i < list.length; i++) for (var v = list[i][2]; v <= list[i][3]; v++) if (v !== list[i][4]) (function (at, name, v) {
    draw(name + " = " + v, function (e) { var k = 0; moved(e); every(e, function (p) { if (k++ === at) p.setValue(v); }); });
  })(list[i][0], list[i][1], v);
})();
if (nth > FROM + MANY && FROM + MANY < MOST) told.push("MORE"); told.join("\n");
