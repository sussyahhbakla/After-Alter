// One comp for each thing BAE draws that is not an effect: blend modes, layer styles, masks, mattes,
// adjustment layers, transforms, motion blur, 3D layers with lights, shadows, depth of field and models.
//
// The name of the comp says what it shows. 160 x 120, two seconds of 25 frames; look at 0.5 s.
// Everything is drawn by the script itself, no files. BITS (8, 16, 32) may be set before it runs.
// Returns the comps it made, then a line "FAILED name: why" for each it could not make.
var W = 160, H = 120, made = [], failed = [], BITS = typeof BITS === "undefined" ? 8 : BITS;
app.project.bitsPerChannel = BITS;

function comp(name) { return app.project.items.addComp(name, W, H, 1, 2, 25); }
function scene(name, build) {
  var c = comp(name);
  try { build(c); made.push(name); } catch (e) { failed.push("FAILED " + name + ": " + e.toString()); c.remove(); }
}
function set(group, name, value) { var p = group.property(name); if (!p) throw new Error("no property " + name); p.setValue(value); }
function shape(layer, kind, size, at, color, opacity, sizeName) {
  var g = layer.property("ADBE Root Vectors Group").addProperty("ADBE Vector Group"), v = g.property("ADBE Vectors Group");
  var s = v.addProperty("ADBE Vector Shape - " + kind);
  if (kind === "Star") {
    set(s, "ADBE Vector Star Points", 5); set(s, "ADBE Vector Star Outer Radius", size[0] / 2); set(s, "ADBE Vector Star Inner Radius", size[0] / 5);
  } else set(s, "ADBE Vector " + kind + " Size", size);
  var f = v.addProperty("ADBE Vector Graphic - Fill");
  set(f, "ADBE Vector Fill Color", color); set(f, "ADBE Vector Fill Opacity", opacity);
  set(g.property("ADBE Vector Transform Group"), "ADBE Vector Position", at);
  return g;
}
function text(c, words, size, color, at) {
  var l = c.layers.addText(words), p = l.property("ADBE Text Properties").property("ADBE Text Document"), d = p.value;
  d.fontSize = size; d.fillColor = color; d.applyFill = true; d.applyStroke = false; d.justification = ParagraphJustification.CENTER_JUSTIFY; p.setValue(d);
  l.property("ADBE Transform Group").property("ADBE Position").setValue(at); return l;
}
// Cells of many colours, dark to bright, dull to strong; nothing in the outer 8 pixels.
function cells(name, color) {
  var c = comp(name), l = c.layers.addShape(), x, y, k;
  for (y = 0; y < 6; y++) for (x = 0; x < 8; x++) { k = color(x / 7, y / 5); shape(l, "Rect", [18.5, 17.5], [x * 18 - 63, y * 17.33 - 43.33], k.slice(0, 3), k[3]); }
  return c;
}
var picture = cells("_picture", function (x, y) { return [x, y, (1 - x) * (0.3 + 0.7 * y), 100]; });
var over = cells("_over", function (x, y) { return [1 - y, 0.2 + 0.8 * Math.abs(x - y), x * x, [100, 100, 60, 25][Math.floor(x * 3.99)]]; });

function under(c) { return c.layers.add(picture); }
function star(c) { var l = c.layers.addShape(); l.name = "star"; shape(l, "Star", [92, 92], [-26, 4], [0.2, 0.55, 0.9], 100); shape(l, "Ellipse", [52, 40], [42, -14], [0.9, 0.7, 0.2], 60); return l; }
function each(list, f) { for (var i = 0; i < list.length; i++) f(list[i], i); }
function tr(l) { return l.property("ADBE Transform Group"); }

