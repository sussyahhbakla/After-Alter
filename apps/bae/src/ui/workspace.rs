//! The window contents: `bae-ui`'s workbench (title bar, toolbar, workspace bar,
//! dock with the registered panels) plus the shell's status strip, About window and
//! the composition panel that shows the viewport texture until workstream 12
//! registers the real one.

use std::sync::Arc;

use bae_app::{App, Resources};
use bae_gpu::viewport::{ViewportTextureId, ViewportTextureRegistry};
use bae_ui::{
    Invocation, Panel, PanelContext, PanelKind, Workbench, WorkbenchContext, WorkbenchState,
};

use crate::document::Document;
use crate::i18n::tr;

/// What the status bar shows.
#[derive(Debug, Clone, Default)]
pub struct StatusInfo {
    /// Smoothed CPU time of a UI frame, in milliseconds.
    pub frame_ms: f32,
    /// Surface size in physical pixels.
    pub size_px: [u32; 2],
    /// Display scale.
    pub pixels_per_point: f32,
    /// Frames rendered so far.
    pub frames: u64,
    /// Why the last command failed, in the UI language (cleared by the next
    /// change).
    pub notice: String,
    /// When the notice was set: AE has no status bar, so it shows for a few
    /// seconds at the window's lower left.
    pub notice_at: Option<std::time::Instant>,
    /// Progress of a save while the notice is visible, in [0, 1].
    pub save_progress: Option<f32>,
    pub saved: bool,
    /// The notice's action, a link after its text ([`edit_notice_action`]).
    pub notice_action: Option<NoticeAction>,
    /// Optional secondary dismiss action (for example, closing a persistent
    /// waiting plug-in notice in the lower-left corner).
    pub notice_dismiss: Option<NoticeAction>,
    /// The notice stays until another comes: it is true for as long as it is there.
    pub notice_stays: bool,
    /// The notice waits for whoever it is for, who may be away (a render that ends): its few
    /// seconds begin when the user is back ([`Self::user_is_there`]).
    pub notice_kept: bool,
}

impl StatusInfo {
    /// Whether no notice shows, or only one that is about to go.
    pub fn is_free(&self) -> bool {
        let limit = match self.notice_action {
            Some(_) => NOTICE_WITH_ACTION_SECONDS,
            None if self.saved => SAVED_SECONDS,
            None => NOTICE_SECONDS,
        };
        let read = |at: std::time::Instant| at.elapsed().as_secs_f32() > limit;
        self.notice.is_empty() || self.notice_stays || self.notice_at.is_none_or(read)
    }

    /// Whether a notice shows whose link runs `command`.
    pub fn links_to(&self, command: &str) -> bool {
        let link = self.notice_action.as_ref();
        !self.is_free() && link.is_some_and(|link| link.invocation.id.as_str() == command)
    }

    /// Shows `notice` for its few seconds. False: it is what shows already (a key that
    /// repeats), and only stays longer.
    pub fn say(&mut self, notice: String) -> bool {
        let shows = |at: std::time::Instant| at.elapsed().as_secs_f32() <= NOTICE_SECONDS;
        let new = self.notice != notice || !self.notice_at.is_some_and(shows);
        self.notice_at = (!notice.is_empty()).then(std::time::Instant::now);
        self.saved = false;
        self.save_progress = None;
        self.notice = notice;
        self.notice_action = None;
        self.notice_dismiss = None;
        self.notice_stays = false;
        self.notice_kept = false;
        new
    }

    /// What the user does in the window: a notice that waited for it is read now, and goes as
    /// others do, not to lie over the panels.
    pub fn user_is_there(&mut self, events: &[egui::Event]) {
        use egui::Event::{Key, MouseWheel, PointerButton, PointerMoved, Text, Touch};
        let does = |e: &egui::Event| {
            matches!(
                e,
                PointerMoved(_)
                    | PointerButton { .. }
                    | Key { .. }
                    | MouseWheel { .. }
                    | Text(_)
                    | Touch { .. }
            )
        };
        if self.notice_kept && events.iter().any(does) {
            self.notice_kept = false;
            self.notice_at = Some(std::time::Instant::now());
        }
    }

    /// Says what a plug-in waits for, when nothing else is said; `None`: nothing, any more.
    /// True: something else is, ask again soon.
    pub fn say_waiting(&mut self, waits: Option<(String, NoticeAction, NoticeAction)>) -> bool {
        match waits {
            Some((text, action, dismiss)) if self.is_free() => {
                if !self.notice_stays || self.notice != text {
                    self.say(text);
                    self.notice_action = Some(action);
                    self.notice_dismiss = Some(dismiss);
                    self.notice_stays = true;
                }
                false
            }
            Some(_) => true,
            None => {
                if self.notice_stays {
                    self.say(String::new());
                }
                false
            }
        }
    }
}

/// What a notice offers to do about it: a link after its text.
#[derive(Debug, Clone)]
pub struct NoticeAction {
    pub label: String,
    pub invocation: Invocation,
}

impl NoticeAction {
    /// The action in the parameters of a notice (`ids::NOTICE`).
    pub fn of(params: &serde_json::Value) -> Option<Self> {
        let action = params.get("action")?;
        Some(Self {
            label: action["label"].as_str()?.to_owned(),
            invocation: Invocation::with_params(action["id"].as_str()?, action["params"].clone()),
        })
    }
}

/// Nothing took a command that something in BAE takes.
const NOTHING_TO_DO: &str = "There is nothing here for “{name}” to do.";
/// Nothing in BAE takes a command.
const NOT_POSSIBLE: &str = "BAE cannot do “{name}” yet.";

/// How long a notice stays up.
const NOTICE_SECONDS: f32 = 6.0;
const SAVED_SECONDS: f32 = 2.0;
/// How long a notice with a link stays up, after it was set or the pointer
/// last left it: time to read it, then reach for the link.
const NOTICE_WITH_ACTION_SECONDS: f32 = 12.0;

/// Where the status bar remembers when the pointer was last over a notice
/// with a link (egui temporary data).
fn notice_hover_id() -> egui::Id {
    egui::Id::new("bae-notice-hovered-at")
}

/// The About window's version line: [`bae_platform::version_line`] with the
/// build kind translated (the line itself stays English for logs).
pub(super) fn about_version() -> String {
    let build = if cfg!(debug_assertions) {
        tr("debug")
    } else {
        tr("release")
    };
    format!(
        "{} {} ({}-{}, {build})",
        bae_platform::APP_NAME,
        bae_platform::full_version(),
        std::env::consts::ARCH,
        std::env::consts::OS
    )
}

/// The GPU in the status bar: `name (backend, kind)`, the kind translated
/// (backend and adapter names are proper nouns).
pub fn gpu_summary(gpu: &bae_gpu::GpuContext) -> String {
    let info = gpu.adapter_info();
    format!(
        "{} ({}, {})",
        info.name,
        bae_gpu::backend_name(info.backend),
        tr(gpu_kind(info.device_type))
    )
}

/// English name of a kind of GPU (translated with `tr`).
pub(crate) fn gpu_kind(kind: bae_gpu::wgpu::DeviceType) -> &'static str {
    use bae_gpu::wgpu::DeviceType;
    match kind {
        DeviceType::DiscreteGpu => "Discrete GPU",
        DeviceType::IntegratedGpu => "Integrated GPU",
        DeviceType::VirtualGpu => "Virtual GPU",
        DeviceType::Cpu => "Software Rendering",
        DeviceType::Other => "Other GPU",
    }
}

/// The status bar text for a failed command.
pub fn failure_notice(error: &bae_model::CommandError) -> String {
    match error {
        bae_model::CommandError::Model(bae_model::ModelError::LayerLocked { name, .. }) => {
            tr(bae_ui::read_only::LAYER_LOCKED).replace("{name}", name)
        }
        other => tr("The last action failed: {reason}").replace("{reason}", &other.to_string()),
    }
}

/// The status bar text for what a command's step says to the user
/// ([`bae_model::EditNote`]): the agent proposal they took over by editing
/// it, or that a stronger sublayer hides their edit. Empty when it says
/// nothing.
pub fn edit_notice(stage: &bae_model::Stage, notes: &[bae_model::EditNote]) -> String {
    use bae_model::{EditNote, PrimPath, PrimType};
    let name = |path, attr| bae_ui_motion::attr_display_name(stage, path, attr);
    // Notes of one kind about proposals: the first one named, the rest counted.
    let about_proposal = |pick: fn(&EditNote) -> bool, one: &str, more: &str| {
        let picked: Vec<_> = notes
            .iter()
            .filter(|n| pick(n))
            .filter_map(|n| match n {
                EditNote::TakenOver {
                    path,
                    attr,
                    proposal,
                }
                | EditNote::Kept {
                    path,
                    attr,
                    proposal,
                } => Some((path, attr, proposal)),
                _ => None,
            })
            .collect();
        let (path, attr, proposal) = picked.first()?;
        let text = if picked.len() == 1 { tr(one) } else { tr(more) };
        Some(
            text.replace("{agent}", proposal.as_str().trim_start_matches("agent/"))
                .replace("{property}", &name(path, attr))
                .replace("{count}", &(picked.len() - 1).to_string()),
        )
    };
    let taken = about_proposal(
        |n| matches!(n, EditNote::TakenOver { .. }),
        "Took over {agent}’s proposal for “{property}”",
        "Took over {agent}’s proposal for “{property}” and {count} more",
    );
    let kept = || {
        about_proposal(
            |n| matches!(n, EditNote::Kept { .. }),
            "Kept the current “{property}”: it changed after {agent} proposed it",
            "Kept the current “{property}” and {count} more: they changed after {agent} proposed them",
        )
    };
    let hidden = || {
        let hidden: Vec<_> = notes
            .iter()
            .filter_map(|n| match n {
                EditNote::Hidden { path, attr, by } => Some((path, attr, by)),
                _ => None,
            })
            .collect();
        let (path, attr, by) = hidden.first()?;
        let text = if hidden.len() == 1 {
            tr("“{property}” is overridden by “{layer}”: your change is hidden for now")
        } else {
            tr(
                "“{property}” and {count} more are overridden by other layers: your changes are hidden for now",
            )
        };
        Some(
            text.replace("{property}", &name(path, attr))
                .replace("{layer}", by.as_str())
                .replace("{count}", &(hidden.len() - 1).to_string()),
        )
    };
    let stayed = || {
        let (holds, used) = notes.iter().find_map(|n| match n {
            EditNote::Stayed { holds, used, .. } => Some((holds, used)),
            _ => None,
        })?;
        let are = |paths: &[PrimPath], t: &PrimType| {
            let prims = paths.iter().filter_map(|p| stage.prim(p));
            prims.filter(|v| v.is_a(t)).count()
        };
        let in_comps = are(holds, &PrimType::COMP);
        let (text, count) = if in_comps > 0 {
            (STAYED[0], in_comps)
        } else if !holds.is_empty() {
            (STAYED[1], holds.len())
        } else {
            (STAYED[2], used.len())
        };
        Some(tr(text).replace("{count}", &count.to_string()))
    };
    taken
        .or_else(kept)
        .or_else(stayed)
        .or_else(hidden)
        .unwrap_or_default()
}

