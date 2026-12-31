//! The gallery's window: the kept pictures one below the other, the chosen one large beside them,
//! and what can be done with it. Laid out as FX Console 1.0.7's gallery, in points.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use bae_ui::native_menu::{self, Item};
use bae_ui::theme::Face;
use bae_ui::{Accessible as _, tr};
use egui::{
    Align2, Color32, ColorImage, Event, Id, Key, Modifiers, Order, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2, pos2, vec2,
};

use super::Picture;
use crate::quick_apply::look::{Look, Symbol, letters, scroll_bar, symbol};

const SIZE: Vec2 = vec2(960.0, 540.0);
const BAR: f32 = 40.0;
/// What is free around the list and the large picture.
const EDGE: f32 = 8.0;
/// The list with the room for its button, how narrow it gets, and the line that is pulled.
const LIST: f32 = 235.0;
const LEAST: f32 = 120.0;
const LINE: f32 = 3.0;
/// The room beside the pictures in the list, and what is between two.
const BESIDE: f32 = 20.0;
const GAP: f32 = 9.0;
/// The button that puts the list on the other side.
const SWAP: Vec2 = vec2(18.0, 24.0);
/// The pixels a small picture and a large one are made with.
const SMALL_ROOM: [u32; 2] = [430, 242];
const LARGE_ROOM: [u32; 2] = [3840, 2160];

pub(super) enum Done {
    Closed,
    /// What [`super::OPEN`] is asked to do.
    Ask(&'static str),
}

/// A picture as it is drawn, by its file and whether it is the large one.
type Which = (PathBuf, bool);

/// The gallery is open.
pub(super) struct Open {
    pictures: Vec<Picture>,
    /// The chosen ones, as they are in the list, and the one the arrows and Shift go on from.
    chosen: Vec<PathBuf>,
    last: Option<PathBuf>,
    /// `None`: it is being read, or could not be.
    textures: HashMap<Which, Option<TextureHandle>>,
    loaded: bae_ui::LoadedInto,
    ask: Option<mpsc::Sender<Which>>,
    read: Option<mpsc::Receiver<(Which, Option<ColorImage>)>>,
    /// Where small pictures are kept.
    small: Option<PathBuf>,
    /// The list is on the right.
    swapped: bool,
    /// It fills BAE's window.
    whole: bool,
    /// How wide the list is.
    list: f32,
    /// The large pictures that are shown pixel for pixel, and how far each is moved.
    zoom: HashMap<PathBuf, Vec2>,
    /// What is said about each that was shown large.
    about: HashMap<PathBuf, String>,
    offset: f32,
    /// The one the list is to be moved to.
    reveal: Option<PathBuf>,
    at: Option<egui::Pos2>,
}

impl Open {
    pub fn new(pictures: Vec<Picture>, small: Option<PathBuf>) -> Self {
        let first = pictures.first().map(|p| p.path.clone());
        Open {
            pictures,
            chosen: first.iter().cloned().collect(),
            last: first,
            textures: HashMap::new(),
            loaded: bae_ui::LoadedInto::default(),
            ask: None,
            read: None,
            small,
            swapped: false,
            whole: false,
            list: LIST,
            zoom: HashMap::new(),
            about: HashMap::new(),
            offset: 0.0,
            reveal: None,
            at: None,
        }
    }

    pub fn chosen(&self) -> Vec<PathBuf> {
        self.chosen.clone()
    }

    /// `all` is there now, the newest just came and is shown.
    pub fn have(&mut self, all: Vec<Picture>) {
        self.pictures = all;
        let first = self.pictures.first().map(|p| p.path.clone());
        self.choose(first, false);
    }

    fn place(&self, path: Option<&PathBuf>) -> Option<usize> {
        self.pictures.iter().position(|p| Some(&p.path) == path)
    }

    /// Chooses `path`, or with `more` all from the last chosen one to it.
    fn choose(&mut self, path: Option<PathBuf>, more: bool) {
        self.reveal.clone_from(&path);
        self.chosen = match (self.place(self.last.as_ref()), self.place(path.as_ref())) {
            (Some(from), Some(to)) if more => {
                let range = &self.pictures[from.min(to)..=from.max(to)];
                range.iter().map(|p| p.path.clone()).collect()
            }
            _ => {
                self.last.clone_from(&path);
                path.into_iter().collect()
            }
        };
    }

