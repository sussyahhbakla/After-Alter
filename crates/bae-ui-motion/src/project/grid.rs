//! Grid layout and drawing. The list and the grid deliver the same item hits to ProjectPanel.
use super::*;
use crate::item_icon::Media;
use crate::thumbnails::{Shown, Thumbnails, cells::CellPictures};
use egui::{Color32, Painter, Response, Vec2};
use std::collections::HashMap;

const MIN: f32 = 80.;
const MAX: f32 = 240.;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Scope(Option<PrimPath>, bool);

type Cover = (usize, Vec<(PrimPath, ItemKind)>);

pub(super) struct Grid {
    pub(super) enabled: bool,
    pub(super) flat: bool,
    pub(super) size: f32,
    pub(super) folder: Option<PrimPath>,
    pub(super) columns: usize,
    project: u64,
    pictures: CellPictures,
    covers: HashMap<PrimPath, Cover>,
    source: (u64, Order, u64),
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            enabled: false,
            flat: false,
            size: 140.,
            folder: None,
            columns: 1,
            project: 0,
            pictures: CellPictures::default(),
            covers: HashMap::new(),
            source: Default::default(),
        }
    }
}

impl Grid {
    pub(super) fn restore(&mut self, s: &serde_json::Value) {
        self.enabled = s["icon_view"].as_bool().unwrap_or_default();
        self.flat = s["flatten"].as_bool().unwrap_or_default();
        if let Some(size) = s["icon_size"].as_f64() {
            self.size = (size as f32).clamp(MIN, MAX);
        }
    }

    pub(super) fn sync(
        &mut self,
        stage: &Stage,
        session: &SharedSession,
        sort: &Order,
        generation: u64,
    ) {
        let project = session.lock().project;
        if self.project != project {
            self.project = project;
            self.folder = None;
            self.covers.clear();
        }
        if !self.enabled {
            return;
        }
        if self
            .folder
            .as_ref()
            .is_some_and(|p| item_kind(stage, p) != Some(ItemKind::Folder))
        {
            self.folder = None;
        }
        let files = if sort.by == "Size" { generation } else { 0 };
        if self.source.0 != stage.revision() || self.source.1 != *sort || self.source.2 != files {
            self.covers.clear();
            self.source = (stage.revision(), sort.clone(), files);
        }
    }

    pub(super) fn scope(&self) -> Option<Scope> {
        self.enabled.then(|| Scope(self.folder.clone(), self.flat))
    }

    pub(super) fn reveal(&mut self, item: &PrimPath) {
        if self.enabled && !self.flat {
            self.folder = item.parent().filter(|p| !p.is_root() && !is_container(p));
        }
    }
}

/// Geometry shared by drawing, hit testing, scrolling and the marquee.
#[derive(Clone, Copy)]
pub(super) struct Tiles {
    pub(super) columns: usize,
    pub(super) pitch: Vec2,
    origin: Pos2,
}

impl Tiles {
    fn new(origin: Pos2, width: f32, size: f32) -> Self {
        let width = (width - 6.).max(1.);
        let columns = ((width / (size + 4.)).floor() as usize).max(1);
        let x = (width / columns as f32).min(MAX + 4.);
        let y = (x - 12.).max(1.) * 9. / 16. + 45.;
        Self {
            columns,
            pitch: vec2(x, y),
            origin: origin + vec2(3., 4.),
        }
    }
    pub(super) fn rect(self, index: usize) -> Rect {
        let offset =
            vec2((index % self.columns) as f32, (index / self.columns) as f32) * self.pitch;
        Rect::from_min_size(self.origin + offset, self.pitch).shrink(2.)
    }
}

pub(super) struct Hit {
    pub(super) i: usize,
    pub(super) resp: Response,
    pub(super) icon_rect: Rect,
    pub(super) name_rect: Rect,
    pub(super) on_nothing: bool,
    pub(super) taken: bool,
}

impl ProjectPanel {
    pub(super) fn current_folder(&self) -> Option<PrimPath> {
        if self.grid.enabled && !self.grid.flat && self.search.trim().is_empty() {
            self.grid.folder.clone()
        } else {
            None
        }
    }

    pub(super) fn enter(&mut self, folder: Option<PrimPath>, session: &SharedSession) {
        self.search.clear();
        self.grid.folder = folder;
        self.grid.flat = false;
        self.marquee = None;
        self.rename = None;
        self.scroll_to = None;
        session.lock().selected_items.clear();
    }

