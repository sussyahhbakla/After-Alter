//! Dispatch only the result back onto the event loop, even for a modal plug-in.

use super::*;
use bae_aex::effect::dialog::{self, DialogAction};
use bae_aex::effect::drawn;
use bae_model::{BY_ITSELF, PREVIEW, PrimPath, UNDO_GROUP, UndoGroup};

/// A question to an AE plug-in no window belongs to: what a change of the user's
/// means for its other parameters and which controls it shows.
pub(super) struct Question {
    /// Its `step` is the undo step the answer belongs to (`None`: no step of the
    /// user's).
    request: dialog::Request,
    stage: bae_model::Stage,
    base: Option<std::path::PathBuf>,
    /// The window a plug-in's own one belongs to (Windows).
    owner: usize,
    /// It may look at the layer.
    draws: Draws,
    /// [`Questions::open`].
    _open: Arc<()>,
}

/// The questions to the plug-in of one kind of effect, on a thread of their own: an editor that
/// one opens from its control does not keep the controls of others from answering.
pub(super) struct Questions {
    send: std::sync::mpsc::Sender<Question>,
    last: Instant,
    /// Each question that has no answer yet has one more of it.
    open: Arc<()>,
}

/// How long such a thread stays after its last question.
const QUESTIONS_STAY: Duration = Duration::from_secs(120);

/// Draws layers for plug-ins, on this card.
type Drawing = Option<(Arc<GpuContext>, bae_render::Renderer)>;

/// How long it stays after the last question: a plug-in that shows the layer in its control asks
/// again and again.
const DRAWING_STAYS: Duration = Duration::from_secs(5);

/// What it takes to draw a layer for a plug-in.
pub(super) struct Draws {
    /// `None`: BAE has no window yet.
    gpu: Option<Arc<GpuContext>>,
    sources: Option<Arc<bae_app::Registry<dyn bae_render::SourceProvider>>>,
    effects: Option<Arc<bae_app::Registry<dyn bae_render::Effect>>>,
    media: Option<Arc<bae_media::MediaLibrary>>,
}

impl Draws {
    /// The renderer in `there`, made if there is none.
    fn on(self, there: &mut Drawing) -> Option<&mut bae_render::Renderer> {
        let gpu = self.gpu?;
        let same = |(before, _): &(Arc<GpuContext>, _)| Arc::ptr_eq(before, &gpu);
        if !there.as_ref().is_some_and(same) {
            let mut renderer = bae_render::Renderer::new(gpu.clone());
            renderer.yield_to_ui(true);
            if let Some(sources) = self.sources {
                for e in sources.snapshot().iter() {
                    renderer.providers_mut().register(e.item().clone());
                }
            }
            if let Some(media) = self.media {
                renderer.set_media_library(media);
            }
            *there = Some((gpu, renderer));
        }
        let (_, renderer) = there.as_mut()?;
        if let Some(effects) = self.effects {
            renderer.sync_effects(&effects);
        }
        Some(renderer)
    }
}

/// Whether the user changes values with command `id`: not Reset, a preset or a
/// script, after which AE only asks which controls to show.
fn is_users_edit(id: &str) -> bool {
    matches!(id, "attr.set" | "attr.set_at" | "attr.set_many")
}

/// Effects just added whose plug-ins want their options dialog, and the undo step each
/// belongs to: one after the other, as in AE.
#[derive(Default)]
pub(super) struct Added {
    waiting: std::collections::VecDeque<(PrimPath, Option<UndoGroup>)>,
    /// The one whose dialog is open.
    open: Option<(PrimPath, Option<UndoGroup>)>,
}

