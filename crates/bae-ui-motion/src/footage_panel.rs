//! Window ▸ Footage: AE's Footage panel, a viewer of one footage item at its
//! own size and time (double-click footage in the Project panel). The frame is
//! drawn by the compositor like a layer would be (same decoders and caches):
//! a one-layer comp the size of the footage, published as a GPU texture. Movies
//! and sequences get AE's time ruler and current time below the image.
//! Spacebar with the panel focused plays the footage here, with its own sound
//! (AE: the preview plays in the focused viewer).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bae_gpu::GpuContext;
use bae_gpu::viewport::{ViewportTextureId, ViewportTextureRegistry};
use bae_gpu::wgpu;
use bae_model::{FrameRate, PrimPath, Stage, Time, TimeRange, Value};
use bae_render::{
    FootageRef, LayerContent, OutputAlpha, RenderComp, RenderLayer, RenderPurpose, RenderRequest,
    Renderer, RendererConfig,
};
use bae_ui::Accessible as _;
use bae_ui::theme::{self, color};
use bae_ui::{Invocation, Panel, PanelContext, PanelKind, TabInfo, tr};
use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::common;
use crate::session::SharedSession;

/// Height of the time ruler, of the row with the in and out point, and of the bottom bar.
const RULER: f32 = 22.0;
const EDIT: f32 = 24.0;
const BAR: f32 = 24.0;

/// What the panel knows about the footage it shows.
#[derive(Clone, Debug, PartialEq)]
struct Footage {
    asset: PrimPath,
    name: String,
    kind: String,
    size: [u32; 2],
    frame_rate: Option<FrameRate>,
    duration: Option<Time>,
    marks: (Time, Time),
    start_frame: u64,
    drop_frame: bool,
}

impl Footage {
    fn of(stage: &Stage, asset: &PrimPath) -> Option<Footage> {
        let view = stage.prim(asset)?;
        let get = |attr: &str| bae_motion::query::static_value(&view, attr);
        let kind = match get("kind") {
            Some(Value::String(s) | Value::Enum(s)) => s,
            _ => "footage".into(),
        };
        if !matches!(kind.as_str(), "footage" | "sequence" | "solid" | "data") {
            return None;
        }
        let dim = |attr: &str| get(attr).and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u32;
        let duration = bae_model::asset::item_duration(&view);
        Some(Footage {
            asset: asset.clone(),
            name: bae_motion::query::display_name_of(stage, asset),
            size: [dim("width"), dim("height")],
            frame_rate: match get("frame_rate") {
                Some(Value::FrameRate(r)) => Some(r),
                Some(v) => v.as_f64().filter(|f| *f > 0.0).map(FrameRate::from_fps),
                None => None,
            },
            duration,
            marks: bae_motion::query::footage_range(stage, asset, duration.unwrap_or(Time::ZERO)),
            start_frame: match get("timecode:start_frame") {
                Some(Value::Int(n)) => n.max(0) as u64,
                _ => 0,
            },
            drop_frame: get("timecode:drop_frame")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            kind,
        })
    }

    /// A solid's color (AE shows solids in the Footage panel too).
    fn solid_color(&self, stage: &Stage) -> Option<[f32; 4]> {
        (self.kind == "solid")
            .then(|| bae_motion::solid::solid_info(stage, &self.asset))
            .flatten()
            .map(|s| s.color.map(|v| v as f32))
    }

    /// A comp of its size with nothing but it at `time`, read from `file`.
    fn picture(&self, stage: &Stage, time: Time, file: Option<PathBuf>) -> Option<RenderComp> {
        let view = stage.prim(&self.asset)?;
        let [w, h] = self.size;
        let mut comp = RenderComp::new(self.asset.clone(), w.max(1), h.max(1));
        let content = match self.solid_color(stage) {
            Some(color) => LayerContent::Solid {
                color,
                width: w.max(1),
                height: h.max(1),
            },
            None => LayerContent::Footage(FootageRef {
                asset: self.asset.clone(),
                name: bae_render::input::item_name(&view),
                file_revision: bae_model::asset::file_revision(&view),

                psd_layer: bae_model::psd::LayerImage::from_asset(&view),
                file,
                size: (w > 0 && h > 0).then_some([w, h]),
                source_time: bae_model::asset::picture_time(&view, time),
                alphabetical: view
                    .value("sequence:pattern")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| s.starts_with("*.")),
                range: bae_model::asset::sequence_range(&view),
                sequence: (self.kind == "sequence").then(|| self.rate()),
                // The footage panel shows source frames as they are.
                blend: None,
                pass: bae_render::input::InPass::of(&view, time),
                proxy_of: None,
                color: bae_render::input::FootageColor::of(stage, &self.asset),
            }),
        };
        let mut layer = RenderLayer::new(self.asset.clone(), content);
        layer.resolve_photoshop_mask(stage);
        if let Ok(path) = self.asset.child(bae_model::layer_styles::PRIM)
            && let Some(style) = stage.prim(&path)
        {
            let params = style
                .attr_names()
                .into_iter()
                .filter_map(|key| {
                    Some((bae_model::effect::param_id(key)?, style.value(key)?.clone()))
                })
                .collect();
            layer.effects.push(bae_render::RenderEffect {
                path: path.clone(),
                effect: bae_model::layer_styles::RENDER_ID.into(),
                enabled: true,
                params,
            });
        }
        comp.layers.push(layer);
        Some(comp)
    }

    /// A movie or sequence (has a time ruler).
    fn timed(&self) -> bool {
        self.duration.is_some_and(|d| d > Time::ZERO)
    }

    fn rate(&self) -> FrameRate {
        self.frame_rate.unwrap_or(FrameRate::FPS_30)
    }

    /// As AE and the rest of BAE write it, 0:00:00:00, drop frame 0;00;00;00; counted from
    /// frame `start`.
    fn timecode(&self, t: Time, start: u64) -> String {
        let rate = self.rate();
        let frame = start.saturating_add(rate.time_to_frame(t).max(0) as u64);
        bae_ui::widgets::TimeFormat::timecode_drop(rate.as_f64(), self.drop_frame)
            .format(i64::try_from(frame).unwrap_or(i64::MAX))
    }
}

