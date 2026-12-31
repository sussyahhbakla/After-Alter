//! # bae-script — After Effects-style scripts on QuickJS
//!
//! Runs JavaScript written against the common subset of the AE scripting object
//! model (`app.project`, items, `CompItem`, layers, `property()` / `setValue` /
//! `setValueAtTime` / keyframes, `layers.addSolid` / `addText` / `addNull`,
//! `app.beginUndoGroup`) on the QuickJS engine the expression engine already
//! links (`bae-anim`), so the binary keeps one JS engine.
//!
//! - **Every change is a command.** The object model calls registered
//!   [`DynCommand`]s by id (`layer.create`, `attr.set_at`, `attr.set_animated`,
//!   `key.delete`, `effect.apply` …): the same commands menus, shortcuts and MCP
//!   tools run (ARCHITECTURE §2 rule 1). Scripts can also call any command with
//!   `bae.commands.invoke(id, params)`.
//! - **One run = one undo step.** A run is one `Stage` transaction, or, for a
//!   JSX file that waits for a modal dialog, `confirm` / `prompt` or the
//!   application (save, render, a file picker), one transaction per part in one
//!   [`bae_model::UndoGroup`]: one step all the same. Each event of a palette
//!   or panel is a step of its own, unless an `app.beginUndoGroup` is still
//!   open. The first `app.beginUndoGroup(name)` names the step (several groups
//!   in one run stay one step). Reads see the run's own changes.
//! - **Errors keep earlier changes** (like AE): the run stops, the error and its
//!   line are reported in [`ScriptReport::error`], and Edit ▸ Undo reverts the
//!   whole run.
//! - **Limits:** 2 GiB of memory, what a script hands to a command and its
//!   result included (128 MiB on QuickJS, a plug-in's scripts what its manifest
//!   says), and 30 s per run unless the user started it; scripts never render.
//!
//! The command [`RunScript`] (`script.run`) runs a script from menus (File ▸
//! Scripts), `bae --headless` and MCP agents; [`ScriptModule`] publishes it.
//! User documentation (Chinese): `docs/plugins/scripting.md`.

mod convert;
mod engine;
mod essential;
mod fonts;
mod host;
mod interactive;
pub mod jsxbin;
mod lists;
mod native;
pub mod panel;
mod panel_program;
mod script_file;
mod sessions;
mod text_ranges;
pub use interactive::{ScriptWindow, ScriptWindows, TOO_MANY_TASKS, go_on};
#[doc(hidden)]
pub use native::COLLECT_ALWAYS;
pub use panel_program::PanelProgram;
pub use script_file::{read_file, read_files_with};
pub use sessions::{ScriptSessions, target_engine};

pub use engine::{CompiledModule, prepare_module, prewarm};

use std::sync::{Arc, Mutex};

use bae_app::{AppBuilder, AppModule, InstalledEffect, InstalledEffects, Registry};
use bae_model::{
    AuthorId, CommandError, CommandRegistry, DynCommand, EffectDef, PrimPath, Stage, StageEvent,
    Time, Transaction,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Id of [`RunScript`].
pub const RUN_SCRIPT: &str = "script.run";

/// The error of a menu command (`app.executeCommand`) in a script an AI runs. Such a command is
/// the user's: it works on what they have selected and may open a dialog before them, and what it
/// changes would not be the AI's step. Not done later instead: the script would go on without it.
pub const NO_MENU_COMMANDS: &str = "app.executeCommand runs only Copy, Cut, Paste, Duplicate and the layer styles in a script an AI runs: use bae.commands.invoke(id, params) for the rest";

/// What a script run produced.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScriptReport {
    /// Script name (file name), for messages.
    pub name: String,
    /// `console.log` / `$.writeln` output, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<String>,
    /// `alert()` messages, in order (the app shows them after the run).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alerts: Vec<String>,
    /// The error that stopped the script, with its line (`TypeError at line 3:
    /// …`). Changes made before it are kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Where that was, or up to two invalid property accesses in a session. (`error` is
    /// what After Effects says; "undefined is not an object" alone helps nobody find it.)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_at: Option<String>,
    /// Lines that say something else to After Effects, and so here, than to a
    /// standard JavaScript engine: for whoever wrote the script for this run
    /// (not told when the user runs one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// The script's completion value (its last expression) as JSON; layers and
    /// items as `{"layer"|"item": path, "name": …}`.
    #[serde(default)]
    pub result: serde_json::Value,
    /// The name passed to the first `app.beginUndoGroup`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo_group: Option<String>,
    /// The script is not at its end: it waits for this ([`RunScriptParams::waits`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub waits: Option<Waits>,
}

/// The menu command a script chose (`app.executeCommand`), as AE does it: at once, with the
/// selection, the time and the comp the script has just set. Whoever runs the script does it and
/// has it go on ([`Waits::goes_on`]): the script sees what the command did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waits {
    /// Its number (`app.findMenuCommandId`).
    pub menu: u64,
    /// The interactive run that waits; else it is a session's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
    /// The undo step it is part of.
    pub step: bae_model::UndoGroup,
}

impl Waits {
    /// Turns the `script.run` parameters that ran the script into those with which it goes on.
    pub fn goes_on(&self, params: &mut serde_json::Value) {
        match self.window {
            Some(id) => {
                let done = serde_json::json!({ "value": null });
                *params = serde_json::json!({ "window": id, "event": done, "waits": true });
            }
            None => {
                params["source"] = "".into();
                params["goes_on"] = true.into();
            }
        }
    }
}

/// Looks up a command by id.
pub type CommandLookup<'a> = dyn Fn(&str) -> Option<Arc<dyn DynCommand>> + 'a;
/// Looks up an effect definition by match name (or display name).
pub type EffectLookup<'a> = dyn Fn(&str) -> Option<Arc<EffectDef>> + 'a;

/// What a script can reach besides the stage.
pub struct ScriptEnv<'a> {
    /// The commands scripts run.
    pub commands: &'a CommandLookup<'a>,
    /// Effect definitions (`layer.effect(...)`, `Effects.addProperty`).
    pub effects: &'a EffectLookup<'a>,
    /// `app.project.activeItem`.
    pub active_comp: Option<PrimPath>,
    /// `comp.selectedLayers`.
    pub selected_layers: Vec<PrimPath>,
    /// The current time (comp time): `comp.time`, `Property.value`.
    pub time: Time,
    /// How long the run may take (default [`TIME_LIMIT`]).
    pub time_limit: Option<std::time::Duration>,
    /// Timeline view for reading and moving composition playheads.
    pub view: Option<&'a dyn ScriptView>,
}

/// Default time limit of a run.
pub const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Runs `source` inside the open transaction `tx` (its changes join that undo
/// step). `name` is used in messages.
pub fn run_in(
    tx: &mut Transaction<'_>,
    env: &ScriptEnv<'_>,
    name: &str,
    source: &str,
) -> ScriptReport {
    run_program(
        tx,
        env,
        name,
        engine::Program::File(source),
        ProjectAccess::Write,
    )
}

/// Project access granted to one script invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectAccess {
    None,
    Read,
    Write,
}

/// The active composition, layer selection and playhead at invocation time.
#[derive(Default)]
pub struct ScriptSelection {
    pub comp: Option<PrimPath>,
    pub layers: Vec<PrimPath>,
    /// Layer contents selected in the Timeline (shape items, masks, effects,
    /// text animators and selectors).
    pub groups: Vec<PrimPath>,
    /// Properties selected in the Timeline (`path`, `attr`).
    pub props: Vec<(PrimPath, String)>,
    pub keys: Vec<bae_motion::keys::KeyRef>,
    /// Items selected in the Project panel.
    pub items: Vec<PrimPath>,
    pub time: Time,
}