// Blend modes, half see-through where the mode asks for it.
var seen = {};
for (var mode in BlendingMode) (function (mode) {
  if (mode === "SILHOUETE_ALPHA" || seen[mode]) return; seen[mode] = 1;
  scene("blend " + mode, function (c) { under(c); var l = c.layers.add(over); l.blendingMode = BlendingMode[mode]; if (/DISSOLVE/.test(mode)) set(tr(l), "ADBE Opacity", 50); });
})(mode);
scene("blend preserve transparency", function (c) { under(c); var l = c.layers.add(over); l.preserveTransparency = true; set(tr(l), "ADBE Position", [90, 70]); });
each(["MULTIPLY", "SCREEN", "HUE", "SOFT_LIGHT"], function (mode) {
  scene("blend 3D " + mode, function (c) { var a = under(c), l = c.layers.add(over); a.threeDLayer = l.threeDLayer = true; l.blendingMode = BlendingMode[mode]; set(tr(l), "ADBE Rotate Y", 30); });
});

// Layer styles: each as it comes, and what else it can be.
function style(name, values, more) {
  scene("style " + name, function (c) {
    under(c); var l = star(c), g = l.property("ADBE Layer Styles"), which, key, s;
    for (key in values) {
      which = key.split("/")[0]; s = g.property(which + "/enabled"); if (!s) throw new Error("no style " + which);
      s.enabled = true; if (key.indexOf("/") > 0) set(s, key, values[key]);
    }
    if (more) more(g, l);
  });
}
style("drop shadow", { "dropShadow": 1 });
style("drop shadow wide", { "dropShadow/blur": 24, "dropShadow/chokeMatte": 40, "dropShadow/distance": 14, "dropShadow/color": [0.6, 0, 0.2] });
style("drop shadow noise", { "dropShadow/noise": 60, "dropShadow/blur": 16 });
style("drop shadow not hidden", { "dropShadow/layerConceals": 0, "dropShadow/distance": 12 }, function (g) { set(g.property("ADBE Blend Options Group").property("ADBE Adv Blend Group"), "ADBE Layer Fill Opacity2", 20); });
style("inner shadow", { "innerShadow": 1 });
style("inner shadow wide", { "innerShadow/blur": 20, "innerShadow/chokeMatte": 40, "innerShadow/distance": 10, "innerShadow/noise": 40 });
style("outer glow", { "outerGlow/blur": 14, "outerGlow/opacity": 100 });
style("outer glow gradient", { "outerGlow/AEColorChoice": 2, "outerGlow/blur": 20, "outerGlow/mode2": 1 });
style("outer glow precise", { "outerGlow/glowTechnique": 2, "outerGlow/blur": 14, "outerGlow/chokeMatte": 30, "outerGlow/noise": 40 });
style("outer glow gradient noise", { "outerGlow/AEColorChoice": 2, "outerGlow/blur": 20, "outerGlow/shadingNoise": 60, "outerGlow/inputRange": 80, "outerGlow/mode2": 1 });
style("inner glow", { "innerGlow/blur": 14, "innerGlow/opacity": 100 });
style("inner glow from the centre", { "innerGlow/innerGlowSource": 2, "innerGlow/blur": 14 });
style("inner glow gradient precise", { "innerGlow/AEColorChoice": 2, "innerGlow/glowTechnique": 2, "innerGlow/blur": 16, "innerGlow/shadingNoise": 40, "innerGlow/mode2": 1 });
each(["outer bevel", "inner bevel", "emboss", "pillow emboss", "stroke emboss"], function (kind, i) {
  each(["smooth", "chisel hard", "chisel soft"], function (technique, j) {
    var v = { "bevelEmboss/bevelStyle": i + 1, "bevelEmboss/bevelTechnique": j + 1, "bevelEmboss/blur": 10, "bevelEmboss/softness": j };
    if (i === 4) v["frameFX/size"] = 8;
    style(kind + " " + technique, v);
  });
});
style("bevel down", { "bevelEmboss/bevelDirection": 2, "bevelEmboss/strengthRatio": 300, "bevelEmboss/localLightingAltitude": 60 });
style("satin", { "chromeFX": 1 });
style("satin not inverted", { "chromeFX/invert": 0, "chromeFX/distance": 20, "chromeFX/blur": 6 });
style("color overlay", { "solidFill/color": [0.8, 0.1, 0.4], "solidFill/opacity": 70 });
each(["linear", "radial", "angle", "reflected", "diamond"], function (kind, i) { style("gradient overlay " + kind, { "gradientFill/type": i + 1, "gradientFill/angle": 30, "gradientFill/scale": 80 }); });
style("gradient overlay reversed", { "gradientFill/reverse": 1, "gradientFill/align": 0, "gradientFill/offset": [20, 10], "gradientFill/gradientSmoothness": 0 });
each(["outside", "inside", "centre"], function (where, i) { style("stroke " + where, { "frameFX/style": i + 1, "frameFX/size": 7 }); });
style("pattern overlay", { "patternFill": 1 });
for (var m = 1; m <= 33; m++) style("color overlay mode " + m, { "solidFill/mode2": m, "solidFill/color": [0.7, 0.35, 0.55], "solidFill/opacity": m === 2 ? 50 : 100 });
style("all of them", { "dropShadow": 1, "innerShadow": 1, "outerGlow": 1, "innerGlow": 1, "bevelEmboss": 1, "chromeFX": 1, "solidFill/opacity": 40, "gradientFill/opacity": 40, "frameFX": 1 });
style("fill opacity and channels", { "dropShadow": 1 }, function (g) { var a = g.property("ADBE Blend Options Group").property("ADBE Adv Blend Group"); set(a, "ADBE Layer Fill Opacity2", 30); set(a, "ADBE R Channel Blend", 0); set(a, "ADBE Blend Interior", 1); });

