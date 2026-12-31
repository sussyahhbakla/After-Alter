//! The pictures of the Project panel's icon view: of the cells that are seen, made one by one when
//! the view stands still, never while something plays, is rendered or dragged. A file has its first
//! picture, a composition its own at its poster time, a sound what it looks like; a video has some
//! more, from its beginning to its end, once the pointer is on it. These previews are kept on
//! the disk ([`super::store`]).

use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use bae_media::small::Small;
use bae_model::{Change, PrimPath, PrimView, psd::LayerImage};
use bae_ui::PanelContext;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};

use super::items::{self, Latest, Shown};
use super::store::Store;
use super::{Request, Thumbnails, is_away, rows::key_of};
use crate::footage_status::Snapshot;
use crate::item_icon::Media;
use crate::project::ItemKind;

/// Pixels of a picture on the disk, for the largest cells; smaller ones have half as many.
const LARGE: [u32; 2] = [480, 270];
const HALF: [u32; 2] = [LARGE[0] / 2, LARGE[1] / 2];
/// How many pictures a video has for the pointer, side by side in one on the disk.
pub(crate) const MOMENTS: usize = 10;
/// Parts of a sound.
const PARTS: u32 = 240;
/// What the pictures take on the graphics card at most.
const BYTES: usize = 96 << 20;
/// How long the view stands still, and the project stays as it is, before any is made.
const STILL: Duration = Duration::from_millis(100);
const UNCHANGED: Duration = Duration::from_millis(1500);
/// When what did not come is asked for again.
const AGAIN: Duration = Duration::from_secs(4);
/// Pictures that go to the graphics card in one frame of the panel.
const AT_ONCE: usize = 4;
const MAX_PENDING: usize = 16;
const MAX_ENTRIES: usize = 2048;

/// What the worker is to do, the most wanted last, and what came of it.
#[derive(Default)]
pub(super) struct Cells {
    wanted: Mutex<Vec<Job>>,
    made: Mutex<Vec<Made>>,
    /// Goes up when nothing is wanted any more: what is being made is thrown away.
    turn: AtomicU64,
    /// The video under the pointer.
    pub(super) under: Latest<Video, ()>,
    cache: OnceLock<PathBuf>,
    store: OnceLock<Option<Store>>,
}

struct Job {
    item: PrimPath,
    key: u64,
    revision: u64,
    large: bool,
    of: Of,
    ctx: Context,
}

enum Of {
    File(PathBuf, Option<LayerImage>),
    Sound(PathBuf),
    Comp(Box<items::Job>, Arc<Snapshot>),
}

pub(super) struct Video {
    item: PrimPath,
    key: u64,
    file: PathBuf,
    ctx: Context,
}

struct Made {
    large: bool,
    item: PrimPath,
    key: u64,
    revision: u64,
    what: What,
}

enum What {
    /// And all that is seen in it.
    Picture(Option<Small>, HashSet<PrimPath>),
    Sound(Option<Vec<[f32; 2]>>),
    /// The `n`th of a video.
    Moment(usize, Small),
}

impl Cells {
    fn forget(&self) {
        self.wanted.lock().unwrap().clear();
        let mut made = self.made.lock().unwrap();
        self.turn.fetch_add(1, Ordering::AcqRel);
        made.clear();
    }

    fn store(&self) -> Option<&Store> {
        self.store
            .get_or_init(|| Store::in_cache(self.cache.get()?))
            .as_ref()
    }