/// Supplies view state without coupling the plugin host to a workspace.
pub trait ScriptView: std::fmt::Debug + Send + Sync {
    fn selection(&self) -> ScriptSelection;
    fn time(&self, comp: &PrimPath) -> Time;
    fn set_time(&self, comp: &bae_motion::query::CompInfo, time: Time);
    /// `comp.openInViewer()`: makes `comp` the active comp, in the viewer
    /// and the Timeline.
    fn open_comp(&self, comp: &PrimPath);
    /// A script changed the selection (`layer.selected`, `prop.selected`,
    /// `setSelectedAtKey`): the Timeline shows it, as in AE, and the next
    /// run (a CEP panel's next evalScript) reads it.
    fn set_selection(&self, selection: ScriptSelection);
    /// The app's clipboard of layers and layer contents (Edit ▸ Copy):
    /// `app.executeCommand` copies and pastes through it, as the menu does.
    fn clipboard(&self) -> ScriptClipboard;
    fn set_clipboard(&self, clipboard: ScriptClipboard);
    /// What the Info panel says, until the selection changes (`writeLn()`; empty: nothing).
    fn set_info(&self, _lines: &str) {}
}

/// What Edit ▸ Copy put on the app's clipboard, as scripts paste it.
#[derive(Clone, Debug, Default)]
pub enum ScriptClipboard {
    #[default]
    Empty,
    Content(Vec<bae_motion::CopiedContent>),
    Layers(Vec<bae_motion::CopiedLayer>),
}

/// Desktop services available to user-run JSX files, including the live queue
/// and the directory the user selected for script file I/O.
pub trait ScriptApplication: Send + Sync {
    /// The current UI language, including changes between script runs.
    fn locale(&self) -> &'static str;

    /// The preference Switches Affect Nested Comps (AE's default: on).
    fn switches_affect_nested_comps(&self) -> bool {
        true
    }

    /// No window, but somebody who puts another project in the open one's place
    /// and saves it for a script that waits for that ([`ScriptWindows::windows`]:
    /// an `application` tree), as the window would.
    fn serves_projects(&self) -> bool {
        false
    }

    /// `scope`: the run, to let go of what the script opens when it ends.
    fn call(
        &self,
        scope: &RunScope,
        stage: &Stage,
        operation: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, String>;

    /// The script gave parameter `attr` of plug-in effect `effect` a value at
    /// `time` (of its comp): what the plug-in changes besides, a preset menu say,
    /// as edits of `attr.set_many`. AE asks before the script goes on, whether the
    /// value is a new one or not.
    fn parameter_set(
        &self,
        _stage: &Stage,
        _effect: &PrimPath,
        _attr: &str,
        _time: Time,
    ) -> Result<Vec<serde_json::Value>, String> {
        Ok(Vec::new())
    }

    /// Draws the layers whose pixels `sampleImage` asked for while a script
    /// evaluated expressions of `comp` at `time` (`valueAtTime(t, false)`)
    /// and stores them in `samples`: the app's renderer serves them as it
    /// does for the viewer and the render queue. `stage` is the running
    /// transaction's.
    fn render_samples(
        &self,
        stage: &Stage,
        run: RunChanges<'_>,
        comp: &PrimPath,
        time: Time,
        samples: &Arc<bae_anim::ImageSamples>,
    ) -> Result<(), String>;
}

/// As long as a script's engine: a run, with its windows; a panel until it is
/// closed; a session. Dropped when that ends, however it does.
pub struct RunScope {
    id: u64,
    ended: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl RunScope {
    /// Its own among all runs of this process.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Calls `f` when the engine ends.
    pub fn on_end(&self, f: impl FnOnce() + Send + 'static) {
        self.ended.lock().unwrap().push(Box::new(f));
    }
}

impl Default for RunScope {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        RunScope {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            ended: Mutex::default(),
        }
    }
}

impl std::fmt::Debug for RunScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RunScope")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Drop for RunScope {
    fn drop(&mut self) {
        let ended = self.ended.get_mut().unwrap_or_else(|e| e.into_inner());
        for f in ended.drain(..) {
            f();
        }
    }
}

/// What a script run has changed so far ([`ScriptApplication::render_samples`]).
pub struct RunChanges<'a> {
    /// Identifies the run: another one may have edited the project, or this
    /// one edited its layer stack, which has no changes.
    pub run: u64,
    /// The run's changes, oldest first, with those prims referencing them see.
    pub changes: &'a [bae_model::Change],
}

/// An exported function of an installed ES module.
pub struct ModuleEntry<'a> {
    pub module: &'a CompiledModule,
    pub export: &'a str,
    pub args: &'a serde_json::Value,
    pub heap_bytes: usize,
}

/// Executes an exported function in the caller's transaction.
pub fn run_entry(
    tx: &mut Transaction<'_>,
    env: &ScriptEnv<'_>,
    name: &str,
    entry: ModuleEntry<'_>,
    access: ProjectAccess,
) -> ScriptReport {
    run_program(tx, env, name, engine::Program::Module(entry), access)
}

fn run_program(
    tx: &mut Transaction<'_>,
    env: &ScriptEnv<'_>,
    name: &str,
    program: engine::Program<'_>,
    access: ProjectAccess,
) -> ScriptReport {
    let mut state = new_state(tx, env, name, access);
    match engine::execute(&mut state, program) {
        Ok(result) => state.report.result = result,
        Err(error) => state.report.error = Some(error),
    }
    state.report
}

fn new_state<'a, 'e, 't>(
    tx: &'a mut Transaction<'t>,
    env: &'a ScriptEnv<'e>,
    name: &str,
    access: ProjectAccess,
) -> host::RunState<'a, 'e, 't> {
    host::RunState {
        tx,
        env,
        access,
        sessions: None,
        engine_name: None,
        window: None,
        by_user: false,
        by_agent: false,
        application: None,
        scope: Arc::default(),
        selected: env.selected_layers.clone(),
        selected_props: Vec::new(),
        selected_groups: Vec::new(),
        selected_keys: Vec::new(),
        selected_items: Vec::new(),
        selection_changed: false,
        installed: None,
        opened: None,
        active_now: None,
        generation: 0,
        lists: Default::default(),
        playheads: Default::default(),
        evaluator: bae_anim::Evaluator::new(),
        seen: Default::default(),
        evaluated: 0,
        output_bytes: 0,
        report: ScriptReport {
            name: name.to_owned(),
            ..ScriptReport::default()
        },
        undo: host::UndoRun::default(),
        step: None,
        file: None,
        waits: false,
    }
}

/// Runs `source` as one undo step by `author`, labelled with the first
/// `app.beginUndoGroup` name (else "Run Script: <name>").
pub fn run(
    stage: &mut Stage,
    author: &AuthorId,
    env: &ScriptEnv<'_>,
    name: &str,
    source: &str,
) -> Result<(ScriptReport, StageEvent), CommandError> {
    // The label is fixed when the step starts, so a literal group name is read
    // from the source.
    let label = undo_group_hint(source).unwrap_or_else(|| format!("Run Script: {name}"));
    stage.transact(author, &label, |tx| {
        Ok::<_, CommandError>(run_in(tx, env, name, source))
    })
}

