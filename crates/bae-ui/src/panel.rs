//! Panels and panel registration.
//!
//! A feature crate registers a [`PanelKind`] in its `AppModule::build`:
//!
//! ```
//! use bae_app::{AppBuilder, AppModule};
//! use bae_ui::{Panel, PanelContext, PanelKind};
//!
//! #[derive(Default)]
//! struct Timeline { zoom: f32 }
//!
//! impl Panel for Timeline {
//!     fn ui(&mut self, ui: &mut egui::Ui, cx: &mut PanelContext<'_>) {
//!         ui.label(format!("{} sublayers", cx.stage.layer_stack().len()));
//!         if ui.button("Add solid").clicked() {
//!             // Data changes go through bae-model commands, run after this frame.
//!             cx.invoke_with("prim.create", serde_json::json!({ "path": "/Solid" }));
//!         }
//!     }
//! }
//!
//! struct MotionUi;
//! impl AppModule for MotionUi {
//!     fn build(&self, app: &mut AppBuilder) {
//!         app.register("timeline", PanelKind::new("Timeline", |_| Box::new(Timeline::default())).multi_instance())
//!             .expect("unique panel id");
//!     }
//! }
//! # let mut b = AppBuilder::new();
//! # b.add_module(MotionUi);
//! # let mut app = b.build();
//! # assert!(app.registry::<PanelKind>().contains("timeline"));
//! ```
//!
//! The registry id is the panel **kind** (`"timeline"`). An open panel is a
//! [`PanelId`]: the kind, or `kind:instance` for kinds that can be opened several
//! times (`"timeline:comp-1"`). Workspace layouts store panel ids.
//!
//! Panels only display and interact. They read the composed [`Stage`] and request
//! changes with [`PanelContext::invoke`]; the shell runs the request through the
//! command registry after the frame, so every change is a command (one undo step,
//! with author) and nothing a panel does is out of reach of agents and scripts.

use bae_app::Resources;
use bae_model::{AuthorId, Stage};
use egui::Ui;

use crate::action::Invocation;
use crate::dock::{DocumentTab, DocumentTabAction, PanelId, TabInfo};
use crate::i18n::tr;

/// The contents of one open panel. Lives on the UI thread (no `Send` bound).
pub trait Panel: 'static {
    /// What the tab shows (title, label color, lock). Default: the kind's title.
    fn tab(&self, cx: &PanelContext<'_>) -> TabInfo {
        TabInfo::new(tr(cx.kind_title))
    }

    /// Open documents to show in the dock in place of this panel's single tab.
    fn document_tabs(&self, _cx: &PanelContext<'_>) -> Vec<DocumentTab> {
        Vec::new()
    }

    fn document_tab_action(
        &mut self,
        _key: &str,
        _action: DocumentTabAction,
        _cx: &mut PanelContext<'_>,
    ) {
    }

    /// Draw the panel contents. The `ui` is clipped to the panel.
    fn ui(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>);

    /// Panel-specific items appended to the panel's ☰ menu.
    fn menu(&mut self, ui: &mut Ui, cx: &mut PanelContext<'_>) {
        let _ = (ui, cx);
    }

    /// Draw related-document commands in Close Other Panels and return true when supplied.
    fn related_tabs_menu(&mut self, _ui: &mut Ui, _cx: &mut PanelContext<'_>) -> bool {
        false
    }

    /// `window.panel` with a `search` opened this panel: show what is found by it.
    fn search(&mut self, text: &str) {
        let _ = text;
    }

    /// Handle a command routed to this panel while it is focused (view actions such
    /// as zoom). Return `true` if handled; otherwise the shell tries its own
    /// actions and then the model command registry.
    fn on_action(&mut self, action: &Invocation, cx: &mut PanelContext<'_>) -> bool {
        let _ = (action, cx);
        false
    }

    /// The shortcut scope the panel is in now when it is not its kind: a
    /// viewer editing text says `"text_editing"`, so AE's text shortcuts
    /// (Cmd/Ctrl+Shift+C centres the text, not Pre-compose) win, even over
    /// the keys the text field keeps.
    fn key_scope(&self) -> Option<&'static str> {
        None
    }

    /// Scopes layered over the panel's own while a tool is active (the Layer
    /// panel with a paint tool: AE's paint shortcuts), the first one bound
    /// wins; the panel's own bindings still apply to the other keys.
    fn tool_scopes(&self, resources: &Resources) -> &'static [&'static str] {
        let _ = resources;
        &[]
    }

    /// The tab's lock toggle was clicked (viewers; see [`TabInfo::locked`]).
    fn set_locked(&mut self, locked: bool) {
        let _ = locked;
    }

    /// View state saved with the workspace layout and passed back to the factory
    /// ([`PanelSpawn::state`]) when the panel is recreated.
    fn save_state(&self) -> Option<serde_json::Value> {
        None
    }

    /// The panel was closed and is about to be dropped.
    fn on_close(&mut self, cx: &mut PanelContext<'_>) {
        let _ = cx;
    }
}