    /// Makes the most wanted one; whether there was any.
    pub(super) fn work(&self) -> bool {
        // Stop producing while the UI catches up. Draining the queue wakes us again.
        if self.made.lock().unwrap().len() <= MAX_PENDING - MOMENTS {
            self.under
                .work(|video, wanted| self.moments(&video, wanted));
        }
        let turn = self.turn.load(Ordering::Acquire);
        if self.made.lock().unwrap().len() >= MAX_PENDING {
            return false;
        }
        let Some(job) = self.wanted.lock().unwrap().pop() else {
            return false;
        };
        let wanted = || self.turn.load(Ordering::Acquire) == turn;
        if !wanted() {
            return true;
        }
        let what = match job.of {
            // (It is not fetched for this. [`CellPictures::end`] asks again.)
            Of::File(file, _) | Of::Sound(file) if is_away(&file) => None,
            Of::File(file, layer) => {
                let kept = self.store().and_then(|store| store.get(job.key));
                let small = kept.or_else(|| {
                    if !wanted() {
                        return None;
                    }
                    let whole = layer.is_none();
                    let small = whole.then(|| bae_media::small::of(&file, LARGE)).flatten();
                    let small = small.or_else(|| super::decoded(&file, layer, LARGE))?;
                    if wanted()
                        && let Some(store) = self.store()
                    {
                        store.put(job.key, &small);
                    }
                    Some(small)
                });
                Some(What::Picture(small, HashSet::new()))
            }
            Of::Sound(file) => {
                let peaks = self
                    .store()
                    .and_then(|store| store.peaks(job.key, PARTS))
                    .or_else(|| {
                        let peaks = items::sound(&file, PARTS, &wanted)?;
                        if let Some(store) = self.store() {
                            store.save_peaks(job.key, &peaks);
                        }
                        Some(peaks)
                    });
                Some(What::Sound(peaks))
            }
            Of::Comp(comp, files) => items::comp(*comp, &files.stamps, self.store(), &wanted)
                .map(|(small, of)| What::Picture(small, of)),
        };
        if let Some(mut what) = what.filter(|_| wanted()) {
            let mut large = true;
            if !job.large
                && let What::Picture(Some(small), _) = &mut what
                && (small.size[0] > HALF[0] || small.size[1] > HALF[1])
            {
                *small = small.inside(HALF);
                large = false;
            }
            self.tell(
                Made {
                    item: job.item,
                    key: job.key,
                    revision: job.revision,
                    large,
                    what,
                },
                &job.ctx,
                &wanted,
            );
        }
        true
    }

    fn tell(&self, made: Made, ctx: &Context, wanted: &dyn Fn() -> bool) {
        let mut queue = self.made.lock().unwrap();
        if wanted() && queue.len() < MAX_PENDING {
            queue.push(made);
            drop(queue);
            ctx.request_repaint();
        }
    }

    /// The pictures of a video from its beginning to its end; each is told as soon as it is there.
    fn moments(&self, video: &Video, wanted: &dyn Fn() -> bool) {
        if is_away(&video.file) {
            return;
        }
        let tell = |n: usize, small: Small| {
            let (item, key) = (video.item.clone(), video.key);
            self.tell(
                Made {
                    item,
                    key,
                    revision: 0,
                    large: false,
                    what: What::Moment(n, small),
                },
                &video.ctx,
                wanted,
            );
        };
        let key = moments_key(video.key);
        if let Some(all) = self.store().and_then(|store| store.get(key))
            && all.size[0].is_multiple_of(MOMENTS as u32)
            && all.size[1] <= HALF[1]
        {
            for (n, small) in cut(&all).into_iter().enumerate() {
                tell(n, small);
            }
            return;
        }
        let Some(mut movie) = super::Movie::open(&video.file) else {
            return;
        };
        let mut all = vec![None; MOMENTS];
        for n in in_turn() {
            if !wanted() {
                return;
            }
            // (The middle of its part: the very last picture is often a black one.)
            let at = (2 * n as u64 + 1) * movie.frames / (2 * MOMENTS as u64);
            if let Some(small) = movie.picture(at as i64, HALF) {
                tell(n, small.clone());
                all[n] = Some(small);
            }
        }
        let all: Option<Vec<Small>> = all.into_iter().collect();
        if let (Some(store), Some(all)) = (self.store(), all.and_then(|all| join(&all))) {
            store.put(key, &all);
        }
    }
}

fn moments_key(key: u64) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    ("moments", MOMENTS, key).hash(&mut hasher);
    hasher.finish()
}

/// In which order they are made: wherever the pointer is, one is soon near.
fn in_turn() -> impl Iterator<Item = usize> {
    (0..4).flat_map(|first| ([1, 3, 0, 2][first]..MOMENTS).step_by(4))
}

/// Pictures of one size side by side.
fn join(all: &[Small]) -> Option<Small> {
    let [width, height] = all.first()?.size;
    if all.iter().any(|small| small.size != [width, height]) {
        return None;
    }
    let row = width as usize * 4;
    let rows =
        (0..height as usize).flat_map(|y| all.iter().map(move |s| &s.rgba[y * row..][..row]));
    Some(Small {
        size: [width * all.len() as u32, height],
        rgba: rows.flatten().copied().collect(),
    })
}

