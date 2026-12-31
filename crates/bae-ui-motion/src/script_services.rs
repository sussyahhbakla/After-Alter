//! Desktop services for user-run JSX files. Plugin entries have no access to these.
mod actions;
#[cfg(test)]
mod call_system_tests;
#[cfg(test)]
mod footage_tests;
mod sockets;
#[cfg(test)]
pub(crate) mod test_app;
mod text;
pub use actions::{Menus, Requests, keep_project};
use bae_model::ColdSort as _;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

use bae_catalog::script::{menu_command, menu_item, script_id};
use bae_model::{PrimPath, Stage};
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, String>;
type Settings = BTreeMap<String, BTreeMap<String, String>>;

/// `app.settings` limits: one value, and all sections, keys and values
/// together. Each save rewrites the whole file on the thread that runs the
/// script, so its size bounds that cost.
const MAX_SETTING_BYTES: usize = 1 << 20;
const MAX_SETTINGS_BYTES: usize = 4 << 20;

fn settings_bytes(settings: &Settings) -> usize {
    settings
        .iter()
        .map(|(section, keys)| {
            section.len()
                + keys
                    .iter()
                    .map(|(key, value)| key.len() + value.len())
                    .sum::<usize>()
        })
        .sum()
}

/// Reads the scripts' settings file. One that cannot be read or parsed is
/// moved aside to `<file>.corrupt` (kept for the user) and scripts start
/// from no settings, instead of every setting call failing until someone
/// deletes the file.
fn load_settings(file: Option<&Path>) -> Settings {
    let Some(file) = file else {
        return Settings::default();
    };
    let error = match std::fs::read(file) {
        Ok(bytes) => match bae_model::read_json(&bytes) {
            Ok(settings) => return settings,
            Err(e) => e.to_string(),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::default(),
        Err(e) => e.to_string(),
    };
    let backup = file.with_extension("json.corrupt");
    let moved = std::fs::rename(file, &backup);
    tracing::warn!(
        file = %file.display(),
        backup = %backup.display(),
        moved = moved.is_ok(),
        "script settings unreadable ({error}); starting with none"
    );
    Settings::default()
}

/// AE's Preferences > Scripting & Expressions > "Allow Scripts to Write Files
/// and Access Network". Off by default, as in AE: scripts read any file, and
/// writing, deleting, renaming, `system.callSystem` and the network need it.
pub const WRITE_FILES_PREF: &str = "scripting_expressions.allow_scripts_to_write_files";

/// AE's error (`$$$/AE/BEE/LStr/0740`) for a write while the preference is off.
pub const PERMISSION_DENIED: &str = "Permission denied (is Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network enabled?)";

/// Text a script reads in one go; bounds memory before it is copied into QuickJS.
const READ_LIMIT: usize = 16 << 20;

/// `a/./b/../c` as `a/c`, without following links (ExtendScript names files
/// this way; `..` above the root stays at the root).
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if out.parent().is_some() {
                    out.pop();
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// `Folder.current` before a script sets it: in AE, the folder that holds the
/// application (`/Applications/Adobe After Effects 2026`).
fn app_folder() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let bundle = exe
        .ancestors()
        .find(|p| p.extension().is_some_and(|x| x == "app"));
    bundle
        .unwrap_or(&exe)
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// ExtendScript's `Folder.desktop`, `Folder.userData` … as AE 26 names them.
fn known_folder(name: &str) -> Option<PathBuf> {
    use bae_platform::dirs;
    let env = |key: &str| std::env::var_os(key).map(PathBuf::from);
    let exe = std::env::current_exe().ok();
    // Scripts do not ask whether there is one. A Linux without a desktop may have none.
    let without = || dirs::home_dir().filter(|_| cfg!(target_os = "linux"));
    Some(match name {
        "home" => dirs::home_dir()?,
        "desktop" => dirs::desktop_dir().or_else(without)?,
        "myDocuments" => dirs::documents_dir().or_else(without)?,
        "userData" => dirs::user_config_dir()?,
        // macOS: `$TMPDIR/TemporaryItems`, as AE reports it.
        "temp" if cfg!(target_os = "macos") => std::env::temp_dir().join("TemporaryItems"),
        "temp" => std::env::temp_dir(),
        "trash" if cfg!(target_os = "macos") => dirs::home_dir()?.join(".Trash"),
        "trash" if cfg!(target_os = "linux") => dirs::user_data_dir()?.join("Trash/files"),
        "appData" | "commonFiles" if cfg!(target_os = "macos") => {
            PathBuf::from("/Library/Application Support")
        }
        // For everybody on this computer there, where a script may write. Here only the user's own
        // folders are such.
        "appData" | "commonFiles" if cfg!(target_os = "linux") => {
            let common = bae_platform::AppDirs::resolve().ok()?.data.join("Common");
            _ = std::fs::create_dir_all(&common);
            common
        }
        "appData" => env("ProgramData")?,
        "commonFiles" => env("CommonProgramFiles")?,
        "system" if cfg!(target_os = "macos") => PathBuf::from("/System"),
        "system" if cfg!(target_os = "linux") => PathBuf::from("/usr"),
        // AE 26 on Windows returns an uppercase final component (FMT starts
        // `Folder.system + "/WindowsPowerShell/v1.0/powershell.exe"`).
        "system" => env("SystemRoot")?.join("SYSTEM32"),
        "startup" => exe?.parent()?.to_path_buf(),
        "appPackage" => {
            let exe = exe?;
            exe.ancestors()
                .find(|p| p.extension().is_some_and(|x| x == "app"))
                .map_or_else(
                    || exe.parent().map(Path::to_path_buf),
                    |p| Some(p.to_path_buf()),
                )?
        }
        _ => return None,
    })
}

fn system_time_ms(t: std::io::Result<std::time::SystemTime>) -> Value {
    t.ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(Value::Null, |d| json!(d.as_millis() as f64))
}

/// Runs `command` with the system shell and returns what it printed, as
/// ExtendScript's `system.callSystem`: on a Mac first what it said of its
/// errors (AE 26.2.1).
fn call_system(command: &str) -> Result<Value> {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        // The script supplied shell syntax, not one argv entry. /S strips
        // exactly our outer quotes, leaving even a nested cmd /c intact.
        let mut c = std::process::Command::new("cmd.exe");
        c.args(["/D", "/S", "/C"])
            .raw_arg(format!(r#""{command}""#));
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = std::process::Command::new("/bin/sh");
        c.arg("-c").arg(command);
        // (Scripts take this for a Mac, and start its programs.)
        #[cfg(target_os = "linux")]
        c.env("PATH", bae_platform::mac_commands::path());
        c
    };
    // A panel that asks something of the system every few seconds would flash a black window
    // over whatever is in front each time.
    let out = bae_platform::process::without_console(&mut cmd)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        Ok(Value::String(text_of(&out.stdout)))
    }
    #[cfg(not(windows))]
    {
        let said = [out.stderr, out.stdout].concat();
        Ok(json!(String::from_utf8_lossy(&said)))
    }
}

/// The text of a file in the encoding it says it has, or else the system's.
pub(crate) fn text_of(bytes: &[u8]) -> String {
    let read = text::read(bytes, &Value::Null);
    read["text"].as_str().unwrap_or_default().to_owned()
}

/// Length and time of a file, if it is there.
type FileStamp = Option<(u64, Option<std::time::SystemTime>)>;

#[derive(Clone)]
pub struct Desktop(Arc<State>);

/// The renderer scripts draw with, the layer sources' generation it has and
/// the project it compiled comps of: the stage's revision, the script run and
/// how many of its changes ([`Desktop::with_engine`]).
struct Sampler {
    engine: crate::gpu_preview::RenderEngine,
    sources: Option<u64>,
    project: Option<(u64, u64, usize)>,
    /// The project's file the engine finds footage from, as it was then: a
    /// save may put other footage into it.
    footage: Option<(PathBuf, FileStamp)>,
}

/// Runs an app action after the current script run ([`Desktop::use_actions`]).
/// See [`Desktop::use_gpu_source`].
type GpuSource = Arc<dyn Fn() -> Result<Arc<bae_gpu::GpuContext>> + Send + Sync>;

type RunAction = Arc<dyn Fn(bae_ui::Invocation) + Send + Sync>;

struct State {
    /// The app's preferences (none until the app attaches them: writes
    /// refused). Held weakly: the app owns the store, whose subscribers hold
    /// the session, and a strong reference here kept both alive after the app
    /// was dropped.
    prefs: Mutex<Weak<bae_prefs::PrefsStore>>,
    /// `Folder.current`, once a script sets it.
    current: Mutex<Option<PathBuf>>,
    sockets: sockets::Clients,
    events: Mutex<Vec<(String, String)>>,
    settings: Mutex<Settings>,
    settings_file: Option<PathBuf>,
    queue: crate::SharedRenderQueue,
    /// The render queue's templates.
    templates: Mutex<Option<Arc<crate::render_queue::Store>>>,
    project: bae_ui::files::ProjectFile,
    /// The system's file and folder dialogs for scripts in a session (a CEP
    /// page's `evalScript`), once the app has a window (`use_file_picker`).
    picker: Mutex<Option<bae_ui::files::SharedFilePicker>>,
    /// A script opened a comp in the viewer (`comp.openInViewer()`): its panel comes in front.
    viewer_asked: std::sync::atomic::AtomicBool,
    /// The app's GPU, once it has one (`use_gpu`), and the renderer that
    /// draws what scripts' `sampleImage` reads.
    gpu: Mutex<Option<Arc<bae_gpu::GpuContext>>>,
    /// Makes one when a script first draws, without a window (`bae mcp`).
    gpu_source: Mutex<Option<GpuSource>>,
    /// The renderer scripts draw with.
    sampler: Mutex<Option<Sampler>>,
    /// Layer sources (shape layers …) and effects other modules registered,
    /// as the viewer draws with them.
    sources: Mutex<Option<Arc<bae_app::Registry<dyn bae_render::SourceProvider>>>>,
    effects: Mutex<Option<Arc<bae_app::Registry<dyn bae_render::Effect>>>>,
    /// Runs an action of the app after the current run, once the app has a
    /// window (`use_actions`): `app.quit()`, `project.close()`, a session's
    /// menu commands.
    actions: Mutex<Option<RunAction>>,
    /// The saves scripts without a window asked for: the app does them after
    /// the run ([`Desktop::take_save`]).
    saves: Mutex<std::collections::VecDeque<ScriptSave>>,
    /// There is no window, but somebody who opens and saves projects for scripts
    /// ([`Desktop::serve_projects`]).
    serves_projects: std::sync::atomic::AtomicBool,
}

/// A save a script asked for (`project.save()`): nobody is asked about it.
pub struct ScriptSave {
    /// `None`: where the project is.
    pub path: Option<PathBuf>,
    to: SaveFor,
}

/// Who hears how a [`ScriptSave`] went.
enum SaveFor {
    /// The script waiting in its window.
    Window(u64, Requests),
    /// An agent, whose script is over ([`Desktop::await_saves`]).
    Agent(SaveResult),
    /// Nobody: the script is over (a panel's).
    Nobody,
}

type SaveResult = std::sync::mpsc::Sender<Result<String>>;

impl ScriptSave {
    /// Whether the user is there to say where an untitled project goes.
    pub fn user_waits(&self) -> bool {
        !matches!(self.to, SaveFor::Agent(_))
    }

    /// Tells whoever wanted it what the file lacks (empty: nothing), or why it
    /// was not saved. Gives `result` back when nobody waits for it.
    pub fn tell(self, result: Result<String>) -> Option<Result<String>> {
        match self.to {
            SaveFor::Window(id, requests) => requests.finish(id, result.map(|text| json!(text))),
            SaveFor::Agent(agent) => drop(agent.send(result)),
            SaveFor::Nobody => return Some(result),
        }
        None
    }
}

pub(crate) fn install(app: &mut bae_app::AppBuilder) {
    let project = app
        .resource::<bae_ui::files::ProjectFile>()
        .cloned()
        .unwrap_or_default();
    app.insert_resource(project.clone());
    let desktop = Desktop::new(
        app.resource::<crate::SharedRenderQueue>()
            .expect("render queue")
            .clone(),
        project,
        app.resource::<bae_platform::AppDirs>()
            .map(|d| d.config_file("jsx-settings.json")),
    );
    *desktop.0.sources.lock().unwrap() = Some(app.registry::<dyn bae_render::SourceProvider>());
    *desktop.0.effects.lock().unwrap() = Some(app.registry::<dyn bae_render::Effect>());
    *desktop.0.templates.lock().unwrap() =
        app.resource::<Arc<crate::render_queue::Store>>().cloned();
    app.insert_resource::<Arc<dyn bae_script::ScriptApplication>>(Arc::new(desktop.clone()));
    // The app attaches its preferences (`Desktop::use_preferences`) once loaded.
    app.insert_resource(desktop.clone());
    actions::install(app, desktop);
}

impl Desktop {
    pub(crate) fn new(
        queue: crate::SharedRenderQueue,
        project: bae_ui::files::ProjectFile,
        file: Option<PathBuf>,
    ) -> Self {
        let settings = load_settings(file.as_deref());
        Self(Arc::new(State {
            prefs: Mutex::default(),
            current: Mutex::default(),
            sockets: Default::default(),
            events: Mutex::default(),
            settings: Mutex::new(settings),
            settings_file: file,
            queue,
            templates: Mutex::default(),
            project,
            picker: Mutex::default(),
            viewer_asked: Default::default(),
            gpu: Mutex::default(),
            gpu_source: Mutex::default(),
            sampler: Mutex::default(),
            sources: Mutex::default(),
            effects: Mutex::default(),
            actions: Mutex::default(),
            saves: Mutex::default(),
            serves_projects: Default::default(),
        }))
    }

    /// Runs `f` with the renderer scripts draw with (`sampleImage`,
    /// `saveFrameToPng`) on the app's GPU, drawing `stage` as `run` left it:
    /// the engine drops the comps it compiled that the run changed since it
    /// last drew, all of them for another run (or without one).
    fn with_engine(
        &self,
        stage: &Stage,
        run: Option<bae_script::RunChanges<'_>>,
        f: impl FnOnce(
            &mut crate::gpu_preview::RenderEngine,
        ) -> std::result::Result<(), bae_render::RenderError>,
    ) -> Result<()> {
        let gpu = self.gpu()?;
        let mut slot = self.0.sampler.lock().unwrap();
        let sampler = slot.get_or_insert_with(|| Sampler {
            engine: crate::gpu_preview::RenderEngine::new(gpu, 0),
            sources: None,
            project: None,
            footage: None,
        });
        let engine = &mut sampler.engine;
        let place = self.0.project.get().map(|path| {
            let meta = std::fs::metadata(&path).ok();
            let stamp = meta.map(|m| (m.len(), m.modified().ok()));
            (path, stamp)
        });
        if sampler.footage != place {
            let path = place.as_ref().map(|(path, _)| path.as_path());
            let assets = bae_render::AssetFiles::open(path).in_time();
            engine.anim.set_assets(assets);
            sampler.footage = place;
        }
        if let Some(sources) = self.0.sources.lock().unwrap().as_ref()
            && sampler.sources != Some(sources.generation())
        {
            for entry in sources.snapshot().iter() {
                engine
                    .renderer
                    .providers_mut()
                    .register(entry.item().clone());
            }
            sampler.sources = Some(sources.generation());
        }
        // Without the samples of the last draw: invalidating empties them
        // (the script's own, still in use).
        bae_render::CompEvaluator::set_image_samples(&mut engine.anim, None);
        let seen = sampler
            .project
            .zip(run.as_ref())
            .filter(|((revision, id, _), run)| *revision == stage.revision() && *id == run.run)
            .map(|((_, _, seen), _)| seen);
        match (seen, &run) {
            (Some(seen), Some(run)) => {
                if seen < run.changes.len() {
                    bae_render::CompEvaluator::invalidate(
                        &mut engine.anim,
                        &bae_model::StageEvent {
                            origin: bae_model::EventOrigin::Local,
                            author: None,
                            sublayers: Vec::new(),
                            changes: run.changes[seen..].to_vec(),
                            notes: Vec::new(),
                        },
                    );
                }
            }
            _ => engine.anim.clear_compiled(),
        }
        sampler.project = run.map(|r| (stage.revision(), r.run, r.changes.len()));
        if let Some(effects) = self.0.effects.lock().unwrap().as_ref() {
            engine.renderer.sync_effects(effects);
        }
        let done = f(engine).map_err(|e| e.to_string());
        // (The next one comes when it comes.)
        engine.renderer.rest();
        done
    }

    /// Draws the first frame of a comp of `stage`, any stage; on any thread.
    pub fn draw(&self, stage: &Stage, comp: &PrimPath) -> Result<crate::artwork::Drawn> {
        let image = self.frame(stage, comp, bae_model::Time::ZERO)?;
        Ok(crate::artwork::Drawn {
            size: [image.width, image.height],
            pixels: image.data,
        })
    }

    /// `comp.saveFrameToPng(time, file)`: the frame's working values as an
    /// 8-bit PNG, without the output module's colour conversion (AE).
    fn save_frame(&self, stage: &Stage, args: &Value) -> Result<Value> {
        bae_text::read_font_names();
        let comp = PrimPath::new(args["comp"].as_str().ok_or("expected a composition")?)
            .map_err(|e| e.to_string())?;
        let time = bae_model::Time::from_seconds(args["time"].as_f64().ok_or("expected a time")?);
        let path = self.output(Path::new(args["path"].as_str().ok_or("expected a file")?));
        let image = self.frame(stage, &comp, time)?;
        bae_render::png_out::write_rgba8(&path, &image).map_err(|e| e.to_string())?;
        Ok(Value::Null)
    }

    /// A frame as the Composition panel shows it: with OCIO through the project's display and
    /// view. On any thread, for any stage.
    /// `factor`: every how many pixels one is drawn.
    pub(crate) fn picture(
        &self,
        stage: &Stage,
        comp: &PrimPath,
        time: bae_model::Time,
        factor: u32,
    ) -> Result<bae_gpu::transfer::ImageData> {
        bae_text::read_font_names();
        let view = bae_motion::project_settings::display_color_space(stage);
        let view = bae_render::export::output_color_in(stage, false, &view);
        let look = |anim: &mut bae_render::anim::AnimEvaluator| {
            bae_render::CompEvaluator::evaluate(anim, stage, comp, time)
        };
        let resolution = bae_render::Resolution::Custom(factor);
        self.drawn(stage, look, resolution, |engine, frame| {
            engine.renderer.set_display_transform(view.as_ref());
            let straight = bae_render::OutputAlpha::Straight;
            let image = engine.renderer.read_rgba8(frame, straight);
            engine.renderer.set_display_transform(None);
            image
        })
    }

    /// A frame for an AE plug-in that asks for one, of a comp, of a piece of footage (`item`),
    /// or of a comp's `layer` in its own space with its masks and its first `effects` effects:
    /// its working values, straight RGBA with 8 bits a channel or numbers of 32, to a file. How
    /// large it is, and where its upper left corner is.
    fn frame_pixels(&self, stage: &Stage, args: &Value) -> Result<Value> {
        bae_text::read_font_names();
        let number = |name: &str| args[name].as_f64().ok_or("expected a number");
        let path_of = |name: &str| {
            let path = args[name].as_str().map(PrimPath::new).transpose();
            path.map_err(|e| e.to_string())
        };
        let (comp, layer) = (path_of("comp")?, path_of("layer")?);
        let item = path_of("item")?;
        let effects = args["effects"].as_u64().map_or(usize::MAX, |n| n as usize);
        let time = bae_model::Time::from_seconds(number("time")?);
        // (Where the layer's picture begins.)
        let corner = std::cell::Cell::new(bae_anim::glam::DVec2::ZERO);
        let missing = || bae_render::RenderError::Other("there is nothing to draw".into());
        let look = |anim: &mut bae_render::anim::AnimEvaluator| {
            use bae_render::CompEvaluator as _;
            if let Some(item) = &item {
                let file = stage.prim(item).and_then(|view| anim.footage_file(&view));
                let picture = crate::footage_panel::picture(stage, item, time, file);
                return picture.ok_or_else(missing);
            }
            let comp = comp.as_ref().ok_or_else(missing)?;
            let Some(layer) = &layer else {
                return anim.evaluate(stage, comp, time);
            };
            let all = anim.evaluated(stage, comp, time)?;
            let (one, min) = crate::layer_panel::whole(&all, layer, effects).ok_or_else(missing)?;
            corner.set(min);
            anim.convert(stage, &one, 0)
        };
        let resolution = bae_render::Resolution::Custom(number("every")? as u32);
        let path = self.output(Path::new(args["path"].as_str().ok_or("expected a file")?));
        let eight = crate::project::render_depth(stage) == bae_render::BitDepth::Bpc8;
        let (size, bytes) = if number("bits")? as u32 == 8 {
            let image = self.drawn(stage, look, resolution, |engine, frame| {
                let straight = bae_render::OutputAlpha::Straight;
                engine.renderer.read_rgba8(frame, straight)
            })?;
            let rows = (0..image.height).flat_map(|y| {
                let row = image.row(y);
                &row[..4 * image.width as usize]
            });
            ([image.width, image.height], rows.copied().collect())
        } else {
            self.drawn(stage, look, resolution, |engine, frame| {
                let gpu = engine.renderer.gpu().clone();
                let pixels = bae_render::testing::read_pixels(&gpu, &frame.image)?;
                let mut bytes = Vec::with_capacity(16 * pixels.len());
                for [r, g, b, a] in pixels {
                    let by = if a > 0.0 { 1.0 / a } else { 0.0 };
                    for v in [r * by, g * by, b * by, a] {
                        // (What is drawn in 8 bits has their steps.)
                        let v = if eight {
                            (v * 255.0).round() / 255.0
                        } else {
                            v
                        };
                        bytes.extend(v.to_le_bytes());
                    }
                }
                Ok((frame.image.texel_size(), bytes))
            })?
        };
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let corner = corner.get();
        Ok(json!([size[0], size[1], corner.x, corner.y]))
    }

    /// What a comp or a piece of footage (`item`) sounds like, for an AE plug-in that asks:
    /// `count` samples from `start` seconds on, left and right as numbers of 32 bits, to a file.
    fn item_sound(&self, stage: &Stage, args: &Value) -> Result<Value> {
        let path_of = |name: &str| {
            let path = args[name].as_str().map(PrimPath::new).transpose();
            path.map_err(|e| e.to_string())
        };
        let number = |name: &str| args[name].as_f64().ok_or("expected a number");
        let rate = number("rate")? as u32;
        let count = number("count")? as usize;
        let start = bae_model::Time::from_seconds(number("start")?);
        let assets = bae_render::AssetFiles::open(self.0.project.get().as_deref()).in_time();
        let place = |asset: &bae_model::PrimView<'_>| assets.file(asset).ok().flatten();
        let mut mix = match (path_of("comp")?, path_of("item")?) {
            (Some(comp), _) => bae_media::mix::AudioMix::with_files(stage, &comp, &place),
            (None, Some(item)) => bae_media::mix::AudioMix::from_footage(stage, &item, &place),
            _ => return Err("expected a composition or footage".into()),
        };
        let mut sound = vec![[0.0f32; 2]; count];
        let from = bae_media::audio::time_to_sample(start, rate);
        // (By pieces, as it is made for a file.)
        for (i, part) in sound.chunks_mut(4096).enumerate() {
            mix.render(from + (i * 4096) as i64, rate, part)
                .map_err(|e| e.to_string())?;
        }
        let path = self.output(Path::new(args["path"].as_str().ok_or("expected a file")?));
        let bytes = sound.as_flattened().iter().flat_map(|v| v.to_le_bytes());
        let bytes: Vec<u8> = bytes.collect();
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(json!(count))
    }

    /// A composition as AE's plug-ins are told of it while nothing of it is drawn.
    fn scene(&self, stage: &Stage, args: &Value) -> Result<Value> {
        let comp = PrimPath::new(args["comp"].as_str().ok_or("expected a composition")?)
            .map_err(|e| e.to_string())?;
        let time = args["time"].as_f64().ok_or("expected a time")?;
        let time = bae_model::Time::from_seconds(time);
        let folder = self
            .0
            .project
            .get()
            .and_then(|p| Some(p.parent()?.to_owned()));
        let whole = args["whole"].as_array().into_iter().flatten();
        let whole = whole.filter_map(|id| u32::try_from(id.as_u64()?).ok());
        let whole: Vec<u32> = whole.collect();
        let only = args["only"].as_bool() == Some(true);
        let scene = bae_aex::effect::scene::of(stage, &comp, time, folder, &whole, only)?;
        serde_json::to_string(&scene).map_or_else(|e| Err(e.to_string()), |s| Ok(json!(s)))
    }

    /// A frame's working values, straight RGBA with 8 bits a channel.
    fn frame(
        &self,
        stage: &Stage,
        comp: &PrimPath,
        time: bae_model::Time,
    ) -> Result<bae_gpu::transfer::ImageData> {
        let full = bae_render::Resolution::Full;
        let look = |anim: &mut bae_render::anim::AnimEvaluator| {
            bae_render::CompEvaluator::evaluate(anim, stage, comp, time)
        };
        self.drawn(stage, look, full, |engine, frame| {
            let straight = bae_render::OutputAlpha::Straight;
            engine.renderer.read_rgba8(frame, straight)
        })
    }

    /// What `read` makes of the frame `look` gives.
    fn drawn<T>(
        &self,
        stage: &Stage,
        look: impl Fn(
            &mut bae_render::anim::AnimEvaluator,
        ) -> std::result::Result<bae_render::RenderComp, bae_render::RenderError>,
        resolution: bae_render::Resolution,
        read: impl Fn(
            &mut crate::gpu_preview::RenderEngine,
            &bae_render::RenderedFrame,
        ) -> std::result::Result<T, bae_render::RenderError>,
    ) -> Result<T> {
        let samples = Arc::new(bae_anim::ImageSamples::new());
        let mut drawn = None;
        self.with_engine(stage, None, |engine| {
            use bae_render::CompEvaluator;
            engine.anim.set_image_samples(Some(samples.clone()));
            let image = bae_gpu::drawn_whole(|| {
                samples.clear();
                let mut rc = look(&mut engine.anim)?;
                for _ in 0..bae_anim::SAMPLE_ROUNDS {
                    if !samples.has_requests() {
                        break;
                    }
                    engine.read_samples(stage, &rc, &samples)?;
                    engine.renderer.wait_samples(&samples)?;
                    rc = look(&mut engine.anim)?;
                }
                let request = bae_render::RenderRequest {
                    purpose: bae_render::RenderPurpose::Final,
                    depth: crate::project::render_depth(stage),
                    resolution,
                    ..bae_render::RenderRequest::full()
                };
                let mut frames = bae_render::eval::EvaluatorFrames {
                    stage,
                    evaluator: &mut engine.anim,
                };
                let frame = engine
                    .renderer
                    .render_frame_with(&rc, &request, Some(&mut frames))?;
                read(engine, &frame)
            })?;
            drawn = Some(image);
            Ok(())
        })?;
        drawn.ok_or_else(|| "nothing was drawn".to_owned())
    }

    /// How scripts run the app's actions after their run (`app.quit()`,
    /// `project.close()`, a session's menu commands).
    pub fn use_actions(&self, run: impl Fn(bae_ui::Invocation) + Send + Sync + 'static) {
        *self.0.actions.lock().unwrap() = Some(Arc::new(run));
    }

    /// Whether a script opened a comp in the viewer since this was asked last. (Its panel
    /// comes in front after the script, which is too late for a menu command it chooses.)
    pub fn take_viewer_asked(&self) -> bool {
        let asked = &self.0.viewer_asked;
        asked.swap(false, std::sync::atomic::Ordering::Relaxed)
    }

    /// Scripts can open and save projects without the app's window: who calls this
    /// does it for them ([`bae_script::ScriptWindows::windows`]).
    pub fn serve_projects(&self) {
        let serves = &self.0.serves_projects;
        serves.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Where the open project is, for scripts (`app.project.file`).
    pub fn project_file(&self) -> &bae_ui::files::ProjectFile {
        &self.0.project
    }

    /// The file `project.save(file)` names, if it does.
    pub fn save_target(&self, args: &Value) -> Result<Option<PathBuf>> {
        let Some(path) = args["path"].as_str().map(|p| self.output(Path::new(p))) else {
            return Ok(None);
        };
        let of_bae = ["bae", "baez"].map(|k| bae_interop_ae::has_extension(&path, k));
        if of_bae.contains(&true) || bae_interop_ae::is_ae_project_name(&path) {
            Ok(Some(path))
        } else {
            Err("save a project with a .bae, .baez, .aep or .aepx extension".into())
        }
    }

    /// The next save a script without a window asked for.
    pub fn take_save(&self) -> Option<ScriptSave> {
        self.0.saves.lock().unwrap().pop_front()
    }

    /// Hears how the saves go that the last run asked for (`None`: none). The
    /// channel closes after the last one.
    pub fn await_saves(&self) -> Option<std::sync::mpsc::Receiver<Result<String>>> {
        let (send, results) = std::sync::mpsc::channel();
        let mut any = false;
        for save in self.0.saves.lock().unwrap().iter_mut() {
            if matches!(save.to, SaveFor::Nobody) {
                save.to = SaveFor::Agent(send.clone());
                any = true;
            }
        }
        any.then_some(results)
    }

    fn post(&self, invocation: bae_ui::Invocation) -> Result<Value> {
        let run = self.0.actions.lock().unwrap().clone();
        run.ok_or("the app's commands are unavailable without its window")?(invocation);
        Ok(Value::Null)
    }

    /// The GPU made by `make` when a script first draws: for `bae mcp`, whose
    /// scripts have no window's GPU.
    pub fn use_gpu_source(
        &self,
        make: impl Fn() -> Result<Arc<bae_gpu::GpuContext>> + Send + Sync + 'static,
    ) {
        *self.0.gpu_source.lock().unwrap() = Some(Arc::new(make));
    }

    fn gpu(&self) -> Result<Arc<bae_gpu::GpuContext>> {
        let mut gpu = self.0.gpu.lock().unwrap();
        // Lost: the window gives another (`use_gpu`), or without one the source does.
        if gpu.as_ref().is_none_or(|gpu| gpu.is_lost())
            && let Some(make) = self.0.gpu_source.lock().unwrap().clone()
        {
            *gpu = Some(make()?);
            *self.0.sampler.lock().unwrap() = None;
        }
        gpu.clone()
            .ok_or_else(|| "rendering needs the GPU".to_owned())
    }

    /// The app's GPU: scripts' `sampleImage` draws with it.
    pub fn use_gpu(&self, gpu: &Arc<bae_gpu::GpuContext>) {
        *self.0.gpu.lock().unwrap() = Some(gpu.clone());
        *self.0.sampler.lock().unwrap() = None;
    }

    /// The file and folder dialogs `Folder.selectDialog` and
    /// `File.openDialog` show in a script session.
    pub fn use_file_picker(&self, picker: &bae_ui::files::SharedFilePicker) {
        *self.0.picker.lock().unwrap() = Some(picker.clone());
    }

    /// The preferences [`WRITE_FILES_PREF`] is read from, live: a change in
    /// Preferences applies to the next file a script writes.
    pub fn use_preferences(&self, prefs: &Arc<bae_prefs::PrefsStore>) {
        *self.0.prefs.lock().unwrap() = Arc::downgrade(prefs);
    }

    /// Events dispatched by PlugPlug in this application since the last frame.
    pub fn take_cep_events(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.0.events.lock().unwrap())
    }

    /// Whether scripts may write files, run commands and use the network.
    pub fn may_write(&self) -> bool {
        self.0
            .prefs
            .lock()
            .unwrap()
            .upgrade()
            .is_some_and(|p| p.current().bool(WRITE_FILES_PREF))
    }

    fn check_write(&self) -> Result<()> {
        if self.may_write() {
            Ok(())
        } else {
            Err(bae_ui::tr(PERMISSION_DENIED).to_owned())
        }
    }

    fn current_folder(&self) -> PathBuf {
        self.0
            .current
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(app_folder)
    }

    /// A script's path as the file system names it: `~` is the home folder
    /// and a relative path starts at `Folder.current`.
    pub fn resolve(&self, path: &str) -> PathBuf {
        let home = match path.strip_prefix('~') {
            Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
                bae_platform::dirs::home_dir().map(|h| h.join(rest.trim_start_matches(['/', '\\'])))
            }
            _ => None,
        };
        let path = home.unwrap_or_else(|| PathBuf::from(path));
        lexical(&if path.is_absolute() {
            path
        } else {
            self.current_folder().join(path)
        })
    }

    /// [`Desktop::resolve`] as the disk spells it, as far as it is there: on the systems scripts
    /// are made for, `Folder.desktop + "/logo.png"` finds `Logo.PNG`.
    pub fn on_disk(&self, path: &str) -> PathBuf {
        let path = self.resolve(path);
        let there = path.ancestors().find_map(|part| {
            let rest = path.strip_prefix(part).ok()?;
            let part = bae_model::asset::on_disk(part)?;
            Some(match rest.as_os_str().is_empty() {
                true => part,
                false => part.join(rest),
            })
        });
        there.unwrap_or(path)
    }

    /// Where a render or a project save goes: AE does not ask for the
    /// preference for these.
    pub fn output(&self, path: &Path) -> PathBuf {
        self.on_disk(&path.to_string_lossy())
    }

    /// The file a footage item (or a proxy) refers to, and where it is found.
    fn asset_file(
        &self,
        stage: &Stage,
        args: &Value,
    ) -> Result<(Option<bae_model::asset::AssetFile>, Option<PathBuf>)> {
        let item = PrimPath::new(args["item"].as_str().ok_or("expected an item")?)
            .map_err(|e| e.to_string())?;
        let view = stage.prim(&item).ok_or("the item is gone")?;
        let file = bae_model::asset::AssetFile::from_prim(&view);
        let project = self.0.project.get();
        let assets = bae_render::AssetFiles::open(project.as_deref()).in_time();
        let found = file
            .as_ref()
            .and_then(|f| assets.resolve_file(f).ok().flatten());
        Ok((file, found))
    }

    /// `app.project.renderQueue` and what is in it.
    fn queue(&self, stage: &Stage, op: &str, args: &Value) -> Result<Value> {
        use crate::render_queue::scripting;
        let store = self.0.templates.lock().unwrap().clone();
        let library = store.and_then(|store| {
            store.load();
            store.snapshot()
        });
        let library = library.as_deref();
        let mut queue = self.0.queue.lock();
        match op {
            "queueRunning" => return Ok(json!(queue.is_running())),
            "queueStop" => {
                queue.stop();
                return Ok(Value::Null);
            }
            "queueItems" => return Ok(scripting::items(&mut queue, stage, library)),
            "queueTemplates" => return Ok(scripting::template_names(library)),
            _ if queue.is_running() => return Err("render queue is running".into()),
            "queueAdd" => {
                let p = PrimPath::new(args["comp"].as_str().ok_or("expected composition")?)
                    .map_err(|e| e.to_string())?;
                let info = bae_motion::query::comp_info(stage, &p).ok_or("expected composition")?;
                return Ok(json!(
                    queue.add(&info, &crate::render_queue::default_output_dir())
                ));
            }
            _ => {}
        }
        let id = args["id"].as_u64().ok_or("expected queue item")?;
        match op {
            "queueRemove" => queue
                .remove(id)
                .then_some(Value::Null)
                .ok_or_else(|| "invalid queue item".into()),
            "queueSaveTemplate" => {
                let store = self.0.templates.lock().unwrap().clone();
                let store = store.ok_or("render templates are unavailable")?;
                let name = args["name"].as_str().ok_or("expected a name")?;
                let module = args["module"].as_u64().map(|n| n as usize);
                scripting::save_template(&queue, &store, id, module, name)
            }
            "queueDuplicate" => scripting::duplicate(&mut queue, id).map(|id| json!(id)),
            "queueAddOutput" => scripting::add_output(&mut queue, id).map(|n| json!(n)),
            "queueSet" => {
                let module = args["module"].as_u64().map(|n| n as usize);
                let mut values = args["set"]
                    .as_object()
                    .cloned()
                    .ok_or("expected settings")?;
                if let Some(path) = values.get_mut("path") {
                    let name = path.as_str().ok_or("expected a file")?;
                    *path = json!(self.output(Path::new(name)));
                }
                let project = self.0.project.named();
                let item = (id, module);
                scripting::set(
                    &mut queue,
                    stage,
                    library,
                    project.as_deref(),
                    item,
                    &values,
                )?;
                Ok(Value::Null)
            }
            _ => Err(format!("unknown application operation: {op}")),
        }
    }

    fn path(&self, args: &Value) -> Result<PathBuf> {
        Ok(self.on_disk(args["path"].as_str().ok_or("expected a path")?))
    }

    fn file(&self, op: &str, args: &Value) -> Result<Value> {
        let io = |e: std::io::Error| e.to_string();
        match op {
            "current" => Ok(json!(self.current_folder())),
            "setCurrent" => {
                let path = self.path(args)?;
                if !path.is_dir() {
                    return Ok(json!(false));
                }
                *self.0.current.lock().unwrap() = Some(path);
                Ok(json!(true))
            }
            "mayWrite" => Ok(json!(self.may_write())),
            #[cfg(windows)]
            "fileEncoding" => Ok(json!(match bae_platform::code_page::ansi() {
                65001 => "UTF-8".to_owned(),
                page => format!("CP{page}"),
            })),
            "knownFolder" => Ok(json!(known_folder(
                args["name"].as_str().ok_or("expected a folder name")?
            ))),
            "absolute" | "parent" => {
                let path = self.resolve(args["path"].as_str().ok_or("expected a path")?);
                Ok(match op {
                    "absolute" => json!(path),
                    _ => json!(path.parent()),
                })
            }
            "exists" => {
                let path = self.path(args)?;
                Ok(json!(match args["folder"].as_bool() {
                    Some(true) => path.is_dir(),
                    Some(false) => path.is_file(),
                    None => path.exists(),
                }))
            }
            "info" => {
                let meta = std::fs::metadata(self.path(args)?);
                Ok(match meta {
                    Ok(m) => json!({
                        "length": m.len(),
                        "modified": system_time_ms(m.modified()),
                        "created": system_time_ms(m.created()),
                        "readonly": m.permissions().readonly(),
                    }),
                    Err(_) => Value::Null,
                })
            }
            "list" => {
                let dir = self.path(args)?;
                let mut list = Vec::new();
                // (A folder that is not there has nothing in it.)
                for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let name = entry.file_name();
                    // Follows links, as the folder and file objects do.
                    if let Ok(meta) = std::fs::metadata(dir.join(&name)) {
                        list.push((name.to_string_lossy().into_owned(), meta.is_dir()));
                    }
                }
                list.cold_sort();
                Ok(Value::Array(
                    list.into_iter()
                        .map(|(name, folder)| json!({"name":name,"folder":folder}))
                        .collect(),
                ))
            }
            "open" => {
                let path = self.path(args)?;
                match args["mode"].as_str() {
                    Some("r") => {
                        let file = match std::fs::File::open(&path) {
                            // (Not Windows: a folder opens too.)
                            Ok(f) if !f.metadata().is_ok_and(|m| m.is_dir()) => f,
                            _ => return Ok(Value::Null),
                        };
                        let mut bytes = Vec::new();
                        file.take(READ_LIMIT as u64 + 1)
                            .read_to_end(&mut bytes)
                            .map_err(io)?;
                        if bytes.len() > READ_LIMIT {
                            return Err("script text file exceeds 16 MiB".into());
                        }
                        Ok(text::read(&bytes, args))
                    }
                    // Like AE, opening succeeds without the preference; the
                    // first write is refused.
                    Some("w" | "a") if !self.may_write() => Ok(json!(true)),
                    Some(mode @ ("w" | "a")) => std::fs::OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(mode == "w")
                        .append(mode == "a")
                        .open(&path)
                        .map(|_| json!(true))
                        .map_err(io),
                    _ => Err("invalid file mode".into()),
                }
            }
            "append" => {
                self.check_write()?;
                let text = args["text"].as_str().ok_or("expected text")?;
                let bytes = text::bytes(text, args)?;
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.path(args)?)
                    .and_then(|mut f| f.write_all(&bytes))
                    .map(|()| json!(true))
                    .map_err(io)
            }
            // In the middle of a file: only these bytes change.
            "over" => {
                self.check_write()?;
                let text = args["text"].as_str().ok_or("expected text")?;
                let at = args["at"].as_u64().ok_or("expected a place")?;
                let new = text::bytes(text, args);
                Ok(json!(text::write_over(&self.path(args)?, at, new)?))
            }
            "mkdir" => {
                self.check_write()?;
                Ok(json!(std::fs::create_dir_all(self.path(args)?).is_ok()))
            }
            "remove" => {
                self.check_write()?;
                let path = self.path(args)?;
                // Folder.remove deletes empty folders only.
                let done = if path.is_dir() {
                    std::fs::remove_dir(&path)
                } else {
                    std::fs::remove_file(&path)
                };
                Ok(json!(done.is_ok()))
            }
            "rename" | "copy" => {
                self.check_write()?;
                let from = self.path(args)?;
                let to = args["to"].as_str().ok_or("expected a target")?;
                let to = if op == "rename" && !to.contains(['/', '\\']) {
                    from.with_file_name(to)
                } else {
                    self.on_disk(to)
                };
                let done = if op == "rename" {
                    // (The same file when only the case of its name changes.)
                    let same = |a: &Path, b: &Path| a.canonicalize().ok() == b.canonicalize().ok();
                    if to.exists() && !same(&from, &to) {
                        return Ok(json!({"error": "I/O error"}));
                    }
                    std::fs::rename(&from, &to)
                } else {
                    std::fs::copy(&from, &to).map(|_| ())
                };
                Ok(match done {
                    Ok(()) => json!(to),
                    Err(e) => json!({"error": e.to_string()}),
                })
            }
            "setReadonly" => {
                self.check_write()?;
                let path = self.path(args)?;
                let set = std::fs::metadata(&path).and_then(|now| {
                    let mut now = now.permissions();
                    now.set_readonly(args["on"] == true);
                    std::fs::set_permissions(&path, now)
                });
                Ok(json!(set.is_ok()))
            }
            // What a link names. (Windows' shortcuts are files of their own kind.)
            "alias" => {
                let path = self.path(args)?;
                Ok(json!(std::fs::read_link(&path).ok().map(|to| {
                    lexical(&path.parent().unwrap_or(&path).join(to))
                })))
            }
            "createAlias" => {
                self.check_write()?;
                let to = self.on_disk(args["to"].as_str().ok_or("expected a target")?);
                #[cfg(unix)]
                let done = std::os::unix::fs::symlink(&to, self.path(args)?).is_ok();
                #[cfg(not(unix))]
                let done = to.as_os_str().is_empty();
                Ok(json!(done))
            }
            "execute" => {
                self.check_write()?;
                let path = self.path(args)?;
                if path.exists() {
                    bae_platform::open(&path);
                }
                Ok(json!(path.exists()))
            }
            "hasEncoding" => Ok(json!(text::has(
                args["encoding"].as_str().unwrap_or_default()
            ))),
            "callSystem" => {
                self.check_write()?;
                call_system(args["command"].as_str().ok_or("expected a command")?)
            }
            _ => Err(format!("unknown script file operation {op}")),
        }
    }

    fn setting(&self, op: &str, args: &Value) -> Result<Value> {
        let section = args["section"]
            .as_str()
            .ok_or("expected settings section")?;
        let key = args["key"].as_str().ok_or("expected setting name")?;
        let mut settings = self.0.settings.lock().unwrap();
        if op == "setting" {
            return Ok(json!(settings.get(section).and_then(|s| s.get(key))));
        }
        let value = args["value"].as_str().ok_or("expected setting text")?;
        if settings
            .get(section)
            .and_then(|s| s.get(key))
            .map(String::as_str)
            == Some(value)
        {
            return Ok(Value::Null);
        }
        if value.len() > MAX_SETTING_BYTES {
            return Err(format!(
                "setting too large: {} KiB (at most {} KiB)",
                value.len() >> 10,
                MAX_SETTING_BYTES >> 10
            ));
        }
        let mut updated = settings.clone();
        updated
            .entry(section.to_owned())
            .or_default()
            .insert(key.to_owned(), value.to_owned());
        if settings_bytes(&updated) > MAX_SETTINGS_BYTES {
            return Err(format!(
                "script settings full: at most {} MiB in all",
                MAX_SETTINGS_BYTES >> 20
            ));
        }
        if let Some(file) = &self.0.settings_file {
            bae_platform::settings::write_atomic(
                file,
                &serde_json::to_vec(&updated).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        }
        *settings = updated;
        Ok(Value::Null)
    }
}

