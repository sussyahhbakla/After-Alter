//! The mesh of After Effects' Mesh Warp (`ADBE MESH WARP`, parameter 4).
//!
//! In After Effects' file: how many vertices there are down and across (big-endian u32), 12
//! bytes, and for each vertex, row by row, ten f32: where it is and where the tips of its
//! handles up, right, down and left are, 0 to 1 across and down the layer. Undistorted, a
//! handle goes a third of the way to the next vertex. BAE's own records have the counts
//! across then down. The AE importer and exporter swap just those two words.
//!
//! The parameter has the grid of it that is drawn, as in every BAE since 0.2.0, so that an
//! older one shows it too: columns and rows as bytes, then how far each place is moved,
//! little-endian f32 pairs. The meshes the grids were made of are beside it ([`MESHES`]), one
//! after the other in no order: a grid's is the one that makes this grid, whatever became of
//! the keyframes meanwhile, and a grid somebody changed without it has none.

use std::collections::HashSet;

/// A place, or how far something moves: across and down.
pub type P = [f64; 2];

/// As many vertices as a mesh has across or down at most.
pub const MOST: usize = 32;
/// Nodes across and down of a mesh's grid.
const NODES: usize = 32;
/// The effect's attribute with the meshes its grids were made of. (BAE has had it since 0.2.0,
/// with the one mesh of an `.aep`.)
pub const MESHES: &str = "ae:mesh";
const HEAD: usize = 20;
/// Where the handles go: up, right, down, left.
const HANDLES: [P; 4] = [[0., -1.], [1., 0.], [0., 1.], [-1., 0.]];

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// Vertices across and down: one more than the effect's Columns and Rows.
    pub size: [usize; 2],
    /// Each vertex, row by row, and the tips of its handles up, right, down and left.
    pub vertices: Vec<[P; 5]>,
    /// What After Effects has between the size and the vertices.
    head: [u8; 12],
}

