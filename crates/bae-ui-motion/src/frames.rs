//! Pictures of frames: the console's camera ([`crate::quick_apply`]) and Composition ▸ Keep Frame
//! in Gallery draw the frame at the current time and keep it, a PNG with its transparency; the
//! gallery shows what was kept, copies it, saves it elsewhere or deletes it. AE's four snapshots
//! (F5–F8) are for one look and are gone with the program.
//!
//! A frame is drawn on a thread of its own from the project as it is when it is asked for.

mod window;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use bae_app::Resources;
use bae_media::{AlphaMode, ColorInfo, CpuFrame, EncodeSettings, PixelFormat, VideoCodec};
use bae_model::ColdSort as _;
use bae_ui::action::ids::NOTICE;
use bae_ui::files::{SaveRequest, SharedFilePicker};
use bae_ui::{ActionHandler, ActionInfo, DialogHost, Invocation, PanelContext, i18n, tr};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::common;
use crate::script_services::Desktop;

/// Draws the frame at the current time and keeps it; with `to` it goes to the `clipboard`, or into
/// a file that is asked for (`png`, `jpg`), instead.
pub(crate) const KEEP: &str = "motion.comp.keep_frame";
/// Opens the gallery; with `do`, what one of its buttons does after the pass (a file panel cannot
/// open while the window is drawn).
pub(crate) const OPEN: &str = "motion.comp.frame_gallery";
pub(crate) const KEEP_TITLE: &str = "Keep Frame in Gallery";
pub(crate) const GALLERY: &str = "Frame Gallery";

const JPEG_QUALITY: u8 = 95;

/// What is done with a picture, as the menus call it and as [`KEEP`] and [`OPEN`] are asked for it.
pub(crate) const KINDS: [(&str, &str); 3] = [
    ("Copy to Clipboard", "clipboard"),
    ("Save to PNG", "png"),
    ("Save to JPG", "jpg"),
];

/// Where kept frames go and what they are called: the console's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Naming {
    /// `None`: BAE's own folder.
    pub folder: Option<PathBuf>,
    /// With the words in brackets of [`called`].
    pub name: String,
    /// The composition's full size, whatever the viewer shows.
    pub full_resolution: bool,
}

impl Default for Naming {
    fn default() -> Self {
        Naming {
            folder: None,
            name: "[project]_[comp]_[date]_[time]".to_owned(),
            full_resolution: false,
        }
    }
}

/// `pattern` with what its words stand for.
fn called(pattern: &str, project: &str, comp: &str, layer: &str) -> String {
    let now = chrono::Local::now();
    let date = now.format("%Y-%m-%d").to_string();
    let time = now.format("%H.%M.%S").to_string();
    let words = [
        ("[project]", project),
        ("[comp]", comp),
        ("[layer]", layer),
        ("[date]", &date),
        ("[time]", &time),
    ];
    let mut name = pattern.to_owned();
    for (word, is) in words {
        name = name.replace(word, is);
    }
    let name: String = name.chars().take(120).collect();
    crate::render_queue::sanitize(&name)
}

/// A kept frame.
#[derive(Clone, Debug, PartialEq)]
struct Picture {
    path: PathBuf,
    bytes: u64,
    at: SystemTime,
}

/// What is done with a frame that is drawn.
enum To {
    /// It is kept in this folder, called this.
    Gallery(PathBuf, String),
    Clipboard,
    File(PathBuf),
}

pub(crate) struct Gallery {
    desktop: Desktop,
    /// BAE's own folder, and where small pictures are kept from one time to the next.
    folder: Mutex<Option<PathBuf>>,
    small: Mutex<Option<PathBuf>>,
    naming: Mutex<Naming>,
    /// A frame came since the window looked.
    new: Arc<std::sync::atomic::AtomicBool>,
    open: Mutex<Option<window::Open>>,
}

/// The pictures in `folder`, the newest first.
fn kept(folder: &Path) -> Vec<Picture> {
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut all: Vec<Picture> = files
        .filter_map(|file| {
            let file = file.ok()?;
            let path = file.path();
            let meta = file.metadata().ok().filter(std::fs::Metadata::is_file)?;
            path.extension().filter(|e| *e == "png")?;
            Some(Picture {
                path,
                bytes: meta.len(),
                at: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            })
        })
        .collect();
    all.cold_sort_by(|a, b| (b.at, &b.path).cmp(&(a.at, &a.path)));
    all
}