impl bae_script::ScriptApplication for Desktop {
    fn locale(&self) -> &'static str {
        bae_ui::i18n::lang().locale()
    }

    fn switches_affect_nested_comps(&self) -> bool {
        let prefs = self.0.prefs.lock().unwrap().upgrade();
        prefs.is_none_or(|p| p.current().bool("composition.switches_affect_nested_comps"))
    }

    fn serves_projects(&self) -> bool {
        let serves = &self.0.serves_projects;
        serves.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn parameter_set(
        &self,
        stage: &Stage,
        effect: &PrimPath,
        attr: &str,
        time: bae_model::Time,
    ) -> Result<Vec<Value>> {
        let folder = || Some(self.0.project.get()?.parent()?.to_owned());
        bae_aex::effect::dialog::answer_script(stage, effect, attr, time, folder)
    }

    fn render_samples(
        &self,
        stage: &Stage,
        run: bae_script::RunChanges<'_>,
        comp: &PrimPath,
        time: bae_model::Time,
        samples: &Arc<bae_anim::ImageSamples>,
    ) -> Result<()> {
        self.with_engine(stage, Some(run), |engine| {
            bae_render::CompEvaluator::set_image_samples(&mut engine.anim, Some(samples.clone()));
            let rc = bae_render::CompEvaluator::evaluate(&mut engine.anim, stage, comp, time)?;
            engine.read_samples(stage, &rc, samples)?;
            engine.renderer.wait_samples(samples)
        })
    }

    fn call(
        &self,
        scope: &bae_script::RunScope,
        stage: &Stage,
        op: &str,
        args: &Value,
    ) -> Result<Value> {
        match op {
            "socketOpen" | "socketListen" | "socketPoll" | "socketRead" | "socketWrite"
            | "socketClose" => {
                if op != "socketClose" {
                    self.check_write()?;
                }
                self.0.sockets.call(Some(scope), op, args)
            }
            "dispatchEvent" => {
                let kind = args["type"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("missing event type")?;
                let data = args["data"].as_str().ok_or("missing event data")?;
                self.0
                    .events
                    .lock()
                    .unwrap()
                    .push((kind.to_owned(), data.to_owned()));
                Ok(Value::Null)
            }
            "setting" | "saveSetting" => self.setting(op, args),
            "projectFile" => Ok(json!(self.0.project.get())),
            "projectDirty" => Ok(json!(self.0.project.dirty())),
            "memoryInUse" => Ok(json!(bae_platform::memory::resident_bytes().unwrap_or(0))),
            "saveFrameToPng" => self.save_frame(stage, args),
            "framePixels" => self.frame_pixels(stage, args),
            "itemSound" => self.item_sound(stage, args),
            "scene" => self.scene(stage, args),
            "quit" => self.post(bae_ui::Invocation::new(bae_ui::action::ids::QUIT)),
            // `project.close(options)`: AE's CloseOptions as Close Project's
            // `changes` (discard, save or ask).
            "closeProject" => self.post(bae_ui::Invocation::with_params(
                bae_ui::action::ids::CLOSE_PROJECT,
                json!({"changes": args["changes"]}),
            )),
            "menuItem" => {
                let id = args["id"].as_u64().ok_or("expected a menu command id")?;
                Ok(menu_command(id).map_or(
                    Value::Null,
                    |i| json!({"action": i.action, "params": i.params}),
                ))
            }
            // A script session's Save, Render or menu command (no window to
            // run it in now): the app runs it right after the run.
            "post" => match args["op"].as_str() {
                Some("menu") => {
                    let id = args["args"]["id"]
                        .as_u64()
                        .ok_or("expected a menu command id")?;
                    let item = menu_command(id).ok_or("unknown menu command")?;
                    let params = if item.params.is_empty() {
                        Value::Null
                    } else {
                        serde_json::from_str(item.params).map_err(|e| e.to_string())?
                    };
                    let menu = bae_ui::Invocation::with_params(item.action, params);
                    let step = serde_json::from_value(args["step"].clone());
                    self.post(match step {
                        Ok(step) => bae_ui::action::part_of(menu, step),
                        Err(_) => menu,
                    })
                }
                Some("save") => {
                    let path = self.save_target(&args["args"])?;
                    let to = SaveFor::Nobody;
                    self.0
                        .saves
                        .lock()
                        .unwrap()
                        .push_back(ScriptSave { path, to });
                    self.post(bae_ui::Invocation::with_params(
                        bae_ui::action::ids::SAVE,
                        json!({"after_script": true}),
                    ))
                    .inspect_err(|_| drop(self.0.saves.lock().unwrap().pop_back()))
                }
                Some("openComp") => {
                    let asked = &self.0.viewer_asked;
                    asked.store(true, std::sync::atomic::Ordering::Relaxed);
                    self.post(bae_ui::Invocation::with_params(
                        bae_ui::action::ids::OPEN_PANEL,
                        json!({"id": "composition"}),
                    ))
                }
                Some("openLayer") => self.post(bae_ui::Invocation::with_params(
                    crate::actions::ids::OPEN_LAYER,
                    json!({"layer": args["args"]["layer"]}),
                )),
                Some("openFootage") => self.post(bae_ui::Invocation::with_params(
                    crate::actions::ids::OPEN_LAYER_SOURCE,
                    json!({"item": args["args"]["item"]}),
                )),
                Some("queueWindow") if args["args"]["show"] == false => Ok(Value::Null),
                Some("queueWindow") => self.post(bae_ui::Invocation::with_params(
                    bae_ui::action::ids::OPEN_PANEL,
                    json!({"id": "render_queue"}),
                )),
                Some("purge") => self.post(bae_ui::Invocation::with_params(
                    "motion.edit.purge",
                    json!({"what": "all_memory"}),
                )),
                Some("render") => {
                    self.post(bae_ui::Invocation::new(crate::render_queue::keys::START))
                }
                _ => Err("unknown command".into()),
            },
            // From a session (`desktopDialog`); interactive runs show them
            // through their windows (`actions::Actions::perform`).
            "folder" | "pickFile" | "saveFile" => {
                let picker = self.0.picker.lock().unwrap().clone();
                Ok(pick(
                    &picker.ok_or("file dialogs are unavailable")?,
                    op,
                    args,
                ))
            }
            "menuId" => {
                let name = args["name"].as_str().ok_or("expected menu title")?;
                Ok(json!(
                    menu_item(&|i| i.title == name || bae_ui::tr(i.title) == name)
                        .map_or(0, |i| script_id(&i))
                ))
            }
            op if op.starts_with("queue") => self.queue(stage, op, args),
            "assetFile" => {
                let (file, found) = self.asset_file(stage, args)?;
                let kind = asset_attr(stage, args, "kind");
                // A placeholder stands for footage that is missing; a solid
                // has none.
                let missing = match &file {
                    Some(_) => found.is_none(),
                    None => kind == Some(bae_model::Value::Enum("placeholder".into())),
                };
                let shown = found.or(file.map(|f| f.original.into()));
                let sequence = asset_attr(stage, args, "sequence:pattern").is_some();
                Ok(json!({"file": shown, "missing": missing, "sequence": sequence}))
            }
            "guessAlpha" => {
                let (_, found) = self.asset_file(stage, args)?;
                let library = bae_import::own_library();
                let alpha = found.and_then(|path| crate::import::guess_alpha(&library, &path));
                Ok(match alpha {
                    Some(bae_media::AlphaMode::Premultiplied) => json!("premultiplied"),
                    Some(bae_media::AlphaMode::Straight) => json!("straight"),
                    _ => Value::Null,
                })
            }
            "photoshop" => {
                let kind =
                    serde_json::from_value(args["kind"].clone()).map_err(|e| e.to_string())?;
                bae_import::photoshop::script_photoshop(&self.path(args)?, kind)
            }
            "import" => {
                let layer = bae_model::psd::LayerImage::KEY;
                if args["keep"] == true && asset_attr(stage, args, layer).is_some() {
                    return Err("reloading one layer of a Photoshop file is not supported by BAE scripting yet".into());
                }
                let path = self.path(args)?;
                let (sequence, alphabetical) = (&args["sequence"], &args["alphabetical"]);
                let end = |i: usize| args["range"][i].as_i64();
                // Read again, a part of a sequence is that part.
                let item = args["item"].as_str().and_then(|p| PrimPath::new(p).ok());
                let part = item.filter(|_| args["keep"] == true);
                let part =
                    part.and_then(|item| bae_model::asset::sequence_part(&stage.prim(&item)?));
                let file = crate::import::script_footage(
                    &path,
                    *sequence == true,
                    *alphabetical == true,
                    end(0).zip(end(1)).or(part),
                )?;
                Ok(json!(file))
            }
            _ => self.file(op, args),
        }
    }
}

/// The system's panel a script asks for (`Folder.selectDialog`,
/// `File.openDialog`, `File.saveDialog`), and what was chosen; null: nothing.
fn pick(picker: &bae_ui::files::SharedFilePicker, op: &str, args: &Value) -> Value {
    use bae_ui::tr;
    let title = |own: &str| args["title"].as_str().unwrap_or(own).to_owned();
    let filters = args["filters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let names = f[1]
                .as_array()?
                .iter()
                .filter_map(|n| Some(n.as_str()?.to_owned()));
            Some((f[0].as_str()?.to_owned(), names.collect()))
        });
    let filters = filters.collect();
    match op {
        "folder" => json!(picker.0.pick_folder(&title(tr("Select a folder")))),
        "saveFile" => json!(picker.0.save(&bae_ui::files::SaveRequest {
            title: title(tr("Save As")),
            filters,
            directory: args["folder"].as_str().map(PathBuf::from),
            file_name: args["name"].as_str().unwrap_or_default().to_owned(),
        })),
        _ => {
            let several = args["multiple"] == true;
            let chosen = picker.0.open(&bae_ui::files::OpenRequest {
                title: title(tr("Open")),
                filters,
                multiple: several,
                folders: false,
            });
            match several {
                true => json!(chosen),
                false => json!(chosen.first()),
            }
        }
    }
}