/// A key a panel handles itself (not through the keymap), such as Enter to
/// rename the selected item: pressed this frame, no widget has keyboard focus
/// (a focused widget — a button pressed with Enter, a text field — consumes
/// the keys it gets) and no modal dialog is open.
pub fn panel_key_pressed(ui: &Ui, key: egui::Key) -> bool {
    ui.ctx().add_plugin(FocusBefore);
    !modal_open(ui.ctx())
        && ui.memory(|m| m.focused().is_none())
        && !ui
            .data(|d| d.get_temp::<bool>(focus_before_id()))
            .unwrap_or(false)
        && ui.input(|i| {
            i.events.iter().any(|e| {
                // Enter is the main Enter key (AE's Return), not the numpad's.
                matches!(e, egui::Event::Key { key: k, pressed: true, .. } if *k == key)
                    && !(key == egui::Key::Enter && crate::keymap::is_pad_enter(e))
            })
        })
}

/// Whether a widget had the keys when the pass began. The Enter that confirms a number
/// takes them from its field in that very pass: it is not one for the panel, too.
struct FocusBefore;

impl egui::Plugin for FocusBefore {
    fn debug_name(&self) -> &'static str {
        "BAE focus before the pass"
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let had = ui.memory(|m| m.focused().is_some());
        ui.data_mut(|d| d.insert_temp(focus_before_id(), had));
    }
}

fn focus_before_id() -> egui::Id {
    egui::Id::new("bae-ui.focus-before")
}

fn modal_id() -> egui::Id {
    egui::Id::new("bae-ui.modal-open")
}

/// The workbench marks the frames in which a modal dialog is open.
pub(crate) fn set_modal_open(ctx: &egui::Context, open: bool) {
    ctx.data_mut(|d| d.insert_temp(modal_id(), open));
}

/// A modal dialog owns the keyboard this frame.
pub fn modal_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(modal_id()))
        .unwrap_or(false)
}

/// The area `id` lies over the window and nothing is to be seen of it: it only keeps
/// clicks from what is under an open dialog.
pub(crate) fn set_see_through(ctx: &egui::Context, id: egui::Id) {
    ctx.data_mut(|d| d.insert_temp(id.with("see-through"), true));
}

/// Whether nothing is to be seen of the area `id`, whatever it lies over.
pub fn see_through(ctx: &egui::Context, id: egui::Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id.with("see-through")))
        .unwrap_or(false)
}

/// The area of the workbench's notices: they ask for nothing.
pub(crate) fn notice_id() -> egui::Id {
    egui::Id::new("bae-status-notice")
}