impl Shell {
    /// Runs a command on the project; AE plug-ins hear of the changes to their
    /// parameters, and their answer joins the command's undo step. So do the
    /// sliders of a color picked for one of BAE's own effects.
    pub(super) fn run_watched(&mut self, inv: &mut Invocation) -> (Outcome, serde_json::Value) {
        let preview = inv.params.get(PREVIEW).is_some_and(|p| p == true);
        let edit = is_users_edit(&inv.id);
        if preview || matches!(inv.id.as_str(), ids::UNDO | ids::REDO) || !(edit || dialog::any()) {
            return self.document.run_with_output(inv);
        }
        let step = (edit || inv.id.starts_with("effect."))
            .then(|| inv.params.as_object_mut())
            .flatten()
            .and_then(|params| {
                let step = params
                    .entry(UNDO_GROUP)
                    .or_insert_with(|| serde_json::json!(UndoGroup::new()));
                serde_json::from_value(step.clone()).ok()
            });
        let before = dialog::before(self.document.stage());
        let (outcome, output) = self.document.run_with_output(inv);
        if matches!(outcome, Outcome::Changed) {
            let by = match inv.id.as_str() {
                _ if edit => dialog::By::Edit,
                "effect.apply" => dialog::By::Adding,
                _ => dialog::By::Other,
            };
            for (effect, action) in dialog::questions(self.document.stage(), before, by) {
                self.ask_aex(effect, action, step);
            }
            if edit {
                let time = |effect: &PrimPath| self.time_of(effect);
                let stage = self.document.stage();
                let edits = bae_ui_motion::effects::picked_colors(stage, before, &time);
                self.join_step(edits, step);
            }
        }
        (outcome, output)
    }

    /// The current time of the composition `effect` is in.
    fn time_of(&self, effect: &PrimPath) -> bae_model::Time {
        let stage = self.document.stage();
        let is_comp = |p: &PrimPath| {
            let comp = &bae_model::PrimType::COMP;
            stage.prim(p).is_some_and(|prim| prim.is_a(comp))
        };
        let session = self.app.resource::<bae_ui_motion::SharedSession>();
        (effect.ancestors().find(is_comp).zip(session))
            .map(|(comp, session)| session.lock().time(&comp))
            .unwrap_or_default()
    }

    /// Applies `edits` that follow a change of the user's, in its undo `step`
    /// (`None`: no step of the user's).
    fn join_step(&mut self, edits: Vec<serde_json::Value>, step: Option<UndoGroup>) {
        if edits.is_empty() {
            return;
        }
        let mut params = serde_json::json!({"edits": edits});
        match step {
            Some(step) => params[UNDO_GROUP] = serde_json::json!(step),
            None => params[BY_ITSELF] = true.into(),
        }
        let inv = Invocation::with_params("attr.set_many", params);
        if let Outcome::Failed(e) = self.document.run(&inv) {
            tracing::warn!("what follows an edit was not applied: {e}");
        }
        if let Some(menu) = &mut self.menu {
            menu.set_undo_state(self.document.undo_state());
        }
    }

    /// Asks the plug-in of `effect` on a thread of its own ([`Question`]); its
    /// answer comes back as an event.
    fn ask_aex(&mut self, effect: PrimPath, action: DialogAction, step: Option<UndoGroup>) {
        let time = self.time_of(&effect);
        let stage = self.document.stage();
        let kind = (stage.prim(&effect)).and_then(|prim| prim.value("match_name")?.as_str());
        let kind = kind.unwrap_or_default().to_owned();
        let now = Instant::now();
        self.aex_questions.retain(|other, q| {
            *other == kind
                || Arc::strong_count(&q.open) > 1
                || now.duration_since(q.last) < QUESTIONS_STAY
        });
        let proxy = &self.proxy;
        let questions = self.aex_questions.entry(kind).or_insert_with(|| {
            let (send, receive) = std::sync::mpsc::channel();
            let proxy = proxy.clone();
            let started = std::thread::Builder::new()
                .name("bae-aex-questions".into())
                .spawn(move || answer(&receive, &proxy));
            if let Err(e) = started {
                tracing::warn!("AE plug-ins do not hear of changes: {e}");
            }
            Questions {
                send,
                last: now,
                open: Arc::default(),
            }
        });
        questions.last = now;
        let (send, open) = (questions.send.clone(), questions.open.clone());
        let question = Question {
            request: dialog::Request {
                effect,
                time,
                action,
                step,
            },
            stage: self.document.stage().reading_copy(),
            base: self.project_folder(),
            owner: self.owner_window().unwrap_or_default(),
            draws: self.draws_for_plug_ins(),
            _open: open,
        };
        let _ = send.send(question);
    }

