// Masks on text layers in After Effects (26.2.1): makes a comp for each case, saves the project and one frame of
// each. In docs/reference/ae/interaction/masks-on-text.md is what came of it. Without a window:
//
//     tools/ae/ae_script --seconds 100 crates/bae-render/tests/ae/masks_on_text.jsx
//     bae render -c "14 per character 3d and mask" --frame 12 --alpha premultiplied -o 14.png <folder>/masks_on_text.aep
//
// AE's pictures have their colours multiplied by the alpha. The font comes with macOS.
var D = Folder.temp.fsName + "/masks_on_text/"; new Folder(D).create();
app.project.bitsPerChannel = 8; try { app.project.linearizeWorkingSpace = false; } catch (e) {}
var FONT = "HiraginoSansGB-W6";
function comp(n) { var c = app.project.items.addComp(n, 640, 360, 1, 2, 25); c.bgColor = [0, 0, 0]; return c; }
function style(l, size) {
  var p = l.property("ADBE Text Properties").property("ADBE Text Document"), d = p.value;
  d.resetCharStyle(); d.font = FONT; d.fontSize = size; d.applyFill = true; d.fillColor = [1, .85, .2]; d.applyStroke = false; p.setValue(d); return l;
}
function point(c, t, size, x, y) { var l = c.layers.addText(t); style(l, size || 90); l.property("ADBE Transform Group").property("ADBE Position").setValue([x === undefined ? 40 : x, y === undefined ? 200 : y]); return l; }
function para(c, t, size) { var l = c.layers.addBoxText([520, 260], t); style(l, size || 60); l.property("ADBE Transform Group").property("ADBE Position").setValue([320, 180]); return l; }
function shape(v, i, o, closed) { var s = new Shape(); s.vertices = v; if (i) { s.inTangents = i; s.outTangents = o; } s.closed = closed !== false; return s; }
function rect(x, y, w, h) { return shape([[x, y], [x + w, y], [x + w, y + h], [x, y + h]]); }
function oval(cx, cy, rx, ry) { var k = .5523; return shape([[cx, cy - ry], [cx + rx, cy], [cx, cy + ry], [cx - rx, cy]], [[-rx * k, 0], [0, -ry * k], [rx * k, 0], [0, ry * k]], [[rx * k, 0], [0, ry * k], [-rx * k, 0], [0, -ry * k]]); }
function star(cx, cy, r) { var v = []; for (var i = 0; i < 10; i++) { var a = Math.PI * i / 5, q = i % 2 ? r / 2 : r; v.push([cx + q * Math.sin(a), cy - q * Math.cos(a)]); } return shape(v); }
function mask(l, s, mode, o) {
  var m = l.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"); m.property("ADBE Mask Shape").setValue(s); m.maskMode = MaskMode[mode || "ADD"];
  o = o || {}; if (o.inv) m.inverted = true; if (o.f) m.property("ADBE Mask Feather").setValue(o.f); if (o.op !== undefined) m.property("ADBE Mask Opacity").setValue(o.op); if (o.e) m.property("ADBE Mask Offset").setValue(o.e); return m;
}
function path(l, n, o) { var g = l.property("ADBE Text Properties").property("ADBE Text Path Options"); g.property("ADBE Text Path").setValue(n);
  for (var k in (o || {})) try { g.property(k).setValue(o[k]); } catch (e) { say(l.containingComp.name + " " + k + ": " + e); } return g; }