/// Whether a script may open or save a project, itself or in a file it runs. The
/// others run where they are, in the engine that keeps what scripts define.
/// `folder`: where the files' names start.
fn minds_the_project(source: &str, folder: Option<&std::path::Path>) -> bool {
    const SIGNS: [&str; 6] = [
        "app.open(",
        "openFast(",
        "newProject(",
        ".save(",
        "CloseOptions",
        "@JSXBIN@",
    ];
    // How far files that run files are read, and how much of them.
    const FILES: usize = 64;
    let mut sources = vec![source.to_owned()];
    let (mut read, mut seen) = (std::collections::HashSet::new(), 0);
    while let Some(source) = sources.pop() {
        let dense: String = source.split_whitespace().collect();
        if SIGNS.iter().any(|sign| dense.contains(sign)) {
            return true;
        }
        let runs = ["evalFile", "#include", "@include"];
        if !runs.iter().any(|r| dense.contains(r)) {
            continue;
        }
        // The files it names. One whose name is put together may do anything.
        let before = seen;
        for name in source.split(['"', '\'']) {
            let path = folder.unwrap_or(std::path::Path::new("")).join(name);
            if name.is_empty() || !path.is_file() {
                continue;
            }
            seen += 1;
            if read.insert(path.clone()) {
                match std::fs::read(&path) {
                    Ok(bytes) if read.len() <= FILES => {
                        sources.push(String::from_utf8_lossy(&bytes).into_owned());
                    }
                    _ => return true,
                }
            }
        }
        if seen == before {
            return true;
        }
    }
    false
}

/// The literal name of the first `app.beginUndoGroup("…")` call, so the undo
/// step can carry it from the start.
fn undo_group_hint(source: &str) -> Option<String> {
    let at = source.find("beginUndoGroup(")? + "beginUndoGroup(".len();
    let rest = source[at..].trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let body = &rest[1..];
    let end = body.find(quote)?;
    Some(body[..end].to_owned()).filter(|s| !s.is_empty())
}

/// Every built-in command a script can use outside the app: the model commands
/// and the motion commands, with the effect commands over `defs`.
pub fn standard_commands(defs: Arc<Registry<EffectDef>>) -> CommandRegistry {
    let mut r = CommandRegistry::with_builtins();
    bae_motion::register_commands(&mut r);
    for cmd in bae_motion::effect::effect_commands(defs) {
        let _ = r.register_dyn(cmd);
    }
    r
}

/// Looks up an effect definition by match name, else by display name (AE's
/// `addProperty` and `layer.effect()` accept both), in English or as a Chinese
/// AE has it.
pub fn find_effect(defs: &Registry<EffectDef>, name: &str) -> Option<Arc<EffectDef>> {
    bae_motion::effect::find_def(defs, name).or_else(|| {
        let snapshot = defs.snapshot();
        let all = || snapshot.iter().map(|e| e.item());
        let found = all().find(|d| d.name.eq_ignore_ascii_case(name));
        let chinese = || {
            // (One that is the same in Chinese was found.)
            let mut all = all().filter(|_| !name.is_ascii());
            all.find(|d| bae_anim::default_effect_names(&d.match_name).contains(&name.to_owned()))
        };
        found.or_else(chinese).cloned()
    })
}

/// How long a script waits until it is known which plug-ins there are. After Effects has read all of
/// them before it runs any; BAE looks through their folders when it starts, which is soon done.
pub(crate) const FOUND_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);

/// Whether a script means `effect` with `name`: AE takes both of its names.
pub(crate) fn is_called(effect: &InstalledEffect, name: &str) -> bool {
    effect.match_name == bae_model::effect::registered_name(name)
        || effect.name.to_lowercase() == name.to_lowercase()
}

/// The effects of `defs` alone, for who has no list.
fn registered(defs: Arc<Registry<EffectDef>>) -> InstalledEffects {
    InstalledEffects::new(move |waiting| {
        let there = defs.snapshot();
        let said = |def: &EffectDef| InstalledEffect {
            match_name: def.match_name.clone(),
            name: def.name.clone(),
            category: def.category.clone(),
        };
        let there = there.iter().map(|e| said(e.item()));
        there.chain(waiting).collect()
    })
}

/// The last report of a `script.run` from the UI, for the app to show (alerts,
/// errors). Shared by [`RunScript`] and the UI as an app resource.
#[derive(Clone, Debug, Default)]
pub struct ScriptConsole(Arc<Mutex<Option<ScriptReport>>>);

impl ScriptConsole {
    /// Takes the last report.
    pub fn take(&self) -> Option<ScriptReport> {
        self.0.lock().unwrap().take()
    }

    fn put(&self, report: ScriptReport) {
        *self.0.lock().unwrap() = Some(report);
    }
}

/// Parameters of `script.run`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunScriptParams {
    /// JavaScript source using the After Effects scripting object model (app.project,
    /// items, layers, property(), setValue, setValueAtTime, layers.addSolid/addText/addNull …).
    #[serde(default)]
    pub source: String,
    /// Run with ScriptUI windows and synchronous user dialogs.
    #[serde(default)]
    pub interactive: bool,
    /// Dockable ScriptUI panel that owns the run.
    pub panel: Option<String>,
    /// Resume a waiting ScriptUI window with a control event.
    pub window: Option<u64>,
    pub event: Option<serde_json::Value>,
    /// Run in this persistent session (CEP panels' `evalScript`): what the
    /// script defines stays for the session's next run. AE's scripts share
    /// "main"; see [`target_engine`].
    #[serde(default)]
    pub session: Option<String>,
    /// Script name for messages, e.g. the file name.
    #[serde(default)]
    pub name: Option<String>,
    /// The script file: `$.fileName`, and where `#include` and relative
    /// `$.evalFile` paths start.
    #[serde(default)]
    pub file: Option<String>,
    /// The comp `app.project.activeItem` returns.
    #[serde(default)]
    pub active_comp: Option<PrimPath>,
    /// Selected layers. When omitted, uses the current view selection.
    #[serde(default)]
    pub selected_layers: Option<Vec<PrimPath>>,
    /// Composition time in seconds. Defaults to its playhead, or zero without a view.
    #[serde(default)]
    pub time: Option<f64>,
    /// How long the run may take, in seconds (default [`TIME_LIMIT`]).
    #[serde(default)]
    pub time_limit: Option<f64>,
    /// The user started it, in the application's window: it takes as long as it
    /// takes, unless `time_limit` says more. The window tells which script runs
    /// and lets the user stop it.
    #[serde(default)]
    #[schemars(skip)]
    pub by_user: bool,
    /// An AI runs it, through its interface, which says so (`bae-agent`'s session; no script
    /// can say otherwise): the panel in front and the keyboard are left to the user, who may
    /// be busy there. Scripts from menus, script panels and extensions' panels are the user's.
    #[serde(default)]
    #[schemars(skip)]
    pub by_agent: bool,
    /// Whoever runs this does what the script waits for before anything else
    /// ([`ScriptReport::waits`]). Else a menu command a session chooses is done after the run,
    /// and an interactive run waits for it in [`ScriptWindows::windows`].
    #[serde(default)]
    #[schemars(skip)]
    pub waits: bool,
    /// What the session waited for is done: its script goes on (`source` is not read).
    #[serde(default)]
    #[schemars(skip)]
    pub goes_on: bool,
}

