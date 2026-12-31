// What a property of each kind takes from `setValue`, and why it refuses the rest.
(function () {
    var out = [], comp = app.project.items.addComp("C", 100, 100, 1, 5, 25);
    var flat = comp.layers.addSolid([1, 0, 0], "s", 5, 5, 1), deep = comp.layers.addSolid([1, 0, 0], "d", 5, 5, 1);
    deep.threeDLayer = true;
    var text = comp.layers.addText("ab"), camera = comp.layers.addCamera("k", [1, 1]), shape = comp.layers.addShape();
    var items = shape.property("ADBE Root Vectors Group");
    items.addProperty("ADBE Vector Shape - Rect");
    items.addProperty("ADBE Vector Graphic - Stroke");
    var mask = flat.property("ADBE Mask Parade").addProperty("ADBE Mask Atom");
    function of(layer, name) { return layer.property("ADBE Transform Group").property("ADBE " + name); }
    var props = {
        "position": of(flat, "Position"), "position 3D": of(deep, "Position"), "scale": of(flat, "Scale"),
        "scale 3D": of(deep, "Scale"), "anchor 3D": of(deep, "Anchor Point"), "rotation": of(flat, "Rotate Z"), "opacity": of(flat, "Opacity"),
        "zoom": camera.property("ADBE Camera Options Group").property("ADBE Camera Zoom"),
        "size": shape.property("ADBE Root Vectors Group").property(1).property("ADBE Vector Rect Size"),
        "color": shape.property("ADBE Root Vectors Group").property(2).property("ADBE Vector Stroke Color"),
        "width": shape.property("ADBE Root Vectors Group").property(2).property("ADBE Vector Stroke Width"),
        "feather": flat.property("ADBE Mask Parade").property(1).property("ADBE Mask Feather"),
        "mask opacity": flat.property("ADBE Mask Parade").property(1).property("ADBE Mask Opacity"),
        "text": text.property("ADBE Text Properties").property("ADBE Text Document")
    };
    var values = {
        "1": 1, "5": 5, "-3": -3, "'a'": "a", "'7'": "7", "undefined": undefined, "null": null, "[1]": [1], "[1, 2]": [1, 2],
        "[1, 2, 3]": [1, 2, 3], "[1, 0, 1, 0.5]": [1, 0, 1, 0.5], "five": [1, 2, 3, 4, 5], "[]": [], "[NaN, 1, 1]": [NaN, 1, 1],
        "['1', '2', '3']": ["1", "2", "3"], "[1, undefined, 1]": [1, undefined, 1], "{}": {}, "true": true, "false": false, "2.5": 2.5
    };
    function shown(v) { return v instanceof TextDocument ? "text " + v.text : String(v); }
    for (var p in props) for (var v in values) {
        var said;
        try {
            var was = props[p].value;
            props[p].setValue(values[v]);
            said = shown(props[p].value);
            props[p].setValue(was);
        } catch (e) {
            said = e.message.replace(/^After Effects error: Unable to call .setValue. because of parameter 1\. /, "no: ");
        }
        out.push(p + " " + v + " => " + said);
    }
    return out.join("\n");
})();