/// An attribute the asset `args["item"]` has.
fn asset_attr(stage: &Stage, args: &Value, attr: &str) -> Option<bae_model::Value> {
    let item = PrimPath::new(args["item"].as_str()?).ok()?;
    stage.prim(&item)?.value(attr).cloned()
}

#[cfg(test)]
mod settings_tests {
    use super::*;

    fn desktop(file: &Path) -> Desktop {
        Desktop::new(
            crate::SharedRenderQueue::default(),
            bae_ui::files::ProjectFile::default(),
            Some(file.to_owned()),
        )
    }

    fn get(d: &Desktop, key: &str) -> Value {
        d.setting("setting", &json!({"section": "s", "key": key}))
            .unwrap()
    }

    fn save(d: &Desktop, key: &str, value: &str) -> Result<Value> {
        d.setting(
            "saveSetting",
            &json!({"section": "s", "key": key, "value": value}),
        )
    }

    #[test]
    fn a_corrupt_settings_file_is_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("jsx-settings.json");
        std::fs::write(&file, b"{not json").unwrap();
        let d = desktop(&file);
        assert_eq!(get(&d, "k"), Value::Null);
        assert!(dir.path().join("jsx-settings.json.corrupt").exists());
        save(&d, "k", "v").unwrap();
        assert_eq!(get(&desktop(&file), "k"), json!("v"));
    }

    #[test]
    fn settings_are_bounded_and_unchanged_values_are_not_written() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("jsx-settings.json");
        let d = desktop(&file);
        save(&d, "k", "v").unwrap();
        std::fs::remove_file(&file).unwrap();
        save(&d, "k", "v").unwrap();
        assert!(!file.exists(), "the same value is not written again");
        let over = "x".repeat(MAX_SETTING_BYTES + 1);
        assert!(save(&d, "big", &over).unwrap_err().contains("too large"));
        let chunk = "x".repeat(MAX_SETTING_BYTES);
        for i in 0..3 {
            save(&d, &format!("c{i}"), &chunk).unwrap();
        }
        assert!(save(&d, "c3", &chunk).unwrap_err().contains("full"));
        assert_eq!(get(&d, "k"), json!("v"));
        assert_eq!(get(&d, "c3"), Value::Null);
    }
}

