//! Project panel: the project's folders, comps, footage and solids, with AE's
//! columns (Name, Type, Size, Duration, Frame Rate) and the New Folder / New
//! Composition / Delete buttons. Double-click a comp to open it; drag an item into
//! the timeline or viewer to add it as a layer.

mod grid;

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use bae_anim::glam::DVec2;
use bae_model::{LayerKind, PrimPath, PrimType, Stage, Time, Value};
use bae_motion::query;
use bae_ui::Accessible as _;
use bae_ui::icons::{self, Icon};
use bae_ui::theme::{self, color};
use bae_ui::widgets;
use bae_ui::{Invocation, Panel, PanelContext, tr};
use egui::{Align2, Pos2, Rect, Sense, Ui, pos2, vec2};
use serde_json::json;

use crate::common;
use crate::panel_columns::{Column, Columns};
use crate::project_order::{Key, Order};
use crate::session::{Pending, SharedSession};

/// Drag payload: project items (the selected ones, in the order they were selected in) dragged
/// into a comp or onto a folder.
#[derive(Clone, Debug)]
pub(crate) struct ItemDrag(pub Vec<PrimPath>);

#[derive(Clone, Copy)]
pub(crate) enum DropPlacement {
    /// In the picture, there.
    Viewer(DVec2),
    Timeline {
        index: usize,
        start: Option<Time>,
    },
    /// On the comp in the Project panel.
    Item,
    /// By no drop (File ▸ Add Footage to Comp): above the selected layers.
    Selected,
}

impl ItemDrag {
    /// The items that can become layers of `comp` (not folders, not `comp`
    /// itself or a comp that contains it).
    pub(crate) fn layer_items(&self, stage: &Stage, comp: &PrimPath) -> Vec<PrimPath> {
        self.0
            .iter()
            .filter(|item| match item_kind(stage, item) {
                Some(ItemKind::Comp) => !query::would_nest_recursively(stage, comp, item),
                Some(ItemKind::Footage | ItemKind::Solid) => true,
                _ => false,
            })
            .cloned()
            .collect()
    }

    /// Add the items to the active comp as layers, in order (drag and drop).
    pub(crate) fn add_as_layer(
        &self,
        cx: &mut PanelContext<'_>,
        session: &SharedSession,
        placement: DropPlacement,
    ) {
        let active = session.lock().active_comp.clone();
        if let Some(active) = active {
            self.add_to(cx, session, &active, placement);
        }
    }

    /// Add the items to `comp`, which comes to the front with all of them selected (AE 26.2.1).
    fn add_to(
        &self,
        cx: &mut PanelContext<'_>,
        session: &SharedSession,
        comp: &PrimPath,
        placement: DropPlacement,
    ) {
        let items = self.layer_items(cx.stage, comp);
        if items.is_empty() {
            return;
        }
        let before = query::comp_layers(cx.stage, comp);
        cx.one_step(|cx| {
            for (k, item) in items.iter().enumerate() {
                add_item_layer(cx, session, comp, item, k, placement);
            }
        });
        let comp = comp.clone();
        let mut s = session.lock();
        s.expect(Pending::Comp(comp.clone()));
        s.expect(Pending::NewLayers { comp, before });
    }
}

/// AE's Overlay Edit, and with `room` (how long the item is) its Ripple Insert Edit: `item` is
/// the top layer of `comp` from its current time on, and for the latter what is there makes room.
/// The comp comes to the front with the new layer selected (AE 26.2.1).
pub(crate) fn edit_into(
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    comp: &PrimPath,
    item: &PrimPath,
    room: Option<Time>,
    title: &str,
) {
    let now = session.lock().time(comp);
    let prefs = crate::prefs::current(cx.resources);
    let above = prefs.bool(bae_prefs::keys::SPLIT_LAYERS_ABOVE);
    let layer = cx.one_step_named(title, |cx| {
        if let Some(duration) = room {
            let params = json!({"comp": comp, "time": now, "duration": duration, "above": above});
            cx.invoke_with("comp.insert_time", params);
        }
        let start = Some(now);
        let placement = DropPlacement::Timeline { index: 0, start };
        add_item_layer(cx, session, comp, item, 0, placement)
    });
    let mut s = session.lock();
    s.expect(Pending::Comp(comp.clone()));
    if let Some(layer) = layer {
        s.expect(Pending::Layer(layer));
    }
}

/// Add one project item to `comp` as a layer: the `k`th of those that are added, the first of
/// which is on top.
fn add_item_layer(
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    comp: &PrimPath,
    item: &PrimPath,
    k: usize,
    placement: DropPlacement,
) -> Option<PrimPath> {
    let stage = cx.stage;
    let kind = if query::comp_info(stage, item).is_some() {
        LayerKind::PreComp
    } else {
        match stage
            .prim(item)
            .and_then(|v| query::static_value(&v, "kind"))
        {
            Some(Value::Enum(k)) if k == "solid" => LayerKind::Solid,
            _ if stage.prim(item).is_some_and(|v| {
                v.value("has_audio").and_then(Value::as_bool) == Some(true)
                    && v.value("has_video").and_then(Value::as_bool) == Some(false)
            }) =>
            {
                LayerKind::Audio
            }
            _ => LayerKind::Footage,
        }
    };
    let mut extra = json!({"source": item, "name": query::display_name_of(stage, item)});
    // Dropped, it is on top of all, whatever is selected (AE 26.2.1).
    let index = match placement {
        DropPlacement::Viewer(p) => {
            extra["position"] = json!([p.x, p.y]);
            k
        }
        DropPlacement::Item => k,
        DropPlacement::Timeline { index, start } => {
            if let Some(start) = start {
                extra["start"] = json!(start);
            }
            index + k
        }
        DropPlacement::Selected => common::above_selected(stage, session, comp) + k,
    };
    common::new_layer_in(cx, session, comp.clone(), index, kind, extra)
}

/// The size (pixels) of a project item that has one: a comp, footage, a solid.
pub(crate) fn item_size(stage: &Stage, item: &PrimPath) -> Option<(f64, f64)> {
    if let Some(info) = query::comp_info(stage, item) {
        return Some((f64::from(info.width), f64::from(info.height)));
    }
    let v = stage.prim(item)?;
    let num = |a: &str| v.value(a).and_then(Value::as_f64);
    Some((num("width")?, num("height")?))
}

/// Replace with Precomp wraps a source using its first layer, then
/// redirects every other use. Check the entire selection before offering it.
fn can_replace_sources(stage: &Stage, items: &[PrimPath]) -> bool {
    if items.is_empty()
        || !items.iter().all(|item| {
            matches!(
                item_kind(stage, item),
                Some(ItemKind::Footage | ItemKind::Solid)
            )
        })
    {
        return false;
    }
    let sources: HashSet<_> = items.iter().collect();
    let mut found = HashSet::new();
    for comp in query::comps(stage) {
        for layer in query::comp_layers(stage, &comp) {
            let Some(view) = stage.prim(&layer) else {
                continue;
            };
            let Some(source) = view.value("source").and_then(Value::as_prim_ref) else {
                continue;
            };
            if !sources.contains(source) {
                continue;
            }
            if query::is_locked(stage, &layer)
                || (found.insert(source.clone())
                    && !bae_motion::precompose::can_leave_attributes(stage, &layer))
            {
                return false;
            }
        }
    }
    found.len() == sources.len()
}

#[derive(Default)]
pub struct ProjectPanel {
    grid: grid::Grid,
    collapsed: Arc<BTreeSet<PrimPath>>,
    /// Project revision, selected sources and availability while the menu stays open.
    precomp: Option<(u64, Vec<PrimPath>, bool)>,
    search: String,
    columns: Columns,
    /// User-defined order of movable (non-fixed) columns by English title.
    order: Vec<String>,
    /// By which column the list is sorted.
    sort: Order,
    /// Of the columns the user made wider or narrower.
    widths: std::collections::BTreeMap<String, f32>,
    /// While the edge of a column is dragged: how wide it was, and where it was taken.
    edge: Option<(f32, f32)>,
    /// While a movable column header is dragged to reorder: `(title, grab_dx)`.
    drag_column: Option<(&'static str, f32)>,
    thumbnail_grid: bool,
    /// Edit ▸ Find: focus the search field next frame.
    focus_search: bool,
    /// Keeps the search filter suggestion popup alive for one pointer click
    /// when the search field loses focus to a suggestion row.
    suggestions_open: bool,
    rename: Option<(PrimPath, String)>,
    /// While a box is drawn over the list.
    marquee: Option<Marquee>,
    picks: crate::pick::Picks<PrimPath>,
    /// The pictures at the top, of the items that were selected.
    pictures: crate::thumbnails::Pictures,
    /// The very small ones before the names.
    pub(crate) row_pictures: crate::thumbnails::RowPictures,
    /// Layer ▸ Reveal … in Project: the row to scroll to.
    scroll_to: Option<PrimPath>,
    /// Where the New Composition button was drawn (tests drop items on it).
    #[cfg(test)]
    pub(crate) new_comp_button: Option<Rect>,
    /// Where the comps were drawn (tests drop items on them).
    #[cfg(test)]
    pub(crate) comp_rows: Vec<(Rect, PrimPath)>,
    /// The same of footage and solids.
    #[cfg(test)]
    pub(crate) footage_rows: Vec<(Rect, PrimPath)>,
    /// The last rows and what they were built from: the panel draws every
    /// frame, and walking every item (a heavy project has hundreds) took a
    /// tenth of the UI thread while scrubbing.
    rows_cache: std::cell::RefCell<Option<RowsCache>>,
    /// Footage whose file is missing or cannot be read (AE's colour-bars
    /// icon and italic name).
    unavailable: crate::footage_status::Items,
    /// The files of the footage, as they were found last.
    files: std::sync::Arc<crate::footage_status::Snapshot>,
}

/// A box that is drawn over the list to select what it touches.
struct Marquee {
    /// Where it began, from the top left of the first row: the list may scroll under it.
    from: egui::Vec2,
    /// What was selected.
    before: Vec<PrimPath>,
    /// With Shift what it touches comes to that, with Cmd/Ctrl it goes in or out.
    adds: bool,
    turns: bool,
}

/// Its colors (measured over the list and over a selected name).
const MARQUEE: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0xb0, 0xb0, 0xb0, 51);
const MARQUEE_EDGE: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(0xce, 0xce, 0xce, 116);

/// A click where no item is: nothing is selected any more, but with Shift or Cmd/Ctrl nothing
/// changes (AE 26). A double-click opens Import File.
fn click_on_nothing(
    ui: &Ui,
    cx: &mut PanelContext<'_>,
    session: &SharedSession,
    resp: &egui::Response,
) {
    if resp.clicked() && !ui.input(|i| i.modifiers.shift || i.modifiers.command) {
        session.lock().selected_items.clear();
    }
    if bae_ui::clicks::double_clicked(resp) {
        cx.invoke(crate::actions::ids::IMPORT_FILE);
    }
}

/// Where the rows of the list are.
struct List {
    /// The top left of the first, wherever that is scrolled to.
    top: Pos2,
    /// The right end of the names, and the room of the pictures before them ([`indent`]).
    names: f32,
    room: f32,
    tiles: Option<grid::Tiles>,
}

impl List {
    /// From where on in a row the item itself is, its picture and its name.
    fn item(&self, depth: usize) -> f32 {
        2.0 + indent(depth, self.names, self.room) + 14.0
    }
}

struct RowsCache {
    revision: u64,
    /// Of [`ProjectPanel::files`], where they say the order.
    files: u64,
    sort: Order,
    search: String,
    collapsed: Arc<BTreeSet<PrimPath>>,
    scope: Option<grid::Scope>,
    rows: Arc<[Row]>,
}

#[derive(Clone)]
struct Row {
    path: PrimPath,
    depth: usize,
    kind: ItemKind,
}

/// File ▸ Dependencies ▸ Find Missing Footage: the Project panel search that
/// lists the footage whose file is not found (AE).
pub(crate) const MISSING_FOOTAGE: &str = "Missing Footage";
/// Find Missing Effects / Fonts: the searches that list the comps using an
/// effect BAE does not have, or a font that is not installed.
pub(crate) const MISSING_EFFECTS: &str = "Missing Effects";
pub(crate) const MISSING_FONTS: &str = "Missing Fonts";
/// AE reserved search keywords for usage state in the Project panel.
pub(crate) const UNUSED: &str = "Unused";
pub(crate) const USED: &str = "Used";

/// Reserved quick-filter terms suggested beneath the Project panel search field
/// (AE: typing `missing`, `unused`, `used`, etc.).
const SEARCH_FILTERS: &[&str] = &[
    MISSING_FOOTAGE,
    MISSING_FONTS,
    MISSING_EFFECTS,
    UNUSED,
    USED,
];

/// Quick-filter terms suggested beneath the Project panel search field.
/// When `include_all` is true (e.g. clicking the search bar's filter icon), all
/// presets are listed; otherwise non-empty input matches by English or
/// localized substring unless it already equals a preset exactly.
fn matching_search_filters(query_text: &str, include_all: bool) -> Vec<&'static str> {
    let needle = query_text.trim().to_lowercase();
    if include_all {
        return SEARCH_FILTERS.to_vec();
    }
    if needle.is_empty() || SEARCH_FILTERS.iter().any(|term| is_search(&needle, term)) {
        return Vec::new();
    }
    SEARCH_FILTERS
        .iter()
        .copied()
        .filter(|term| {
            term.to_lowercase().contains(&needle) || tr(term).to_lowercase().contains(&needle)
        })
        .collect()
}

/// Whether `item` has a proxy: `Some(true)` while it is used.
fn proxy_state(stage: &Stage, item: &PrimPath) -> Option<bool> {
    bae_model::asset::proxy_of(stage, item)?;
    Some(bae_model::asset::proxy_in_use(stage, item).is_some())
}

/// The search `needle` is (in English or as shown).
fn is_search(needle: &str, term: &str) -> bool {
    needle == tr(term).to_lowercase() || needle == term.to_lowercase()
}

/// The comp of a prim inside one (an effect, a layer).
fn comp_of(stage: &Stage, p: &PrimPath) -> Option<PrimPath> {
    p.ancestors()
        .find(|a| stage.prim(a).is_some_and(|v| v.is_a(&PrimType::COMP)))
}

