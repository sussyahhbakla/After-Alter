// What an effect's own data is between two keyframes: keys_between.aep, a layer for each pair. No script can set such
// data, but After Effects adds a keyframe with what it has at a time. So: run this (it saves keys_between_1.aep in the
// temporary folder), then build_keys_between.py on that file (keys_between_2.aep), then this again.
var there = Folder.temp.fsName + "/keys_between_", second = new File(there + "2.aep"), data = {
    "Curves": ["ADBE CurvesCustom", "ADBE CurvesCustom-0001"], "Mesh": ["ADBE MESH WARP", "ADBE MESH WARP-0004"]
};
var names = ["Curves 0", "Curves 1", "Curves 2", "Curves 3", "Curves 4", "Curves 5", "Curves eased", "Mesh 0", "Mesh eased"];
if (second.exists) {
    app.open(second);
    for (var n = 1; n <= app.project.numItems; n++) if (app.project.item(n) instanceof CompItem) var c = app.project.item(n);
    for (var i = 1; i <= c.numLayers; i++) {
        var of = data[c.layer(i).name.split(" ")[0]];
        c.layer(i).property("ADBE Effect Parade").property(1).property(of[1]).addKey([0.24, 0.52, 0.76][i % 3]);
    }
    app.project.save(new File(there + "3.aep"));
} else {
    var c = app.project.items.addComp("Between", 64, 64, 1, 2, 25);
    for (var i = 0; i < names.length; i++) {
        var l = c.layers.addSolid([0.5, 0.5, 0.5], names[i], 64, 64, 1), of = data[names[i].split(" ")[0]];
        l.name = names[i];
        var p = l.property("ADBE Effect Parade").addProperty(of[0]).property(of[1]), ease = [new KeyframeEase(0, 33.3333)];
        p.addKey(0); p.addKey(1);
        for (var k = 1; k <= 2; k++) {
            if (names[i].indexOf("eased") > 0) p.setTemporalEaseAtKey(k, ease, ease);
            else p.setInterpolationTypeAtKey(k, KeyframeInterpolationType.LINEAR, KeyframeInterpolationType.LINEAR);
        }
    }
    app.project.save(new File(there + "1.aep"));
}