#[cfg(test)]
mod file_tests {
    use super::*;

    /// A desktop and the preferences it reads (kept alive by the caller).
    fn desktop(write_files: bool) -> (Desktop, Arc<bae_prefs::PrefsStore>) {
        let d = Desktop::new(
            crate::SharedRenderQueue::default(),
            bae_ui::files::ProjectFile::default(),
            None,
        );
        let prefs = Arc::new(bae_prefs::PrefsStore::default());
        let mut p = (*prefs.current()).clone();
        p.set(WRITE_FILES_PREF, write_files);
        prefs.set(p).unwrap();
        d.use_preferences(&prefs);
        (d, prefs)
    }

    #[test]
    fn paths_resolve_as_extendscript_names_them() {
        let (d, _prefs) = desktop(false);
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(d.resolve("x"), app_folder().join("x"));
        assert_eq!(
            d.file("setCurrent", &json!({"path": dir.path()})).unwrap(),
            json!(true)
        );
        assert_eq!(d.resolve("a/./../b.txt"), dir.path().join("b.txt"));
        let home = bae_platform::dirs::home_dir().unwrap();
        assert_eq!(d.resolve("~/x y.txt"), home.join("x y.txt"));
        assert_eq!(d.resolve("~"), home);
        assert!(known_folder("userData").is_some_and(|p| p.is_absolute()));
        if cfg!(windows) {
            assert!(known_folder("system").unwrap().ends_with("SYSTEM32"));
        }
        // (Scripts go on with each of them, `Folder.desktop.fsName`.)
        if cfg!(target_os = "linux") {
            for name in [
                "home",
                "desktop",
                "myDocuments",
                "userData",
                "temp",
                "trash",
                "appData",
                "commonFiles",
                "system",
                "startup",
                "appPackage",
            ] {
                assert!(
                    known_folder(name).is_some_and(|p| p.is_absolute()),
                    "{name}"
                );
            }
            for name in ["appData", "commonFiles", "system"] {
                assert!(known_folder(name).unwrap().is_dir(), "{name}");
            }
        }
    }