/// What stays of a rejected proposal: comps with something of the user's in them,
/// layers they changed, what they use.
pub(crate) const STAYED: [&str; 3] = [
    "Comps kept, since something of yours is in them: {count}",
    "Layers kept, since you changed them: {count}",
    "Items kept, since you use them: {count}",
];

/// The action of [`edit_notice`]'s text when it says edits are hidden under
/// other sublayers and the user may write them: “Edit in That Layer” moves
/// each new opinion up into the sublayer that hides it, taking over agents'
/// proposals above that one, all in one step (`opinion.move_up`), so they
/// show.
pub fn edit_notice_action(
    stage: &bae_model::Stage,
    notes: &[bae_model::EditNote],
    writable: bool,
) -> Option<NoticeAction> {
    use bae_model::EditNote;
    // The notice names a take-over or a kept value first; then this is not it.
    let other = |n: &EditNote| {
        use EditNote::{Adjusted, Animated, Hidden};
        !matches!(n, Hidden { .. } | Adjusted { .. } | Animated { .. })
    };
    if !writable || notes.iter().any(other) {
        return None;
    }
    let moves: Vec<serde_json::Value> = notes
        .iter()
        .filter_map(|n| match n {
            EditNote::Hidden { path, attr, by } if stage.layer_stack().contains(by) => {
                Some(serde_json::json!({
                    "path": path, "attr": attr, "from": stage.edit_target(), "to": by,
                }))
            }
            _ => None,
        })
        .collect();
    (!moves.is_empty()).then(|| NoticeAction {
        label: tr("Edit in That Layer").to_owned(),
        invocation: Invocation::with_params(
            "opinion.move_up",
            serde_json::json!({ "moves": moves }),
        ),
    })
}

/// The status bar template of a plugin notice (`{plugin}`, `{detail}`).
pub fn plugin_notice_template(kind: bae_plugin::NoticeKind) -> &'static str {
    use bae_plugin::NoticeKind as K;
    match kind {
        // Shown as a number of plug-ins instead (`crate::plugin_failures`).
        K::LoadFailed => "Plugin {plugin} could not be loaded and is disabled: {detail}",
        K::RenderFailed => "Plugin {plugin} failed to render a frame: {detail}",
        K::Crashed => "Plugin {plugin} crashed and will be restarted: {detail}",
        K::Disabled => {
            "Plugin {plugin} stopped working and was disabled for this session: {detail}"
        }
        K::TooMuchMemory => {
            "{plugin} took {detail} of memory and was stopped before the computer ran out: try \
             smaller settings."
        }
        K::TooSlow => {
            "“{detail}” takes too long on this graphics card and could hang the computer. Its \
             plug-in was switched off: Window > Plug-in Market > Installed."
        }
        K::Says => "{plugin} says: {detail}",
        K::NoOwnBlur => {
            "{plugin} stopped while it drew the motion blur it makes itself. It is drawn without \
             that blur until BAE is started again; how the layer moves is blurred as before."
        }
    }
}

/// The status bar text for a plugin notice (load failure, crash, disabled).
pub fn plugin_notice(notice: &bae_plugin::Notice) -> String {
    tr(plugin_notice_template(notice.kind))
        .replace("{plugin}", &notice.plugin)
        .replace("{detail}", &notice.detail)
}

/// The viewport texture the composition placeholder shows (an app resource).
#[derive(Debug, Clone, Copy)]
pub struct PlaceholderViewer(pub ViewportTextureId);

/// Registers the shell's composition viewer unless a workspace crate registered a
/// real one (it replaces `bae-ui`'s "not implemented" placeholder).
pub fn register_panels(app: &mut bae_app::AppBuilder) {
    let registry = app.registry::<PanelKind>();
    let placeholder = registry
        .snapshot()
        .entry("composition")
        .is_none_or(|e| e.owner() == &bae_app::Owner::module("bae-ui"));
    if placeholder {
        let kind = PanelKind::new("Composition", |_| Box::new(CompositionViewer));
        let _ = registry.replace(app.current_owner(), "composition", Arc::new(kind));
    }
}

/// A row of the Keyboard Shortcuts window (tests).
#[cfg(test)]
#[derive(Clone, Debug)]
pub struct ShortcutRow {
    pub id: String,
    pub params: serde_json::Value,
    /// English command title.
    pub title: String,
    /// English title of the panel / workspace argument (or a raw id when unknown).
    pub arg: Option<String>,
    /// The title in the current language, as the window shows it.
    pub shown: String,
}

/// Preferences > Startup & Repair > Reveal Preferences in Explorer / Finder.
pub const REVEAL_PREFERENCES: &str = "startup_repair.reveal_preferences_in_explorer";
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(crate) const AUDIO_HARDWARE: &str = "audio.audio_hardware_settings";
pub const MEMORY_DETAILS: &str = "memory_cpu.show_memory_usage_details";
pub const GPU_INFORMATION: &str = "memory_cpu.gpu_information";

pub(crate) fn hardware_information(
    id: &str,
    resources: &Resources,
) -> Option<(&'static str, String)> {
    match id {
        MEMORY_DETAILS => {
            let show = |n: Option<u64>| {
                n.map(|n| format!("{:.1} MB", n as f64 / (1_u64 << 20) as f64))
                    .unwrap_or_else(|| "—".to_owned())
            };
            let body = format!(
                "{} {}\nBAE ({})   {} {}",
                tr("Installed RAM:"),
                show(bae_platform::memory::total_bytes()),
                std::process::id(),
                tr("Resident Memory:"),
                show(bae_platform::memory::resident_bytes())
            );
            Some((tr("Memory Usage Details"), body))
        }
        GPU_INFORMATION => {
            let body = resources
                .get::<Arc<bae_gpu::GpuContext>>()
                .map(|gpu| {
                    let info = gpu.adapter_info();
                    let mut lines = vec![gpu_summary(gpu)];
                    if !info.driver.is_empty() {
                        lines.push(format!("{} {}", tr("Driver:"), info.driver));
                    }
                    if !info.driver_info.is_empty() {
                        lines.push(info.driver_info.clone());
                    }
                    lines.push(format!(
                        "{} {} px",
                        tr("Maximum Texture Dimension:"),
                        gpu.limits().max_texture_dimension_2d
                    ));
                    #[cfg(target_os = "linux")]
                    if let Some(name) = crate::shell::window_system::name() {
                        lines.push(format!("{} {name}", tr("Window System:")));
                    }
                    lines.join("\n")
                })
                .unwrap_or_else(|| tr("No active GPU device.").to_owned());
            Some((tr("GPU Information"), body))
        }
        _ => None,
    }
}

/// Preferences ▸ Startup & Repair ▸ Import from After Effects....
const IMPORT_FROM_AE: &str = "startup_repair.import_from_ae";
/// Parameter of `app.import_from_ae`: the last import is put back, once that was asked.
const PUT_BACK: &str = "put_back";

