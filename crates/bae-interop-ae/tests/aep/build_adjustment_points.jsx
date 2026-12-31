// Run with `tools/ae/ae_script crates/bae-interop-ae/tests/aep/build_adjustment_points.jsx`
// (AE 26.2.1), then gzip -9 -n <Folder.temp>/bae-aep-fixtures/adjustment_points.aep into
// this folder. The script says every point's value as AE reports it (the expected values of
// the test).
// Test project: the points of effects on adjustment layers larger and smaller than their
// comp, scaled and in 3D, with keyframes, and of the same layers as plain ones.
(function () {
    var out = new Folder(Folder.temp.fsName + "/bae-aep-fixtures");
    out.create();
    var comp = app.project.items.addComp("Points", 640, 360, 1, 2, 25);
    function layer(name, w, h, adjustment, change) {
        var l = comp.layers.addSolid([1, 1, 1], name, w, h, 1, 2), fx, p;
        l.adjustmentLayer = adjustment;
        fx = l.property("ADBE Effect Parade");
        fx.addProperty("ADBE Tile");
        fx.addProperty("ADBE Point Control");
        fx.property(2).property(1).setValue([100, 50]);
        fx.addProperty("ADBE Point Control");
        p = fx.property(3).property(1);
        p.setValueAtTime(0, [10, 20]);
        p.setValueAtTime(1, [300, 200]);
        if (change) change(l);
        say(name + ": " + fx.property(1).property(1).value.join(",") + " | " + fx.property(2).property(1).value.join(",") +
            " | " + p.keyValue(1).join(",") + " " + p.keyValue(2).join(","));
    }
    layer("large", 1280, 720, true, function (l) { l.scale.setValue([50, 50]); });
    layer("small", 200, 100, true);
    layer("3d", 1280, 720, true, function (l) { l.threeDLayer = true; });
    layer("plain", 1280, 720, false);
    app.project.save(new File(out.fsName + "/adjustment_points.aep"));
    say(out.fsName);
}());
