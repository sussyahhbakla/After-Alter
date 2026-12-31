// The properties of shapes, text and layers: their match names and names, in order.
(function () {
    var out = [], comp = app.project.items.addComp("C", 100, 100, 1, 2, 25);
    // What After Effects has and BAE does not, or shows only once it is there.
    var other = /^ADBE (3DText|Vector Materials|Text VF Axis|Text Variable Font)/;
    function walk(group, indent) {
        for (var i = 1; i <= group.numProperties; i++) {
            var p = group.property(i);
            if (other.test(p.matchName)) continue;
            out.push(indent + p.matchName + " = " + p.name);
            if (p.propertyType !== PropertyType.PROPERTY) walk(p, indent + " ");
        }
    }
    function add(group, matchNames) {
        for (var i = 0; i < matchNames.length; i++) group.addProperty(matchNames[i]);
    }
    function show(title, group) { out.push("# " + title); walk(group, ""); }

    var shape = comp.layers.addShape(), contents = shape.property("ADBE Root Vectors Group").addProperty("ADBE Vector Group").property("ADBE Vectors Group");
    add(contents, ["ADBE Vector Shape - Rect", "ADBE Vector Shape - Ellipse", "ADBE Vector Shape - Star", "ADBE Vector Shape - Group",
        "ADBE Vector Graphic - Fill", "ADBE Vector Graphic - Stroke", "ADBE Vector Graphic - G-Fill", "ADBE Vector Graphic - G-Stroke",
        "ADBE Vector Filter - Merge", "ADBE Vector Filter - Offset", "ADBE Vector Filter - PB", "ADBE Vector Filter - Repeater",
        "ADBE Vector Filter - RC", "ADBE Vector Filter - Trim", "ADBE Vector Filter - Twist", "ADBE Vector Filter - Wiggler",
        "ADBE Vector Filter - Roughen", "ADBE Vector Filter - Zigzag"]);
    add(contents.property("ADBE Vector Graphic - Stroke").property("ADBE Vector Stroke Dashes"), ["ADBE Vector Stroke Dash 1", "ADBE Vector Stroke Gap 1",
        "ADBE Vector Stroke Dash 2", "ADBE Vector Stroke Gap 2", "ADBE Vector Stroke Dash 3", "ADBE Vector Stroke Gap 3", "ADBE Vector Stroke Offset"]);
    show("shape", shape.property("ADBE Root Vectors Group"));

    var text = comp.layers.addText("a"), animator = text.property("ADBE Text Properties").property("ADBE Text Animators").addProperty("ADBE Text Animator");
    text.threeDPerChar = true;
    add(animator.property("ADBE Text Selectors"), ["ADBE Text Selector", "ADBE Text Wiggly Selector", "ADBE Text Expressible Selector", "ADBE Text Selector"]);
    add(animator.property("ADBE Text Animator Properties"), ["ADBE Text Anchor Point 3D", "ADBE Text Position 3D", "ADBE Text Scale 3D", "ADBE Text Skew",
        "ADBE Text Rotation X", "ADBE Text Rotation Y", "ADBE Text Rotation", "ADBE Text Opacity", "ADBE Text Fill Color", "ADBE Text Fill Hue", "ADBE Text Fill Saturation", "ADBE Text Fill Brightness",
        "ADBE Text Fill Opacity", "ADBE Text Stroke Color", "ADBE Text Stroke Hue", "ADBE Text Stroke Saturation", "ADBE Text Stroke Brightness",
        "ADBE Text Stroke Opacity", "ADBE Text Stroke Width", "ADBE Text Line Anchor", "ADBE Text Tracking Amount", "ADBE Text Line Spacing",
        "ADBE Text Character Offset", "ADBE Text Character Replace", "ADBE Text Blur"]);
    show("text", text.property("ADBE Text Properties"));

    var solid = comp.layers.addSolid([1, 0, 0], "s", 100, 100, 1);
    show("layer", solid.property("ADBE Transform Group"));
    show("layer styles", solid.property("ADBE Layer Styles"));
    solid.threeDLayer = true;
    show("3D layer", solid.property("ADBE Transform Group"));
    show("camera", comp.layers.addCamera("c", [0, 0]).property("ADBE Transform Group"));
    return out.join("\n");
})();