    /// Chooses the one `by` further on.
    fn step(&mut self, by: isize) {
        let at = self.place(self.last.as_ref()).unwrap_or(0);
        let last = self.pictures.len().saturating_sub(1);
        let to = self.pictures.get(at.saturating_add_signed(by).min(last));
        self.choose(to.map(|p| p.path.clone()), false);
    }

    /// Deletes `gone`; where they were chosen, the next one is.
    fn delete(&mut self, gone: &[PathBuf]) {
        let at = self.place(gone.first()).unwrap_or(0);
        for path in gone {
            if let Err(error) = std::fs::remove_file(path) {
                tracing::warn!("a picture stays: {error}");
            }
        }
        self.pictures
            .retain(|p| !gone.contains(&p.path) || p.path.exists());
        self.textures.retain(|(path, _), _| !gone.contains(path));
        self.chosen.retain(|c| !gone.contains(c));
        if self.chosen.is_empty() {
            let next = self.pictures.get(at).or(self.pictures.last());
            self.choose(next.map(|p| p.path.clone()), false);
        }
    }

    fn delete_chosen(&mut self) {
        self.delete(&self.chosen());
    }

    /// The picture of `which`, asked for when it is not there yet.
    fn texture(&mut self, ctx: &egui::Context, which: Which) -> Option<TextureHandle> {
        if let Some(texture) = self.textures.get(&which) {
            return texture.clone();
        }
        if self.ask.is_none() {
            let (ask, asked) = mpsc::channel::<Which>();
            let (tell, read) = mpsc::channel();
            let (ctx, small) = (ctx.clone(), self.small.clone());
            let thread = std::thread::Builder::new().name("frame-gallery".into());
            // (It ends with the window, which has the other end.)
            let _ = thread.spawn(move || {
                bae_gpu::warm_up::lower_priority();
                for which in asked {
                    let image = match which.1 {
                        true => made(&which.0, LARGE_ROOM),
                        false => kept_small(&which.0, small.as_deref()),
                    };
                    let image = image.map(|(size, rgba)| {
                        ColorImage::from_rgba_premultiplied(size.map(|s| s as usize), &rgba)
                    });
                    if tell.send((which, image)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
            (self.ask, self.read) = (Some(ask), Some(read));
        }
        if let Some(ask) = &self.ask {
            let _ = ask.send(which.clone());
        }
        self.textures.insert(which, None);
        None
    }

    /// Takes over what was read, and lets go of large ones not looked at any more.
    fn take_read(&mut self, ctx: &egui::Context) {
        if self.loaded.another(ctx) {
            self.textures.clear();
            (self.ask, self.read) = (None, None);
        }
        let read = self.read.iter().flat_map(mpsc::Receiver::try_iter);
        for (which, image) in read {
            let options = egui::TextureOptions::LINEAR;
            let texture = image.map(|i| ctx.load_texture("kept frame", i, options));
            self.textures.insert(which, texture);
        }
        self.textures
            .retain(|(path, large), _| !large || self.chosen.contains(path));
    }
}

type Pixels = ([u32; 2], Vec<u8>);

/// The picture in `file` within `room`, premultiplied.
fn made(file: &Path, room: [u32; 2]) -> Option<Pixels> {
    let frame = super::read(file).ok()?;
    let small = bae_media::small::shrink(&frame, room, |c| c);
    Some((small.size, small.rgba))
}

/// The small picture of `file`, from `folder` when it was made before.
fn kept_small(file: &Path, folder: Option<&Path>) -> Option<Pixels> {
    let meta = std::fs::metadata(file).ok()?;
    let at = meta.modified().ok()?;
    let at = at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    let name = file.file_stem()?.to_string_lossy();
    let small = folder.map(|f| f.join(format!("{name}-{at}-{}.png", meta.len())));
    if let Some((w, h, rgba)) =
        (small.as_ref()).and_then(|s| bae_render::png_out::read_rgba8(s).ok())
    {
        return Some(([w, h], rgba));
    }
    let (size, rgba) = made(file, SMALL_ROOM)?;
    if let Some(small) = small {
        let image = bae_gpu::transfer::ImageData {
            width: size[0],
            height: size[1],
            format: bae_gpu::wgpu::TextureFormat::Rgba8Unorm,
            bytes_per_row: size[0] * 4,
            data: rgba.clone(),
        };
        let _ = bae_render::png_out::write_rgba8(&small, &image);
    }
    Some((size, rgba))
}

fn id() -> Id {
    Id::new("bae-ui-motion.frame-gallery")
}

/// Draws the window.
pub(super) fn show(ctx: &egui::Context, open: &mut Open, light: bool) -> Option<Done> {
    open.take_read(ctx);
    let look = Look::of(light);
    let screen = ctx.content_rect();
    let first = open.at.is_none();
    let at = *open.at.get_or_insert(screen.center() - SIZE / 2.0);
    let rect = match open.whole {
        true => screen,
        false => Rect::from_min_size(at.max(screen.min).round(), SIZE),
    };
    bae_ui::dialog::block_background(ctx, id());
    let mut done = None;
    let area = egui::Area::new(id())
        .order(Order::Foreground)
        .fade_in(false)
        .constrain(false)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (_, drag) = ui.allocate_exact_size(rect.size(), Sense::click_and_drag());
            if drag.dragged() && !open.whole {
                open.at = Some(at + drag.drag_delta());
            }
            done = contents(ui, rect, open, look);
        });
    if first {
        ctx.move_to_top(area.response.layer_id);
    }
    done
}

fn contents(ui: &Ui, rect: Rect, open: &mut Open, look: &Look) -> Option<Done> {
    let mut done = match egui::Popup::is_any_open(ui.ctx()) {
        true => None,
        false => keys(ui, open),
    };
    let p = ui.painter();
    p.rect_filled(rect, 0.0, look.gallery);
    // The list and what is chosen beside it, a line between them.
    let inner = Rect::from_min_max(
        pos2(rect.left() + EDGE, rect.top() + BAR),
        rect.max - Vec2::splat(EDGE),
    );
    open.list = open.list.clamp(LEAST, inner.width() * 0.7).round();
    let (list, line, large) = match open.swapped {
        false => {
            let (list, rest) = inner.split_left_right_at_x(inner.left() + open.list);
            let (line, large) = rest.split_left_right_at_x(rest.left() + LINE);
            (list, line, large)
        }
        true => {
            // (A point narrower there.)
            let (rest, list) = inner.split_left_right_at_x(inner.right() + 1.0 - open.list);
            let (large, line) = rest.split_left_right_at_x(rest.right() - LINE);
            (list, line, large)
        }
    };
    p.rect_filled(list, 0.0, look.pictures);
    p.rect_filled(line, 0.0, look.pane);
    // (Between two as well.)
    let behind = if open.chosen.len() > 1 {
        look.gallery
    } else {
        look.pane
    };
    p.rect_filled(large, 0.0, behind);
    done = small_ones(ui, list, open, look).or(done);
    let chosen = open.chosen();
    for (path, place) in chosen.iter().zip(places(large, chosen.len())) {
        done = large_one(ui, place, path, open, look).or(done);
    }
    let handle = Rect::from_min_size(pos2(line.left(), line.center().y - 20.0), vec2(2.0, 40.0));
    p.rect_filled(handle, 0.0, look.handle);
    let pull = ui.interact(
        line.expand2(vec2(1.0, 0.0)),
        id().with("line"),
        Sense::drag(),
    );
    if pull.hovered() || pull.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let way = if open.swapped { -1.0 } else { 1.0 };
    open.list += pull.drag_delta().x * way;

    done = bar(ui, rect, open, look).or(done);
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, look.frame), StrokeKind::Inside);
    done
}

/// A symbol that is a button, with its name beside it when it is `named` at a place. `of`: what it
/// belongs to.
fn button(
    ui: &Ui,
    sign: Rect,
    which: Symbol,
    name: &str,
    named: Option<f32>,
    look: &Look,
    of: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    let baseline = sign.center().y.round() + 2.0;
    let word = |x: f32, color: Color32| {
        let (p, width) = (ui.painter(), f32::INFINITY);
        letters(p, x, baseline, name, 12.0, color, width)
    };
    let mut area = sign.expand(8.0);
    if let Some(x) = named {
        area.max.x = word(x, Color32::TRANSPARENT) + 4.0;
    }
    let response = ui
        .interact(area, id().with((which as u8, of)), Sense::click())
        .labeled(egui::WidgetType::Button, name);
    let ink = match response.hovered() {
        true => look.icon_on,
        false => look.word,
    };
    symbol(ui.painter(), which, sign, ink, look.gallery_bar);
    if let Some(x) = named {
        word(x, ink);
    }
    response
}

fn bar(ui: &Ui, rect: Rect, open: &mut Open, look: &Look) -> Option<Done> {
    let mut done = None;
    let (left, top, right) = (rect.left(), rect.top(), rect.right());
    let bar = Rect::from_min_max(rect.min, pos2(right, top + BAR));
    ui.painter().rect_filled(bar, 0.0, look.gallery_bar);
    let sign = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, top + y), vec2(w, h));
    let count = open.chosen.len();
    // (With how many are chosen beside it, a name begins further left.)
    let left = if count > 1 { left - 8.0 } else { left };
    let how_many = |response: &egui::Response| {
        if count > 1 {
            let (p, x) = (ui.painter(), response.rect.right() + 1.0);
            let text = format!("({count})");
            letters(p, x, top + 22.0, &text, 12.0, look.about, f32::INFINITY);
        }
    };
    if count > 0 {
        let at = sign(left + 16.0, 14.0, 13.0, 12.0);
        let export = button(
            ui,
            at,
            Symbol::Export,
            tr("Export"),
            Some(left + 35.0),
            look,
            0,
        );
        how_many(&export);
        let line = |label| Item::tagged(tr(label), true, "");
        let lines = || vec![line("Save as PNG"), line("Save as JPG")];
        if let Some(path) = native_menu::below(&export, id().with("export"), lines) {
            done = Some(Done::Ask(["png", "jpg"][path[0]]));
        }
        let at = sign(left + 107.0, 15.0, 10.0, 10.0);
        let delete = button(
            ui,
            at,
            Symbol::Delete,
            tr("Delete"),
            Some(left + 123.0),
            look,
            0,
        );
        how_many(&delete);
        if delete.clicked() {
            open.delete_chosen();
        }
    }
    if count == 1 {
        let at = sign(left + 200.0, 13.0, 12.0, 14.0);
        let copy = button(
            ui,
            at,
            Symbol::Copy,
            tr("Copy"),
            Some(left + 218.0),
            look,
            0,
        );
        if copy.clicked() {
            done = Some(Done::Ask("clipboard"));
        }
    }
    let which = if open.whole {
        Symbol::Part
    } else {
        Symbol::Whole
    };
    let at = sign(right - 55.0, 15.0, 10.0, 10.0);
    if button(ui, at, which, tr("Maximize"), None, look, 0).clicked() {
        open.whole = !open.whole;
    }
    let at = sign(right - 25.0, 15.0, 10.0, 10.0);
    if button(ui, at, Symbol::Close, tr("Close"), None, look, 0).clicked() {
        done = Some(Done::Closed);
    }
    done
}

