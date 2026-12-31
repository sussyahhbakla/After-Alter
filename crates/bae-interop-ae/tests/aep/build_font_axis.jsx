// font_axis.aep: made in After Effects 26.2.1 (macOS, in Chinese).
//
// 1. This, in the window: a font axis can only be added by its menu.
//    var c = app.project.items.addComp("AX", 900, 300, 1, 2, 25); c.openInViewer().setActive();
//    var l = c.layers.addText("HHHH"), p = l.property("ADBE Text Properties").property("ADBE Text Document");
//    var d = p.value; d.font = "STIXTwoText"; d.fontSize = 100; d.applyFill = true; d.fillColor = [1, 1, 1]; p.setValue(d);
//    l.property("ADBE Transform Group").property("ADBE Position").setValue([20, 150]); l.selected = true;
// 2. Animation > Animate Text > Variable Font Axes > Weight; saved.
// 3. This, with `tools/ae/ae_script`:
app.open(new File("axis.aep"));
var P = app.project.item(1).layer(1).property("ADBE Text Properties").property("ADBE Text Animators").property(1)
    .property("ADBE Text Animator Properties").property("ADBE Text VF Axis 1");
P.setValueAtTime(0, 400); P.setValueAtTime(1, 700);
P.setTemporalEaseAtKey(1, [new KeyframeEase(0, 33.3)], [new KeyframeEase(10, 50)]);
P.setInterpolationTypeAtKey(2, KeyframeInterpolationType.LINEAR, KeyframeInterpolationType.HOLD);
P.expression = "value+50";
app.project.save(new File("font_axis.aep"));