/// A comp of the footage `asset`'s size with nothing but it at `time`, read from `file`.
pub(crate) fn picture(
    stage: &Stage,
    asset: &PrimPath,
    time: Time,
    file: Option<PathBuf>,
) -> Option<RenderComp> {
    Footage::of(stage, asset)?.picture(stage, time, file)
}

/// The renderer and the published frame.
struct Gpu {
    gpu: Arc<GpuContext>,
    registry: Arc<ViewportTextureRegistry>,
    id: ViewportTextureId,
    renderer: Renderer,
    /// What the published frame was drawn from, the last of it
    /// [`bae_gpu::stopped_submissions`].
    last: Option<(PrimPath, Time, u64, u64, u64)>,
}

impl Gpu {
    fn new(gpu: Arc<GpuContext>, registry: Arc<ViewportTextureRegistry>) -> Self {
        let id = registry.create("footage viewer");
        let renderer = Renderer::with_config(
            gpu.clone(),
            RendererConfig {
                frame_cache_bytes: 128 << 20,
                pool_idle_bytes: 32 << 20,
                layer_cache: false,
                batch: false,
            },
        );
        Gpu {
            gpu,
            registry,
            id,
            renderer,
            last: None,
        }
    }

    /// The frame of `footage` at `time` (rendered when it changed); its egui handle.
    fn frame(
        &mut self,
        stage: &Stage,
        footage: &Footage,
        time: Time,
        snapshot: &crate::footage_status::Snapshot,
    ) -> Option<u64> {
        if self
            .last
            .as_ref()
            .is_none_or(|key| key.3 != snapshot.generation)
        {
            self.renderer.refresh_preview_footage();
        }
        let key = (
            footage.asset.clone(),
            time,
            stage.revision(),
            snapshot.generation,
            bae_gpu::stopped_submissions(),
        );
        if self.last.as_ref() != Some(&key) {
            let file = snapshot.files.get(&footage.asset).cloned();
            let comp = footage.picture(stage, time, file)?;
            let request = RenderRequest {
                purpose: RenderPurpose::Preview,
                ..RenderRequest::full()
            };
            let frame = self
                .renderer
                .render_frame_with(&comp, &request, None)
                .ok()?;
            if frame.incomplete {
                return None;
            }
            let target = self
                .renderer
                .output_texture(&frame, OutputAlpha::Premultiplied, None);
            self.registry
                .publish(self.id, target.view().texture(), wgpu::FilterMode::Linear)
                .ok()?;
            self.last = Some(key);
        }
        self.registry.display_handle(self.id)
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.registry.remove(self.id);
    }
}

/// Registers the panel (`MotionUiModule::build`).
pub(crate) fn register(app: &mut bae_app::AppBuilder) {
    bae_ui::i18n::register(ZH);
    crate::register_panel(
        app,
        "footage",
        PanelKind::new("Footage", |spawn| {
            Box::new(FootagePanel {
                display: spawn
                    .state
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default(),
                ..Default::default()
            })
        }),
    );
}

/// The Footage panel.
#[derive(Default)]
pub struct FootagePanel {
    gpu: Option<Gpu>,
    display: crate::source_view_menu::SourceView,
    /// Time inside the footage.
    time: Time,
    /// The footage the time belongs to.
    shown: Option<PrimPath>,
    /// Playing here (Spacebar with the panel focused).
    playing: Option<Playing>,
    /// The in or the out point is dragged in the ruler, or both.
    marks: Option<MarksDrag>,
    /// The buttons under the ruler, where they were drawn.
    #[cfg(test)]
    pub(crate) buttons: Vec<Rect>,
    /// Rulers, guides and their drags (Choose Grid and Guide Options).
    rulers: crate::viewer::guides::Rulers,
    /// AE's viewer lock: the footage a locked panel keeps showing.
    locked: bool,
    pinned: Option<PrimPath>,
}

/// What of the ruler's colored part is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    In,
    Out,
    All,
    /// Nothing any more, until it is let go: Esc.
    GivenBack,
}