fn cut(all: &Small) -> Vec<Small> {
    let width = all.size[0] as usize / MOMENTS;
    let row = all.size[0] as usize * 4;
    let one = |n: usize| {
        let rows = all.rgba.chunks_exact(row);
        let rgba = rows.flat_map(|r| &r[n * width * 4..][..width * 4]);
        Small {
            size: [width as u32, all.size[1]],
            rgba: rgba.copied().collect(),
        }
    };
    (0..MOMENTS).map(one).collect()
}

struct Kept {
    key: u64,
    /// The [`Snapshot::generation`] the key was looked at in.
    generation: u64,
    /// Of a composition: when it was made, and what is seen in it.
    revision: u64,
    of: HashSet<PrimPath>,
    shown: Option<Shown>,
    /// It is [`LARGE`], or there is no larger one.
    large: bool,
    moments: Vec<Option<TextureHandle>>,
    bytes: usize,
    /// The frame of the panel it was seen in last.
    seen: u64,
}

struct Missing {
    item: PrimPath,
    kind: ItemKind,
    /// The frame it came into sight in.
    came: u64,
}

#[derive(Default)]
pub(crate) struct CellPictures {
    kept: HashMap<PrimPath, Kept>,
    loaded: bae_ui::LoadedInto,
    frame: u64,
    /// [`crate::session::Session::project`]
    project: u64,
    /// [`bae_render::anim::font_revision`]: texts are drawn anew with other fonts.
    fonts: u64,
    /// Whether the cells are so large that they need all pixels.
    large: bool,
    missing: Vec<Missing>,
    before: Vec<Missing>,
    since: Option<Instant>,
    asked: bool,
    asked_in: u64,
    /// The revision of the project, and since when it is that.
    still: Option<(u64, Instant)>,
    /// The video the pointer is on in this frame, and the one that was asked for.
    under: Option<PrimPath>,
    asked_under: Option<(PrimPath, u64)>,
}

fn busy(ctx: &Context, cx: &PanelContext<'_>) -> bool {
    crate::common::session(cx.resources).lock().is_playing()
        || crate::render_queue::rendering(cx.resources)
        || ctx.input(|i| i.pointer.any_down())
}

impl CellPictures {
    pub(crate) fn cancel(&mut self, thumbnails: &Thumbnails) {
        if self.asked_under.take().is_some() {
            thumbnails.cells.under.forget();
        }
        thumbnails.cells.forget();
        self.asked = false;
        self.since = None;
    }

    /// Before the cells of a frame, which are `width` pixels wide.
    pub(crate) fn begin(&mut self, ctx: &Context, cx: &PanelContext<'_>, width: f32) {
        self.frame += 1;
        self.under = None;
        self.large = width > HALF[0] as f32 * 1.2;
        let Some(thumbnails) = cx.resources.get::<Arc<Thumbnails>>() else {
            return;
        };
        let cells = &thumbnails.cells;
        if let Some(dirs) = cx.resources.get::<bae_platform::AppDirs>() {
            cells.cache.get_or_init(|| dirs.cache.clone());
        }
        let project = crate::common::session(cx.resources).lock().project;
        let fonts = bae_render::anim::font_revision();
        if self.loaded.another(ctx) || project != self.project || fonts != self.fonts {
            cells.under.forget();
            cells.forget();
            let (frame, large) = (self.frame, self.large);
            *self = Self {
                project,
                fonts,
                loaded: std::mem::take(&mut self.loaded),
                frame,
                large,
                ..Self::default()
            };
        }
        if busy(ctx, cx) {
            self.cancel(thumbnails);
            return;
        }
        let mut made = cells.made.lock().unwrap();
        let now = made.len().min(AT_ONCE);
        let now: Vec<Made> = made.drain(..now).collect();
        let more = !made.is_empty();
        drop(made);
        for made in now {
            self.put(ctx, made);
        }
        if more {
            if let Some(worker) = thumbnails.worker() {
                let _ = worker.try_send(Request::Wanted);
            }
            ctx.request_repaint();
        }
    }