/// A `kind` file called `name` in `folder` that is not there yet.
fn free(folder: &Path, name: &str, kind: &str) -> PathBuf {
    let numbered = |n: u32| match n {
        1 => folder.join(format!("{name}.{kind}")),
        n => folder.join(format!("{name} {n}.{kind}")),
    };
    let there = |path: &PathBuf| !path.exists();
    (1..)
        .map(numbered)
        .find(there)
        .expect("some number is free")
}

/// The picture in `file`, straight, 8 bits a channel.
fn read(file: &Path) -> Result<CpuFrame, String> {
    let (width, height, data) = bae_render::png_out::read_rgba8(file).map_err(|e| e.to_string())?;
    Ok(CpuFrame {
        width,
        height,
        format: PixelFormat::Rgba8,
        data,
        alpha: AlphaMode::Straight,
        color: ColorInfo::srgb(),
        pixel_aspect: Default::default(),
    })
}

/// Writes the picture `from` to `to`, as a JPEG over black where that ends in `.jpg`.
fn write(from: &Path, to: &Path) -> Result<(), String> {
    let kind = to.extension().map(|e| e.to_string_lossy().to_lowercase());
    if !matches!(kind.as_deref(), Some("jpg" | "jpeg")) {
        std::fs::copy(from, to).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let mut frame = read(from)?;
    for pixel in frame.data.as_chunks_mut::<4>().0 {
        *pixel = over_black(*pixel);
    }
    frame.alpha = AlphaMode::Opaque;
    let codec = VideoCodec::Jpeg(JPEG_QUALITY);
    let rate = bae_model::FrameRate::FPS_30;
    let settings = EncodeSettings::new(to, codec, frame.width, frame.height, rate);
    bae_media::export::write_image_file(&settings, to, &frame).map_err(|e| e.to_string())?;
    Ok(())
}

fn over_black([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    let over = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
    [over(r), over(g), over(b), 255]
}

/// Puts the picture in the PNG `from` on the clipboard.
fn copy(from: &Path) -> Result<(), String> {
    let png = std::fs::read(from).map_err(|e| e.to_string())?;
    let frame = read(from)?;
    let shown = frame.data.as_chunks::<4>().0.iter().map(|p| over_black(*p));
    match bae_platform::clipboard::copy_picture(png, [frame.width, frame.height], shown) {
        true => Ok(()),
        false => Err(tr("Another program is using the clipboard.").to_owned()),
    }
}

impl Gallery {
    /// Where frames are kept.
    fn folder(&self) -> Option<PathBuf> {
        let chosen = self.naming.lock().unwrap().folder.clone();
        chosen.or_else(|| self.folder.lock().unwrap().clone())
    }

    fn show(&self) {
        let mut open = self.open.lock().unwrap();
        if open.is_none() {
            let pictures = self.folder().map(|f| kept(&f)).unwrap_or_default();
            *open = Some(window::Open::new(
                pictures,
                self.small.lock().unwrap().clone(),
            ));
        }
    }

    /// Draws the current frame of the active composition for `to`.
    fn keep(&self, cx: &PanelContext<'_>, to: Option<&str>) {
        let session = common::session(cx.resources);
        let Some(info) = common::active_comp(cx.stage, &session) else {
            return crate::why::say(cx, KEEP, crate::why::NO_COMP);
        };
        let naming = self.naming.lock().unwrap().clone();
        let (time, layer, fixed) = {
            let s = session.lock();
            let layer = s.selected_layers.first().cloned();
            (s.active_time(), layer, s.fixed_resolution)
        };
        let factor = match naming.full_resolution || !fixed {
            true => 1,
            false => crate::viewer::comp_steps(cx.stage, &info.path)[0],
        };
        let project = cx.resources.get::<bae_ui::files::ProjectFile>();
        let project = project.and_then(|p| p.named());
        let project = (project.as_deref().and_then(Path::file_stem))
            .map_or_else(|| tr("Untitled Project").into(), |p| p.to_string_lossy());
        let layer = layer.map(|l| bae_motion::query::display_name_of(cx.stage, &l));
        let layer = layer.unwrap_or_default();
        let name = called(&naming.name, &project, &info.name, &layer);
        let to = match to {
            Some("clipboard") => To::Clipboard,
            Some(kind) => match ask(cx.resources, &format!("{name}.{kind}")) {
                Some(path) => To::File(path),
                None => return,
            },
            None => match self.folder() {
                Some(folder) => To::Gallery(folder, name),
                None => return,
            },
        };
        let read = cx.stage.snapshot_reader();
        let (desktop, new) = (self.desktop.clone(), self.new.clone());
        let actions = cx.resources.get::<bae_ui::action::Actions>().cloned();
        let draw = move || -> Result<String, String> {
            let stage = read().map_err(|e| e.to_string())?;
            let image = desktop.picture(&stage, &info.path, time, factor)?;
            put(&image, to, factor)
        };
        let thread = std::thread::Builder::new().name("keep-frame".into());
        let started = thread.spawn(move || {
            let said = draw().unwrap_or_else(|error| {
                tracing::warn!("a frame is not kept: {error}");
                error
            });
            new.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(actions) = actions {
                actions.send(Invocation::with_params(NOTICE, json!({"text": said})));
            }
        });
        if let Err(error) = started {
            tracing::warn!("a frame is not kept: {error}");
        }
    }

    /// What the window's button `what` does with the chosen pictures.
    fn work(&self, cx: &PanelContext<'_>, what: &str) {
        let chosen = match &*self.open.lock().unwrap() {
            Some(open) => open.chosen(),
            None => return,
        };
        let done = match (what, chosen.as_slice()) {
            ("clipboard", [one, ..]) => copy(one).map(|()| tr("Copied").to_owned()),
            ("png" | "jpg", [one]) => save(cx.resources, one, what),
            ("png" | "jpg", [_, ..]) => save_all(cx.resources, &chosen, what),
            _ => return,
        };
        let text = done.unwrap_or_else(|error| error);
        if !text.is_empty() {
            let actions = cx.resources.get::<bae_ui::action::Actions>();
            if let Some(actions) = actions {
                actions.send(Invocation::with_params(NOTICE, json!({"text": text})));
            }
        }
    }
}

/// Does what `to` says with a frame that was drawn at one `factor`th; what is told about it.
fn put(image: &bae_gpu::transfer::ImageData, to: To, factor: u32) -> Result<String, String> {
    let note = match factor {
        0 | 1 => None,
        2 => Some("Half"),
        3 => Some("Third"),
        4 => Some("Quarter"),
        _ => Some("Custom"),
    };
    let png = |path: &Path| {
        let written = bae_render::png_out::write_noted(path, image, note);
        // (It is logged as well: without the user's folders and the name of the project.)
        written.map_err(|e| e.to_string().replace(&*path.to_string_lossy(), "PNG"))
    };
    let (folder, name) = match to {
        To::Gallery(folder, name) => (folder, name),
        To::Clipboard => {
            let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
            let file = dir.path().join("frame.png");
            png(&file)?;
            copy(&file)?;
            return Ok(tr("Copied").to_owned());
        }
        To::File(path) => {
            let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
            let file = dir.path().join("frame.png");
            png(&file)?;
            write(&file, &path)?;
            return Ok(saved(&path));
        }
    };
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // (Under another name until it is whole.)
    let to = free(&folder, &name, "png");
    let half = to.with_extension("part");
    png(&half)?;
    std::fs::rename(&half, &to).map_err(|e| e.to_string())?;
    Ok(saved(&to))
}

fn saved(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    tr("Saved: {name}").replace("{name}", &name)
}

/// Asks where a picture called `name` goes.
fn ask(resources: &Resources, name: &str) -> Option<PathBuf> {
    let jpg = name.ends_with(".jpg");
    let (label, kinds) = match jpg {
        true => ("JPEG Image", ["jpg", "jpeg"].as_slice()),
        false => ("PNG Image", ["png"].as_slice()),
    };
    let kinds = kinds.iter().map(|k| (*k).to_owned()).collect();
    let request = SaveRequest {
        title: tr("Save Picture").to_owned(),
        filters: vec![(tr(label).to_owned(), kinds)],
        directory: None,
        file_name: name.to_owned(),
    };
    SharedFilePicker::save(resources, &request)
}

/// Saves `from` as a `kind` where the user says; what is told about it.
fn save(resources: &Resources, from: &Path, kind: &str) -> Result<String, String> {
    let name = from.file_stem().unwrap_or_default().to_string_lossy();
    let Some(to) = ask(resources, &format!("{name}.{kind}")) else {
        return Ok(String::new());
    };
    write(from, &to)?;
    Ok(saved(&to))
}

/// Saves all of `from` into a folder that is asked for.
fn save_all(resources: &Resources, from: &[PathBuf], kind: &str) -> Result<String, String> {
    let picker = resources.get::<SharedFilePicker>().cloned();
    let folder = picker.and_then(|p| p.0.pick_folder(tr("Save Pictures In")));
    let Some(folder) = folder else {
        return Ok(String::new());
    };
    for one in from {
        let name = one.file_stem().unwrap_or_default().to_string_lossy();
        write(one, &free(&folder, &name, kind))?;
    }
    let count = from.len().to_string();
    Ok(tr("{n} pictures saved").replace("{n}", &count))
}

/// How large the picture in `file` is, and whether it was drawn in full.
fn about(file: &Path) -> String {
    match bae_render::png_out::about(file) {
        Ok((width, height, drawn)) => {
            let drawn = drawn.as_deref().unwrap_or("Full");
            format!("{}: {width}x{height}", tr(drawn))
        }
        Err(_) => String::new(),
    }
}

impl ActionHandler for Gallery {
    fn actions(&self) -> Vec<String> {
        vec![KEEP.to_owned(), OPEN.to_owned()]
    }

    fn workspace(&self) -> Option<&str> {
        Some(crate::menus::WORKSPACE)
    }

    fn handle(&self, inv: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        match inv.params["do"].as_str() {
            _ if inv.id == KEEP => self.keep(cx, inv.params["to"].as_str()),
            Some(what) => self.work(cx, what),
            None => self.show(),
        }
        true
    }
}

impl DialogHost for Gallery {
    fn is_open(&self, _: &Resources) -> bool {
        self.open.lock().unwrap().is_some()
    }

    fn ui(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>) {
        let Some(mut open) = self.open.lock().unwrap().take() else {
            return;
        };
        if self.new.swap(false, std::sync::atomic::Ordering::Relaxed) {
            open.have(self.folder().map(|f| kept(&f)).unwrap_or_default());
        }
        let light = crate::quick_apply::light(cx.resources);
        match window::show(ctx, &mut open, light) {
            Some(window::Done::Closed) => return,
            Some(window::Done::Ask(what)) => cx.invoke_with(OPEN, json!({"do": what})),
            None => {}
        }
        *self.open.lock().unwrap() = Some(open);
    }
}

/// The console's settings for pictures are these now.
pub(crate) fn set_naming(resources: &Resources, naming: Naming) {
    if let Some(gallery) = resources.get::<Arc<Gallery>>() {
        *gallery.naming.lock().unwrap() = naming;
    }
}

/// Forgets the small pictures that are kept to show the gallery at once.
pub(crate) fn clear_small(resources: &Resources) {
    let small = resources.get::<Arc<Gallery>>();
    let small = small.and_then(|g| g.small.lock().unwrap().clone());
    if let Some(folder) = small.filter(|f| f.exists())
        && let Err(error) = std::fs::remove_dir_all(&folder)
    {
        tracing::warn!("small pictures stay: {error}");
    }
}

/// Where the pictures are kept (the shell, at start-up).
pub fn register_frame_gallery(app: &bae_app::App, folder: PathBuf) {
    if let Some(gallery) = app.resource::<Arc<Gallery>>() {
        *gallery.small.lock().unwrap() = Some(folder.join("small"));
        *gallery.folder.lock().unwrap() = Some(folder);
    }
}

pub(crate) fn register(app: &mut bae_app::AppBuilder) {
    i18n::register(ZH);
    let desktop = app.resource::<Desktop>().expect("script services").clone();
    let gallery = Arc::new(Gallery {
        desktop,
        folder: Mutex::default(),
        small: Mutex::default(),
        naming: Mutex::default(),
        new: Arc::default(),
        open: Mutex::default(),
    });
    app.insert_resource(gallery.clone());
    let _ = app.register(KEEP, ActionInfo::new(KEEP_TITLE));
    let _ = app.register(OPEN, ActionInfo::new("Frame Gallery..."));
    let id = "bae-ui-motion.frame-gallery";
    let _ = app.register_arc::<dyn ActionHandler>(id, gallery.clone());
    let _ = app.register_arc::<dyn DialogHost>(id, gallery);
}

pub(crate) const ZH: &[(&str, &str)] = &[
    (GALLERY, "截图图库"),
    ("Copied", "已复制"),
    ("Maximize", "最大化"),
    ("{n} pictures saved", "已保存 {n} 张"),
    ("Actual Size", "实际大小"),
    ("Save as PNG", "存为 PNG"),
    ("Save as JPG", "存为 JPG"),
    ("List on the Other Side", "列表换到另一边"),
    ("Saved: {name}", "已保存：{name}"),
    ("Save Picture", "保存图片"),
    ("Save Pictures In", "把图片保存到"),
    ("PNG Image", "PNG 图片"),
    ("JPEG Image", "JPEG 图片"),
    (
        "Another program is using the clipboard.",
        "剪贴板正被别的程序占用。",
    ),
];

#[cfg(test)]
mod tests;