    /// The window a plug-in's own one belongs to; only Windows has such a thing
    /// between programs. `None`: there is none yet.
    pub(super) fn owner_window(&self) -> Option<usize> {
        let _view = self.view.as_ref()?;
        #[cfg(windows)]
        return dialogs::hwnd(&_view.window).map(|h| h.0 as usize);
        #[cfg(not(windows))]
        Some(0)
    }

    fn draws_for_plug_ins(&self) -> Draws {
        Draws {
            gpu: self.view.as_ref().map(|view| view.gpu.clone()),
            sources: self.app.get_registry::<dyn bae_render::SourceProvider>(),
            effects: self.app.get_registry::<dyn bae_render::Effect>(),
            media: self.app.resource::<Arc<bae_media::MediaLibrary>>().cloned(),
        }
    }

    fn project_folder(&self) -> Option<std::path::PathBuf> {
        let folder = self.document.location()?.parent()?;
        Some(folder.to_owned())
    }

    /// What a plug-in answered to a change of the user's.
    pub(super) fn apply_aex_answer(
        &mut self,
        result: Result<dialog::Changes, String>,
        step: Option<UndoGroup>,
    ) {
        // (Another plug-in may have a window open that BAE's waits for.)
        #[cfg(windows)]
        if let Some(view) = &self.view
            && (result.is_err() || !dialog::waits_for_user())
        {
            dialogs::take_input_again(&view.window);
        }
        let mut control = None;
        let answer = match result {
            Ok(mut changes) => {
                control = changes.take_ui();
                if changes.refreshes() {
                    drawn::refresh();
                }
                if let Some(effect) = changes.asks_dialog() {
                    self.aex_added.waiting.push_back((effect.clone(), step));
                }
                changes.prepare(self.document.stage())
            }
            Err(e) => {
                tracing::warn!("an AE plug-in did not answer a change: {e}");
                #[cfg(windows)]
                if let Some(view) = &self.view {
                    dialogs::to_front_of_nobody(&view.window);
                }
                None
            }
        };
        if let Some((effect, param, panel, answer)) = control {
            if answer.window
                && let Some(view) = &self.view
            {
                dialogs::to_front(&view.window);
            }
            drawn::answered(effect, param, panel, Ok(answer));
        }
        let Some(answer) = answer else {
            self.open_added();
            self.request_redraw();
            return;
        };
        self.join_step(answer.edits, step);
        if !answer.message.is_empty() {
            self.workspace.alert(PendingAlert::new(Alert::ok(
                kind_of(answer.is_error),
                answer.message.as_str(),
            )));
        }
        self.open_added();
        self.request_redraw();
    }

    /// Opens the dialog of the next effect that was added and needs it, unless one is open.
    fn open_added(&mut self) {
        while !self.aex_dialog
            && let Some((effect, step)) = self.aex_added.waiting.pop_front()
        {
            if self.document.stage().prim(&effect).is_none() {
                continue;
            }
            let request = dialog::Request {
                time: self.time_of(&effect),
                effect: effect.clone(),
                action: DialogAction::First,
                step,
            };
            self.open_aex_dialog(serde_json::to_value(request).expect("a request is JSON"));
            if self.aex_dialog {
                self.aex_added.open = Some((effect, step));
            }
        }
    }

    /// The user cancelled the dialog of an effect that was just added, or it failed: the
    /// effect was never there (AE 26.2.1).
    fn take_back(
        &mut self,
        event_loop: &ActiveEventLoop,
        effect: &PrimPath,
        step: Option<UndoGroup>,
    ) {
        if self.document.stage().prim(effect).is_none() {
            return;
        }
        if step.is_some() && self.document.undo_group() == step {
            self.dispatch(event_loop, Invocation::new(ids::UNDO));
            self.document.forget_undone();
            if let Some(menu) = &mut self.menu {
                menu.set_undo_state(self.document.undo_state());
            }
        }
        // (The user did something else meanwhile, or added it to several layers.)
        if self.document.stage().prim(effect).is_some() {
            let mut params = serde_json::json!({"effects": [effect]});
            if let Some(step) = step {
                params[UNDO_GROUP] = serde_json::json!(step);
            }
            self.dispatch(event_loop, Invocation::with_params("effect.remove", params));
        }
    }

