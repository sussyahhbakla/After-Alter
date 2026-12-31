// The scenes the examiner is asked in, for After Effects and for BAE alike. `WAVE`: a sound
// file; `CHANGE(effect, n)`: sets the slider the examiner is told of; `DRAW(name, comp,
// times)`: saves frames (BAE draws them afterwards).
var W = 320, H = 180;
app.project.bitsPerChannel = 8;

function comp(name, fps, seconds) {
    return app.project.items.addComp(name, W, H, 1, seconds, fps);
}
function solid(c, name, color) {
    return c.layers.addSolid(color, name, W, H, 1);
}
function note(text, more) {
    var m = new MarkerValue(text), k;
    for (k in more || {}) m[k] = more[k];
    return m;
}
function examined(c, n) {
    var l = solid(c, "effect", [0.2, 0.4, 0.6]);
    var all = l.property("ADBE Effect Parade");
    // (After Effects hands on what the examiner's questions were answered with.)
    try { all.addProperty("BAE Examiner"); } catch (e) { say(e.message); }
    var fx = all.property(1);
    fx.property(1).setValue(n);
    return fx;
}

// (BAE has not all of the ways to show time.)
function SET(name, value) {
    try { app.project[name] = value; } catch (e) { say(e.message); }
}

var first = comp("first", 25, 4);
var still = solid(first, "still", [0.5, 0.5, 0.5]);
solid(first, "changed layer", [1, 0.5, 0]);
var kinds = ["point", "spot", "parallel", "ambient", "changed", "environment"];
var types = [LightType.POINT, LightType.SPOT, LightType.PARALLEL, LightType.AMBIENT, LightType.POINT, LightType.ENVIRONMENT];
for (var k = 0; k < kinds.length; k += 1) {
    var light = first.layers.addLight(kinds[k] + " light", [W / 2, H / 2]);
    try { light.lightType = types[k]; } catch (e) { say("no " + kinds[k] + " light: " + e.message); }
}
first.layers.addCamera("camera", [W / 2, H / 2]);
first.layers.addText("text").name = "text";
var draft = solid(first, "draft layer", [0, 1, 0]);
draft.quality = LayerQuality.DRAFT;
draft.samplingQuality = LayerSamplingQuality.BICUBIC;
var dissolved = solid(first, "dissolved layer", [0, 0, 1]);
dissolved.blendingMode = BlendingMode.DANCING_DISSOLVE;
var sound = app.project.importFile(new ImportOptions(new File(WAVE)));
first.layers.add(sound).name = "sound";
var marks = still.property("ADBE Marker");
marks.setValueAtTime(0.4, note("a layer's 标记", { duration: 0.6, chapter: "ch", url: "https://example.org", frameTarget: "_top", label: 5, protectedRegion: false }));
var cue = note("", { eventCuePoint: false, cuePointName: "cue" });
cue.setParameters({ one: "1", two: "zwei" });
marks.setValueAtTime(1, cue);
first.markerProperty.setValueAtTime(0, note("the comp's"));
first.markerProperty.setValueAtTime(2, note("protected", { duration: 1, protectedRegion: true, label: 9 }));
var fx = examined(first, 1);

// Drop-frame time that starts at an hour.
var drop = comp("drop", 29.97, 10);
drop.dropFrame = true;
drop.displayStartTime = 3600;
solid(drop, "changed layer", [1, 0.5, 0]);
var other = examined(drop, 2);

// Layers that move by expressions, and what plug-ins ask of other times.
var moving = comp("moving", 25, 4);
var led = solid(moving, "led layer", [1, 0, 0]);
led.position.expression = "[40 + 60 * time * time, 90 - 20 * time]";
led.rotation.setValueAtTime(0, 0);
led.rotation.setValueAtTime(2, 90);
var child = solid(moving, "child layer", [0, 1, 1]);
child.parent = led;
child.opacity.expression = "value - 10 * time";
var words = moving.layers.addText("AV");
words.name = "moving text";
words.scale.setValueAtTime(0, [50, 50]);
words.scale.setValueAtTime(2, [150, 150]);
var view = moving.layers.addCamera("moving camera", [W / 2, H / 2]);
view.zoom.expression = "300 + 100 * time";
view.position.expression = "[160 + 10 * time, 90, -400]";
var seen = examined(moving, 3);
var own = seen.propertyGroup(2);
own.threeDLayer = true;
var mask = own.property("ADBE Mask Parade").addProperty("ADBE Mask Atom").property("ADBE Mask Shape");
function box(x) {
    var s = new Shape();
    s.vertices = [[x, 20], [x + 80, 20], [x + 80, 120], [x, 120]];
    s.closed = true;
    return s;
}
mask.setValueAtTime(0, box(10));
mask.setValueAtTime(2, box(110));