/// The workbench plus shell-owned windows.
pub struct Workspace {
    workbench: Workbench,
    fullscreen_before_preview: Option<bool>,
    home: bool,
    /// Preferences (app resource `Arc<PrefsStore>`; in memory when absent).
    prefs: Arc<bae_prefs::PrefsStore>,
    settings: bae_ui::settings::SettingsDialog,
    /// The names of the graphics cards, and that of the one in use.
    graphics_cards: (Vec<String>, String),
    audio_page_visible: bool,
    /// AE's Crash Repair Options at the launch after a crash.
    crash_repair: Option<super::crash_repair::CrashRepair>,
    /// Home (or the first-run role picker) waits for Crash Repair Options.
    /// Home waits for Crash Repair Options.
    start_after_crash_repair: bool,
    /// Home's Recent list, read when Home opens.
    home_projects: Option<crate::recent::Projects>,
    /// The After Effects whose settings Home offers to import, once looked for.
    ae_to_offer: Option<Option<String>>,
    /// A project is open or being opened / imported: Home no longer shows.
    project_requested: bool,
    /// AE's Clear Disk Cache / Clear 3D Cache question before a purge.
    clear_cache: Option<super::clear_cache::ClearCache>,
    /// The report of a problem, where it is only shown.
    report: Option<super::report::Report>,
    report_asked: bool,
    /// What the user wrote into the last one and did not copy.
    report_written: Option<super::report::Written>,
    /// Import from After Effects.
    ae_import: Option<crate::ae_import::Window>,
    /// It is to be opened in the next frame.
    ae_import_asked: bool,
    /// The last import is to be put back whatever goes with it: the user was asked.
    ae_put_back_asked: bool,
    /// Requests for the shell from the workspace's own dialogs (answered with
    /// the Preferences buttons' requests).
    host_requests: Vec<String>,
    /// Preferences opened: the default app for `.aep` files is read again.
    aep_query: bool,
    /// The page Preferences showed last.
    settings_page: Option<&'static str>,
    /// The first start with performance levels asks for one.
    first_level: Option<super::performance::FirstLevel>,
    /// Who has the graphics card's memory, on Preferences' page of it.
    card_memory: super::card_memory::CardMemory,
    /// AE-style alerts in turn (the first shows), over everything else.
    alerts: std::collections::VecDeque<PendingAlert>,
    /// New versions of BAE; none in tests and where nobody looks.
    pub updates: Option<crate::updates::Updates>,
    /// Why BAE cannot be restarted for one now ([`Self::updates`]), as the shell knows.
    pub busy: Option<&'static str>,
}

/// An AE-style alert ([`bae_ui::dialog::alert`]) waiting for its answer:
/// `then[n]` is what button `n` runs (`None`: nothing, as Cancel).
#[derive(Clone, Debug)]
pub struct PendingAlert {
    pub alert: bae_ui::dialog::Alert,
    pub then: Vec<Option<Invocation>>,
}

impl PendingAlert {
    /// An alert whose buttons only close it.
    pub fn new(alert: bae_ui::dialog::Alert) -> Self {
        let then = vec![None; alert.buttons.len()];
        PendingAlert { alert, then }
    }
}

impl Workspace {
    /// Whether the window filled the screen before the preview that does it now.
    pub fn fullscreen_before_preview(&self) -> Option<bool> {
        self.fullscreen_before_preview
    }

    fn import_error(path: &std::path::Path, reason: &str) -> String {
        if crate::files::is_ae_project(path) {
            crate::files::open_error(path, &anyhow::anyhow!("{reason}"))
        } else {
            reason.to_owned()
        }
    }

    /// Applying a prepared import can still fail after the file was read.
    pub fn import_failed(&mut self, inv: &Invocation, error: &dyn std::fmt::Display) {
        use bae_ui::dialog::{Alert, AlertKind};
        if inv.id == "ae.import"
            && let Some(file) = inv.params["file"].as_str()
        {
            let message = Self::import_error(std::path::Path::new(file), &error.to_string());
            self.alert(PendingAlert::new(Alert::ok(AlertKind::Error, message)));
        }
    }

    pub fn new(app: &mut App, state: WorkbenchState) -> Self {
        app.insert_resource(bae_ui_motion::dialogs::AeImportError(Self::import_error));
        let prefs = app
            .resource::<Arc<bae_prefs::PrefsStore>>()
            .cloned()
            .unwrap_or_default();
        bae_ui_motion::tools::configure_camera_keys(app, &prefs);
        if let Some(session) = app.resource::<bae_ui_motion::SharedSession>().cloned() {
            let apply = move |p: &bae_prefs::Preferences| {
                session.configure_output(
                    p.str("audio.audio_default_output"),
                    p.str("audio.audio_latency_ms")
                        .parse()
                        .expect("validated latency"),
                );
                session.lock().set_audio_mapping(
                    p.str("audio.audio_map_left") == "channel_2",
                    p.str("audio.audio_map_right") == "channel_1",
                );
            };
            apply(&prefs.current());
            prefs.subscribe(apply);
        }
        let mut workbench = Workbench::new(app, state);
        // Keyboard Shortcuts presets are files in the config folder (AE: aeks/).
        workbench.set_shortcut_presets_dir(
            app.resource::<bae_platform::AppDirs>()
                .map(|d| d.config.join(bae_ui::workbench::SHORTCUT_PRESETS_FOLDER)),
        );
        Self {
            workbench,
            fullscreen_before_preview: None,
            home: false,
            audio_page_visible: false,
            crash_repair: None,
            graphics_cards: Default::default(),
            start_after_crash_repair: false,
            home_projects: None,
            ae_to_offer: None,
            project_requested: false,
            clear_cache: None,
            report: None,
            report_asked: false,
            report_written: None,
            ae_import: None,
            ae_import_asked: false,
            ae_put_back_asked: false,
            host_requests: Vec::new(),
            aep_query: false,
            settings_page: None,
            first_level: None,
            card_memory: Default::default(),
            alerts: std::collections::VecDeque::new(),
            updates: None,
            busy: None,
            prefs,
            settings: bae_ui::settings::SettingsDialog::default()
                .with_cache_root(
                    app.resource::<bae_platform::AppDirs>()
                        .map(|dirs| dirs.cache.clone()),
                )
                .with_installed_ram(bae_platform::memory::total_bytes())
                .with_host_buttons(&[
                    "appearance.reset_coachmarks",
                    REVEAL_PREFERENCES,
                    "startup_repair.start_in_safe_mode",
                    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
                    AUDIO_HARDWARE,
                    MEMORY_DETAILS,
                    GPU_INFORMATION,
                    "disk.empty_disk_cache",
                    "3d.empty_3d_cache",
                    "startup_repair.empty_all_caches",
                    "choose",
                    "disk.clean_database_and_cache",
                    crate::file_association::SET_BAE,
                    crate::file_association::RESTORE_AE,
                    bae_ui::settings::IMPORT_SKIN,
                    IMPORT_FROM_AE,
                    bae_ui::settings::EXPORT_SKIN,
                    crate::updates::CHECK_NOW,
                    super::downloads::BUTTONS[0],
                    super::downloads::BUTTONS[1],
                    crate::folders::ADD,
                    crate::folders::AGAIN,
                ])
                .with_row_buttons(crate::folders::ROW_BUTTONS)
                .without_buttons(&super::downloads::unused_buttons())
                .without_pages(crate::updates::PAGES_OUT)
                .with_about(super::about::page()),
        }
        .with_file_association_unknown()
    }

    /// File Association's buttons wait for the system's answer.
    fn with_file_association_unknown(mut self) -> Self {
        self.settings
            .set_button_enabled(crate::file_association::SET_BAE, false);
        self.settings
            .set_button_enabled(crate::file_association::RESTORE_AE, false);
        self
    }

    /// The default app for After Effects projects, read by the shell
    /// (Preferences ▸ Startup & Repair ▸ File Association).
    pub fn set_aep_default(&mut self, state: &crate::file_association::AepDefault) {
        state.show(&mut self.settings);
    }

    /// The graphics cards Preferences offer.
    pub fn set_graphics_cards(&mut self, gpu: &bae_gpu::GpuContext) {
        let (mut names, all) = (Vec::<String>::new(), gpu.available_adapters());
        for card in all {
            let software = card.device_type == bae_gpu::wgpu::DeviceType::Cpu;
            let name = bae_gpu::card_name(card, all);
            if !software && !names.contains(&name) {
                names.push(name);
            }
        }
        self.graphics_cards = (names, bae_gpu::card_name(gpu.adapter_info(), all));
    }

    /// Opens Preferences (macOS: Settings) on `page` (`general`, …).
    pub fn show_settings(&mut self, page: Option<&str>) {
        let current = self.prefs.current();
        self.settings.set_levels(bae_ui::settings::Levels {
            automatic: bae_gpu::level::automatic().key(),
            details: bae_host::prefs::level_details,
        });
        let (cards, used) = &self.graphics_cards;
        self.settings.set_graphics_cards(cards.clone(), used);
        self.settings.open(page, &current);
        // The default app for .aep files may have changed meanwhile.
        self.aep_query = true;
    }

    /// BAE's window got the focus back: with Preferences open, the default
    /// app for After Effects projects is read again (the user may have
    /// changed it in the system's settings).
    pub fn window_focused(&mut self) {
        if self.settings.is_open() {
            self.aep_query = true;
        }
    }

    /// Whether Preferences opened since the last call: the shell reads the
    /// default app for After Effects projects again.
    pub fn take_aep_query(&mut self) -> bool {
        std::mem::take(&mut self.aep_query)
    }

    /// The folders of Preferences ▸ Plug-in & Script Folders, as the shell listed them.
    pub fn set_folders(
        &mut self,
        folders: &[crate::folders::Folder],
        unused: &[bae_aex::catalog::Unused],
    ) {
        let rows = crate::folders::rows(folders);
        self.settings.set_table(crate::folders::TABLE, rows);
        let notes = crate::folders::notes(unused);
        self.settings.set_notes(crate::folders::UNUSED, notes);
    }

    /// The folder chosen there.
    pub fn chosen_folder(&self) -> Option<std::path::PathBuf> {
        let row = self.settings.chosen_row(crate::folders::TABLE)?;
        row.cells.first().map(Into::into)
    }

    pub fn preferences_open(&self) -> bool {
        self.settings.is_open()
    }

    pub fn settings_draft(&self) -> &bae_prefs::Preferences {
        self.settings.draft()
    }

    /// The Preferences window for application acceptance tests.
    #[cfg(test)]
    pub fn settings_dialog(&mut self) -> &mut bae_ui::settings::SettingsDialog {
        &mut self.settings
    }