    pub(super) fn open_aex_dialog(&mut self, params: serde_json::Value) {
        // Effect Controls shows an effect whose plug-in was not asked yet.
        if let Ok(request) = serde_json::from_value::<dialog::Request>(params.clone())
            && request.action.is_quiet()
        {
            self.ask_aex(request.effect, request.action, request.step);
            return;
        }
        if self.aex_dialog {
            self.set_notice(tr("A plug-in dialog is already open.").to_owned());
            return;
        }
        let request: dialog::Request = match serde_json::from_value(params) {
            Ok(request) => request,
            Err(e) => {
                self.set_notice(format!("{} {e}", tr("Plug-in dialog failed.")));
                return;
            }
        };
        if self.view.is_none() {
            return;
        }
        let draws = self.draws_for_plug_ins();
        let Some(owner) = self.owner_window() else {
            self.set_notice(tr("Could not get the parent window for the plug-in.").to_owned());
            return;
        };
        let base = self
            .document
            .location()
            .and_then(|p| p.parent())
            .map(std::path::Path::to_owned);
        let stage = self.document.stage();
        let snapshot = stage.snapshot_reader();
        let proxy = self.proxy.clone();
        #[cfg(windows)]
        let name = dialog::plugin_name(stage, &request.effect).unwrap_or_default();
        let started = std::thread::Builder::new()
            .name("bae-aex-dialog".into())
            .spawn(move || {
                #[cfg(windows)]
                let watch = win_stuck::Watch::default();
                #[cfg(windows)]
                let allow_foreground = |pid| {
                    allow_foreground(pid);
                    watch.start(pid, name);
                };
                let result = snapshot().map_err(|e| e.to_string()).and_then(|stage| {
                    let mut drawing = Drawing::None;
                    let draws = || draws.on(&mut drawing);
                    dialog::run(&stage, request, owner, allow_foreground, draws, base)
                });
                let _ = proxy.send_event(UserEvent::AexDialog(Box::new(result)));
            });
        match started {
            Ok(_) => {
                self.aex_dialog = true;
                self.set_notice(tr("Opening plug-in dialog…").to_owned());
            }
            Err(e) => self.set_notice(format!("{} {e}", tr("Plug-in dialog failed."))),
        }
    }

    pub(super) fn finish_aex_dialog(
        &mut self,
        event_loop: &ActiveEventLoop,
        result: Result<dialog::Changes, String>,
    ) {
        self.aex_dialog = false;
        let added = self.aex_added.open.take();
        if let Some(view) = &self.view {
            #[cfg(windows)]
            dialogs::take_input_again(&view.window);
            dialogs::to_front(&view.window);
            if view.status.notice == tr("Opening plug-in dialog…") {
                self.set_notice(String::new());
            }
        }
        match result {
            Ok(changes) if changes.refused().is_some() => {
                if let (Some((effect, step)), Some((_, why))) = (added, changes.refused()) {
                    self.take_back(event_loop, &effect, step);
                    if !why.is_empty() {
                        self.workspace
                            .alert(PendingAlert::new(Alert::ok(AlertKind::Error, why)));
                    }
                }
            }
            Ok(changes) => {
                if changes.refreshes() {
                    drawn::refresh();
                }
                let Some(changes) = changes.prepare(self.document.stage()) else {
                    self.set_notice(tr("The effect or its layer was deleted. Plug-in changes were not applied.").to_owned());
                    self.request_redraw();
                    return;
                };
                if let Some((_, step)) = added {
                    // (Part of adding it.)
                    self.join_step(changes.edits, step);
                } else if changes.edits.is_empty() {
                    // A plug-in can return success both on Cancel and when its
                    // external editor never appeared. Do not claim either.
                    if changes.message.is_empty() {
                        self.set_notice(tr("The plug-in returned no changes.").to_owned());
                    }
                } else {
                    let before = self.document.stage().revision();
                    self.dispatch(
                        event_loop,
                        Invocation::with_params(
                            "attr.set_many",
                            serde_json::json!({"edits":changes.edits}),
                        ),
                    );
                    // Leave the command's lock or read-only error visible on failure.
                    if let Some(name) = changes.conflict
                        && self.document.stage().revision() != before
                    {
                        self.set_notice(tr("Someone else also changed “{parameter}”. The plug-in value was applied.").replace("{parameter}",&name));
                    }
                }
                if !changes.message.is_empty() {
                    self.workspace.alert(PendingAlert::new(Alert::ok(
                        kind_of(changes.is_error),
                        changes.message.as_str(),
                    )));
                }
            }
            Err(e) => self.workspace.alert(PendingAlert::new(Alert::ok(
                AlertKind::Error,
                format!("{} {e}", tr("Plug-in dialog failed.")),
            ))),
        }
        self.open_added();
        self.request_redraw();
    }
}