/// Comps with an effect whose definition the app does not have.
fn comps_missing_effects(
    stage: &Stage,
    effects: Option<&crate::effects::EffectRegistries>,
) -> HashSet<PrimPath> {
    let Some(effects) = effects else {
        return HashSet::new();
    };
    stage
        .traverse()
        .into_iter()
        .filter(|p| {
            stage.prim(p).is_some_and(|v| {
                v.is_a(&PrimType::EFFECT)
                    && v.value("match_name")
                        .and_then(|m| m.as_str())
                        .is_some_and(|m| {
                            effects.def(m).is_none() && bae_model::effect::left_out(m).is_none()
                        })
            })
        })
        .filter_map(|p| comp_of(stage, &p))
        .collect()
}

/// Comps with a text layer using a font that is neither installed nor came with
/// a project (once the fonts are indexed; before that nothing counts as
/// missing).
fn comps_missing_fonts(stage: &Stage) -> HashSet<PrimPath> {
    let Some(catalog) = crate::ae_panels::character::whole_catalog() else {
        return HashSet::new();
    };
    let missing = |doc: &bae_model::TextDocument| {
        std::iter::once(&doc.style)
            .chain(doc.runs.iter().map(|r| &r.style))
            .any(|s| {
                catalog.lookup(&s.font).is_none() && !crate::fonts_used::nobody_lacks(&s.font)
            })
    };
    let mut out = HashSet::new();
    for comp in query::comps(stage) {
        for layer in query::comp_layers(stage, &comp) {
            let Some(spec) = query::attr_spec(stage, &layer, "text:source") else {
                continue;
            };
            let docs = spec
                .value
                .iter()
                .chain(spec.keyframes.values().map(|k| &k.value));
            if docs
                .filter_map(|v| match v {
                    bae_model::Value::TextDocument(d) => Some(d.as_ref()),
                    _ => None,
                })
                .any(missing)
            {
                out.insert(comp.clone());
            }
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemKind {
    Folder,
    Comp,
    Footage,
    Solid,
}

impl ItemKind {
    pub(crate) fn context_kind(self) -> u8 {
        use crate::context_menu as m;
        match self {
            Self::Comp => m::COMP,
            Self::Folder => m::FOLDER,
            Self::Solid => m::SOLID,
            Self::Footage => m::FOOTAGE,
        }
    }
}

pub(crate) fn item_kind(stage: &Stage, path: &PrimPath) -> Option<ItemKind> {
    let v = stage.prim(path)?;
    let t = v.prim_type()?;
    if *t == PrimType::FOLDER {
        Some(ItemKind::Folder)
    } else if *t == PrimType::COMP {
        Some(ItemKind::Comp)
    } else if *t == PrimType::ASSET {
        let kind = query::static_value(&v, "kind");
        Some(if matches!(&kind, Some(Value::Enum(k)) if k == "solid") {
            ItemKind::Solid
        } else {
            ItemKind::Footage
        })
    } else {
        None
    }
}

/// The small picture of the footage `item` around `center`, with what it is in its corner; where
/// it is. `None`: it is not there, or there will be none.
fn picture_in_row(
    pictures: &mut crate::thumbnails::RowPictures,
    p: &egui::Painter,
    center: egui::Pos2,
    stage: &Stage,
    item: &PrimPath,
    files: &crate::footage_status::Snapshot,
) -> Option<Rect> {
    use crate::item_icon::Media;
    let item = stage.prim(item)?;
    let media = Media::of(&item);
    if !matches!(media, Media::Video | Media::Picture | Media::Sequence) {
        return None;
    }
    let (texture, uv, size) = pictures.picture(&item, files)?;
    let place = Rect::from_center_size(center, size);
    p.image(texture, place, uv, egui::Color32::WHITE);
    let corner = Rect::from_min_size(place.left_bottom() - vec2(0.0, 8.0), vec2(8.0, 8.0));
    p.rect_filled(corner, 0.0, egui::Color32::from_black_alpha(190));
    media.paint(p, corner.shrink(0.5));
    Some(place)
}

/// The icon of what an item is.
fn paint_kind(p: &egui::Painter, rect: Rect, stage: &Stage, item: &PrimPath, kind: ItemKind) {
    match kind {
        ItemKind::Folder => icons::paint(p, rect, Icon::Folder, color::ICON),
        ItemKind::Comp => icons::paint(p, rect, Icon::Composition, color::ICON),
        ItemKind::Footage | ItemKind::Solid => {
            if let Some(item) = stage.prim(item) {
                crate::item_icon::Media::of(&item).paint(p, rect);
            }
        }
    }
}

/// An item's name in its row, clipped with an ellipsis; italic for footage
/// that cannot be shown (AE). Whether all of it is there.
fn name_text(
    p: &egui::Painter,
    pos: egui::Pos2,
    name: &str,
    color: egui::Color32,
    max_w: f32,
    italic: bool,
) -> bool {
    let format = egui::TextFormat {
        italics: italic,
        ..egui::TextFormat::simple(theme::body(), color)
    };
    let mut job = egui::text::LayoutJob::single_section(name.to_owned(), format);
    job.wrap.max_width = max_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = p.layout_job(job);
    let whole = !galley.elided;
    p.galley(pos - vec2(0.0, galley.size().y / 2.0), galley, color);
    whole
}

/// How far in a row is that is `depth` folders deep, where names end at `right` and there are
/// `icon` points for its icon. 19 points for each folder (AE 26.2.1), but no farther than leaves
/// room for the arrow, the icon and some letters: AE goes on, and has nothing in a row then.
fn indent(depth: usize, right: f32, icon: f32) -> f32 {
    const ARROW: f32 = 16.0;
    const LETTERS: f32 = 44.0;
    let most = (right - ARROW - icon - LETTERS).max(0.0);
    (depth as f32 * 19.0).min(most)
}

/// The folders `item` is in, from the outermost one on, and its name.
fn place_of(stage: &Stage, item: &PrimPath) -> String {
    let mut names = vec![query::display_name_of(stage, item)];
    let mut at = item.parent();
    while let Some(folder) = at.filter(|p| !p.is_root() && !is_container(p)) {
        names.push(query::display_name_of(stage, &folder));
        at = folder.parent();
    }
    names.reverse();
    names.join(" ▸ ")
}

/// For the icon before a name, and the space after it.
const ICON_ROOM: f32 = 21.0;
/// AE 26: 18 pt rows, each above a 1 pt line.
const ROW_H: f32 = 19.0;

/// The top-level folders the model keeps comps and footage in.
pub(crate) fn is_container(path: &PrimPath) -> bool {
    path.parent().is_some_and(|p| p.is_root()) && matches!(path.name(), "comps" | "assets")
}

impl ProjectPanel {
    /// Columns in display order: fixed columns first (`Name`), followed by
    /// movable columns in `self.order` and any remaining default columns.
    fn ordered_columns(&self) -> Vec<&'static Column> {
        let mut out: Vec<&'static Column> = COLUMNS.iter().filter(|c| c.fixed).collect();
        for name in &self.order {
            if let Some(col) = COLUMNS.iter().find(|c| !c.fixed && c.title == name)
                && !out.iter().any(|existing| existing.title == col.title)
            {
                out.push(col);
            }
        }
        for col in COLUMNS.iter().filter(|c| !c.fixed) {
            if !out.iter().any(|existing| existing.title == col.title) {
                out.push(col);
            }
        }
        out
    }

    /// Move `dragged` before the `insert_before`-th visible movable column
    /// (or after all visible movable columns when `insert_before == visible.len()`).
    fn move_column(
        &mut self,
        dragged: &'static str,
        visible: &[&'static str],
        insert_before: usize,
    ) {
        let mut movable: Vec<String> = self
            .ordered_columns()
            .into_iter()
            .filter(|c| !c.fixed)
            .map(|c| c.title.to_owned())
            .collect();
        let Some(from) = movable.iter().position(|t| t == dragged) else {
            return;
        };
        let target_title = visible.get(insert_before).copied();
        // Dropping immediately before or after the dragged column itself is a no-op.
        if let Some(vis_from) = visible.iter().position(|&t| t == dragged)
            && (insert_before == vis_from || insert_before == vis_from + 1)
        {
            return;
        }
        let item = movable.remove(from);
        let dest = match target_title {
            Some(title) => movable
                .iter()
                .position(|t| t == title)
                .unwrap_or(movable.len()),
            None => movable.len(),
        };
        movable.insert(dest, item);
        self.order = movable;
    }

    /// The items right in the folder `parent`, in the order of the list. (The model's own
    /// containers, /comps and /assets, are no folders in AE: what is in them is at the top.)
    fn sorted(&self, stage: &Stage, parent: &PrimPath) -> Vec<(PrimPath, ItemKind)> {
        let inside = |parent: &PrimPath| stage.children(parent).into_iter();
        let items: Vec<PrimPath> = match parent.is_root() {
            true => inside(parent)
                .flat_map(|c| match is_container(&c) {
                    true => stage.children(&c),
                    false => vec![c],
                })
                .collect(),
            false => inside(parent).collect(),
        };
        let mut items: Vec<(PrimPath, ItemKind)> = (items.into_iter())
            .filter_map(|c| item_kind(stage, &c).map(|kind| (c, kind)))
            .collect();
        (self.sort).sort(&mut items, |(path, kind)| {
            sort_key(stage, &self.files, path, *kind, &self.sort.by)
        });
        items
    }

    /// The rows shown, filtered by the latest background scan for Missing Footage.
    fn rows(
        &self,
        stage: &Stage,
        effects: Option<&crate::effects::EffectRegistries>,
    ) -> Arc<[Row]> {
        let needle = self.search.trim().to_lowercase();
        let missing_footage = is_search(&needle, MISSING_FOOTAGE);
        let unused_only = is_search(&needle, UNUSED);
        let used_only = is_search(&needle, USED);
        let by_use = unused_only || used_only;
        // The Find Missing searches look at files and effects: never cached.
        let cacheable = !missing_footage
            && !is_search(&needle, MISSING_EFFECTS)
            && !is_search(&needle, MISSING_FONTS);
        let files = match self.sort.by == "Size" {
            true => self.files.generation,
            false => 0,
        };
        // Nothing in a comp shows here.
        let mut comp: Option<PrimPath> = None;
        let mut in_a_comp = |path: &PrimPath| {
            if !comp.as_ref().is_some_and(|c| c.is_ancestor_of(path)) {
                let is = |p: &PrimPath| stage.prim(p).is_some_and(|v| v.is_a(&PrimType::COMP));
                comp = path.ancestors().find(is);
            }
            comp.is_some()
        };
        let shows = |change: &bae_model::Change| {
            let from = match change {
                bae_model::Change::PrimMoved { from, .. } => Some(from),
                _ => None,
            };
            // (Used and Unused look at every layer: only again when one shows something else.)
            by_use && bae_motion::cleanup::changes_use(change)
                || !in_a_comp(change.path())
                || from.is_some_and(|p| !in_a_comp(p))
        };
        if cacheable
            && let Some(c) = self.rows_cache.borrow_mut().as_mut()
            && c.scope == self.grid.scope()
            && c.search == self.search
            && Arc::ptr_eq(&c.collapsed, &self.collapsed)
            && c.sort == self.sort
            && c.files == files
            && stage.holds_since(c.revision, shows)
        {
            c.revision = stage.revision();
            return c.rows.clone();
        }
        let mut out = Vec::new();
        // Find Missing Effects / Fonts: the comps that use them.
        let missing_comps = if is_search(&needle, MISSING_EFFECTS) {
            Some(comps_missing_effects(stage, effects))
        } else if is_search(&needle, MISSING_FONTS) {
            Some(comps_missing_fonts(stage))
        } else {
            None
        };
        let used = by_use.then(|| bae_motion::cleanup::used_items(stage));
        let structured_filter = missing_footage || missing_comps.is_some() || used.is_some();
        let matches = |c: &PrimPath, name: &str| {
            if let Some(comps) = &missing_comps {
                comps.contains(c)
            } else if missing_footage {
                item_kind(stage, c) == Some(ItemKind::Footage)
                    && matches!(
                        self.unavailable.get(c),
                        Some(crate::footage_status::Unavailable::Missing)
                    )
                    && stage
                        .prim(c)
                        .and_then(|v| bae_model::AssetFile::from_prim(&v))
                        .is_some()
            } else if let Some(used) = &used {
                used.contains(c) == used_only
            } else {
                needle.is_empty() || name.contains(&needle)
            }
        };
        let needle = if structured_filter {
            "\u{0}".to_owned()
        } else {
            needle.clone()
        };
        fn walk(
            p: &ProjectPanel,
            stage: &Stage,
            parent: &PrimPath,
            depth: usize,
            needle: &str,
            matches: &dyn Fn(&PrimPath, &str) -> bool,
            out: &mut Vec<Row>,
        ) {
            for (c, kind) in p.sorted(stage, parent) {
                let name = query::display_name_of(stage, &c).to_lowercase();
                let start = out.len();
                if kind == ItemKind::Folder {
                    out.push(Row {
                        path: c.clone(),
                        depth,
                        kind,
                    });
                    if !p.collapsed.contains(&c) || !needle.is_empty() {
                        walk(p, stage, &c, depth + 1, needle, matches, out);
                    }
                    // Hide folders without matches while searching.
                    if !needle.is_empty() && out.len() == start + 1 && !name.contains(needle) {
                        out.pop();
                    }
                } else if matches(&c, &name) {
                    out.push(Row {
                        path: c,
                        depth,
                        kind,
                    });
                }
            }
        }
        if self.grid.enabled {
            if self.grid.flat || !needle.is_empty() {
                for path in bae_motion::items::items(stage) {
                    let Some(kind) = item_kind(stage, &path) else {
                        continue;
                    };
                    if self.grid.flat && kind == ItemKind::Folder {
                        continue;
                    }
                    if needle.is_empty()
                        || matches(&path, &query::display_name_of(stage, &path).to_lowercase())
                    {
                        out.push(Row {
                            path,
                            kind,
                            depth: 0,
                        });
                    }
                }
                self.sort.sort(&mut out, |r| {
                    sort_key(stage, &self.files, &r.path, r.kind, &self.sort.by)
                });
            } else {
                let folder = self.grid.folder.clone().unwrap_or_else(PrimPath::root);
                out.extend(
                    self.sorted(stage, &folder)
                        .into_iter()
                        .map(|(path, kind)| Row {
                            path,
                            kind,
                            depth: 0,
                        }),
                );
            }
        } else {
            walk(
                self,
                stage,
                &PrimPath::root(),
                0,
                &needle,
                &matches,
                &mut out,
            );
        }
        let out: Arc<[Row]> = out.into();
        if cacheable {
            *self.rows_cache.borrow_mut() = Some(RowsCache {
                revision: stage.revision(),
                files,
                sort: self.sort.clone(),
                search: self.search.clone(),
                collapsed: self.collapsed.clone(),
                scope: self.grid.scope(),
                rows: out.clone(),
            });
        }
        out
    }

    /// A press on nothing becomes a drag: a box begins there.
    fn begin_marquee(&mut self, ui: &Ui, session: &SharedSession, list: &List) {
        if let Some(from) = ui.input(|i| i.pointer.press_origin()) {
            let mods = ui.input(|i| i.modifiers);
            self.marquee = Some(Marquee {
                from: from - list.top,
                before: session.lock().selected_items.clone(),
                adds: mods.shift,
                turns: mods.command,
            });
        }
    }

    /// The box of a drag, as AE 26.2.1 has it: the items whose picture or name it touches are
    /// selected, from the first frame on, in the order of the list. (Above and below it the list
    /// scrolls, which AE's does not.)
    fn draw_marquee(&mut self, ui: &Ui, session: &SharedSession, rows: &[Row], list: &List) {
        let Some(marquee) = &self.marquee else {
            return;
        };
        let Some(at) = ui.ctx().pointer_latest_pos() else {
            return;
        };
        let area = Rect::from_two_pos(list.top + marquee.from, at);
        let (cols, height) = list.tiles.map_or((1, ROW_H), |t| (t.columns, t.pitch.y));
        let row = |y: f32| ((y - list.top.y) / height).max(0.) as usize;
        let start = row(area.top()) * cols;
        let end = ((row(area.bottom()) + 1) * cols).min(rows.len());
        let touched = rows
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(|(i, row)| {
                if let Some(tiles) = list.tiles {
                    return tiles.rect(start + i).intersects(area);
                }
                area.bottom() >= list.top.y
                    && area.right() >= list.top.x + list.item(row.depth)
                    && area.left() <= list.top.x + list.names
            })
            .map(|(_, r)| &r.path);
        let before: HashSet<&PrimPath> = marquee.before.iter().collect();
        let selected: Vec<PrimPath> = if marquee.turns {
            let touched: HashSet<&PrimPath> = touched.clone().collect();
            let stay = marquee.before.iter().filter(|item| !touched.contains(item));
            stay.cloned().collect()
        } else if marquee.adds {
            marquee.before.clone()
        } else {
            Vec::new()
        };
        let kept = marquee.turns || marquee.adds;
        let new = touched.filter(|item| !kept || !before.contains(item));
        let selected: Vec<PrimPath> = selected.into_iter().chain(new.cloned()).collect();
        let mut s = session.lock();
        if s.selected_items != selected {
            s.selected_items = selected;
            ui.ctx().request_repaint();
        }
        drop(s);
        if !ui.input(|i| i.pointer.primary_down()) {
            self.marquee = None;
            ui.ctx().request_repaint();
            return;
        }
        let p = ui.painter();
        p.rect(
            area,
            2.0,
            MARQUEE,
            egui::Stroke::new(2.0, MARQUEE_EDGE),
            egui::StrokeKind::Middle,
        );
        // Above or below the list: the farther, the faster.
        let seen = ui.clip_rect();
        let beyond = (at.y - seen.bottom()).max(0.0) - (seen.top() - at.y).max(0.0);
        if beyond != 0.0 {
            let speed = beyond.signum() * (10.0 * ROW_H + 8.0 * beyond.abs()).min(120.0 * ROW_H);
            let by = vec2(0.0, -speed * ui.input(|i| i.stable_dt).min(0.1));
            ui.scroll_with_delta_animation(by, egui::style::ScrollAnimation::none());
            ui.ctx().request_repaint();
        }
    }

    fn can_replace(&mut self, stage: &Stage, items: &[PrimPath]) -> bool {
        if let Some((revision, selected, enabled)) = &self.precomp
            && *revision == stage.revision()
            && selected == items
        {
            return *enabled;
        }
        let enabled = can_replace_sources(stage, items);
        self.precomp = Some((stage.revision(), items.to_vec(), enabled));
        enabled
    }

    fn info_area(&mut self, ui: &mut Ui, cx: &PanelContext<'_>, selected: Option<&PrimPath>) {
        // AE 26: a 114 × 64 pt thumbnail and lines beside it, 108 pt above the search field.
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 108.0), Sense::hover());
        let p = ui.painter();
        let Some(path) = selected else {
            return;
        };
        let stage = cx.stage;
        let (Some(kind), Some(item)) = (item_kind(stage, path), stage.prim(path)) else {
            return;
        };
        let comp = query::comp_info(stage, path);
        let pictures = !crate::prefs::current(cx.resources)
            .bool("appearance.disable_thumbnails_in_project_panel");
        let unavailable = self.unavailable.contains_key(path);
        // AE: a missing item's thumbnail is its colour bars.
        let view = (self.pictures).of(ui.ctx(), cx, path, pictures && !unavailable);
        let (picture, facts) = view.map_or((None, None), |(p, f)| (p, Some(f)));
        let mut x = rect.left() + 8.0;
        if pictures {
            let thumb = Rect::from_min_size(rect.min + vec2(7.0, 2.0), vec2(114.0, 64.0));
            x = thumb.right() + 5.0;
            p.rect_filled(thumb, 1.0, color::FIELD);
            let back = |inside: Rect| {
                if self.thumbnail_grid {
                    crate::viewer::checkerboard(p, inside, cx.resources);
                } else if let Some(comp) = &comp {
                    let of = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let [r, g, b, _] = comp.bg_color;
                    p.rect_filled(inside, 0.0, egui::Color32::from_rgb(of(r), of(g), of(b)));
                }
            };
            let media = crate::item_icon::Media::of(&item);
            match (picture, media) {
                _ if unavailable => crate::footage_status::paint_icon(p, thumb.shrink(1.0)),
                (Some(crate::thumbnails::Shown::Image(image)), _) => {
                    let pixels = item.value("pixel_aspect").and_then(Value::as_f64);
                    let size = image.size_vec2() * vec2(pixels.unwrap_or(1.0) as f32, 1.0);
                    let fit = (thumb.width() / size.x).min(thumb.height() / size.y);
                    let inside = Rect::from_center_size(thumb.center(), size * fit);
                    back(inside);
                    let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    p.image(image.id(), inside, all, egui::Color32::WHITE);
                }
                (Some(crate::thumbnails::Shown::Sound(peaks)), _) => sound(p, thumb, peaks),
                (None, crate::item_icon::Media::Solid(fill)) if kind == ItemKind::Solid => {
                    let (w, h) = item_size(stage, path).unwrap_or((1.0, 1.0));
                    let size = vec2(w.max(1.0) as f32, h.max(1.0) as f32);
                    let fit = (thumb.width() / size.x).min(thumb.height() / size.y);
                    let inside = Rect::from_center_size(thumb.center(), size * fit);
                    p.rect_filled(inside, 0.0, fill);
                }
                // Not made yet, or there is none.
                (None, _) => {
                    let icon = Rect::from_center_size(thumb.center(), vec2(24.0, 24.0));
                    paint_kind(p, icon, stage, path, kind);
                }
            }
        }
        let name = query::display_name_of(stage, path);
        let uses = match facts.map_or(0, |f| f.uses) {
            0 => String::new(),
            1 => tr(", used 1 time").to_owned(),
            n => tr(", used @0 times").replace("@0", &n.to_string()),
        };
        let status = crate::footage_status::FootageStatus::shared(ui.ctx()).latest();
        let silent = status.unread_sound(path);
        let lines = info_lines(&item, comp.as_ref(), facts, silent);
        let mut y = rect.top() + 7.5;
        let first = std::iter::once((format!("{name}{uses}"), color::TEXT_STRONG));
        for (text, ink) in first.chain(lines.into_iter().map(|l| (l, color::TEXT))) {
            let width = rect.right() - x - 4.0;
            widgets::clipped_text(p, pos2(x, y), &text, theme::body(), ink, width);
            y += 13.0;
        }
    }
}

/// What a sound looks like, its parts side by side.
fn sound(p: &egui::Painter, rect: Rect, peaks: &[[f32; 2]]) {
    let mut mesh = egui::Mesh::default();
    let (middle, half) = (rect.center().y, rect.height() * 0.46);
    let width = rect.width() / peaks.len().max(1) as f32;
    for (i, [low, high]) in peaks.iter().enumerate() {
        let at = |v: f32| middle - v.clamp(-1.0, 1.0) * half;
        let left = rect.left() + i as f32 * width;
        let bar = Rect::from_min_max(
            pos2(left, at(*high) - 0.25),
            pos2(left + width, at(*low) + 0.25),
        );
        mesh.add_colored_rect(bar, crate::item_icon::SOUND_COLOR);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// The lines below an item's name, as AE 26 has them: size and pixel aspect, length and frame
/// rate, colours and alpha, codec, sound.
fn info_lines(
    item: &bae_model::PrimView<'_>,
    comp: Option<&query::CompInfo>,
    facts: Option<&crate::thumbnails::Facts>,
    silent: Option<&bae_media::UnreadSound>,
) -> Vec<String> {
    use bae_media::AlphaMode;
    let mut lines = Vec::new();
    let number = |attr: &str| item.value(attr).and_then(Value::as_f64);
    if let Some(info) = comp {
        let (w, h, aspect) = (info.width, info.height, info.pixel_aspect);
        lines.push(format!("{w} x {h} ({aspect:.2})"));
        let (length, fps) = (
            common::duration_code(info, info.duration),
            info.frame_rate.as_f64(),
        );
        lines.push(format!("Δ {length}, {fps:.2} fps"));
        return lines;
    }
    let size = number("width").zip(number("height"));
    if let Some((w, h)) = size.filter(|(w, h)| *w > 0.0 && *h > 0.0) {
        let aspect = number("pixel_aspect").unwrap_or(1.0);
        lines.push(format!("{w} x {h} ({aspect:.2})"));
    }
    let still = bae_model::asset::is_still(item);
    let length = bae_model::asset::item_duration(item).filter(|d| !still && *d > Time::ZERO);
    if let Some(length) = length {
        let rate = match item.value("frame_rate") {
            Some(Value::FrameRate(rate)) => Some(*rate),
            _ => None,
        };
        let shown = rate.unwrap_or(bae_model::FrameRate::FPS_30);
        let code = widgets::timecode(shown.time_to_frame(length), shown.as_f64());
        lines.push(match rate {
            Some(rate) => format!("Δ {code}, {:.2} fps", rate.as_f64()),
            None => format!("Δ {code}"),
        });
    }
    let Some(facts) = facts else {
        return lines;
    };
    if let Some((bits, float, alpha)) = facts.colors {
        // (What it is interpreted as; the file only says whether there is an alpha channel.)
        let mode = item.value("alpha_mode").and_then(Value::as_str);
        let there = !matches!(alpha, AlphaMode::Opaque | AlphaMode::Ignore);
        let alpha = match mode {
            _ if !there => "",
            Some("ignore") => "",
            Some("premultiplied") => " (Premultiplied)",
            _ => " (Straight)",
        };
        let colors = match (float, bits > 8, alpha.is_empty()) {
            (true, _, true) => "Floating Point",
            (true, _, false) => "Floating Point+",
            (_, true, true) => "Trillions of Colors",
            (_, true, false) => "Trillions of Colors+",
            (_, _, true) => "Millions of Colors",
            (_, _, false) => "Millions of Colors+",
        };
        lines.push(format!("{}{}", tr(colors), tr(alpha)));
    }
    if let Some(codec) = &facts.codec {
        lines.push(codec_name(codec));
    }
    if let Some(sound) = silent {
        lines.push(crate::footage_status::describe_sound(sound));
    } else if let Some((rate, bits, channels)) = facts.sound {
        let channels = match channels {
            1 => tr("Mono").to_owned(),
            2 => tr("Stereo").to_owned(),
            n => tr("@0 channels").replace("@0", &n.to_string()),
        };
        let bits = bits.map(|b| tr("@0 bit").replace("@0", &b.to_string()));
        let rate = format!("{:.3} kHz", f64::from(rate) / 1000.0);
        let all = std::iter::once(rate).chain(bits).chain([channels]);
        lines.push(all.collect::<Vec<_>>().join(" / "));
    }
    lines
}

/// The name people know a codec by.
fn codec_name(codec: &str) -> String {
    let (codec, more) = codec.split_once('/').unwrap_or((codec, ""));
    let name = match codec {
        "h264" => "H.264",
        "hevc" => "H.265 (HEVC)",
        "prores422proxy" => "Apple ProRes 422 Proxy",
        "prores422lt" => "Apple ProRes 422 LT",
        "prores422" => "Apple ProRes 422",
        "prores422hq" => "Apple ProRes 422 HQ",
        "prores4444" => "Apple ProRes 4444",
        "prores4444xq" => "Apple ProRes 4444 XQ",
        "animation" => "Animation",
        "photoshop" => "Photoshop",
        "exr" => "OpenEXR",
        "webp" => "WebP",
        "tga" => "Targa",
        short if short.len() <= 5 => return with_more(&short.to_uppercase(), more),
        other => other,
    };
    with_more(name, more)
}

fn with_more(name: &str, more: &str) -> String {
    match more {
        "" => name.to_owned(),
        more => format!("{name} ({})", more.to_uppercase()),
    }
}

pub(crate) const COLUMNS: &[Column] = &[
    // AE 26's default widths (a 16 pt twirl gutter comes first).
    Column::new("Name", 103.0, true, true),
    Column::new("Label", 23.0, true, false),
    Column::new("Type", 75.0, true, false),
    Column::new("Size", 48.0, true, false),
    Column::new("Frame Rate", 60.0, true, false),
    Column::new("Media Start", 90.0, false, false),
    Column::new("Media End", 90.0, false, false),
    Column::new("Media Duration", 96.0, false, false),
    Column::new("In Point", 90.0, true, false),
    Column::new("Out Point", 90.0, true, false),
    Column::new("Duration", 90.0, false, false),
    Column::new("Tape Name", 90.0, true, false),
    Column::new("Comment", 110.0, true, false),
    Column::new("File Path", 200.0, true, false),
    Column::new("Date", 100.0, false, false),
    Column::new("Video Info", 130.0, true, false),
];

/// "834 KB", "2.3 MB" (AE's Size column).
pub(crate) fn format_bytes(n: u64) -> String {
    const KB: f64 = 1024.0;
    let b = n as f64;
    if b < KB {
        format!("{n} bytes")
    } else if b < KB * KB {
        format!("{:.0} KB", b / KB)
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / (KB * KB))
    } else {
        format!("{:.1} GB", b / (KB * KB * KB))
    }
}

/// When an item begins and ends, and how fast it goes.
struct Times {
    rate: Option<bae_model::FrameRate>,
    duration: Option<Time>,
    start: Time,
}

impl Times {
    fn of(stage: &Stage, v: &bae_model::PrimView<'_>) -> Self {
        let comp = query::comp_info(stage, v.path());
        let rate = comp.as_ref().map(|c| c.frame_rate);
        let duration = comp.as_ref().map(|c| c.duration);
        let start = comp.as_ref().map(|c| c.display_start);
        Self {
            rate: rate.or_else(|| match query::static_value(v, "frame_rate") {
                Some(Value::FrameRate(rate)) => Some(rate),
                Some(n) => (n.as_f64())
                    .filter(|fps| *fps > 0.0)
                    .map(bae_model::FrameRate::from_fps),
                None => None,
            }),
            duration: duration.or_else(|| bae_model::asset::item_duration(v)),
            start: (start.or_else(|| time_of(v, "media_start"))).unwrap_or(Time::ZERO),
        }
    }

    /// What the column `title` shows of them.
    fn at(&self, v: &bae_model::PrimView<'_>, title: &str) -> Option<Time> {
        let start = self.duration.map(|_| self.start);
        let end = (self.duration.zip(self.rate))
            .map(|(d, r)| self.start + (d - r.frame_to_time(1)).max(Time::ZERO));
        match title {
            "Media Start" => start,
            "In Point" => time_of(v, "in_point").or(start),
            "Media End" => end,
            "Out Point" => time_of(v, "out_point").or(end),
            "Duration" | "Media Duration" => self.duration,
            _ => None,
        }
    }
}

fn time_of(v: &bae_model::PrimView<'_>, key: &str) -> Option<Time> {
    match query::static_value(v, key) {
        Some(Value::Time(t)) => Some(t),
        _ => None,
    }
}

fn label_of(v: &bae_model::PrimView<'_>) -> usize {
    let label = query::static_value(v, "label").and_then(|v| v.as_f64());
    label.map_or(0, |v| v as usize)
}

/// How large the file of a footage item is.
fn file_size(files: &crate::footage_status::Snapshot, item: &PrimPath) -> Option<u64> {
    let stamp = (files.files.get(item)).and_then(|file| files.stamps.get(file))?;
    Some(stamp.0)
}

/// What the list goes by when it is sorted by the column `by` ([`crate::project_order`]).
fn sort_key(
    stage: &Stage,
    files: &crate::footage_status::Snapshot,
    path: &PrimPath,
    kind: ItemKind,
    by: &str,
) -> Key {
    let name = query::display_name_of(stage, path);
    let Some(v) = stage.prim(path) else {
        return Key::default();
    };
    // (Those of the same name stay as they were made, whatever they are.)
    if by == "Name" {
        return Key {
            name,
            ..Key::default()
        };
    }
    let file = bae_model::asset::AssetFile::from_prim(&v);
    let text = || column_value(stage, files, path, kind, by);
    let (numbers, text) = match by {
        "Type" => ([0.0; 2], String::new()),
        "Label" => ([label_of(&v) as f64, 0.0], String::new()),
        "Size" => {
            let size = file_size(files, path).filter(|_| kind == ItemKind::Footage);
            ([size.unwrap_or(0) as f64, 0.0], String::new())
        }
        "Frame Rate" => {
            let rate = Times::of(stage, &v).rate;
            ([rate.map_or(0.0, |r| r.as_f64()), 0.0], String::new())
        }
        "Date" => {
            let at = file.as_ref().and_then(|f| f.mtime_ms);
            ([at.unwrap_or(0) as f64, 0.0], String::new())
        }
        "Video Info" => {
            let (width, height) = item_size(stage, path).unwrap_or_default();
            ([width, height], String::new())
        }
        "Tape Name" | "Comment" | "File Path" => ([0.0; 2], text()),
        _ => {
            let at = Times::of(stage, &v).at(&v, by);
            ([at.map_or(0.0, |t| t.as_seconds()), 0.0], String::new())
        }
    };
    let kind = match kind {
        ItemKind::Folder => (0, String::new()),
        ItemKind::Comp => (1, String::new()),
        // (AE by the name of the format.)
        ItemKind::Footage if let Some(file) = &file => {
            let format = std::path::Path::new(&file.original).extension();
            let format = format.map(|f| f.to_string_lossy().into_owned());
            (2, format.unwrap_or_default())
        }
        ItemKind::Footage | ItemKind::Solid => (3, tr(type_name(stage, path, kind)).to_owned()),
    };
    Key {
        numbers,
        text,
        kind,
        name,
    }
}

fn column_value(
    stage: &Stage,
    files: &crate::footage_status::Snapshot,
    path: &PrimPath,
    kind: ItemKind,
    title: &str,
) -> String {
    let Some(v) = stage.prim(path) else {
        return String::new();
    };
    let text = |key: &str| {
        query::static_value(&v, key)
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    match title {
        "Type" => describe(stage, path, kind).0,
        // AE's Size is the file's size (empty for comps, solids, folders).
        "Size" if kind == ItemKind::Footage => {
            file_size(files, path).map(format_bytes).unwrap_or_default()
        }
        "Size" => String::new(),
        // "30", "29.97" (AE drops trailing zeros).
        "Frame Rate" => (Times::of(stage, &v).rate)
            .map(|r| {
                format!("{:.2}", r.as_f64())
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            })
            .unwrap_or_default(),
        "File Path" => bae_model::asset::AssetFile::from_prim(&v)
            .map(|f| bae_model::asset::shown(&f.original).into_owned())
            .unwrap_or_default(),
        "Tape Name" => text("tape_name"),
        "Comment" => text("comment"),
        "Date" => bae_model::asset::AssetFile::from_prim(&v)
            .and_then(|f| f.mtime_ms)
            .and_then(|ms| {
                let duration = std::time::Duration::from_millis(ms.unsigned_abs());
                if ms < 0 {
                    std::time::UNIX_EPOCH.checked_sub(duration)
                } else {
                    std::time::UNIX_EPOCH.checked_add(duration)
                }
            })
            .map(crate::dates::moment)
            .unwrap_or_default(),
        "Video Info" => {
            let size = describe(stage, path, kind).1;
            match (size.is_empty(), Times::of(stage, &v).rate) {
                (false, Some(r)) => format!("{size} ({:.2} fps)", r.as_f64()),
                _ => size,
            }
        }
        _ => {
            let times = Times::of(stage, &v);
            (times.at(&v, title).zip(times.rate))
                .map(|(t, r)| widgets::timecode(r.time_to_frame(t), r.as_f64()))
                .unwrap_or_default()
        }
    }
}

/// The project's color depth in bits per channel (Project Settings).
pub(crate) fn project_depth(stage: &bae_model::Stage) -> String {
    bae_motion::project_settings::bit_depth(stage).to_string()
}

/// What the project's frames render at (its color depth).
pub(crate) fn render_depth(stage: &bae_model::Stage) -> bae_render::BitDepth {
    bae_render::BitDepth::of_bits(bae_motion::project_settings::bit_depth(stage))
}

impl ProjectPanel {
    /// An item is being renamed.
    #[cfg(test)]
    pub(crate) fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// The items the list shows (search applied; absolute footage paths).
    pub(crate) fn shown_items(
        &self,
        stage: &Stage,
        effects: Option<&crate::effects::EffectRegistries>,
    ) -> Vec<PrimPath> {
        self.rows(stage, effects)
            .iter()
            .map(|r| r.path.clone())
            .collect()
    }

    fn list_ui(
        &mut self,
        ui: &mut Ui,
        cx: &mut PanelContext<'_>,
        rows: &[Row],
        small: bool,
        hits: &mut Vec<grid::Hit>,
        rename_finished: &mut bool,
    ) {
        let session = common::session(cx.resources);
        let stage = cx.stage;
        let width = ui.available_width();
        let panel_rect = ui.max_rect();
        let unavailable = self.unavailable.clone();
        let files = self.files.clone();
        let footer_h = 25.;
        let proxy_missing = |item: &PrimPath| {
            bae_model::asset::proxy_of(stage, item).is_some_and(|p| {
                matches!(
                    unavailable.get(&p),
                    Some(crate::footage_status::Unavailable::Missing)
                )
            })
        };
        // The 20 pt header (with its lines) above the list, the column
        // scroll bar and the footer below it.
        let list_h = (ui.available_height()
            - footer_h
            - 20.0
            - ui.spacing().scroll.bar_width
            - 3.0 * ui.spacing().item_spacing.y)
            .max(20.0);
        self.row_pictures.begin(ui.ctx(), cx);
        let scroll = egui::ScrollArea::horizontal()
            .id_salt("project_columns")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                // The header touches the list (AE).
                ui.spacing_mut().item_spacing.y = 0.0;
                // AE 26: Name, then the label column, Type, Size, Frame Rate …; a
                // 16 pt gutter for folder twirls comes first.
                let mut x = 16.0;
                let mut cells = Vec::new();
                for col in self.ordered_columns() {
                    if self.columns.visible(col) {
                        let width = self.widths.get(col.title).copied().unwrap_or(col.width);
                        cells.push((col, x, width));
                        x += width;
                    }
                }
                let columns_right = x;
                let width = width.max(x);
                // A 1 pt line above and below the 18 pt header.
                let (head, _) = ui.allocate_exact_size(vec2(width, 20.0), Sense::hover());
                ui.painter().hline(
                    head.x_range(),
                    head.top() + 0.5,
                    egui::Stroke::new(1.0, color::FIELD),
                );
                ui.painter().hline(
                    head.x_range(),
                    head.bottom() - 0.5,
                    egui::Stroke::new(1.0, color::FIELD),
                );
                let mut drop_move: Option<(&'static str, usize)> = None;
                for &(col, x, width) in &cells {
                    let r = Rect::from_min_size(
                        pos2(head.left() + x, head.top()),
                        vec2(width, head.height()),
                    );
                    let being_dragged = self.drag_column.is_some_and(|(t, _)| t == col.title);
                    if being_dragged {
                        ui.painter().rect_filled(r, 0.0, color::FIELD);
                    }
                    // The divider at each column's left edge.
                    ui.painter().vline(
                        r.left() + 0.5,
                        (r.top() + 5.0)..=(r.bottom() - 5.0),
                        egui::Stroke::new(1.0, color::FIELD_BORDER),
                    );
                    let ink = if being_dragged {
                        color::TEXT_DISABLED
                    } else {
                        color::TEXT
                    };
                    let icon_ink = if being_dragged {
                        color::ICON_DIM
                    } else {
                        color::ICON
                    };
                    if col.title == "Label" {
                        icons::paint(
                            ui.painter(),
                            Rect::from_center_size(r.center() + vec2(1.0, 0.0), vec2(13.0, 13.0)),
                            Icon::Tag,
                            icon_ink,
                        );
                    } else {
                        widgets::clipped_text(
                            ui.painter(),
                            r.left_center() + vec2(7.0, 0.0),
                            tr(col.title),
                            theme::small(),
                            ink,
                            width - 9.0,
                        );
                    }
                    // Which way the list is sorted: at the right of its column, up or down (AE: over the
                    // title where that is as wide; none over the picture of Label).
                    if self.sort.by == col.title && col.title != "Label" {
                        let a = pos2(r.right() - 11.0, r.center().y);
                        let up = if self.sort.is_descending() { -2.5 } else { 2.5 };
                        ui.painter().add(egui::Shape::convex_polygon(
                            vec![a + vec2(-5.0, up), a + vec2(5.0, up), a + vec2(0.0, -up)],
                            color::ICON,
                            egui::Stroke::NONE,
                        ));
                    }
                    // Shrink movable column hit rect horizontally so the 7 pt column
                    // resize handles on both edges never compete with header drags.
                    let body = if col.fixed {
                        r
                    } else {
                        let inset = 4.0_f32.min((r.width() - 4.0).max(0.0) * 0.5);
                        Rect::from_min_max(
                            pos2(r.left() + inset, r.top()),
                            pos2(r.right() - inset, r.bottom()),
                        )
                    };
                    let visible = body.intersect(ui.clip_rect()).intersect(panel_rect);
                    if visible.is_positive() {
                        let name = bae_ui::a11y::context(&[tr("Project Columns"), tr(col.title)]);
                        let sense = if col.fixed {
                            Sense::click()
                        } else {
                            Sense::click_and_drag()
                        };
                        let resp = ui
                            .interact(visible, ui.id().with(col.title), sense)
                            .labeled(egui::WidgetType::Button, &name);
                        if resp.clicked() {
                            self.sort.click(col.title);
                        }
                        if !col.fixed && resp.drag_started_by(egui::PointerButton::Primary) {
                            let grab_dx = ui
                                .input(|i| i.pointer.press_origin())
                                .map_or(width * 0.5, |p| (p.x - r.left()).clamp(0.0, width));
                            self.drag_column = Some((col.title, grab_dx));
                        }
                        common::context_menu(&resp, &mut |ui| {
                            self.columns.header_menu(ui, COLUMNS, col)
                        });
                    }
                }
                // Escape gives a column that is dragged back.
                if self.drag_column.is_some()
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    self.drag_column = None;
                }
                // Active column reorder drag: draw insertion bar + floating header ghost,
                // and commit the new order on pointer release.
                if let Some((drag_title, grab_dx)) = self.drag_column {
                    let movable_cells: Vec<(&'static Column, f32, f32)> =
                        cells.iter().copied().filter(|(c, ..)| !c.fixed).collect();
                    if let Some(pointer) = ui.ctx().pointer_latest_pos()
                        && !movable_cells.is_empty()
                    {
                        let mut best_idx = 0usize;
                        let mut best_x = head.left() + movable_cells[0].1;
                        let mut best_dist = (pointer.x - best_x).abs();
                        for (i, &(_, cx_off, cw)) in movable_cells.iter().enumerate() {
                            let edge_x = head.left() + cx_off + cw;
                            let dist = (pointer.x - edge_x).abs();
                            if dist < best_dist {
                                best_dist = dist;
                                best_idx = i + 1;
                                best_x = edge_x;
                            }
                        }
                        let overlay = ui.ctx().layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            ui.id().with("project_column_drag_overlay"),
                        ));
                        overlay.vline(
                            best_x,
                            head.y_range(),
                            egui::Stroke::new(2.0, color::ACCENT),
                        );
                        overlay.circle_filled(pos2(best_x, head.top() + 2.0), 3.0, color::ACCENT);
                        let drag_w = movable_cells
                            .iter()
                            .find(|(c, ..)| c.title == drag_title)
                            .map_or(72.0, |&(_, _, cw)| cw);
                        let ghost = Rect::from_min_size(
                            pos2(pointer.x - grab_dx, head.top()),
                            vec2(drag_w, head.height()),
                        );
                        overlay.rect_filled(ghost, 2.0, color::PANEL.gamma_multiply(0.86));
                        overlay.rect_stroke(
                            ghost,
                            2.0,
                            egui::Stroke::new(1.0, color::ACCENT),
                            egui::StrokeKind::Inside,
                        );
                        if drag_title == "Label" {
                            icons::paint(
                                &overlay,
                                Rect::from_center_size(
                                    ghost.center() + vec2(1.0, 0.0),
                                    vec2(13.0, 13.0),
                                ),
                                Icon::Tag,
                                color::TEXT_STRONG,
                            );
                        } else {
                            widgets::clipped_text(
                                &overlay,
                                ghost.left_center() + vec2(7.0, 0.0),
                                tr(drag_title),
                                theme::small(),
                                color::TEXT_STRONG,
                                drag_w - 9.0,
                            );
                        }
                        if !ui.input(|i| i.pointer.primary_down()) {
                            drop_move = Some((drag_title, best_idx));
                            self.drag_column = None;
                        }
                    } else if !ui.input(|i| i.pointer.primary_down()) {
                        self.drag_column = None;
                    }
                }
                if let Some((drag_title, insert_before)) = drop_move {
                    let visible: Vec<&'static str> = cells
                        .iter()
                        .filter(|(c, ..)| !c.fixed)
                        .map(|(c, ..)| c.title)
                        .collect();
                    self.move_column(drag_title, &visible, insert_before);
                }
                // Their right edges are dragged.
                for &(col, x, width) in &cells {
                    let edge = Rect::from_center_size(
                        pos2(head.left() + x + width, head.center().y),
                        vec2(7.0, head.height()),
                    );
                    let edge = edge.intersect(ui.clip_rect()).intersect(panel_rect);
                    if edge.is_positive() {
                        let name = bae_ui::a11y::context(&[tr("Column Width"), tr(col.title)]);
                        let resp = ui
                            .interact(
                                edge,
                                ui.id().with(("column edge", col.title)),
                                Sense::drag(),
                            )
                            .labeled(egui::WidgetType::ResizeHandle, &name)
                            .on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
                        if resp.drag_started() {
                            let taken = ui.input(|i| i.pointer.press_origin());
                            self.edge = taken.map(|taken| (width, taken.x));
                        }
                        // (From where it was taken: a frame may have more than one bit of the way.)
                        if (resp.dragged() || resp.drag_stopped())
                            && let Some(((was, taken), at)) =
                                self.edge.zip(resp.interact_pointer_pos())
                        {
                            let least = if col.title == "Name" { 60.0 } else { 20.0 };
                            let width = (was + at.x - taken).clamp(least, 2000.0);
                            self.widths.insert(col.title.to_owned(), width);
                        }
                    }
                }
                let name_right = cells
                    .iter()
                    .find(|(col, ..)| col.title == "Name")
                    .map(|(_, x, width)| x + width)
                    .unwrap();
                egui::ScrollArea::vertical()
                    .max_height(list_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Rows touch: each is 18 pt plus its line (AE).
                        ui.spacing_mut().item_spacing.y = 0.0;
                        // A shared project: dots on the comps others have open.
                        let people = crate::presence::others(cx.resources);
                        // (Wider with pictures, the same for every row: the names begin at one line.)
                        let room = if small {
                            crate::thumbnails::ROOM.x + 6.0
                        } else {
                            ICON_ROOM
                        };
                        let list = List {
                            top: ui.cursor().min,
                            names: name_right,
                            room,
                            tiles: None,
                        };
                        for (i, row) in rows.iter().enumerate() {
                            let (_, rect) = ui.allocate_space(vec2(width, ROW_H));
                            // Keyed by the item, so a press and its release (and the
                            // clicks of a double-click) land on the same row whatever
                            // selecting it changes above.
                            let id = ui.make_persistent_id(("project_row", row.path.as_str()));
                            if self.scroll_to.as_ref() == Some(&row.path) {
                                ui.scroll_to_rect(rect, Some(egui::Align::Center));
                                self.scroll_to = None;
                            }
                            let visible = rect.intersect(ui.clip_rect()).intersect(panel_rect);
                            if !visible.is_positive() {
                                continue;
                            }
                            let resp = ui.interact(visible, id, Sense::click_and_drag());
                            let selected = session.lock().selected_items.contains(&row.path);
                            let resp = resp.labeled_toggle(
                                egui::WidgetType::SelectableLabel,
                                &query::display_name_of(stage, &row.path),
                                selected,
                            );
                            let p = ui.painter();
                            // AE 26: no stripes; a 1 pt line under each row; a
                            // selected row is gray with its name on a light field.
                            let _ = i;
                            if selected {
                                p.rect_filled(rect, 0.0, color::ROW_SELECTED);
                            }
                            p.hline(
                                rect.x_range(),
                                rect.bottom() - 0.5,
                                egui::Stroke::new(1.0, color::SEPARATOR),
                            );
                            // Label swatch.
                            let label = stage.prim(&row.path).map_or(0, |v| label_of(&v));
                            if let Some(&(_, x, width)) =
                                cells.iter().find(|(c, ..)| c.title == "Label")
                            {
                                icons::swatch(
                                    p,
                                    pos2(
                                        rect.left() + x + width / 2.0 + 1.0,
                                        rect.center().y - 0.5,
                                    ),
                                    10.0,
                                    theme::label_color(label),
                                );
                                let cell = Rect::from_min_size(
                                    rect.min + vec2(x, 0.0),
                                    vec2(width, rect.height()),
                                );
                                let swatch = ui
                                    .interact(
                                        cell.intersect(visible),
                                        id.with("label"),
                                        Sense::click(),
                                    )
                                    .labeled(
                                        egui::WidgetType::Button,
                                        &bae_ui::a11y::context(&[
                                            &query::display_name_of(stage, &row.path),
                                            tr("Label"),
                                        ]),
                                    );
                                crate::timeline::label_popup(swatch, cx, || {
                                    if !selected {
                                        session.lock().selected_items = vec![row.path.clone()];
                                    }
                                });
                            }
                            // Name with icon and twirl, inside their column ([`indent`]).
                            let column = Rect::from_min_max(
                                rect.min,
                                pos2(rect.left() + name_right - 1.0, rect.bottom()),
                            );
                            let p = &widgets::in_column(p, column);
                            let clicked = ui
                                .input(|i| {
                                    i.pointer
                                        .primary_clicked()
                                        .then(|| i.pointer.interact_pos())
                                        .flatten()
                                })
                                .filter(|pos| column.contains(*pos));
                            let deep = indent(row.depth, name_right, room);
                            let mut x = rect.left() + 2.0 + deep;
                            if row.kind == ItemKind::Folder {
                                let open = !self.collapsed.contains(&row.path);
                                let tw = Rect::from_center_size(
                                    pos2(x + 5.0, rect.center().y),
                                    vec2(12.0, 12.0),
                                );
                                icons::paint(
                                    p,
                                    tw,
                                    if open {
                                        Icon::ChevronDown
                                    } else {
                                        Icon::ChevronRight
                                    },
                                    color::ICON,
                                );
                                if clicked.is_some_and(|pos| tw.contains(pos)) {
                                    if open {
                                        Arc::make_mut(&mut self.collapsed).insert(row.path.clone());
                                    } else {
                                        Arc::make_mut(&mut self.collapsed).remove(&row.path);
                                    }
                                }
                            }
                            // AE's proxy square left of the item: filled while the
                            // proxy is used, hollow while it is off; a click toggles.
                            if row.kind != ItemKind::Folder
                                && let Some(on) = proxy_state(stage, &row.path)
                            {
                                let r = Rect::from_center_size(
                                    pos2(x + 6.0, rect.center().y),
                                    vec2(7.0, 7.0),
                                );
                                // A proxy whose file is gone: drawn in the warning color;
                                // the original is used (its tooltip says so).
                                let missing = proxy_missing(&row.path);
                                let ink = if missing {
                                    ui.visuals().warn_fg_color
                                } else {
                                    color::TEXT
                                };
                                if on {
                                    p.rect_filled(r, 0.0, ink);
                                } else {
                                    p.rect_stroke(
                                        r,
                                        0.0,
                                        egui::Stroke::new(1.0, ink),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if missing {
                                    ui.interact(
                                        r.expand(3.0).intersect(column),
                                        ui.id().with(("proxy_missing", row.path.as_str())),
                                        egui::Sense::hover(),
                                    )
                                    .on_hover_text(tr(
                                        "The proxy file is missing; the original is used.",
                                    ));
                                }
                                if clicked.is_some_and(|pos| r.expand(3.0).contains(pos)) {
                                    cx.invoke_with(
                                        "item.set_proxy_enabled",
                                        json!({"items": [row.path]}),
                                    );
                                }
                            }
                            x += 14.0;
                            let mut icon_rect = Rect::from_center_size(
                                pos2(x + room / 2.0 - 1.0, rect.center().y),
                                vec2(15.0, 15.0),
                            );
                            // AE: footage that cannot be shown has the colour-bars
                            // icon and an italic name.
                            let unavailable = unavailable.get(&row.path);
                            if unavailable.is_some() {
                                crate::footage_status::paint_icon(p, icon_rect);
                            } else {
                                let seen = (small
                                    && row.kind == ItemKind::Footage
                                    && icon_rect.left() < column.right())
                                .then(|| {
                                    picture_in_row(
                                        &mut self.row_pictures,
                                        p,
                                        icon_rect.center(),
                                        stage,
                                        &row.path,
                                        &files,
                                    )
                                });
                                match seen.flatten() {
                                    Some(place) => icon_rect = place,
                                    None => paint_kind(p, icon_rect, stage, &row.path, row.kind),
                                }
                            }
                            x += room;
                            // The outline a drag carries (AE): the icon and the name column.
                            let name_rect = Rect::from_min_max(
                                pos2(x - 2.0, rect.top() + 2.0),
                                pos2(rect.left() + name_right - 4.0, rect.bottom() - 2.0),
                            );
                            let name = query::display_name_of(stage, &row.path);
                            let renaming =
                                self.rename.as_ref().is_some_and(|(r, _)| r == &row.path);
                            let mut whole = true;
                            if renaming {
                                // (With room to write in, too deep a folder's as well.)
                                let right = rect.left() + name_right - 4.0;
                                let left = x.min((right - 80.0).max(rect.left() + 2.0));
                                let field = Rect::from_min_max(
                                    pos2(left, rect.top() + 1.0),
                                    pos2(right, rect.bottom() - 1.0),
                                );
                                *rename_finished |= self.edit_name(ui, cx, row, field, &name);
                            } else if selected {
                                let field = Rect::from_min_max(
                                    pos2(x - 2.0, rect.top()),
                                    pos2(rect.left() + name_right - 2.0, rect.bottom() - 1.0),
                                );
                                p.rect_filled(field, 0.0, color::NAME_FIELD);
                                whole = name_text(
                                    p,
                                    pos2(x, rect.center().y),
                                    &name,
                                    color::NAME_TEXT,
                                    rect.left() + name_right - x - 4.0,
                                    unavailable.is_some(),
                                );
                            } else {
                                whole = name_text(
                                    p,
                                    pos2(x, rect.center().y),
                                    &name,
                                    color::TEXT,
                                    rect.left() + name_right - x - 4.0,
                                    unavailable.is_some(),
                                );
                            }
                            crate::presence::dots(
                                ui.painter(),
                                pos2(rect.left() + name_right - 6.0, rect.center().y),
                                &people,
                                &row.path,
                            );
                            // What a row has no room for is said beside the pointer: the whole name, and
                            // which folders it is in where they are deeper than the row shows.
                            let shown = whole && deep >= row.depth as f32 * 19.0;
                            let on_name = || {
                                ui.ctx()
                                    .pointer_latest_pos()
                                    .is_some_and(|at| column.contains(at))
                            };
                            let silent = files.unread_sound(&row.path);
                            let is_said = unavailable.is_some() || silent.is_some();
                            if resp.hovered() && (is_said || !shown && on_name()) {
                                let place = (!shown).then(|| place_of(stage, &row.path));
                                let why =
                                    unavailable.map(crate::footage_status::Unavailable::describe);
                                let silent = silent.map(crate::footage_status::describe_sound);
                                let lines: Vec<String> =
                                    place.into_iter().chain(why).chain(silent).collect();
                                resp.clone().on_hover_text(lines.join("\n"));
                            }
                            for &(col, x, width) in &cells {
                                if col.title == "Name" || col.title == "Label" {
                                    continue;
                                }
                                let r = Rect::from_min_size(
                                    pos2(rect.left() + x, rect.top()),
                                    vec2(width, rect.height()),
                                );
                                if ui.is_rect_visible(r) {
                                    widgets::clipped_text(
                                        ui.painter(),
                                        r.left_center() + vec2(4.0, 0.0),
                                        &column_value(
                                            stage, &files, &row.path, row.kind, col.title,
                                        ),
                                        theme::small(),
                                        color::TEXT,
                                        width - 8.0,
                                    );
                                }
                            }

                            // Right of all the columns is nothing.
                            let beside = |at: Option<Pos2>| {
                                at.is_some_and(|at| at.x > rect.left() + columns_right)
                            };
                            let on_nothing = beside(resp.interact_pointer_pos());
                            // A drag by the picture, the name (all of its column) or the label takes the
                            // selected items (this one when it is not selected), in list order; one from
                            // anywhere else draws a box (AE).
                            let taken = ui.input(|i| i.pointer.press_origin()).is_none_or(|at| {
                                let x = at.x - rect.left();
                                let label = cells.iter().find(|(c, ..)| c.title == "Label");
                                (list.item(row.depth)..=name_right).contains(&x)
                                    || label.is_some_and(|(_, left, width)| {
                                        (*left..*left + width).contains(&x)
                                    })
                            });
                            if !taken && resp.drag_started_by(egui::PointerButton::Primary) {
                                self.begin_marquee(ui, &session, &list);
                            }
                            hits.push(grid::Hit {
                                i,
                                resp,
                                icon_rect,
                                name_rect,
                                on_nothing,
                                taken,
                            });
                        }
                        // Empty area: deselect / context menu; a double-click opens
                        // Import File, as AE does. A point short of the bottom:
                        // fractional heights at 1.5x must not make the list scroll.
                        let rest = ui.available_rect_before_wrap();
                        let rest = Rect::from_min_size(
                            rest.min,
                            vec2(rest.width(), (rest.height() - 1.0).floor().max(0.0)),
                        );
                        if rest.height() > 4.0 {
                            let resp = ui
                                .allocate_rect(rest, Sense::click_and_drag())
                                .labeled(egui::WidgetType::Other, tr("Project Items"));
                            click_on_nothing(ui, cx, &session, &resp);
                            if resp.drag_started_by(egui::PointerButton::Primary) {
                                self.begin_marquee(ui, &session, &list);
                            }
                            common::context_menu(&resp, &mut |ui| {
                                self.blank_menu(ui, cx);
                            });
                        }
                        self.draw_marquee(ui, &session, rows, &list);
                    });
            });

        self.row_pictures.end(ui.ctx(), cx, &files);

        // egui identifies its native scroll bars by axis (horizontal is zero).
        if let Some(bar) = ui.ctx().read_response(scroll.id.with(0_usize)) {
            bar.labeled(egui::WidgetType::ScrollBar, tr("Scroll Project Columns"));
        }
    }

    #[cfg(test)]
    pub(crate) fn start_rename(&mut self, item: PrimPath, text: &str) {
        self.rename = Some((item, text.to_owned()));
    }
}

impl Panel for ProjectPanel {
    fn menu(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        self.view_menu(ui, cx);
        if !self.grid.enabled {
            self.columns.menu(ui, COLUMNS);
        }
        if ui.button(tr("Project Settings...")).clicked() {
            cx.invoke(crate::actions::ids::PROJECT_SETTINGS);
            ui.close();
        }
        let thumbnails = !crate::prefs::current(cx.resources)
            .bool("appearance.disable_thumbnails_in_project_panel");
        if ui
            .add_enabled(
                thumbnails,
                egui::Checkbox::new(&mut self.thumbnail_grid, tr("Thumbnail Transparency Grid")),
            )
            .changed()
        {
            ui.close();
        }
    }

    fn save_state(&self) -> Option<serde_json::Value> {
        Some(json!({
            "columns": self.columns,
            "order": self.order,
            "widths": self.widths,
            "sort": self.sort,
            "thumbnail_grid": self.thumbnail_grid,
            "icon_view": self.grid.enabled,
            "icon_size": self.grid.size,
            "flatten": self.grid.flat,
        }))
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let panel_rect = ui.max_rect();
        let session = common::session(cx.resources);
        {
            let mut s = session.lock();
            s.sync(cx.stage);
            self.collapsed.clone_from(&s.closed_folders);
        }
        let stage = cx.stage;
        self.unavailable = crate::footage_status::FootageStatus::shared(ui.ctx()).items(
            stage,
            cx.resources,
            ui.ctx(),
        );
        self.grid
            .sync(stage, &session, &self.sort, self.files.generation);
        // Another panel asked to rename an item here (the Timeline's Rename).
        if let Some(p) = session.lock().rename_item.take()
            && stage.has_prim(&p)
        {
            self.grid.reveal(&p);
            self.scroll_to = Some(p.clone());
            self.rename = Some((p.clone(), query::display_name_of(stage, &p)));
        }
        // Layer ▸ Reveal … in Project: open the folders above the item, select
        // it and bring it into view (AE).
        if let Some(text) = session.lock().project_search.take() {
            self.search = text;
        }
        let reveal = session.lock().reveal_in_project.take();
        if let Some(item) = reveal
            && stage.has_prim(&item)
        {
            for folder in item.ancestors() {
                Arc::make_mut(&mut self.collapsed).remove(&folder);
            }
            self.search.clear();
            session.lock().selected_items = vec![item.clone()];
            self.grid.reveal(&item);
            self.scroll_to = Some(item);
        }
        let selected_first = session.lock().selected_items.first().cloned();
        self.info_area(ui, cx, selected_first.as_ref());

        let (search_well, search_field) = ui
            .horizontal(|ui| {
                ui.add_space(6.0);
                let left = ui.cursor().left();
                let top = ui.cursor().top();
                let w = (ui.available_width() - 12.0).max(60.0);
                let field = widgets::search_field(ui, &mut self.search, w);
                if std::mem::take(&mut self.focus_search) {
                    field.request_focus();
                }
                (Rect::from_min_size(pos2(left, top), vec2(w, 20.0)), field)
            })
            .inner;
        // Clicking the magnifying-glass / chevron button on the left of the
        // search bar toggles the full AE quick-filter menu (Missing Footage /
        // Fonts / Effects, Unused, Used).
        let icon_btn = Rect::from_min_size(search_well.min, vec2(27.0, search_well.height()));
        let icon_resp = ui
            .interact(
                icon_btn,
                ui.id().with("project_search_filter_menu"),
                Sense::click(),
            )
            .labeled(egui::WidgetType::Button, tr("Search Filters"));
        if icon_resp.clicked() {
            self.suggestions_open = !self.suggestions_open;
        }
        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if escape {
            self.suggestions_open = false;
        }
        let by_menu = self.suggestions_open && self.search.trim().is_empty();
        let suggestions = matching_search_filters(&self.search, by_menu);
        if suggestions.is_empty() {
            self.suggestions_open = false;
        }
        let show_suggestions = !suggestions.is_empty()
            && !escape
            && (search_field.has_focus() || self.suggestions_open);
        if show_suggestions {
            let popup_w = search_well.width().max(140.0);
            let mut picked: Option<&'static str> = None;
            let area = egui::Area::new(ui.id().with("project_search_suggestions"))
                .order(egui::Order::Foreground)
                .movable(false)
                .fixed_pos(pos2(search_well.left(), search_well.bottom() + 2.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(color::PANEL)
                        .stroke(egui::Stroke::new(1.0, color::DIVIDER))
                        .inner_margin(egui::Margin::symmetric(2, 2))
                        .show(ui, |ui| {
                            ui.set_min_width(popup_w - 6.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for term in &suggestions {
                                let label = tr(term);
                                let resp = ui
                                    .add_sized(
                                        vec2(popup_w - 6.0, 20.0),
                                        egui::Button::new(label)
                                            .fill(egui::Color32::TRANSPARENT)
                                            .stroke(egui::Stroke::NONE),
                                    )
                                    .labeled(egui::WidgetType::Button, label);
                                if resp.clicked() {
                                    picked = Some(*term);
                                }
                            }
                        });
                });
            if let Some(term) = picked {
                self.search = tr(term).to_owned();
                self.suggestions_open = false;
            } else {
                let pointer_in_popup = ui
                    .ctx()
                    .pointer_latest_pos()
                    .is_some_and(|p| area.response.rect.contains(p));
                let clicked_outside = ui.input(|i| {
                    i.pointer.primary_clicked()
                        && i.pointer.interact_pos().is_some_and(|p| {
                            !search_well.contains(p) && !area.response.rect.contains(p)
                        })
                });
                self.suggestions_open =
                    !clicked_outside && (search_field.has_focus() || by_menu || pointer_in_popup);
            }
        }
        ui.add_space(7.0);

        let width = ui.available_width();
        let effects = crate::effects::registries(cx.resources);
        let unavailable = self.unavailable.clone();
        let files = crate::footage_status::FootageStatus::shared(ui.ctx()).latest();
        self.files = files;
        let rows = self.rows(stage, effects.as_ref());
        let small = !crate::prefs::current(cx.resources)
            .bool("appearance.disable_thumbnails_in_project_panel");

        let footer_h = 25.0;
        let mut open_comp: Option<PrimPath> = None;
        let mut open_footage: Option<PrimPath> = None;
        // The Enter that commits a rename must not start a new one.
        let mut rename_finished = false;
        let mut menu_new_comp = false;
        let mut menu_new_folder = false;
        let mut delete: Vec<PrimPath> = Vec::new();
        // Folder rows, for files dropped from Finder / Explorer.
        let mut folder_rows: Vec<(Rect, PrimPath)> = Vec::new();
        let mut comp_rows: Vec<(Rect, PrimPath)> = Vec::new();
        let mut footage_rows: Vec<(Rect, PrimPath)> = Vec::new();
        let mut hits = Vec::new();
        if self.grid.enabled {
            self.grid_ui(ui, cx, &rows, small, &mut hits, &mut rename_finished);
        } else {
            self.list_ui(ui, cx, &rows, small, &mut hits, &mut rename_finished);
        }
        for grid::Hit {
            i,
            resp,
            icon_rect,
            name_rect,
            on_nothing,
            taken,
        } in hits
        {
            let row = &rows[i];
            match row.kind {
                ItemKind::Folder => folder_rows.push((resp.rect, row.path.clone())),
                ItemKind::Comp => comp_rows.push((resp.rect, row.path.clone())),
                ItemKind::Footage | ItemKind::Solid => {
                    footage_rows.push((resp.rect, row.path.clone()))
                }
            }
            let missing = matches!(
                unavailable.get(&row.path),
                Some(crate::footage_status::Unavailable::Missing)
            );
            if on_nothing {
                click_on_nothing(ui, cx, &session, &resp);
            } else if resp.clicked() {
                let mods = ui.input(|i| i.modifiers);
                let shown: Vec<_> = rows.iter().map(|r| r.path.clone()).collect();
                let mut s = session.lock();
                self.picks
                    .click(&mut s.selected_items, &shown, &row.path, mods);
            }
            if !on_nothing && bae_ui::clicks::double_clicked(&resp) {
                match row.kind {
                    ItemKind::Comp => open_comp = Some(row.path.clone()),
                    // AE asks where missing footage is; the other
                    // footage and solids open in the Footage panel.
                    ItemKind::Footage if missing => {
                        session.lock().selected_items = vec![row.path.clone()];
                        cx.invoke(crate::actions::ids::REPLACE_FOOTAGE);
                    }
                    ItemKind::Footage | ItemKind::Solid => open_footage = Some(row.path.clone()),
                    ItemKind::Folder if self.grid.enabled => {
                        self.enter(Some(row.path.clone()), &session)
                    }
                    ItemKind::Folder => {
                        let closed = Arc::make_mut(&mut self.collapsed);
                        if !closed.remove(&row.path) {
                            closed.insert(row.path.clone());
                        }
                    }
                }
            }
            if taken && resp.drag_started() {
                let mut s = session.lock();
                if !s.selected_items.contains(&row.path) {
                    s.selected_items = vec![row.path.clone()];
                }
            }
            let dragged = || {
                let mut selected = session.lock().selected_items.clone();
                selected.retain(|item| rows.iter().any(|r| r.path == *item));
                selected
            };
            if taken {
                crate::drag_feedback::source(
                    &resp,
                    || {
                        crate::drag_feedback::Ghost::row(
                            icon_rect,
                            name_rect,
                            &resp,
                            dragged().len(),
                        )
                    },
                    || ItemDrag(dragged()),
                );
            }
            // AE 26's item menu (the same for comps, footage and folders).
            common::context_menu(&resp, &mut |ui| {
                {
                    let mut s = session.lock();
                    if !s.selected_items.contains(&row.path) {
                        s.selected_items = vec![row.path.clone()];
                    }
                }
                use crate::context_menu as m;
                let kind = row.kind.context_kind();
                let model = || {
                    let item = cx.stage.prim(&row.path);
                    item.is_some_and(|v| crate::model_layers::is_model(&v))
                };
                let entries = match missing {
                    true => m::PROJECT_MISSING,
                    false if model() => m::PROJECT_MODEL,
                    false => m::PROJECT_ITEM,
                };
                let items = session.lock().selected_items.clone();
                let replace = !bae_ui::read_only::ProjectReadOnly::of(cx.resources)
                    && self.can_replace(cx.stage, &items);
                let off: &[&str] = if replace {
                    &[]
                } else {
                    &["Replace with Precomp"]
                };
                let chosen = m::show_item(ui, cx, entries, off, kind);
                if replace && chosen == Some("Replace with Precomp") {
                    cx.one_step(|cx| {
                        for item in &items {
                            cx.invoke_with("item.replace_with_precomp", json!({"item": item}));
                        }
                    });
                }
                if chosen == Some(m::LINK_MISSING) {
                    session.lock().selected_items = vec![row.path.clone()];
                    cx.invoke(crate::actions::ids::REPLACE_FOOTAGE);
                }
                if chosen == Some(crate::model_layers::FIND_PICTURES) {
                    session.lock().selected_items = vec![row.path.clone()];
                    cx.invoke(crate::actions::ids::FIND_MODEL_PICTURES);
                }
                if chosen == Some("Rename") {
                    self.rename =
                        Some((row.path.clone(), query::display_name_of(stage, &row.path)));
                }
            });
        }
        // Footer (AE 26): a black line, then at the left Interpret Footage,
        // New Folder, New Composition, project render settings, the project's
        // color depth in a field and Delete.
        let (foot, _) = ui.allocate_exact_size(vec2(width, footer_h), Sense::hover());
        ui.painter().hline(
            foot.x_range(),
            foot.top() + 0.5,
            egui::Stroke::new(1.0, color::APP_BG),
        );
        let button = |ui: &mut Ui, cx_: f32, icon: Icon, tip: &str| {
            let r = Rect::from_center_size(
                pos2(foot.left() + cx_, foot.center().y + 0.5),
                vec2(22.0, 22.0),
            );
            let resp = ui
                .put(r, |ui: &mut Ui| icons::button(ui, icon, 22.0, false))
                .labeled(egui::WidgetType::Button, tr(tip));
            resp.on_hover_text(tr(tip))
        };
        if button(ui, 12.0, Icon::InterpretFootage, "Interpret Footage").clicked() {
            cx.invoke(crate::actions::ids::INTERPRET_FOOTAGE);
        }
        let new_folder_button = button(ui, 35.0, Icon::Folder, "New Folder");
        if new_folder_button.clicked() {
            menu_new_folder = true;
        }
        let new_comp_button = button(ui, 59.0, Icon::Composition, "New Composition");
        #[cfg(test)]
        {
            self.new_comp_button = Some(new_comp_button.rect);
        }
        if new_comp_button.clicked() {
            menu_new_comp = true;
        }
        // AE 26: a rocket (the project's renderer) opens Project Settings.
        const RENDER_TIP: &str =
            "Click to open Project Settings and adjust project render settings.";
        if button(ui, 82.0, Icon::Launch, RENDER_TIP).clicked() {
            cx.invoke("motion.file.project_settings");
        }
        // AE: the project's color depth; a click opens Project Settings.
        let depth = project_depth(stage);
        let label = format!("{depth} bpc");
        let r = Rect::from_min_size(pos2(foot.left() + 99.0, foot.top() + 6.0), vec2(50.0, 14.0));
        let bpc = ui
            .interact(r, ui.id().with("bpc"), Sense::click())
            .labeled_value(egui::WidgetType::Button, tr("Project Settings"), &label)
            .on_hover_text(tr("Project Settings"));
        ui.painter().rect_filled(r, 4.0, color::FIELD);
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            &label,
            theme::small(),
            color::TEXT,
        );
        if bpc.clicked() {
            cx.invoke("motion.file.project_settings");
        }
        if button(ui, 162.0, Icon::Trash, "Delete").clicked() {
            delete = session.lock().selected_items.clone();
        }

        self.grid_controls(ui, cx, foot);
        // Apply.
        let target_folder = selected_first
            .as_ref()
            .filter(|p| item_kind(stage, p) == Some(ItemKind::Folder))
            .cloned()
            .or_else(|| self.current_folder());
        if menu_new_comp {
            common::new_comp(cx, &session, target_folder.as_ref());
            cx.open_panel("composition");
        }
        if menu_new_folder {
            crate::actions::new_folder_in(cx, &session, self.current_folder());
        }
        // AE asks first when the items are in use.
        crate::dialogs::delete_items::delete(cx, delete, true);
        if let Some(asset) = &open_footage
            && matches!(
                unavailable.get(asset),
                Some(crate::footage_status::Unavailable::Missing)
            )
        {
            crate::import::choose_replacement(cx, asset.clone());
        } else if let Some(asset) = open_footage {
            session.lock().footage_view = Some(asset);
            cx.invoke_with(
                bae_ui::action::ids::OPEN_PANEL,
                serde_json::json!({"id": "footage"}),
            );
        }
        if let Some(c) = open_comp {
            session.lock().open_comp(&c);
            cx.open_panel("timeline");
            cx.open_panel("composition");
        }
        // Files and folders dragged from Finder / Explorer: the panel lights up
        // while they hover over it; a drop imports them into the folder under
        // the pointer (else the default folder), like AE.
        let (hovering, dropped, pointer) = ui.input(|i| {
            (
                !i.raw.hovered_files.is_empty(),
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    // (Plug-ins are installed, `bae-ui-market`.)
                    .filter(|p| p.extension().is_none_or(|e| e != "baeplugin"))
                    .collect::<Vec<_>>(),
                i.pointer.latest_pos(),
            )
        });
        let over = pointer.is_none_or(|p| panel_rect.contains(p));
        // The folder that is let go on: it lights up, else the whole panel does (AE).
        let folder_at = |p: egui::Pos2| folder_rows.iter().find(|(r, _)| r.contains(p));
        let under = pointer.and_then(folder_at);
        let light_up = |mark: Rect| {
            ui.painter().rect_stroke(
                mark.shrink(1.0),
                2.0,
                egui::Stroke::new(2.0, color::ACCENT),
                egui::StrokeKind::Inside,
            );
        };
        if hovering && over {
            light_up(under.map_or(panel_rect, |(r, _)| *r));
        }
        if !dropped.is_empty() && over {
            let folder = under
                .map(|(_, f)| f.clone())
                .or_else(|| self.current_folder());
            // AE projects dropped here are imported, as in AE; a BAE
            // project opens.
            crate::import::take_drop(ui.ctx());
            let (projects, files): (Vec<_>, Vec<_>) = dropped
                .into_iter()
                .partition(|p| crate::import::is_bae_project(p));
            if let Some(project) = projects.first() {
                cx.invoke_with(
                    bae_ui::action::ids::OPEN_PROJECT,
                    serde_json::json!({ "path": project }),
                );
            }
            if !files.is_empty() {
                crate::import::drop_paths(cx, &files, folder, None);
            }
        }
        // Unlike a click, a drop creates a folder at the project root.
        let on_new_folder = pointer.is_some_and(|p| new_folder_button.rect.contains(p));
        if on_new_folder
            && let Some(drag) = egui::DragAndDrop::payload::<ItemDrag>(ui.ctx())
            && !drag.0.is_empty()
        {
            crate::drag_feedback::accept(ui.ctx());
            light_up(new_folder_button.rect.expand(2.0));
            if ui.input(|i| i.pointer.primary_released()) {
                crate::actions::create_folder(cx, &session, None, &drag.0);
            }
        }
        // Footage and comps dragged onto New Composition: New Comp from
        // Selection with them (AE: one item makes its comp and opens it).
        let on_new_comp = pointer.is_some_and(|p| new_comp_button.rect.contains(p));
        if on_new_comp
            && let Some(drag) = egui::DragAndDrop::payload::<ItemDrag>(ui.ctx())
            && !crate::actions::comp_items(stage, &drag.0).is_empty()
        {
            crate::drag_feedback::accept(ui.ctx());
            ui.painter().rect_stroke(
                new_comp_button.rect.expand(1.0),
                2.0,
                egui::Stroke::new(2.0, color::ACCENT),
                egui::StrokeKind::Inside,
            );
            if ui.input(|i| i.pointer.primary_released()) {
                crate::actions::new_comp_from_items(cx, &session, &drag.0);
            }
        }
        #[cfg(test)]
        self.comp_rows.clone_from(&comp_rows);
        let alt = ui.input(|i| i.modifiers.alt);
        // Onto a comp: they become its layers (AE). A comp does not go into itself, nor into
        // one that is in it.
        let onto_comp = pointer
            .filter(|p| panel_rect.contains(*p) && !on_new_comp && !on_new_folder)
            .and_then(|p| comp_rows.iter().find(|(r, _)| r.contains(p)));
        // (Nothing happens there with Alt/Option.)
        if let Some((row, comp)) = onto_comp
            && !alt
            && let Some(drag) = egui::DragAndDrop::payload::<ItemDrag>(ui.ctx())
            && !drag.layer_items(stage, comp).is_empty()
        {
            crate::drag_feedback::accept(ui.ctx());
            ui.painter().rect_stroke(
                row.shrink(1.0),
                2.0,
                egui::Stroke::new(2.0, color::ACCENT),
                egui::StrokeKind::Inside,
            );
            if ui.input(|i| i.pointer.primary_released()) {
                drag.add_to(cx, &session, comp, DropPlacement::Item);
            }
        }
        // One item with Alt/Option on footage or a solid: every layer of that shows the dragged
        // one instead, which is selected then; both stay in the project (AE 26.2.1).
        #[cfg(test)]
        self.footage_rows.clone_from(&footage_rows);
        let onto_footage = pointer
            .filter(|p| alt && panel_rect.contains(*p) && !on_new_comp && !on_new_folder)
            .and_then(|p| footage_rows.iter().find(|(r, _)| r.contains(p)));
        if let Some((row, old)) = onto_footage
            && let Some(drag) = egui::DragAndDrop::payload::<ItemDrag>(ui.ctx())
            && let [new] = &drag.0[..]
            && new != old
            && bae_motion::replace_source::kind_for_item(stage, new).is_some()
        {
            crate::drag_feedback::accept(ui.ctx());
            ui.painter().rect_stroke(
                row.shrink(1.0),
                2.0,
                egui::Stroke::new(2.0, color::ACCENT),
                egui::StrokeKind::Inside,
            );
            if ui.input(|i| i.pointer.primary_released()) {
                cx.invoke_with("item.replace_usage", json!({"item": old, "source": new}));
                session.lock().selected_items = vec![new.clone()];
            }
        }
        // Project items dragged onto a folder go into it (the folder lights
        // up); onto the rest of the panel, to the top of the project (AE).
        if let Some(drag) = egui::DragAndDrop::payload::<ItemDrag>(ui.ctx())
            && let Some(p) = pointer.filter(|p| {
                panel_rect.contains(*p)
                    && !on_new_comp
                    && !on_new_folder
                    && onto_comp.is_none()
                    && onto_footage.is_none()
            })
        {
            let target = folder_at(p);
            let folder = target
                .map(|(_, f)| f.clone())
                .or_else(|| self.current_folder());
            let parent = folder.clone().unwrap_or_else(PrimPath::root);
            let into_itself = |item: &PrimPath| {
                folder
                    .as_ref()
                    .is_some_and(|f| f == item || f.ancestors().any(|a| a == *item))
            };
            let moves = !drag.0.iter().any(into_itself)
                && drag
                    .0
                    .iter()
                    .any(|item| item.parent().as_ref() != Some(&parent));
            if moves {
                crate::drag_feedback::accept(ui.ctx());
                light_up(target.map_or(panel_rect, |(r, _)| *r));
                if ui.input(|i| i.pointer.primary_released()) {
                    cx.invoke_with("item.move", json!({"items": drag.0, "folder": folder}));
                }
            }
        }
        // Enter renames the selected item (AE) — unless a focused widget, e.g. a
        // button in another panel, took the Enter.
        if cx.focused
            && !rename_finished
            && self.rename.is_none()
            && bae_ui::panel_key_pressed(ui, egui::Key::Enter)
            && let Some(p) = &selected_first
        {
            self.rename = Some((p.clone(), query::display_name_of(stage, p)));
        }
        session.lock().closed_folders.clone_from(&self.collapsed);
    }

    fn on_action(&mut self, action: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        let session = common::session(cx.resources);
        // Edit ▸ Find (Ctrl+F): the search field.
        if action.id == "motion.file.find" {
            self.focus_search = true;
            return true;
        }
        // File ▸ Close here is Close Project (AE), which asks first about what is not saved.
        if action.id == bae_ui::action::ids::CLOSE_PANEL {
            cx.invoke(bae_ui::action::ids::CLOSE_PROJECT);
            return true;
        }
        use crate::render_queue::keys;
        if action.id == crate::actions::ids::NEW_COMP
            && let Some(folder) = self.current_folder()
        {
            let selected = session
                .lock()
                .selected_items
                .first()
                .cloned()
                .filter(|item| item_kind(cx.stage, item) == Some(ItemKind::Folder));
            common::new_comp(cx, &session, Some(selected.as_ref().unwrap_or(&folder)));
            return true;
        }
        if action.id == crate::actions::ids::NEW_FOLDER && self.grid.enabled {
            crate::actions::new_folder_in(cx, &session, self.current_folder());
            return true;
        }
        let horizontal = matches!(action.id.as_str(), keys::TWIRL_OPEN | keys::TWIRL_CLOSED);
        if matches!(
            action.id.as_str(),
            keys::SELECT_NEXT | keys::SELECT_PREVIOUS
        ) || (horizontal && self.grid.enabled)
        {
            self.collapsed.clone_from(&session.lock().closed_folders);
            let effects = crate::effects::registries(cx.resources);
            let rows = self.shown_items(cx.stage, effects.as_ref());
            let down = matches!(action.id.as_str(), keys::SELECT_NEXT | keys::TWIRL_OPEN);
            let stride = if self.grid.enabled && !horizontal {
                self.grid.columns.max(1)
            } else {
                1
            };
            let add = action.params["add"].as_bool() == Some(true);
            let mut s = session.lock();
            if let Some(seen) = self
                .picks
                .step_by(&mut s.selected_items, &rows, down, add, stride)
            {
                self.scroll_to = Some(seen);
            }
            return true;
        }
        if matches!(
            action.id.as_str(),
            crate::render_queue::keys::TWIRL_OPEN | crate::render_queue::keys::TWIRL_CLOSED
        ) {
            let open = action.id == crate::render_queue::keys::TWIRL_OPEN;
            let mut s = session.lock();
            self.collapsed.clone_from(&s.closed_folders);
            for item in &s.selected_items {
                if item_kind(cx.stage, item) == Some(ItemKind::Folder) {
                    if open {
                        Arc::make_mut(&mut self.collapsed).remove(item);
                    } else {
                        Arc::make_mut(&mut self.collapsed).insert(item.clone());
                    }
                }
            }
            s.closed_folders.clone_from(&self.collapsed);
            return true;
        }
        // Numpad Enter (AE: Open Footage Item in Footage Panel): the selected
        // composition, footage or solid opens as a double-click opens it.
        if action.id == crate::actions::ids::OPEN_ITEM {
            let item =
                session
                    .lock()
                    .selected_items
                    .iter()
                    .find_map(|i| match item_kind(cx.stage, i) {
                        Some(k @ (ItemKind::Comp | ItemKind::Footage | ItemKind::Solid)) => {
                            Some((i.clone(), k))
                        }
                        _ => None,
                    });
            match item {
                Some((comp, ItemKind::Comp)) => {
                    session.lock().open_comp(&comp);
                    cx.open_panel("timeline");
                    cx.open_panel("composition");
                }
                Some((footage, _)) => {
                    session.lock().footage_view = Some(footage);
                    cx.open_panel("footage");
                }
                None => {}
            }
            return true;
        }
        let clear = action.id == crate::actions::ids::CLEAR_WITHOUT_WARNING;
        if clear || action.id == crate::actions::ids::DELETE {
            let items = session.lock().selected_items.clone();
            crate::dialogs::delete_items::delete(cx, items, !clear);
            return true;
        }
        let stage = cx.stage;
        let effects = crate::effects::registries(cx.resources);
        // Select All: in closed folders, too, but only what a search shows (AE).
        let all = || {
            if !self.grid.enabled && self.search.trim().is_empty() {
                bae_motion::items::items(stage)
            } else {
                self.shown_items(stage, effects.as_ref())
            }
        };
        crate::item_keys::run(action, cx, &session, all)
            || crate::actions::handle(action, cx, &session)
    }
}

fn describe(stage: &Stage, path: &PrimPath, kind: ItemKind) -> (String, String, String) {
    match kind {
        ItemKind::Folder => (tr("Folder").to_owned(), String::new(), String::new()),
        ItemKind::Comp => match query::comp_info(stage, path) {
            Some(info) => (
                tr("Composition").to_owned(),
                format!("{} × {}", info.width, info.height),
                format!("Δ {}", common::duration_code(&info, info.duration)),
            ),
            None => (tr("Composition").to_owned(), String::new(), String::new()),
        },
        ItemKind::Solid | ItemKind::Footage => {
            let v = stage.prim(path);
            let num = |a: &str| {
                v.as_ref()
                    .and_then(|v| query::static_value(v, a))
                    .and_then(|v| v.as_f64())
            };
            let size = match (num("width"), num("height")) {
                (Some(w), Some(h)) => format!("{w} × {h}"),
                _ => String::new(),
            };
            (
                tr(type_name(stage, path, kind)).to_owned(),
                size,
                String::new(),
            )
        }
    }
}

/// The Type column's text for an item (English, for `tr`).
pub(crate) fn type_name(stage: &Stage, path: &PrimPath, kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Folder => "Folder",
        ItemKind::Comp => "Composition",
        ItemKind::Solid => "Solid",
        ItemKind::Footage => {
            let placeholder = stage
                .prim(path)
                .and_then(|v| query::static_value(&v, "kind"))
                .is_some_and(|k| matches!(k, Value::Enum(k) if k == "placeholder"));
            if placeholder {
                "Placeholder"
            } else {
                "Footage"
            }
        }
    }
}