// Masks.
function path(points, closed) { var s = new Shape(); s.vertices = points; s.closed = closed !== false; return s; }
var square = [[24, 20], [104, 20], [104, 88], [24, 88]], round = path([[100, 34], [140, 70], [100, 106], [60, 70]]);
round.inTangents = [[-22, 0], [0, -20], [22, 0], [0, 20]]; round.outTangents = [[22, 0], [0, 20], [-22, 0], [0, -20]];
function mask(l, form, values) {
  var m = l.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"), k; set(m, "ADBE Mask Shape", form);
  for (k in values) if (k === "mode") m.maskMode = values[k]; else if (k === "inverted") m.inverted = values[k]; else set(m, k, values[k]);
  return m;
}
each(["NONE", "ADD", "SUBTRACT", "INTERSECT", "LIGHTEN", "DARKEN", "DIFFERENCE"], function (mode) {
  scene("mask " + mode, function (c) { var l = under(c); mask(l, path(square), { "ADBE Mask Opacity": 80 }); mask(l, round, { mode: MaskMode[mode], "ADBE Mask Opacity": 60 }); });
});
scene("mask feather", function (c) { mask(under(c), round, { "ADBE Mask Feather": [24, 24] }); });
scene("mask feather sideways", function (c) { mask(under(c), path(square), { "ADBE Mask Feather": [40, 0] }); });
scene("mask feather small", function (c) { mask(under(c), round, { "ADBE Mask Feather": [3, 3] }); });
scene("mask grown", function (c) { mask(under(c), round, { "ADBE Mask Offset": 10 }); });
scene("mask shrunk", function (c) { mask(under(c), path(square), { "ADBE Mask Offset": -10, "ADBE Mask Feather": [6, 6] }); });
scene("mask inverted", function (c) { mask(under(c), round, { inverted: true, "ADBE Mask Feather": [10, 10] }); });
scene("mask feather points", function (c) {
  var s = path(square); s.featherSegLocs = [0, 2]; s.featherRelSegLocs = [0.5, 0.5]; s.featherRadii = [24, -14]; s.featherInterps = [0, 0]; s.featherTensions = [0, 0]; s.featherTypes = [0, 1]; s.featherRelCornerAngles = [0, 0];
  mask(under(c), s, {});
});
scene("mask on a 3D layer", function (c) { var l = under(c); mask(l, round, { "ADBE Mask Feather": [12, 12] }); l.threeDLayer = true; set(tr(l), "ADBE Rotate Y", 40); });
scene("mask moving", function (c) { var l = under(c), m = mask(l, round, {}).property("ADBE Mask Shape"); m.setValueAtTime(0, round); m.setValueAtTime(1, path(square)); l.motionBlur = c.motionBlur = true; });

// Mattes.
each(["ALPHA", "ALPHA_INVERTED", "LUMA", "LUMA_INVERTED"], function (kind) {
  scene("matte " + kind, function (c) { var l = under(c), m = c.layers.add(over); m.moveBefore(l); l.trackMatteType = TrackMatteType[kind]; });
});