/// Where a menu, a list or a dialog is open in this window, over its panels. `menu`: one of the
/// menu bar is.
pub fn open_over_panels(ctx: &egui::Context, menu: bool) -> Vec<egui::Rect> {
    // (A floating panel's own dialog is in the window of that.)
    let window = crate::dialog::open_in(ctx).first().copied();
    let dialog = modal_open(ctx) && window.is_none_or(|w| w == egui::ViewportId::ROOT);
    if !menu && !dialog && !egui::Popup::is_any_open(ctx) {
        return Vec::new();
    }
    // What has just opened is not to be seen yet: it is laid out for the first time, at a size and
    // a place that are guesses.
    let mut just_opened = false;
    let areas: Vec<_> = ctx.memory(|m| {
        let seen = m.areas().visible_layer_ids().into_iter();
        let over = seen.filter(|l| l.order == egui::Order::Foreground && l.id != notice_id());
        let there = over.filter(|l| {
            let known = m.areas().visible_last_frame(l);
            just_opened |= !known;
            known
        });
        let areas = there.filter_map(|l| Some((l.id, m.area_rect(l.id)?)));
        areas.collect()
    });
    if just_opened {
        ctx.request_repaint();
    }
    let seen = areas.into_iter().filter(|(id, _)| !see_through(ctx, *id));
    seen.map(|(_, area)| area).collect()
}

/// Creates panel instances of one kind.
pub type PanelFactory = dyn Fn(&PanelSpawn<'_>) -> Box<dyn Panel> + Send + Sync;

/// A registered panel kind (`bae_app::Registry<PanelKind>`, id = kind).
pub struct PanelKind {
    /// English title; displayed through [`crate::i18n::tr`].
    pub title: String,
    /// Several instances may be open at once (`kind:instance` ids).
    pub multi_instance: bool,
    /// Listed in the Window menu (false for panels opened only by other panels).
    pub in_window_menu: bool,
    /// A "Not implemented yet." stand-in ([`PanelKind::placeholder`]): the menus
    /// show its Window item greyed.
    pub is_placeholder: bool,
    /// Its values and switches change the project ([`PanelKind::edits_project`]).
    pub edits_project: bool,
    factory: Box<PanelFactory>,
}

impl PanelKind {
    pub fn new(
        title: impl Into<String>,
        factory: impl Fn(&PanelSpawn<'_>) -> Box<dyn Panel> + Send + Sync + 'static,
    ) -> Self {
        PanelKind {
            title: title.into(),
            multi_instance: false,
            in_window_menu: true,
            is_placeholder: false,
            edits_project: false,
            factory: Box::new(factory),
        }
    }

    /// The panel's values and switches change the project (Timeline, Effect
    /// Controls, Properties): while it may only be read, they are drawn
    /// disabled ([`crate::read_only`]).
    pub fn edits_project(mut self) -> Self {
        self.edits_project = true;
        self
    }

    pub fn multi_instance(mut self) -> Self {
        self.multi_instance = true;
        self
    }

    pub fn hidden_from_window_menu(mut self) -> Self {
        self.in_window_menu = false;
        self
    }

    /// A placeholder kind showing "Not implemented yet." (used for workspace panels
    /// whose owning workstream has not registered them yet).
    pub fn placeholder(title: impl Into<String>) -> Self {
        PanelKind {
            is_placeholder: true,
            ..PanelKind::new(title, |_| Box::new(Placeholder))
        }
    }

    pub fn create(&self, spawn: &PanelSpawn<'_>) -> Box<dyn Panel> {
        (self.factory)(spawn)
    }
}

impl std::fmt::Debug for PanelKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PanelKind")
            .field("title", &self.title)
            .field("multi_instance", &self.multi_instance)
            .finish_non_exhaustive()
    }
}

/// What a factory gets when a panel is opened.
pub struct PanelSpawn<'a> {
    pub id: &'a PanelId,
    /// State saved by [`Panel::save_state`] when the layout was stored.
    pub state: Option<&'a serde_json::Value>,
    pub resources: &'a Resources,
}

impl PanelSpawn<'_> {
    /// The instance part of `kind:instance`, if any.
    pub fn instance(&self) -> Option<&str> {
        self.id.instance()
    }
}