/// Chinese strings of this module (keys are the English text, see
/// `bae_ui::i18n`).
pub(crate) const ZH: &[(&str, &str)] = &[
    ("Icon View", "图标视图"),
    ("Icon Size", "图标大小"),
    ("Flatten All", "全部摊平"),
    ("{count} items", "{count} 项"),
    ("1 item", "1 项"),
    ("Sort By", "排序依据"),
    (
        "The file is missing. Colour bars are shown instead.",
        "文件缺失，显示为彩条。",
    ),
    (
        "BAE cannot read this file. Colour bars are shown instead.",
        "BAE 无法读取此文件，显示为彩条。",
    ),
    ("Its sound cannot be read.", "声音读不了。"),
    ("Its sound cannot be read: {kind}.", "声音读不了：{kind}。"),
    ("The decoder component can read it.", "装上解码组件就能读。"),
    ("Dolby Digital (AC-3)", "杜比（AC-3）"),
    ("Dolby Digital Plus (E-AC-3)", "杜比（E-AC-3）"),
    ("Apple Lossless (ALAC)", "Apple 无损（ALAC）"),
    // Footer: the project color depth button opens Project Settings.
    // Project panel
    ("Name", "名称"),
    ("Type", "类型"),
    ("Size", "大小"),
    ("Duration", "持续时间"),
    ("Frame Rate", "帧速率"),
    ("Folder", "文件夹"),
    ("Footage", "素材"),
    ("Solid", "纯色"),
    ("Placeholder", "占位符"),
    ("New Composition", "新建合成"),
    ("New Composition...", "新建合成..."),
    ("Animation", "动画"),
    ("Arrange", "排列"),
    ("Edit", "编辑"),
    ("New Folder", "新建文件夹"),
    // Items dragged onto a folder (`item.move`).
    ("Move Items", "移动项目"),
    ("Open in Timeline", "在时间轴内打开"),
    ("Rename", "重命名"),
    ("Delete", "删除"),
    ("Add to Composition", "添加到合成"),
    ("items", "项"),
    ("Comp", "合成"),
    ("Untitled", "未命名"),
    // Project panel menus (AE 26 zh_CN, MenuID 0238 / 0242 / 0244).
    (
        "New Adobe Photoshop File...",
        "新建 Adobe Photoshop 文件...",
    ),
    (
        "New Maxon Cinema 4D File...",
        "新建 Maxon Cinema 4D 文件...",
    ),
    ("Reveal Project in Finder", "在 Finder 中显示项目"),
    ("Reveal Project in Explorer", "在资源管理器中显示项目"),
    #[cfg(not(any(target_os = "macos", windows)))]
    ("Show Project in Folder", "在文件夹中显示项目"),
    ("New Comp from Selection", "基于所选项新建合成"),
    ("Replace with Precomp", "替换为预合成"),
    ("Reveal in Composition", "在合成中显示"),
    ("Solids Folder", "纯色文件夹"),
    ("Thumbnail Transparency Grid", "缩览图透明网格"),
    ("Hide This", "隐藏此项"),
    ("Rename This...", "重命名此项..."),
    ("Columns", "列数"),
    ("Unused", "未使用"),
    ("Used", "已使用"),
    ("Search Filters", "搜索筛选"),
    // The lines beside the thumbnail (AE 26 zh_CN). (The depths, "Mono" and "Stereo": `dialogs/zh.rs`.)
    (", used 1 time", "，使用了 1 次"),
    (", used @0 times", "，使用了 @0 次"),
    (" (Straight)", "（直线）"),
    (" (Premultiplied)", "（预乘）"),
    ("@0 bit", "@0 位"),
    ("@0 channels", "@0 声道"),
];