/// A drag of it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MarksDrag {
    part: Part,
    /// Where it was taken.
    from: Time,
    /// The in and out point that gives.
    marks: (Time, Time),
}

/// Where the times of the footage are on the ruler.
struct RulerAxis {
    left: f32,
    per_point: f64,
    rate: FrameRate,
    duration: Time,
    /// The last frame's.
    last: Time,
}

impl RulerAxis {
    fn new(r: Rect, f: &Footage) -> Self {
        let duration = f.duration.unwrap_or(Time::ZERO);
        let rate = f.rate();
        let width = f64::from((r.width() - 20.0).max(1.0));
        RulerAxis {
            left: r.left() + 10.0,
            per_point: (duration.0 as f64 / width).max(1.0),
            rate,
            duration,
            last: rate.frame_to_time(rate.time_to_frame(duration).max(1) - 1),
        }
    }

    fn x(&self, t: Time) -> f32 {
        self.left + (t.0 as f64 / self.per_point) as f32
    }

    /// The beginning of the frame nearest to `x`.
    fn at(&self, x: f32) -> Time {
        let t = f64::from(x - self.left) * self.per_point;
        let frame = t / self.rate.frame_to_time(1).0.max(1) as f64;
        let t = self.rate.frame_to_time(frame.round() as i64);
        t.clamp(Time::ZERO, self.duration)
    }

    fn is_whole(&self, marks: (Time, Time)) -> bool {
        marks.0 <= Time::ZERO && marks.1 >= self.duration
    }
}

struct Playing {
    /// When it was at `from`, by its clock.
    started: Instant,
    /// How much of its sound was heard, and when that was new.
    heard: (Duration, Instant),
    from: Time,
    range: TimeRange,
    repeat: bool,
}

/// Longest that the picture waits for its sound: at the beginning, and when that stops.
const SOUND_MAX: Duration = Duration::from_secs(3);
const STALLED: Duration = Duration::from_millis(300);

impl Playing {
    fn new(now: Instant, from: Time, range: TimeRange, repeat: bool) -> Self {
        Self {
            started: now,
            heard: (Duration::ZERO, now),
            from,
            range,
            repeat,
        }
    }

    /// The picture is where its sound is, of which `heard` was heard: what is played now is heard
    /// later, through a wireless headset by a fraction of a second. Without any, and when that
    /// ends or stops, it goes on by the clock.
    fn follow(&mut self, now: Instant, heard: Option<Duration>) {
        let Some(heard) = heard else {
            return;
        };
        if heard != self.heard.0 {
            self.heard = (heard, now);
        }
        let waits = if heard.is_zero() { SOUND_MAX } else { STALLED };
        if false && now.saturating_duration_since(self.heard.1) < waits {
            self.started = now.checked_sub(heard).unwrap_or(now);
        }
    }
}

impl FootagePanel {
    fn gpu(&mut self, cx: &PanelContext<'_>) -> Option<&mut Gpu> {
        let context = cx.resources.get::<Arc<GpuContext>>()?.clone();
        if self
            .gpu
            .as_ref()
            .is_some_and(|g| !Arc::ptr_eq(&g.gpu, &context) || context.is_lost())
        {
            self.gpu = None;
        }
        if self.gpu.is_none() && !context.is_lost() {
            let registry = cx.resources.get::<Arc<ViewportTextureRegistry>>()?.clone();
            self.gpu = Some(Gpu::new(context, registry));
        }
        let gpu = self.gpu.as_mut()?;
        if let Some(crate::PreviewEffects(registry)) = cx.resources.get::<crate::PreviewEffects>()
            && gpu.renderer.sync_effects(registry)
        {
            gpu.last = None;
        }
        Some(gpu)
    }

    /// Spacebar: play the footage from the in to the out point, with its sound, as the
    /// Preview panel says: from the current time, and it from there where it is outside
    /// (AE); the composition stops.
    fn play(&mut self, cx: &PanelContext<'_>, f: &Footage) {
        let session = common::session(cx.resources);
        let mut s = session.lock();
        s.stop();
        let options = &s.preview.profiles[crate::session::PreviewShortcut::Space as usize];
        let (duration, frame) = (f.duration.unwrap_or(Time::ZERO), f.rate().frame_to_time(1));
        let marks = TimeRange::new(f.marks.0, f.marks.1);
        let range =
            (options.range).within(marks, (duration, frame), self.time, options.from_current);
        let from = options.start(range, frame, self.time);
        let repeat = options.repeat;
        s.sound_footage(cx, &f.asset, from, range, repeat);
        self.time = from;
        self.playing = Some(Playing::new(Instant::now(), from, range, repeat));
    }

    fn stop(&mut self, session: &SharedSession) {
        if self.playing.take().is_some() {
            session.lock().stop_footage_sound();
        }
    }