var T = "蒙版测试文字", L = "段落里的文字也要能画蒙版，换行以后蒙版不能跑。";
var c, l, m, g, s;
function A(l) { return l.property("ADBE Transform Group"); }
c = comp("01 add subtract inverted"); l = point(c, T); mask(l, rect(0, -90, 420, 110)); mask(l, oval(140, -35, 60, 40), "SUBTRACT"); mask(l, star(330, -35, 60), "INTERSECT", { inv: true });
c = comp("02 feather expansion"); l = point(c, T); mask(l, rect(60, -80, 300, 90), "ADD", { f: [40, 10], e: 8 }); mask(l, oval(450, -35, 60, 45), "ADD", { f: [12, 12], e: -6, op: 60 });
c = comp("03 paragraph"); l = para(c, L); mask(l, rect(-240, -120, 300, 150), "ADD", { f: [20, 20] }); mask(l, oval(80, 40, 160, 70), "ADD", { op: 80 }); mask(l, star(-100, -40, 60), "SUBTRACT", { f: [6, 6] });
c = comp("04 modes"); l = point(c, T); mask(l, rect(0, -90, 260, 110), "ADD", { op: 70 }); mask(l, rect(100, -90, 260, 80), "LIGHTEN", { op: 50 }); mask(l, rect(200, -60, 200, 80), "DARKEN", { op: 60 }); mask(l, rect(230, -90, 300, 110), "DIFFERENCE", { op: 90 });
c = comp("05 subtract first"); l = point(c, T); mask(l, oval(270, -35, 150, 40), "SUBTRACT", { f: [15, 15] });
c = comp("06 path circle"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120)); path(l, 1);
c = comp("07 path and a second mask"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120)); mask(l, rect(-200, -200, 220, 400)); path(l, 1);
c = comp("08 path reversed"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120)); path(l, 1, { "ADBE Text Reverse Path": 1 });
c = comp("09 path upright"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120)); path(l, 1, { "ADBE Text Perpendicular To Path": 0 });
c = comp("10 path forced"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120)); path(l, 1, { "ADBE Text Force Align Path": 1, "ADBE Text First Margin": 40, "ADBE Text Last Margin": -30 });
c = comp("11 path open margin"); l = point(c, "沿着打开的路径走", 50, 80, 200); mask(l, shape([[0, 0], [240, -80], [480, 0]], [[0, 0], [-90, 0], [-60, -60]], [[60, -60], [90, 0], [0, 0]], false), "NONE"); path(l, 1, { "ADBE Text First Margin": 60 });
c = comp("12 path subtract mode"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120), "SUBTRACT"); path(l, 1);
function animator(l, props, three) { var a = l.property("ADBE Text Properties").property("ADBE Text Animators").addProperty("ADBE Text Animator"), p = a.property("ADBE Text Animator Properties");
  for (var k in props) p.addProperty(k).setValue(props[k]); var s = a.property("ADBE Text Selectors").addProperty("ADBE Text Selector"); s.property("ADBE Text Percent End").setValue(50); return a; }