/// Registers this module's Chinese strings and panel (`MotionUiModule::build`).
pub(crate) fn register(app: &mut bae_app::AppBuilder) {
    bae_ui::i18n::register(ZH);
    crate::register_panel(
        app,
        "project",
        bae_ui::PanelKind::new("Project", |spawn| {
            let mut panel = ProjectPanel::default();
            if let Some(s) = spawn.state {
                panel.columns = serde_json::from_value(s["columns"].clone()).unwrap_or_default();
                panel.order = serde_json::from_value(s["order"].clone()).unwrap_or_default();
                panel.widths = serde_json::from_value(s["widths"].clone()).unwrap_or_default();
                panel.sort = serde_json::from_value(s["sort"].clone()).unwrap_or_default();
                panel.thumbnail_grid = s["thumbnail_grid"].as_bool().unwrap_or_default();
                panel.grid.restore(s);
            }
            Box::new(panel)
        }),
    );
}

#[cfg(test)]
mod search_filter_tests {
    use super::*;
    use bae_app::Resources;
    use bae_model::{AuthorId, CommandRegistry};
    use bae_ui::{Panel, PanelContext, PanelId, PanelRequests};
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

    struct LocalHarness {
        stage: Stage,
        reg: CommandRegistry,
        author: AuthorId,
        resources: Resources,
        ctx: egui::Context,
    }