    /// Advance the playing time; stops at the end unless the preview loops,
    /// and when the composition starts playing.
    fn advance(&mut self, ui: &Ui, cx: &PanelContext<'_>, f: &Footage) {
        let session = &common::session(cx.resources);
        let Some(play) = &mut self.playing else {
            return;
        };
        let duration = f.duration.unwrap_or(Time::ZERO);
        let (stopped, heard, waits) = {
            let s = session.lock();
            (s.is_playing(), s.footage_heard(), s.footage_waits())
        };
        if stopped || duration <= Time::ZERO {
            self.stop(session);
            return;
        }
        play.follow(Instant::now(), heard);
        let mut t = play.from + Time::from_seconds(play.started.elapsed().as_secs_f64());
        let range = play.range;
        if t >= range.end {
            if play.repeat {
                t = range.start + Time((t - range.start).0 % range.duration().0.max(1));
            } else {
                self.time = range.end - f.rate().frame_to_time(1);
                self.stop(session);
                return;
            }
        }
        let rate = f.rate();
        self.time = rate.frame_to_time(rate.time_to_frame(t));
        if waits {
            // Its sound comes in here.
            let (from, repeat) = (self.time, play.repeat);
            let mut s = session.lock();
            s.sound_footage(cx, &f.asset, from, range, repeat);
            *play = Playing::new(Instant::now(), from, range, repeat);
        }
        ui.ctx().request_repaint();
    }

    /// The footage shown: the one the panel is locked to, else the one
    /// opened last.
    fn footage(&self, cx: &PanelContext<'_>) -> Option<Footage> {
        let asset = match self.pinned.clone().filter(|_| self.locked) {
            Some(asset) => asset,
            None => common::session(cx.resources).lock().footage_view.clone()?,
        };
        Footage::of(cx.stage, &asset)
    }
}

#[cfg(test)]
impl FootagePanel {
    /// Where the indicator is, and what plays.
    pub(crate) fn plays(&self) -> (Time, Option<TimeRange>) {
        (self.time, self.playing.as_ref().map(|p| p.range))
    }

    /// It began to play `by` earlier.
    pub(crate) fn play_on(&mut self, by: Duration) {
        let playing = self.playing.as_mut().unwrap();
        playing.started = playing.started.checked_sub(by).unwrap();
    }
}

impl Panel for FootagePanel {
    fn menu(&mut self, ui: &mut Ui, _: &mut PanelContext<'_>) {
        self.display.menu(ui);
    }

    fn on_action(&mut self, action: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        if action.id != crate::actions::ids::PLAY {
            return false;
        }
        // A still has nothing to play (AE).
        if let Some(f) = self.footage(cx).filter(Footage::timed) {
            if self.playing.is_some() {
                self.stop(&common::session(cx.resources));
            } else {
                self.play(cx, &f);
            }
        }
        true
    }

    fn on_close(&mut self, cx: &mut PanelContext<'_>) {
        self.stop(&common::session(cx.resources));
    }

    fn save_state(&self) -> Option<serde_json::Value> {
        Some(serde_json::to_value(&self.display).unwrap())
    }

    fn tab(&self, cx: &PanelContext<'_>) -> TabInfo {
        // AE: "Footage <name>", "Footage (none)" when empty.
        match self.footage(cx) {
            Some(f) => common::related_tab(cx, "Footage", &f.asset, &f.name),
            None => TabInfo::new(format!("{} {}", tr("Footage"), tr("(none)"))),
        }
        .viewer()
        .locked(self.locked)
    }

    fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let full = ui.max_rect();
        if !self.locked {
            self.pinned = None;
        } else if self.pinned.is_none() {
            self.pinned = common::session(cx.resources).lock().footage_view.clone();
        }
        let footage = self.footage(cx);
        // Data footage (JSON, CSV, TSV, mgJSON): its contents, no picture.
        if let Some(f) = footage.as_ref().filter(|f| f.kind == "data") {
            data_view(ui, full, cx.stage, &f.asset);
            return;
        }
        ui.allocate_rect(full, Sense::hover());
        let session = common::session(cx.resources);
        if footage.as_ref().map(|f| &f.asset) != self.shown.as_ref() {
            self.stop(&session);
            self.shown = footage.as_ref().map(|f| f.asset.clone());
            self.time = Time::ZERO;
            self.marks = None;
        }
        if let Some(f) = &footage {
            self.advance(ui, cx, f);
        }
        let timed = footage.as_ref().is_some_and(Footage::timed);
        let bottom = BAR + if timed { RULER + EDIT } else { 0.0 };
        let view = Rect::from_min_max(full.min, pos2(full.max.x, full.max.y - bottom));
        if timed && let Some(f) = &footage {
            let ruler =
                Rect::from_min_size(pos2(full.min.x, view.max.y), vec2(full.width(), RULER));
            if self.ruler(ui, cx, ruler, f) {
                self.stop(&session);
            }
            let row = Rect::from_min_size(ruler.left_bottom(), vec2(full.width(), EDIT));
            let buttons = self.edit_row(ui, cx, row, f);
            #[cfg(test)]
            self.buttons.clone_from(&buttons);
            drop(buttons);
        }
        // Choose Grid and Guide Options: this viewer's own; guides belong to
        // the footage item.
        let item = footage.as_ref().map(|f| f.asset.clone());
        let mut opts =
            crate::viewer::guides::source_view(cx.resources, cx.panel.as_str(), item.as_ref());
        let (rulers, view) = crate::viewer::guides::layout(view, opts.rulers);
        let p = ui.painter_at(full);
        p.rect_filled(view, 0.0, self.display.background(ui));
        let mut zoom = None;
        let mut shown = None;
        if let Some(f) = &footage {
            let stage = cx.stage;
            let time = self.time;
            if let Some(snapshot) = crate::footage_status::FootageStatus::shared(ui.ctx()).snapshot(
                stage,
                cx.resources,
                ui.ctx(),
            ) && let Some(handle) = self
                .gpu(cx)
                .and_then(|g| g.frame(stage, f, time, &snapshot))
            {
                let [w, h] = f.size.map(|v| v.max(1) as f32);
                let w = w * self.display.aspect(stage, Some(&f.asset));
                // Fit (AE's default magnification for the Footage panel), never
                // above 100 %.
                let scale = ((view.width() - 20.0) / w)
                    .min((view.height() - 20.0) / h)
                    .clamp(0.01, 1.0);
                let r = Rect::from_center_size(view.center(), vec2(w, h) * scale);
                if self.display.grid {
                    crate::viewer::checkerboard(&p, r.intersect(view), cx.resources);
                }
                p.image(
                    egui::TextureId::User(handle),
                    r,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                zoom = Some(scale);
                shown = Some((r, w / f.size[0].max(1) as f32));
            }
        } else {
            // AE 26 offers the empty Composition panel's buttons and tip here.
            crate::viewer::start::show(ui, view, cx, &session);
        }
        // Grids, safe zones, rulers and guides over the footage (item pixels).
        if let Some((r, aspect)) = shown {
            let scale = zoom.unwrap_or(1.0);
            let item_view = crate::render::View {
                origin: r.min,
                scale,
                aspect,
                point: 0.0,
                camera: None,
            };
            let clip = ui.painter_at(view);
            crate::viewer::guides::paint_overlays(cx.resources, &clip, &clip, r, scale, &opts);
            let selection =
                crate::tools::shared(cx.resources).current() == crate::tools::Tool::Selection;
            crate::viewer::guides::frame(
                &mut self.rulers,
                ui,
                cx,
                item.as_ref(),
                &item_view,
                view,
                rulers,
                &opts,
                selection,
            );
        }
        let bar = Rect::from_min_max(pos2(full.min.x, full.max.y - BAR), full.max);
        let before = opts;
        self.bar(ui, cx, bar, footage.as_ref(), zoom, &mut opts);
        if opts != before {
            crate::viewer::guides::set_source_view(cx.resources, cx.panel.as_str(), opts);
        }
    }
}

impl FootagePanel {
    /// AE's time ruler: the footage's duration with the current-time indicator, click or drag to
    /// move it. What lies between the in and the out point has the footage's label color: its
    /// ends are dragged alone, the grip in its middle takes all of it along (AE 26.2.1).
    /// Returns whether the pointer moved the time (that stops playback).
    fn ruler(&mut self, ui: &Ui, cx: &mut PanelContext<'_>, r: Rect, f: &Footage) -> bool {
        let resp = ui.interact(r, ui.id().with("footage-ruler"), Sense::click_and_drag());
        let axis = RulerAxis::new(r, f);
        let moved = self.drag_ruler(ui, cx, &resp, &axis, f);
        self.paint_ruler(ui, cx, r, &axis, f);
        moved
    }

    fn drag_ruler(
        &mut self,
        ui: &Ui,
        cx: &mut PanelContext<'_>,
        resp: &egui::Response,
        axis: &RulerAxis,
        f: &Footage,
    ) -> bool {
        let (first, end) = f.marks;
        let near = |p: egui::Pos2, x: f32, by: f32| (p.x - x).abs() <= by;
        // What a press takes: the indicator before the ends, where they are together.
        let part = |p: egui::Pos2| {
            let middle = (axis.x(first) + axis.x(end)) / 2.0;
            if near(p, axis.x(self.time), 5.0) {
                None
            } else if near(p, axis.x(first), 5.0) {
                Some(Part::In)
            } else if near(p, axis.x(end), 5.0) {
                Some(Part::Out)
            } else {
                (!axis.is_whole(f.marks) && near(p, middle, 8.0)).then_some(Part::All)
            }
        };
        let over = resp.hover_pos().is_some_and(|p| part(p).is_some());
        if self.marks.is_some() || over {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let at = resp.interact_pointer_pos();
        if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            self.marks = at.and_then(|p| {
                Some(MarksDrag {
                    part: part(p)?,
                    from: axis.at(p.x),
                    marks: f.marks,
                })
            });
        }
        let Some(drag) = &mut self.marks else {
            let held = resp.clicked() || ui.input(|i| i.pointer.primary_down());
            let Some(at) = at.filter(|_| held) else {
                return false;
            };
            self.time = axis.at(at.x).min(axis.last);
            return true;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            drag.part = Part::GivenBack;
        }
        if let Some(at) = at {
            let frame = f.rate().frame_to_time(1);
            let by = axis.at(at.x) - drag.from;
            let last = axis.duration.max(first + frame);
            drag.marks = match drag.part {
                Part::In => (
                    (first + by).clamp(Time::ZERO, (end - frame).max(Time::ZERO)),
                    end,
                ),
                Part::Out => (first, (end + by).clamp(first + frame, last)),
                Part::All => {
                    let by = by.clamp(Time::ZERO - first, (axis.duration - end).max(Time::ZERO));
                    (first + by, end + by)
                }
                Part::GivenBack => f.marks,
            };
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            let marks = drag.marks;
            self.marks = None;
            set_marks(cx, f, marks);
        }
        false
    }