fn keys(ui: &Ui, open: &mut Open) -> Option<Done> {
    let mut done = None;
    let mut step = 0;
    ui.input_mut(|i| {
        let none = Modifiers::NONE;
        for (key, by) in [
            (Key::ArrowLeft, -1),
            (Key::ArrowUp, -1),
            (Key::ArrowRight, 1),
            (Key::ArrowDown, 1),
        ] {
            step += by * i.count_and_consume_key(none, key) as isize;
        }
        if i.consume_key(none, Key::Delete) || i.consume_key(none, Key::Backspace) {
            open.delete_chosen();
        }
        let copies = i.events.iter().any(|e| matches!(e, Event::Copy));
        i.events.retain(|e| !matches!(e, Event::Copy));
        if copies || i.consume_key(Modifiers::COMMAND, Key::C) {
            done = Some(Done::Ask("clipboard"));
        }
        if i.consume_key(Modifiers::COMMAND, Key::S) {
            done = Some(Done::Ask("png"));
        }
        if i.consume_key(none, Key::Escape) {
            done = Some(Done::Closed);
        }
    });
    if step != 0 {
        open.step(step);
    }
    done
}

/// What the right button offers for `path`, one of `count`; whether they are to be deleted.
fn menu(response: &egui::Response, path: &Path, count: usize, done: &mut Option<Done>) -> bool {
    let reveal = match cfg!(target_os = "macos") {
        true => "Reveal in Finder",
        false => "Reveal in Explorer",
    };
    let lines = || -> Vec<Item> {
        let line = |label, on| Item::tagged(tr(label), on, "");
        let kinds = super::KINDS.iter();
        let kinds = kinds.map(|(label, what)| line(label, count == 1 || *what != "clipboard"));
        let more = [line("Delete", true), Item::Separator, line(reveal, true)];
        kinds.chain(more).collect()
    };
    const DELETE: usize = super::KINDS.len();
    match native_menu::context(response, lines).map(|path| path[0]) {
        Some(DELETE) => return true,
        Some(i) if i < DELETE => *done = Some(Done::Ask(super::KINDS[i].1)),
        Some(_) => bae_platform::reveal(path),
        None => {}
    }
    false
}