    /// `File("logo.png")` is `Logo.PNG` where scripts are made. What is new gets the name the
    /// script gives it, in the folder that is there.
    #[test]
    fn a_scripts_files_are_found_as_the_disk_spells_them() {
        let dir = tempfile::tempdir().unwrap();
        let there = dir.path().join("Sub Folder");
        std::fs::create_dir(&there).unwrap();
        std::fs::write(there.join("Caf\u{e9} One.TXT"), "coffee").unwrap();
        let source = r#"
        var said = [], sub = "@@/sub folder/";
        var f = new File(sub + "cafe\u0301 one.txt");
        said.push(f.exists, f.length, f.open("r"), f.read(), f.close());
        said.push(new Folder("@@/SUB FOLDER").getFiles("*.txt").length);
        var n = new File(sub + "New.txt");
        said.push(n.exists, n.open("w"), n.write("a"), n.close(), n.exists);
        said.push(f.copy(sub + "Copy.txt"), f.rename("cafe one.txt"), n.remove());
        said.push(new File(sub + "none.txt").exists, new Folder("@@/other").create());
        said.join(" ");
        "#;
        // (Windows' disks do not know the letter in two parts.)
        let letter = if cfg!(windows) { r"\u00e9" } else { r"e\u0301" };
        let source = source.replace(r"e\u0301", letter);
        let named = dir.path().to_string_lossy().replace('\\', "/");
        let (d, _prefs) = desktop(true);
        assert_eq!(
            says(d, &source.replace("@@", &named)),
            "true 6 true coffee true 1 false true true true true true true true false true"
        );
        let names = |dir: &Path| {
            let entries = std::fs::read_dir(dir).unwrap();
            let names = entries.map(|e| e.unwrap().file_name().into_string().unwrap());
            names.collect::<std::collections::BTreeSet<_>>()
        };
        let expected = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        assert_eq!(names(dir.path()), expected(&["Sub Folder", "other"]));
        assert_eq!(names(&there), expected(&["Copy.txt", "cafe one.txt"]));
    }