    /// Buttons of the Preferences window the shell runs ([`REVEAL_PREFERENCES`],
    /// `choose:<key>`).
    pub fn take_settings_requests(&mut self) -> Vec<String> {
        let mut requests = std::mem::take(&mut self.host_requests);
        requests.extend(self.settings.take_requests());
        requests.retain(|id| {
            if id == "appearance.reset_coachmarks" {
                self.workbench.reset_coachmarks();
                return false;
            }
            if id == IMPORT_FROM_AE {
                self.ae_import_asked = true;
                return false;
            }
            if id == crate::updates::CHECK_NOW {
                self.check_for_updates();
                return false;
            }
            if id == super::about::REPORT && !bae_platform::links::TAKES_REPORTS {
                self.report_asked = true;
                return false;
            }
            if let Some(page) = super::downloads::page_of(id) {
                bae_platform::open(std::path::Path::new(&page));
                return false;
            }
            if super::clear_cache::SETTINGS_BUTTONS.contains(&id.as_str())
                && let Some(purge) = super::clear_cache::Purge::of(id)
            {
                self.clear_cache = Some(super::clear_cache::ClearCache::new(purge, true));
                return false;
            }
            true
        });
        requests
    }

    /// Whether the window has anything about a new version in it, or will: only then it is
    /// drawn again for one (looking for one and finding none draws nothing).
    pub fn shows_updates(&self) -> bool {
        let updates = self.updates.as_ref();
        updates.is_some_and(|u| u.shows() || self.settings.is_open())
    }

    /// Help ▸ Check for Updates…, and the button in Preferences.
    pub fn check_for_updates(&mut self) {
        if let Some(updates) = &mut self.updates {
            updates.check();
        }
    }

    pub fn cache_free_space(&mut self, dir: &std::path::Path, free: u64) {
        self.settings.set_cache_free_space(dir, free);
    }

    /// Preferences ▸ Appearance ▸ Skin ▸ Import…: adds the skin in `text`
    /// (the chosen file) and selects it; returns its name.
    pub fn import_skin(&mut self, text: &str) -> Result<String, bae_ui::skin::SkinError> {
        self.settings.import_skin(text)
    }

    /// Preferences ▸ Appearance ▸ Skin ▸ Export…: a file name and the file.
    pub fn skin_to_export(&self) -> Option<(String, String)> {
        self.settings.skin_to_export()
    }

