//! Mesh Warp's mesh in the Effect Controls: a small one, its vertices to be dragged. And what
//! the viewer needs too: which mesh the effect has, and a new one for it.
use std::sync::Arc;

use crate::common::{self, Edit};
use crate::session::SharedSession;
use bae_model::effect::mesh::{MESHES, Mesh, P, with_mesh};
use bae_model::effect::param_attr;
use bae_model::{Bytes, PrimPath, Stage, Time, Value};
use bae_motion::query;
use bae_ui::PanelContext;
use bae_ui::theme::color;
use egui::{Context, Id, Pos2, Sense, Ui, pos2, vec2};

/// The parameter with the grid.
pub(crate) const MESH: u32 = 4;

/// Which mesh an effect's grid was last known to be of.
#[derive(Clone)]
struct Known {
    grid: Bytes,
    cells: [usize; 2],
    /// Of the effect's own meshes then ([`Bytes::digest`]).
    kept: u64,
    mesh: Arc<Mesh>,
}

fn known(effect: &PrimPath) -> Id {
    Id::new(("mesh-warp", effect.as_str()))
}

/// The meshes `effect` has beside its grids.
fn kept(stage: &Stage, effect: &PrimPath) -> Bytes {
    let spec = query::attr_spec(stage, effect, MESHES);
    match spec.and_then(|a| a.value.as_ref()) {
        Some(Value::Bytes(b)) => b.clone(),
        _ => Bytes::default(),
    }
}

/// The mesh, of `cells` columns and rows, whose grid `effect` has as `value` at comp time `now`
/// (`None`: nobody changed it).
pub(crate) fn mesh(
    ctx: &Context,
    stage: &Stage,
    effect: &PrimPath,
    value: Option<&Value>,
    cells: [usize; 2],
    now: Time,
) -> Arc<Mesh> {
    let Some(Value::Bytes(grid)) = value else {
        return Arc::new(Mesh::still(cells));
    };
    let kept = kept(stage, effect);
    let last = ctx.data(|d| d.get_temp::<Known>(known(effect)));
    if let Some(last) = last
        && last.grid == *grid
        && last.cells == cells
        && last.kept == kept.digest()
    {
        return last.mesh;
    }
    let all = Mesh::all(&kept);
    let of = |grid: &[u8]| all.iter().find(|m| m.makes(grid));
    let between = || {
        let keys = &query::attr_spec(stage, effect, &param_attr(MESH))?.keyframes;
        let at = query::to_key_time(stage, effect, now);
        let sides = [keys.range(..=at).next_back()?, keys.range(at..).next()?];
        let [from, to] = sides.map(|(_, k)| match &k.value {
            Value::Bytes(grid) => of(grid),
            _ => None,
        });
        from?.on_the_way(to?, grid)
    };
    let found = (of(grid).cloned())
        .or_else(between)
        .or_else(|| Mesh::through_grid(grid, cells));
    let mesh = found.map_or_else(|| Mesh::still(cells), |m| m.with_cells(cells));
    remember(ctx, effect, grid.clone(), cells, &kept, Arc::new(mesh))
}

fn remember(
    ctx: &Context,
    effect: &PrimPath,
    grid: Bytes,
    cells: [usize; 2],
    kept: &Bytes,
    mesh: Arc<Mesh>,
) -> Arc<Mesh> {
    let new = Known {
        grid,
        cells,
        kept: kept.digest(),
        mesh: mesh.clone(),
    };
    ctx.data_mut(|d| d.insert_temp(known(effect), new));
    mesh
}

/// Gives `effect` the `mesh` at comp time `now`: while it is dragged only to look at, in one
/// step once that is `done`.
pub(crate) fn put(
    ctx: &Context,
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    effect: &PrimPath,
    now: Time,
    mesh: Mesh,
    done: bool,
) {
    let attr = param_attr(MESH);
    let grid = Bytes::from(mesh.grid());
    let mut kept = kept(cx.stage, effect);
    if done {
        // Those of the other keyframes: this one, or the value without any, is the new one.
        let here = common::key_here(cx.stage, effect, &attr, now);
        let keys = query::attr_spec(cx.stage, effect, &attr).map(|a| a.keyframes.iter());
        let others = keys
            .into_iter()
            .flatten()
            .filter(|(t, _)| Some(**t) != here);
        let grids = others.filter_map(|(_, k)| match &k.value {
            Value::Bytes(grid) => Some(&grid[..]),
            _ => None,
        });
        kept = with_mesh(&kept, grids, &mesh).into();
    }
    let cells = mesh.size.map(|n| n - 1);
    remember(ctx, effect, grid.clone(), cells, &kept, Arc::new(mesh));
    let value = Value::Bytes(grid);
    if done {
        let beside = (MESHES, Value::Bytes(kept));
        common::apply_edit_beside(cx, session, effect, &attr, now, Edit::Commit(value), beside);
    } else {
        common::apply_edit(cx, session, effect, &attr, now, Edit::Live(value));
    }
}

/// The `edge` of a mesh as lines, where `place` shows its points.
pub(crate) fn line(edge: [P; 4], place: impl Fn(P) -> Option<Pos2>) -> Vec<Pos2> {
    const STEPS: usize = 12;
    let [a, b, c, d] = edge;
    let at = |i: usize| {
        let t = i as f64 / STEPS as f64;
        let s = 1.0 - t;
        let [e, f, g, h] = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
        place([0, 1].map(|k| e * a[k] + f * b[k] + g * c[k] + h * d[k]))
    };
    (0..=STEPS).filter_map(at).collect()
}

/// The small mesh: `mesh` as it is now, and as a drag of one of its vertices has it (whether
/// the drag has ended).
pub(super) fn edit(ui: &mut Ui, mesh: &Mesh) -> Option<(Mesh, bool)> {
    let width = ui.available_width().clamp(48., 300.);
    let (rect, response) = ui.allocate_exact_size(vec2(width, width * 0.5625), Sense::drag());
    let plot = rect.shrink(4.);
    let place = |[x, y]: P| {
        pos2(
            plot.left() + plot.width() * x as f32,
            plot.top() + plot.height() * y as f32,
        )
    };
    let painter = ui.painter_at(rect);
    let stroke = egui::Stroke::new(1., color::DIVIDER);
    for edge in mesh.edges() {
        painter.line(line(edge, |p| Some(place(p))), stroke);
    }
    for v in &mesh.vertices {
        painter.circle_filled(place(v[0]), 2., color::ICON);
    }
    let cursor = response.interact_pointer_pos()?;
    let selection = response.id.with("vertex");
    if response.drag_started() {
        let start = ui
            .input(|input| input.pointer.press_origin())
            .unwrap_or(cursor);
        let far = |v: &[P; 5]| place(v[0]).distance_sq(start);
        let nearest = (mesh.vertices.iter().enumerate())
            .min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)))
            .map_or(0, |(i, _)| i);
        ui.data_mut(|data| data.insert_temp(selection, nearest));
    }
    if !(response.dragged() || response.drag_stopped()) {
        return None;
    }
    let mut mesh = mesh.clone();
    if let Some(i) = ui.data(|data| data.get_temp::<usize>(selection))
        && let Some(&[[x, y], ..]) = mesh.vertices.get(i)
    {
        let to = (cursor - plot.min) / plot.size();
        mesh.move_vertex(i, [f64::from(to.x) - x, f64::from(to.y) - y]);
    }
    Some((mesh, response.drag_stopped()))
}