/// Requests a panel made during a frame; the workbench applies them afterwards.
#[derive(Debug, Default)]
pub struct PanelRequests {
    pub invocations: Vec<Invocation>,
    pub open: Vec<PanelId>,
    pub close: Vec<PanelId>,
    /// New panels to dock to the right of another one's frame (new, beside).
    pub split: Vec<(PanelId, PanelId)>,
    /// Floating panels whose window should grow by (dx, dy) points.
    pub grow: Vec<(PanelId, [f32; 2])>,
    /// Inside [`PanelContext::one_step`].
    in_step: bool,
}

impl PanelRequests {
    pub fn is_empty(&self) -> bool {
        self.invocations.is_empty()
            && self.open.is_empty()
            && self.close.is_empty()
            && self.split.is_empty()
            && self.grow.is_empty()
    }
}

/// What a panel can see and do during a frame.
pub struct PanelContext<'a> {
    /// The panel being drawn.
    pub panel: &'a PanelId,
    /// English title of its kind.
    pub kind_title: &'a str,
    /// Whether this panel is the active panel of the focused frame (AE's blue box).
    pub focused: bool,
    /// The focused dock panel while drawing the workbench.
    pub focused_panel: Option<&'a PanelId>,
    /// The open project's composed stage (read-only; change it with [`Self::invoke`]).
    pub stage: &'a Stage,
    /// The local user; undo/redo and new commands are attributed to it.
    pub author: &'a AuthorId,
    /// App resources (`Arc<GpuContext>`, `Arc<ViewportTextureRegistry>`, services
    /// other modules inserted …).
    pub resources: &'a Resources,
    /// The shortcuts of the active workspace, for a module's dialogs
    /// ([`crate::DialogHost`]) to show.
    pub keymap: Option<&'a crate::Keymap>,
    requests: &'a mut PanelRequests,
}

/// Why a setting is as it was after the next start.
pub(crate) const SETTINGS_NOT_SAVED: &str = "The settings were not saved: {error}";

/// The notice that settings hold for now only: `error` kept them from being saved.
pub fn settings_not_saved(error: &dyn std::fmt::Display) -> Invocation {
    tracing::warn!("settings not saved: {error}");
    let text = crate::i18n::tr(SETTINGS_NOT_SAVED).replace("{error}", &error.to_string());
    let params = serde_json::json!({ "text": text });
    Invocation::with_params(crate::action::ids::NOTICE, params)
}

impl<'a> PanelContext<'a> {
    pub fn new(
        panel: &'a PanelId,
        kind_title: &'a str,
        stage: &'a Stage,
        author: &'a AuthorId,
        resources: &'a Resources,
        requests: &'a mut PanelRequests,
    ) -> Self {
        PanelContext {
            panel,
            kind_title,
            focused: false,
            focused_panel: None,
            stage,
            author,
            resources,
            keymap: None,
            requests,
        }
    }

    /// Run a command id without parameters after this frame.
    pub fn invoke(&mut self, id: &str) {
        self.requests.invocations.push(Invocation::new(id));
    }

    /// Run a command id with JSON parameters after this frame.
    pub fn invoke_with(&mut self, id: &str, params: serde_json::Value) {
        self.requests
            .invocations
            .push(Invocation::with_params(id, params));
    }

