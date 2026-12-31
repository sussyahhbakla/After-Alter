use super::{Desktop, Result};
use bae_app::{Registry, RegistrySnapshot};
use bae_script::{ScriptWindow, ScriptWindows};
use bae_ui::files::SharedFilePicker;
use bae_ui::{
    ActionHandler, ActionInfo, Invocation, MenuContext, MenuItemSpec, PanelContext, PanelKind,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const APPLY: &str = "motion.file.jsx_application";

/// What Cancel does at a question that came of the project script `window`
/// asked for: the script goes on with the open one.
pub fn keep_project(window: u64) -> Invocation {
    Invocation::with_params(APPLY, json!({"id": window, "kept": true}))
}
enum Phase {
    Issued,
    Save(Option<PathBuf>),
    Rendering(Vec<u64>),
    /// The project the script opens is being read.
    Reading,
    Ready(Result<Value>),
}
#[derive(Default, Clone)]
pub struct Requests(Arc<Mutex<BTreeMap<u64, Phase>>>);

impl Requests {
    /// The save the script of window `id` waits for.
    pub fn take_save(&self, id: u64) -> Option<super::ScriptSave> {
        let mut map = self.0.lock().unwrap();
        if matches!(map.get(&id), Some(Phase::Save(_)))
            && let Some(Phase::Save(path)) = map.insert(id, Phase::Issued)
        {
            let to = super::SaveFor::Window(id, self.clone());
            return Some(super::ScriptSave { path, to });
        }
        None
    }
    pub fn finish(&self, id: u64, result: Result<Value>) {
        self.0.lock().unwrap().insert(id, Phase::Ready(result));
    }
    /// The script `id` waits for the project it opens to be read.
    pub fn reading(&self, id: u64) {
        self.0.lock().unwrap().insert(id, Phase::Reading);
    }
    /// The project was read, and is the open one or did not open. Whether a
    /// script waited for it.
    pub fn read(&self, result: Result<()>) -> bool {
        let mut waited = false;
        for phase in self.0.lock().unwrap().values_mut() {
            if matches!(phase, Phase::Reading) {
                *phase = Phase::Ready(result.clone().map(|()| json!(true)));
                waited = true;
            }
        }
        waited
    }
    /// [`Self::finish`] for `w`'s request with what `work` gives, on a thread
    /// of its own. The windows go on meanwhile.
    fn finish_later(
        &self,
        id: u64,
        work: impl FnOnce() -> Result<Value> + Send + 'static,
    ) -> Result<()> {
        let requests = self.clone();
        std::thread::Builder::new()
            .name("bae-script-wait".into())
            .spawn(move || {
                let result = work();
                requests.finish(id, result);
                bae_gpu::warm_up::request_redraw();
            })
            .map(drop)
            .map_err(|e| e.to_string())
    }
    /// Moves `w`'s request on; returns whether it still waits for a render.
    pub(crate) fn draw(&self, cx: &mut PanelContext<'_>, w: &ScriptWindow) -> bool {
        use std::collections::btree_map::Entry;
        let mut pending = self.0.lock().unwrap();
        match pending.entry(w.id) {
            Entry::Vacant(slot) => {
                slot.insert(Phase::Issued);
                cx.invoke_with(APPLY, json!({"id":w.id}));
            }
            Entry::Occupied(slot) if matches!(slot.get(), Phase::Ready(_)) => {
                let Phase::Ready(result) = slot.remove() else {
                    unreachable!()
                };
                let reply = match result {
                    Ok(value) => json!({"value":value}),
                    Err(error) => json!({"error":error}),
                };
                cx.invoke_with(bae_script::RUN_SCRIPT, json!({"window":w.id,"event":reply}));
                cx.invoke(crate::scripts::REPORT);
            }
            Entry::Occupied(mut slot) if matches!(slot.get(), Phase::Rendering(_)) => {
                if let Some(queue) = cx.resources.get::<crate::SharedRenderQueue>() {
                    let queue = queue.lock();
                    if !queue.is_running() {
                        let Phase::Rendering(batch) = slot.get() else {
                            unreachable!()
                        };
                        let error = queue
                            .items()
                            .iter()
                            .filter(|i| batch.contains(&i.id))
                            .find_map(|i| match &i.status {
                                crate::render_queue::ItemStatus::Failed(e) => Some(e.clone()),
                                crate::render_queue::ItemStatus::Stopped { .. } => {
                                    Some("render stopped".into())
                                }
                                _ => None,
                            });
                        slot.insert(Phase::Ready(error.map_or(Ok(Value::Null), Err)));
                    }
                }
            }
            _ => {}
        }
        matches!(pending.get(&w.id), Some(Phase::Rendering(_)))
    }
}

pub(crate) fn install(app: &mut bae_app::AppBuilder, desktop: Desktop) {
    let reqs = Requests::default();
    app.insert_resource(reqs.clone());
    let menus = Menus::of(app);
    app.insert_resource(menus);
    let actions: Arc<dyn ActionHandler> = Arc::new(Actions { desktop, reqs });
    let _ = app.register_arc("bae.script.application", actions);
}

struct Actions {
    desktop: Desktop,
    reqs: Requests,
}
/// The menu items and what the menu bar looks at to grey them, so `executeCommand` and Quick
/// Apply run only what the user could click (an app resource).
pub struct Menus {
    items: Arc<Registry<MenuItemSpec>>,
    /// Weak: this handler is in that registry (a strong one would keep the
    /// app's handlers, the script desktop and the session alive for ever).
    handlers: std::sync::Weak<Registry<dyn ActionHandler>>,
    infos: Arc<Registry<ActionInfo>>,
    panels: Arc<Registry<PanelKind>>,
}
impl Menus {
    pub(crate) fn of(app: &mut bae_app::AppBuilder) -> Self {
        Menus {
            items: app.registry::<MenuItemSpec>(),
            handlers: Arc::downgrade(&app.registry::<dyn ActionHandler>()),
            infos: app.registry::<ActionInfo>(),
            panels: app.registry::<PanelKind>(),
        }
    }

    /// `look` with the menu items and what tells which of them can be clicked now, `front` being
    /// the kind of the panel in front.
    pub(crate) fn look<R>(
        &self,
        stage: &bae_model::Stage,
        resources: &bae_app::Resources,
        front: Option<&str>,
        look: impl FnOnce(&RegistrySnapshot<MenuItemSpec>, &MenuContext<'_>) -> R,
    ) -> Option<R> {
        // (Far from the menu bar's own numbers: the state is looked at once for all items.)
        static LOOKS: AtomicU64 = AtomicU64::new(u64::MAX);
        let handlers = self.handlers.upgrade()?;
        let actions = bae_ui::menu::handled_actions(
            &handlers.snapshot(),
            &self.infos.snapshot(),
            &self.panels.snapshot(),
        );
        let mcx = MenuContext::new(stage, resources, crate::menus::WORKSPACE)
            .with_actions(&actions)
            .with_focused(front)
            .with_generation(LOOKS.fetch_sub(1, Ordering::Relaxed));
        Some(look(&self.items.snapshot(), &mcx))
    }

    /// What a script's menu command of number `id` does now, as part of the undo `step`. As in
    /// AE, one that is greyed or that there is not does nothing.
    pub fn chosen(
        &self,
        stage: &bae_model::Stage,
        resources: &bae_app::Resources,
        id: u64,
        step: bae_model::UndoGroup,
    ) -> Option<Invocation> {
        let item = super::menu_command(id)?;
        let params = match item.params {
            "" => Value::Null,
            params => serde_json::from_str(params).expect("catalog params are JSON"),
        };
        let title = crate::catalog::shown_title(item.title);
        let found = self.look(stage, resources, None, |items, cx| {
            items.iter().map(|e| e.item()).any(|spec| {
                spec.title == title
                    && spec.action == item.action
                    && spec.params == params
                    && spec.is_enabled(cx)
            })
        });
        (found == Some(true))
            .then(|| bae_ui::action::part_of(Invocation::with_params(item.action, params), step))
    }
}
impl Actions {
    fn perform(&self, cx: &mut PanelContext<'_>, w: &ScriptWindow) -> Result<Option<Value>> {
        let args = &w.tree["args"];
        match w.tree["op"].as_str() {
            // What it could not do at once (`sockets::Clients::call`).
            Some(op @ ("socketOpen" | "socketRead" | "socketWrite")) => {
                let (sockets, op) = (self.desktop.0.sockets.clone(), op.to_owned());
                let args = args.clone();
                self.reqs
                    .finish_later(w.id, move || sockets.call(None, &op, &args))?;
                Ok(None)
            }
            Some(op @ ("folder" | "pickFile" | "saveFile")) => {
                let picker = cx.resources.get::<SharedFilePicker>();
                Ok(Some(super::pick(
                    picker.ok_or("file picker unavailable")?,
                    op,
                    args,
                )))
            }
            Some("save") => {
                let path = self.desktop.save_target(args)?;
                self.reqs.0.lock().unwrap().insert(w.id, Phase::Save(path));
                cx.invoke_with(bae_ui::action::ids::SAVE, json!({"script_window":w.id}));
                Ok(None)
            }
            // Another project in the open one's place: the script goes on in
            // it (`view_state::run_file_command` tells).
            Some("replaceProject") => {
                let (action, mut params) = match args["how"].as_str() {
                    Some("new") => (bae_ui::action::ids::NEW_PROJECT, json!({})),
                    Some("close") => (
                        bae_ui::action::ids::CLOSE_PROJECT,
                        json!({"changes": args["changes"]}),
                    ),
                    Some("open") => (
                        bae_ui::action::ids::OPEN_PROJECT,
                        match args["path"].as_str() {
                            Some(path) => json!({"path": path}),
                            None => json!({}),
                        },
                    ),
                    _ => return Err("unknown project request".into()),
                };
                params["script_window"] = json!(w.id);
                cx.invoke_with(action, params);
                Ok(None)
            }
            Some("render") => {
                let queue = &self.desktop.0.queue;
                let mut batch = Vec::new();
                {
                    let queue = queue.lock();
                    if queue.is_running() {
                        return Err("render queue is running".into());
                    }
                    batch.extend(
                        queue
                            .items()
                            .iter()
                            .filter(|i| {
                                i.render && i.status == crate::render_queue::ItemStatus::Queued
                            })
                            .map(|i| i.id),
                    );
                }
                if batch.is_empty() {
                    return Ok(Some(Value::Null));
                }
                crate::render_queue::start(queue, cx.stage, cx.resources)?;
                self.reqs
                    .0
                    .lock()
                    .unwrap()
                    .insert(w.id, Phase::Rendering(batch));
                Ok(None)
            }
            _ => Err("unknown application request".into()),
        }
    }
}

impl ActionHandler for Actions {
    fn actions(&self) -> Vec<String> {
        vec![APPLY.into()]
    }
    fn workspace(&self) -> Option<&str> {
        Some(crate::menus::WORKSPACE)
    }
    fn handle(&self, inv: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        if inv.id != APPLY {
            return false;
        }
        let Some(id) = inv.params["id"].as_u64() else {
            return true;
        };
        if inv.params["kept"] == true {
            self.reqs.finish(id, Ok(json!(false)));
            return true;
        }
        let Some(w) = cx.resources.get::<ScriptWindows>().and_then(|s| {
            s.windows()
                .into_iter()
                .find(|w| w.id == id && w.tree["type"] == "application")
        }) else {
            return true;
        };
        match self.perform(cx, &w) {
            Ok(None) => {}
            Ok(Some(value)) => self.reqs.finish(id, Ok(value)),
            Err(e) => self.reqs.finish(id, Err(e)),
        }
        true
    }
}
