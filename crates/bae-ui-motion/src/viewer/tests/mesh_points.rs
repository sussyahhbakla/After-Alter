//! Mesh Warp's mesh in the panel.

use super::effect_points::point_viewer;
use super::*;
use bae_model::effect::mesh::{MESHES, Mesh};

/// As in After Effects 26.2.1: a vertex goes with its handles, a handle turns the one across,
/// Shift selects more of them, and where nothing is the layer is dragged.
#[test]
fn mesh_warps_vertices_and_handles_are_dragged() {
    const SIZE: [f64; 2] = [640.0, 360.0];
    let (mut h, _registry) = point_viewer();
    let solid = h.layer("solid");
    h.select(&[&solid]);
    let out = h.run(
        "effect.apply",
        json!({"layers": [solid], "match_name": "ADBE MESH WARP"}),
    );
    let fx = path(&out["effects"][0]);
    for id in [1, 2] {
        h.run(
            "attr.set",
            json!({"path": fx, "attr": bae_model::effect::param_attr(id), "value": {"type": "int", "value": 3}}),
        );
    }
    h.session().lock().selected_effects = vec![fx.clone()];
    h.tools().lock().set(Tool::Selection);
    h.frame(Vec::new(), Modifiers::NONE);
    // The mesh as it was dragged is beside the grid that is drawn, and no other.
    let mesh = |h: &H| match h.value(&fx, "param:0004") {
        Some(Value::Bytes(grid)) => {
            let Some(Value::Bytes(kept)) = h.value(&fx, MESHES) else {
                panic!("no meshes");
            };
            let [mesh] = &Mesh::all(&kept)[..] else {
                panic!("one is enough");
            };
            assert!(mesh.makes(&grid));
            mesh.clone()
        }
        None => Mesh::still([3, 3]),
        other => panic!("{other:?}"),
    };
    // Each point that is not where it was, and how far it went.
    let moved = |a: &Mesh, b: &Mesh| -> Vec<(usize, usize, [i64; 2])> {
        assert_eq!((a.size, b.size), ([4, 4], [4, 4]));
        let all = (0..16).flat_map(|i| (0..5).map(move |k| (i, k)));
        all.filter_map(|(i, k)| {
            let (a, b) = (a.vertices[i][k], b.vertices[i][k]);
            let by = [0, 1].map(|n| ((b[n] - a[n]) * SIZE[n]).round() as i64);
            (by != [0, 0]).then_some((i, k, by))
        })
        .collect()
    };
    let place = |m: &Mesh, i: usize, k: usize| {
        let [x, y] = m.vertices[i][k];
        (x * SIZE[0], y * SIZE[1])
    };
    let drag = |h: &mut H, what: &str, from: (f64, f64), by: (f64, f64)| {
        let to = (from.0 + by.0, from.1 + by.1);
        h.drag_to(from, to, Modifiers::NONE);
        let r = h.release(to, Modifiers::NONE);
        assert_eq!(r.invocations.len(), 1, "{what}: one undo step");
        h.apply(&r);
        h.frame(Vec::new(), Modifiers::NONE);
    };
    let position = h.value(&solid, "transform:position");

    let still = mesh(&h);
    drag(&mut h, "a vertex", place(&still, 5, 0), (40.0, 30.0));
    let first = mesh(&h);
    let whole = |i: usize, by: [i64; 2]| (0..5).map(move |k| (i, k, by));
    assert_eq!(moved(&still, &first), Vec::from_iter(whole(5, [40, 30])));

    // Its right handle, 71 pixels long: up, and the left one goes down.
    drag(&mut h, "a handle", place(&first, 5, 2), (0.0, -40.0));
    let turned = mesh(&h);
    assert_eq!(moved(&first, &turned), [(5, 2, [0, -40]), (5, 4, [9, 35])]);
    h.stage.undo(&h.author).unwrap();
    h.frame(Vec::new(), Modifiers::NONE);
    assert_eq!(mesh(&h), first);

    // One more with Shift: both go.
    let (x, y) = place(&first, 6, 0);
    h.click(x, y, Modifiers::SHIFT);
    drag(&mut h, "two", (x, y), (-10.0, 20.0));
    let both = mesh(&h);
    let want = whole(5, [-10, 20]).chain(whole(6, [-10, 20]));
    assert_eq!(moved(&first, &both), Vec::from_iter(want));
    // Shift takes it away again.
    let (x, y) = place(&both, 6, 0);
    h.click(x, y, Modifiers::SHIFT);
    drag(&mut h, "one again", place(&both, 5, 0), (20.0, 0.0));
    let one = mesh(&h);
    assert_eq!(moved(&both, &one), Vec::from_iter(whole(5, [20, 0])));
    assert_eq!(h.value(&solid, "transform:position"), position);

    // Where nothing is, the layer.
    drag(&mut h, "the layer", (550.0, 330.0), (15.0, 0.0));
    assert_eq!(mesh(&h), one);
    assert_ne!(h.value(&solid, "transform:position"), position);
}