impl Mesh {
    /// The mesh of `cells` columns and rows whose vertices, and what is between them, are where
    /// `place` has them.
    fn through(cells: [usize; 2], place: impl Fn(P) -> P) -> Self {
        let cells = cells.map(|n| n.clamp(1, MOST - 1));
        let [columns, rows] = cells.map(|n| n as f64);
        let at = |[c, r]: P| place([c / columns, r / rows]);
        // The handle of `from` on the edge to its neighbour `step` away: the edge goes through
        // the points a third and two thirds along it.
        let handle = |from: P, step: P| -> P {
            let [c, r] = [from[0] + step[0], from[1] + step[1]];
            if c < 0. || r < 0. || c > columns || r > rows {
                return at(from);
            }
            let along = |t: f64| at([from[0] + step[0] * t, from[1] + step[1] * t]);
            let [a, b, c, d] = [0., 1. / 3., 2. / 3., 1.].map(along);
            std::array::from_fn(|k| (18. * b[k] - 5. * a[k] - 9. * c[k] + 2. * d[k]) / 6.)
        };
        let size = cells.map(|n| n + 1);
        let vertices = (0..size[1]).flat_map(|r| (0..size[0]).map(move |c| [c as f64, r as f64]));
        let vertices = vertices.map(|v| {
            let [up, right, down, left] = HANDLES.map(|step| handle(v, step));
            [at(v), up, right, down, left].map(|p| p.map(|n| f64::from(n as f32)))
        });
        Self {
            size,
            vertices: vertices.collect(),
            head: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x0d, 0x0d],
        }
    }

    /// An undistorted one of `cells` columns and rows.
    pub fn still(cells: [usize; 2]) -> Self {
        Self::through(cells, |at| at)
    }

    /// One mesh in BAE's [`MESHES`] representation.
    pub fn read(data: &[u8]) -> Option<Self> {
        Self::first(data).and_then(|(mesh, rest)| rest.is_empty().then_some(mesh))
    }

    /// The mesh `data` begins with, and what comes after it.
    fn first(data: &[u8]) -> Option<(Self, &[u8])> {
        let size = [0, 4].map(|i| data.get(i..i + 4)?.try_into().ok().map(u32::from_be_bytes));
        let size = [size[0]? as usize, size[1]? as usize];
        if size.iter().any(|n| !(2..=MOST).contains(n)) {
            return None;
        }
        let (data, rest) = data.split_at_checked(HEAD + size[0] * size[1] * 40)?;
        let point = |b: &[u8; 8]| {
            let [x, y] = [0, 4].map(|i| f32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]));
            [x, y].map(f64::from)
        };
        let points = data[HEAD..].as_chunks::<8>().0;
        let mesh = Self {
            size,
            vertices: (points.as_chunks::<5>().0.iter())
                .map(|v| v.each_ref().map(point))
                .collect(),
            head: data[8..HEAD].try_into().ok()?,
        };
        Some((mesh, rest))
    }

    /// The meshes of [`MESHES`].
    pub fn all(mut data: &[u8]) -> Vec<Self> {
        let next = || {
            let (mesh, rest) = Self::first(data)?;
            data = rest;
            Some(mesh)
        };
        std::iter::from_fn(next).collect()
    }

    /// One of `cells` columns and rows with the shape of `grid`, as nearly as it can have it.
    pub fn through_grid(grid: &[u8], cells: [usize; 2]) -> Option<Self> {
        let moved = field(grid)?;
        Some(Self::through(cells, |at| {
            let by = moved(at);
            [at[0] + by[0], at[1] + by[1]]
        }))
    }

    /// This one with `cells` columns and rows, as nearly as they can have its shape.
    pub fn with_cells(self, cells: [usize; 2]) -> Self {
        let cells = cells.map(|n| n.clamp(1, MOST - 1));
        if self.size == cells.map(|n| n + 1) {
            return self;
        }
        let mut new = Self::through(cells, |at| self.at(at));
        new.head = self.head;
        new
    }

    /// As BAE keeps it in [`MESHES`].
    pub fn data(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEAD + self.vertices.len() * 40);
        for n in self.size {
            out.extend((n as u32).to_be_bytes());
        }
        out.extend(self.head);
        for v in self.vertices.iter().flatten().flatten() {
            out.extend((*v as f32).to_be_bytes());
        }
        out
    }

    /// Its edges, each as a Bezier curve from vertex to vertex.
    pub fn edges(&self) -> impl Iterator<Item = [P; 4]> + '_ {
        let [columns, rows] = self.size;
        let edge = move |i: usize, j: usize, out: usize, into: usize| {
            let (a, b) = (&self.vertices[i], &self.vertices[j]);
            [a[0], a[out], b[into], b[0]]
        };
        (0..columns * rows).flat_map(move |i| {
            let across = (i % columns + 1 < columns).then(|| edge(i, i + 1, 2, 4));
            let down = (i + columns < columns * rows).then(|| edge(i, i + columns, 3, 1));
            across.into_iter().chain(down)
        })
    }

    /// The numbers as [`Self::data`] keeps them: a grid is the same to the bit before and after
    /// the mesh was stored.
    fn round(vertex: &mut [P; 5]) {
        for n in vertex.iter_mut().flatten() {
            *n = f64::from(*n as f32);
        }
    }

    /// Moves the vertex `i` with its handles.
    pub fn move_vertex(&mut self, i: usize, by: P) {
        let Some(v) = self.vertices.get_mut(i) else {
            return;
        };
        for p in v.iter_mut() {
            *p = [p[0] + by[0], p[1] + by[1]];
        }
        Self::round(v);
    }

    /// Moves handle `k` (1 to 4) of the vertex `i`, on a layer of `size` pixels. The one on
    /// the other side turns with it and stays as long (AE 26.2.1).
    pub fn move_handle(&mut self, i: usize, k: usize, by: P, size: P) {
        let Some(v) = self.vertices.get_mut(i) else {
            return;
        };
        v[k] = [v[k][0] + by[0], v[k][1] + by[1]];
        let other = (k + 1) % 4 + 1;
        let arm = |tip: P| [0, 1].map(|n| (tip[n] - v[0][n]) * size[n]);
        let long = |[x, y]: P| x.hypot(y);
        let (own, across) = (arm(v[k]), arm(v[other]));
        if long(own) > 0. {
            let times = long(across) / long(own);
            v[other] = std::array::from_fn(|n| v[0][n] - own[n] * times / size[n]);
        }
        Self::round(v);
    }

    /// Where the place `at` of the layer (0 to 1) goes: each cell is a Coons patch of its four
    /// edges.
    fn at(&self, [u, v]: P) -> P {
        let [columns, rows] = self.size;
        let (x, y) = (u * (columns - 1) as f64, v * (rows - 1) as f64);
        let (c, r) = ((x as usize).min(columns - 2), (y as usize).min(rows - 2));
        let (s, t) = (x - c as f64, y - r as f64);
        let vertex = |c: usize, r: usize| &self.vertices[r * columns + c];
        let (p00, p10) = (vertex(c, r), vertex(c + 1, r));
        let (p01, p11) = (vertex(c, r + 1), vertex(c + 1, r + 1));
        let edge = |a: P, b: P, c: P, d: P, t: f64| -> P {
            let s = 1.0 - t;
            std::array::from_fn(|k| {
                s * s * s * a[k]
                    + 3.0 * s * s * t * b[k]
                    + 3.0 * s * t * t * c[k]
                    + t * t * t * d[k]
            })
        };
        let top = edge(p00[0], p00[2], p10[4], p10[0], s);
        let bottom = edge(p01[0], p01[2], p11[4], p11[0], s);
        let left = edge(p00[0], p00[3], p01[1], p01[0], t);
        let right = edge(p10[0], p10[3], p11[1], p11[0], t);
        std::array::from_fn(|k| {
            (1.0 - t) * top[k] + t * bottom[k] + (1.0 - s) * left[k] + s * right[k]
                - ((1.0 - s) * (1.0 - t) * p00[0][k]
                    + s * (1.0 - t) * p10[0][k]
                    + (1.0 - s) * t * p01[0][k]
                    + s * t * p11[0][k])
        })
    }

    /// How far [`NODES`] × [`NODES`] places, evenly over the layer, are moved, row by row.
    fn displacement(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        places().map(|from| {
            let to = self.at(from);
            [0, 1].map(|k| (to[k] - from[k]) as f32)
        })
    }

    /// Its grid: what the parameter has.
    pub fn grid(&self) -> Vec<u8> {
        as_grid(self.displacement())
    }

    /// Whether `grid` is its.
    pub fn makes(&self, grid: &[u8]) -> bool {
        let numbers = self.displacement().flatten().flat_map(f32::to_le_bytes);
        grid.len() == GRID && grid[..2] == [NODES as u8; 2] && numbers.eq(grid[2..].iter().copied())
    }

    /// The one on the straight way from this to `to` whose grid is `grid`.
    pub fn on_the_way(&self, to: &Self, grid: &[u8]) -> Option<Self> {
        if self.size != to.size || grid.len() != GRID || grid[..2] != [NODES as u8; 2] {
            return None;
        }
        let numbers =
            |m: &Self| -> Vec<f64> { m.displacement().flatten().map(f64::from).collect() };
        let there = grid[2..].as_chunks::<4>().0.iter();
        let there: Vec<_> = there.map(|b| f64::from(f32::from_le_bytes(*b))).collect();
        let (a, b) = (numbers(self), numbers(to));
        let [mut gone, mut whole] = [0.0; 2];
        for ((a, b), n) in a.iter().zip(&b).zip(&there) {
            gone += (n - a) * (b - a);
            whole += (b - a) * (b - a);
        }
        let way = if whole > 0.0 { gone / whole } else { 0.0 };
        let mut mesh = self.clone();
        let ends = mesh.vertices.iter_mut().flatten().flatten();
        for (a, b) in ends.zip(to.vertices.iter().flatten().flatten()) {
            *a += (b - *a) * way;
        }
        mesh.vertices.iter_mut().for_each(Self::round);
        let near = numbers(&mesh)
            .iter()
            .zip(&there)
            .all(|(a, b)| (a - b).abs() < 1e-5);
        near.then_some(mesh)
    }
}