    /// Answers a Choose Folder… button.
    pub fn set_setting(&mut self, key: &str, value: String) {
        self.settings.set(key, value);
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub fn dock_mut(&mut self) -> &mut bae_ui::dock::Dock {
        self.workbench.dock_mut()
    }

    /// Whether Home or another dialog currently owns keyboard input.
    pub fn modal_open(&self, resources: &Resources) -> bool {
        self.home
            || !self.alerts.is_empty()
            || self.crash_repair.is_some()
            || self.clear_cache.is_some()
            || self.report.is_some()
            || self.ae_import.is_some()
            || self.workbench.modal_open(resources)
            || self.settings.is_open()
    }

    /// Home gives way to native menu commands. Other dialogs retain their modal guard.
    pub fn accepts_native_menu(&mut self, resources: &Resources, inv: &Invocation) -> bool {
        self.dismiss_home();
        (inv.id == bae_ui::action::ids::QUIT && self.alerts.is_empty())
            || !self.modal_open(resources)
    }

    /// An alert is showing or waiting to show.
    pub fn has_alerts(&self) -> bool {
        !self.alerts.is_empty()
    }

    /// Shows `pending` after the alerts before it (the same alert once: what it was asked for
    /// last goes on with the answer).
    pub fn alert(&mut self, pending: PendingAlert) {
        match (self.alerts.iter_mut()).find(|a| a.alert == pending.alert) {
            Some(waiting) if pending.then.iter().any(Option::is_some) => {
                waiting.then = pending.then;
            }
            Some(_) => {}
            None => self.alerts.push_back(pending),
        }
    }

    /// Takes the questions back whose answers run one of these.
    #[cfg(target_os = "linux")]
    pub fn withdraw(&mut self, asked_by: impl Fn(&Invocation) -> bool) {
        self.alerts
            .retain(|alert| !alert.then.iter().flatten().any(&asked_by));
    }

    /// What `alert` says does not hold any more.
    pub fn take_back(&mut self, alert: &bae_ui::dialog::Alert) {
        self.alerts.retain(|a| a.alert != *alert);
    }

    /// The alert showing, if any (the acceptance tests).
    #[cfg(test)]
    pub fn current_alert(&self) -> Option<&bae_ui::dialog::Alert> {
        self.alerts.front().map(|a| &a.alert)
    }

    /// The first alert, drawn before everything else so it takes Enter, Esc
    /// and the mnemonics first; what its chosen button runs.
    fn show_alert(&mut self, ctx: &egui::Context) -> Option<Invocation> {
        let pending = self.alerts.front()?;
        let chosen = bae_ui::dialog::alert(ctx, egui::Id::new("bae.alert"), &pending.alert)?;
        let mut pending = self.alerts.pop_front()?;
        ctx.request_repaint();
        pending.then.get_mut(chosen).and_then(Option::take)
    }

    /// Asks whether the last import is to be put back though that takes `lost` away.
    fn ask_before_put_back(&mut self, lost: String) {
        use bae_ui::dialog::{Alert, AlertButton, AlertKind};
        let buttons = vec![
            AlertButton::new(tr("Put Back")).default(),
            AlertButton::new(tr("Cancel")).cancel(),
        ];
        let id = bae_ui::action::ids::IMPORT_FROM_AE;
        let sure = Invocation::with_params(id, serde_json::json!({ PUT_BACK: true }));
        self.alert(PendingAlert {
            alert: Alert::new(AlertKind::Warning, lost, buttons),
            then: vec![Some(sure), None],
        });
    }

    /// Opens "Import from After Effects".
    fn open_ae_import(&mut self, ctx: &egui::Context, resources: &Resources) {
        if self.ae_import.is_some() {
            return;
        }
        // (A test does not depend on the AE of the computer it runs on.)
        let all = match cfg!(test) {
            true => Vec::new(),
            false => bae_host::ae_prefs::on_this_computer(),
        };
        let last = Self::ae_imports(resources).and_then(|r| r.last());
        let kind = crate::ae_import::Kind::Workspaces;
        let window = crate::ae_import::Window::new(all, kind, last.map(|i| i.from), ctx);
        self.ae_import = Some(window);
        #[cfg(all(target_os = "linux", not(test)))]
        if let Some(window) = &mut self.ae_import {
            window.look(bae_host::ae_prefs::on_other_disks);
        }
        self.dismiss_home();
    }

    fn ae_imports(resources: &Resources) -> Option<crate::ae_import::Records> {
        let dirs = resources.get::<bae_platform::AppDirs>()?;
        Some(crate::ae_import::Records::new(dirs))
    }

    /// "Import from After Effects", while it is open.
    fn show_ae_import(&mut self, ctx: &egui::Context, resources: &Resources) {
        use crate::ae_import::{self, Answer};
        if std::mem::take(&mut self.ae_import_asked) {
            self.open_ae_import(ctx, resources);
        }
        let sure = std::mem::take(&mut self.ae_put_back_asked);
        let Some(window) = &mut self.ae_import else {
            return;
        };
        let shown = window.show(ctx, &self.workbench, &self.prefs);
        let Some(answer) = sure.then_some(Answer::PutBack).or(shown) else {
            return;
        };
        let before = self.prefs.current();
        let records = Self::ae_imports(resources);
        let last = || Some(records.as_ref()?.last()?.from);
        match answer {
            Answer::Close => self.ae_import = None,
            Answer::ChooseFolder => self.host_requests.push(ae_import::CHOOSE_FOLDER.to_owned()),
            Answer::Import => {
                let (workbench, prefs) = (&mut self.workbench, &self.prefs);
                let done = ae_import::run(window, workbench, prefs, resources, records.as_ref());
                window.finish(done, last());
                self.no_ae_offer();
            }
            Answer::PutBack => {
                let Some(records) = &records else {
                    return;
                };
                let lost = ae_import::lost_by_put_back(&self.workbench, records);
                if let Some(lost) = lost.filter(|_| !sure) {
                    self.ask_before_put_back(lost);
                    ctx.request_repaint();
                    return;
                }
                let put_back =
                    ae_import::put_back(&mut self.workbench, &self.prefs, resources, records);
                window.was_put_back(last());
                use bae_ui::dialog::{Alert, AlertKind};
                self.alert(PendingAlert::new(match put_back {
                    Ok(stays) if stays.is_empty() => {
                        Alert::ok(AlertKind::Info, tr("BAE is as it was before the import."))
                    }
                    Ok(stays) => {
                        let text =
                            tr("Put back, except what was changed again since the import: {what}.");
                        let text = text.replace("{what}", &stays.join(", "));
                        Alert::ok(AlertKind::Info, text)
                    }
                    Err(error) => {
                        let text = tr("Not everything could be put back: {why}");
                        let text = text.replace("{why}", &error.to_string());
                        Alert::ok(AlertKind::Error, text)
                    }
                }));
            }
        }
        if matches!(answer, Answer::Import | Answer::PutBack) {
            bae_ui::settings::apply(&self.prefs.current());
            // Open behind it, Preferences shows what changed: OK there keeps it.
            if self.settings.is_open() {
                let before = before.to_json();
                for (key, value) in self.prefs.current().to_json() {
                    if before.get(&key) != Some(&value) {
                        self.settings.set(&key, value);
                    }
                }
            }
        }
        ctx.request_repaint();
    }

    /// The report of a problem, where nobody takes one over the web ([`super::report`]).
    fn show_report(&mut self, ctx: &egui::Context, resources: &Resources) {
        if std::mem::take(&mut self.report_asked) && self.report.is_none() {
            let written = self.report_written.take();
            self.report = Some(super::report::Report::new(ctx, resources, written));
        }
        use super::report::Pressed;
        match self.report.as_mut().and_then(|report| report.show(ctx)) {
            Some(Pressed::Logs) => self.host_requests.push(super::about::LOGS.to_owned()),
            Some(Pressed::Close) => {
                let report = self.report.take();
                self.report_written = report.and_then(super::report::Report::written);
            }
            None => {}
        }
    }

    /// The folder the user chose in "Import from After Effects".
    pub fn add_ae_folder(&mut self, folder: &std::path::Path) {
        let Some(window) = &mut self.ae_import else {
            return;
        };
        if !window.add_folder(folder) {
            let text = tr(
                "There are no settings of After Effects in this folder. The right one has files like “Adobe After Effects 26.2 Prefs.txt” in it, or folders named for versions.",
            );
            let alert = bae_ui::dialog::Alert::ok(bae_ui::dialog::AlertKind::Warning, text);
            self.alert(PendingAlert::new(alert));
        }
    }

    /// The window "Import from After Effects" (tests).
    #[cfg(test)]
    pub fn ae_import(&mut self) -> Option<&mut crate::ae_import::Window> {
        self.ae_import.as_mut()
    }

    /// Home offers to import from `ae` (tests: as if it were on this computer).
    #[cfg(test)]
    pub fn offer_ae(&mut self, ae: &str) {
        self.ae_to_offer = Some(Some(ae.to_owned()));
    }

    /// Home does not offer the import from After Effects again.
    fn no_ae_offer(&self) {
        let mut prefs = (*self.prefs.current()).clone();
        if prefs.set(bae_prefs::keys::OFFER_AE_IMPORT, false)
            && let Err(error) = self.prefs.set(prefs)
        {
            tracing::warn!("cannot save preferences: {error}");
        }
    }

    /// Edit ▸ Purge's cache items: AE's Clear Disk Cache / Clear 3D Cache
    /// question first ([`super::clear_cache`]).
    pub fn ask_clear_cache(&mut self, purge: super::clear_cache::Purge) {
        self.clear_cache = Some(super::clear_cache::ClearCache::new(purge, false));
    }

    /// BAE starts for its user, with a window: the performance level is asked for if it never
    /// was.
    pub fn offer_performance_level(&mut self) {
        self.first_level = super::performance::FirstLevel::new(&self.prefs.current());
    }

    /// Whether that window is there: it waits for whatever else asks something.
    fn asks_for_level(&self) -> bool {
        self.first_level.is_some()
            && bae_gpu::level::machine().is_some()
            && self.crash_repair.is_none()
            && self.alerts.is_empty()
            && self.clear_cache.is_none()
            && self.report.is_none()
            && self.ae_import.is_none()
            && !self.settings.is_open()
    }

    fn show_first_level(&mut self, ctx: &egui::Context) -> Option<Invocation> {
        if !self.asks_for_level() {
            return None;
        }
        let machine = bae_gpu::level::machine()?;
        let window = self.first_level.as_mut()?;
        if !window.show(ctx, &self.graphics_cards.1, machine) {
            return None;
        }
        let window = self.first_level.take()?;
        let mut prefs = (*self.prefs.current()).clone();
        window.answer(&mut prefs);
        let error = self.prefs.set(prefs).err()?;
        Some(bae_ui::panel::settings_not_saved(&error))
    }

    /// The last session crashed: show Crash Repair Options (`copy`: the
    /// recovery copy it wrote; `there`: that is on disk; `card`: it had no graphics card any more).
    pub fn offer_crash_repair(
        &mut self,
        copy: Option<std::path::PathBuf>,
        there: bool,
        card: bool,
    ) {
        self.crash_repair = Some(super::crash_repair::CrashRepair::new(copy, there, card));
    }

    /// Whether Crash Repair Options are open, and Open Project in them opens the copy at `path`.
    pub fn crash_repair_offers(&self, path: &std::path::Path) -> bool {
        let dialog = self.crash_repair.as_ref();
        dialog.is_some_and(|dialog| dialog.offers() == Some(path))
    }

    /// A project starts opening or importing (File > Open / New / Import, a
    /// recent project, a file from Finder or Explorer, a drop, the command
    /// line, a background .aep read): Home closes now and does not come back,
    /// also not after Crash Repair Options. Every open and import path calls
    /// this first.
    pub fn project_opening(&mut self) {
        self.project_requested = true;
        self.start_after_crash_repair = false;
        self.dismiss_home();
    }

    /// Whether the shortcut of `id` works while Home shows.
    fn works_over_home(id: &str) -> bool {
        use bae_ui::action::ids;
        use bae_ui_motion::actions::ids as motion;
        Self::opens_project(id)
            || matches!(
                id,
                ids::OPEN_RECENT
                    | ids::KEYBOARD_SHORTCUTS
                    | ids::HELP
                    | ids::QUIT
                    | motion::NEW_COMP
                    | motion::PROJECT_SETTINGS
            )
    }

    /// Whether `id` opens, starts or imports a project ([`Self::project_opening`]).
    fn opens_project(id: &str) -> bool {
        use bae_ui_motion::actions::ids as motion;
        matches!(
            id,
            bae_ui::action::ids::OPEN_PROJECT
                | bae_ui::action::ids::NEW_PROJECT
                | motion::IMPORT_FILE
                | motion::IMPORT_MULTIPLE
                | motion::IMPORT_AE_PROJECT
                | "ae.import"
                | "item.import"
        )
    }

    /// Close the startup Home screen as soon as a command or project takes its place.
    pub fn dismiss_home(&mut self) {
        if self.home {
            self.home = false;
            // Native events can arrive before another frame refreshes the workbench.
            let asks_for_level = self.asks_for_level();
            self.workbench.set_external_modal(
                asks_for_level
                    || self.settings.is_open()
                    || !self.alerts.is_empty()
                    || self.crash_repair.is_some()
                    || self.clear_cache.is_some()
                    || self.report.is_some()
                    || self.ae_import.is_some(),
            );
        }
    }

    /// No project at startup: AE's Home screen (Preferences ▸ Startup &
    /// Repair ▸ Enable Home Screen), after Crash Repair Options when those show.
    pub fn start_without_project(&mut self) {
        // An open or import already started (a project double-clicked in
        // Finder arrives just after launch): no Home over it.
        if self.project_requested {
            return;
        }
        if self.crash_repair.is_some() {
            self.start_after_crash_repair = true;
            return;
        }
        if self
            .prefs
            .current()
            .bool("startup_repair.enable_home_screen")
        {
            self.home = true;
            self.home_projects = None;
        }
    }

    /// Model commands listed in the shortcut editor.
    pub fn set_extra_commands(&mut self, commands: Vec<(String, String)>) {
        self.workbench.set_extra_commands(commands);
    }

    /// Every row of the Keyboard Shortcuts window: command id, parameters, the
    /// English title parts (command, argument) and the title as shown now.
    #[cfg(test)]
    pub fn shortcut_rows(&self) -> Vec<ShortcutRow> {
        self.workbench
            .shortcut_commands()
            .into_iter()
            .map(|e| {
                let (title, arg) = self.workbench.command_title_parts(&e.id, &e.params);
                let shown = self.workbench.command_title(&e.id, &e.params);
                ShortcutRow {
                    id: e.id,
                    params: e.params,
                    title,
                    arg,
                    shown,
                }
            })
            .collect()
    }

    /// Use a temporary presets folder for shortcut acceptance tests.
    #[cfg(all(test, any(target_os = "macos", windows)))]
    pub fn set_shortcut_presets_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.workbench.set_shortcut_presets_dir(dir);
    }

    /// Whether the state should be saved now (OK in Keyboard Shortcuts).
    pub fn take_save_request(&mut self) -> bool {
        self.workbench.take_save_request()
    }

    /// The state to persist between sessions.
    pub fn state(&mut self) -> WorkbenchState {
        self.workbench.state()
    }

    /// Opens the About window.
    pub fn show_about(&mut self) {
        self.show_settings(Some(super::about::PAGE));
    }