/// Asks the plug-in of one kind of effect, one question after the other.
fn answer(questions: &std::sync::mpsc::Receiver<Question>, proxy: &Proxy) {
    use std::sync::mpsc::RecvTimeoutError::Timeout;
    let mut waiting = std::collections::VecDeque::new();
    let mut drawing = Drawing::None;
    let next = |drawing: &mut Drawing| {
        if drawing.is_some() {
            match questions.recv_timeout(DRAWING_STAYS) {
                Err(Timeout) => *drawing = None,
                asked => return asked.ok(),
            }
        }
        questions.recv().ok()
    };
    while let Some(question) = waiting.pop_front().or_else(|| next(&mut drawing)) {
        waiting.extend(questions.try_iter());
        // A later one about the same effect says which controls to show too.
        let later = |q: &Question| {
            q.request.effect == question.request.effect
                && !matches!(q.request.action, DialogAction::Event(_))
        };
        if question.request.action == DialogAction::Update && waiting.iter().any(later) {
            continue;
        }
        let step = question.request.step;
        let control = match question.request.action {
            DialogAction::Event(event) => {
                Some((question.request.effect.clone(), event.param, event.panel))
            }
            _ => None,
        };
        #[cfg(windows)]
        let (watch, stage) = (win_stuck::Watch::default(), &question.stage);
        #[cfg(windows)]
        let name = dialog::plugin_name(stage, &question.request.effect).unwrap_or_default();
        #[cfg(windows)]
        let allow_foreground = |pid| {
            allow_foreground(pid);
            watch.start(pid, name);
        };
        let result = dialog::run(
            &question.stage,
            question.request,
            question.owner,
            allow_foreground,
            || question.draws.on(&mut drawing),
            question.base,
        );
        if let (Err(e), Some((effect, param, panel))) = (&result, control) {
            drawn::answered(effect, param, panel, Err(e.clone()));
        }
        let event = UserEvent::AexAnswer(Box::new(result), step);
        if proxy.send_event(event).is_err() {
            break;
        }
    }
}

/// How a plug-in's message is shown.
fn kind_of(is_error: bool) -> AlertKind {
    match is_error {
        true => AlertKind::Error,
        false => AlertKind::Info,
    }
}

fn allow_foreground(_pid: u32) {
    #[cfg(windows)]
    // SAFETY: only the helper created for this user action may take foreground.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(_pid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What draws layers for plug-ins lets the window's frames through, however heavy the layer:
    /// controls ask for it while the user drags. It stays from one question to the next.
    #[test]
    fn drawing_for_plug_ins_yields_to_the_window() {
        let draws = |gpu| Draws {
            gpu,
            sources: None,
            effects: None,
            media: None,
        };
        let mut there = Drawing::None;
        assert!(draws(None).on(&mut there).is_none());
        let Some(gpu) = bae_gpu::testing::shared_context() else {
            return;
        };
        let first = draws(Some(gpu.clone())).on(&mut there).unwrap();
        assert!(first.yields_to_ui());
        // (Not set again: it is the same one.)
        first.yield_to_ui(false);
        assert!(!draws(Some(gpu)).on(&mut there).unwrap().yields_to_ui());
    }
}