    #[cfg(test)]
    pub(crate) fn measure_icons(&mut self) -> (usize, bool) {
        self.grid.enabled = true;
        (self.grid.pictures.count(), self.grid.pictures.is_waiting())
    }

    fn set_icons(&mut self, ui: &Ui, enabled: bool, cx: &PanelContext<'_>) {
        if self.grid.enabled == enabled {
            return;
        }
        self.grid.enabled = enabled;
        if enabled {
            // An empty frame cancels list work, including any off-screen rows.
            self.row_pictures.end(ui.ctx(), cx, &self.files);
        }
        self.marquee = None;
        let session = common::session(cx.resources);
        let selected = session.lock().selected_items.first().cloned();
        if let Some(item) = selected {
            self.grid.reveal(&item);
            if !enabled {
                // The panel menu may run outside ProjectPanel::ui.
                let mut s = session.lock();
                self.collapsed.clone_from(&s.closed_folders);
                for folder in item.ancestors() {
                    Arc::make_mut(&mut self.collapsed).remove(&folder);
                }
                s.closed_folders.clone_from(&self.collapsed);
            }
            self.scroll_to = Some(item);
        }
        if !enabled && let Some(worker) = cx.resources.get::<Arc<Thumbnails>>() {
            self.grid.pictures.cancel(worker);
        }
    }

    fn flatten_menu(&mut self, ui: &mut Ui, cx: &PanelContext<'_>) {
        if ui
            .selectable_label(self.grid.enabled && self.grid.flat, tr("Flatten All"))
            .clicked()
        {
            let flat = !(self.grid.enabled && self.grid.flat);
            self.set_icons(ui, true, cx);
            self.grid.flat = flat;
            self.marquee = None;
            self.scroll_to = None;
            ui.close();
        }
    }

    pub(super) fn view_menu(&mut self, ui: &mut Ui, cx: &PanelContext<'_>) {
        for (enabled, title) in [(false, "List View"), (true, "Icon View")] {
            if ui
                .selectable_label(self.grid.enabled == enabled, tr(title))
                .clicked()
            {
                self.set_icons(ui, enabled, cx);
                ui.close();
            }
        }
        self.flatten_menu(ui, cx);
        ui.separator();
    }

    pub(super) fn blank_menu(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        self.flatten_menu(ui, cx);
        ui.separator();
        crate::context_menu::show(ui, cx, crate::context_menu::PROJECT_BLANK);
    }

    pub(super) fn edit_name(
        &mut self,
        ui: &mut Ui,
        cx: &mut PanelContext<'_>,
        row: &Row,
        field: Rect,
        name: &str,
    ) -> bool {
        let Some((_, buf)) = &mut self.rename else {
            return false;
        };
        let id = ui.id().with(("rename", row.path.as_str()));
        let Some(result) = common::rename_field(ui, field, buf, id) else {
            return false;
        };
        if let Some(new) = result.filter(|n| !n.trim().is_empty() && n != name) {
            cx.invoke_with(
                "attr.set",
                json!({"path":row.path,"attr":"name","value":{"type":"string","value":new}}),
            );
        }
        self.rename = None;
        true
    }