    /// Builds the UI for one frame; returns the invocations it produced.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        status: &StatusInfo,
        doc: &Document,
        resources: &Resources,
    ) -> Vec<Invocation> {
        let answered = self.show_alert(ui.ctx());
        if self.settings.is_open()
            && let Some(updates) = &self.updates
        {
            for (placeholder, value) in updates.infos() {
                self.settings.set_info(placeholder, value);
            }
        }
        if self.settings.is_open() && self.settings.page() == super::card_memory::PAGE {
            let media = resources.get::<Arc<bae_media::MediaLibrary>>();
            let bar = self.card_memory.bar(ui.ctx(), media.map(|m| &**m));
            self.settings.set_memory_bar(bar);
        } else {
            self.card_memory.closed();
        }
        let mut out = self.frame_ui(ui, status, doc, resources);
        out.extend(answered);
        out.extend(self.show_updates(ui.ctx(), resources));
        out
    }

    /// The box about a new version, over everything but a playback on the whole screen.
    fn show_updates(&mut self, ctx: &egui::Context, resources: &Resources) -> Option<Invocation> {
        let updates = self.updates.as_mut()?;
        let session = resources.get::<bae_ui_motion::SharedSession>();
        let (playing, whole_screen) = session.map_or((false, false), |s| {
            let s = s.lock();
            (s.is_playing(), s.fullscreen_preview())
        });
        if whole_screen {
            return None;
        }
        let calm = !playing && !ctx.input(|i| i.pointer.any_down());
        updates.show(ctx, self.busy, calm)
    }

    /// `panels` side by side on black, each `size` large, wrapped at the
    /// window's right edge: the headless mode's screenshots of panel layouts.
    pub fn panel_sheet(
        &mut self,
        ui: &mut egui::Ui,
        panels: &[(bae_ui::PanelId, egui::Vec2)],
        doc: &Document,
        resources: &Resources,
    ) -> Vec<Invocation> {
        const GAP: f32 = 4.0;
        let title = doc.title();
        let cx = WorkbenchContext {
            stage: doc.stage(),
            author: doc.author(),
            resources,
            title: &title,
            dirty: doc.is_dirty(),
        };
        let screen = ui.ctx().viewport_rect();
        ui.painter()
            .rect_filled(screen, 0.0, bae_ui::theme::color::APP_BG);
        let (mut at, mut row) = (screen.min, 0.0_f32);
        let mut out = Vec::new();
        for (i, (panel, size)) in panels.iter().enumerate() {
            if at.x > screen.left() && at.x + size.x > screen.right() {
                at = egui::pos2(screen.left(), at.y + row + GAP);
                row = 0.0;
            }
            let rect = egui::Rect::from_min_size(at, *size);
            ui.painter()
                .rect_filled(rect, 0.0, bae_ui::theme::color::PANEL);
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(i).max_rect(rect));
            child.set_clip_rect(rect);
            out.extend(self.workbench.present_panel(&mut child, &cx, panel.clone()));
            at.x += size.x + GAP;
            row = row.max(size.y);
        }
        out
    }

    fn frame_ui(
        &mut self,
        ui: &mut egui::Ui,
        status: &StatusInfo,
        doc: &Document,
        resources: &Resources,
    ) -> Vec<Invocation> {
        // Preferences ▸ Previews ▸ Built-in Replacements.
        let searches = self
            .prefs
            .current()
            .bool(bae_prefs::keys::QUICK_SEARCH_BY_BAE);
        let off = (!searches).then(bae_ui_motion::quick_apply_console);
        self.workbench.without_keys(off.into_iter().collect());
        // Preferences ▸ Appearance ▸ Use System Color Picker.
        bae_ui::color_picker::set_system_picker(
            ui.ctx(),
            self.prefs
                .current()
                .bool("appearance.use_system_color_picker")
                .then(crate::shell::system_color::picker)
                .flatten(),
        );
        // egui uses these timings for hover tips on both enabled and disabled controls.
        let show_tips = self.prefs.current().bool("appearance.show_tool_tips");
        let interaction = &ui.ctx().global_style().interaction;
        if show_tips == interaction.tooltip_delay.is_infinite() {
            let defaults = egui::style::Interaction::default();
            ui.ctx().global_style_mut(|style| {
                style.interaction.tooltip_delay = if show_tips {
                    defaults.tooltip_delay
                } else {
                    f32::INFINITY
                };
                style.interaction.tooltip_grace_time = if show_tips {
                    defaults.tooltip_grace_time
                } else {
                    0.0
                };
            });
        }
        let mut fullscreen = false;
        if let Some(session) = resources.get::<bae_ui_motion::SharedSession>() {
            let audio_page = self.settings.is_open() && self.settings.page() == "audio";
            if audio_page && !self.audio_page_visible {
                session.refresh_output_devices();
                #[cfg(target_os = "linux")]
                self.settings
                    .set_button_enabled(AUDIO_HARDWARE, crate::sound_settings::there());
            }
            self.audio_page_visible = audio_page;
            session.keep_sound();
            let mut s = session.lock();
            s.sync_playback(doc.stage());
            let now = std::time::Instant::now();
            s.tick(now);
            if let Some(delay) = s.animate_peers(doc.stage(), now) {
                ui.ctx().request_repaint_after(delay);
            }
            if audio_page {
                let devices = s.output_devices();
                self.settings.set_audio_output(
                    s.audio_output_info(),
                    s.audio_buffer_ms(),
                    &devices.default_name,
                    devices.outputs.clone(),
                );
                if !devices.system.is_empty() {
                    self.settings.set_info("<SoundSystem>", &*devices.system);
                }
                if s.audio_device_pending() {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(50));
                }
            }
            if s.fullscreen_preview()
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                s.stop();
            }
            fullscreen = s.fullscreen_preview();
            drop(s);
            // Follow (Window ▸ Collaborators): the view stays on theirs; Esc
            // stops it unless a field or a menu takes it.
            if let Some(collaborators) = resources.get::<bae_ui::presence::Collaborators>() {
                let escape = collaborators.following().is_some()
                    && ui.memory(|m| m.focused().is_none())
                    && !egui::Popup::is_any_open(ui.ctx())
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                bae_ui_motion::presence::follow(session, doc.stage(), collaborators, escape);
            }
        }
        if fullscreen && self.fullscreen_before_preview.is_none() {
            self.fullscreen_before_preview =
                Some(ui.input(|i| i.viewport().fullscreen.unwrap_or(false)));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        } else if !fullscreen && let Some(previous) = self.fullscreen_before_preview.take() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(previous));
        }
        let title = doc.title();
        let cx = WorkbenchContext {
            stage: doc.stage(),
            author: doc.author(),
            resources,
            title: &title,
            dirty: doc.is_dirty(),
        };
        // (Before the full-screen preview: a question over it has the keys, not the project.)
        let asks_for_level = self.asks_for_level();
        self.workbench.set_external_modal(
            asks_for_level
                || self.settings.is_open()
                || !self.alerts.is_empty()
                || self.crash_repair.is_some()
                || self.clear_cache.is_some()
                || self.report.is_some()
                || self.ae_import.is_some(),
        );
        if fullscreen {
            let screen = ui.ctx().viewport_rect();
            let mut picture = ui.new_child(egui::UiBuilder::new().max_rect(screen));
            picture.set_clip_rect(screen);
            return self.workbench.present_panel(
                &mut picture,
                &cx,
                bae_ui::PanelId::new("composition"),
            );
        }
        // AE 26.2.1: Home covers the panels, and the keys that open, start or
        // import something still work; it goes.
        let mut over_home = Vec::new();
        if self.home {
            if !self.workbench.modal_open(resources) {
                let takes = &Self::works_over_home;
                over_home = (self.workbench).shortcuts_over_a_page(ui.ctx(), resources, takes);
            }
            // (The manual opens in the browser: Home stays.)
            if (over_home.iter()).all(|inv| inv.id == bae_ui::action::ids::HELP) {
                self.workbench.set_external_modal(true);
            } else {
                self.dismiss_home();
            }
        }
        self.workbench.set_notice_clickable(
            status.notice_action.is_some() || status.notice_dismiss.is_some(),
        );
        let mut clicked = None;
        // Home covers the panels and what floats over them, not what somebody waits for.
        let over_page = self.home && status.notice_stays;
        let mut out = self.workbench.ui(ui, &cx, |ui| {
            if !over_page {
                clicked = status_bar(ui, status);
            }
        });
        out.extend(over_home);
        out.extend(clicked);
        if let Some(dialog) = &self.crash_repair {
            use super::crash_repair::Choice;
            match dialog.show(ui.ctx()) {
                None => {}
                Some(Choice::Continue) => {
                    self.crash_repair = None;
                    if std::mem::take(&mut self.start_after_crash_repair) {
                        self.start_without_project();
                    }
                }
                Some(Choice::OpenCopy(path)) => {
                    self.crash_repair = None;
                    // A project opens: no Home.
                    self.start_after_crash_repair = false;
                    out.push(Invocation::with_params(
                        bae_ui::action::ids::OPEN_PROJECT,
                        serde_json::json!({ "path": path }),
                    ));
                }
                Some(Choice::StartInSafeMode) => {
                    self.crash_repair = None;
                    self.host_requests
                        .push(super::crash_repair::START_IN_SAFE_MODE.to_owned());
                }
            }
        } else if self.home {
            use super::home::{self, Choice};
            if self.home_projects.is_none()
                && let Some(dirs) = resources.get::<bae_platform::AppDirs>()
            {
                let ctx = ui.ctx().clone();
                let projects = crate::recent::Projects::look_for(dirs, move || {
                    ctx.request_repaint();
                });
                self.home_projects = Some(projects);
            }
            let rows = self.home_projects.as_mut().map(|projects| {
                projects.hear();
                home::rows(projects)
            });
            let rows = rows.unwrap_or_default();
            let screen = ui.ctx().content_rect();
            let area = egui::Rect::from_min_max(
                // (Below a menu bar drawn in the window.)
                egui::pos2(
                    screen.left(),
                    ui.max_rect().top() + bae_ui::titlebar::height(),
                ),
                screen.max,
            );
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            let offer = self.prefs.current().bool(bae_prefs::keys::OFFER_AE_IMPORT);
            if offer && self.ae_to_offer.is_none() {
                // (A test does not depend on the AE of the computer it runs on.)
                self.ae_to_offer = match cfg!(test) {
                    true => Some(None),
                    false => crate::ae_import::newest(ui.ctx()),
                };
            }
            let ae = self.ae_to_offer.iter().flatten().next().filter(|_| offer);
            if let Some(choice) = home::show(ui.ctx(), area, &rows, now, ae.map(String::as_str)) {
                let mut stays = false;
                match choice {
                    Choice::ImportFromAe => self.ae_import_asked = true,
                    Choice::NoAeOffer => {
                        self.no_ae_offer();
                        stays = true;
                    }
                    Choice::NewProject => {
                        out.push(Invocation::new(bae_ui::action::ids::NEW_PROJECT))
                    }
                    Choice::OpenProject => {
                        out.push(Invocation::new(bae_ui::action::ids::OPEN_PROJECT))
                    }
                    Choice::Open(path) => out.push(Invocation::with_params(
                        bae_ui::action::ids::OPEN_PROJECT,
                        serde_json::json!({ "path": path }),
                    )),
                    Choice::PluginMarket => out.push(Invocation::plugin_market()),
                    Choice::Close => {}
                }
                if !stays {
                    self.dismiss_home();
                }
            }
            if over_page {
                let corner = screen.left_bottom() + egui::vec2(8.0, -28.0);
                let notice = egui::Area::new(egui::Id::new("bae-notice-over-home"))
                    .order(egui::Order::Tooltip)
                    .pivot(egui::Align2::LEFT_BOTTOM)
                    .fixed_pos(corner)
                    .show(ui.ctx(), |ui| status_bar(ui, status));
                out.extend(notice.inner);
            }
        }
        out.extend(self.show_first_level(ui.ctx()));
        self.show_ae_import(ui.ctx(), resources);
        self.show_report(ui.ctx(), resources);
        // Over Preferences when a button there opened it: drawn first, it
        // takes Enter and Esc before the Preferences window sees them.
        if let Some(dialog) = &mut self.clear_cache
            && let Some(ok) = dialog.show(ui.ctx(), resources)
        {
            let (purge, from_settings) = (dialog.purge(), dialog.in_settings());
            self.clear_cache = None;
            if ok {
                let current = self.prefs.current();
                let prefs = if from_settings {
                    self.settings.draft()
                } else {
                    &current
                };
                let root = resources
                    .get::<bae_platform::AppDirs>()
                    .map(|d| d.cache.clone());
                super::clear_cache::clear(purge, resources, prefs, root.as_deref());
                if purge == super::clear_cache::Purge::All {
                    out.push(Invocation::with_params(
                        bae_ui_motion::actions::ids::PURGE,
                        serde_json::json!({"what": "image_cache_memory"}),
                    ));
                }
            }
        }
        if self.settings.is_open() {
            let outcome = self.settings.show(ui.ctx());
            if outcome == bae_ui::settings::Outcome::None {
                if let Some(draft) = self.settings.take_display_preview() {
                    self.prefs.preview_display(Some(draft));
                    bae_ui::settings::apply(draft);
                    ui.ctx().request_repaint();
                }
            } else {
                self.prefs.preview_display(None);
                if let bae_ui::settings::Outcome::Ok(prefs) = outcome
                    && let Err(error) = self.prefs.set(prefs)
                {
                    out.push(bae_ui::panel::settings_not_saved(&error));
                }
                bae_ui::settings::apply(&self.prefs.current());
                ui.ctx().request_repaint();
            }
        }
        let page = self.settings.is_open().then(|| self.settings.page());
        if page != self.settings_page {
            self.settings_page = page;
            if page == Some(crate::folders::PAGE) {
                self.host_requests.push(crate::folders::LIST.to_owned());
            }
        }
        out
    }

    /// What actions asked for since the last frame ([`bae_ui::Workbench::take_invocations`]).
    pub fn take_invocations(&mut self) -> Vec<Invocation> {
        self.workbench.take_invocations()
    }

    /// [`bae_ui::Workbench::step_back`].
    pub fn step_back(&mut self, id: &str) -> Option<bae_ui::dock::FrameId> {
        self.workbench.step_back(id)
    }

    /// [`bae_ui::Workbench::step_forward`].
    pub fn step_forward(&mut self, frame: bae_ui::dock::FrameId) {
        self.workbench.step_forward(frame);
    }

    /// Lets the focused panel and the workbench handle `inv`; returns it back if the
    /// shell has to (undo/redo, application actions, model commands).
    pub fn handle(
        &mut self,
        inv: Invocation,
        doc: &Document,
        resources: &Resources,
    ) -> Option<Invocation> {
        if inv.id == "app.home" {
            // An explicit visit does not depend on the startup preference.
            self.home_projects = None;
            self.home = true;
            self.workbench.set_external_modal(true);
            return None;
        }
        if Self::opens_project(&inv.id) {
            self.project_opening();
        }
        let title = String::new();
        let cx = WorkbenchContext {
            stage: doc.stage(),
            author: doc.author(),
            resources,
            title: &title,
            dirty: false,
        };
        if inv.id == bae_ui::action::ids::IMPORT_FROM_AE {
            match inv.params[PUT_BACK] == true {
                true => self.ae_put_back_asked = true,
                false => self.ae_import_asked = true,
            }
            return None;
        }
        if inv.id == super::performance::LOWER {
            let mut prefs = (*self.prefs.current()).clone();
            super::performance::lower(&mut prefs);
            let error = self.prefs.set(prefs).err()?;
            return Some(bae_ui::panel::settings_not_saved(&error));
        }
        if inv.id == bae_ui_motion::actions::ids::FEEDBACK && !bae_platform::links::TAKES_REPORTS {
            self.report_asked = true;
            return None;
        }
        if self.workbench.handle(&inv, &cx) {
            return None;
        }
        let mut inv = inv;
        if matches!(inv.id.as_str(), "attr.set_at" | "attr.set_many")
            && resources
                .get::<bae_ui_motion::SharedSession>()
                .is_some_and(|s| s.lock().auto_key)
        {
            inv.params["auto_key"] = true.into();
        }
        Some(inv)
    }

    /// The menus modules contributed (`Registry<MenuItemSpec>`), for the active
    /// workspace.
    pub fn contributed_menus(&self, app: &App) -> bae_ui::MenuTree {
        match app.get_registry::<bae_ui::MenuItemSpec>() {
            // Entries AE sorts by name follow the display language.
            Some(registry) => bae_ui::menu::build_menus_localized(
                &registry.snapshot(),
                self.workbench.active_workspace(),
                &|t| bae_ui::tr(t).to_owned(),
            ),
            None => bae_ui::MenuTree::default(),
        }
    }

    /// The action ids the app's modules handle (`bae_ui::menu::handled_actions`):
    /// menu items of other actions stay greyed.
    pub fn handled_actions(&self, app: &App) -> std::collections::HashSet<String> {
        let handlers = app.get_registry::<dyn bae_ui::ActionHandler>();
        let infos = app.get_registry::<bae_ui::ActionInfo>();
        let panels = app.get_registry::<bae_ui::PanelKind>();
        match (handlers, infos, panels) {
            (Some(h), Some(i), Some(p)) => {
                bae_ui::menu::handled_actions(&h.snapshot(), &i.snapshot(), &p.snapshot())
            }
            _ => Default::default(),
        }
    }

    /// What to say when nothing took `inv`; None: that is no surprise. In the UI language, and
    /// for the log.
    pub fn not_taken(&self, app: &App, inv: &Invocation) -> Option<(String, String)> {
        if bae_ui_motion::why::is_quiet(&inv.id) {
            return None;
        }
        let info = app.get_registry::<bae_ui::ActionInfo>();
        let info = info.and_then(|r| r.snapshot().get(&inv.id).map(|i| i.title.clone()));
        let why = if info.is_some() || self.handled_actions(app).contains(&inv.id) {
            NOTHING_TO_DO
        } else {
            NOT_POSSIBLE
        };
        let title = info.unwrap_or_else(|| inv.id.clone());
        let name = tr(&title).trim_end_matches(['.', '…']);
        let log = why.replace("{name}", &inv.id);
        Some((tr(why).replace("{name}", name), log))
    }

    /// Gives the panel `kind` the keyboard focus (tests: the shortcut sweep).
    #[cfg(test)]
    pub fn focus_panel(&mut self, kind: &str) {
        if let Some(id) = self.open_panels().into_iter().find(|p| p.kind() == kind) {
            self.workbench.dock_mut().focus_panel(&id);
        }
    }

    /// Brings a panel to the front, open or not.
    pub fn show_panel(&mut self, id: &str) {
        self.workbench.open_panel(bae_ui::PanelId::new(id));
    }

    /// The panel kind that has the keyboard focus.
    pub fn focused_kind(&self) -> Option<String> {
        self.workbench.focused_panel().map(|p| p.kind().to_owned())
    }

    /// Panels open in the dock (Window menu check marks).
    pub fn open_panels(&self) -> Vec<bae_ui::PanelId> {
        self.workbench.dock().layout.panel_ids()
    }

    /// The effective keymap of the active workspace (menu shortcuts).
    #[cfg(target_os = "macos")]
    pub fn set_standard_system_shortcuts(&mut self, standard: bool) {
        self.workbench.set_standard_system_shortcuts(standard);
    }

    #[cfg(test)]
    pub fn workbench(&mut self) -> &mut Workbench {
        &mut self.workbench
    }

    pub fn keymap(&self) -> &bae_ui::Keymap {
        self.workbench.keymap()
    }

    /// Remember the workspace independently of project edits and undo.
    pub fn remember_project_workspace(&self, doc: &mut Document) {
        doc.set_manifest_field("workspace", Some(self.active_workspace().into()));
    }

    pub fn restore_project_workspace(&mut self, doc: &Document) {
        if !self
            .prefs
            .current()
            .bool("project.preserve_current_workspace_on_open")
            && let Some(id) = doc.manifest_field("workspace").and_then(|v| v.as_str())
        {
            self.workbench.switch_workspace(id);
        }
    }

    /// Id of the active workspace.
    pub fn active_workspace(&self) -> &str {
        self.workbench.active_workspace()
    }

    /// The titles of all workspaces.
    #[cfg(test)]
    pub fn workspace_titles(&self) -> Vec<String> {
        let all = self.workbench.workspaces();
        all.map(|(_, w)| w.title.clone()).collect()
    }

    /// English title of the active workspace.
    pub fn active_workspace_title(&self) -> &str {
        self.workspace_title(self.workbench.active_workspace())
            .unwrap_or("")
    }

    pub fn workspace_title(&self, workspace: &str) -> Option<&str> {
        self.workbench
            .workspaces()
            .find(|(id, _)| *id == workspace)
            .map(|(_, p)| p.title.as_str())
    }

    /// Workspace ids and English titles in bar order (Window menu).
    pub fn workspaces(&self) -> Vec<(String, String)> {
        self.workbench
            .workspaces()
            .map(|(id, p)| (id.to_owned(), p.title.clone()))
            .collect()
    }
}