c = comp("13 animator and mask"); l = point(c, T); mask(l, rect(0, -70, 540, 60), "ADD", { f: [8, 8] }); animator(l, { "ADBE Text Position 3D": [0, 40, 0], "ADBE Text Rotation": 20, "ADBE Text Opacity": 60 });
c = comp("14 per character 3d and mask"); l = point(c, T); l.threeDPerChar = true; mask(l, rect(0, -70, 540, 60), "ADD", { f: [8, 8] }); animator(l, { "ADBE Text Position 3D": [0, 20, -80], "ADBE Text Rotation Y": 50 });
c = comp("15 path animator"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); mask(l, oval(0, 0, 150, 120)); path(l, 1); animator(l, { "ADBE Text Position 3D": [0, -20, 0], "ADBE Text Scale 3D": [140, 140, 100] });
c = comp("16 path per character 3d"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); l.threeDPerChar = true; mask(l, oval(0, 0, 150, 120)); path(l, 1); animator(l, { "ADBE Text Rotation Y": 60 });
c = comp("17 per char 3d camera"); l = point(c, T); l.threeDPerChar = true; l.property("ADBE Transform Group").property("ADBE Rotate Y").setValue(30); mask(l, oval(270, -35, 220, 60), "ADD", { f: [10, 10] }); mask(l, rect(200, -60, 60, 60), "SUBTRACT"); animator(l, { "ADBE Text Position 3D": [0, 0, -120] }); c.layers.addCamera("Camera", [320, 180]);
c = comp("18 paragraph on a path"); l = para(c, L, 34); mask(l, oval(0, 0, 220, 120)); path(l, 1);
c = comp("19 rotated scaled layer"); l = point(c, T, 90, 100, 120); var tr = l.property("ADBE Transform Group"); tr.property("ADBE Rotate Z").setValue(20); tr.property("ADBE Scale").setValue([80, 120]); mask(l, oval(270, -35, 220, 50), "ADD", { f: [20, 4] }); mask(l, rect(240, -60, 50, 50), "SUBTRACT");
c = comp("20 keyed mask motion blur"); l = point(c, T); m = mask(l, rect(0, -90, 100, 110), "ADD"); var P = m.property("ADBE Mask Shape"); P.setValueAtTime(0, rect(0, -90, 100, 110)); P.setValueAtTime(1, rect(400, -90, 140, 110)); m.property("ADBE Mask Feather").setValueAtTime(0, [0, 0]); m.property("ADBE Mask Feather").setValueAtTime(1, [40, 40]); l.motionBlur = true; c.motionBlur = true;
c = comp("21 centred on a path"); l = point(c, "文字居中", 50, 320, 190); var q = l.property("ADBE Text Properties").property("ADBE Text Document"), d = q.value; d.justification = ParagraphJustification.CENTER_JUSTIFY; q.setValue(d); mask(l, oval(0, 0, 150, 120)); path(l, 1);
c = comp("22 stroke tracking"); l = point(c, T, 70); q = l.property("ADBE Text Properties").property("ADBE Text Document"); d = q.value; d.applyStroke = true; d.strokeColor = [1, 0, 0]; d.strokeWidth = 6; d.tracking = 100; q.setValue(d); mask(l, rect(30, -70, 380, 50), "ADD", { e: 5 }); mask(l, oval(200, -30, 40, 30), "ADD", { inv: true, op: 50 });
c = comp("23 expressions"); l = point(c, T); m = mask(l, rect(0, -90, 200, 110)); m.property("ADBE Mask Shape").expression = "createPath([[50,-80],[400,-90],[380,10],[70,0]],[],[],true)"; m.property("ADBE Mask Feather").expression = "[time*40, 6]"; m.property("ADBE Mask Opacity").expression = "50+time*50"; m.property("ADBE Mask Offset").expression = "wiggle(0,0)+4"; say("errors " + m.property("ADBE Mask Shape").expressionError + "|" + m.property("ADBE Mask Feather").expressionError);
c = comp("24 path then add"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); m = mask(l, oval(0, 0, 150, 120)); say("before path ADD=" + (m.maskMode == MaskMode.ADD)); g = path(l, 1); say("after path NONE=" + (m.maskMode == MaskMode.NONE)); m.maskMode = MaskMode.ADD; say("set again ADD=" + (m.maskMode == MaskMode.ADD));
c = comp("25 roto bezier"); l = point(c, T); m = l.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"); m.rotoBezier = true; m.property("ADBE Mask Shape").setValue(shape([[40, -40], [200, -90], [400, -60], [500, 0], [200, 10]]));
c = comp("26 feather points"); l = point(c, T); m = mask(l, rect(100, -80, 300, 70)); var s = m.property("ADBE Mask Shape").value; s.featherSegLocs = [0, 1, 2]; s.featherRelSegLocs = [.5, .5, .5]; s.featherRadii = [30, 60, -15]; s.featherInterps = [0, 0, 0]; s.featherTensions = [0, 0, 0]; s.featherTypes = [0, 0, 1]; s.featherRelCornerAngles = [0, 0, 0]; m.property("ADBE Mask Shape").setValue(s);
c = comp("27 per char 3d moves"); l = point(c, T); l.threeDPerChar = true; mask(l, rect(100, -70, 300, 60)); animator(l, { "ADBE Text Rotation Y": 50 }); l.motionBlur = true; c.motionBlur = true; A(l).property("ADBE Position").setValueAtTime(0, [0, 200, 0]); A(l).property("ADBE Position").setValueAtTime(1, [500, 200, 0]);
c = comp("28 per char 3d effect"); l = point(c, T); l.threeDPerChar = true; mask(l, rect(0, -70, 540, 60)); animator(l, { "ADBE Text Position 3D": [0, 20, -80], "ADBE Text Rotation Y": 50 }); l.property("ADBE Effect Parade").addProperty("ADBE Gaussian Blur 2").property(1).setValue(12);
c = comp("29 path keyed counts"); l = point(c, T); m = mask(l, rect(0, -90, 100, 110)); m.property("ADBE Mask Shape").setValueAtTime(0, rect(0, -90, 100, 110)); m.property("ADBE Mask Shape").setValueAtTime(1, star(270, -35, 90));
c = comp("30 text keyed"); l = point(c, T); mask(l, rect(0, -90, 300, 110), "ADD", { f: [10, 10] }); var q = l.property("ADBE Text Properties").property("ADBE Text Document"), d = q.value; d.text = "换过的字"; d.fontSize = 120; q.setValueAtTime(0, d); d.text = "后来的字"; q.setValueAtTime(1, d);
c = comp("31 per char 3d matte"); var b = c.layers.addSolid([0, .4, 1], "under", 640, 360, 1); l = point(c, T); l.threeDPerChar = true; mask(l, rect(0, -70, 540, 60)); animator(l, { "ADBE Text Position 3D": [0, 20, -80], "ADBE Text Rotation Y": 50 }); try { b.setTrackMatte(l, TrackMatteType.ALPHA); } catch (e) { say("matte " + e); }
c = comp("32 path keyed under text"); l = point(c, "文字沿着蒙版走一圈", 40, 320, 190); m = mask(l, oval(0, 0, 150, 120)); m.property("ADBE Mask Shape").setValueAtTime(0, oval(0, 0, 150, 120)); m.property("ADBE Mask Shape").setValueAtTime(1, oval(0, 0, 260, 60)); g = path(l, 1); g.property("ADBE Text First Margin").setValueAtTime(0, 0); g.property("ADBE Text First Margin").setValueAtTime(1, 400);
c = comp("33 per char 3d lights"); l = point(c, T); l.threeDPerChar = true; mask(l, oval(270, -35, 250, 45), "ADD", { inv: true }); animator(l, { "ADBE Text Position 3D": [0, 0, 100], "ADBE Text Rotation X": 40 }); A(l).property("ADBE Rotate Z").setValue(10);
c = comp("34 modes on paragraph"); l = para(c, L); mask(l, rect(-240, -120, 480, 100), "INTERSECT"); mask(l, oval(0, 0, 200, 90), "DIFFERENCE"); mask(l, star(0, 0, 80), "SUBTRACT", { inv: true, f: [10, 10] });
c = comp("35 pick whip"); var o = c.layers.addSolid([0, 0, .3], "other", 640, 360, 1); m = mask(o, oval(200, 160, 160, 60)); l = point(c, T, 90, 0, 180); m = mask(l, rect(0, 0, 10, 10)); m.property("ADBE Mask Shape").expression = 'thisComp.layer("other").mask(1).maskPath'; say("err13 " + m.property("ADBE Mask Shape").expressionError);
c = comp("36 deep 3d"); l = point(c, T, 90, 40, 230); l.threeDPerChar = true; A(l).property("ADBE Rotate X").setValue(-60); mask(l, oval(270, -35, 230, 60), "ADD", { f: [20, 20] }); animator(l, { "ADBE Text Position 3D": [0, 0, -150], "ADBE Text Rotation Y": 30 }); c.layers.addCamera("Camera", [320, 180]);
function fe(name, pts) { c = comp(name); l = c.layers.addSolid([1, 1, 1], name, 640, 360, 1); m = l.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"); s = rect(170, 100, 300, 160); var q = [[], [], [], [], [], [], []]; for (var i = 0; i < pts.length; i++) { q[0].push(pts[i][0]); q[1].push(pts[i][1]); q[2].push(pts[i][2]); q[3].push(0); q[4].push(pts[i][3] || 0); q[5].push(pts[i][2] < 0 ? 1 : 0); q[6].push(0); } s.featherSegLocs = q[0]; s.featherRelSegLocs = q[1]; s.featherRadii = q[2]; s.featherInterps = q[3]; s.featherTensions = q[4]; s.featherTypes = q[5]; s.featherRelCornerAngles = q[6]; m.property("ADBE Mask Shape").setValue(s); }
fe("37 one outer", [[0, .5, 40]]);
fe("38 two outer", [[0, .5, 40], [2, .5, 80]]);
fe("39 one inner", [[0, .5, -40]]);
fe("40 outer and inner", [[0, .5, 40], [2, .5, -40]]);
fe("41 two inner", [[0, .5, -20], [2, .5, -60]]);
fe("42 two outer one side", [[0, .2, 20], [0, .8, 80]]);
fe("43 outer inner outer", [[0, .5, 60], [1, .5, -30], [2, .5, 60]]);
fe("44 tension", [[0, .5, 40, 1], [2, .5, 80, 1]]);
fe("45 three outer", [[0, .5, 30], [1, .5, 60], [2, .5, 15]]);
app.project.save(new File(D + "masks_on_text.aep"));
for (var i = 1; i <= app.project.numItems; i++) { c = app.project.item(i); if (!(c instanceof CompItem)) continue; c.saveFrameToPng(12 / 25, new File(D + c.name.substr(0, 2) + ".png")); say(c.name); }
$.sleep(3000); say(D);