    pub(super) fn grid_controls(&mut self, ui: &Ui, cx: &PanelContext<'_>, foot: Rect) {
        let x = (foot.right() - 14.).max(foot.left() + 186.);
        let rect = Rect::from_center_size(pos2(x, foot.center().y), vec2(22., 22.));
        let tip = tr(if self.grid.enabled {
            "List View"
        } else {
            "Icon View"
        });
        let resp = ui
            .interact(rect, ui.id().with("project_view"), Sense::click())
            .labeled(egui::WidgetType::Button, tip)
            .on_hover_text(tip);
        if resp.clicked() {
            self.set_icons(ui, !self.grid.enabled, cx);
        }
        if self.grid.enabled || resp.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(1.), 3., color::ROW_SELECTED);
        }
        for i in 0..4 {
            let offset = vec2((i % 2) as f32 - 0.5, (i / 2) as f32 - 0.5) * 7.;
            ui.painter().rect_filled(
                Rect::from_center_size(rect.center() + offset, Vec2::splat(5.)),
                0.5,
                color::ICON,
            );
        }
        let width = (x - foot.left() - 194.).clamp(0., 74.);
        if self.grid.enabled && width >= 26. {
            let bar = Rect::from_center_size(
                pos2(x - 18. - width / 2., rect.center().y),
                vec2(width, 18.),
            );
            let resp = ui
                .interact(bar, ui.id().with("project_size"), Sense::click_and_drag())
                .labeled(egui::WidgetType::Slider, tr("Icon Size"))
                .on_hover_text(tr("Icon Size"));
            let travel = bar.shrink2(vec2(5., 0.));
            if (resp.clicked() || resp.dragged())
                && let Some(at) = resp.interact_pointer_pos()
            {
                self.grid.size = (MIN
                    + (MAX - MIN) * ((at.x - travel.left()) / travel.width()).clamp(0., 1.))
                .round();
            }
            ui.painter()
                .rect_filled(bar.shrink2(vec2(0., 7.5)), 1., color::FIELD);
            let x = travel.left() + travel.width() * (self.grid.size - MIN) / (MAX - MIN);
            ui.painter()
                .circle_filled(pos2(x, bar.center().y), 5.5, color::ICON);
        }
    }

    fn grid_header(&mut self, ui: &mut Ui, stage: &Stage, session: &SharedSession) {
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.), Sense::hover());
        let p = ui.painter();
        for y in [head.top() + 0.5, head.bottom() - 0.5] {
            p.hline(head.x_range(), y, egui::Stroke::new(1., color::FIELD));
        }
        let width = (head.width() * 0.43).min(118.);
        let sort = Rect::from_min_max(pos2(head.right() - width, head.top()), head.max);
        let label = tr(&self.sort.by);
        let resp = ui
            .interact(sort, ui.id().with("icon_sort"), Sense::click())
            .labeled_value(egui::WidgetType::Button, tr("Sort By"), label);
        let text = p.layout_no_wrap(label.to_owned(), theme::small(), color::TEXT);
        let left = (sort.right() - text.size().x - 23.).max(sort.left());
        widgets::clipped_text(
            p,
            pos2(left, sort.center().y),
            label,
            theme::small(),
            color::TEXT,
            (width - 23.).max(0.),
        );
        let c = sort.right_center() - vec2(11., 0.);
        let y = if self.sort.is_descending() { -2.5 } else { 2.5 };
        p.add(egui::Shape::convex_polygon(
            vec![c + vec2(-4., y), c + vec2(4., y), c - vec2(0., y)],
            color::ICON,
            egui::Stroke::NONE,
        ));
        common::popup_menu(&resp, &mut |ui| {
            for col in COLUMNS {
                if ui
                    .selectable_label(self.sort.by == col.title, tr(col.title))
                    .clicked()
                {
                    self.sort.click(col.title);
                    ui.close();
                }
            }
        });
        let mut path = vec![(None, tr("Project").to_owned())];
        if !self.search.trim().is_empty() {
            path.push((None, self.search.clone()));
        } else if self.grid.flat {
            path.push((None, tr("Flatten All").to_owned()));
        } else if let Some(folder) = self.grid.folder.clone() {
            let mut parents: Vec<_> = folder
                .ancestors()
                .filter(|p| !p.is_root() && !is_container(p))
                .collect();
            parents.reverse();
            parents.push(folder);
            for item in parents {
                path.push((Some(item.clone()), query::display_name_of(stage, &item)));
            }
        }
        let mut x = head.left() + 6.;
        let mut go = None;
        for (i, (folder, name)) in path.iter().enumerate() {
            let last = i + 1 == path.len();
            let space = (left - x - 5.).max(0.);
            let width = (p
                .layout_no_wrap(name.clone(), theme::small(), color::TEXT)
                .size()
                .x
                + 4.)
                .min(if last {
                    space
                } else {
                    (space * 0.52 - 9.).max(0.)
                });
            if width < 4. {
                continue;
            }
            let r = Rect::from_min_size(pos2(x, head.top()), vec2(width, head.height()));
            let resp = ui
                .interact(r, ui.id().with(("crumb", i)), Sense::click())
                .labeled(egui::WidgetType::Button, name)
                .on_hover_text(name);
            let ink = if resp.hovered() {
                color::ACCENT
            } else {
                color::TEXT
            };
            widgets::clipped_text(p, r.left_center(), name, theme::small(), ink, width);
            if resp.clicked() && !last {
                go = Some(folder.clone());
            }
            x += width;
            if !last {
                icons::paint(
                    p,
                    Rect::from_center_size(pos2(x + 5., head.center().y), Vec2::splat(10.)),
                    Icon::ChevronRight,
                    color::ICON_DIM,
                );
                x += 12.;
            }
        }
        if let Some(folder) = go {
            self.enter(folder, session);
        }
    }

    pub(super) fn grid_ui(
        &mut self,
        ui: &mut Ui,
        cx: &mut PanelContext<'_>,
        rows: &[Row],
        previews: bool,
        hits: &mut Vec<Hit>,
        finished: &mut bool,
    ) {
        let session = common::session(cx.resources);
        self.grid_header(ui, cx.stage, &session);
        let height = (ui.available_height() - 25. - ui.spacing().item_spacing.y).max(1.);
        if ui.rect_contains_pointer(ui.available_rect_before_wrap()) {
            let wheel = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel {
                            delta, modifiers, ..
                        } if modifiers.command || modifiers.ctrl => Some(delta.y),
                        _ => None,
                    })
                    .sum::<f32>()
            });
            if wheel != 0. {
                self.grid.size = (self.grid.size + wheel.signum() * 12.).clamp(MIN, MAX);
            }
        }
        let people = crate::presence::others(cx.resources);
        if !previews && let Some(worker) = cx.resources.get::<Arc<Thumbnails>>() {
            self.grid.pictures.cancel(worker);
        }
        egui::ScrollArea::vertical()
            .id_salt(("project_grid", self.grid.scope(), self.search.as_str()))
            .max_height(height)
            .auto_shrink([false, false])
            .show_viewport(ui, |ui, viewport| {
                let top = ui.cursor().min;
                let tiles = Tiles::new(top, ui.available_width(), self.grid.size);
                self.grid.columns = tiles.columns;
                let lines = rows.len().div_ceil(tiles.columns);
                let area = Rect::from_min_size(
                    top,
                    vec2(
                        ui.available_width(),
                        (lines as f32 * tiles.pitch.y + 8.).max(height - 1.),
                    ),
                );
                ui.set_min_size(area.size());
                let list = List {
                    top: tiles.origin,
                    names: 0.,
                    room: 0.,
                    tiles: Some(tiles),
                };
                let blank = ui
                    .interact(area, ui.id().with("blank"), Sense::click_and_drag())
                    .labeled(egui::WidgetType::Other, tr("Project Items"));
                click_on_nothing(ui, cx, &session, &blank);
                if blank.drag_started_by(egui::PointerButton::Primary) {
                    self.begin_marquee(ui, &session, &list);
                }
                common::context_menu(&blank, &mut |ui| self.blank_menu(ui, cx));
                if let Some(path) = self.scroll_to.take()
                    && let Some(i) = rows.iter().position(|row| row.path == path)
                {
                    ui.scroll_to_rect(tiles.rect(i), Some(egui::Align::Center));
                }
                if previews {
                    self.grid.pictures.begin(
                        ui.ctx(),
                        cx,
                        (tiles.pitch.x - 12.) * ui.ctx().pixels_per_point(),
                    );
                }
                let start = ((viewport.min.y - 4.) / tiles.pitch.y).floor().max(0.) as usize
                    * tiles.columns;
                let end = ((viewport.max.y / tiles.pitch.y).ceil() as usize * tiles.columns)
                    .min(rows.len());
                for (i, row) in rows.iter().enumerate().take(end).skip(start) {
                    let rect = tiles.rect(i);
                    let visible = rect.intersect(ui.clip_rect());
                    if !visible.is_positive() || rect.width() < 12. {
                        continue;
                    }
                    let name = query::display_name_of(cx.stage, &row.path);
                    let selected = session.lock().selected_items.contains(&row.path);
                    let resp = ui
                        .interact(
                            visible,
                            ui.make_persistent_id(("project_icon", row.path.as_str())),
                            Sense::click_and_drag(),
                        )
                        .labeled_toggle(egui::WidgetType::SelectableLabel, &name, selected);
                    if selected || resp.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            3.,
                            if selected {
                                color::ROW_SELECTED
                            } else {
                                color::FIELD_BORDER
                            },
                        );
                    }
                    let inner = rect.shrink(4.);
                    let icon_rect = Rect::from_min_size(
                        inner.min,
                        vec2(inner.width(), inner.width() * 9. / 16.),
                    );
                    let name_rect =
                        Rect::from_min_max(pos2(inner.left(), icon_rect.bottom() + 3.), inner.max);
                    let pointer = resp.hover_pos().filter(|pos| icon_rect.contains(*pos));
                    let at = pointer.map(|pos| (pos.x - icon_rect.left()) / icon_rect.width());
                    let p = ui.painter();
                    p.rect_filled(icon_rect, 0., color::FIELD);
                    if let Some(item) = cx.stage.prim(&row.path) {
                        if row.kind == ItemKind::Folder && previews {
                            self.folder_cover(p, cx, &row.path, icon_rect);
                        } else {
                            self.preview(p, cx, &item, row.kind, icon_rect, previews.then_some(at));
                        }
                        icons::swatch(
                            p,
                            icon_rect.min + vec2(8., 8.),
                            9.,
                            theme::label_color(label_of(&item)),
                        );
                    }
                    crate::presence::dots(
                        p,
                        icon_rect.right_top() + vec2(-6., 7.),
                        &people,
                        &row.path,
                    );
                    if self
                        .rename
                        .as_ref()
                        .is_some_and(|(path, _)| *path == row.path)
                    {
                        let field =
                            Rect::from_min_size(name_rect.min, vec2(name_rect.width(), 18.));
                        *finished |= self.edit_name(ui, cx, row, field, &name);
                    } else {
                        let missing = self.unavailable.get(&row.path);
                        let clipped = caption(p, name_rect, &name, selected, missing.is_some());
                        if resp.hovered()
                            && (missing.is_some()
                                || clipped
                                || self.grid.flat
                                || !self.search.is_empty())
                        {
                            let mut text = place_of(cx.stage, &row.path);
                            if let Some(why) = missing {
                                text.push('\n');
                                text.push_str(&why.describe());
                            }
                            resp.clone().on_hover_text(text);
                        }
                    }
                    hits.push(Hit {
                        i,
                        resp,
                        icon_rect,
                        name_rect,
                        on_nothing: false,
                        taken: true,
                    });
                }
                if previews {
                    self.grid.pictures.end(ui.ctx(), cx, &self.files);
                }
                self.draw_marquee(ui, &session, rows, &list);
            });
    }

    fn folder_cover(&mut self, p: &Painter, cx: &PanelContext<'_>, folder: &PrimPath, r: Rect) {
        let (count, children) = self.grid.covers.remove(folder).unwrap_or_else(|| {
            let children = self.sorted(cx.stage, folder);
            (children.len(), children.into_iter().take(4).collect())
        });
        let cover = Rect::from_center_size(r.center(), r.size() * vec2(0.78, 0.84));
        let tab = Rect::from_min_size(cover.min, cover.size() * vec2(0.36, 0.18));
        let body = Rect::from_min_max(cover.min + vec2(0., cover.height() * 0.12), cover.max);
        p.rect_filled(tab, 2., color::ICON_DIM);
        p.rect_filled(body, 3., color::ICON_DIM);
        let inside = body.shrink((r.width() * 0.032).clamp(1., 5.));
        let half = inside.size() / 2.;
        for (i, (path, kind)) in children.iter().enumerate() {
            if let Some(item) = cx.stage.prim(path) {
                let offset = vec2((i % 2) as f32, (i / 2) as f32) * half;
                let rect = Rect::from_min_size(inside.min + offset, half).shrink(1.);
                if !rect.is_positive() {
                    continue;
                }
                p.rect_filled(rect, 0., color::FIELD);
                self.preview(p, cx, &item, *kind, rect, Some(None));
            }
        }
        let label = if count == 1 {
            tr("1 item").to_owned()
        } else {
            tr("{count} items").replace("{count}", &count.to_string())
        };
        badge(p, r, &label, false);
        self.grid.covers.insert(folder.clone(), (count, children));
    }

    /// The outer option enables previews. An inner value gives the hovered fraction of a video.
    fn preview(
        &mut self,
        p: &Painter,
        cx: &PanelContext<'_>,
        item: &bae_model::PrimView<'_>,
        kind: ItemKind,
        r: Rect,
        hover: Option<Option<f32>>,
    ) {
        let path = item.path();
        let media = Media::of(item);
        let show_tag = r.width() > 55.;
        let missing = self.unavailable.contains_key(path);
        let at = hover
            .flatten()
            .filter(|_| media == Media::Video && !missing && kind == ItemKind::Footage);
        let pic = &mut self.grid.pictures;
        let moment = at
            .and_then(|at| pic.moment(path, at))
            .cloned()
            .map(Shown::Image);
        let image = if missing || hover.is_none() {
            None
        } else {
            pic.picture(cx, item, kind, &self.files)
        };
        let fit = |size: Vec2| {
            Rect::from_center_size(
                r.center(),
                size * (r.width() / size.x).min(r.height() / size.y),
            )
        };
        match moment.as_ref().or(image) {
            _ if missing => crate::footage_status::paint_icon(p, r),
            Some(Shown::Image(tex)) => {
                let aspect = item
                    .value("pixel_aspect")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.) as f32;
                let inside = fit(tex.size_vec2() * vec2(aspect.max(0.01), 1.));
                crate::viewer::checkerboard(p, inside, cx.resources);
                p.image(
                    tex.id(),
                    inside,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            Some(Shown::Sound(peaks)) => sound(p, r, peaks),
            None => {
                if let Media::Solid(fill) = media
                    && kind == ItemKind::Solid
                    && hover.is_some()
                {
                    let (w, h) = item_size(cx.stage, path).unwrap_or((1., 1.));
                    p.rect_filled(fit(vec2(w.max(1.) as f32, h.max(1.) as f32)), 0., fill);
                } else {
                    paint_kind(
                        p,
                        Rect::from_center_size(r.center(), Vec2::splat(r.height().min(24.))),
                        cx.stage,
                        path,
                        kind,
                    );
                }
            }
        }
        if !show_tag {
            return;
        }
        if kind == ItemKind::Comp {
            let tag = Rect::from_min_size(r.left_bottom() + vec2(3., -18.), vec2(18., 15.));
            p.rect_filled(tag, 2., Color32::from_black_alpha(170));
            icons::paint(p, tag.shrink(1.), Icon::Composition, Color32::WHITE);
        }
        if let Some(at) = at {
            p.vline(
                r.left() + at * r.width(),
                r.y_range(),
                egui::Stroke::new(1., color::ACCENT),
            );
        }
        if (kind == ItemKind::Comp
            || matches!(media, Media::Video | Media::Sound | Media::Sequence))
            && let Some(t) = Times::of(cx.stage, item).duration
        {
            let seconds = (t.as_seconds() * f64::from(at.unwrap_or(1.)))
                .round()
                .max(0.) as u64;
            badge(
                p,
                r,
                &format!("{}:{:02}", seconds / 60, seconds % 60),
                at.is_some(),
            );
        }
    }
}