/// What to tell somebody who writes the standard's JavaScript about `source`:
/// a script goes on without an error where AE reads it otherwise.
fn read_otherwise(source: &str) -> Vec<String> {
    use bae_extendscript::Mixed;
    let all = bae_extendscript::read_otherwise(source);
    [
        (
            Mixed::Conditions,
            "nested conditions without parentheses are read from left to right, as in After \
             Effects: `a ? b : c ? d : e` is `(a ? b : c) ? d : e`, not `a ? b : (c ? d : e)`",
        ),
        (
            Mixed::Logic,
            "`&&` and `||` without parentheses are read from left to right, as in After Effects: \
             `a || b && c` is `(a || b) && c`, not `a || (b && c)`",
        ),
        (
            Mixed::Bits,
            "`|`, `^` and `&` without parentheses are read from left to right, as in After \
             Effects: `a | b & c` is `(a | b) & c`, not `a | (b & c)`",
        ),
    ]
    .into_iter()
    .filter_map(|(mixed, says)| {
        let lines: Vec<String> = (all.iter())
            .filter(|(m, _)| *m == mixed)
            .map(|(_, line)| line.to_string())
            .collect();
        let (first, rest) = lines.split_first()?;
        let word = if rest.is_empty() { "Line" } else { "Lines" };
        // (More than anybody goes through one by one.)
        let more = rest.len().saturating_sub(30);
        let rest: String = (rest.iter().take(30)).map(|l| format!(", {l}")).collect();
        let more = match more {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        Some(format!(
            "{word} {first}{rest}{more}: {says}. Write the parentheses you mean."
        ))
    })
    .collect()
}

/// `script.run`: runs a script as one undo step. The report (log, alerts, the
/// error and its line, the completion value) is the command's output; a script
/// error does not fail the command, so changes made before it are kept.
pub struct RunScript {
    application: Option<Arc<dyn ScriptApplication>>,
    windows: Option<ScriptWindows>,
    sessions: ScriptSessions,
    commands: ScriptRegistry,
    defs: Arc<Registry<EffectDef>>,
    /// All effects there are; `None`: those of `defs`.
    installed: Option<InstalledEffects>,
    console: ScriptConsole,
    view: Option<Arc<dyn ScriptView>>,
}

enum ScriptRegistry {
    Application(std::sync::Weak<Registry<dyn DynCommand>>),
    Standalone(CommandRegistry),
}

impl RunScript {
    /// `script.run` with the standard commands only ([`standard_commands`]).
    pub fn standalone(defs: Arc<Registry<EffectDef>>) -> Self {
        RunScript {
            application: None,
            windows: None,
            sessions: ScriptSessions::default(),
            commands: ScriptRegistry::Standalone(standard_commands(defs.clone())),
            defs,
            installed: None,
            console: ScriptConsole::default(),
            view: None,
        }
    }

    /// Reports go to `console` (the UI's).
    pub fn with_console(mut self, console: ScriptConsole) -> Self {
        self.console = console;
        self
    }

    /// Scripts have this desktop's files, network and settings.
    pub fn with_application(mut self, application: Arc<dyn ScriptApplication>) -> Self {
        self.application = Some(application);
        self
    }

    /// The effect a script calls `name`. One of a plug-in that waits to be read is read first: the
    /// script has it from the list.
    fn effect(&self, name: &str) -> Option<Arc<EffectDef>> {
        find_effect(&self.defs, name).or_else(|| {
            let installed = self.installed.as_ref()?;
            let all = installed.all(FOUND_WITHIN);
            let is = all.iter().find(|e| is_called(e, name))?;
            installed.read(&is.match_name);
            find_effect(&self.defs, &is.match_name)
        })
    }

    fn command(&self, id: &str) -> Option<Arc<dyn DynCommand>> {
        match &self.commands {
            ScriptRegistry::Application(app) => app.upgrade()?.get(id),
            ScriptRegistry::Standalone(registry) => registry.get(id).cloned(),
        }
    }
}

impl bae_model::Command for RunScript {
    type Params = RunScriptParams;
    type Output = ScriptReport;
    const ID: &'static str = RUN_SCRIPT;
    const TITLE: &'static str = "Run Script";
    const DESCRIPTION: &'static str = "Run a JavaScript using the After Effects scripting object model (app.project.activeItem, comp.layers, layer.property(\"Position\").setValue / setValueAtTime, layers.addSolid / addText / addNull, bae.commands.invoke(id, params) …) as one undo step. Every change goes through BAE commands. Blend modes are numeric. Compare layer.blendingMode === BlendingMode.ADD and assign the enum value. Returns the log, alert texts, the error with its line (changes made before an error are kept), warnings and the script's last expression value. Conditions are read as After Effects reads them, from left to right: put parentheses around nested ones, `a ? b : (c ? d : e)`, and where && and || meet, `a || (b && c)`; `warnings` names the lines without them.";

    fn run(
        &self,
        tx: &mut Transaction<'_>,
        p: RunScriptParams,
    ) -> Result<ScriptReport, CommandError> {
        let commands = |id: &str| self.command(id);
        let effects = |name: &str| self.effect(name);
        // (A session's are a panel's own.)
        let written_for_this = !p.by_user && p.session.is_none() && p.window.is_none();
        let warnings = match written_for_this && native::enabled() {
            true => read_otherwise(&p.source),
            false => Vec::new(),
        };
        let selection = self
            .view
            .as_ref()
            .map(|v| v.selection())
            .unwrap_or_default();
        let comp = p.active_comp.or(selection.comp.clone());
        let same_comp = comp == selection.comp;
        let time = if let Some(t) = p.time {
            Time::from_seconds(t)
        } else if comp == selection.comp {
            selection.time
        } else {
            comp.as_ref()
                .zip(self.view.as_ref())
                .map_or(Time::ZERO, |(comp, view)| view.time(comp))
        };
        let env = ScriptEnv {
            commands: &commands,
            effects: &effects,
            selected_layers: p.selected_layers.unwrap_or_else(|| {
                if comp == selection.comp {
                    selection.layers
                } else {
                    Vec::new()
                }
            }),
            active_comp: comp,
            time,
            view: self.view.as_deref(),
            time_limit: p.time_limit.map(std::time::Duration::from_secs_f64),
        };
        let name = p.name.unwrap_or_else(|| "script".to_owned());
        let mut state = new_state(tx, &env, &name, ProjectAccess::Write);
        if same_comp {
            state.selected_props = selection.props;
            state.selected_groups = selection.groups;
            state.selected_keys = selection.keys;
        }
        state.selected_items = selection.items;
        state.application = self.application.as_deref();
        state.sessions = Some(&self.sessions);
        state.engine_name = p.session.as_deref();
        let installed = self.installed.clone();
        state.installed = Some(installed.unwrap_or_else(|| registered(self.defs.clone())));
        state.file = p.file;
        state.by_user = p.by_user;
        state.by_agent = p.by_agent;
        state.waits = p.waits;
        let result = if let Some(session) = &p.session {
            match p.goes_on {
                true => self.sessions.go_on(&mut state, session),
                false => self.sessions.run(&mut state, session, p.source),
            }
        } else if let Some(windows) = self
            .windows
            .as_ref()
            .filter(|_| p.interactive || p.window.is_some())
        {
            if let Some(id) = p.window {
                windows.resume(&mut state, id, p.event.unwrap_or_default())
            } else {
                windows.start(&mut state, p.source, p.panel, true)
            }
        } else if let Some(windows) = (self.windows.as_ref()).filter(|_| {
            let served = |a: &Arc<dyn ScriptApplication>| a.serves_projects();
            let file = state.file.as_deref().map(std::path::Path::new);
            let folder = file.and_then(|f| f.parent());
            self.application.as_ref().is_some_and(served) && minds_the_project(&p.source, folder)
        }) {
            windows.start(&mut state, p.source, None, false)
        } else {
            engine::execute(&mut state, engine::Program::File(&p.source))
        };
        match result {
            Ok(v) => state.report.result = v,
            Err(e) => {
                state.report.error = Some(e);
                if state.report.error_at.is_none() && p.session.is_none() {
                    state.report.error_at = native::last_place();
                }
            }
        }
        host::note_moves(&mut state);
        if state.selection_changed
            && let Some(view) = &self.view
        {
            let comp = state.active_comp().cloned();
            // (The view follows a comp that moved after this run.)
            let known = (state.opened.is_none()).then(|| env.active_comp.clone());
            view.set_selection(ScriptSelection {
                layers: state.selection(comp.as_ref()),
                comp: known.unwrap_or(comp),
                props: state.selected_props,
                groups: state.selected_groups,
                keys: state.selected_keys,
                items: state.selected_items,
                time: env.time,
            });
        }
        state.report.warnings = warnings;
        let report = state.report;
        // (One that waits is told at its end, all of it.)
        if report.waits.is_none() {
            self.console.put(report.clone());
        }
        Ok(report)
    }
}

/// App module: publishes `script.run` in `Registry<dyn DynCommand>` (so menus,
/// `bae --headless` and MCP agents can run scripts) and the [`ScriptConsole`]
/// resource the UI reads reports from.
#[derive(Debug, Default)]
pub struct ScriptModule;

impl AppModule for ScriptModule {
    fn name(&self) -> &str {
        "bae-script"
    }

    fn build(&self, app: &mut AppBuilder) {
        if app.resource::<ScriptConsole>().is_none() {
            app.insert_resource(ScriptConsole::default());
        }
        if app.resource::<ScriptSessions>().is_none() {
            app.insert_resource(ScriptSessions::default());
        }
    }

    fn finish(&self, app: &mut AppBuilder) {
        let console = app
            .resource::<ScriptConsole>()
            .expect("script console")
            .clone();
        let owner = app.current_owner();
        let defs = app.registry::<EffectDef>();
        let commands = app.registry::<dyn DynCommand>();
        // Through a command registry: it builds the type-erased command and
        // its parameter schema (the MCP tool definition).
        let mut r = CommandRegistry::with_builtins();
        let run = RunScript {
            application: app.resource::<Arc<dyn ScriptApplication>>().cloned(),
            windows: app.resource::<ScriptWindows>().cloned(),
            sessions: app
                .resource::<ScriptSessions>()
                .expect("script sessions")
                .clone(),
            commands: ScriptRegistry::Application(Arc::downgrade(&commands)),
            defs,
            installed: app.resource::<InstalledEffects>().cloned(),
            console,
            view: app.resource::<Arc<dyn ScriptView>>().cloned(),
        };
        r.register(run).expect("unique script.run");
        commands.batch(|tx| {
            for info in r.infos() {
                if !tx.contains(&info.id) {
                    let cmd = r.get(&info.id).expect("registered command").clone();
                    tx.register_arc(owner.clone(), info.id.as_str(), cmd)
                        .expect("unique model command");
                }
            }
        });
    }
}

#[cfg(test)]
mod callbacks;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_group_names_are_found() {
        assert_eq!(
            undo_group_hint("app.beginUndoGroup(\"Bounce\");"),
            Some("Bounce".into())
        );
        assert_eq!(
            undo_group_hint("app.beginUndoGroup( 'x' )"),
            Some("x".into())
        );
        assert_eq!(undo_group_hint("app.beginUndoGroup(name)"), None);
        assert_eq!(undo_group_hint("var a = 1;"), None);
    }

    /// Those that open or save a project, themselves or in a file they run.
    #[test]
    fn scripts_that_mind_the_project() {
        let dir = std::env::temp_dir().join(format!("bae-minds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("lib.jsx"), "function f() {}").unwrap();
        std::fs::write(
            dir.join("save.jsx"),
            "#include 'lib.jsx'\napp.project . save();",
        )
        .unwrap();
        let minds = |source: &str| minds_the_project(source, Some(&dir));
        for source in [
            "app.open(new File('a.aep'))",
            "app.project.save()",
            "app.project.close(CloseOptions.DO_NOT_SAVE_CHANGES)",
            "$.evalFile('save.jsx')",
            "#include \"save.jsx\"",
            "var name = 'x' + '.jsx'; $.evalFile(name)",
        ] {
            assert!(minds(source), "{source}");
        }
        for source in [
            "var f = new File('a.txt'); f.open('r'); f.read(); f.close();",
            "$.evalFile('lib.jsx'); f();",
        ] {
            assert!(!minds(source), "{source}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Somebody who opens and saves projects, but no window.
    struct Serves;

    impl ScriptApplication for Serves {
        fn locale(&self) -> &'static str {
            "en_US"
        }
        fn serves_projects(&self) -> bool {
            true
        }
        fn render_samples(
            &self,
            _: &Stage,
            _: RunChanges<'_>,
            _: &PrimPath,
            _: Time,
            _: &Arc<bae_anim::ImageSamples>,
        ) -> Result<(), String> {
            Err("no pictures here".into())
        }
        fn call(
            &self,
            _: &RunScope,
            _: &Stage,
            op: &str,
            _: &serde_json::Value,
        ) -> Result<serde_json::Value, String> {
            Err(format!("no {op} here"))
        }
    }

    /// The app in Chinese.
    struct Chinese;

    impl ScriptApplication for Chinese {
        fn locale(&self) -> &'static str {
            "zh_CN"
        }
        fn render_samples(
            &self,
            _: &Stage,
            _: RunChanges<'_>,
            _: &PrimPath,
            _: Time,
            _: &Arc<bae_anim::ImageSamples>,
        ) -> Result<(), String> {
            Err("no pictures here".into())
        }
        fn call(
            &self,
            _: &RunScope,
            _: &Stage,
            op: &str,
            _: &serde_json::Value,
        ) -> Result<serde_json::Value, String> {
            Err(format!("no {op} here"))
        }
    }

    /// The names of a Slider Control, as the app's effects have them.
    struct Names;

    impl bae_anim::EffectParams for Names {
        fn default_names(&self, match_name: &str) -> Vec<String> {
            let slider = match_name == "ADBE Slider Control";
            let names = slider.then(|| ["Slider Control", "滑块控制"].map(String::from));
            names.into_iter().flatten().collect()
        }
        fn chinese_names(&self, match_name: &str) -> Vec<(u32, String)> {
            let slider = match_name == "ADBE Slider Control";
            slider.then(|| (1, "滑块".into())).into_iter().collect()
        }
        fn id(&self, _: &str, _: &str) -> Option<u32> {
            None
        }
        fn name(&self, _: &str, _: u32) -> Option<String> {
            None
        }
        fn count(&self, _: &str) -> Option<usize> {
            None
        }
        fn id_at(&self, _: &str, _: usize) -> Option<u32> {
            None
        }
        fn position(&self, _: &str, _: u32) -> Option<usize> {
            None
        }
    }

    /// What `source` says in the app in Chinese, or without an app (in English).
    fn said(chinese: bool, source: &str) -> serde_json::Value {
        bae_anim::set_effect_params(Arc::new(Names));
        let defs = Arc::new(Registry::<EffectDef>::new());
        let slider = bae_model::EffectParamDef {
            id: 1,
            name: "Slider".into(),
            match_name: Some("ADBE Slider Control-0001".into()),
            kind: bae_model::ParamKind::Angle,
            default: Some(bae_model::Value::Float(0.0)),
            flags: Default::default(),
        };
        let slider = EffectDef {
            match_name: "ADBE Slider Control".into(),
            name: "Slider Control".into(),
            category: String::new(),
            plugin: None,
            params: vec![slider],
            thread_safe: true,
            gpu: false,
        };
        let owner = bae_app::Owner::plugin("test");
        defs.register(owner, "slider", slider).unwrap();
        let mut reg = standard_commands(defs.clone());
        let application = chinese.then(|| Arc::new(Chinese) as Arc<dyn ScriptApplication>);
        reg.register(RunScript {
            application,
            ..RunScript::standalone(defs)
        })
        .unwrap();
        let author = AuthorId::new("user:test").unwrap();
        let params = serde_json::json!({ "source": source });
        let out = reg.execute(&mut Stage::new(), &author, RUN_SCRIPT, params);
        let report: ScriptReport = serde_json::from_value(out.unwrap().output).unwrap();
        assert_eq!(report.error, None, "{:?}", report.log);
        report.result
    }

    /// Scripts written for a Chinese After Effects ask for its names: they are found, in an app in
    /// English too, and the English ones in a Chinese app. What a script reads is in the language
    /// of the app. (AE 26.2.1 in Chinese: only an effect is added by its Chinese name.)
    #[test]
    fn properties_have_their_chinese_names_too() {
        let source = r#"
            var c = app.project.items.addComp("C", 100, 100, 1, 1, 24);
            var l = c.layers.addSolid([0, 0, 0], "S", 9, 9, 1, 1), all = l.property("效果"), r = [];
            function says(p) { r.push(p ? p.matchName + " " + p.name : String(p)); }
            r.push(all.canAddProperty("滑块控制"), all.canAddProperty("滑块"));
            says(all.addProperty("滑块控制")); says(all.addProperty("Slider Control"));
            says(l.effect("滑块控制")("滑块")); says(l.effect("Slider Control 2")("Slider"));
            says(l.effect("滑块控制 2").property(1)); says(l.effect("滑块控制 3"));
            all.property(2).name = "速度"; says(l.effect("速度")("滑块"));
            says(l.property("变换")("位置")); says(l("变换")("Position")); says(l.transform.property("位置"));
            says(l["变换"]["不透明度"]); says(l.transform.opacity);
            says(l.property("Position")); says(l.property("位置"));
            says(l.property("变换").property("旋转")); l.threeDLayer = true;
            says(l.property("变换").property("Z 轴旋转")); says(l.property("变换").property("X 轴旋转"));
            var m = l.property("蒙版"); says(m); r.push(m.canAddProperty("蒙版"));
            says(m.addProperty("Mask").property("蒙版羽化"));
            var t = c.layers.addText("x"); says(t.property("文本").property("源文本"));
            says(t.property("Source Text"));
            var a = t.property("文本").property("动画制作工具").addProperty("ADBE Text Animator");
            says(a.property("选择器").addProperty("ADBE Text Selector").property("高级"));
            var s = c.layers.addShape().property("内容"); r.push(s.canAddProperty("填充"));
            says(s.addProperty("ADBE Vector Graphic - Fill").property("颜色"));
            r"#;
        let said = |chinese| -> Vec<String> {
            let all = said(chinese, source);
            let all = all.as_array().unwrap().iter();
            all.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                .collect()
        };
        let expected = |chinese: bool| -> Vec<String> {
            let name = |match_name: &str, names: [&str; 2]| {
                format!("{match_name} {}", names[usize::from(chinese)])
            };
            let slider = || name("ADBE Slider Control-0001", ["Slider", "滑块"]);
            let effect = |n: &str| {
                let name = name("ADBE Slider Control", ["Slider Control", "滑块控制"]);
                format!("{name}{n}")
            };
            let position = || name("ADBE Position", ["Position", "位置"]);
            let opacity = || name("ADBE Opacity", ["Opacity", "不透明度"]);
            let text = || name("ADBE Text Document", ["Source Text", "源文本"]);
            vec![
                "true".into(),
                "false".into(),
                effect(""),
                effect(" 2"),
                slider(),
                slider(),
                slider(),
                "null".into(),
                slider(),
                position(),
                position(),
                position(),
                opacity(),
                opacity(),
                position(),
                "null".into(),
                name("ADBE Rotate Z", ["Rotation", "旋转"]),
                name("ADBE Rotate Z", ["Z Rotation", "Z 轴旋转"]),
                name("ADBE Rotate X", ["X Rotation", "X 轴旋转"]),
                name("ADBE Mask Parade", ["Masks", "蒙版"]),
                "false".into(),
                name("ADBE Mask Feather", ["Mask Feather", "蒙版羽化"]),
                text(),
                text(),
                name("ADBE Text Range Advanced", ["Advanced", "高级"]),
                "false".into(),
                name("ADBE Vector Fill Color", ["Color", "颜色"]),
            ]
        };
        for chinese in [false, true] {
            assert_eq!(said(chinese), expected(chinese));
        }
    }

    /// Every property of every kind of layer is found by the name it shows and by its English one.
    #[test]
    fn a_property_is_found_by_the_name_it_shows() {
        let source = r#"
            var c = app.project.items.addComp("C", 100, 100, 1, 1, 24), lost = [], n = 0;
            var solid = c.layers.addSolid([0, 0, 0], "S", 9, 9, 1, 1), text = c.layers.addText("x"), shape = c.layers.addShape();
            solid.threeDLayer = true; solid.property("ADBE Mask Parade").addProperty("ADBE Mask Atom");
            solid.property("ADBE Effect Parade").addProperty("ADBE Slider Control");
            var a = text.property("ADBE Text Properties").property("ADBE Text Animators").addProperty("ADBE Text Animator");
            a.property("ADBE Text Animator Properties").addProperty("ADBE Text Position 3D");
            a.property("ADBE Text Selectors").addProperty("ADBE Text Selector"); a.property("ADBE Text Selectors").addProperty("ADBE Text Wiggly Selector");
            var items = ["Group", "Shape - Rect", "Shape - Ellipse", "Shape - Star", "Graphic - Fill", "Graphic - Stroke", "Filter - Trim", "Filter - Repeater"];
            for (var i = 0; i < items.length; i++) shape.property("ADBE Root Vectors Group").addProperty("ADBE Vector " + items[i]);
            function walk(g) {
                for (var i = 1; i <= g.numProperties; i++) {
                    var p = g.property(i), there = g.property(p.name); n++;
                    if (!there || there.name !== p.name) lost.push(p.matchName + " " + p.name);
                    if (p.propertyType !== PropertyType.PROPERTY) walk(p);
                }
            }
            var layers = [solid, text, shape, c.layers.addCamera("K", [1, 1]), c.layers.addLight("L", [1, 1]), c.layers.addNull()];
            for (i = 0; i < layers.length; i++) walk(layers[i]);
            [n > 400, lost.join("\n")]"#;
        for chinese in [false, true] {
            assert_eq!(said(chinese, source), serde_json::json!([true, ""]));
        }
    }

    /// Without a window a script waits for another project, and for a save, and goes on
    /// in the project it is given. It has no windows of its own.
    #[test]
    fn a_script_goes_on_in_another_project() {
        let defs = Arc::new(Registry::<EffectDef>::new());
        let windows = ScriptWindows::default();
        let mut reg = standard_commands(defs.clone());
        reg.register(RunScript {
            windows: Some(windows.clone()),
            application: Some(Arc::new(Serves)),
            ..RunScript::standalone(defs)
        })
        .unwrap();
        let author = AuthorId::new("user:test").unwrap();
        let run = |stage: &mut Stage, params: serde_json::Value| -> ScriptReport {
            let out = reg.execute(stage, &author, RUN_SCRIPT, params).unwrap();
            serde_json::from_value(out.output).unwrap()
        };
        let waits_for = || {
            let mut waiting = windows.windows();
            assert_eq!(waiting.len(), 1);
            let script = waiting.remove(0);
            assert_eq!(script.tree["type"], "application");
            (script.id, script.tree["op"].clone())
        };
        let (mut first, mut second) = (Stage::new(), Stage::new());
        let source = r#"app.project.items.addComp("A", 9, 9, 1, 1, 24); $.writeln("one");
            app.newProject(); var before = app.project.numItems;
            app.project.items.addComp("B", 9, 9, 1, 1, 24); app.project.save(); $.writeln("two");
            var no = ""; try { new Window("dialog", "W").show(); } catch (e) { no = e.message; }
            var full = ""; try { app.project.save(); } catch (e) { full = e.message; }
            [before, app.project.numItems, no, full]"#;
        let report = run(&mut first, serde_json::json!({"source": source}));
        assert_eq!((report.log, report.error), (vec!["one".into()], None));
        let (id, op) = waits_for();
        assert_eq!(op, "replaceProject");
        let go_on = |value: serde_json::Value| serde_json::json!({"window": id, "event": value});
        run(&mut second, go_on(serde_json::json!({"value": true})));
        assert_eq!(waits_for(), (id, "save".into()));
        let report = run(&mut second, go_on(serde_json::json!({"value": ""})));
        assert_eq!(report.log, ["two"]);
        assert_eq!(waits_for(), (id, "save".into()));
        let report = run(
            &mut second,
            go_on(serde_json::json!({"error": "disk full"})),
        );
        assert_eq!(report.error, None);
        assert!(windows.windows().is_empty());
        let no = "ScriptUI needs an interactive script host";
        assert_eq!(report.result, serde_json::json!([0, 1, no, "disk full"]));
        let comps = |stage: &Stage| bae_motion::query::comps(stage).len();
        assert_eq!((comps(&first), comps(&second)), (1, 1));
    }

    /// Hears of parameter 1 of an effect and then gives parameter 2 the value 5 (as an
    /// effect with a preset menu does); what it heard.
    struct Watches(Mutex<Vec<(String, f64)>>);

    impl ScriptApplication for Watches {
        fn locale(&self) -> &'static str {
            "en_US"
        }
        fn parameter_set(
            &self,
            stage: &Stage,
            effect: &PrimPath,
            attr: &str,
            time: Time,
        ) -> Result<Vec<serde_json::Value>, String> {
            if attr != "param:0001" {
                return Ok(Vec::new());
            }
            // The value is there already.
            assert!(stage.prim(effect).unwrap().attr(attr).is_some());
            self.0
                .lock()
                .unwrap()
                .push((attr.into(), time.as_seconds()));
            Ok(vec![
                serde_json::json!({"path": effect, "attr": "param:0002", "time": time, "value": bae_model::Value::Float(5.0)}),
            ])
        }
        fn render_samples(
            &self,
            _: &Stage,
            _: RunChanges<'_>,
            _: &PrimPath,
            _: Time,
            _: &Arc<bae_anim::ImageSamples>,
        ) -> Result<(), String> {
            Err("no pictures here".into())
        }
        fn call(
            &self,
            _: &RunScope,
            _: &Stage,
            op: &str,
            _: &serde_json::Value,
        ) -> Result<serde_json::Value, String> {
            Err(format!("no {op} here"))
        }
    }

    /// An AE plug-in hears of a parameter a script sets before the script goes on (AE
    /// 26.2.1): whether the value is new or not, at the time of a keyframe, of several at
    /// once twice; not of an expression or of a keyframe that is removed.
    #[test]
    fn a_plug_in_hears_of_what_a_script_sets() {
        let defs = Arc::new(Registry::<EffectDef>::new());
        let number = |id: u32| bae_model::EffectParamDef {
            id,
            name: format!("P{id}"),
            match_name: Some(format!("TEST Glow-000{id}")),
            kind: bae_model::ParamKind::Slider {
                valid_min: 0.0,
                valid_max: 1000.0,
                slider_min: 0.0,
                slider_max: 50.0,
                precision: 1,
                integer: false,
                display: "none".into(),
            },
            default: Some(bae_model::Value::Float(0.0)),
            flags: Default::default(),
        };
        let glow = EffectDef {
            match_name: "TEST Glow".into(),
            name: "Glow".into(),
            category: "Test".into(),
            plugin: None,
            params: vec![number(1), number(2)],
            thread_safe: true,
            gpu: false,
        };
        defs.register(bae_app::Owner::Core, "TEST%20Glow", glow)
            .unwrap();
        let heard = Arc::new(Watches(Mutex::default()));
        let mut reg = standard_commands(defs.clone());
        reg.register(RunScript {
            application: Some(heard.clone()),
            ..RunScript::standalone(defs)
        })
        .unwrap();
        let author = AuthorId::new("user:test").unwrap();
        let source = r#"var c = app.project.items.addComp("C", 9, 9, 1, 9, 24), seen = [];
            var e = c.layers.addSolid([0, 0, 0], "S", 9, 9, 1).effect.addProperty("TEST Glow");
            var a = e.property(1), b = e.property(2);
            c.time = 3;
            a.setValue(7); seen.push(b.value);
            b.setValue(1); a.setValue(7); seen.push(b.value);
            a.expression = "8"; a.expression = "";
            a.setValueAtTime(1, 2); a.setValueAtKey(1, 4); a.addKey(2); a.removeKey(1);
            a.setValuesAtTimes([4, 5, 6], [1, 2, 3]);
            seen"#;
        let mut stage = Stage::new();
        let out = reg
            .execute(
                &mut stage,
                &author,
                RUN_SCRIPT,
                serde_json::json!({"source": source}),
            )
            .unwrap();
        let report: ScriptReport = serde_json::from_value(out.output).unwrap();
        assert_eq!(
            (report.error, report.result),
            (None, serde_json::json!([5, 5]))
        );
        let times: Vec<f64> = heard.0.lock().unwrap().iter().map(|(_, t)| *t).collect();
        assert_eq!(times, [3.0, 3.0, 1.0, 1.0, 2.0, 4.0, 3.0]);
    }

    /// `app.effects` has all effects from the beginning, as in After Effects, also those of plug-ins
    /// that are still being read; one of them is read when a script adds it, by either name.
    #[test]
    fn effects_that_are_not_read_yet_are_listed_and_can_be_added() {
        let defs = Arc::new(Registry::<EffectDef>::new());
        let glow = |name: &str| EffectDef {
            match_name: format!("TEST {name}"),
            name: name.to_owned(),
            category: "Test".into(),
            plugin: None,
            params: Vec::new(),
            thread_safe: true,
            gpu: false,
        };
        defs.register(bae_app::Owner::Core, "TEST%20First", glow("First"))
            .unwrap();
        let (pending, scanner) = bae_app::PendingRegistrations::start();
        let installed = registered(defs.clone());
        installed.read_by(pending.clone());
        let names = ["Second", "Third", "Fourth"];
        let (go_on, wait) = std::sync::mpsc::channel::<()>();
        let mut wait = Some(wait);
        let jobs = names.map(|name| {
            let (defs, def) = (defs.clone(), glow(name));
            // (The scanner is busy with one for as long as the script runs.)
            let busy = wait.take_if(|_| name == "Fourth");
            let load = move || {
                if let Some(wait) = busy {
                    let _ = wait.recv_timeout(std::time::Duration::from_secs(10));
                }
                let id = def.match_name.replace(' ', "%20");
                defs.register(bae_app::Owner::Core, id, def).unwrap();
            };
            (vec![format!("TEST {name}")], load)
        });
        let mut jobs = Vec::from(jobs);
        jobs.reverse();
        let mut reg = standard_commands(defs.clone());
        reg.register(RunScript {
            installed: Some(installed),
            ..RunScript::standalone(defs)
        })
        .unwrap();
        // (It is not known yet which there are when the script begins.)
        let scan = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(100));
            scanner.tells(names.map(|name| InstalledEffect {
                match_name: format!("TEST {name}"),
                name: name.to_owned(),
                category: "Test".into(),
            }));
            scanner.run(jobs);
        });
        let source = r#"var names = [];
            for (var i = 0; i < app.effects.length; i++) names.push(app.effects[i].displayName);
            var c = app.project.items.addComp("C", 9, 9, 1, 9, 24);
            var e = c.layers.addSolid([0, 0, 0], "S", 9, 9, 1).effect;
            var can = [e.canAddProperty("TEST Fourth"), e.canAddProperty("Nobody's")];
            e.addProperty("TEST Second"); e.addProperty("third");
            [names.sort().join(" "), can, e.numProperties, e.property(2).matchName]"#;
        let mut stage = Stage::new();
        let author = AuthorId::new("user:test").unwrap();
        let mut run = |source: &str| -> ScriptReport {
            let params = serde_json::json!({"source": source});
            let out = reg.execute(&mut stage, &author, RUN_SCRIPT, params);
            serde_json::from_value(out.unwrap().output).unwrap()
        };
        let report = run(source);
        assert_eq!(report.error, None);
        let all = "First Fourth Second Third";
        let is = serde_json::json!([all, [true, false], 2, "TEST Third"]);
        assert_eq!(report.result, is);
        assert_eq!(pending.waiting().len(), 1);
        drop(go_on);
        scan.join().unwrap();
        let names = r#"var names = [];
            for (var i = 0; i < app.effects.length; i++) names.push(app.effects[i].displayName);
            names.sort().join(" ")"#;
        assert_eq!(run(names).result, serde_json::json!(all));
    }

    #[test]
    fn scriptui_callbacks_survive_errors_and_edits_commit_on_change() {
        let defs = Arc::new(Registry::<EffectDef>::new());
        let windows = ScriptWindows::default();
        let mut reg = standard_commands(defs.clone());
        reg.register(RunScript {
            windows: Some(windows.clone()),
            ..RunScript::standalone(defs)
        })
        .unwrap();
        let mut stage = Stage::new();
        let author = AuthorId::new("user:test").unwrap();
        let mut run = |params: serde_json::Value| -> ScriptReport {
            let out = reg
                .execute(&mut stage, &author, RUN_SCRIPT, params)
                .unwrap();
            serde_json::from_value(out.output).unwrap()
        };
        let source = r#"alert("ready");
            var w = new Window("palette", "T");
            var go = w.add("button", undefined, "Go");
            var field = w.add("edittext", undefined, "");
            var clicks = 0;
            go.onClick = function () {
                if (++clicks === 1) throw new Error("no comp");
                app.project.items.addComp("Pass " + clicks, 64, 64, 1, 1, 24);
            };
            field.onChange = function () {
                app.project.items.addComp("Field " + this.text, 64, 64, 1, 1, 24);
            };
            w.show();"#;
        let first = run(serde_json::json!({"source": source, "interactive": true}));
        assert_eq!((first.alerts, first.error), (vec!["ready".into()], None));
        let window = windows.windows().remove(0);
        let ids: Vec<u64> = window.tree["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_u64().unwrap())
            .collect();
        let mut event = |id: u64, kind: &str, value: serde_json::Value| {
            run(serde_json::json!({"window": window.id,
                "event": {"id": id, "kind": kind, "value": value}}))
        };
        let failed = event(ids[0], "onClick", serde_json::Value::Null);
        assert_eq!(failed.error.as_deref(), Some("Error at line 7: no comp"));
        assert_eq!(
            event(ids[0], "onClick", serde_json::Value::Null).error,
            None
        );
        event(ids[1], "onChanging", "1.".into());
        event(ids[1], "onChange", "1.5".into());
        let names: Vec<String> = bae_motion::query::comps(&stage)
            .iter()
            .map(|p| bae_motion::query::display_name_of(&stage, p))
            .collect();
        assert_eq!(names, ["Pass 2", "Field 1.5"]);
    }

    /// A run that waits in `confirm` is one undo step named after its first
    /// undo group; each palette click is a step of its own, unless the
    /// script left an undo group open.
    #[test]
    fn a_run_across_dialogs_is_one_undo_step() {
        let defs = Arc::new(Registry::<EffectDef>::new());
        let windows = ScriptWindows::default();
        let mut reg = standard_commands(defs.clone());
        reg.register(RunScript {
            windows: Some(windows.clone()),
            ..RunScript::standalone(defs)
        })
        .unwrap();
        let mut stage = Stage::new();
        let author = AuthorId::new("user:test").unwrap();
        let run = |stage: &mut Stage, params: serde_json::Value| -> ScriptReport {
            let out = reg.execute(stage, &author, RUN_SCRIPT, params).unwrap();
            serde_json::from_value(out.output).unwrap()
        };
        let comps = |stage: &Stage| {
            bae_motion::query::comps(stage)
                .iter()
                .map(|p| bae_motion::query::display_name_of(stage, p))
                .collect::<Vec<_>>()
        };
        let source = r#"app.beginUndoGroup("Two Comps");
            app.project.items.addComp("A", 64, 64, 1, 1, 24);
            if (confirm("More?")) app.project.items.addComp("B", 64, 64, 1, 1, 24);
            app.endUndoGroup();
            var w = new Window("palette", "T");
            var add = w.add("button", undefined, "Add");
            var open = w.add("button", undefined, "Open");
            var n = 0;
            add.onClick = function () { app.project.items.addComp("C" + (++n), 64, 64, 1, 1, 24); };
            open.onClick = function () {
                app.beginUndoGroup("Held");
                app.project.items.addComp("H" + (++n), 64, 64, 1, 1, 24);
            };
            w.show();"#;
        let first = run(
            &mut stage,
            serde_json::json!({"source": source, "interactive": true}),
        );
        assert_eq!(first.error, None);
        let window = |kind: &str| {
            windows
                .windows()
                .into_iter()
                .find(|w| w.tree["type"] == kind)
                .unwrap()
        };
        let child = |w: &ScriptWindow, path: &[usize]| {
            let mut node = &*w.tree;
            for &i in path {
                node = &node["children"][i];
            }
            node["id"].as_u64().unwrap()
        };
        // OK in the confirm dialog (its second row's first button).
        let dialog = window("dialog");
        let ok = child(&dialog, &[1, 0]);
        run(
            &mut stage,
            serde_json::json!({"window": dialog.id, "event": {"id": ok, "kind": "onClick"}}),
        );
        let author = AuthorId::new("user:test").unwrap();
        assert_eq!(comps(&stage), ["A", "B"]);
        assert_eq!(stage.undo_label(&author), Some("Two Comps"));
        let palette = window("palette");
        let click = |stage: &mut Stage, button: usize| {
            run(
                stage,
                serde_json::json!({"window": palette.id,
                    "event": {"id": child(&palette, &[button]), "kind": "onClick"}}),
            )
        };
        click(&mut stage, 0);
        click(&mut stage, 0);
        // Each click is a step: undo removes C2 only.
        stage.undo(&author).unwrap();
        assert_eq!(comps(&stage), ["A", "B", "C1"]);
        // A group left open joins the next click to it.
        click(&mut stage, 1);
        click(&mut stage, 0);
        assert_eq!(stage.undo_label(&author), Some("Held"));
        stage.undo(&author).unwrap();
        assert_eq!(comps(&stage), ["A", "B", "C1"]);
        // The run before the palette is one step.
        stage.undo(&author).unwrap();
        stage.undo(&author).unwrap();
        assert!(comps(&stage).is_empty(), "{:?}", comps(&stage));
    }
}