// Motion blur, of a layer that has it and of one that has not.
var blurred = comp("blurred", 25, 4);
blurred.motionBlur = true;
blurred.shutterAngle = 90;
blurred.shutterPhase = -30;
blurred.motionBlurSamplesPerFrame = 5;
blurred.motionBlurAdaptiveSampleLimit = 40;
for (var b = 0; b < 2; b += 1) {
    var swift = examined(blurred, 4 + b).propertyGroup(2);
    swift.motionBlur = b === 0;
    swift.position.setValueAtTime(0, [40, 90]);
    swift.position.setValueAtTime(2, [280, 90]);
}
// A shape with a mask, which a parameter of the effect has. (Half as large the second time.)
var shaped = comp("shaped", 25, 4);
var drawn = shaped.layers.addShape();
drawn.name = "a shape";
var vectors = drawn.property("ADBE Root Vectors Group");
vectors.addProperty("ADBE Vector Shape - Rect").property("ADBE Vector Rect Size").setValue([W, H]);
vectors.addProperty("ADBE Vector Graphic - Fill").property("ADBE Vector Fill Color").setValue([0, 0, 0.5, 1]);
var outline = new Shape();
outline.vertices = [[-60, -40], [70, -30], [50, 45], [-80, 30]];
outline.inTangents = [[0, 20], [-20, 0], [0, -20], [20, 0]];
outline.outTangents = [[20, 0], [0, 20], [-20, 0], [0, -20]];
outline.closed = true;
drawn.property("ADBE Mask Parade").addProperty("ADBE Mask Atom").property("ADBE Mask Shape").setValue(outline);
var along = drawn.property("ADBE Effect Parade");
try { along.addProperty("BAE Examiner"); } catch (e) { say(e.message); }
along.property(1).property(1).setValue(6);
try { along.property(1).property("Path").setValue(1); } catch (e) { say("the path: " + e.message); }

DRAW("drop", drop, [0.5]);
first.openInViewer();
CHANGE(fx, 1);
app.project.timeDisplayType = TimeDisplayType.FRAMES;
SET("displayStartFrame", 1);
CHANGE(fx, 2);
SET("displayStartFrame", 0);
SET("framesUseFeetFrames", true);
SET("feetFramesFilmType", FeetFramesFilmType.MM35);
CHANGE(fx, 3);
SET("feetFramesFilmType", FeetFramesFilmType.MM16);
CHANGE(fx, 4);
SET("framesUseFeetFrames", false);
app.project.timeDisplayType = TimeDisplayType.TIMECODE;
CHANGE(other, 5);
drop.dropFrame = false;
CHANGE(other, 6);
app.project.bitsPerChannel = 16;
CHANGE(fx, 7);
app.project.workingSpace = "sRGB IEC61966-2.1";
CHANGE(fx, 8);
app.project.linearizeWorkingSpace = true;
app.project.bitsPerChannel = 32;
CHANGE(fx, 9);
CHANGE(fx, 10);
app.project.linearizeWorkingSpace = false;
app.project.workingSpace = "HDTV (Rec. 709)";
CHANGE(fx, 11);
app.project.workingSpace = "Adobe RGB (1998)";
CHANGE(fx, 12);
app.project.workingSpace = "";
app.project.linearizeWorkingSpace = false;
app.project.bitsPerChannel = 8;
// What changes the project comes last.
CHANGE(fx, 20);
CHANGE(fx, 21);
CHANGE(fx, 22);