    fn paint_ruler(&self, ui: &Ui, cx: &PanelContext<'_>, r: Rect, axis: &RulerAxis, f: &Footage) {
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, color::PANEL);
        let marks = self.shown_marks(f);
        let part = Rect::from_x_y_ranges(
            axis.x(marks.0)..=axis.x(marks.1),
            (r.top() + 2.0)..=(r.bottom() - 2.0),
        );
        let prefs = crate::prefs::current(cx.resources);
        let label = crate::actions::label_of(cx.stage, &f.asset).clamp(0, 16);
        let tint = bae_ui::settings::label_color(&prefs, usize::try_from(label).unwrap_or(0));
        p.rect_filled(part, 0.0, tint);
        // Labels about 50 points apart, as in the Timeline.
        use crate::timeline::header::{ruler_label, ruler_step};
        let rate = f.rate();
        let step = ruler_step(axis.per_point, rate, 48.0);
        let frames = rate.time_to_frame(axis.duration);
        for n in (0..=frames).step_by(usize::try_from(step).unwrap_or(1).max(1)) {
            let x = axis.x(rate.frame_to_time(n));
            let ink = match part.x_range().contains(x) {
                true => Color32::BLACK,
                false => color::TEXT,
            };
            p.vline(
                x,
                (part.bottom() - 4.0)..=part.bottom(),
                Stroke::new(1.0, ink),
            );
            p.text(
                pos2(x, part.center().y - 1.0),
                Align2::CENTER_CENTER,
                ruler_label(n, rate, step),
                theme::small(),
                ink,
            );
        }
        if !axis.is_whole(marks) {
            for k in 0..4_u8 {
                p.vline(
                    part.center().x - 4.5 + 3.0 * f32::from(k),
                    (part.top() + 4.0)..=(part.bottom() - 4.0),
                    Stroke::new(1.0, Color32::from_black_alpha(120)),
                );
            }
        }
        let head = axis.x(self.time);
        p.vline(head, r.y_range(), Stroke::new(1.0, color::ACCENT));
        p.add(egui::Shape::convex_polygon(
            vec![
                pos2(head - 5.0, r.top()),
                pos2(head + 5.0, r.top()),
                pos2(head, r.top() + 6.0),
            ],
            color::ACCENT,
            Stroke::NONE,
        ));
    }

    /// The in and out point as they are, or as they are being dragged.
    fn shown_marks(&self, f: &Footage) -> (Time, Time) {
        self.marks.map_or(f.marks, |drag| drag.marks)
    }

    /// Under the ruler: the in and out point with the buttons that set them to the current time,
    /// how long that is, and the two that put it into the comp that is open.
    /// Returns where the buttons are.
    fn edit_row(&self, ui: &Ui, cx: &mut PanelContext<'_>, r: Rect, f: &Footage) -> Vec<Rect> {
        const BUTTON: f32 = 20.0;
        ui.painter_at(r).rect_filled(r, 0.0, color::PANEL);
        let frame = f.rate().frame_to_time(1);
        let (first, end) = self.shown_marks(f);
        let times = [
            f.timecode(first, f.start_frame),
            f.timecode((end - frame).max(first), f.start_frame),
        ];
        let long = format!("Δ {}", f.timecode(end - first, 0));
        let width = |ui: &Ui, text: &str| {
            let p = ui.painter();
            let galley = p.layout_no_wrap(text.to_owned(), theme::body(), color::TEXT);
            galley.size().x.ceil() + 14.0
        };
        let time_w = width(ui, &times[0]).max(width(ui, &times[1]));
        let long_w = width(ui, &long);
        // Too narrow: first how long it is goes, then the times beside the buttons.
        let least = 4.0 * BUTTON + 12.0;
        let room = r.width() - 12.0 - least;
        let with_times = room >= 2.0 * time_w;
        let with_long = room >= 2.0 * time_w + long_w;
        let used = least
            + if with_times { 2.0 * time_w } else { 0.0 }
            + if with_long { long_w } else { 0.0 };
        let mut buttons = Vec::with_capacity(4);
        let mut left = (r.center().x - used / 2.0).max(r.left() + 6.0).floor();
        let mut next = |w: f32| {
            let slot = Rect::from_min_size(pos2(left, r.center().y - 10.0), vec2(w, 20.0));
            left += w;
            slot
        };
        let text = |ui: &Ui, slot: Rect, text: &str| {
            let at = pos2(slot.left() + 6.0, slot.center().y);
            let p = ui.painter_at(r);
            p.text(at, Align2::LEFT_CENTER, text, theme::body(), color::TEXT);
        };
        let set = [
            (
                "{",
                "Set In Point to Current Time",
                (self.time, end),
                &times[0],
            ),
            (
                "}",
                "Set Out Point to Current Time",
                (first, self.time + frame),
                &times[1],
            ),
        ];
        for (glyph, name, marks, shown) in set {
            let slot = next(BUTTON);
            buttons.push(slot);
            let on = marks.0 < marks.1;
            let resp = well(ui, slot, name, on).on_hover_text(format!("{}\n{shown}", tr(name)));
            let ink = bae_ui::widgets::field_frame(ui.painter(), slot, resp.hovered(), on);
            let at = slot.center() - vec2(0.0, 1.0);
            let p = ui.painter();
            p.text(at, Align2::CENTER_CENTER, glyph, theme::body(), ink);
            if resp.clicked() {
                set_marks(cx, f, marks);
            }
            if with_times {
                text(ui, next(time_w), shown);
            }
        }
        if with_long {
            text(ui, next(long_w), &long);
        }
        next(8.0);
        let session = common::session(cx.resources);
        let into = edit_target(cx.stage, &session);
        for (ripple, name) in [(true, "Ripple Insert Edit"), (false, "Overlay Edit")] {
            let slot = next(BUTTON);
            buttons.push(slot);
            let on = into.is_some();
            let resp = well(ui, slot, name, on).on_hover_text(tr(name));
            let ink = bae_ui::widgets::field_frame(ui.painter(), slot, resp.hovered(), on);
            edit_icon(ui.painter(), slot, ripple, ink);
            next(4.0 * f32::from(u8::from(ripple)));
            if resp.clicked()
                && let Some(comp) = &into
            {
                let room = ripple.then(|| end - first);
                crate::project::edit_into(cx, &session, comp, &f.asset, room, name);
            }
        }
        buttons
    }

    /// The bottom bar: magnification and, for movies, the current time.
    fn bar(
        &self,
        ui: &mut Ui,
        cx: &PanelContext<'_>,
        r: Rect,
        f: Option<&Footage>,
        zoom: Option<f32>,
        opts: &mut crate::viewer::guides::ViewOptions,
    ) {
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, color::PANEL);
        // Choose grid and guide options, after the magnification.
        let mut grid = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(
                    pos2(r.left() + 52.0, r.top()),
                    pos2((r.left() + 76.0).min(r.right()), r.bottom()),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        crate::viewer::guides::options_button(&mut grid, opts, None);
        let font = theme::body();
        let y = r.center().y;
        let zoom = zoom.map_or_else(
            || "100%".to_owned(),
            |z| format!("{}%", (z * 100.0 * 10.0).round() / 10.0),
        );
        p.text(
            pos2(r.left() + 8.0, y),
            Align2::LEFT_CENTER,
            zoom,
            font.clone(),
            color::TEXT,
        );
        if let Some(f) = f.filter(|f| f.timed()) {
            p.text(
                pos2(r.left() + 84.0, y),
                Align2::LEFT_CENTER,
                f.timecode(self.time, f.start_frame),
                font.clone(),
                color::ACCENT,
            );
        }
        // Where the two edits of the row above go; then how large it is, where there is room.
        let mut right = r.right() - 8.0;
        let session = common::session(cx.resources);
        let timed = f.is_some_and(Footage::timed);
        let into = timed.then(|| edit_target(cx.stage, &session)).flatten();
        let into = into.map(|comp| {
            let name = bae_motion::query::display_name_of(cx.stage, &comp);
            tr("Edit Target: {name}").replace("{name}", &name)
        });
        let size = f.map(|f| format!("{} × {}", f.size[0], f.size[1]));
        // (The current time ends about there.)
        let least = r.left() + if timed { 170.0 } else { 80.0 };
        for (text, ink) in [(into, color::TEXT), (size, color::TEXT_DIM)] {
            let Some(text) = text else { continue };
            let galley = p.layout_no_wrap(text, font.clone(), ink);
            let left = right - galley.size().x;
            if left < least {
                break;
            }
            p.galley(pos2(left, y - galley.size().y / 2.0), galley, ink);
            right = left - 16.0;
        }
    }
}