// Adjustment layers.
function adjust(name, build) { scene("adjustment " + name, function (c) { under(c); var l = c.layers.addSolid([1, 1, 1], "adjust", W, H, 1); l.adjustmentLayer = true; build(l, l.property("ADBE Effect Parade"), c); }); }
adjust("invert", function (l, fx) { fx.addProperty("ADBE Invert"); });
adjust("blur half", function (l, fx) { set(fx.addProperty("ADBE Gaussian Blur 2"), "ADBE Gaussian Blur 2-0001", 12); set(tr(l), "ADBE Opacity", 50); });
adjust("mask", function (l, fx) { fx.addProperty("ADBE Invert"); mask(l, round, { "ADBE Mask Feather": [16, 16] }); });
adjust("mode", function (l, fx) { fx.addProperty("ADBE Invert"); l.blendingMode = BlendingMode.MULTIPLY; });
adjust("turned", function (l, fx) { fx.addProperty("ADBE Invert"); set(tr(l), "ADBE Scale", [60, 60]); set(tr(l), "ADBE Rotate Z", 25); });
adjust("without an effect", function (l) { l.blendingMode = BlendingMode.SCREEN; });
adjust("star", function (l, fx, c) { l.remove(); var s = star(c); s.adjustmentLayer = true; s.property("ADBE Effect Parade").addProperty("ADBE Invert"); });

// Layers moved, turned and scaled.
scene("scale small", function (c) { set(tr(under(c)), "ADBE Scale", [22, 22]); });
scene("scale big", function (c) { set(tr(under(c)), "ADBE Scale", [430, 430]); });
scene("scale big bicubic", function (c) { var l = under(c); l.samplingQuality = LayerSamplingQuality.BICUBIC; set(tr(l), "ADBE Scale", [430, 430]); });
scene("scale draft", function (c) { var l = under(c); l.quality = LayerQuality.DRAFT; set(tr(l), "ADBE Scale", [170, 60]); });
scene("turned", function (c) { var l = under(c); set(tr(l), "ADBE Rotate Z", 33); set(tr(l), "ADBE Opacity", 70); });
scene("comp taken apart", function (c) { var l = under(c); l.collapseTransformation = true; set(tr(l), "ADBE Scale", [300, 300]); });
scene("motion blur", function (c) { var l = under(c), p = tr(l).property("ADBE Position"); p.setValueAtTime(0, [20, 40]); p.setValueAtTime(1, [150, 80]); tr(l).property("ADBE Rotate Z").setValueAtTime(0, 0); tr(l).property("ADBE Rotate Z").setValueAtTime(1, 180); l.motionBlur = c.motionBlur = true; c.shutterAngle = 360; });
scene("text", function (c) { under(c); text(c, "BAE", 56, [1, 1, 1], [80, 80]); });
scene("shape stroke", function (c) {
  under(c); var l = star(c), v = l.property("ADBE Root Vectors Group").property(2).property("ADBE Vectors Group"), s = v.addProperty("ADBE Vector Graphic - Stroke");
  set(s, "ADBE Vector Stroke Width", 9); set(s, "ADBE Vector Stroke Color", [1, 1, 0.4]);
});
each([1, 2], function (kind) {
  scene("shape gradient " + ["", "linear", "radial"][kind], function (c) {
    under(c); var l = c.layers.addShape(), g = shape(l, "Ellipse", [130, 90], [0, 0], [1, 1, 1], 0).property("ADBE Vectors Group"), f = g.addProperty("ADBE Vector Graphic - G-Fill");
    set(f, "ADBE Vector Grad Type", kind); set(f, "ADBE Vector Grad Start Pt", [-40, 0]); set(f, "ADBE Vector Grad End Pt", [50, 20]);
  });
});