// A comp of layers with all kinds of properties.
function TRY(what, f) {
    try { f(); } catch (e) { say(what + ": " + e.message); }
}
var trees = comp("trees", 25, 4);
var drawn = trees.layers.addShape();
drawn.name = "shapes";
TRY("shapes", function () {
    var contents = drawn.property("ADBE Root Vectors Group"), group = contents.addProperty("ADBE Vector Group");
    group.name = "a group";
    var inner = group.property("ADBE Vectors Group");
    inner.addProperty("ADBE Vector Shape - Rect").property("ADBE Vector Rect Size").setValue([60, 40]);
    inner.addProperty("ADBE Vector Shape - Group").property("ADBE Vector Shape").setValue(box(10));
    inner.addProperty("ADBE Vector Graphic - Fill").property("ADBE Vector Fill Color").setValue([1, 0, 0, 1]);
    var trim = contents.addProperty("ADBE Vector Filter - Trim").property("ADBE Vector Trim End");
    trim.setValueAtTime(0, 0);
    trim.setValueAtTime(2, 100);
});
var said = trees.layers.addText("Abc");
said.name = "words";
TRY("words", function () {
    var animator = said.property("ADBE Text Properties").property("ADBE Text Animators").addProperty("ADBE Text Animator");
    animator.name = "a mover";
    animator.property("ADBE Text Animator Properties").addProperty("ADBE Text Position 3D").setValue([10, 0, 0]);
    animator.property("ADBE Text Selectors").addProperty("ADBE Text Selector");
    said.property("ADBE Transform Group").property("ADBE Position").dimensionsSeparated = true;
});
var masked = solid(trees, "masked", [1, 0, 1]);
TRY("masks", function () {
    var masks = masked.property("ADBE Mask Parade");
    masks.addProperty("ADBE Mask Atom");
    masks.addProperty("ADBE Mask Atom");
    // (What there was before the second one is another object then.)
    var one = masks.property(1), two = masks.property(2);
    one.name = "a path that moves";
    one.property("ADBE Mask Shape").setValueAtTime(0, box(10));
    one.property("ADBE Mask Shape").setValueAtTime(2, box(110));
    two.property("ADBE Mask Shape").setValue(box(60));
    two.property("ADBE Mask Feather").setValue([12, 6]);
    two.property("ADBE Mask Offset").setValue(3);
    two.maskMode = MaskMode.SUBTRACT;
    var blur = masked.property("ADBE Effect Parade").addProperty("ADBE Gaussian Blur 2");
    blur.name = "a blur";
    blur.property(1).setValue(7);
    masked.rotation.expression = "time * 45";
});
var watching = trees.layers.addCamera("a camera", [W / 2, H / 2]);
watching.zoom.setValueAtTime(0, 200);
watching.zoom.setValueAtTime(2, 400);
trees.layers.addLight("a light", [W / 2, H / 2]).property("ADBE Light Options Group").property("ADBE Light Intensity").setValue(80);
CHANGE(fx, 23);
CHANGE(fx, 24);
CHANGE(fx, 25);
// Every kind of shape and of text selector there is, as it is made.
var every = comp("all kinds", 25, 4);
var made = every.layers.addShape();
made.name = "shapes";
var items = ["Group", "Shape - Rect", "Shape - Ellipse", "Shape - Star", "Shape - Group", "Graphic - Fill", "Graphic - Stroke",
    "Graphic - G-Fill", "Graphic - G-Stroke", "Filter - Merge", "Filter - Offset", "Filter - PB", "Filter - Repeater", "Filter - RC",
    "Filter - Trim", "Filter - Twist", "Filter - Roughen", "Filter - Wiggler", "Filter - Zigzag"];
function MAKE(item) {
    TRY(item, function () { made.property("ADBE Root Vectors Group").addProperty("ADBE Vector " + item); });
}
for (var i = 0; i < items.length; i += 1) MAKE(items[i]);
var spoken = every.layers.addText("Abc");
spoken.name = "words";
var selectors = ["Selector", "Wiggly Selector", "Expressible Selector"];
function SELECT(selector) {
    TRY(selector, function () {
        var animators = spoken.property("ADBE Text Properties").property("ADBE Text Animators");
        var animator = animators.numProperties ? animators.property(1) : animators.addProperty("ADBE Text Animator");
        animator.property("ADBE Text Selectors").addProperty("ADBE Text " + selector);
    });
}
for (var j = 0; j < selectors.length; j += 1) SELECT(selectors[j]);
CHANGE(fx, 26);
CHANGE(fx, 27);
drop.dropFrame = true;
DRAW("first", first, [0, 1]);
DRAW("moving", moving, [1]);
DRAW("blurred", blurred, [1]);
DRAW("shaped", shaped, [0.5]);
shaped.resolutionFactor = [2, 2];
DRAW("small", shaped, [1]);