    impl LocalHarness {
        fn new() -> Self {
            let mut reg = CommandRegistry::with_builtins();
            bae_motion::register_commands(&mut reg);
            let mut resources = Resources::new();
            resources.insert(SharedSession::default());
            let ctx = bae_ui::testing::ctx_with_fonts();
            ctx.enable_accesskit();
            Self {
                stage: Stage::new(),
                reg,
                author: AuthorId::new("user:test").unwrap(),
                resources,
                ctx,
            }
        }

        fn run(&mut self, id: &str, params: serde_json::Value) -> serde_json::Value {
            self.reg
                .execute(&mut self.stage, &self.author, id, params)
                .unwrap_or_else(|e| panic!("{id}: {e}"))
                .output
        }
    }

    fn run_panel(
        h: &LocalHarness,
        panel: &mut ProjectPanel,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        let mut requests = PanelRequests::default();
        let id = PanelId::new("project");
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(420.0, 520.0))),
            events,
            ..Default::default()
        };
        let mut out = h.ctx.run_ui(raw, |ui| {
            let (stage, author, resources) = (&h.stage, &h.author, &h.resources);
            let mut cx = PanelContext::new(&id, "project", stage, author, resources, &mut requests);
            panel.ui(ui, &mut cx);
        });
        out.textures_delta.clear();
        out
    }

    fn node_center(out: &egui::FullOutput, label: &str) -> Option<Pos2> {
        let tree = out.platform_output.accesskit_update.as_ref()?;
        tree.nodes.iter().find_map(|(_, n)| {
            (n.label() == Some(label))
                .then(|| {
                    n.bounds()
                        .map(|b| pos2(((b.x0 + b.x1) * 0.5) as f32, ((b.y0 + b.y1) * 0.5) as f32))
                })
                .flatten()
        })
    }

    #[test]
    fn project_search_filters_used_and_unused_items_live() {
        let mut h = LocalHarness::new();
        let dir = tempfile::tempdir().unwrap();
        let used_file = dir.path().join("used.mov");
        let unused_file = dir.path().join("unused.mov");
        std::fs::write(&used_file, b"a").unwrap();
        std::fs::write(&unused_file, b"b").unwrap();

        let comp = PrimPath::new(
            h.run(
                "comp.create",
                json!({"width": 320, "height": 180, "name": "Main"}),
            )["path"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        let imported = h.run(
            "item.import",
            json!({"files": [{"path": used_file}, {"path": unused_file}]}),
        );
        let used_item = PrimPath::new(imported["items"][0].as_str().unwrap()).unwrap();
        let unused_item = PrimPath::new(imported["items"][1].as_str().unwrap()).unwrap();

        h.run(
            "layer.create",
            json!({"comp": comp, "kind": "footage", "source": used_item}),
        );

        let mut panel = ProjectPanel {
            search: "unused".into(),
            ..Default::default()
        };
        let unused_rows = panel.shown_items(&h.stage, None);
        assert!(unused_rows.contains(&unused_item), "{unused_rows:?}");
        assert!(unused_rows.contains(&comp), "{unused_rows:?}");
        assert!(!unused_rows.contains(&used_item), "{unused_rows:?}");

        panel.search = "Used".into();
        let used_rows = panel.shown_items(&h.stage, None);
        assert!(used_rows.contains(&used_item), "{used_rows:?}");
        assert!(!used_rows.contains(&unused_item), "{used_rows:?}");
        assert!(!used_rows.contains(&comp), "{used_rows:?}");

        // Adding unused_item to the comp updates the filter immediately without stale cache.
        h.run(
            "layer.create",
            json!({"comp": comp, "kind": "footage", "source": unused_item}),
        );
        panel.search = "Unused".into();
        let unused_after = panel.shown_items(&h.stage, None);
        assert!(!unused_after.contains(&unused_item), "{unused_after:?}");
        panel.search = "Used".into();
        let used_after = panel.shown_items(&h.stage, None);
        assert!(used_after.contains(&unused_item), "{used_after:?}");

        // Which items are used is worked out again when a layer comes, goes or shows something
        // else, not on every step of a drag.
        let used = |panel: &mut ProjectPanel, stage: &Stage| {
            // (A row that is not there shows whether the rows were made anew.)
            let mut kept = panel.rows_cache.borrow_mut();
            kept.as_mut().unwrap().rows = Arc::default();
            drop(kept);
            panel.shown_items(stage, None).len()
        };
        let layers = bae_motion::query::comp_layers(&h.stage, &comp);
        // (What changes is only written down from the first look at what is kept.)
        assert_eq!(panel.shown_items(&h.stage, None), used_after);
        let at = json!({"type": "vec3", "value": [1.0, 2.0, 0.0]});
        let moved = json!({"path": layers[0], "attr": "transform:position", "value": at});
        h.run("attr.set", moved);
        assert_eq!(used(&mut panel, &h.stage), 0, "looked at every layer again");
        h.run("layer.delete", json!({"layers": [layers[0]]}));
        assert_eq!(used(&mut panel, &h.stage), 1);
    }

    #[test]
    fn typing_missing_shows_filter_suggestions_and_clicking_applies_filter() {
        let mut h = LocalHarness::new();
        let dir = tempfile::tempdir().unwrap();
        let present = dir.path().join("present.mov");
        let missing = dir.path().join("gone.mov");
        std::fs::write(&present, b"ok").unwrap();
        std::fs::write(&missing, b"gone").unwrap();
        let imported = h.run(
            "item.import",
            json!({"files": [{"path": present}, {"path": missing}]}),
        );
        let present_item = PrimPath::new(imported["items"][0].as_str().unwrap()).unwrap();
        let missing_item = PrimPath::new(imported["items"][1].as_str().unwrap()).unwrap();
        std::fs::remove_file(&missing).unwrap();

        let mut panel = ProjectPanel {
            focus_search: true,
            ..Default::default()
        };
        // Focus the search field and type "missing".
        let _ = run_panel(&h, &mut panel, Vec::new());
        let _ = run_panel(&h, &mut panel, vec![Event::Text("missing".into())]);
        // Settle the foreground popup's layout pass before reading widget bounds.
        let out = run_panel(&h, &mut panel, Vec::new());
        assert_eq!(panel.search, "missing");

        let mf_pos = node_center(&out, MISSING_FOOTAGE).expect("Missing Footage suggestion");
        assert!(node_center(&out, MISSING_FONTS).is_some());
        assert!(node_center(&out, MISSING_EFFECTS).is_some());

        // Clicking "Missing Footage" fills the search field and closes the popup.
        let click = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let _ = run_panel(&h, &mut panel, vec![Event::PointerMoved(mf_pos)]);
        let _ = run_panel(
            &h,
            &mut panel,
            vec![Event::PointerMoved(mf_pos), click(mf_pos, true)],
        );
        let _ = run_panel(
            &h,
            &mut panel,
            vec![Event::PointerMoved(mf_pos), click(mf_pos, false)],
        );
        assert_eq!(panel.search, MISSING_FOOTAGE);
        let after = run_panel(&h, &mut panel, Vec::new());
        assert!(
            node_center(&after, MISSING_FONTS).is_none(),
            "suggestion popup should close once a filter is picked"
        );

        // Wait briefly for FootageStatus background check to report missing file.
        let started = std::time::Instant::now();
        let shown = loop {
            let _ = run_panel(&h, &mut panel, Vec::new());
            let items = panel.shown_items(&h.stage, None);
            if items.contains(&missing_item) {
                break items;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(5),
                "{items:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert!(shown.contains(&missing_item));
        assert!(!shown.contains(&present_item));

        // Clearing search and clicking the search bar's filter icon shows all 5 presets.
        panel.search.clear();
        let cleared = run_panel(&h, &mut panel, Vec::new());
        let icon_pos = node_center(&cleared, "Search Filters").expect("Search Filters button");
        let _ = run_panel(&h, &mut panel, vec![Event::PointerMoved(icon_pos)]);
        let _ = run_panel(
            &h,
            &mut panel,
            vec![Event::PointerMoved(icon_pos), click(icon_pos, true)],
        );
        let _ = run_panel(
            &h,
            &mut panel,
            vec![Event::PointerMoved(icon_pos), click(icon_pos, false)],
        );
        let menu = run_panel(&h, &mut panel, Vec::new());
        for preset in SEARCH_FILTERS {
            assert!(
                node_center(&menu, preset).is_some(),
                "filter menu should list {preset}"
            );
        }
    }
}
