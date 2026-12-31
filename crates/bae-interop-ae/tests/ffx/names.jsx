// Three Slider Controls, two of them renamed, and Opacity, whose expression asks for a renamed one and for the one that
// is not, by the names this After Effects shows. Runs through build.py, which sets OUT.
var comp = app.project.items.addComp("names", 1920, 1080, 1, 10, 25);
var layer = comp.layers.addSolid([0, 0, 1], "names", 1920, 1080, 1, 10);
var effects = layer.property("ADBE Effect Parade");
var names = ["\u901f\u5ea6", "Amount of it", null];
for (var i = 0; i < 3; i++) {
    effects.addProperty("ADBE Slider Control");
    if (names[i]) effects.property(i + 1).name = names[i];
    effects.property(i + 1).property(1).setValue(10 * (i + 1));
}
var own = effects.property(3).name, slider = effects.property(3).property(1).name;
var opacity = layer.property("ADBE Transform Group").property("ADBE Opacity");
opacity.expression = 'effect("' + own + '")("' + slider + '") + effect("' + names[0] + '")("' + slider + '")';
for (i = 1; i <= 3; i++) effects.property(i).selected = true;
opacity.selected = true;
layer.savePreset(new File(OUT));
say(own + ": " + opacity.valueAtTime(0, false));