    /// The picture of `item`, whose cell is seen. One that does not hold any more is shown until
    /// the next is there.
    pub(crate) fn picture(
        &mut self,
        cx: &PanelContext<'_>,
        item: &PrimView<'_>,
        kind: ItemKind,
        files: &Snapshot,
    ) -> Option<&Shown> {
        let path = item.path();
        let has_one = match kind {
            ItemKind::Comp => true,
            ItemKind::Footage => files.files.contains_key(path),
            ItemKind::Folder | ItemKind::Solid => false,
        };
        if !has_one {
            return None;
        }
        let mut holds = false;
        if let Some(kept) = self.kept.get_mut(path) {
            kept.seen = self.frame;
            if kept.generation != files.generation && kind == ItemKind::Footage {
                let file = files.files.get(path)?;
                if key_of(files, file, LayerImage::from_asset(item).as_ref()) == kept.key {
                    kept.generation = files.generation;
                }
            }
            holds = kept.generation == files.generation && (kept.large || !self.large);
            if kind == ItemKind::Comp && holds {
                let seen = |change: &Change| {
                    let touches = |path: &PrimPath| {
                        kept.of
                            .iter()
                            .any(|o| o.is_prefix_of(path) || path.is_prefix_of(o))
                    };
                    touches(change.path())
                        || matches!(change,Change::PrimMoved{from,..} if touches(from))
                };
                holds = cx.stage.holds_since(kept.revision, seen);
                if holds {
                    kept.revision = cx.stage.revision();
                }
            }
        }
        if !holds {
            let came = self.before.iter().find(|before| before.item == *path);
            self.missing.push(Missing {
                item: path.clone(),
                kind,
                came: came.map_or(self.frame, |before| before.came),
            });
        }
        let kept = self.kept.get(path)?;
        if kind == ItemKind::Footage && kept.generation != files.generation {
            return None;
        }
        kept.shown.as_ref()
    }

    /// The picture of the video `item`, which is seen, `at` a part of its length (0 to 1), or the
    /// nearest that is there yet.
    pub(crate) fn moment(&mut self, item: &PrimPath, at: f32) -> Option<&TextureHandle> {
        self.under = Some(item.clone());
        let moments = &self.kept.get(item)?.moments;
        let at = at.clamp(0.0, 1.0) * MOMENTS as f32 - 0.5;
        let there = moments.iter().enumerate();
        let there = there.filter_map(|(n, moment)| Some((n, moment.as_ref()?)));
        let near = there.min_by(|(a, _), (b, _)| {
            let far = |n: usize| (n as f32 - at).abs();
            far(*a).total_cmp(&far(*b))
        });
        near.map(|(_, moment)| moment)
    }

    /// After the cells of a frame: what is missing is asked for, once the view stands still and
    /// nobody needs the computer for something else.
    pub(crate) fn end(&mut self, ctx: &Context, cx: &PanelContext<'_>, files: &Arc<Snapshot>) {
        let missing = std::mem::take(&mut self.missing);
        let before = std::mem::replace(&mut self.before, missing);
        let same = self.before.len() == before.len()
            && (self.before.iter().zip(&before)).all(|(a, b)| a.item == b.item);
        // (Those that came since are no reason to begin again.)
        let fewer = !same && {
            let before: HashSet<&PrimPath> = before.iter().map(|m| &m.item).collect();
            self.before.iter().all(|m| before.contains(&m.item))
        };
        let Some(thumbnails) = cx.resources.get::<Arc<Thumbnails>>() else {
            return;
        };
        let busy = busy(ctx, cx);
        self.ask_under(ctx, cx, thumbnails, files, busy);
        if fewer && self.asked {
            let wanted: HashSet<_> = self.before.iter().map(|m| &m.item).collect();
            thumbnails
                .cells
                .wanted
                .lock()
                .unwrap()
                .retain(|j| wanted.contains(&j.item));
        }
        let revision = cx.stage.revision();
        let still = match self.still {
            Some((at, since)) if at == revision => since,
            _ => self.still.insert((revision, Instant::now())).1,
        };
        if self.before.is_empty() {
            if self.asked {
                thumbnails.cells.forget();
            }
            (self.since, self.asked) = (None, false);
            return;
        }
        // (Of a file that was another one then, the picture that comes is not taken.)
        let old = self.asked && self.asked_in != files.generation;
        if busy || old || !(same || fewer && self.asked) {
            if self.asked {
                thumbnails.cells.forget();
            }
            (self.since, self.asked) = (Some(Instant::now()), false);
            if !busy {
                ctx.request_repaint_after(STILL);
            }
            return;
        }
        let since = *self.since.get_or_insert_with(Instant::now);
        let nothing = || thumbnails.cells.wanted.lock().unwrap().is_empty();
        if self.asked && (since.elapsed() < AGAIN || !nothing()) {
            ctx.request_repaint_after(AGAIN.saturating_sub(since.elapsed()).max(STILL));
            return;
        }
        if let Some(left) = STILL.checked_sub(since.elapsed()).filter(|d| !d.is_zero()) {
            return ctx.request_repaint_after(left);
        }
        // Compositions that have one wait until the project was left alone for a while.
        let left = UNCHANGED.saturating_sub(still.elapsed());
        let waits = |m: &&Missing| {
            m.kind == ItemKind::Comp && self.kept.contains_key(&m.item) && !left.is_zero()
        };
        if self.before.iter().any(|m| waits(&m)) {
            ctx.request_repaint_after(left);
        }
        let mut now: Vec<&Missing> = self.before.iter().filter(|m| !waits(m)).collect();
        if now.is_empty() {
            return;
        }
        // The most wanted last: files before compositions, those that came into sight last, from
        // the top down among them.
        now.reverse();
        now.sort_by_key(|m| (m.kind != ItemKind::Comp, m.came));
        let jobs: Vec<Job> = (now.iter())
            .filter_map(|m| self.job(ctx, cx, files, m))
            .collect();
        *thumbnails.cells.wanted.lock().unwrap() = jobs;
        (self.asked, self.asked_in) = (true, files.generation);
        self.since = Some(Instant::now());
        ctx.request_repaint_after(AGAIN);
        if let Some(worker) = thumbnails.worker() {
            // (No room: it looks for them after what it is at.)
            let _ = worker.try_send(Request::Wanted);
        }
    }