/// Where `n` pictures are large in `area`: two one above the other, then a second column.
fn places(area: Rect, n: usize) -> Vec<Rect> {
    let rows = (1..).find(|r| r * r >= n).unwrap_or(1);
    let columns = n.div_ceil(rows).max(1);
    let between = 2.0;
    let share = |all: f32, parts: usize| (all - between * (parts - 1) as f32) / parts as f32;
    let size = vec2(share(area.width(), columns), share(area.height(), rows));
    let place = |i: usize| {
        let at = vec2((i / rows) as f32, (i % rows) as f32);
        Rect::from_min_size(area.min + at * (size + Vec2::splat(between)), size)
    };
    (0..n).map(place).collect()
}

/// `size` as large as it goes into the middle of `area`.
fn fit(area: Rect, size: Vec2) -> Rect {
    let scale = (area.size() / size).min_elem();
    Rect::from_center_size(area.center(), size * scale)
}

fn picture(p: &egui::Painter, texture: &TextureHandle, at: Rect) {
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(texture.id(), at, uv, Color32::WHITE);
}

fn large_one(ui: &Ui, area: Rect, path: &PathBuf, open: &mut Open, look: &Look) -> Option<Done> {
    let mut done = None;
    ui.painter().rect_filled(area, 0.0, look.pane);
    let p = ui.painter().with_clip_rect(area);
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let response = ui
        .interact(area, id().with((path, "large")), Sense::click_and_drag())
        .labeled(egui::WidgetType::Image, &name);
    let large = open.texture(ui.ctx(), (path.clone(), true));
    // (The small one until the large one is read.)
    let small = open.texture(ui.ctx(), (path.clone(), false));
    if let Some(texture) = large.as_ref().or(small.as_ref()) {
        let size = texture.size_vec2();
        let at = match (open.zoom.get_mut(path), &large) {
            (Some(moved), Some(_)) => {
                let size = size / ui.pixels_per_point();
                let most = ((size - area.size()) / 2.0).max(Vec2::ZERO);
                *moved = (*moved + response.drag_delta()).clamp(-most, most);
                Rect::from_center_size(area.center() + *moved, size)
            }
            _ => fit(area, size),
        };
        picture(&p, texture, at);
    }
    if menu(&response, path, open.chosen.len(), &mut done) {
        open.delete(std::slice::from_ref(path));
    }

    // What it is called, and how large it is.
    let about = open.about.entry(path.clone());
    let about = &*about.or_insert_with(|| super::about(path));
    let font = bae_ui::theme::face(ui.ctx(), Face::Tahoma, 12.0);
    let (left, middle) = (area.left() + 10.0, area.top() + 17.5);
    let end = p.text(
        pos2(left, middle),
        Align2::LEFT_CENTER,
        &*name,
        font.clone(),
        look.word,
    );
    let beside = pos2(end.right() + 22.0, middle);
    p.text(beside, Align2::LEFT_CENTER, about, font, look.about);

    let sign = Rect::from_min_size(area.right_top() + vec2(-25.0, 7.0), vec2(17.0, 18.0));
    let (which, name) = match open.zoom.contains_key(path) {
        false => (Symbol::Enlarge, "Actual Size"),
        true => (Symbol::Reduce, "Fit"),
    };
    if button(ui, sign, which, tr(name), None, look, path).clicked() {
        match which {
            Symbol::Enlarge => open.zoom.insert(path.clone(), Vec2::ZERO),
            _ => open.zoom.remove(path),
        };
    }
    done
}

