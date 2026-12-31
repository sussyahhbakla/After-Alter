// Lumetri Color with keyframes on all After Effects lets have them: lumetri_keys.aep. "data 1" and "data 2": split
// toning, wheels, the HSL key and the correction's wheels, which no script can set; "sliders": every slider. Run this (it
// saves lumetri_keys_1.aep in the temporary folder), then build_lumetri_keys.py on that file (lumetri_keys_2.aep), then
// this again: After Effects adds a keyframe between two of the data's, with what it has there.
// (Of the correction's wheels it adds one of a new effect, though it draws what is between them.)
var there = Folder.temp.fsName + "/lumetri_keys_", second = new File(there + "2.aep"), data = ["0032", "0047", "0073", "0085"];
function param(l, id) { return l.property("ADBE Effect Parade").property(1).property("ADBE Lumetri-" + id); }
if (second.exists) {
    app.open(second);
    for (var n = 1; n <= app.project.numItems; n++) if (app.project.item(n) instanceof CompItem) var c = app.project.item(n);
    for (var i = 0; i < 2; i++) for (var k = 0; k < data.length; k++) param(c.layer("data " + (i + 1)), data[k]).addKey([0.24, 0.52][i]);
    app.project.save(new File(there + "3.aep"));
} else {
    var c = app.project.items.addComp("Keys", 64, 64, 1, 2, 25), names = ["data 1", "data 2", "sliders"];
    for (var i = 0; i < names.length; i++) {
        var l = c.layers.addSolid([0.8, 0.3, 0.2 + i / 10], names[i], 64, 64, 1), e = l.property("ADBE Effect Parade").addProperty("ADBE Lumetri");
        l.name = names[i];
        for (var k = 1; k <= e.numProperties; k++) {
            var p = e.property(k), id = p.matchName.substr(13);
            if (p.propertyType != PropertyType.PROPERTY || !p.canVaryOverTime || p.propertyValueType == PropertyValueType.NO_VALUE) continue;
            if (i < 2 && p.propertyValueType == PropertyValueType.CUSTOM_VALUE) {
                p.addKey(0); p.addKey(1);
                for (var j = 1; j <= 2; j++) p.setInterpolationTypeAtKey(j, KeyframeInterpolationType.LINEAR, KeyframeInterpolationType.LINEAR);
            } else if (i == 2 && p.propertyValueType == PropertyValueType.OneD) {
                p.setValueAtTime(0, p.value); p.setValueAtTime(1, p.value < p.maxValue ? p.value + 1 : p.value - 1);
            }
        }
    }
    app.project.save(new File(there + "1.aep"));
}
