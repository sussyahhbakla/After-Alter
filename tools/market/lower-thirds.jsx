// Makes templates/lower-thirds.bae: run it in an empty project (File > Scripts), then save.
// The project is what counts; this is here so that it can be made again.
(function () {
    var W = 1920, H = 1080, D = 6, FPS = 25;
    var folder = app.project.items.addFolder("Lower Thirds");
    function ease(p, i, out) {
        var n = p.value instanceof Array ? 3 : 1, a = [], b = [];
        if (p.propertyValueType == PropertyValueType.TwoD_SPATIAL || p.propertyValueType == PropertyValueType.ThreeD_SPATIAL) { n = 1; }
        for (var k = 0; k < n; k++) { a.push(new KeyframeEase(0, 88)); b.push(new KeyframeEase(0, 28)); }
        p.setTemporalEaseAtKey(i, out ? b : a, out ? a : b);
    }
    function keys(p, list) {
        for (var i = 0; i < list.length; i++) { p.setValueAtTime(list[i][0], list[i][1]); }
        for (i = 1; i <= p.numKeys; i++) { try { ease(p, i, i > p.numKeys / 2); } catch (e) { p.setInterpolationTypeAtKey(i, KeyframeInterpolationType.BEZIER); } }
    }
    function comp(name) {
        var c = app.project.items.addComp(name, W, H, 1, D, FPS);
        c.parentFolder = folder;
        var n = c.layers.addNull(D);
        n.name = "Colors"; n.source.name = "Colors"; n.enabled = false; n.label = 2;
        var e = n.property("Effects").addProperty("ADBE Color Control"); e.name = "Accent";
        e.property(1).setValue([0.96, 0.33, 0.27]);
        e = n.property("Effects").addProperty("ADBE Color Control"); e.name = "Panel";
        e.property(1).setValue([0.08, 0.09, 0.13]);
        return c;
    }
    function box(c, name, size, at, anchor, color) {
        var s = c.layers.addShape(); s.name = name;
        var g = s.property("Contents").addProperty("ADBE Vector Group"); g.name = name;
        var v = g.property("Contents");
        var r = v.addProperty("ADBE Vector Shape - Rect"); r.property("Size").setValue(size);
        r.property("Position").setValue([size[0] * anchor[0], size[1] * anchor[1]]);
        var f = v.addProperty("ADBE Vector Graphic - Fill");
        f.property("Color").expression = 'thisComp.layer("Colors").effect("' + color + '")(1)';
        s.position.setValue(at);
        return s;
    }
    function text(c, words, size, at, color, bold) {
        var t = c.layers.addText(words), p = t.property("Source Text"), d = p.value;
        d.fontSize = size; d.fillColor = color; d.font = bold ? "Arial-BoldMT" : "ArialMT";
        d.justification = ParagraphJustification.LEFT_JUSTIFY;
        p.setValue(d); t.position.setValue(at);
        return t;
    }
    function inOut(t, from, start, end) {
        var at = t.position.value, o = [at[0] + from[0], at[1] + from[1]];
        keys(t.position, [[start, o], [start + 0.7, [at[0], at[1]]], [end - 0.5, [at[0], at[1]]], [end, o]]);
        keys(t.opacity, [[start, 0], [start + 0.35, 100], [end - 0.35, 100], [end, 0]]);
    }
    // 1. A bar grows, the words come out of it.
    var c = comp("Lower Third - Bar");
    var name = text(c, "Your Name", 76, [196, 862], [1, 1, 1], true); name.name = "Name";
    var role = text(c, "What you do", 40, [198, 922], [0.82, 0.84, 0.90], false); role.name = "Role";
    inOut(name, [-60, 0], 0.35, D - 0.2); inOut(role, [-60, 0], 0.5, D - 0.3);
    var bar = box(c, "Bar", [10, 138], [160, 936], [0, -0.5], "Accent");
    keys(bar.scale, [[0, [100, 0]], [0.6, [100, 100]], [D - 0.6, [100, 100]], [D, [100, 0]]]);
    // 2. A panel opens, with the role on a tab.
    c = comp("Lower Third - Panel");
    var panel = box(c, "Panel", [760, 124], [150, 800], [0.5, 0.5], "Panel");
    keys(panel.scale, [[0, [0, 100]], [0.7, [100, 100]], [D - 0.6, [100, 100]], [D - 0.05, [0, 100]]]);
    var tab = box(c, "Tab", [430, 62], [150, 924], [0.5, 0.5], "Accent");
    keys(tab.scale, [[0.3, [0, 100]], [0.95, [100, 100]], [D - 0.8, [100, 100]], [D - 0.25, [0, 100]]]);
    name = text(c, "Your Name", 70, [188, 886], [1, 1, 1], true); name.name = "Name"; inOut(name, [-40, 0], 0.4, D - 0.3);
    role = text(c, "What you do", 34, [188, 967], [1, 1, 1], false); role.name = "Role"; inOut(role, [-40, 0], 0.7, D - 0.5);
    // 3. A line is drawn, the words come from both sides of it.
    c = comp("Lower Third - Line");
    var line = box(c, "Line", [620, 5], [160, 890], [0.5, 0], "Accent");
    keys(line.scale, [[0, [0, 100]], [0.7, [100, 100]], [D - 0.6, [100, 100]], [D, [0, 100]]]);
    name = text(c, "Your Name", 74, [158, 868], [1, 1, 1], true); name.name = "Name"; inOut(name, [0, 34], 0.35, D - 0.3);
    role = text(c, "What you do", 38, [160, 944], [0.82, 0.84, 0.90], false); role.name = "Role"; inOut(role, [0, -30], 0.5, D - 0.4);
    return folder.numItems;
})();