    fn job(
        &self,
        ctx: &Context,
        cx: &PanelContext<'_>,
        files: &Arc<Snapshot>,
        missing: &Missing,
    ) -> Option<Job> {
        let item = &missing.item;
        let (key, of) = if missing.kind == ItemKind::Comp {
            let comp = items::Job::new(ctx, cx, item, files, LARGE, true)?;
            (0, Of::Comp(Box::new(comp), files.clone()))
        } else {
            let (view, file) = (cx.stage.prim(item)?, files.files.get(item)?);
            let layer = LayerImage::from_asset(&view);
            let key = key_of(files, file, layer.as_ref());
            match Media::of(&view) {
                Media::Sound => (key, Of::Sound(file.clone())),
                // (A document of Illustrator's has one in it.)
                _ => (key, Of::File(file.clone(), layer)),
            }
        };
        Some(Job {
            item: item.clone(),
            key,
            revision: cx.stage.revision(),
            large: self.large,
            of,
            ctx: ctx.clone(),
        })
    }

    /// The other pictures of the video under the pointer.
    fn ask_under(
        &mut self,
        ctx: &Context,
        cx: &PanelContext<'_>,
        thumbnails: &Thumbnails,
        files: &Snapshot,
        busy: bool,
    ) {
        let under = self.under.take().filter(|_| !busy);
        let video = under.and_then(|item| {
            let kept = self.kept.get(&item)?;
            if kept.generation != files.generation {
                return None;
            }
            let video = Media::of(&cx.stage.prim(&item)?) == Media::Video;
            let whole = kept.moments.iter().filter(|m| m.is_some()).count() == MOMENTS;
            (video && !whole).then_some((item, kept.key))
        });
        if video == self.asked_under {
            return;
        }
        if self.asked_under.is_some() {
            thumbnails.cells.under.forget();
        }
        if let Some((item, key)) = &video
            && let Some(file) = files.files.get(item)
            && let Some(worker) = thumbnails.worker()
        {
            thumbnails.cells.under.ask(Video {
                item: item.clone(),
                key: *key,
                file: file.clone(),
                ctx: ctx.clone(),
            });
            let _ = worker.try_send(Request::Wanted);
        }
        self.asked_under = video;
    }