/// Bytes of a grid of [`NODES`] × [`NODES`].
const GRID: usize = 2 + NODES * NODES * 8;

/// The places a grid of [`NODES`] × [`NODES`] has, row by row, 0 to 1.
fn places() -> impl Iterator<Item = P> {
    let place = |i: usize| i as f64 / (NODES - 1) as f64;
    (0..NODES * NODES).map(move |i| [place(i % NODES), place(i / NODES)])
}

fn as_grid(moved: impl Iterator<Item = [f32; 2]>) -> Vec<u8> {
    let mut grid = Vec::with_capacity(GRID);
    grid.extend([NODES as u8; 2]);
    grid.extend(moved.flatten().flat_map(f32::to_le_bytes));
    grid
}

/// How far `grid` moves a place (0 to 1): bilinear between its nodes, as it is drawn. `None`
/// when it is no grid.
fn field(grid: &[u8]) -> Option<impl Fn(P) -> P + '_> {
    let [columns, rows] = [0, 1].map(|i| usize::from(*grid.get(i).unwrap_or(&0)));
    let size = 2..=32;
    if !size.contains(&columns) || !size.contains(&rows) || grid.len() != 2 + columns * rows * 8 {
        return None;
    }
    let nodes = grid[2..].as_chunks::<4>().0;
    let node = move |c: usize, r: usize, k: usize| -> f64 {
        f64::from(f32::from_le_bytes(nodes[(r * columns + c) * 2 + k]))
    };
    Some(move |[u, v]: P| {
        let (x, y) = (u * (columns - 1) as f64, v * (rows - 1) as f64);
        let (c, r) = ((x as usize).min(columns - 2), (y as usize).min(rows - 2));
        let (s, t) = (x - c as f64, y - r as f64);
        std::array::from_fn(|k| {
            let row = |r| (1.0 - s) * node(c, r, k) + s * node(c + 1, r, k);
            (1.0 - t) * row(r) + t * row(r + 1)
        })
    })
}

