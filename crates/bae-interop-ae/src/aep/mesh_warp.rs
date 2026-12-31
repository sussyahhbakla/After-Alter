//! Mesh Warp's Distortion Mesh (`ADBE MESH WARP-0004`): BAE has the grid of it in the
//! parameter and After Effects' own data beside it ([`bae_model::effect::mesh`]).

pub(super) use bae_model::effect::mesh::MESHES;
use bae_model::effect::mesh::Mesh;
use bae_model::effect::param_attr;
use bae_model::{PrimTree, Value};
use std::borrow::Cow;
use std::collections::HashMap;

pub(super) const EFFECT: &str = "ADBE MESH WARP";
pub(super) const PARAM: &str = "ADBE MESH WARP-0004";
const ROWS: u32 = 1;
const COLUMNS: u32 = 2;
const MESH: u32 = 4;

/// The grid BAE draws of AE's mesh `data`; `None` when it is not one.
pub(super) fn grid(data: &[u8]) -> Option<Value> {
    let mut mesh = Mesh::read(data)?;
    // AE saves counts down then across. The vertices themselves run across
    // each row, just as in BAE. Only the two counts change places.
    mesh.size.reverse();
    Some(Value::Bytes(mesh.grid().into()))
}

fn swap_counts(data: &mut [u8]) {
    if let Some(head) = data.get_mut(..8) {
        head.rotate_left(4);
    }
}

/// What [`MESHES`] has of a file's `blocks`, one for each keyframe: each mesh once.
pub(super) fn meshes(blocks: &[&[u8]]) -> Value {
    let mut seen = std::collections::HashSet::new();
    let each = blocks.iter().filter(|d| seen.insert(**d));
    let mut data = Vec::new();
    for block in each {
        let start = data.len();
        data.extend_from_slice(block);
        swap_counts(&mut data[start..]);
    }
    Value::Bytes(data.into())
}

/// Mesh Warp's `effect` with its meshes as AE's, of as many rows and columns as
/// the effect says: those its grids were made of, else some with the grids' shape.
pub(super) fn as_ae_keeps(effect: &PrimTree) -> Cow<'_, PrimTree> {
    let key = param_attr(MESH);
    if !effect.spec.attrs.contains_key(&key) {
        return Cow::Borrowed(effect);
    }
    let count = |id: u32| {
        let a = effect.spec.attrs.get(&param_attr(id));
        let v = a.and_then(|a| a.value.as_ref()?.as_f64());
        v.unwrap_or(7.0).round() as usize
    };
    let cells = [count(COLUMNS), count(ROWS)];
    let kept = effect.spec.attrs.get(MESHES).and_then(|a| a.value.as_ref());
    let kept = match kept {
        Some(Value::Bytes(b)) => Mesh::all(b),
        _ => Vec::new(),
    };
    let kept: HashMap<Vec<u8>, Mesh> = kept.into_iter().map(|m| (m.grid(), m)).collect();
    let mut out = effect.clone();
    if let Some(a) = out.spec.attrs.get_mut(&key) {
        let keys = a.keyframes.values_mut().map(|k| &mut k.value);
        for value in a.value.iter_mut().chain(keys) {
            let Value::Bytes(grid) = value else { continue };
            if let Some(mesh) = kept.get(&grid[..]) {
                let mut data = mesh.data();
                // Older imports stored the AE header verbatim. Keep it when
                // it already agrees with Rows and Columns in AE order.
                if mesh.size.map(|n| n - 1) != [cells[1], cells[0]] {
                    swap_counts(&mut data);
                }
                *grid = data.into();
            } else if let Some(mesh) = Mesh::through_grid(grid, cells) {
                let mut data = mesh.data();
                swap_counts(&mut data);
                *grid = data.into();
            }
        }
    }
    Cow::Owned(out)
}