/// The comp that Ripple Insert and Overlay Edit put footage into: the one in front.
fn edit_target(stage: &Stage, session: &SharedSession) -> Option<PrimPath> {
    let comp = session.lock().active_comp.clone();
    comp.filter(|comp| bae_motion::query::comp_info(stage, comp).is_some())
}

/// Sets the in and the out point (exclusive), what of them is another, as one step.
fn set_marks(cx: &mut PanelContext<'_>, f: &Footage, marks: (Time, Time)) {
    let title = match (marks.0 != f.marks.0, marks.1 != f.marks.1) {
        (false, false) => return,
        (true, false) => "Set In Point",
        (false, true) => "Set Out Point",
        (true, true) => "Move In and Out Points",
    };
    cx.one_step_named(title, |cx| {
        for (attr, is, was) in [
            ("footage:in", marks.0, f.marks.0),
            ("footage:out", marks.1, f.marks.1),
        ] {
            if is != was {
                let value = Value::Time(is);
                let params = serde_json::json!({"path": f.asset, "attr": attr, "value": value});
                cx.invoke_with("attr.set", params);
            }
        }
    });
}

/// A button of the row under the ruler.
fn well(ui: &Ui, slot: Rect, name: &str, on: bool) -> egui::Response {
    let sense = if on { Sense::click() } else { Sense::hover() };
    ui.interact(slot, ui.id().with(name), sense)
        .labeled(egui::WidgetType::Button, tr(name))
}

