// What the project of a new version has besides project.jsx: everything it can keep that the
// version before does not know. Add to it with every release. `MEDIA` is the folder with the
// files versions.py makes.
(function () {
  var items = app.project.items, problems = [], comp;
  function transform(l) { return l.property("ADBE Transform Group"); }
  function step(name, f) { try { f(); } catch (e) { problems.push(name + ": " + e); } }
  for (var i = 1; i <= items.length; i++) if (items[i].name == "MAIN") comp = items[i];
  var box = comp.layer("box");
  step("masks", function () {
    var masks = box.property("ADBE Mask Parade"), first = masks.property(1), second = masks.addProperty("ADBE Mask Atom");
    first.color = [0, 1, .5]; first.maskMode = MaskMode.SUBTRACT; second.color = [1, 0, 1]; second.maskMode = MaskMode.LIGHTEN;
  });
  step("footage", function () {
    var files = ["a.tga", "b.bmp"];
    for (var i = 0; i < files.length; i++) {
      var l = comp.layers.add(app.project.importFile(new ImportOptions(new File(MEDIA + "/" + files[i]))));
      l.name = files[i]; transform(l).property("ADBE Scale").setValue([40, 40]); transform(l).property("ADBE Position").setValue([80 + i * 110, 50]);
    }
  });
  step("layer parameter", function () {
    var e = box.property("ADBE Effect Parade").addProperty("ADBE Set Matte3");
    e.name = "matte"; e.property(1).setValue(comp.layer("shape").index);
  });
  step("3D", function () {
    var l = comp.layers.addSolid([.7, .7, .2], "threed", 100, 100, 1);
    l.threeDLayer = true; transform(l).property("ADBE Position").setValue([200, 280, 150]); transform(l).property("ADBE Rotate Y").setValue(35);
  });
  step("kerning", function () {
    var t = comp.layers.addText("AVATAR"); t.name = "optical"; transform(t).property("ADBE Position").setValue([20, 250]);
    var p = t.property("ADBE Text Properties").property("ADBE Text Document"), v = p.value; v.autoKernType = AutoKernType.OPTICAL_KERN; p.setValue(v);
  });
  step("path mask", function () {
    var t = comp.layers.addText("along"); t.name = "along"; transform(t).property("ADBE Position").setValue([420, 300]);
    var m = t.property("ADBE Mask Parade").addProperty("ADBE Mask Atom"), s = new Shape(); s.vertices = [[0, 0], [90, 0], [90, 40], [0, 40]]; s.closed = true; m.property("ADBE Mask Shape").setValue(s);
    t.property("ADBE Text Properties").property("ADBE Text Path Options").property("ADBE Text Path").setValue(1); m.maskMode = MaskMode.ADD;
  });
  step("marker", function () { comp.markerProperty.setValueAtTime(1, new MarkerValue("hi")); });
  // 0.2.12: what a script keeps in the project's XMP.
  step("xmp", function () {
    var lib = new ExternalObject("lib:AdobeXMPScript"), mine = "http://example.com/mine/1.0/", meta = new XMPMeta(app.project.xmpPacket);
    XMPMeta.registerNamespace(mine, "mine"); meta.setProperty(mine, "text", "a <b> \u4f60"); app.project.xmpPacket = meta.serialize();
    if (String(new XMPMeta(app.project.xmpPacket).getProperty(mine, "text")) != "a <b> \u4f60") throw "not kept";
  });
  return "layers " + comp.numLayers + (problems.length ? " problems " + problems.join(" ; ") : "");
})()
