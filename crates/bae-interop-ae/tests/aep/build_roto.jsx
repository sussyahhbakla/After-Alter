// Run in After Effects' window (`tools/ae/aectl run`: without one it ends when it meets Roto Brush), then
// gzip -9 -n <Folder.temp>/bae-aep-fixtures/roto.aep into this folder.
// Roto Brush on a solid, as it is when it was added: After Effects 26 has a text between its name and itself.
(function () {
    var out = new Folder(Folder.temp.fsName + "/bae-aep-fixtures");
    out.create();
    app.newProject();
    var c = app.project.items.addComp("Roto", 160, 90, 1, 1, 25);
    var e = c.layers.addSolid([0.8, 0.4, 0.2], "solid", 160, 90, 1).property("ADBE Effect Parade");
    e.addProperty("ADBE Samurai").property("/edgedetection").setValue(3);
    app.project.save(new File(out.fsName + "/roto.aep"));
    var names = e.property(1).name + ", " + e.property(1).property("/edgedetection").value;
    app.project.close(CloseOptions.DO_NOT_SAVE_CHANGES);
    return names;
})();