    /// Keeps what was made.
    fn put(&mut self, ctx: &Context, made: Made) {
        let texture = |name: &str, small: &Small| {
            let size = small.size.map(|side| side as usize);
            let image = ColorImage::from_rgba_premultiplied(size, &small.rgba);
            ctx.load_texture(name, image, TextureOptions::LINEAR)
        };
        if let What::Moment(n, small) = &made.what {
            let kept = self.kept.get_mut(&made.item);
            if let Some(kept) = kept.filter(|kept| kept.key == made.key) {
                kept.moments.resize(MOMENTS, None);
                let previous = kept.moments[*n]
                    .as_ref()
                    .map_or(0, |t| t.size()[0] * t.size()[1] * 4);
                kept.moments[*n] = Some(texture("project moment", small));
                kept.bytes = kept.bytes - previous + small.rgba.len();
                self.make_room();
            }
            return;
        }
        let before = self.kept.remove(&made.item).filter(|b| b.key == made.key);
        let moments = before.map(|before| before.moments).unwrap_or_default();
        let (mut of, mut bytes) = (HashSet::new(), moment_bytes(&moments));
        let shown = match made.what {
            What::Picture(small, all) => {
                of = all;
                small.map(|small| {
                    bytes += small.rgba.len();
                    Shown::Image(texture("project cell", &small))
                })
            }
            What::Sound(peaks) => peaks.map(|peaks| {
                bytes += std::mem::size_of_val(peaks.as_slice());
                Shown::Sound(peaks)
            }),
            What::Moment(..) => None,
        };
        let kept = Kept {
            key: made.key,
            // (Looked at when it is seen: the file may be another one since.)
            generation: match of.is_empty() {
                true => u64::MAX,
                false => self.asked_in,
            },
            revision: made.revision,
            of,
            shown,
            large: made.large,
            moments,
            bytes,
            seen: self.frame,
        };
        self.kept.insert(made.item, kept);
        self.make_room();
    }

    /// Those not seen for the longest time go.
    fn make_room(&mut self) {
        let mut all: usize = self.kept.values().map(|k| k.bytes).sum();
        while all > BYTES || self.kept.len() > MAX_ENTRIES {
            let gone = (self.kept.iter())
                .min_by_key(|(_, k)| k.seen)
                .map(|(item, _)| item.clone());
            let Some(gone) = gone.and_then(|item| self.kept.remove(&item)) else {
                return;
            };
            all -= gone.bytes;
        }
    }

    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.kept.values().filter(|p| p.shown.is_some()).count()
    }

    #[cfg(test)]
    pub(crate) fn is_waiting(&self) -> bool {
        !self.before.is_empty()
    }
}