    /// Runs `f`: the commands it asks for are one undo step, however many
    /// layers, keyframes or items they are for (AE: one click, one key, one
    /// Undo). A command that cannot run (a layer somebody just locked) leaves
    /// the others as they are, and Undo takes back those.
    ///
    /// What an action runs ([`crate::Panel::on_action`], a module's handler) is
    /// one step already; a panel that answers a click with several commands
    /// uses this.
    pub fn one_step<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.step(None, None, f)
    }

    /// [`PanelContext::one_step`], called `title` (English) in Edit ▸ Undo and
    /// History instead of what the first command is called.
    pub fn one_step_named<R>(&mut self, title: &str, f: impl FnOnce(&mut Self) -> R) -> R {
        self.step(None, Some(title), f)
    }

    /// Runs `f`, the answer to `action`, as one undo step: the one `action`
    /// belongs to, if any ([`crate::action::step_of`]).
    pub fn one_step_of<R>(&mut self, action: &Invocation, f: impl FnOnce(&mut Self) -> R) -> R {
        self.step(crate::action::step_of(action), None, f)
    }

    fn step<R>(
        &mut self,
        group: Option<bae_model::UndoGroup>,
        title: Option<&str>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let from = self.requests.invocations.len();
        let outer = std::mem::replace(&mut self.requests.in_step, true);
        let done = f(self);
        self.requests.in_step = outer;
        let asked = &mut self.requests.invocations[from..];
        if let Some(title) = title {
            crate::action::name(asked, title);
        }
        // A step inside another is part of it.
        if !outer {
            crate::action::join(asked, group);
        }
        done
    }

    /// Say `text` (translated) in the status bar after this frame: why what
    /// the user just did changed nothing. A click never goes unanswered.
    pub fn notice(&mut self, text: impl Into<String>) {
        self.invoke_with(
            crate::action::ids::NOTICE,
            serde_json::json!({ "text": text.into() }),
        );
    }

    /// Say that a setting changed for now only: `error` kept it from being saved.
    pub fn settings_not_saved(&self, error: &dyn std::fmt::Display) {
        let notice = settings_not_saved(error);
        if let Some(actions) = self.resources.get::<crate::Actions>() {
            actions.send(notice);
        }
    }

    /// Open (or focus) a panel after this frame.
    pub fn open_panel(&mut self, id: impl Into<PanelId>) {
        self.requests.open.push(id.into());
    }

    /// Open a new panel to the right of `beside`, splitting its frame, after
    /// this frame (AE's View > Split with New Locked Viewer).
    pub fn split_open(&mut self, id: impl Into<PanelId>, beside: impl Into<PanelId>) {
        self.requests.split.push((id.into(), beside.into()));
    }

    /// Give this panel `delta` more room (points) by resizing its window, if
    /// it floats; docked, nothing changes (AE's Zoom In and Resize).
    pub fn grow_window(&mut self, delta: egui::Vec2) {
        self.requests
            .grow
            .push((self.panel.clone(), [delta.x, delta.y]));
    }
}

struct Placeholder;