/// A refused edit's notice, shown for a few seconds at the window's lower
/// left (BAE keeps AE's window: no status bar). Its action, when clicked.
/// A notice with a link stays longer, and while the pointer is over it.
fn status_bar(ui: &mut egui::Ui, status: &StatusInfo) -> Option<Invocation> {
    if status.notice.is_empty() {
        return None;
    }
    let linked = status.notice_action.is_some() || status.notice_dismiss.is_some();
    let (limit, hovered_at) = if linked {
        let hovered_at: Option<std::time::Instant> =
            ui.ctx().data(|d| d.get_temp(notice_hover_id()));
        (NOTICE_WITH_ACTION_SECONDS, hovered_at)
    } else {
        (
            if status.saved {
                SAVED_SECONDS
            } else {
                NOTICE_SECONDS
            },
            None,
        )
    };
    // The later of when it was set and when the pointer last left it.
    let since = match (status.notice_at, hovered_at) {
        (Some(at), Some(hovered)) => Some(at.max(hovered)),
        (at, _) => at,
    };
    let age = since.map_or(0.0, |at| at.elapsed().as_secs_f32());
    if !status.notice_stays && !status.notice_kept {
        if age > limit {
            return None;
        }
        if status.saved {
            let left = limit - age;
            if left < 0.25 {
                ui.multiply_opacity(left / 0.25);
                ui.ctx().request_repaint();
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f32(left - 0.25));
            }
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs_f32((limit - age).max(0.05)));
    }
    let shown = egui::Frame::new()
        .fill(bae_ui::theme::color::FIELD)
        .stroke(egui::Stroke::new(1.0, bae_ui::theme::color::FIELD_BORDER))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // One line: the floating area has no width to wrap to (it
                // broke the text after every character).
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&status.notice)
                            .size(11.5)
                            .color(bae_ui::theme::color::TEXT_STRONG),
                    )
                    .wrap_mode(egui::TextWrapMode::Extend),
                );
                let mut clicked = None;
                if let Some(action) = status.notice_action.as_ref() {
                    let link = egui::Link::new(
                        egui::RichText::new(&action.label)
                            .size(11.5)
                            .color(bae_ui::theme::color::ACCENT),
                    );
                    if ui.add(link).clicked() {
                        clicked = Some(action.invocation.clone());
                    }
                }
                if let Some(dismiss) = status.notice_dismiss.as_ref() {
                    ui.add_space(4.0);
                    let link = egui::Link::new(
                        egui::RichText::new(&dismiss.label)
                            .size(11.5)
                            .color(bae_ui::theme::color::TEXT_DIM),
                    );
                    if ui.add(link).clicked() {
                        clicked = Some(dismiss.invocation.clone());
                    }
                }
                clicked
            })
            .inner
        });
    if let Some(fraction) = status.save_progress {
        let r = shown.response.rect.shrink(1.0);
        let line = egui::Rect::from_min_size(
            r.left_bottom() - egui::vec2(0.0, 2.0),
            egui::vec2(r.width() * fraction.clamp(0.0, 1.0), 2.0),
        );
        ui.painter()
            .rect_filled(line, 1.0, bae_ui::theme::color::ACCENT);
    }
    if linked && ui.rect_contains_pointer(shown.response.rect) {
        ui.ctx()
            .data_mut(|d| d.insert_temp(notice_hover_id(), std::time::Instant::now()));
    }
    shown.inner
}