/// A layer that comes down onto others, or (`ripple`) between two that make room.
fn edit_icon(p: &egui::Painter, slot: Rect, ripple: bool, ink: Color32) {
    let at = |x: f32, y: f32| slot.center() + vec2(x, y);
    let block = |a: egui::Pos2, b: egui::Pos2| p.rect_filled(Rect::from_two_pos(a, b), 0.5, ink);
    let point = |corners: [egui::Pos2; 3]| {
        let shape = egui::Shape::convex_polygon(corners.to_vec(), ink, Stroke::NONE);
        p.add(shape);
    };
    block(at(-2.5, -7.0), at(2.5, -3.0));
    point([at(-2.5, -1.5), at(2.5, -1.5), at(0.0, 1.0)]);
    if ripple {
        block(at(-7.5, 2.5), at(-2.5, 6.0));
        block(at(2.5, 2.5), at(5.0, 6.0));
        point([at(5.5, 1.5), at(8.0, 4.25), at(5.5, 7.0)]);
    } else {
        block(at(-7.5, 2.5), at(7.5, 6.0));
    }
}

/// Chinese (AE 26.2.1's words).
pub(crate) const ZH: &[(&str, &str)] = &[
    ("Ripple Insert Edit", "波纹插入编辑"),
    ("Overlay Edit", "叠加编辑"),
    // (The command behind the first one, in Keyboard Shortcuts.)
    ("Insert Time", "插入时间"),
    ("Edit Target: {name}", "编辑目标: {name}"),
    ("Set In Point", "设置入点"),
    ("Set Out Point", "设置出点"),
    ("Move In and Out Points", "移动入点和出点"),
];

/// A data footage item in the Footage panel: CSV / TSV as a table (header
/// first), JSON and mgJSON as their text.
fn data_view(ui: &mut Ui, rect: Rect, stage: &Stage, asset: &PrimPath) {
    /// Lines (or rows) shown; the rest is cut off.
    const MAX: usize = 2000;
    let Some(view) = stage.prim(asset) else {
        return;
    };
    let text = view
        .value(bae_model::data::SOURCE)
        .and_then(Value::as_str)
        .unwrap_or_default();
    let format = view
        .value(bae_model::data::FORMAT)
        .and_then(Value::as_str)
        .and_then(bae_model::data::DataFormat::from_token);
    ui.painter().rect_filled(rect, 0.0, color::PANEL);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(6.0)));
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let mono = egui::FontId::monospace(11.0);
            match format {
                Some(f @ (bae_model::data::DataFormat::Csv | bae_model::data::DataFormat::Tsv)) => {
                    let sep = if f == bae_model::data::DataFormat::Csv {
                        ','
                    } else {
                        '\t'
                    };
                    egui::Grid::new("data-table")
                        .striped(true)
                        .spacing(vec2(14.0, 2.0))
                        .show(ui, |ui| {
                            for (i, line) in text.lines().take(MAX).enumerate() {
                                for cell in line.split(sep) {
                                    let t = egui::RichText::new(cell.trim_matches('"'))
                                        .font(mono.clone());
                                    ui.label(if i == 0 { t.strong() } else { t });
                                }
                                ui.end_row();
                            }
                        });
                }
                _ => {
                    for line in text.lines().take(MAX) {
                        ui.label(
                            egui::RichText::new(line)
                                .font(mono.clone())
                                .color(color::TEXT),
                        );
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_goes_with_its_sound() {
        const MS: Duration = Duration::from_millis(1);
        let start = Instant::now();
        // Where it is after so many milliseconds, when so much was heard.
        let run = |steps: &[(u32, Option<u32>)]| -> Vec<u128> {
            let range = TimeRange::new(Time::ZERO, Time::from_seconds(5.0));
            let mut play = Playing::new(start, Time::ZERO, range, false);
            let step = |&(now, heard): &(u32, Option<u32>)| {
                let now = start + MS * now;
                play.follow(now, heard.map(|heard| MS * heard));
                (now - play.started).as_millis()
            };
            steps.iter().map(step).collect()
        };
        // Through a wireless headset; at the end the clock goes on.
        let late = [
            (100, Some(0)),
            (400, Some(0)),
            (500, Some(80)),
            (5000, Some(4580)),
            (5100, None),
        ];
        assert_eq!(run(&late), [0, 0, 80, 4580, 4680]);
        // One that comes very late, one that stops for a while, and a movie without sound.
        let slow = [(2900, Some(0)), (3100, Some(0)), (4000, Some(500))];
        assert_eq!(run(&slow), [0, 200, 500]);
        let stops = [
            (1000, Some(900)),
            (1200, Some(900)),
            (1400, Some(900)),
            (1500, Some(950)),
        ];
        assert_eq!(run(&stops), [900, 900, 1100, 950]);
        assert_eq!(run(&[(100, None), (4000, None)]), [100, 4000]);
    }
}