impl Panel for Placeholder {
    fn ui(&mut self, ui: &mut Ui, _cx: &mut PanelContext<'_>) {
        // Short panels (Preview's 52pt strip) stay empty instead of clipping text.
        if ui.available_height() >= 40.0 {
            ui.centered_and_justified(|ui| {
                ui.weak(tr("Not implemented yet."));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counter(u32);

    impl Panel for Counter {
        fn ui(&mut self, _ui: &mut Ui, cx: &mut PanelContext<'_>) {
            self.0 += 1;
            cx.invoke_with("prim.create", serde_json::json!({ "path": "/A" }));
        }

        fn on_action(&mut self, action: &Invocation, _cx: &mut PanelContext<'_>) -> bool {
            action.id == "counter.reset" && {
                self.0 = 0;
                true
            }
        }

        fn save_state(&self) -> Option<serde_json::Value> {
            Some(self.0.into())
        }
    }

    /// A floating panel gives way to a list and to a dialog, not to a notice or to what keeps
    /// clicks from the panels under the dialog.
    #[test]
    fn what_is_open_over_the_panels() {
        use egui::{Area, Id, Order, Popup, Pos2, Rect, vec2};
        let ctx = crate::testing::ctx_with_fonts();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let corner = egui::pos2(100.0, 50.0);
        let shown = |list: bool, dialog: bool| {
            let mut open = Vec::new();
            let mut all = Vec::new();
            // (Nothing, for two passes.)
            for pass in 0..6 {
                let (list, dialog) = (list && pass > 1, dialog && pass > 1);
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    let ctx = ui.ctx();
                    set_modal_open(ctx, dialog);
                    let notice = Area::new(notice_id()).order(Order::Foreground);
                    notice.show(ctx, |ui| ui.label("A plug-in could not be loaded"));
                    Popup::new(Id::new("list"), ctx.clone(), corner, ui.layer_id())
                        .open_memory(Some(egui::SetOpenCommand::Bool(list)))
                        .show(|ui| ui.label("Normal"));
                    if dialog {
                        crate::dialog::window(ctx, Id::new("dialog"), "Dialog", |ui| {
                            ui.label("Name")
                        });
                    }
                    open = open_over_panels(ctx, false);
                });
                output.textures_delta.clear();
                all.extend(open.iter().copied());
            }
            // It was laid out before that, at another place: panels it does not touch went behind
            // the window.
            assert!(all.iter().all(|area| open.contains(area)), "{all:?}");
            open
        };
        assert_eq!(shown(false, false), []);
        let list = shown(true, false);
        assert_eq!(list.len(), 1, "{list:?}");
        assert!(list[0].min.distance(corner) < 5.0 && list[0].height() < 100.0);
        let dialog = shown(false, true);
        assert_eq!(dialog.len(), 1, "{dialog:?}");
        assert!(dialog[0].contains(screen.center()) && dialog[0].height() < 300.0);
    }

    /// The dialog of a floating panel is in the window of that: nothing the main window has to
    /// say then makes the panel give way.
    #[test]
    fn a_floating_panels_own_dialog_is_not_over_the_panels() {
        use egui::{Area, Id, Order};
        let ctx = crate::testing::ctx_with_fonts();
        let mut open = Vec::new();
        for _ in 0..3 {
            let main = |ui: &mut egui::Ui| {
                set_modal_open(ui.ctx(), true);
                let hint = Area::new(Id::new("hint")).order(Order::Foreground);
                hint.show(ui.ctx(), |ui| ui.label("This is the Timeline"));
            };
            crate::testing::pass_with_panel(&ctx, Default::default(), main, |ui| {
                crate::dialog::window(ui.ctx(), Id::new("marker"), "Marker", |ui| {
                    ui.label("Comment")
                });
            });
            let look = |ui: &mut egui::Ui| open = open_over_panels(ui.ctx(), false);
            let mut out = ctx.run_ui(Default::default(), look);
            out.textures_delta.clear();
        }
        assert_eq!(open, []);
    }

    /// What `f` asks for of a panel.
    fn asked(f: impl FnOnce(&mut PanelContext<'_>)) -> Vec<Invocation> {
        let (stage, author) = (Stage::new(), AuthorId::system());
        let (id, resources) = (PanelId::new("a"), Resources::new());
        let mut requests = PanelRequests::default();
        let mut cx = PanelContext::new(&id, "a", &stage, &author, &resources, &mut requests);
        f(&mut cx);
        requests.invocations
    }

    fn step(inv: &Invocation) -> Option<bae_model::UndoGroup> {
        crate::action::step_of(inv)
    }

    #[test]
    fn one_step_joins_what_changes_the_project_and_nothing_else() {
        let one = |cx: &mut PanelContext<'_>| cx.invoke_with("attr.set", serde_json::json!({}));
        // One command is a step anyway.
        assert_eq!(step(&asked(|cx| cx.one_step(one))[0]), None);
        let got = asked(|cx| {
            one(cx);
            cx.one_step_named("Trim", |cx| {
                one(cx);
                cx.notice("said");
                // A step in a step is part of it, by its own name.
                cx.one_step_named("Split", |cx| {
                    one(cx);
                    one(cx);
                });
                let preview = serde_json::json!({ bae_model::PREVIEW: true });
                cx.invoke_with("attr.set", preview);
            });
            cx.one_step(|cx| {
                one(cx);
                one(cx);
            });
        });
        let steps: Vec<_> = got.iter().map(step).collect();
        assert!(steps[1].is_some() && steps[1] == steps[3] && steps[3] == steps[4]);
        assert!(steps[6].is_some() && steps[6] == steps[7] && steps[6] != steps[1]);
        for not in [0, 2, 5] {
            assert_eq!(steps[not], None, "{:?}", got[not]);
        }
        let name = |i: usize| got[i].params.get(bae_model::UNDO_LABEL).cloned();
        assert_eq!(name(1), Some("Trim".into()));
        assert_eq!(name(3), Some("Split".into()));
        assert_eq!([name(2), name(5), name(6)], [None, None, None]);
    }

    /// The menu command a script runs is part of the script's step; text typed
    /// before it was formatted is a step of its own.
    #[test]
    fn a_step_that_is_named_stays() {
        let (script, typed) = (bae_model::UndoGroup::new(), bae_model::UndoGroup::new());
        let menu = crate::action::part_of(Invocation::new("motion.trim_in"), script);
        assert_eq!(step(&menu), Some(script));
        let got = asked(|cx| {
            cx.one_step_of(&menu, |cx| {
                let own = serde_json::json!({ bae_model::UNDO_GROUP: typed });
                cx.invoke_with("text.set_text", own);
                cx.invoke("layer.trim");
            });
        });
        assert_eq!([step(&got[0]), step(&got[1])], [Some(typed), Some(script)]);
        let quit = crate::action::part_of(Invocation::new("app.quit"), script);
        assert_eq!(quit, Invocation::new("app.quit"));
    }

    /// A number typed in a panel and confirmed with Enter does not rename the layer that is
    /// selected there; the next Enter does.
    #[test]
    fn the_enter_that_confirms_a_field_is_not_one_for_the_panel() {
        let ctx = crate::testing::ctx_with_fonts();
        let mut text = String::from("37");
        let mut pass = |events: Vec<egui::Event>, focus: bool| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut state = (false, false);
            let mut out = ctx.run_ui(input, |ui| {
                let field = ui.text_edit_singleline(&mut text);
                if focus {
                    field.request_focus();
                }
                let focused = ui.memory(|m| m.has_focus(field.id));
                state = (focused, panel_key_pressed(ui, egui::Key::Enter));
            });
            out.textures_delta.clear();
            state
        };
        let enter = || {
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        pass(Vec::new(), true);
        assert_eq!(pass(Vec::new(), false), (true, false));
        assert_eq!(pass(enter(), false), (false, false), "confirms the field");
        assert_eq!(pass(Vec::new(), false), (false, false));
        assert_eq!(pass(enter(), false), (false, true), "the panel's");
    }

    #[test]
    fn factory_gets_instance_and_state() {
        let kind = PanelKind::new("Counter", |spawn| {
            let start = spawn.state.and_then(|s| s.as_u64()).unwrap_or(0) as u32;
            assert_eq!(spawn.instance(), Some("b"));
            Box::new(Counter(start))
        })
        .multi_instance();
        let resources = Resources::new();
        let id = PanelId::new("counter:b");
        let state = serde_json::json!(41);
        let mut panel = kind.create(&PanelSpawn {
            id: &id,
            state: Some(&state),
            resources: &resources,
        });
        let stage = Stage::new();
        let author = AuthorId::system();
        let mut requests = PanelRequests::default();
        let ctx = crate::testing::ctx_with_fonts();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut cx =
                PanelContext::new(&id, &kind.title, &stage, &author, &resources, &mut requests);
            assert_eq!(panel.tab(&cx).title, "Counter");
            panel.ui(ui, &mut cx);
            assert!(panel.on_action(&Invocation::new("counter.reset"), &mut cx));
            assert!(!panel.on_action(&Invocation::new("other"), &mut cx));
        });
        out.textures_delta.clear();
        assert_eq!(panel.save_state(), Some(serde_json::json!(0)));
        assert_eq!(requests.invocations.len(), 1);
        assert_eq!(requests.invocations[0].id, "prim.create");
    }
}