fn moment_bytes(moments: &[Option<TextureHandle>]) -> usize {
    let bytes = |t: &TextureHandle| t.size()[0] * t.size()[1] * 4;
    moments.iter().flatten().map(bytes).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(n: u8) -> Small {
        Small {
            size: [240, 135],
            rgba: vec![n; 240 * 135 * 4],
        }
    }

    #[test]
    fn hovering_samples_ten_different_frames_and_reuses_the_strip() {
        use bae_media::{
            AlphaMode, CpuFrame, EncodeSettings, FrameRate, MediaEncoders, PixelFormat, VideoCodec,
        };
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("colors.mov");
        let settings = EncodeSettings::new(&file, VideoCodec::Animation, 96, 54, FrameRate::FPS_30)
            .with_alpha(AlphaMode::Straight);
        let mut writer = MediaEncoders::builtin().create(&settings).unwrap();
        for n in 0..30 {
            writer
                .push_frame(&CpuFrame {
                    width: 96,
                    height: 54,
                    format: PixelFormat::Rgba8,
                    data: [n * 8, 64, 200, 255].repeat(96 * 54),
                    alpha: AlphaMode::Straight,
                    pixel_aspect: settings.pixel_aspect,
                    color: settings.color.clone(),
                })
                .unwrap();
        }
        writer.finish().unwrap();
        let cells = Cells::default();
        cells.cache.set(dir.path().to_path_buf()).unwrap();
        let video = Video {
            item: PrimPath::new("/assets/colors").unwrap(),
            file: file.clone(),
            key: 5,
            ctx: Context::default(),
        };
        let sample = || {
            cells.moments(&video, &|| true);
            let mut reds = [0; MOMENTS];
            let mut ready = cells.made.lock().unwrap();
            assert_eq!(ready.len(), MOMENTS);
            for made in ready.drain(..) {
                let What::Moment(index, image) = made.what else {
                    panic!("expected a video frame")
                };
                reds[index] = image.rgba[0];
            }
            assert!(reds.windows(2).all(|pair| pair[0] < pair[1]), "{reds:?}");
        };
        sample();
        std::fs::write(&file, b"invalid movie").unwrap();
        sample();
    }

    #[test]
    fn the_pictures_of_a_video_are_one_on_the_disk() {
        let all: Vec<Small> = (0..MOMENTS as u8).map(small).collect();
        let joined = join(&all).unwrap();
        assert_eq!(joined.size, [2400, 135]);
        assert_eq!(cut(&joined), all);
        let mut order: Vec<usize> = in_turn().collect();
        assert_eq!(order[..3], [1, 5, 9]);
        order.sort_unstable();
        assert_eq!(order, (0..MOMENTS).collect::<Vec<_>>());
    }

    /// A cell is seen while the pictures of others come: what was not seen for the longest time
    /// goes, and no more is kept than there is room for.
    #[test]
    fn those_not_seen_for_the_longest_time_make_room() {
        let (ctx, mut cells) = (Context::default(), CellPictures::default());
        let item = |i: usize| PrimPath::new(&format!("/assets/i{i}")).unwrap();
        let most = BYTES / small(0).rgba.len();
        for i in 0..most + 20 {
            cells.frame += 1;
            if let Some(first) = cells.kept.get_mut(&item(0)) {
                first.seen = cells.frame;
            }
            let made = Made {
                large: true,
                item: item(i),
                key: 1,
                revision: 0,
                what: What::Picture(Some(small(1)), HashSet::new()),
            };
            cells.put(&ctx, made);
        }
        assert_eq!(cells.kept.len(), most);
        assert!(cells.kept.contains_key(&item(0)) && !cells.kept.contains_key(&item(1)));

        // The nearest that is there; one of another file is not taken.
        let last = item(most + 19);
        for (n, key) in [(2, 1), (7, 1), (4, 9)] {
            let what = What::Moment(n, small(n as u8));
            let made = Made {
                large: true,
                item: last.clone(),
                key,
                revision: 0,
                what,
            };
            cells.put(&ctx, made);
        }
        let there = |cells: &CellPictures, n: usize| {
            cells.kept[&last].moments[n].as_ref().map(TextureHandle::id)
        };
        let (two, seven) = (there(&cells, 2), there(&cells, 7));
        assert!(two.is_some() && seven.is_some() && there(&cells, 4).is_none());
        for (at, near) in [(0.0, two), (0.4, two), (0.6, seven), (1.0, seven)] {
            assert_eq!(cells.moment(&last, at).map(TextureHandle::id), near, "{at}");
        }
    }

    #[test]
    fn pending_thumbnails_stop_at_the_upload_limit() {
        let ctx = Context::default();
        let cells = Cells::default();
        for n in 0..MAX_PENDING + 1 {
            let item = PrimPath::new(&format!("/assets/a{n}")).unwrap();
            cells.tell(
                Made {
                    item,
                    key: 0,
                    revision: 0,
                    large: false,
                    what: What::Sound(None),
                },
                &ctx,
                &|| true,
            );
        }
        assert_eq!(cells.made.lock().unwrap().len(), MAX_PENDING);
        assert!(!cells.work());
    }

    #[test]
    fn icon_cache_counts_each_video_sample_once() {
        let ctx = Context::default();
        let mut cells = CellPictures::default();
        let item = PrimPath::new("/assets/sample").unwrap();
        let still = What::Picture(Some(small(0)), HashSet::new());
        for what in [still, What::Moment(1, small(1)), What::Moment(1, small(2))] {
            cells.put(
                &ctx,
                Made {
                    large: true,
                    item: item.clone(),
                    key: 1,
                    revision: 0,
                    what,
                },
            );
        }
        assert_eq!(cells.kept[&item].bytes, 2 * small(0).rgba.len());
    }

    #[test]
    fn icon_cache_drops_results_from_the_previous_project() {
        let cells = Cells::default();
        let item = PrimPath::new("/comps/one").unwrap();
        let picture = What::Picture(Some(small(0)), HashSet::new());
        cells.tell(
            Made {
                item,
                key: 0,
                revision: 0,
                large: true,
                what: picture,
            },
            &Context::default(),
            &|| true,
        );
        cells.forget();
        assert!(cells.made.lock().unwrap().is_empty());
    }
}