/// The grid `way` (0 to 1) of the way from one keyframe to the next. Every number of After
/// Effects' mesh goes straight on (AE 26.2.1), and what is drawn of it as well: a place goes
/// where so and so much of each number says. `None` where one of them is no grid.
pub fn between(from: &[u8], to: &[u8], way: f64) -> Option<Vec<u8>> {
    let mix = |a: f64, b: f64| (a + (b - a) * way) as f32;
    let (a, b) = (field(from)?, field(to)?);
    if from[..2] != to[..2] {
        return Some(as_grid(places().map(|at| {
            let (a, b) = (a(at), b(at));
            [0, 1].map(|k| mix(a[k], b[k]))
        })));
    }
    let [a, b] = [from, to].map(|g| g[2..].as_chunks::<4>().0.iter());
    let number = |n: &[u8; 4]| f64::from(f32::from_le_bytes(*n));
    let numbers = a.zip(b).map(|(a, b)| mix(number(a), number(b)));
    let head = from[..2].iter().copied();
    Some(head.chain(numbers.flat_map(f32::to_le_bytes)).collect())
}

/// `meshes` ([`MESHES`]) and `mesh`, without those that make none of `grids` any more.
pub fn with_mesh<'a>(meshes: &[u8], grids: impl Iterator<Item = &'a [u8]>, mesh: &Mesh) -> Vec<u8> {
    let grids: HashSet<&[u8]> = grids.collect();
    let kept = Mesh::all(meshes).into_iter();
    let kept = kept.filter(|m| m != mesh && grids.contains(&m.grid()[..]));
    kept.flat_map(|m| m.data()).chain(mesh.data()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(mesh: &Mesh, i: usize, j: usize) -> [f32; 2] {
        mesh.displacement().nth(j * NODES + i).unwrap()
    }

    /// A new effect's mesh is After Effects', to the byte, and moves nothing.
    #[test]
    fn a_new_mesh_is_still() {
        let mesh = Mesh::still([7, 7]);
        let data = mesh.data();
        let head = [
            0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x0d, 0x0d,
        ];
        assert_eq!((data.len(), &data[..20]), (20 + 64 * 40, &head[..]));
        let third = 1.0 / 21.0;
        let first = [0., 0., 0., 0., third, 0., 0., third, 0., 0.0_f32];
        assert_eq!(data[20..60], first.map(f32::to_be_bytes).concat());
        assert_eq!(Mesh::read(&data).unwrap(), mesh);
        assert!(mesh.displacement().flatten().all(|v: f32| v.abs() < 1e-5));
    }

    #[test]
    fn a_moved_vertex_drags_its_neighbourhood() {
        let mut mesh = Mesh::still([2, 2]);
        mesh.move_vertex(4, [0.1, 0.05]);
        // Node (16, 16) sits at 0.516, just past the vertex.
        let [x, y] = node(&mesh, 16, 16);
        assert!((x - 0.1).abs() < 0.01 && (y - 0.05).abs() < 0.01, "{x} {y}");
        assert_eq!(node(&mesh, 0, 0), [0.0, 0.0]);
        // Two across and two down of three each, and so the other way.
        assert_eq!(mesh.edges().count(), 12);
        let to_it = |e: &[P; 4]| e[3] == mesh.vertices[4][0];
        let ends: Vec<_> = mesh.edges().filter(to_it).map(|e| (e[0], e[2])).collect();
        let v = &mesh.vertices;
        assert_eq!(ends, [(v[1][0], v[4][1]), (v[3][0], v[4][4])]);
        // Finer, it has the same shape.
        let finer = mesh.clone().with_cells([6, 6]);
        assert_eq!(finer.size, [7, 7]);
        for (a, b) in mesh.displacement().zip(finer.displacement()) {
            let apart = [0, 1].map(|k| (a[k] - b[k]).abs());
            assert!(apart.iter().all(|d| *d < 4e-3), "{a:?} {b:?}");
        }
    }

    /// A mesh made of a grid goes where the grid went: of one that was dragged in the Effect
    /// Controls of BAE 0.2.9 and before too.
    #[test]
    fn a_mesh_of_a_grid_goes_where_it_went() {
        for (columns, rows) in [(8_u8, 8_u8), (4, 6), (32, 32)] {
            let mut old = vec![columns, rows];
            for i in 0..usize::from(columns) * usize::from(rows) {
                let wave = |k: usize| ((i * (3 + k)) as f32 * 0.7).sin() * 0.03;
                // Smooth where it is finer than the mesh.
                let x = (i % usize::from(columns)) as f32 / f32::from(columns - 1);
                let d = if columns == 32 {
                    [0.05 * x * (1.0 - x), 0.02 * x]
                } else {
                    [wave(0), wave(1)]
                };
                old.extend(d.iter().flat_map(|v| v.to_le_bytes()));
            }
            let cells = match columns {
                32 => [7, 7],
                _ => [columns, rows].map(|n| usize::from(n) - 1),
            };
            let mesh = Mesh::through_grid(&old, cells).unwrap();
            let field = field(&old).unwrap();
            for (i, got) in mesh.displacement().enumerate() {
                let at = [i % NODES, i / NODES].map(|n| n as f64 / 31.0);
                for (got, wanted) in got.into_iter().zip(field(at)) {
                    let apart = (f64::from(got) - wanted).abs();
                    assert!(apart < 2e-4, "{i}: {got} {wanted}");
                }
            }
        }
    }

    /// The grids go straight on as the meshes do, and tell which mesh they are of.
    #[test]
    fn a_grid_tells_its_mesh() {
        let (still, mut far) = (Mesh::still([3, 2]), Mesh::still([3, 2]));
        far.move_vertex(5, [0.2, -0.1]);
        far.move_handle(6, 2, [0.05, 0.1], [600., 400.]);
        let (from, to) = (still.grid(), far.grid());
        assert!(still.makes(&from) && far.makes(&to) && !still.makes(&to));
        let kept = [far.data(), still.data()].concat();
        assert_eq!(Mesh::all(&kept), [far.clone(), still.clone()]);
        for way in [0.25, 0.5, 0.9] {
            let grid = between(&from, &to, way).unwrap();
            let mesh = still.on_the_way(&far, &grid).unwrap();
            let ends = (still.vertices.iter().flatten().flatten())
                .zip(far.vertices.iter().flatten().flatten());
            for ((a, b), c) in ends.zip(mesh.vertices.iter().flatten().flatten()) {
                assert!((a + (b - a) * way - c).abs() < 1e-6, "{way}: {a} {b} {c}");
            }
        }
        let mut other = far.clone();
        other.move_vertex(1, [0.3, 0.]);
        assert_eq!(still.on_the_way(&far, &other.grid()), None);
        // Another mesh for the second keyframe: the one it had goes, the first one's stays.
        let grids = [from.clone(), other.grid()];
        let grids = || grids.iter().map(|g| &g[..]);
        let new = with_mesh(&kept, grids(), &other);
        assert_eq!(Mesh::all(&new), [still.clone(), other.clone()]);
        assert_eq!(with_mesh(&new, grids(), &other), new);
        // From a grid of another size that moves nothing.
        let small = [&[2_u8, 2][..], &[0; 32]].concat();
        let (a, b) = (
            between(&small, &to, 0.5).unwrap(),
            between(&from, &to, 0.5).unwrap(),
        );
        let (a, b) = (field(&a).unwrap(), field(&b).unwrap());
        for at in places() {
            let apart = [0, 1].map(|k| (a(at)[k] - b(at)[k]).abs());
            assert!(apart.iter().all(|d| *d < 1e-5), "{at:?}: {apart:?}");
        }
        assert_eq!(between(&[1, 2, 3], &to, 0.5), None);
    }

    /// A grid is the same to the bit on every computer: a project goes from one to the other
    /// and its meshes are still known by their grids. (Only adding and multiplying makes it.)
    #[test]
    fn a_grid_is_the_same_everywhere() {
        let mut mesh = Mesh::still([7, 5]);
        for i in 0..mesh.vertices.len() {
            let by = |n: usize| ((i * 37 + n * 11) % 23) as f64 / 230. - 0.05;
            mesh.move_vertex(i, [by(0), by(1)]);
        }
        let digest = |bytes: &[u8]| {
            let next = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
            bytes.iter().fold(0xcbf2_9ce4_8422_2325, next)
        };
        let half = between(&Mesh::still([7, 5]).grid(), &mesh.grid(), 0.3).unwrap();
        let all = [mesh.data(), mesh.grid(), half].map(|b| digest(&b));
        assert_eq!(
            all,
            [
                0xbfe5_3abc_6b50_94e4,
                0xc70d_ee83_0997_62d8,
                0x072c_ae49_07f9_4fd4,
            ]
        );
    }

    /// A handle moved on a layer of 600 × 400 with 3 × 3 cells: what After Effects 26.2.1 had
    /// in its file then.
    #[test]
    fn a_handle_turns_the_one_across() {
        let size = [600., 400.];
        for (k, by, other, ae) in [
            (2, [0., -40.], 4, [9.5, 34.3]),
            (1, [-40., 0.], 3, [29.73, -11.41]),
        ] {
            let still = Mesh::still([3, 3]);
            let mut mesh = still.clone();
            mesh.move_handle(5, k, [by[0] / size[0], by[1] / size[1]], size);
            for (i, (a, b)) in still.vertices.iter().zip(&mesh.vertices).enumerate() {
                for n in 0..5 {
                    let moved = [0, 1].map(|d| (b[n][d] - a[n][d]) * size[d]);
                    let want = match (i, n) {
                        (5, n) if n == k => by,
                        (5, n) if n == other => ae,
                        _ => [0.; 2],
                    };
                    let near = |d: usize| (moved[d] - want[d]).abs() < 0.02;
                    assert!(near(0) && near(1), "{i} {n}: {moved:?}, not {want:?}");
                }
            }
        }
    }

    #[test]
    fn other_data_is_no_mesh() {
        assert!(Mesh::read(&[0; 40]).is_none());
        assert!(Mesh::through_grid(&[], [7, 7]).is_none() && Mesh::all(&[0; 40]).is_empty());
    }
}