/// Shows the published viewport texture, fitted into the panel.
struct CompositionViewer;

impl Panel for CompositionViewer {
    fn tab(&self, _cx: &PanelContext<'_>) -> bae_ui::TabInfo {
        bae_ui::TabInfo::new(tr("Composition"))
            .label(bae_ui::theme::label_color(15))
            .viewer()
    }

    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
        let image = cx
            .resources
            .get::<PlaceholderViewer>()
            .zip(cx.resources.get::<Arc<ViewportTextureRegistry>>())
            .and_then(|(viewer, registry)| {
                let handle = registry.display_handle(viewer.0)?;
                let texture = registry.get(viewer.0)?;
                Some((handle, texture.size))
            });
        match image {
            Some((handle, [w, h])) => {
                // Fit the comp into the panel, keeping its aspect ratio.
                let available = ui.available_size();
                let scale = (available.x / w as f32)
                    .min(available.y / h as f32)
                    .min(1.0);
                let size = egui::vec2(w as f32, h as f32) * scale.max(0.01);
                ui.centered_and_justified(|ui| {
                    ui.add(egui::Image::new((egui::TextureId::User(handle), size)));
                });
            }
            None => {
                ui.centered_and_justified(|ui| {
                    ui.weak(tr("Composition viewer: render output appears here."));
                });
            }
        }
    }
}

#[cfg(test)]
mod notice_tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// The texts `status_bar` draws for `status` in one frame, with the
    /// pointer at `pointer`.
    fn draw(ctx: &egui::Context, status: &StatusInfo, pointer: egui::Pos2) -> Vec<String> {
        let raw = egui::RawInput {
            events: vec![egui::Event::PointerMoved(pointer)],
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| {
            status_bar(ui, status);
        });
        out.textures_delta.clear();
        fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.galley.text().to_owned()),
                egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let mut texts = Vec::new();
        for s in &out.shapes {
            collect(&s.shape, &mut texts);
        }
        texts
    }

    fn status(age: Duration, linked: bool) -> StatusInfo {
        StatusInfo {
            notice: "hidden".into(),
            notice_at: Some(Instant::now() - age),
            notice_action: linked.then(|| NoticeAction {
                label: "Edit in That Layer".into(),
                invocation: Invocation::new("opinion.move_up"),
            }),
            ..Default::default()
        }
    }

    #[test]
    fn a_save_confirmation_fades_in_two_seconds() {
        let ctx = bae_ui::testing::ctx_with_fonts();
        let mut status = StatusInfo::default();
        status.say("Saved 22:21".to_owned());
        status.saved = true;
        assert_eq!(draw(&ctx, &status, egui::Pos2::ZERO), ["Saved 22:21"]);
        status.notice_at = Some(Instant::now() - Duration::from_millis(2100));
        assert!(status.is_free());
        assert!(draw(&ctx, &status, egui::Pos2::ZERO).is_empty());
    }

    /// Something else can be said once a notice is gone.
    #[test]
    fn the_corner_is_free_once_the_notice_is_gone() {
        for (age, linked, free) in [
            (5, false, false),
            (7, false, true),
            (7, true, false),
            (13, true, true),
        ] {
            let status = status(Duration::from_secs(age), linked);
            assert_eq!(status.is_free(), free, "{age} s, link {linked}");
            assert_eq!(status.links_to("opinion.move_up"), linked && !free);
            assert!(!status.links_to("opinion.move_down"));
        }
        assert!(StatusInfo::default().is_free());
    }

    /// A notice with a link stays 12 s (others 6 s), and while the pointer
    /// is over it; once the pointer leaves, the 12 s start again.
    #[test]
    fn a_notice_with_a_link_stays_longer_and_while_hovered() {
        let ctx = bae_ui::testing::ctx_with_fonts();
        let away = egui::pos2(900.0, 900.0);
        let shown = |texts: &[String]| texts.iter().any(|t| t == "hidden");
        assert!(!shown(&draw(
            &ctx,
            &status(Duration::from_secs(8), false),
            away
        )));
        assert!(shown(&draw(
            &ctx,
            &status(Duration::from_secs(8), true),
            away
        )));
        assert!(!shown(&draw(
            &ctx,
            &status(Duration::from_secs(13), true),
            away
        )));

        // Hovered: it stays however old it is.
        let fresh = status(Duration::ZERO, true);
        draw(&ctx, &fresh, away);
        let over = egui::pos2(12.0, 8.0);
        let old = status(Duration::from_secs(60), true);
        // Last hovered 10 s ago: still up, and the pointer over it now
        // starts the time again.
        ctx.data_mut(|d| {
            d.insert_temp(notice_hover_id(), Instant::now() - Duration::from_secs(10))
        });
        assert!(shown(&draw(&ctx, &old, over)));
        let hovered_at: Option<Instant> = ctx.data(|d| d.get_temp(notice_hover_id()));
        assert!(hovered_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)));
        // The pointer left 5 s ago: still up; 13 s ago: gone.
        ctx.data_mut(|d| d.insert_temp(notice_hover_id(), Instant::now() - Duration::from_secs(5)));
        assert!(shown(&draw(&ctx, &old, away)));
        ctx.data_mut(|d| {
            d.insert_temp(notice_hover_id(), Instant::now() - Duration::from_secs(13))
        });
        assert!(!shown(&draw(&ctx, &old, away)));
    }
}