    /// `encoding = "BINARY"`: each character is one byte, as scripts write
    /// their PNG icons; text stays UTF-8.
    #[test]
    fn binary_files_hold_one_byte_per_character() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("icon.png");
        let (d, _prefs) = desktop(true);
        let png = "\u{89}PNG\r\n\u{1a}\n\u{ff}";
        d.file("open", &json!({"path": file, "mode": "w"})).unwrap();
        d.file(
            "append",
            &json!({"path": file, "text": png, "encoding": "BINARY"}),
        )
        .unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"\x89PNG\r\n\x1a\n\xff");
        let read = |encoding: &str| {
            d.file(
                "open",
                &json!({"path": file, "mode": "r", "encoding": encoding}),
            )
            .unwrap()["text"]
                .clone()
        };
        assert_eq!(read("binary"), json!(png));
        std::fs::write(&file, "\u{e9}").unwrap();
        assert_eq!(read("UTF-8"), json!("\u{e9}"));
        assert_eq!(read("BINARY"), json!("\u{c3}\u{a9}"));
    }

    /// What a script run with `desktop` comes to.
    fn says(desktop: Desktop, source: &str) -> String {
        let defs = Arc::new(bae_app::Registry::<bae_model::EffectDef>::new());
        let mut commands = bae_script::standard_commands(defs.clone());
        let run = bae_script::RunScript::standalone(defs).with_application(Arc::new(desktop));
        commands.register(run).unwrap();
        let author = bae_model::AuthorId::new("user:test").unwrap();
        let (mut stage, params) = (Stage::new(), json!({"source": source}));
        let out = commands.execute(&mut stage, &author, bae_script::RUN_SCRIPT, params);
        let report = out.unwrap().output;
        assert_eq!(report["error"], Value::Null, "{report}");
        report["result"].as_str().unwrap().to_owned()
    }

    /// `File` and `Folder` as AE 26.2.1 has them: what is there, what goes
    /// wrong without an error, places in bytes, line ends.
    #[test]
    fn a_scripts_files_are_as_in_ae() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().canonicalize().unwrap();
        let source = r#"
        var D = new Folder("@@"), F = new File("@@/a b.txt"), said = [];
        function say() { said.push(Array.prototype.join.call(arguments, " / ").replace(/\r/g, "\\r").replace(/\n/g, "\\n")); }
        function bytes(file) {
            var raw = new File(file.fsName); raw.encoding = "BINARY"; raw.open("r");
            var text = raw.read(); raw.close();
            return text;
        }
        F.encoding = "UTF-8"; F.lineFeed = "Unix";
        say(F.exists, F.length, F.eof, F.lineFeed, F.type, F.alias, F.readonly, F.tell(), F.seek(0), F.close());
        say("[" + F.read() + "]", F.error, "[" + F.readln() + "]", F.write("x"), F.error);
        say(F.open("r"), F.error, F.open("z"), F.error);
        say(new File(D.fsName).open("r"), new File("@@/no/x").open("w"), new Folder("@@/no").getFiles().length);
        say(F.open("w"), F.write("one\n", "two\r\n"), F.writeln("dr\u00fc"), F.writeln("a", "b"), F.tell(), F.close(), F.length);
        F.open("r");
        say(F.read(2), F.readch(), F.readch(), F.seek(2), F.read(3), F.tell(), F.seek(3, 2), F.tell(), F.read(), F.eof);
        say(F.seek(1, 1), F.seek(-3, 1), F.tell(), F.seek(99), F.seek(-1), F.tell(), F.seek(8), F.readln(), F.tell(), F.close());
        F.open("e");
        say(F.seek(4), F.write("TWO"), F.tell(), F.read(4), F.seek(0, 2), F.write("end"), F.tell(), F.close(), bytes(F));
        say(F.open("a"), F.tell(), F.write("!"), F.tell(), F.seek(0), F.read(3), F.close());
        F.open("w"); F.write("abc");
        say(F.seek(1), F.read(), F.error, F.write("d"), F.close(), bytes(F));
        var feeds = ["windows", "Macintosh", "unix"];
        for (var i = 0; i < 3; i++) {
            F.lineFeed = feeds[i]; F.open("w"); F.write("a\nb\r\nc\rd"); F.writeln("e"); F.close();
            say(F.lineFeed, bytes(F));
            F.open("r"); feeds[i] = F.read(); F.close();
        }
        say(feeds[0] === feeds[1] && feeds[1] === feeds[2], feeds[0]);
        F.open("r");
        var lines = [];
        while (!F.eof) lines.push(F.readln());
        say(lines.join(","), F.close());
        F.encoding = "BINARY"; F.open("w"); F.write("a\nb\r\nc\r\u00ff"); F.close();
        say(F.length); F.open("r"); say(F.read()); F.close();
        F.encoding = "UTF-16"; F.open("w"); F.write("a\u00fc\n"); F.close();
        var G = new File(F.fsName); G.open("r"); say(F.length, G.encoding, G.read(), G.tell()); G.close();
        var C = new File("@@/c.txt");
        say(F.copy(C), C.exists, F.copy("@@/no/x.txt"), F.error, C.rename("a b.txt"), C.error, C.name, C.rename("d.txt"), C.name, C.exists);
        say(new File("@@/zz").rename("y"), new File("@@/zz").remove(), D.remove(), D.error);
        say(new Folder("@@/sub").create(), D.getFiles().join(",").replace(/[^,]*\//g, ""), D.getFiles("?.txt").length, D.getFiles(function (f) { return f instanceof Folder; }).length);
        say(new File("@@/sub").exists, File("@@/sub") instanceof Folder, Folder(C.fsName) instanceof File, new Folder(C.fsName).exists);
        say(C.getRelativeURI(D), F.getRelativeURI("@@/sub") === F.absoluteURI, C.toSource() === 'new File ("' + C.absoluteURI + '")', new File("@@/sub/").fsName === new File("@@/sub").fsName);
        var P = new File("@@/x"); P.changePath("../y"); say(P.name, P.parent.fsName === D.fsName);
        C.readonly = true; say(C.readonly, C.open("w"), C.error); C.readonly = false; say(C.readonly, C.remove(), C.exists);
        said.join("\n");
        "#;
        // (JavaScript's own way to write a Windows path.)
        let folder = folder
            .to_string_lossy()
            .replace(r"\\?\", "")
            .replace('\\', "/");
        let (d, _prefs) = desktop(true);
        let said = says(d, &source.replace("@@", &folder));
        let said: Vec<&str> = said.lines().collect();
        assert_eq!(
            said,
            [
                "false / -1 / true / unix / ???? / false / false / -1 / false / true",
                "[] / File is not open / [] / false / File is not open",
                "false / File or folder does not exist / false / Bad argument list",
                "false / false / 0",
                "true / true / true / true / 16 / true / 16",
                r"on / e / \n / true / e\nt / 5 / true / 13 / ab\n / true",
                "false / true / 13 / false / false / 13 / true / drü / 13 / true",
                r"true / true / 7 / \ndrü / true / true / 19 / true / one\nTWO\ndrÃ¼\nab\nend",
                "true / 19 / true / 20 / true / one / true",
                "true / bc /  / true / true / abcd",
                r"windows / a\r\nb\r\nc\r\nde\r\n",
                r"macintosh / a\rb\rc\rde\r",
                r"unix / a\nb\nc\nde\n",
                r"true / a\nb\nc\nde\n",
                "a,b,c,de / true",
                "8",
                r"a\nb\r\nc\rÿ",
                r"6 / UCS-2LE / aü\n / 6",
                "true / true / false / I/O error / false / I/O error / c.txt / true / d.txt / true",
                "false / false / false / I/O error",
                "true / a%20b.txt,d.txt,sub / 1 / 1",
                "true / true / true / true",
                "d.txt / true / true / true",
                "y / true",
                "true / false / I/O error",
                "false / true / false",
            ]
        );
    }

    /// `open("e")`: only what a script writes over changes. The rest stays byte for byte, also
    /// what is no text in the encoding.
    #[test]
    fn a_word_in_the_middle_of_a_file_is_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        let source = r#"
        var F = new File("@@"), said = [];
        F.encoding = "ENCODING";
        F.open("e");
        for (var i = 0; i < 4; i++) said.push(F.readch().charCodeAt(0));
        said.push(F.tell(), F.write("\u4eba"), F.tell(), F.read(2).charCodeAt(0));
        F.close();
        said.join(" ");
        "#;
        let named = file.to_string_lossy().replace('\\', "/");
        let cases = [
            (
                "UTF-8",
                &b"a\xff\xe4\xbd \xe4\xbd\xa0\xe5\xa5\xbd\xfe\r\nend"[..],
                &b"a\xff\xe4\xbd \xe4\xba\xba\xe5\xa5\xbd\xfe\r\nend"[..],
                "97 65533 65533 32 5 true 8 22909",
            ),
            // The second: half a character, then a space.
            (
                "GBK",
                b"\xd6\xd0\xd6 \xa1\xc2\xb9\xfa\xba\xc3\xd6",
                b"\xd6\xd0\xd6 \xa1\xc2\xc8\xcb\xba\xc3\xd6",
                "20013 65533 32 247 6 true 8 22909",
            ),
        ];
        for (encoding, before, after, says_so) in cases {
            std::fs::write(&file, before).unwrap();
            let source = source.replace("@@", &named).replace("ENCODING", encoding);
            let (d, _prefs) = desktop(true);
            assert_eq!(says(d, &source), says_so, "{encoding}");
            assert_eq!(std::fs::read(&file).unwrap(), after, "{encoding}");
        }
    }

    /// A script and another program: what AE 26.2.1 gave for the same bytes.
    #[test]
    fn a_script_talks_to_another_program_as_in_ae() {
        const PAGE: &str = "HTTP/1.0 200 OK\r\nA: b\r\n\r\ngrü 你好\nline2\r\nline3\rend";
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        // Gives the page to each that asks, and says what it was asked.
        let server = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for stream in listener.incoming() {
                let (mut stream, mut request) = (stream.unwrap(), [0; 64]);
                let n = stream.read(&mut request).unwrap();
                stream.write_all(PAGE.as_bytes()).unwrap();
                asked.push(request[..n].to_vec());
                if request.starts_with(b"end") {
                    break;
                }
            }
            asked
        });
        let source = r#"
        var said = [];
        function esc(s) { return s.replace(/\r/g, "\\r").replace(/\n/g, "\\n"); }
        function ask(encoding, what) {
            var s = new Socket();
            s.timeout = 5;
            if (!s.open("@@", encoding)) throw Error(s.error);
            s.sent = s.write(what || "get\r\n");
            return s;
        }
        function all(s) {
            var t = s.read(9999), after = [s.eof, s.connected, s.read(), s.close(), s.host].join(",");
            said.push(t.length + " " + esc(t) + " " + after);
        }
        var fresh = new Socket(), keys = 0;
        for (var k in fresh) keys++;
        said.push([keys, fresh.connected, fresh.eof, fresh.timeout, fresh.encoding, fresh.error, fresh.host,
            fresh.read(), fresh.write("x"), fresh.error, fresh.close(), Socket() instanceof Socket].join(","));
        all(ask("UTF-8"));
        all(ask("BINARY"));
        var s = ask("UTF-8"), lines = [];
        $.sleep(200);
        for (var i = 0; i < 4; i++) lines.push("[" + esc(s.readln()) + "]" + (s.eof ? "e" : ""));
        said.push(lines.join(""));
        s = ask("UTF-8"); lines = [];
        for (i = 0; i < 4; i++) lines.push("[" + esc(s.read(9)) + "]");
        said.push(lines.join(""));
        s = ask("UTF-8", "end\r\n"); s.read();
        said.push([s.sent, s.host === "@@", s.open("127.0.0.1:1"), s.connected, s.host, s.error].join(","));
        said.join("\n");
        "#;
        let (d, _prefs) = desktop(true);
        let said = says(d, &source.replace("@@", &address));
        let said: Vec<&str> = said.lines().collect();
        assert_eq!(
            said,
            [
                "0,false,true,10,ASCII,,,,0,File is not open,true,true",
                r"43 HTTP/1.0 200 OK\nA: b\n\ngrü 你好\nline2\nline3end true,false,,true,",
                "53 HTTP/1.0 200 OK\\r\\nA: b\\r\\n\\r\\ngrÃ¼ ä½\u{a0}å¥½\\nline2\\r\\nline3\\rend true,false,,true,",
                r"[HTTP/1.0 200 OK][A: b][\ngrü 你好\nline2\nline3end]e[]e",
                r"[HTTP/1.0 ][200 OK\nA:][ b\n\ngrü 你][好\nline2\nl]",
                "4,true,false,false,127.0.0.1:1,Cannot connect to 127.0.0.1:1",
            ]
        );
        let asked = server.join().unwrap();
        assert_eq!(
            asked,
            [&b"get\n"[..], b"get\r\n", b"get\n", b"get\n", b"end\n"]
        );
    }

    /// With "Allow Scripts to Write Files and Access Network" off (as it is until somebody turns
    /// it on) nothing a script does reaches a file or the network: every way to do it, one by one.
    #[test]
    fn the_switch_stops_every_way_to_write_and_to_the_network() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().canonicalize().unwrap();
        std::fs::write(folder.join("a.txt"), "kept").unwrap();
        std::fs::write(folder.join("b.txt"), "other").unwrap();
        std::fs::create_dir(folder.join("empty")).unwrap();
        // A link to a file (Windows lets only some users make one).
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(folder.join("a.txt"), folder.join("link")).is_ok();
        #[cfg(windows)]
        let linked =
            std::os::windows::fs::symlink_file(folder.join("a.txt"), folder.join("link")).is_ok();
        #[cfg(not(any(unix, windows)))]
        let linked = false;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        server.set_nonblocking(true).unwrap();
        let source = r#"
        var said = [], A = new File("@@/a.txt");
        function no(what, f) {
            var said1;
            try { said1 = f(); } catch (e) { said1 = e.message; }
            said.push(what + ": " + said1);
        }
        function write(mode, path) {
            return function () { var f = new File(path); if (!f.open(mode)) return f.error; f.write("x"); f.close(); };
        }
        no("a new file", write("w", "@@/new.txt"));
        no("over a file", write("w", "@@/a.txt"));
        no("at the end of a file", write("a", "@@/a.txt"));
        no("in a file", write("e", "@@/a.txt"));
        no("through a link", write("w", "@@/link"));
        no("at the end, through a link", write("a", "@@/link"));
        no("a line", function () { var f = new File("@@/new.txt"); f.open("w"); f.writeln("x"); });
        no("a new name", function () { return A.rename("c.txt"); });
        no("the name of another file", function () { return A.rename("b.txt"); });
        no("a copy", function () { return A.copy("@@/c.txt"); });
        no("a copy over another file", function () { return A.copy("@@/b.txt"); });
        no("a file taken away", function () { return A.remove(); });
        no("a link taken away", function () { return new File("@@/link").remove(); });
        no("read only", function () { A.readonly = true; });
        no("a link made", function () { return new File("@@/made").createAlias(A.fsName); });
        no("opened with the system", function () { return A.execute(); });
        no("a new folder", function () { return new Folder("@@/sub").create(); });
        no("a folder taken away", function () { return new Folder("@@/empty").remove(); });
        no("a folder's new name", function () { return new Folder("@@/empty").rename("full"); });
        no("a folder opened with the system", function () { return new Folder("@@/empty").execute(); });
        no("a command", function () { return system.callSystem("echo x > \"@@/new.txt\""); });
        no("a connection", function () { var s = new Socket(); return s.open("@server") + s.error; });
        no("a connection by name", function () { var s = new Socket(); return s.open("localhost:@port") + s.error; });
        no("a server", function () { var s = new Socket(); return s.listen(0) + s.error; });
        A.open("r");
        said.push("read: " + A.read());
        said.join("\n");
        "#;
        let named = folder
            .to_string_lossy()
            .replace(r"\\?\", "")
            .replace('\\', "/");
        let address = server.local_addr().unwrap();
        let source = source
            .replace("@server", &address.to_string())
            .replace("@port", &address.port().to_string())
            .replace("@@", &named);
        let (d, _prefs) = desktop(false);
        let said = says(d, &source);
        let refused: Vec<_> = said.lines().filter(|s| *s != "read: kept").collect();
        assert_eq!((refused.len(), said.lines().count()), (24, 25), "{said}");
        for way in refused {
            assert!(way.contains("Permission denied"), "{way}");
        }
        // Nothing of it happened.
        let mut there: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "link")
            .collect();
        there.sort();
        assert_eq!(there, ["a.txt", "b.txt", "empty"]);
        assert_eq!(folder.join("link").symlink_metadata().is_ok(), linked);
        let text = |name| std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!(
            (text("a.txt"), text("b.txt")),
            ("kept".into(), "other".into())
        );
        let about = std::fs::metadata(folder.join("a.txt")).unwrap();
        assert!(!about.permissions().readonly());
        assert_eq!(
            server.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock,
            "nobody came"
        );
    }

    #[test]
    fn writing_needs_the_preference() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("out.txt");
        let text = json!({"path": file, "text": "x"});
        let (d, _prefs) = desktop(false);
        // As in AE: open succeeds, the write is refused.
        assert_eq!(
            d.file("open", &json!({"path": file, "mode": "w"})).unwrap(),
            json!(true)
        );
        assert!(!file.exists());
        assert_eq!(d.file("append", &text).unwrap_err(), PERMISSION_DENIED);
        assert!(
            d.file("mkdir", &json!({"path": dir.path().join("sub")}))
                .is_err()
        );
        assert!(
            d.file("callSystem", &json!({"command": "echo hi"}))
                .is_err()
        );
        std::fs::write(&file, "kept").unwrap();
        assert_eq!(
            d.file("open", &json!({"path": file, "mode": "r"})).unwrap()["text"],
            "kept"
        );
        assert!(d.file("remove", &json!({"path": file})).is_err());
        assert!(file.exists());

        let (d, _prefs) = desktop(true);
        d.file("open", &json!({"path": file, "mode": "w"})).unwrap();
        d.file("append", &text).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
        assert_eq!(
            d.file("rename", &json!({"path": file, "to": "renamed.txt"}))
                .unwrap(),
            json!(dir.path().join("renamed.txt"))
        );
        assert_eq!(
            d.file("mkdir", &json!({"path": dir.path().join("a/b")}))
                .unwrap(),
            json!(true)
        );
    }
}