fn caption(p: &Painter, r: Rect, name: &str, selected: bool, italics: bool) -> bool {
    let ink = if selected {
        color::NAME_TEXT
    } else {
        color::TEXT
    };
    let format = egui::TextFormat {
        italics,
        ..egui::TextFormat::simple(theme::small(), ink)
    };
    let mut job = egui::text::LayoutJob::single_section(name.to_owned(), format);
    job.halign = egui::Align::Center;
    job.wrap.max_width = (r.width() - 4.).max(1.);
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let text = p.layout_job(job);
    let at = r.center_top() + vec2(0., 1.);
    if selected {
        p.rect_filled(
            text.rect.translate(at.to_vec2()).expand2(vec2(2., 1.)),
            2.,
            color::NAME_FIELD,
        );
    }
    let clipped = text.elided;
    p.galley(at, text, ink);
    clipped
}

fn badge(p: &Painter, r: Rect, text: &str, active: bool) {
    let galley = p.layout_no_wrap(text.to_owned(), theme::small(), Color32::WHITE);
    let pos = r.right_bottom() - galley.size() - vec2(6., 4.);
    let bg = if active {
        color::ACCENT
    } else {
        Color32::from_black_alpha(170)
    };
    p.rect_filled(
        Rect::from_min_size(pos, galley.size()).expand2(vec2(3., 1.)),
        2.,
        bg,
    );
    p.galley(pos, galley, Color32::WHITE);
}