// 3D layers. A floor and a wall that take light, and a star in front of them.
function room(c, camera) {
  var wall = under(c), floor = c.layers.add(over), s = star(c); wall.threeDLayer = floor.threeDLayer = s.threeDLayer = true;
  set(tr(wall), "ADBE Scale", [150, 150, 100]); set(tr(wall), "ADBE Position", [80, 60, 60]);
  set(tr(floor), "ADBE Rotate X", 80); set(tr(floor), "ADBE Position", [80, 108, 0]); set(tr(floor), "ADBE Scale", [150, 150, 100]);
  set(tr(s), "ADBE Position", [80, 62, -10]); set(tr(s), "ADBE Rotate Y", 25);
  var cam = null; if (camera !== false) { cam = c.layers.addCamera("camera", [80, 60]); set(tr(cam), "ADBE Position", [120, 30, -260]); }
  return { wall: wall, floor: floor, star: s, camera: cam };
}
function light(c, kind, values, at) {
  var l = c.layers.addLight("light", [80, 60]); l.lightType = LightType[kind]; var o = l.property("ADBE Light Options Group"), k;
  if (kind !== "AMBIENT") set(tr(l), "ADBE Position", at || [30, 10, -140]);
  for (k in values) set(o, k, values[k]); return l;
}
function cast(r, how) { set(r.star.property("ADBE Material Options Group"), "ADBE Casts Shadows", how === undefined ? 1 : how); }
var soft = { "ADBE Casts Shadows": 1, "ADBE Light Shadow Darkness": 80, "ADBE Light Shadow Diffusion": 12 }, hard = { "ADBE Casts Shadows": 1, "ADBE Light Shadow Darkness": 100, "ADBE Light Shadow Diffusion": 0 };
scene("3D without light", function (c) { room(c); });
scene("3D without camera", function (c) { room(c, false); });
each(["PARALLEL", "SPOT", "POINT", "AMBIENT"], function (kind) { scene("3D light " + kind, function (c) { room(c); light(c, kind, { "ADBE Light Intensity": 110, "ADBE Light Color": [1, 0.85, 0.7] }); }); });
each([2, 3], function (kind) { scene("3D light falloff " + ["", "", "smooth", "squared"][kind], function (c) { room(c); light(c, "POINT", { "ADBE Light Falloff Type": kind, "ADBE Light Falloff Start": 60, "ADBE Light Falloff Distance": 200, "ADBE Light Intensity": 200 }); }); });
scene("3D light narrow", function (c) { room(c); light(c, "SPOT", { "ADBE Light Cone Angle": 40, "ADBE Light Cone Feather 2": 0 }); });
scene("3D light shiny", function (c) { var r = room(c), m = r.wall.property("ADBE Material Options Group"); set(m, "ADBE Specular Coefficient", 100); set(m, "ADBE Shininess Coefficient", 40); set(m, "ADBE Metal Coefficient", 20); light(c, "POINT", {}); });
each(["PARALLEL", "SPOT", "POINT"], function (kind) {
  scene("3D shadow soft " + kind, function (c) { var r = room(c); cast(r); light(c, kind, soft); light(c, "AMBIENT", { "ADBE Light Intensity": 30 }); });
  scene("3D shadow hard " + kind, function (c) { var r = room(c); cast(r); light(c, kind, hard); light(c, "AMBIENT", { "ADBE Light Intensity": 30 }); });
});
scene("3D shadow only", function (c) { var r = room(c); cast(r, 2); light(c, "SPOT", soft); });
scene("3D shadow in colour", function (c) { var r = room(c); cast(r); set(r.star.property("ADBE Material Options Group"), "ADBE Light Transmission", 100); light(c, "SPOT", hard); });
scene("3D shadow not taken", function (c) { var r = room(c); cast(r); set(r.wall.property("ADBE Material Options Group"), "ADBE Accepts Shadows", 0); light(c, "SPOT", soft); });
scene("3D two lights", function (c) { var r = room(c); cast(r); light(c, "SPOT", soft); light(c, "POINT", { "ADBE Light Color": [0.4, 0.6, 1], "ADBE Casts Shadows": 1 }, [150, 20, -100]); });
scene("3D layers through each other", function (c) { var a = under(c), b = c.layers.add(over); a.threeDLayer = b.threeDLayer = true; set(tr(a), "ADBE Rotate Y", 40); set(tr(b), "ADBE Rotate Y", -40); });
function dof(name, values) { scene("3D depth of field " + name, function (c) { var r = room(c), o = r.camera.property("ADBE Camera Options Group"), k; set(o, "ADBE Camera Depth of Field", 1); set(o, "ADBE Camera Focus Distance", 250); set(o, "ADBE Camera Aperture", 40); set(o, "ADBE Camera Blur Level", 100); for (k in values) set(o, k, values[k]); }); }
dof("fast", {}); dof("hexagon", { "ADBE Iris Shape": 5, "ADBE Iris Rotation": 20, "ADBE Iris Roundness": 30 });
dof("highlights", { "ADBE Iris Shape": 10, "ADBE Iris Diffraction Fringe": 100, "ADBE Iris Highlight Gain": 60, "ADBE Iris Highlight Threshold": 0.6, "ADBE Iris Hightlight Saturation": 50 });
scene("3D motion blur", function (c) { var r = room(c), p = tr(r.star).property("ADBE Rotate Y"); p.setValueAtTime(0, 0); p.setValueAtTime(1, 360); r.star.motionBlur = c.motionBlur = true; c.shutterAngle = 360; });
scene("3D adjustment layer", function (c) { room(c); var l = c.layers.addSolid([1, 1, 1], "adjust", 80, 60, 1); l.adjustmentLayer = true; l.threeDLayer = true; set(tr(l), "ADBE Rotate Y", 30); l.property("ADBE Effect Parade").addProperty("ADBE Invert"); });
scene("3D style", function (c) { var r = room(c); r.star.property("ADBE Layer Styles").property("dropShadow/enabled").enabled = true; r.star.property("ADBE Layer Styles").property("bevelEmboss/enabled").enabled = true; light(c, "SPOT", {}); });
scene("3D letters", function (c) { room(c); var l = text(c, "BAE", 50, [1, 0.9, 0.3], [80, 70]); l.threeDPerChar = true; var a = l.property("ADBE Text Properties").property("ADBE Text Animators").addProperty("ADBE Text Animator"); a.property("ADBE Text Selectors").addProperty("ADBE Text Selector"); a.property("ADBE Text Animator Properties").addProperty("ADBE Text Rotation").setValue(20); set(tr(l), "ADBE Rotate Y", 35); light(c, "SPOT", {}); });

