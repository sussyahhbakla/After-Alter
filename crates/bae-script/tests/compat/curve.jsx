// What panels that put a curve on the selected keyframes do, all of it over the public scripting interface: the ease
// between two keys read as a cubic bezier, a curve put on every selected property at once, read back. curve.txt has what
// After Effects 26.2.1 says to it.
(function () {
  var c = app.project.items.addComp("Curve", 400, 300, 1, 4, 25), solid = c.layers.addSolid([1, 0.5, 0], "solid", 60, 60, 1), shape = c.layers.addShape(), out = [];
  function round(v) {
    if (v instanceof Shape) return round(v.vertices);
    if (!(v instanceof Array)) return String(Math.round(v * 100) / 100);
    for (var i = 0, o = []; i < v.length; i++) o.push(round(v[i]));
    return "[" + o.join(" ") + "]";
  }
  solid.property("ADBE Effect Parade").addProperty("ADBE Color Control");
  shape.property("ADBE Root Vectors Group").addProperty("ADBE Vector Group");
  var parts = ["ADBE Vector Graphic - G-Fill", "ADBE Vector Shape - Group"];
  for (var i = 0; i < parts.length; i++) shape.property("ADBE Root Vectors Group").property(1).property("ADBE Vectors Group").addProperty(parts[i]);
  var vectors = shape.property("ADBE Root Vectors Group").property(1).property("ADBE Vectors Group"), small = new Shape(), large = new Shape();
  small.vertices = [[0, 0], [50, 0], [50, 50]]; large.vertices = [[0, 0], [90, 0], [50, 90]];
  var props = [
    [solid.property("ADBE Transform Group").property("ADBE Opacity"), 0, 80, 20],
    [solid.property("ADBE Effect Parade").property(1).property(1), [1, 0, 0, 1], [0, 0.5, 1, 1], [0.2, 0.2, 0.2, 1]],
    [vectors.property(1).property("ADBE Vector Grad Start Pt"), [0, 0], [60, 80], [10, 80]],
    [vectors.property(2).property("ADBE Vector Shape"), small, large, small]
  ];
  for (var i = 0; i < props.length; i++) for (var k = 0; k < 3; k++) props[i][0].setValueAtTime([0, 1, 3][k], props[i][k + 1]);
  for (var i = 0; i < props.length; i++) for (var k = 1; k <= 3; k++) props[i][0].setSelectedAtKey(k, true);

  // As a panel finds them: what is selected and has two keys or more of it selected.
  var chosen = [], all = c.selectedProperties;
  for (var i = 0; i < all.length; i++) if (all[i].propertyType === PropertyType.PROPERTY && all[i].selectedKeys.length > 1) chosen.push(all[i]);
  chosen.sort(function (a, b) { return a.matchName < b.matchName ? -1 : 1; });
  // How far it is from one key to the next, a number for each ease: what a linear key says of its speed, over its time.
  function ways(p, a, b) {
    var was = [p.keyOutTemporalEase(a), p.keyInTemporalEase(b), p.keyInTemporalEase(a), p.keyOutTemporalEase(b)], o = [];
    p.setInterpolationTypeAtKey(a, KeyframeInterpolationType.LINEAR); p.setInterpolationTypeAtKey(b, KeyframeInterpolationType.LINEAR);
    var linear = p.keyOutTemporalEase(a);
    for (var d = 0; d < linear.length; d++) o.push(linear[d].speed);
    return o;
  }
  function read(p, a, b, speeds) {
    var o = p.keyOutTemporalEase(a)[0], i = p.keyInTemporalEase(b)[0], x1 = o.influence / 100, x2 = i.influence / 100;
    return round([x1, o.speed / speeds[0] * x1, 1 - x2, 1 - i.speed / speeds[0] * x2]);
  }
  function put(p, a, b, q, speeds) {
    var from = [], to = [];
    for (var d = 0; d < speeds.length; d++) {
      from.push(new KeyframeEase(q[1] / q[0] * speeds[d], q[0] * 100));
      to.push(new KeyframeEase((1 - q[3]) / (1 - q[2]) * speeds[d], (1 - q[2]) * 100));
    }
    p.setTemporalEaseAtKey(a, p.keyInTemporalEase(a), from); p.setTemporalEaseAtKey(b, to, p.keyOutTemporalEase(b));
  }
  function eases(p) {
    for (var k = 1, o = []; k <= p.numKeys; k++) {
      var a = p.keyInTemporalEase(k), b = p.keyOutTemporalEase(k), s = [];
      for (var d = 0; d < a.length; d++) s.push(round([a[d].speed, a[d].influence, b[d].speed, b[d].influence]));
      o.push(s.join("+"));
    }
    return o.join(" ");
  }
  var speeds = [], curves = [["smooth", [0.33, 0, 0.16, 1]], ["back", [0.6, -0.28, 0.735, 1.4]], ["sharp", [0.9, 0.1, 0.95, 0.2]]];
  for (var i = 0; i < chosen.length; i++) {
    var p = chosen[i];
    speeds.push([ways(p, 1, 2), ways(p, 2, 3)]);
    out.push(p.matchName + ": type " + (p.propertyValueType - 6400) + ", keys " + p.selectedKeys.join(" ") + ", eases " + p.keyInTemporalEase(1).length + ", linear " + eases(p));
  }
  for (var n = 0; n < curves.length; n++) {
    app.beginUndoGroup("Curve");
    for (var i = 0; i < chosen.length; i++) for (var k = 0; k < 2; k++) put(chosen[i], k + 1, k + 2, curves[n][1], speeds[i][k]);
    app.endUndoGroup();
    for (var i = 0; i < chosen.length; i++) {
      var p = chosen[i], v = [];
      for (var t = 1; t <= 5; t++) v.push(round(p.valueAtTime(t / 2, true)));
      out.push(curves[n][0] + " " + p.matchName + ": " + read(p, 1, 2, speeds[i][0]) + " | " + eases(p) + " | " + v.join(" "));
    }
  }
  return out.join("\n");
})();