/// Whether `data` is a mesh as AE keeps it.
pub(super) fn is_aes(data: &[u8]) -> bool {
    Mesh::read(data).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_model::{AttrSpec, PrimSpec};

    fn effect_with(cells: [usize; 2], kept: Value, grid: Value) -> PrimTree {
        let mut spec = PrimSpec::default();
        spec.attrs.insert(MESHES.into(), AttrSpec::with_value(kept));
        for (id, value) in [
            (ROWS, Value::Int(cells[1] as i64)),
            (COLUMNS, Value::Int(cells[0] as i64)),
            (MESH, grid),
        ] {
            spec.attrs
                .insert(param_attr(id).into(), AttrSpec::with_value(value));
        }
        PrimTree {
            name: "Warp".into(),
            spec,
            children: Vec::new(),
        }
    }

    #[test]
    fn rectangular_mesh_warp_keeps_rows_handles_and_keyframes() {
        use bae_model::{Keyframe, Time};
        for [columns, rows] in [[7, 13], [13, 7]] {
            let cells = [columns, rows];
            // AE's two counts, followed by the same row-major vertex records.
            let ae = |m: &Mesh| {
                let mut bytes = m.data();
                bytes[..4].copy_from_slice(&((rows + 1) as u32).to_be_bytes());
                bytes[4..8].copy_from_slice(&((columns + 1) as u32).to_be_bytes());
                bytes
            };
            let still = Mesh::still(cells);
            let mut moved = still.clone();
            let i = 2 * (columns + 1) + 1;
            moved.move_vertex(i, [0.03125, 0.015625]);
            moved.move_handle(i, 2, [0., 0.015625], [640., 360.]);
            let first = ae(&still);
            let second = ae(&moved);
            let kept = meshes(&[&first, &second, &first]);
            assert_eq!(
                kept,
                Value::Bytes([still.data(), moved.data()].concat().into())
            );
            let a = grid(&first).unwrap();
            let b = grid(&second).unwrap();
            assert_eq!(a, Value::Bytes(still.grid().into()));
            assert_eq!(
                b,
                Value::Bytes(Mesh::read(&moved.data()).unwrap().grid().into())
            );
            let mut effect = effect_with(cells, kept, a);
            let key = param_attr(MESH);
            effect
                .spec
                .attrs
                .get_mut(&key)
                .unwrap()
                .keyframes
                .insert(Time::ZERO, Keyframe::linear(b));
            let written = as_ae_keeps(&effect);
            let attr = &written.spec.attrs[&key];
            assert_eq!(attr.value, Some(Value::Bytes(first.into())));
            assert_eq!(
                attr.keyframes[&Time::ZERO].value,
                Value::Bytes(second.into())
            );
        }
    }

    #[test]
    fn rectangular_mesh_warp_preserves_old_bae_and_original_ae_records() {
        let cells = [7, 13];
        let mut old = Mesh::still(cells);
        old.move_vertex(9, [0.01, -0.02]);
        let mut ae = old.data();
        ae[..8].rotate_left(4);
        // A native BAE mesh and an old import whose counts were interpreted
        // backwards. Export must not mutate either stored grid or mesh.
        for stored in [old.data(), ae.clone()] {
            let mesh = Mesh::read(&stored).unwrap();
            let original = Value::Bytes(mesh.grid().into());
            let effect = effect_with(cells, Value::Bytes(stored.into()), original.clone());
            let written = as_ae_keeps(&effect);
            let key = param_attr(MESH);
            assert_eq!(
                written.spec.attrs[&key].value,
                Some(Value::Bytes(ae.clone().into()))
            );
            assert_eq!(effect.spec.attrs[&key].value, Some(original));
        }
    }

    /// AE's own mesh is written as long as nobody changed its grid, else one of the grid.
    #[test]
    fn aes_mesh_is_written_while_its_grid_is_there() {
        let mut aes = Mesh::still([7, 7]);
        aes.vertices[27][0] = [0.5, 0.4375];
        let bytes = |b: &[u8]| AttrSpec::with_value(Value::Bytes(b.to_vec().into()));
        let mut effect = PrimTree {
            name: "Mesh".into(),
            spec: PrimSpec::default(),
            children: Vec::new(),
        };
        let two = [&Mesh::still([7, 7]).data()[..], &aes.data()];
        let kept = AttrSpec::with_value(meshes(&[two[0], two[1], two[0]]));
        assert_eq!(kept, bytes(&two.concat()));
        effect.spec.attrs.insert(MESHES.into(), kept);
        let mut written = |grid: &[u8]| {
            let key = param_attr(MESH);
            effect.spec.attrs.insert(key.as_str().into(), bytes(grid));
            let out = as_ae_keeps(&effect);
            match out.spec.attrs[&key].value.clone() {
                Some(Value::Bytes(b)) => Mesh::read(&b).unwrap(),
                other => panic!("{other:?}"),
            }
        };
        let mut grid = aes.grid();
        assert_eq!(written(&grid), aes);
        grid[2..6].copy_from_slice(&0.01_f32.to_le_bytes());
        let anew = written(&grid);
        assert_eq!(anew.size, [8, 8]);
        assert!((anew.vertices[0][0][0] - 0.01).abs() < 1e-6 && anew != aes);
    }
}