// Advanced 3D: text and shapes with depth, reflections.
function solid3d(name, build) { scene("3D advanced " + name, function (c) { var r = room(c); c.renderer = "ADBE Calder"; build(c, r); }); }
function deep(l, bevel) { var o = l.property("ADBE Extrsn Options Group"); set(o, "ADBE Extrsn Depth", 30); if (bevel) { set(o, "ADBE Bevel Styles", bevel); set(o, "ADBE Bevel Depth", 3); } }
solid3d("room", function (c) { light(c, "SPOT", soft); });
each([1, 2, 3, 4], function (bevel) { solid3d("star with depth " + ["", "plain", "angular", "concave", "convex"][bevel], function (c, r) { cast(r); deep(r.star, bevel); light(c, "SPOT", soft); light(c, "AMBIENT", { "ADBE Light Intensity": 40 }); }); });
solid3d("text with depth", function (c, r) { r.star.enabled = false; var l = text(c, "BAE", 54, [1, 0.8, 0.2], [80, 76]); l.threeDLayer = true; deep(l, 4); set(l.property("ADBE Material Options Group"), "ADBE Casts Shadows", 1); light(c, "PARALLEL", hard); light(c, "AMBIENT", { "ADBE Light Intensity": 40 }); });
solid3d("point light", function (c, r) { cast(r); deep(r.star, 2); light(c, "POINT", soft); });
solid3d("mirror", function (c, r) { deep(r.star, 2); var m = r.floor.property("ADBE Material Options Group"); set(m, "ADBE Reflection Coefficient", 90); set(m, "ADBE Glossiness Coefficient", 80); light(c, "POINT", {}); });
solid3d("glass", function (c, r) { deep(r.star, 4); var m = r.star.property("ADBE Material Options Group"); set(m, "ADBE Transparency Coefficient", 60); set(m, "ADBE Index of Refraction", 1.4); light(c, "SPOT", {}); });

made.join("\n") + "\n" + failed.join("\n");