fn small_ones(ui: &Ui, list: Rect, open: &mut Open, look: &Look) -> Option<Done> {
    let mut done = None;
    let wide = list.width() - BESIDE;
    let tile = vec2(wide, (wide * 9.0 / 16.0).round());
    let step = tile.y + GAP;
    let full = open.pictures.len() as f32 * step;
    if ui.rect_contains_pointer(list) {
        open.offset -= ui.input(|i| i.smooth_scroll_delta().y);
    }
    let all: Vec<PathBuf> = open.pictures.iter().map(|p| p.path.clone()).collect();
    if let Some(shown) = open.reveal.take()
        && let Some(at) = open.place(Some(&shown))
    {
        let top = at as f32 * step;
        open.offset = open
            .offset
            .clamp((top + tile.y - list.height()).min(top), top);
    }
    let left = if open.swapped { BESIDE } else { 0.0 };
    let beside = if open.swapped {
        list.left()
    } else {
        list.right() - SWAP.x
    };

    // What is beside the pictures.
    let swap = Rect::from_min_size(pos2(beside, list.top()), SWAP);
    if full > list.height() {
        let track = Rect::from_min_max(swap.left_bottom(), pos2(swap.right(), list.bottom()));
        let sizes = [full, list.height()];
        scroll_bar(
            ui,
            id().with("scroll"),
            track,
            sizes,
            &mut open.offset,
            look,
        );
    }
    open.offset = open
        .offset
        .clamp(0.0, (full - list.height()).max(0.0))
        .round();
    let p = ui.painter();
    p.rect_filled(swap, 0.0, look.pane);
    p.rect_stroke(swap, 0.0, Stroke::new(1.0, look.swap), StrokeKind::Inside);
    let sign = Rect::from_min_size(swap.min + vec2(3.0, 4.0), vec2(12.0, 15.0));
    let response = ui
        .interact(swap, id().with("swap"), Sense::click())
        .labeled(egui::WidgetType::Button, tr("List on the Other Side"));
    let ink = match response.hovered() {
        true => look.word,
        false => look.icon_off,
    };
    symbol(p, Symbol::Swap, sign, ink, look.pane);
    if response.clicked() {
        open.swapped = !open.swapped;
    }

    let p = p.with_clip_rect(list);
    let mut gone = Vec::new();
    for (i, path) in all.iter().enumerate() {
        let y = list.top() + i as f32 * step - open.offset;
        let tile = Rect::from_min_size(pos2(list.left() + left, y), tile);
        if !tile.intersects(list) {
            continue;
        }
        let on = open.chosen.contains(path);
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let response = ui
            .interact(tile.intersect(list), id().with(path), Sense::click())
            .labeled_toggle(egui::WidgetType::SelectableLabel, &name, on);
        match open.texture(ui.ctx(), (path.clone(), false)) {
            Some(texture) => picture(&p, &texture, fit(tile, texture.size_vec2())),
            None => {
                let font = bae_ui::theme::face(ui.ctx(), Face::Arial, 10.0);
                let middle = Align2::CENTER_CENTER;
                p.text(tile.center(), middle, &*name, font, look.small);
            }
        }
        if on {
            let around = match open.swapped {
                true => tile.with_min_x(tile.left() - 1.0),
                false => tile.with_max_x(tile.right() + 1.0),
            };
            p.rect_stroke(
                around,
                0.0,
                Stroke::new(1.0, look.chosen),
                StrokeKind::Inside,
            );
        }
        if response.clicked() || (response.secondary_clicked() && !on) {
            let more = ui.input(|i| i.modifiers.shift);
            open.choose(Some(path.clone()), more);
        }
        // (It is there while the pointer is on the picture.)
        let cross = Rect::from_min_size(tile.right_bottom() - vec2(15.0, 16.0), Vec2::splat(10.0));
        if response.contains_pointer() {
            let around = cross.expand(5.0).intersect(list);
            let delete = ui
                .interact(around, id().with((path, "delete")), Sense::click())
                .labeled(egui::WidgetType::Button, tr("Delete"));
            let ink = match delete.hovered() {
                true => look.icon_on,
                false => look.icon_on.gamma_multiply(0.7),
            };
            symbol(&p, Symbol::Delete, cross, ink, look.pane);
            if delete.clicked() {
                gone = vec![path.clone()];
            }
        }
        if menu(&response, path, open.chosen.len(), &mut done) {
            gone = open.chosen();
        }
    }
    if !gone.is_empty() {
        open.delete(&gone);
    }
    done
}
