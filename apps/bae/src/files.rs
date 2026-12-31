//! File ▸ New Project / Open Project / Close Project / Save / Save As, and the
//! unsaved-changes question before a project goes away (close, new, open, quit).
//!
//! The flows only talk to the user through [`FileDialogs`]: the shell passes the
//! native dialogs (`shell::dialogs`), tests pass scripted answers and paths, and
//! smoke tests pass [`NoDialogs`] so nothing ever blocks. Shortcuts follow AE:
//! New Project Cmd/Ctrl+Alt+N, Open Cmd/Ctrl+O, Save Cmd/Ctrl+S, Save As
//! Cmd/Ctrl+Shift+S (`bae_ui::presets::ae_keymap`).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bae_interop_ae::aep::Older;
use bae_interop_ae::{AEP_EXTENSION, AEPX_EXTENSION};
use bae_ui::Invocation;
use bae_ui::action::ids;

use crate::document::{AeRefused, Document};
use crate::i18n::tr;
pub use bae_host::files::{
    SHARED_TARGET, is_ae_project, is_bae_project_dir, is_foreign_folder, left_out_text, open_error,
    opens_as_ae, place_for_script, save_error, save_target, with_project_extension,
};

/// The answer to "Save changes before closing?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsavedChoice {
    Save,
    DontSave,
    Cancel,
}

/// The answer to "Some changes may not have reached the shared project".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsentChoice {
    /// Keep them in a project of their own (Save As).
    SaveAs,
    /// Close the project without them.
    DontSave,
    Cancel,
}

/// The question before a shared project goes away when some of its
/// changes may not have reached the shared folder or hub (`{}`: the
/// project).
pub const UNSENT_QUESTION: &str = "Some changes to “{}” may not have reached the shared project. Save them as a separate project before closing?";

/// The question before quitting while a closed link still writes (`{}`: the
/// shared folder or hub project).
pub const WRITING_QUESTION: &str = "BAE is still writing the last changes to the shared project “{}”. If you quit now, they may not arrive.";

/// The question before the project goes away while the render queue renders
/// (`{}`: the composition).
pub const RENDERING_QUESTION: &str = "BAE is still rendering “{}”. If you go on, the render stops. What has been rendered so far is kept.";

/// Go on although the render queue renders.
pub const STOP_RENDERING: &str = "Stop Rendering";

/// Quit although a link is still writing.
pub const QUIT_ANYWAY: &str = "Quit Anyway";

/// The status bar while a save runs: how much of a file full of footage it
/// has copied (`progress`: bytes, of bytes).
pub fn saving_text(progress: Option<(u64, u64)>, phase: u8) -> String {
    match progress {
        Some((copied, total)) if copied > 0 && total > 0 => {
            tr("Saving project: {percent}% of {size}...")
                .replace("{percent}", &(copied * 100 / total).to_string())
                .replace("{size}", &size_text(total))
        }
        // A copy the file server makes itself says nothing until it is done.
        Some((_, total)) => tr("Saving project ({size})...").replace("{size}", &size_text(total)),
        None if phase > 0 => {
            tr("Saving project... ({step}/3)").replace("{step}", &phase.to_string())
        }
        None => tr("Saving project...").to_owned(),
    }
}

fn size_text(bytes: u64) -> String {
    const MB: f64 = 1e6;
    let bytes = bytes as f64;
    match bytes {
        b if b >= 1000.0 * MB => format!("{:.1} GB", b / (1000.0 * MB)),
        b if b >= MB => format!("{:.1} MB", b / MB),
        b => format!("{:.0} KB", (b / 1000.0).ceil()),
    }
}

/// How long a shared project's link gets to finish writing before the
/// project goes away (and, together, every other link before quitting).
pub const LINK_WAIT: Duration = Duration::from_secs(5);

/// The dialogs the file commands need.
pub trait FileDialogs {
    /// Choose a project to open: a `.bae` or `.baez` file, a `.bae` folder of
    /// an earlier version (or the `project.json` inside it), or an After
    /// Effects project (`.aep`). `None` = cancelled.
    fn pick_project(&mut self) -> Option<PathBuf>;
    /// Choose where to save; `name` is the suggested file name, `dir` the folder
    /// to start in. `None` = cancelled.
    fn pick_save_path(&mut self, name: &str, dir: Option<&Path>) -> Option<PathBuf>;
    /// Save As includes a choice of 25.x for the same .aep extension.
    fn pick_save_as(&mut self, name: &str, dir: Option<&Path>) -> Option<(PathBuf, bool)> {
        self.pick_save_path(name, dir).map(|path| (path, false))
    }
    /// Ask whether to save the changes to project `name` before it is closed.
    fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice;
    /// Ask whether to replace the existing project `name` (Save As onto it).
    /// `true` = replace.
    fn confirm_replace(&mut self, name: &str) -> bool;
    /// Whether the save dialog itself already asked before returning an existing
    /// project's path (macOS app bundle: `.bae` is a package there, a file to the
    /// save panel; Linux: about files, every desktop's). Then
    /// [`confirm_replace`](Self::confirm_replace) is not asked again.
    fn save_dialog_confirms_replace(&self) -> bool {
        false
    }
    /// Ask whether to drop the changes and reload the last saved version
    /// (File > Revert). `true` = revert.
    fn confirm_revert(&mut self) -> bool {
        false
    }
    /// Before a shared project goes away (quit, close, open, new): some of
    /// the changes to project `name` may not have reached the shared folder
    /// or hub ([`UNSENT_QUESTION`]).
    fn ask_unsent(&mut self, name: &str) -> UnsentChoice {
        tracing::warn!("{name} has changes that may not be synced and no dialog can ask");
        UnsentChoice::Cancel
    }
    /// Before quitting: a link is still writing the last changes to the
    /// shared place `place` ([`WRITING_QUESTION`]). `true` = quit.
    fn confirm_quit_writing(&mut self, place: &str) -> bool {
        tracing::warn!("{place} is still being written and no dialog can ask");
        false
    }
    /// Before the project goes away (quit, close, open, new) while the render
    /// queue renders `comp` ([`RENDERING_QUESTION`]). `true` = go on.
    fn confirm_stop_rendering(&mut self, comp: &str) -> bool {
        tracing::warn!("{comp} is still being rendered and no dialog can ask");
        false
    }
    /// An AE project cannot have all of the project: save it without what
    /// `refused` lists?
    fn confirm_without(&mut self, _refused: &AeRefused) -> bool {
        false
    }
    /// Whether a question waits for its answer: the command runs again with it.
    fn waits(&self) -> bool {
        false
    }
    /// Whether [`confirm_without`](Self::confirm_without) answers.
    fn asks_without(&self) -> bool {
        false
    }
    /// Scripts need a format warning before the script resumes.
    fn wait_for_ae(&self) -> bool {
        false
    }
    /// Tell the user something failed.
    fn error(&mut self, message: &str);
}

/// Dialogs that never block: pickers are cancelled, unsaved changes are kept
/// (the close is cancelled), errors are logged. Smoke tests and platforms without
/// native dialogs.
#[derive(Debug, Default)]
pub struct NoDialogs;

impl FileDialogs for NoDialogs {
    fn pick_project(&mut self) -> Option<PathBuf> {
        tracing::warn!("no file dialog available; open a project with `bae <path>`");
        None
    }

    fn pick_save_path(&mut self, _name: &str, _dir: Option<&Path>) -> Option<PathBuf> {
        tracing::warn!("no file dialog available; the project was not saved");
        None
    }

    fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice {
        tracing::warn!("{name} has unsaved changes and no dialog can ask about them");
        UnsavedChoice::Cancel
    }

    fn confirm_replace(&mut self, name: &str) -> bool {
        tracing::warn!("{name} exists and no dialog can ask to replace it; not saved");
        false
    }

    fn error(&mut self, message: &str) {
        tracing::error!("{message}");
    }
}

/// One answer of a file command's run, kept in the command's `answers`
/// parameter so the command runs again up to where it stopped.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// A file dialog's path (`None`: cancelled).
    Picked(Option<PathBuf>),
    Picked25(PathBuf),
    Save,
    DontSave,
    Replace,
    Revert,
    SaveAs,
    QuitAnyway,
    StopRendering,
    SaveAnyway,
}

/// The question a run stopped at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Question {
    /// Save changes to the project before closing?
    Unsaved(String),
    /// Replace the existing project of that name?
    Replace(String),
    /// Revert to the last saved version?
    Revert,
    /// Changes to this shared project may not have arrived: Save As?
    Unsent(String),
    /// Quit while a link is still writing to this shared place?
    Writing(String),
    /// Stop the render of this composition?
    Rendering(String),
    /// Save the AE project without what this lists?
    Without(String),
}

/// The parameter that carries a command's [`Answer`]s.
pub const ANSWERS: &str = "answers";

/// The app's file dialogs: the file pickers are `pickers`' (native), every
/// question is an AE-style alert ([`bae_ui::dialog::alert`]). The UI cannot wait
/// for an answer, so a run with no answer yet stops there as if cancelled (no
/// flow changes anything before it asks) and [`Self::alerts`] gives the alert,
/// whose buttons run the command again with the answers so far plus theirs:
/// paths already picked are not asked for again. Errors become OK alerts.
pub struct Asking<'a> {
    pickers: &'a mut dyn FileDialogs,
    replay: std::collections::VecDeque<Answer>,
    answered: Vec<Answer>,
    /// A file dialog was open in this run: what it asks or says comes right after that one.
    had_a_dialog: bool,
    asked: Option<Question>,
    errors: Vec<String>,
}

impl<'a> Asking<'a> {
    /// The dialogs for a run of `inv` (with the answers it carries).
    pub fn new(pickers: &'a mut dyn FileDialogs, inv: &Invocation) -> Self {
        let replay = inv
            .params
            .get(ANSWERS)
            .and_then(|a| serde_json::from_value::<Vec<Answer>>(a.clone()).ok())
            .unwrap_or_default();
        Asking {
            pickers,
            replay: replay.into(),
            answered: Vec::new(),
            had_a_dialog: false,
            asked: None,
            errors: Vec::new(),
        }
    }

    /// The next replayed answer when `matches` it; else the question is
    /// asked (`None`). A replay that no longer fits is dropped.
    fn answer(&mut self, question: Question, matches: impl Fn(&Answer) -> bool) -> Option<Answer> {
        if self.asked.is_some() {
            return None;
        }
        match self.replay.pop_front() {
            Some(answer) if matches(&answer) => {
                self.answered.push(answer.clone());
                Some(answer)
            }
            _ => {
                self.replay.clear();
                self.asked = Some(question);
                None
            }
        }
    }

    fn pick(
        &mut self,
        show: impl FnOnce(&mut dyn FileDialogs) -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        if self.asked.is_some() {
            return None;
        }
        let path = match self.replay.pop_front() {
            Some(Answer::Picked(path)) => path,
            _ => {
                self.replay.clear();
                self.had_a_dialog = true;
                show(&mut *self.pickers)
            }
        };
        self.answered.push(Answer::Picked(path.clone()));
        path
    }

    /// What to show after the run: an alert per error, then the question with
    /// the command again for each button that goes on (Cancel: nothing).
    pub fn alerts(self, inv: &Invocation) -> Vec<crate::ui::PendingAlert> {
        use bae_ui::dialog::{Alert, AlertButton, AlertKind};
        let mut out: Vec<crate::ui::PendingAlert> = self
            .errors
            .iter()
            .map(|message| {
                let alert = Alert::ok(AlertKind::Error, message.as_str());
                crate::ui::PendingAlert::new(alert.read_first(self.had_a_dialog))
            })
            .collect();
        let Some(question) = self.asked else {
            return out;
        };
        let cancel = || AlertButton::new(tr("Cancel")).cancel();
        let (message, buttons, answers) = match &question {
            Question::Unsaved(name) => (
                tr("Save changes to “{}” before closing?").replace("{}", name),
                vec![
                    AlertButton::new(tr("Save")).key('S').default(),
                    AlertButton::new(tr("Don't Save")).key('D'),
                    cancel(),
                ],
                vec![Some(Answer::Save), Some(Answer::DontSave), None],
            ),
            Question::Replace(name) => (
                format!(
                    "{}\n\n{}",
                    tr("“{}” already exists. Do you want to replace it?").replace("{}", name),
                    tr("The existing project is replaced. This cannot be undone.")
                ),
                vec![AlertButton::new(tr("Replace")).key('R'), cancel().default()],
                vec![Some(Answer::Replace), None],
            ),
            Question::Revert => (
                tr("Revert the project to the last saved version? All changes will be lost.")
                    .to_owned(),
                vec![AlertButton::new(tr("Revert")).key('R').default(), cancel()],
                vec![Some(Answer::Revert), None],
            ),
            Question::Unsent(name) => (
                tr(UNSENT_QUESTION).replace("{}", name),
                vec![
                    AlertButton::new(tr("Save As...")).key('S').default(),
                    AlertButton::new(tr("Don't Save")).key('D'),
                    cancel(),
                ],
                vec![Some(Answer::SaveAs), Some(Answer::DontSave), None],
            ),
            Question::Writing(place) => (
                tr(WRITING_QUESTION).replace("{}", place),
                vec![
                    AlertButton::new(tr(QUIT_ANYWAY)).key('Q'),
                    cancel().default(),
                ],
                vec![Some(Answer::QuitAnyway), None],
            ),
            Question::Rendering(comp) => (
                tr(RENDERING_QUESTION).replace("{}", comp),
                vec![AlertButton::new(tr(STOP_RENDERING)), cancel().default()],
                vec![Some(Answer::StopRendering), None],
            ),
            Question::Without(what) => (
                what.clone(),
                vec![
                    AlertButton::new(tr("Save Anyway")).key('A'),
                    cancel().default(),
                ],
                vec![Some(Answer::SaveAnyway), None],
            ),
        };
        let then = answers
            .into_iter()
            .map(|answer| {
                let mut answered = self.answered.clone();
                let Some(answer) = answer else {
                    // The script that asked for the other project goes on.
                    let script = inv.params.get("script_window")?.as_u64()?;
                    let saves = inv.id == ids::SAVE;
                    return (!saves).then(|| bae_ui_motion::script_services::keep_project(script));
                };
                answered.push(answer);
                let mut again = inv.clone();
                if !again.params.is_object() {
                    again.params = serde_json::json!({});
                }
                again.params[ANSWERS] = serde_json::to_value(answered).unwrap();
                Some(again)
            })
            .collect();
        let alert = Alert::new(AlertKind::Warning, message, buttons);
        let alert = alert.read_first(self.had_a_dialog);
        out.push(crate::ui::PendingAlert { alert, then });
        out
    }
}

impl FileDialogs for Asking<'_> {
    fn waits(&self) -> bool {
        self.asked.is_some()
    }
    fn pick_project(&mut self) -> Option<PathBuf> {
        self.pick(|d| d.pick_project())
    }

    fn pick_save_path(&mut self, name: &str, dir: Option<&Path>) -> Option<PathBuf> {
        self.pick(|d| d.pick_save_path(name, dir))
    }

    fn pick_save_as(&mut self, name: &str, dir: Option<&Path>) -> Option<(PathBuf, bool)> {
        if self.asked.is_some() {
            return None;
        }
        let picked = match self.replay.pop_front() {
            Some(Answer::Picked25(path)) => Some((path, true)),
            Some(Answer::Picked(path)) => path.map(|p| (p, false)),
            _ => {
                self.replay.clear();
                self.had_a_dialog = true;
                self.pickers.pick_save_as(name, dir)
            }
        };
        self.answered.push(match &picked {
            Some((path, true)) => Answer::Picked25(path.clone()),
            _ => Answer::Picked(picked.as_ref().map(|(p, _)| p.clone())),
        });
        picked
    }

    fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice {
        let question = Question::Unsaved(name.to_owned());
        match self.answer(question, |a| matches!(a, Answer::Save | Answer::DontSave)) {
            Some(Answer::Save) => UnsavedChoice::Save,
            Some(_) => UnsavedChoice::DontSave,
            None => UnsavedChoice::Cancel,
        }
    }

    fn confirm_replace(&mut self, name: &str) -> bool {
        let question = Question::Replace(name.to_owned());
        self.answer(question, |a| *a == Answer::Replace).is_some()
    }

    fn save_dialog_confirms_replace(&self) -> bool {
        self.pickers.save_dialog_confirms_replace()
    }

    fn confirm_revert(&mut self) -> bool {
        self.answer(Question::Revert, |a| *a == Answer::Revert)
            .is_some()
    }

    fn ask_unsent(&mut self, name: &str) -> UnsentChoice {
        let question = Question::Unsent(name.to_owned());
        match self.answer(question, |a| matches!(a, Answer::SaveAs | Answer::DontSave)) {
            Some(Answer::SaveAs) => UnsentChoice::SaveAs,
            Some(_) => UnsentChoice::DontSave,
            None => UnsentChoice::Cancel,
        }
    }

    fn confirm_quit_writing(&mut self, place: &str) -> bool {
        let question = Question::Writing(place.to_owned());
        self.answer(question, |a| *a == Answer::QuitAnyway)
            .is_some()
    }

    fn confirm_stop_rendering(&mut self, comp: &str) -> bool {
        let question = Question::Rendering(comp.to_owned());
        self.answer(question, |a| *a == Answer::StopRendering)
            .is_some()
    }

    fn asks_without(&self) -> bool {
        true
    }

    fn confirm_without(&mut self, refused: &AeRefused) -> bool {
        let question = Question::Without(refused.question());
        self.answer(question, |a| *a == Answer::SaveAnyway)
            .is_some()
    }

    fn error(&mut self, message: &str) {
        tracing::error!("{message}");
        self.errors.push(message.to_owned());
    }
}

/// What a file command did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOutcome {
    /// Another project is open now (new, open, close): the shell resets the
    /// session state that belonged to the old one.
    Replaced,
    /// Open Project: the unsaved changes were dealt with (AE asks before it
    /// reads); the shell reads the project on a worker ([`read_project`])
    /// and opens it when ready. One that does not open leaves the open
    /// project as it is.
    Read(PathBuf),
    /// The project was written.
    Saved,
    /// The project is being written on another thread
    /// ([`Document::poll_save`] tells how it went). A command that asked to
    /// save first (close, open, quit) has done nothing else yet: it runs again
    /// once the project is saved.
    Saving,
    /// The user cancelled a dialog or the unsaved-changes question.
    Cancelled,
    /// It failed; the error was reported through [`FileDialogs::error`].
    Failed,
}

/// Whether `id` is one of the file commands [`run`] handles.
pub fn is_file_command(id: &str) -> bool {
    matches!(
        id,
        ids::NEW_PROJECT
            | ids::OPEN_PROJECT
            | ids::CLOSE_PROJECT
            | ids::SAVE
            | ids::SAVE_AS
            | ids::SAVE_A_COPY
            | ids::INCREMENT_AND_SAVE
            | ids::REVERT
    )
}

/// Commands that must see every edit made before them: the file commands (a
/// save must contain the value just typed) and Quit (the unsaved-changes question
/// must know about it).
pub fn waits_for_edits(id: &str) -> bool {
    is_file_command(id) || id == ids::QUIT
}

/// Holds file commands and Quit back until the edits before them are in the
/// project.
///
/// Two orderings would otherwise lose the last edit (the timeline shows it, the
/// saved file does not):
///
/// * In one UI frame, shortcuts are read before the panels draw, so typing a
///   value, Enter and Cmd/Ctrl+S in quick succession yields `[file.save,
///   attr.set_at]`. The gate runs the batch's other commands first. (macOS menu
///   clicks and key equivalents are queued behind the last frame's edits too.)
/// * Cmd/Ctrl+S while a value field is still being edited: the field commits
///   only when it loses focus (Enter or a click elsewhere, AE's rule). The shell
///   then ends the edit ([`Admitted::stop_editing`]), draws one more frame — in
///   which the field commits — and only then runs the held commands.
#[derive(Debug, Default)]
pub struct CommitGate {
    held: Vec<Invocation>,
    /// UI pass counter value when the shell was asked to end the edit; the held
    /// commands run after a later pass.
    after_pass: Option<u64>,
}

/// What [`CommitGate::admit`] lets through.
#[derive(Debug, Default, PartialEq)]
pub struct Admitted {
    /// Run these now, in order.
    pub run: Vec<Invocation>,
    /// End the text edit in progress and draw another frame.
    pub stop_editing: bool,
}

impl CommitGate {
    /// Take a batch of invocations collected since the last call. `editing`: a
    /// widget has keyboard focus (a value is being typed); `pass`: how many UI
    /// frames have run so far.
    pub fn admit(&mut self, batch: Vec<Invocation>, editing: bool, pass: u64) -> Admitted {
        let (held, mut run): (Vec<_>, Vec<_>) =
            batch.into_iter().partition(|inv| waits_for_edits(&inv.id));
        self.held.extend(held);
        let mut stop_editing = false;
        if !self.held.is_empty() {
            match self.after_pass {
                // The frame that commits the edit has not run yet.
                Some(asked) if pass <= asked => {}
                None if editing => {
                    self.after_pass = Some(pass);
                    stop_editing = true;
                }
                _ => {
                    self.after_pass = None;
                    run.append(&mut self.held);
                }
            }
        }
        Admitted { run, stop_editing }
    }

    /// Commands are held for a frame.
    pub fn is_waiting(&self) -> bool {
        !self.held.is_empty()
    }

    /// Let the held commands go without waiting for the frame (the window did
    /// not redraw in time, e.g. while minimized).
    pub fn release(&mut self) -> Vec<Invocation> {
        self.after_pass = None;
        std::mem::take(&mut self.held)
    }
}

/// Run a file command (see [`is_file_command`]); `None` for other ids.
/// `file.open_project` opens `{"path": …}` without a dialog when given.
pub fn run(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    inv: &Invocation,
    new_template: Option<&Path>,
) -> Option<FileOutcome> {
    // (`{"template": …}`: that one, whatever the preferences say.)
    let given = inv.params.get("template").and_then(|t| t.as_str());
    let new_template = given.map(Path::new).or(new_template);
    Some(match inv.id.as_str() {
        ids::NEW_PROJECT | ids::CLOSE_PROJECT => {
            if inv.id == ids::NEW_PROJECT
                && let Some(path) = new_template
            {
                match Document::load_template(path) {
                    Ok(opened) => {
                        match discard(doc, dialogs) {
                            Discard::Go => {}
                            stopped => return Some(stopped.outcome()),
                        }
                        doc.replace(opened);
                        return Some(FileOutcome::Replaced);
                    }
                    // A missing or broken template still gives a new project:
                    // a blank one, after saying why.
                    Err(error) => dialogs.error(&format!(
                        "{}\n\n{}",
                        tr("The project template could not be opened. A blank project is created instead."),
                        crate::file_error::describe_open(path, &error)
                    )),
                }
            }
            // AE: Close Project leaves an empty untitled project. A script's
            // `project.close(CloseOptions…)` discards or saves without asking.
            match inv.params.get("changes").and_then(|c| c.as_str()) {
                Some("discard") => doc.give_up_changes(true),
                Some("save") if doc.is_dirty() => {
                    let (saved, _, errors) = unasked(doc, dialogs, save);
                    errors.iter().for_each(|e| dialogs.error(e));
                    match saved {
                        FileOutcome::Saved => {}
                        FileOutcome::Saving => return Some(FileOutcome::Saving),
                        _ => return Some(FileOutcome::Cancelled),
                    }
                }
                Some("save") => {}
                _ => match discard(doc, dialogs) {
                    Discard::Go => {}
                    stopped => return Some(stopped.outcome()),
                },
            }
            doc.new_project();
            FileOutcome::Replaced
        }
        ids::OPEN_PROJECT => {
            let path = inv
                .params
                .get("path")
                .and_then(|p| p.as_str())
                .map(PathBuf::from);
            open(doc, dialogs, path)
        }
        ids::SAVE => save(doc, dialogs),
        ids::SAVE_AS => save_as(doc, dialogs),
        ids::SAVE_A_COPY => {
            let copy = match inv.params.get("for") {
                None => CopyFor::Any,
                Some(what) => CopyFor::named(what.as_str()?)?,
            };
            save_a_copy(doc, dialogs, copy)
        }
        ids::INCREMENT_AND_SAVE => increment_and_save(doc, dialogs),
        ids::REVERT => revert(doc, dialogs),
        _ => return None,
    })
}

/// Whether the open project may go away ([`discard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discard {
    /// Saved, or its changes given up.
    Go,
    /// It stays open.
    Stay,
    /// It is being saved: ask again when it is.
    Saving,
}

impl Discard {
    fn outcome(self) -> FileOutcome {
        match self {
            Discard::Saving => FileOutcome::Saving,
            _ => FileOutcome::Cancelled,
        }
    }

    fn after(save: FileOutcome) -> Self {
        match save {
            FileOutcome::Saved => Discard::Go,
            FileOutcome::Saving => Discard::Saving,
            _ => Discard::Stay,
        }
    }
}

/// [`discard`]: `true` = go ahead.
#[cfg(test)]
pub fn confirm_discard(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> bool {
    discard(doc, dialogs) == Discard::Go
}

/// Before the open project goes away (close, new, open, quit): when it has
/// unsaved changes, ask Save / Don't Save / Cancel. A `.bae` folder or a
/// project on a hub is asked about what may not have reached the others
/// instead ([`confirm_unsent`]).
pub fn discard(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> Discard {
    if doc.is_saving() {
        // Save, then Quit right away: what is being saved is not asked about.
        return Discard::Saving;
    }
    doc.give_up_changes(false);
    if let Some(answer) = confirm_unsent(doc, dialogs) {
        return answer;
    }
    if !doc.is_dirty() {
        // With others there edits reach the file of a `.baez` without a save;
        // new footage only with one, which copies it in.
        if doc.has_new_footage() && save(doc, dialogs) == FileOutcome::Saving {
            return Discard::Saving;
        }
        return Discard::Go;
    }
    match dialogs.ask_unsaved(&doc.display_name()) {
        UnsavedChoice::Save => Discard::after(save(doc, dialogs)),
        UnsavedChoice::DontSave => {
            doc.give_up_changes(true);
            Discard::Go
        }
        UnsavedChoice::Cancel => Discard::Stay,
    }
}

/// Before a shared project goes away (spec 7.7): its link closes now and
/// gets up to [`LINK_WAIT`] to finish writing, so the changes that may not
/// have arrived are known while the project can still be kept (the
/// document resumes the link if it stays: [`Document::resume_link`]). Those
/// changes are all a shared project's unsaved changes; when there are any,
/// or the link is still writing them, ask Save As (a project of their own,
/// not shared) / Don't Save / Cancel. The same for a project whose link is
/// still closing (Stop Sharing just before). `None`: neither, ask about
/// unsaved changes as usual. That is also how a project that is one file is
/// asked about: what did not reach the others can be saved into the file,
/// which they read.
fn confirm_unsent(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> Option<Discard> {
    if doc.is_private() && !doc.own_link_closing() {
        // Nobody else is there: what is not in the file is unsaved, wherever
        // the link has it.
        return None;
    }
    let shared = doc.sharing().is_some();
    if !shared && !doc.own_link_closing() {
        return None;
    }
    doc.pause_link();
    doc.wait_own_link(Instant::now() + LINK_WAIT);
    if !doc.own_link_closing() && !(shared && doc.is_dirty()) {
        // Everything arrived; or not shared any more and its link done:
        // unsaved changes (a link that failed to close leaves some) are
        // asked about as usual.
        return None;
    }
    if doc.is_file() {
        if doc.own_link_closing() {
            doc.count_unsent_as_unsaved();
        }
        return None;
    }
    Some(match dialogs.ask_unsent(&doc.display_name()) {
        UnsentChoice::SaveAs => Discard::after(save_as(doc, dialogs)),
        UnsentChoice::DontSave => {
            doc.give_up_changes(true);
            Discard::Go
        }
        UnsentChoice::Cancel => Discard::Stay,
    })
}

/// Before quitting: the shared project's link closes ([`confirm_unsent`])
/// and every link still closing in the background gets up to [`LINK_WAIT`],
/// one deadline for all of them, before anything is asked.
pub fn wait_for_links(doc: &mut Document) {
    doc.pause_link();
    let deadline = Instant::now() + LINK_WAIT;
    doc.wait_own_link(deadline);
    doc.wait_other_links(deadline);
}

/// Before quitting, after the project's own questions: a link of another
/// project (or of this one before it was saved) still writing in the
/// background is asked about: Quit Anyway / Cancel. `true` = quit.
pub fn confirm_links_done(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> bool {
    doc.wait_other_links(Instant::now() + LINK_WAIT);
    match doc.others_closing().first() {
        Some(place) => dialogs.confirm_quit_writing(place),
        None => true,
    }
}

/// Open a project (asking for it when `path` is `None`): the unsaved-changes
/// question, then [`FileOutcome::Read`].
pub fn open(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    path: Option<PathBuf>,
) -> FileOutcome {
    if doc.is_saving() {
        return FileOutcome::Saving;
    }
    let Some(path) = path.or_else(|| dialogs.pick_project()) else {
        return FileOutcome::Cancelled;
    };
    match discard(doc, dialogs) {
        Discard::Go => FileOutcome::Read(path),
        stopped => stopped.outcome(),
    }
}

/// Reads the project Open Project chose ([`FileOutcome::Read`]): a BAE one,
/// or an After Effects one with the report of what it could not bring over.
pub fn read_project(
    path: &Path,
    effects: bae_interop_ae::EffectLookup<'_>,
) -> anyhow::Result<(bae_package::OpenedProject, Option<crate::document::AeRead>)> {
    if opens_as_ae(path) {
        let (opened, report) = Document::load_ae(path, effects)?;
        Ok((opened, Some(report)))
    } else {
        Ok((Document::load(path)?, None))
    }
}

pub fn template_path(prefs: &bae_prefs::Preferences) -> Option<&Path> {
    let path = prefs.str("project.project_template");
    (prefs.bool("project.new_project_loads_template") && !path.is_empty()).then(|| Path::new(path))
}

/// The dialogs of a save nobody is asked about (a script's, an agent's): what
/// an AE project cannot have is left out and said afterwards; errors go to who
/// wanted the save.
struct Unasked<'a> {
    dialogs: &'a mut dyn FileDialogs,
    refused: Option<AeRefused>,
    errors: Vec<String>,
}

impl FileDialogs for Unasked<'_> {
    fn waits(&self) -> bool {
        self.dialogs.waits()
    }
    fn pick_project(&mut self) -> Option<PathBuf> {
        self.dialogs.pick_project()
    }
    fn pick_save_path(&mut self, name: &str, dir: Option<&Path>) -> Option<PathBuf> {
        self.dialogs.pick_save_path(name, dir)
    }
    fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice {
        self.dialogs.ask_unsaved(name)
    }
    fn confirm_replace(&mut self, name: &str) -> bool {
        self.dialogs.confirm_replace(name)
    }
    fn save_dialog_confirms_replace(&self) -> bool {
        self.dialogs.save_dialog_confirms_replace()
    }
    fn asks_without(&self) -> bool {
        true
    }
    fn confirm_without(&mut self, refused: &AeRefused) -> bool {
        self.refused = Some(refused.clone());
        true
    }
    fn wait_for_ae(&self) -> bool {
        true
    }
    fn error(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }
}

/// Runs `save` without asking what an AE project may lack. Returns what the
/// file lacks (also told in the status bar) and the errors.
fn unasked(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    save: impl FnOnce(&mut Document, &mut dyn FileDialogs) -> FileOutcome,
) -> (FileOutcome, Vec<String>, Vec<String>) {
    let before = doc.save_notes().len();
    let mut dialogs = Unasked {
        dialogs,
        refused: None,
        errors: Vec::new(),
    };
    let outcome = save(doc, &mut dialogs);
    let mut lacks = doc.save_notes().get(before..).unwrap_or_default().to_vec();
    if outcome == FileOutcome::Saved
        && let Some(refused) = &dialogs.refused
    {
        lacks.insert(0, refused.left_out(true));
        doc.add_save_note(refused.left_out(false).replace('\n', "  "));
    }
    (outcome, lacks, dialogs.errors)
}

/// Why a script's save without a file does not save a project that has none.
/// `converted`: it is of that older After Effects.
pub fn no_file(converted: Option<&str>) -> String {
    let name_one = "name one, as in app.project.save(new File(path))";
    match converted {
        Some(version) => format!(
            "the project was opened from a file of After Effects {version} and is converted now; as in After Effects, it has no file of its own yet: {name_one}"
        ),
        None => format!("the project has no file yet: {name_one}"),
    }
}

/// The save of a script or an agent, to `target` or where the project is.
/// `picks`: the user is there to say where an untitled project goes. The text
/// is for who wanted it: what the file lacks, empty if nothing, or why it was
/// not saved.
pub fn save_for_script(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    target: Option<&Path>,
    picks: bool,
) -> (FileOutcome, String) {
    if target.is_none() && doc.save_destination().is_none() && !picks {
        return (FileOutcome::Failed, no_file(doc.converted()));
    }
    let (mut outcome, mut lacks, mut errors) = unasked(doc, dialogs, |doc, dialogs| match target {
        None => save(doc, dialogs),
        // Into another project's folder.
        Some(target) if save_target(target) != target => FileOutcome::Failed,
        // An existing file is replaced without asking (AE's
        // `Project.save(file)`).
        Some(target) => save_picked(doc, dialogs, target.to_owned(), true),
    });
    if outcome == FileOutcome::Saving {
        // The script goes on once the file is there.
        let saved = std::iter::from_fn(|| doc.wait_save()).last();
        outcome = match saved.map(|done| (done.result, done.target)) {
            Some((Ok(()), _)) => FileOutcome::Saved,
            Some((Err(error), target)) => {
                errors.push(save_error(&target, &error));
                FileOutcome::Failed
            }
            None => FileOutcome::Failed,
        };
    }
    // Footage that is not there now is not in a file that carries it.
    if outcome == FileOutcome::Saved
        && let Some(left_out) = doc.take_left_out()
    {
        let text = left_out_text(doc.location().unwrap_or(Path::new("")), &left_out);
        doc.add_save_note(text.replace('\n', "  "));
        lacks.push(text);
    }
    let text = match outcome {
        FileOutcome::Saved => lacks.join("\n"),
        FileOutcome::Cancelled => "save cancelled".to_owned(),
        _ if errors.is_empty() => "could not save the project".to_owned(),
        _ => errors.join("\n"),
    };
    (outcome, text)
}

/// Save to the current location; an untitled project asks where (Save As).
pub fn save(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> FileOutcome {
    let Some(location) = doc.save_destination().map(Path::to_owned) else {
        return save_as(doc, dialogs);
    };
    saved_to(doc, dialogs, &location, Document::save)
}

/// A save was begun: written already, or by another thread.
fn written(doc: &Document) -> FileOutcome {
    if doc.is_saving() {
        FileOutcome::Saving
    } else {
        FileOutcome::Saved
    }
}

/// What of that which is there already where a project goes needs no question any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// All of it: the save dialog has asked, or nobody wants to be asked.
    All,
    /// BAE's own files: every system's save dialog has asked about those.
    OwnFiles,
    /// Nothing: no dialog knew the name.
    Nothing,
}

impl Asked {
    /// What the save dialog that gave the name `given` has asked about, for what goes to `picked`.
    fn by(dialogs: &dyn FileDialogs, given: &Path, picked: &Path) -> Self {
        // It asked about the name it gave. One that only gets its extension here may be another
        // project's. ("Film.BAE" is "Film.bae" to most disks of macOS and Windows.)
        if picked != given && !crate::document::same_path(picked, given) {
            return Self::Nothing;
        }
        // (One of a Linux desktop goes into a folder, and never asks about it.)
        let is_passed_over = cfg!(target_os = "linux") && picked.is_dir();
        match dialogs.save_dialog_confirms_replace() && !is_passed_over {
            true => Self::All,
            false => Self::OwnFiles,
        }
    }

    /// Whether there is a file at `path` that nobody has asked about yet.
    fn leaves(self, path: &Path) -> bool {
        let is_unasked = match self {
            Self::All => false,
            Self::OwnFiles => is_ae_project(path),
            Self::Nothing => true,
        };
        is_unasked && path.exists() && !path.is_dir()
    }
}

/// `chosen` in a save dialog that offered the name `offered`, as the user typed it. The one of a
/// Linux desktop marks only what is before the extension, and the extension stays behind what is
/// typed over that: "Film.bae" became "Film.bae.bae", and "Film.aep" a project of BAE's. `kinds`:
/// the extensions that there are to choose from.
pub(crate) fn as_typed(offered: &str, chosen: PathBuf, kinds: &[&str]) -> PathBuf {
    let own = Path::new(offered).extension();
    let is_whole = |name: &Path| {
        let is = |kind: &OsStr| {
            name.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(kind))
        };
        own.is_some_and(is) || kinds.iter().any(|kind| is(OsStr::new(kind)))
    };
    let typed = |name: &Path| {
        let first = is_whole(name).then(|| name.with_extension(""));
        first.filter(|first| is_whole(first))
    };
    match typed(&chosen) {
        // (Not if the project is called that.)
        Some(first) if cfg!(target_os = "linux") && typed(Path::new(offered)).is_none() => first,
        _ => chosen,
    }
}

/// What the save dialogs for projects have to choose from.
const PROJECT_KINDS: [&str; 4] = ["bae", "baez", AEP_EXTENSION, AEPX_EXTENSION];

/// [`with_project_extension`], but a name without one is for the same kind of project as the
/// `offered` one, the open project's: KDE's dialog may leave a name as it was typed, and does not
/// tell which kind was chosen in it. A project of After Effects silently became one of BAE's.
fn with_extension_like(offered: &str, picked: PathBuf) -> PathBuf {
    let known = with_project_extension(picked.clone());
    let had_none = known.as_os_str().len() > picked.as_os_str().len();
    let is_offered = |kind: &&str| bae_interop_ae::has_extension(Path::new(offered), kind);
    let kinds = [AEP_EXTENSION, AEPX_EXTENSION, "baez"];
    match kinds.into_iter().find(is_offered) {
        Some(kind) if had_none => {
            let mut name = picked.into_os_string();
            name.push(".");
            name.push(kind);
            name.into()
        }
        _ => known,
    }
}

/// Ask where to save: a project file, or an AE project.
pub fn save_as(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> FileOutcome {
    let (name, dir) = doc.save_name();
    let Some((given, as_25)) = dialogs.pick_save_as(&name, dir) else {
        return FileOutcome::Cancelled;
    };
    let picked = as_typed(&name, given.clone(), &PROJECT_KINDS);
    let picked = with_extension_like(&name, picked);
    let asked = Asked::by(dialogs, &given, &picked);
    save_picked_as(doc, dialogs, picked, asked, as_25)
}

pub(crate) fn save_picked(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    picked: PathBuf,
    native_confirmed: bool,
) -> FileOutcome {
    let asked = match native_confirmed {
        true => Asked::All,
        false => Asked::OwnFiles,
    };
    save_picked_as(doc, dialogs, picked, asked, false)
}

fn save_picked_as(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    picked: PathBuf,
    asked: Asked,
    as_25: bool,
) -> FileOutcome {
    let location = doc.location().map(Path::to_owned);
    let picked = with_project_extension(picked);
    // Issue #126: a path inside an existing `.bae` project folder (Windows save
    // dialogs walk into such folders) means that project — never a project
    // nested in another.
    let path = save_target(&picked);
    let is_open_project = location
        .as_deref()
        .is_some_and(|l| crate::document::same_path(l, &path));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // Somebody has the project there open: another one must not take its
    // place under them.
    if !is_bae_project_dir(&path) && !is_open_project && crate::collab::others_edit(&path) {
        dialogs.error(&format!(
            "{}\n\n{}",
            tr("Could not save the project."),
            tr(SHARED_TARGET).replace("{file}", &path.display().to_string())
        ));
        return FileOutcome::Failed;
    }
    // (A dialog that goes into the project's folder by itself gives the project's name again.
    // Another one was to be a new project, which cannot be there.)
    let is_new_name =
        cfg!(target_os = "linux") && path != picked && picked.file_name() != path.file_name();
    let is_asked = match is_open_project {
        true => !is_new_name,
        false => !asked.leaves(&path),
    };
    if !is_asked && !dialogs.confirm_replace(&name) {
        return FileOutcome::Cancelled;
    }
    if is_bae_project_dir(&path) && !is_open_project {
        // #737 D: a shared folder keeps everyone's edits and versions since
        // its last save in `updates/`; replacing it would delete them. Not
        // even when the save panel or a script already said "replace".
        if crate::collab::was_shared(&path) {
            dialogs.error(&format!(
                "{}\n\n{}",
                tr("Could not save the project."),
                tr(SHARED_TARGET).replace("{file}", &path.display().to_string())
            ));
            return FileOutcome::Failed;
        }
        let native_asked = path == picked && asked == Asked::All;
        if !native_asked && !dialogs.confirm_replace(&name) {
            return FileOutcome::Cancelled;
        }
        saved_to(doc, dialogs, &path, |doc| doc.save_as_replacing(&path))
    } else if is_foreign_folder(&path) {
        dialogs.error(&format!(
            "{}\n\n{}",
            tr("Could not save the project."),
            tr("“{file}” is a folder but not a BAE project. Choose another name.")
                .replace("{file}", &path.display().to_string())
        ));
        FileOutcome::Failed
    } else {
        saved_to(doc, dialogs, &path, |doc| {
            if as_25 && is_ae_project(&path) {
                doc.save_as_25(&path)
            } else {
                doc.save_as(&path)
            }
        })
    }
}

/// What a copy of the project is for (Save As ▸ Save a Copy …).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFor {
    /// Save a Copy: whichever kind of project the name asks for, BAE's at first.
    Any,
    /// Save a Copy As XML: a project of After Effects as text (`.aepx`).
    Xml,
    /// Save a Copy As 25.x and so on.
    Older(Older),
}

impl CopyFor {
    /// The one the command's `for` names; `None`: there is no such.
    fn named(name: &str) -> Option<Self> {
        match name {
            "xml" => Some(Self::Xml),
            version => Older::named(version).map(Self::Older),
        }
    }

    /// The name offered for the copy of the project called `name`.
    fn name(self, name: &str) -> String {
        let stem = Path::new(name).file_stem().unwrap_or_default();
        let stem = format!("{} {}", stem.to_string_lossy(), tr("copy"));
        match self {
            Self::Any => format!("{stem}.bae"),
            Self::Xml => format!("{stem}.{AEPX_EXTENSION}"),
            Self::Older(older) => format!("{stem} {}.{AEP_EXTENSION}", older.name()),
        }
    }

    /// Where the copy goes when the user named `picked`.
    fn target(self, picked: PathBuf) -> PathBuf {
        // (`with_extension` would take ".x" for the name's own.)
        let with = |ext| PathBuf::from(format!("{}.{ext}", picked.display()));
        match self {
            Self::Any => save_target(&with_project_extension(picked)),
            Self::Xml if bae_interop_ae::has_extension(&picked, AEPX_EXTENSION) => picked,
            Self::Xml => with(AEPX_EXTENSION),
            Self::Older(_) if is_ae_project(&picked) => picked,
            Self::Older(_) => with(AEP_EXTENSION),
        }
    }
}

/// Save a Copy: ask for a location and write the project there; the open
/// project keeps its location and its unsaved state (AE).
pub fn save_a_copy(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    copy: CopyFor,
) -> FileOutcome {
    let location = doc.location().map(Path::to_owned);
    let (name, dir) = doc.save_name();
    let name = copy.name(&name);
    let Some(given) = dialogs.pick_save_path(&name, dir) else {
        return FileOutcome::Cancelled;
    };
    let path = copy.target(as_typed(&name, given.clone(), &PROJECT_KINDS));
    let is_open_project = location
        .as_deref()
        .is_some_and(|l| crate::document::same_path(l, &path));
    // A copy never replaces the open project, one in a folder, nor takes
    // the place of a `.baez` others edit. (The user may have told the dialog to
    // replace it, so this says what is in the way.)
    let refused = if is_open_project {
        Some(tr("“{file}” is the open project. Choose another name."))
    } else if is_foreign_folder(&path) {
        Some(tr(
            "“{file}” is a folder but not a BAE project. Choose another name.",
        ))
    } else if is_bae_project_dir(&path) {
        Some(tr("“{file}” already exists. Choose another name."))
    } else if crate::collab::others_edit(&path) {
        Some(tr(SHARED_TARGET))
    } else {
        None
    };
    if let Some(why) = refused {
        dialogs.error(&format!(
            "{}\n\n{}",
            tr("Could not save the project."),
            why.replace("{file}", &path.display().to_string())
        ));
        return FileOutcome::Failed;
    }
    if Asked::by(dialogs, &given, &path).leaves(&path) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if !dialogs.confirm_replace(&name) {
            return FileOutcome::Cancelled;
        }
    }
    // (Without this, one that is there by the time the copy is written is left alone.)
    let replaces = is_ae_project(&path) && path.exists();
    saved_to(doc, dialogs, &path, |doc| match copy {
        CopyFor::Older(older) if replaces => doc.save_ae_copy_over(&path, Some(older)),
        _ if replaces => doc.save_ae_copy_over(&path, None),
        CopyFor::Older(older) => doc.save_older_copy(&path, older),
        CopyFor::Any | CopyFor::Xml => doc.save_a_copy(&path),
    })
}

/// Increment and Save (AE): save next to the project under its name with the
/// next number (“Project 2.bae”, then “Project 3.bae”) and go on working in
/// that file. An untitled project asks where first (Save As).
pub fn increment_and_save(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> FileOutcome {
    let Some(location) = doc.location().map(Path::to_owned) else {
        return save_as(doc, dialogs);
    };
    let path = incremented(&location);
    saved_to(doc, dialogs, &path, |doc| doc.save_as(&path))
}

/// The first free name after `path` for Increment and Save: a trailing number
/// goes up by one (keeping its zero padding), otherwise “ 2” is appended.
pub fn incremented(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().into_owned());
    let base = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &stem[base.len()..];
    let (base, width, mut n) = match digits.parse::<u64>() {
        Ok(n) => (base.to_owned(), digits.len(), n + 1),
        Err(_) => (format!("{stem} "), 1, 2),
    };
    loop {
        let name = match &ext {
            Some(ext) => format!("{base}{n:0width$}.{ext}"),
            None => format!("{base}{n:0width$}"),
        };
        let candidate = path.with_file_name(name);
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Revert (AE): after asking, reload the saved project and drop the changes
/// made since. Nothing to do for an untitled or unchanged project.
pub fn revert(doc: &mut Document, dialogs: &mut dyn FileDialogs) -> FileOutcome {
    let Some(path) = doc.location().map(Path::to_owned) else {
        return FileOutcome::Cancelled;
    };
    if !doc.is_dirty() || !dialogs.confirm_revert() {
        return FileOutcome::Cancelled;
    }
    // Alone with the project, what is not in its file goes; edits shared with
    // others are theirs, too.
    doc.give_up_changes(true);
    match doc.open(&path) {
        Ok(()) => {
            tracing::info!("reverted {}", path.display());
            FileOutcome::Replaced
        }
        Err(error) => {
            // (They are still there.)
            doc.give_up_changes(false);
            dialogs.error(&open_error(&path, &error));
            FileOutcome::Failed
        }
    }
}

/// Runs `save` to `path`. When an AE project cannot have all of it the user is
/// told what, and can save without.
fn saved_to(
    doc: &mut Document,
    dialogs: &mut dyn FileDialogs,
    path: &Path,
    save: impl Fn(&mut Document) -> anyhow::Result<()>,
) -> FileOutcome {
    let wait = dialogs.wait_for_ae() && is_ae_project(path);
    let save = |doc: &mut Document| {
        save(doc)?;
        if wait {
            while let Some(done) = doc.wait_save() {
                done.result?;
            }
        }
        Ok::<(), anyhow::Error>(())
    };
    let mut result = save(doc);
    let refused = result.as_ref().err().and_then(|e| {
        let refused = e.downcast_ref::<AeRefused>()?;
        refused.without.is_some().then(|| refused.clone())
    });
    if let Some(refused) = refused.filter(|_| dialogs.asks_without()) {
        if !dialogs.confirm_without(&refused) {
            return FileOutcome::Cancelled;
        }
        tracing::warn!("{} is saved without: {}", path.display(), refused.text);
        result = doc.leaving_out(save);
    }
    match result {
        Ok(()) => {
            tracing::info!("saving {}", path.display());
            written(doc)
        }
        Err(error) => {
            report_save_error(dialogs, path, &error);
            FileOutcome::Failed
        }
    }
}

fn report_save_error(dialogs: &mut dyn FileDialogs, path: &Path, error: &anyhow::Error) {
    dialogs.error(&save_error(path, error));
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::fs;

    use super::*;
    use crate::document::Outcome;

    /// Scripted dialogs: queued paths and answers; records what was asked.
    #[derive(Default)]
    struct Script {
        open: VecDeque<Option<PathBuf>>,
        save: VecDeque<Option<PathBuf>>,
        answers: VecDeque<UnsavedChoice>,
        asked: Vec<String>,
        suggested: Vec<String>,
        /// The folders the save dialog started in.
        save_dirs: Vec<Option<PathBuf>>,
        errors: Vec<String>,
        /// Answers to "replace the existing project?" and who was asked.
        replace: VecDeque<bool>,
        asked_replace: Vec<String>,
        /// Answers to "revert to the last saved version?".
        revert: VecDeque<bool>,
        /// The save dialog asks before it gives the name of a file that is there.
        confirms: bool,
    }

    impl FileDialogs for Script {
        fn pick_project(&mut self) -> Option<PathBuf> {
            self.open.pop_front().expect("unexpected open dialog")
        }
        fn pick_save_path(&mut self, name: &str, dir: Option<&Path>) -> Option<PathBuf> {
            self.suggested.push(name.to_owned());
            self.save_dirs.push(dir.map(Path::to_owned));
            self.save.pop_front().expect("unexpected save dialog")
        }
        fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice {
            self.asked.push(name.to_owned());
            self.answers
                .pop_front()
                .expect("unexpected unsaved question")
        }
        fn confirm_replace(&mut self, name: &str) -> bool {
            self.asked_replace.push(name.to_owned());
            self.replace
                .pop_front()
                .expect("unexpected replace question")
        }
        fn save_dialog_confirms_replace(&self) -> bool {
            self.confirms
        }
        fn confirm_revert(&mut self) -> bool {
            self.revert.pop_front().expect("unexpected revert question")
        }
        fn error(&mut self, message: &str) {
            self.errors.push(message.to_owned());
        }
    }

    fn edit(doc: &mut Document, path: &str) {
        let inv = Invocation::with_params(
            "prim.create",
            serde_json::json!({ "path": path, "prim_type": "Comp" }),
        );
        assert!(matches!(doc.run(&inv), Outcome::Changed));
    }

    fn has(doc: &Document, path: &str) -> bool {
        doc.stage().prim(&path.parse().unwrap()).is_some()
    }

    /// `id` as the shell runs it: an opened project is read and replaces
    /// the open one ([`finish`]).
    fn cmd(doc: &mut Document, d: &mut Script, id: &str) -> FileOutcome {
        let outcome = run(doc, d, &Invocation::new(id), None).expect("file command");
        finish(doc, d, outcome)
    }

    /// What the shell does with [`FileOutcome::Read`] (on a worker there).
    fn finish(doc: &mut Document, d: &mut dyn FileDialogs, outcome: FileOutcome) -> FileOutcome {
        let FileOutcome::Read(path) = outcome else {
            return outcome;
        };
        match read_project(&path, &|_| None) {
            Ok((opened, Some((source, _)))) => doc.replace_from_ae(opened, source),
            Ok((opened, None)) => doc.replace(opened),
            Err(error) => {
                d.error(&open_error(&path, &error));
                return FileOutcome::Failed;
            }
        }
        FileOutcome::Replaced
    }

    fn only_aep_backup(dir: &Path) -> PathBuf {
        only_backup(dir, "aep")
    }

    fn only_backup(dir: &Path, kind: &str) -> PathBuf {
        fs::read_dir(dir.join(bae_ui::tr("BAE Backups")))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|ext| ext == kind))
            .unwrap()
    }

    /// bae-interop-ae's `.aep` fixture `name` written to `path`.
    fn aep_fixture(name: &str, path: &Path) {
        use std::io::Read as _;
        let gz = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/bae-interop-ae/tests/aep")
            .join(format!("{name}.aep.gz"));
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(fs::File::open(gz).unwrap())
            .read_to_end(&mut bytes)
            .unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// A Motion Graphics template opens the project in it, unpacked next to
    /// it; Save writes that project, never the template.
    #[test]
    fn a_motion_graphics_template_opens_its_project() {
        use std::io::Write as _;
        let zip = |files: &[(&str, &[u8])]| {
            let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, data) in files {
                let options = zip::write::SimpleFileOptions::default();
                out.start_file(*name, options).unwrap();
                out.write_all(data).unwrap();
            }
            out.finish().unwrap().into_inner()
        };
        let dir = tempfile::tempdir().unwrap();
        let aep = dir.path().join("t13.aep");
        aep_fixture("t13", &aep);
        let project = zip(&[("Titles.aep", &fs::read(&aep).unwrap())]);
        let template = dir.path().join("Lower Third.mogrt");
        fs::write(&template, zip(&[("project.aegraphic", &project)])).unwrap();
        let bytes = fs::read(&template).unwrap();

        let mut doc = Document::new(None);
        let mut d = Script::default();
        d.open.push_back(Some(template.clone()));
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        let project = dir.path().join("Lower Third/Titles.aep");
        assert_eq!(doc.origin(), Some(project.as_path()));
        assert_eq!(doc.location(), Some(project.as_path()));
        assert!(has(&doc, "/Template"));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert_eq!(fs::read(&template).unwrap(), bytes);
        assert!(!is_ae_project(&template) && opens_as_ae(&template));
    }

    /// A project as XML (`.aepx`) is one like any other: Save writes XML again, Save As goes
    /// from either to the other, and Save a Copy As XML makes one of any.
    #[test]
    fn an_xml_project_opens_and_saves_as_one() {
        use bae_interop_ae::aep::{from_aepx, is_aep, is_aepx, to_aepx};
        let dir = tempfile::tempdir().unwrap();
        let aep = dir.path().join("Binary.aep");
        aep_fixture("t1", &aep);
        let whole = fs::read(&aep).unwrap();
        let xml = dir.path().join("Film.aepx");
        let written = to_aepx(&whole).unwrap();
        fs::write(&xml, &written).unwrap();

        let mut doc = Document::new(None);
        let mut d = Script::default();
        d.open.push_back(Some(xml.clone()));
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        assert!(has(&doc, "/Top_Folder/Main_Comp") && !doc.is_dirty());
        assert_eq!(doc.location(), Some(xml.as_path()));
        assert_eq!(doc.display_name(), "Film.aepx");

        edit(&mut doc, "/Another");
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert!(
            d.suggested.is_empty() && d.errors.is_empty(),
            "{:?}",
            d.errors
        );
        let saved = fs::read(&xml).unwrap();
        assert!(is_aepx(&saved) && saved != written);
        let backup = only_backup(dir.path(), "aepx");
        assert_eq!(fs::read(backup).unwrap(), written);
        // Somebody else saved it meanwhile: not over that.
        fs::write(&xml, &written).unwrap();
        edit(&mut doc, "/One_More");
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Failed);
        assert_eq!((d.errors.len(), fs::read(&xml).unwrap()), (1, written));

        let other = dir.path().join("Other.aep");
        d.save.push_back(Some(other.clone()));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
        assert_eq!(d.suggested, ["Film.aepx"]);
        let binary = fs::read(&other).unwrap();
        assert!(is_aep(&binary));

        // The name gets its extension, and the open project stays where it is.
        d.save.push_back(Some(dir.path().join("Sent 1.2")));
        let as_xml = Invocation::with_params(ids::SAVE_A_COPY, serde_json::json!({"for": "xml"}));
        assert_eq!(
            run(&mut doc, &mut d, &as_xml, None),
            Some(FileOutcome::Saved)
        );
        assert_eq!(d.suggested.last().unwrap(), "Other copy.aepx");
        let copy = fs::read(dir.path().join("Sent 1.2.aepx")).unwrap();
        assert!(is_aepx(&copy));
        assert_eq!(from_aepx(&copy).unwrap(), binary);
        assert_eq!(doc.location(), Some(other.as_path()));
        let mut again = Document::new(None);
        again.open(&dir.path().join("Sent 1.2.aepx")).unwrap();
        assert!(has(&again, "/Another") && has(&again, "/One_More"));
    }

    /// A template project (`.aet`) is there to begin others with: it opens as a new project
    /// called like it, and Save asks for a file.
    #[test]
    fn a_template_project_opens_as_a_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let template = dir.path().join("Titles.aet");
        aep_fixture("t1", &template);
        let bytes = fs::read(&template).unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        d.open.push_back(Some(template.clone()));
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        assert!(has(&doc, "/Top_Folder/Main_Comp") && !doc.is_dirty());
        assert_eq!((doc.location(), doc.converted()), (None, None));
        assert_eq!(doc.display_name(), "Titles");
        let film = dir.path().join("Film.aep");
        d.save.push_back(Some(film.clone()));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert_eq!(d.suggested, ["Titles.aep"]);
        assert_eq!(d.save_dirs, [Some(dir.path().to_owned())]);
        assert_eq!(doc.location(), Some(film.as_path()));
        assert_eq!(doc.display_name(), "Film.aep");
        assert!(!doc.is_dirty() && d.errors.is_empty());
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert_eq!(fs::read(&template).unwrap(), bytes);
        assert!(!is_ae_project(&template) && opens_as_ae(&template));
    }

    /// A project of an older After Effects (18.1) is converted when it is opened, as
    /// After Effects 26.2.1 does: it has no file, counts as changed, and Save asks
    /// for one, "Film (converted).aep" next to it. The old file stays as it is; the
    /// new one is all of After Effects 26 (#2499).
    #[test]
    fn a_project_of_an_older_after_effects_is_saved_to_another_file() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Film.aep");
        aep_fixture("ae18", &old);
        let bytes = fs::read(&old).unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        d.open.push_back(Some(old.clone()));
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        assert_eq!(doc.converted(), Some("18.1"));
        assert_eq!(doc.location(), None);
        assert_eq!(doc.display_name(), "Film (converted)");
        assert!(doc.is_dirty() && doc.title().ends_with("Film (converted) *"));
        // A script has to say where.
        let (outcome, why) = save_for_script(&mut doc, &mut d, None, false);
        assert_eq!(outcome, FileOutcome::Failed);
        assert!(why.contains("After Effects 18.1"), "{why}");

        let rename = |doc: &mut Document, name: &str| {
            let value = serde_json::json!({"type": "string", "value": name});
            let args = serde_json::json!({"path": "/Top_Folder/Main_Comp", "attr": "name", "value": value});
            let done = doc.run(&Invocation::with_params("attr.set", args));
            assert!(matches!(done, Outcome::Changed));
        };
        rename(&mut doc, "Renamed");
        d.save.push_back(None);
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Cancelled);
        let new = dir.path().join("Film (converted).aep");
        d.save.push_back(Some(new.clone()));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert_eq!(d.suggested, ["Film (converted).aep"; 2]);
        assert_eq!(
            d.save_dirs,
            [Some(dir.path().to_owned()), Some(dir.path().to_owned())]
        );
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        assert_eq!(fs::read(&old).unwrap(), bytes);
        assert_eq!(bae_interop_ae::aep::older(&fs::read(&new).unwrap()), None);
        assert_eq!(doc.converted(), None);
        assert_eq!(doc.location(), Some(new.as_path()));
        assert_eq!(doc.display_name(), "Film (converted).aep");
        assert!(!doc.is_dirty());

        // From now on in place.
        rename(&mut doc, "Again");
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert_eq!(d.suggested.len(), 2);
    }

    /// File ▸ Save As ▸ Save a Copy As 24.x: named after the project and the version, in
    /// the format of that After Effects; the open project stays where and as it is.
    #[test]
    fn a_copy_for_an_older_after_effects_leaves_the_open_project_alone() {
        let dir = tempfile::tempdir().unwrap();
        let aep = dir.path().join("Film.aep");
        aep_fixture("t1", &aep);
        let mut doc = Document::new(None);
        let mut d = Script::default();
        d.open.push_back(Some(aep.clone()));
        cmd(&mut doc, &mut d, ids::OPEN_PROJECT);
        let bytes = fs::read(&aep).unwrap();
        let mut save = |doc: &mut Document, version: &str, to: &str| {
            d.save.push_back(Some(dir.path().join(to)));
            let params = serde_json::json!({"for": version});
            let command = Invocation::with_params(ids::SAVE_A_COPY, params);
            let outcome = run(doc, &mut d, &command, None);
            (outcome, d.suggested.pop())
        };
        for (version, saved_by) in [("25.x", "25.6"), ("24.x", "24.6"), ("23.x", "23.6")] {
            // (The extension is left off, as somebody may.)
            let to = format!("For {version}");
            let (outcome, suggested) = save(&mut doc, version, &to);
            assert_eq!(outcome, Some(FileOutcome::Saved));
            assert_eq!(suggested.unwrap(), format!("Film copy {version}.aep"));
            let copy = fs::read(dir.path().join(format!("{to}.aep"))).unwrap();
            assert_eq!(bae_interop_ae::aep::older(&copy).as_deref(), Some(saved_by));
            assert_eq!(doc.location(), Some(aep.as_path()));
            assert!(!doc.is_dirty());
        }
        assert_eq!(fs::read(&aep).unwrap(), bytes);
        // Never over the open project.
        let (outcome, _) = save(&mut doc, "24.x", "Film.aep");
        assert_eq!(outcome, Some(FileOutcome::Failed));
        assert_eq!((d.errors.len(), fs::read(&aep).unwrap()), (1, bytes));
        // The copy opens as one of an older version.
        let copy = dir.path().join("For 24.x.aep");
        d.open.push_back(Some(copy));
        cmd(&mut doc, &mut d, ids::OPEN_PROJECT);
        assert_eq!(doc.converted(), Some("24.6"));
    }

    /// Open, Save in place, Save As a native folder and reopen the recent file.
    #[test]
    fn after_effects_projects_save_in_place_and_can_switch_to_bae() {
        let dir = tempfile::tempdir().unwrap();
        let aep = dir.path().join("Film.aep");
        aep_fixture("t1", &aep);
        let original = fs::read(&aep).unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Comp1");

        d.open.push_back(Some(aep.clone()));
        d.answers.push_back(UnsavedChoice::Cancel);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Cancelled
        );
        assert_eq!(d.asked, ["Untitled Project"]);
        assert!(has(&doc, "/Comp1"));

        d.open.push_back(Some(aep.clone()));
        d.answers.push_back(UnsavedChoice::DontSave);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        let (_, report) = read_project(&aep, &|_| None).unwrap();
        assert_eq!(report.unwrap().1.comps.len(), 3);
        assert!(has(&doc, "/Top_Folder/Main_Comp") && !has(&doc, "/Comp1"));
        assert_eq!(doc.display_name(), "Film.aep");
        assert!(doc.title().ends_with("Film.aep"), "{}", doc.title());
        assert!(!doc.is_dirty());
        assert_eq!(doc.location(), Some(aep.as_path()));
        assert_eq!(doc.origin(), Some(aep.as_path()));

        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert!(d.suggested.is_empty());
        let backup = only_aep_backup(dir.path());
        assert_eq!(fs::read(backup).unwrap(), original);
        let other = dir.path().join("Other.aep");
        d.save.push_back(Some(other.clone()));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
        assert_eq!(fs::read(&other).unwrap(), original);
        assert_eq!(doc.location(), Some(other.as_path()));
        d.save.push_back(Some(dir.path().join("Film.bae")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
        assert_eq!(d.suggested.last().map(String::as_str), Some("Other.aep"));
        assert_eq!(d.save_dirs.last(), Some(&Some(dir.path().to_owned())));
        assert_eq!(doc.location(), Some(dir.path().join("Film.bae").as_path()));
        assert!(doc.origin().is_none());
        assert_eq!(fs::read(&aep).unwrap(), original);

        // From the recent list (a path, no dialog): read again.
        let inv = Invocation::with_params(
            ids::OPEN_PROJECT,
            serde_json::json!({ "path": aep.to_string_lossy() }),
        );
        assert_eq!(
            run(&mut doc, &mut d, &inv, None),
            Some(FileOutcome::Read(aep.clone()))
        );
        assert!(d.errors.is_empty(), "{:?}", d.errors);

        // In the app the question is an alert: Don't Save runs Open Project
        // again with the .aep already picked, and it is read.
        edit(&mut doc, "/Comp2");
        d.open.push_back(Some(aep.clone()));
        let (outcome, alerts) = ask(&mut doc, &mut d, &Invocation::new(ids::OPEN_PROJECT));
        assert_eq!(outcome, FileOutcome::Cancelled);
        let dont = alerts[0].then[1].clone().expect("Don't Save");
        assert_eq!(
            ask(&mut doc, &mut d, &dont).0,
            FileOutcome::Read(aep.clone())
        );
        assert!(d.open.is_empty(), "the .aep is picked once");
    }

    #[test]
    fn another_save_queues_while_aep_save_as_holds_close_and_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Scene.aep");
        let mut doc = Document::new(None);
        let mut builder = bae_app::AppBuilder::new();
        builder.add_module(bae_ui_motion::MotionUiModule);
        doc.add_module_commands(&builder.build());
        let mut dialogs = Script::default();
        dialogs.save.push_back(Some(path.clone()));
        doc.save_on_worker(std::sync::Arc::new(|| {}));
        let add = |doc: &mut Document, name: &str| {
            let create = Invocation::with_params("comp.create", serde_json::json!({"name": name}));
            assert!(matches!(doc.run(&create), Outcome::Changed));
        };
        add(&mut doc, "One");
        assert_eq!(
            cmd(&mut doc, &mut dialogs, ids::SAVE_AS),
            FileOutcome::Saving
        );
        add(&mut doc, "Two");
        for id in [ids::SAVE, ids::CLOSE_PROJECT, ids::OPEN_PROJECT] {
            assert_eq!(cmd(&mut doc, &mut dialogs, id), FileOutcome::Saving);
        }
        assert_eq!(discard(&mut doc, &mut dialogs), Discard::Saving);
        assert!(dialogs.asked.is_empty() && dialogs.errors.is_empty());
        for _ in 0..2 {
            let done = doc.wait_save().unwrap();
            done.result.unwrap();
            assert_eq!(done.target, path);
        }
        assert!(!doc.is_saving() && !doc.is_dirty());
        doc.open(&path).unwrap();
        assert_eq!(bae_motion::query::comps(doc.stage()).len(), 2);
    }

    #[test]
    fn stale_ae_save_refuses_to_close_or_replace_the_external_edit() {
        let dir = tempfile::tempdir().unwrap();
        let aep = dir.path().join("Film.aep");
        aep_fixture("t1", &aep);
        let mut doc = Document::new(None);
        doc.open(&aep).unwrap();
        let mut d = Script::default();
        let rename = Invocation::with_params(
            "attr.set",
            serde_json::json!({"path":"/Top_Folder/Main_Comp","attr":"name","value":{"type":"string","value":"Revised"}}),
        );
        assert!(matches!(doc.run(&rename), Outcome::Changed));
        std::fs::write(&aep, b"external").unwrap();
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Failed);
        assert_eq!(fs::read(&aep).unwrap(), b"external");
        assert!(doc.is_dirty());
        assert!(d.errors[0].contains("changed on disk"));
        assert_eq!(doc.location(), Some(aep.as_path()));
        doc.save_on_worker(std::sync::Arc::new(|| {}));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saving);
        let done = doc.wait_save().unwrap();
        assert!(save_error(&done.target, &done.result.unwrap_err()).contains("changed on disk"));
        assert_eq!(done.target, aep);
        assert_eq!(fs::read(&aep).unwrap(), b"external");
        assert!(doc.is_dirty());
    }

    /// The `.aep` was deleted after it was opened: it is written there again, with the changes,
    /// as After Effects 26.2.1 does. Its folder is gone too: BAE says so, nothing is lost, and
    /// it is saved elsewhere, as an AE project and as BAE's own.
    #[test]
    fn an_ae_project_is_saved_after_its_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("Old");
        fs::create_dir(&folder).unwrap();
        let aep = folder.join("Film.aep");
        aep_fixture("t1", &aep);
        let mut doc = Document::new(None);
        doc.open(&aep).unwrap();
        let mut d = Script::default();
        let rename = |doc: &mut Document, name: &str| {
            let rename = Invocation::with_params(
                "attr.set",
                serde_json::json!({"path":"/Top_Folder/Main_Comp","attr":"name","value":{"type":"string","value":name}}),
            );
            assert!(matches!(doc.run(&rename), Outcome::Changed));
        };
        let has = |file: &Path, name: &str| {
            let mut doc = Document::new(None);
            doc.open(file).unwrap();
            let comps = bae_motion::query::comps(doc.stage());
            let names = comps
                .iter()
                .map(|c| bae_motion::query::display_name_of(doc.stage(), c));
            names.collect::<Vec<_>>().contains(&name.to_owned())
        };
        rename(&mut doc, "Deleted");
        fs::remove_file(&aep).unwrap();
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert!(!doc.is_dirty() && d.errors.is_empty(), "{:?}", d.errors);
        assert!(has(&aep, "Deleted"));

        rename(&mut doc, "Nowhere");
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Failed);
        assert!(doc.is_dirty() && d.errors.len() == 1, "{:?}", d.errors);
        assert!(d.errors[0].contains("does not exist"), "{:?}", d.errors);
        assert_eq!(doc.location(), Some(aep.as_path()));
        for name in ["Elsewhere.aep", "Elsewhere.bae"] {
            let file = dir.path().join(name);
            d.save.push_back(Some(file.clone()));
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
            assert!(!doc.is_dirty() && has(&file, "Nowhere"), "{name}");
        }
        assert_eq!(d.errors.len(), 1, "{:?}", d.errors);
    }

    #[test]
    fn close_alert_and_quit_save_changes_in_place() {
        for action in ["close", "alert", "quit"] {
            let dir = tempfile::tempdir().unwrap();
            let aep = dir.path().join("Film.aep");
            aep_fixture("t1", &aep);
            let original = fs::read(&aep).unwrap();
            let mut doc = Document::new(None);
            let mut d = Script::default();
            doc.open(&aep).unwrap();
            let rename = Invocation::with_params(
                "attr.set",
                serde_json::json!({
                    "path":"/Top_Folder/Main_Comp","attr":"name",
                    "value":{"type":"string","value":"Renamed"}
                }),
            );
            assert!(matches!(doc.run(&rename), Outcome::Changed));
            assert!(doc.is_dirty());
            if action == "alert" {
                let (outcome, alerts) = ask(&mut doc, &mut d, &Invocation::new(ids::CLOSE_PROJECT));
                assert_eq!(outcome, FileOutcome::Cancelled);
                let save = alerts[0].then[0].clone().expect("Save");
                assert_eq!(
                    ask(&mut doc, &mut d, &save).0,
                    FileOutcome::Replaced,
                    "{:?}",
                    d.errors
                );
            } else {
                d.answers.push_back(UnsavedChoice::Save);
                if action == "quit" {
                    assert!(confirm_discard(&mut doc, &mut d));
                } else {
                    assert_eq!(
                        cmd(&mut doc, &mut d, ids::CLOSE_PROJECT),
                        FileOutcome::Replaced,
                        "{:?}",
                        d.errors
                    );
                }
            }
            assert!(d.suggested.is_empty());
            let mut reopened = Document::new(None);
            reopened.open(&aep).unwrap();
            // (Renamed, it is still at its path.)
            let comp = "/Top_Folder/Main_Comp".parse().unwrap();
            let name = bae_motion::query::display_name_of(reopened.stage(), &comp);
            assert_eq!(name, "Renamed");
            let backup = only_aep_backup(dir.path());
            assert_eq!(fs::read(backup).unwrap(), original);
        }
    }

    /// Increment and Save goes on in “Film 2.bae”, then “Film 3.bae”; Revert
    /// asks, then drops the changes since the last save (AE).
    #[test]
    fn increment_and_save_and_revert() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Comp1");
        d.save.push_back(Some(dir.path().join("Film")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::INCREMENT_AND_SAVE),
            FileOutcome::Saved
        );
        assert_eq!(
            doc.location(),
            Some(dir.path().join("Film 2.bae").as_path())
        );
        assert_eq!(
            cmd(&mut doc, &mut d, ids::INCREMENT_AND_SAVE),
            FileOutcome::Saved
        );
        assert_eq!(
            doc.location(),
            Some(dir.path().join("Film 3.bae").as_path())
        );
        assert!(dir.path().join("Film.bae").is_file());
        assert_eq!(
            incremented(Path::new("/x/Shot_v09.baez")),
            Path::new("/x/Shot_v10.baez")
        );
        // Revert: nothing to do without changes; Cancel keeps them.
        assert_eq!(cmd(&mut doc, &mut d, ids::REVERT), FileOutcome::Cancelled);
        edit(&mut doc, "/Comp2");
        d.revert.push_back(false);
        assert_eq!(cmd(&mut doc, &mut d, ids::REVERT), FileOutcome::Cancelled);
        assert!(has(&doc, "/Comp2"));
        d.revert.push_back(true);
        assert_eq!(cmd(&mut doc, &mut d, ids::REVERT), FileOutcome::Replaced);
        assert!(has(&doc, "/Comp1") && !has(&doc, "/Comp2") && !doc.is_dirty());
        assert_eq!(
            doc.location(),
            Some(dir.path().join("Film 3.bae").as_path())
        );
    }

    /// Changes given up go with the project. Where it stays after all, because the other one cannot be
    /// opened, they are as worth keeping as before.
    #[test]
    fn changes_are_given_up_only_with_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Comp1");
        d.save.push_back(Some(dir.path().join("Film")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        edit(&mut doc, "/Comp2");
        d.answers.push_back(UnsavedChoice::DontSave);
        assert!(confirm_discard(&mut doc, &mut d));
        assert!(doc.gives_up_changes());
        edit(&mut doc, "/Comp3");
        assert!(!doc.gives_up_changes());

        std::fs::remove_file(dir.path().join("Film.bae")).unwrap();
        d.revert.push_back(true);
        assert_eq!(cmd(&mut doc, &mut d, ids::REVERT), FileOutcome::Failed);
        assert!(has(&doc, "/Comp3") && doc.is_dirty() && !doc.gives_up_changes());
    }

    /// Save a Copy writes the project elsewhere; the open one keeps its
    /// location and stays unsaved (AE).
    #[test]
    fn save_a_copy_keeps_the_open_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Comp1");
        d.save.push_back(Some(dir.path().join("Film")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        edit(&mut doc, "/Comp2");
        d.save.push_back(Some(dir.path().join("Backup")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_A_COPY), FileOutcome::Saved);
        assert_eq!(
            d.suggested.last().map(String::as_str),
            Some("Film copy.bae")
        );
        assert_eq!(doc.location(), Some(dir.path().join("Film.bae").as_path()));
        assert!(doc.is_dirty(), "the copy does not save the open project");
        let mut copy = Document::new(None);
        d.open.push_back(Some(dir.path().join("Backup.bae")));
        assert_eq!(
            cmd(&mut copy, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        assert!(has(&copy, "/Comp1") && has(&copy, "/Comp2"));
        // A copy never replaces a project.
        d.save.push_back(Some(dir.path().join("Film.bae")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_A_COPY), FileOutcome::Failed);
    }

    /// A copy replaces the file that the save dialog has asked about. BAE asks, once, about one
    /// that it cannot have asked about.
    #[test]
    fn a_copy_replaces_what_the_user_was_asked_about() {
        let dir = tempfile::tempdir().unwrap();
        let place = |name: &str| dir.path().join(name);
        let mut other = Document::new(None);
        edit(&mut other, "/Theirs");
        other.save_as(&place("Copy.bae")).unwrap();
        other.save_as(&place("Copy.baez")).unwrap();
        aep_fixture("t2", &place("Copy.aep"));
        other.open(&place("Copy.aep")).unwrap();
        other.save_a_copy(&place("Copy.aepx")).unwrap();
        let mut doc = Document::new(None);
        edit(&mut doc, "/Mine");
        // What the user names, whether the dialog asks, the file, and whether BAE asks.
        for (copy, named, confirms, file, asks) in [
            ("", "Copy.bae", true, "Copy.bae", false),
            ("", "Copy.baez", true, "Copy.baez", false),
            ("", "Copy.aep", true, "Copy.aep", false),
            ("xml", "Copy.aepx", true, "Copy.aepx", false),
            ("", "Copy", true, "Copy.bae", true),
            ("xml", "Copy", true, "Copy.aepx", true),
            ("24.x", "Copy", true, "Copy.aep", true),
            ("", "Copy.aep", false, "Copy.aep", true),
        ] {
            let before = fs::read(place(file)).unwrap();
            let mut save = |replace: Option<bool>| {
                let mut d = Script {
                    save: [Some(place(named))].into(),
                    replace: replace.into_iter().collect(),
                    confirms,
                    ..Default::default()
                };
                let params = serde_json::json!({ "for": copy });
                let params = if copy.is_empty() {
                    Default::default()
                } else {
                    params
                };
                let command = Invocation::with_params(ids::SAVE_A_COPY, params);
                let outcome = run(&mut doc, &mut d, &command, None).unwrap();
                assert!(d.errors.is_empty(), "{named}: {:?}", d.errors);
                assert_eq!(d.asked_replace.len(), usize::from(replace.is_some()));
                (outcome, fs::read(place(file)).unwrap() != before)
            };
            if asks {
                assert_eq!(save(Some(false)), (FileOutcome::Cancelled, false), "{file}");
            }
            let answer = asks.then_some(true);
            assert_eq!(
                save(answer),
                (FileOutcome::Saved, true),
                "{named} as {file}"
            );
            fs::write(place(file), before).unwrap();
        }
        assert!(doc.location().is_none() && doc.is_dirty());
    }

    /// Whatever the save dialog may have asked.
    #[test]
    fn a_copy_never_takes_the_place_of_a_project_in_a_folder_or_of_the_open_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        edit(&mut doc, "/Mine");
        doc.save_as(&dir.path().join("Open.bae")).unwrap();
        let old = dir.path().join("Old.bae");
        bae_model::Project::new().save_as_folder(&old).unwrap();
        let photos = dir.path().join("Photos.bae");
        fs::create_dir(&photos).unwrap();
        fs::write(photos.join("cat.png"), "cat").unwrap();
        for (named, why) in [
            // (That it exists is no news: the dialog has asked whether to replace it.)
            ("Open.bae", "is the open project"),
            ("Open", "is the open project"),
            ("Old.bae", "already exists"),
            ("Old", "already exists"),
            ("Old.bae/Inner", "already exists"),
            ("Photos", "is a folder but not a BAE project"),
        ] {
            for confirms in [false, true] {
                let mut d = Script {
                    confirms,
                    ..Default::default()
                };
                d.save.push_back(Some(dir.path().join(named)));
                let outcome = cmd(&mut doc, &mut d, ids::SAVE_A_COPY);
                assert_eq!(outcome, FileOutcome::Failed, "{named}");
                assert_eq!(d.errors.len(), 1, "{named}: {:?}", d.errors);
                assert!(d.errors[0].contains(why), "{named}: {:?}", d.errors);
            }
        }
        assert!(is_bae_project_dir(&old) && photos.join("cat.png").is_file());
        // An empty folder of that name is nobody's.
        let empty = dir.path().join("Empty.bae");
        fs::create_dir(&empty).unwrap();
        let mut d = Script::default();
        d.save.push_back(Some(empty.clone()));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_A_COPY), FileOutcome::Saved);
        let mut copy = Document::new(None);
        copy.open(&empty).unwrap();
        assert!(has(&copy, "/Mine"));
    }

    /// The save dialog asks about the name it gives. One that gets its extension only
    /// afterwards may be another project's: BAE asks then, once, and Cancel leaves that project
    /// as it is.
    #[test]
    fn a_name_that_gets_its_extension_afterwards_is_asked_about() {
        for confirms in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let theirs = dir.path().join("Film v3.bae");
            let mut other = Document::new(None);
            edit(&mut other, "/Theirs");
            other.save_as(&theirs).unwrap();
            let before = fs::read(&theirs).unwrap();
            let mut doc = Document::new(None);
            edit(&mut doc, "/Mine");
            let mut d = Script {
                confirms,
                ..Default::default()
            };
            d.save.push_back(Some(dir.path().join("Film v3")));
            d.replace.push_back(false);
            assert_eq!(
                cmd(&mut doc, &mut d, ids::SAVE_AS),
                FileOutcome::Cancelled,
                "another project was replaced"
            );
            assert_eq!(d.asked_replace, ["Film v3.bae"]);
            assert!(fs::read(&theirs).unwrap() == before);
            assert!(doc.location().is_none() && doc.is_dirty());

            // As the app asks: one alert, and the save dialog is not shown again.
            d.save.push_back(Some(dir.path().join("Film v3")));
            let (outcome, alerts) = ask(&mut doc, &mut d, &Invocation::new(ids::SAVE_AS));
            assert_eq!((outcome, alerts.len()), (FileOutcome::Cancelled, 1));
            assert!(fs::read(&theirs).unwrap() == before);
            let replace = alerts[0].then[0].clone().expect("Replace");
            let (outcome, alerts) = ask(&mut doc, &mut d, &replace);
            assert_eq!((outcome, alerts.len()), (FileOutcome::Saved, 0));
            assert_eq!(d.suggested.len(), 2, "one save dialog per Save As");
            assert_eq!(doc.location(), Some(theirs.as_path()));

            // The open project's own name is no other's, and a name nobody has needs no question.
            edit(&mut doc, "/More");
            d.save.push_back(Some(dir.path().join("Film v3")));
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
            d.save.push_back(Some(dir.path().join("New")));
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
            assert_eq!(d.asked_replace.len(), 1);
            assert!(d.errors.is_empty(), "{:?}", d.errors);
        }
    }

    /// With its box for that off, KDE's dialog adds no extension, and the kind chosen in it is
    /// lost: the project stays of the kind it is, and one of that name is asked about.
    #[test]
    fn a_name_without_extension_leaves_the_kind_of_project() {
        let dir = tempfile::tempdir().unwrap();
        let film = |kind: &str| dir.path().join(format!("Film.{kind}"));
        aep_fixture("t2", &film("aep"));
        let mut doc = Document::new(None);
        doc.open(&film("aep")).unwrap();
        doc.save_as(&film("aepx")).unwrap();
        let mut doc = Document::new(None);
        edit(&mut doc, "/Mine");
        doc.save_as(&film("bae")).unwrap();
        doc.save_as(&film("baez")).unwrap();

        for kind in ["aep", "aepx", "bae", "baez"] {
            let named = dir.path().join("Film v1.2");
            let saved = dir.path().join(format!("Film v1.2.{kind}"));
            let mut d = Script {
                confirms: true,
                ..Default::default()
            };
            doc.open(&film(kind)).unwrap();
            d.save.push_back(Some(named.clone()));
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
            assert_eq!(doc.location(), Some(saved.as_path()));
            assert!(d.asked_replace.is_empty() && d.errors.is_empty());

            let before = fs::read(&saved).unwrap();
            doc.open(&film(kind)).unwrap();
            d.save.push_back(Some(named.clone()));
            d.replace.push_back(false);
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Cancelled);
            assert_eq!(d.asked_replace, [format!("Film v1.2.{kind}")]);
            assert!(fs::read(&saved).unwrap() == before);

            // Another one is chosen by its extension.
            d.save
                .push_back(Some(dir.path().join(format!("From {kind}.BAE"))));
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
            assert_eq!(doc.display_name(), format!("From {kind}.bae"));
        }
    }

    /// A desktop's dialog leaves the extension behind a name typed in full, and has asked about the
    /// name with both.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_typed_in_full_has_no_second_extension() {
        let typed = |offered: &str, chosen: &str| {
            let chosen = Path::new("/My.bae").join(chosen);
            let typed = as_typed(offered, chosen, &PROJECT_KINDS);
            typed.strip_prefix("/My.bae").unwrap().to_owned()
        };
        for (chosen, whole) in [
            ("Film.bae.bae", "Film.bae"),
            ("Film.BAE.bae", "Film.BAE"),
            ("Film.aep.bae", "Film.aep"),
            // (The kind was chosen in the dialog, too.)
            ("Film.aep.aep", "Film.aep"),
            ("Film v1.2.bae", "Film v1.2.bae"),
            ("Film v1.bae", "Film v1.bae"),
            ("Film.png.bae", "Film.png.bae"),
            ("Film", "Film"),
            (".bae", ".bae"),
        ] {
            assert_eq!(typed("Untitled Project.bae", chosen), Path::new(whole));
        }
        let both = Path::new("Film.aep.bae");
        assert_eq!(typed("Film.aep.bae", "Film.aep.bae"), both);

        // It may be another project's: nobody has asked about that one.
        let dir = tempfile::tempdir().unwrap();
        let theirs = dir.path().join("Film.bae");
        let mut other = Document::new(None);
        edit(&mut other, "/Theirs");
        other.save_as(&theirs).unwrap();
        let before = fs::read(&theirs).unwrap();
        for id in [ids::SAVE_AS, ids::SAVE_A_COPY] {
            let mut doc = Document::new(None);
            edit(&mut doc, "/Mine");
            let mut d = Script {
                confirms: true,
                ..Default::default()
            };
            d.save.push_back(Some(dir.path().join("Film.bae.bae")));
            d.replace.push_back(false);
            assert_eq!(cmd(&mut doc, &mut d, id), FileOutcome::Cancelled);
            assert_eq!(d.asked_replace, ["Film.bae"]);
            assert!(fs::read(&theirs).unwrap() == before);
            let whole = dir.path().join("Mine.baez");
            d.save.push_back(Some(dir.path().join("Mine.baez.bae")));
            assert_eq!(cmd(&mut doc, &mut d, id), FileOutcome::Saved);
            assert!(whole.is_file() && d.errors.is_empty());
            fs::remove_file(whole).unwrap();
        }
    }

    /// Named in full, the save dialog has asked: BAE does not ask again.
    #[test]
    fn a_file_the_dialog_asked_about_is_not_asked_about_again() {
        let dir = tempfile::tempdir().unwrap();
        let bae = dir.path().join("Film.bae");
        let mut other = Document::new(None);
        edit(&mut other, "/Theirs");
        other.save_as(&bae).unwrap();
        let aep = dir.path().join("Film.aep");
        aep_fixture("t2", &aep);
        for file in [&bae, &aep] {
            let mut doc = Document::new(None);
            let mut d = Script {
                confirms: true,
                ..Default::default()
            };
            d.save.push_back(Some(file.clone()));
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
            assert_eq!(doc.location(), Some(file.as_path()));
        }
        // Where the dialog says nothing about files of After Effects, BAE does.
        aep_fixture("t2", &aep);
        let mut doc = Document::new(None);
        let mut d = Script::default();
        d.save.push_back(Some(aep.clone()));
        d.replace.push_back(true);
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
        assert_eq!(d.asked_replace, ["Film.aep"]);
    }

    /// No dialog of a Linux desktop asks about a folder, which it goes into: BAE asks before the
    /// project of an earlier version is replaced.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_project_folder_is_always_asked_about() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Old.bae");
        bae_model::Project::new().save_as_folder(&old).unwrap();
        let mut doc = Document::new(None);
        edit(&mut doc, "/Mine");
        let mut d = Script {
            confirms: true,
            ..Default::default()
        };
        for named in ["Old", "Old.bae", "Old.bae/Inner"] {
            d.save.push_back(Some(dir.path().join(named)));
            d.replace.push_back(false);
            assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Cancelled);
            assert_eq!(d.asked_replace.pop().as_deref(), Some("Old.bae"), "{named}");
            assert!(d.asked_replace.is_empty() && is_bae_project_dir(&old));
        }
    }

    /// Another name in the open project's own folder was to be a new project. That cannot be
    /// there, and the one that is open is not given up for it without a question.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_new_name_in_the_projects_own_folder_is_asked_about() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Old.bae");
        let mut doc = Document::new(None);
        edit(&mut doc, "/Before");
        doc.save_as_folder(&old).unwrap();
        edit(&mut doc, "/After");
        let kept = |name: &str| {
            let mut kept = Document::new(None);
            kept.open(&old).unwrap();
            has(&kept, name)
        };
        let mut d = Script {
            confirms: true,
            ..Default::default()
        };
        for named in ["Old.bae/New version", "Old.bae/sublayers/New.bae"] {
            d.save.push_back(Some(dir.path().join(named)));
            d.replace.push_back(false);
            let outcome = cmd(&mut doc, &mut d, ids::SAVE_AS);
            assert_eq!(outcome, FileOutcome::Cancelled, "{named}");
            assert_eq!(d.asked_replace.pop().as_deref(), Some("Old.bae"), "{named}");
            assert!(kept("/Before") && !kept("/After") && doc.is_dirty());
        }
        // The same name there is what a dialog gives that went into the folder by itself.
        d.save.push_back(Some(old.join("Old.bae")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
        assert!(d.asked_replace.is_empty() && kept("/After"));
    }

    /// The question comes when the save dialog has just closed: a second Return that was meant for
    /// that one gives nobody's project up, nor does it close a box before anybody has read it.
    #[test]
    fn a_return_for_the_save_dialog_answers_no_question() {
        let dir = tempfile::tempdir().unwrap();
        Document::new(None)
            .save_as(&dir.path().join("Three.bae"))
            .unwrap();
        let mut doc = Document::new(None);
        edit(&mut doc, "/Mine");
        let mut d = Script::default();
        let mut asked = |inv: &Invocation, picks: Option<&str>| {
            d.save.extend(picks.map(|name| Some(dir.path().join(name))));
            let (_, mut alerts) = ask(&mut doc, &mut d, inv);
            assert_eq!(alerts.len(), 1);
            alerts.remove(0)
        };
        let save_as = Invocation::new(ids::SAVE_AS);
        let replace = asked(&save_as, Some("Three"));
        let default = replace.alert.buttons.iter().position(|b| b.default);
        assert_eq!(replace.then[default.unwrap()], None, "it is Cancel");
        assert!(replace.alert.read_first);
        let failed = asked(&save_as, Some("no such folder/Four"));
        assert!(failed.alert.read_first && failed.then == [None]);
        // Closing the project shows no dialog before it asks.
        let close = asked(&Invocation::new(ids::CLOSE_PROJECT), None);
        assert!(!close.alert.read_first);
    }

    /// `Film.BAE` is saved as `Film.bae`: another file on most Linux disks.
    #[cfg(target_os = "linux")]
    #[test]
    fn another_way_to_write_the_extension_is_another_file() {
        let dir = tempfile::tempdir().unwrap();
        let theirs = dir.path().join("Film.bae");
        let mut other = Document::new(None);
        edit(&mut other, "/Theirs");
        other.save_as(&theirs).unwrap();
        let before = fs::read(&theirs).unwrap();
        let mut doc = Document::new(None);
        let mut d = Script {
            confirms: true,
            ..Default::default()
        };
        d.save.push_back(Some(dir.path().join("Film.BAE")));
        d.replace.push_back(false);
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Cancelled);
        assert_eq!(d.asked_replace, ["Film.bae"]);
        assert!(fs::read(&theirs).unwrap() == before);
    }

    /// A script's `Project.save(file)` replaces what is there and asks nobody (AE), also when
    /// the name gets its extension here.
    #[test]
    fn a_scripts_save_asks_nobody() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        for named in ["Film", "Film.bae", "Film.aep"] {
            let mut other = Document::new(None);
            other.save_as(&dir.path().join("Film.bae")).unwrap();
            aep_fixture("t2", &dir.path().join("Film.aep"));
            doc.new_project();
            let target = dir.path().join(named);
            let mut d = Script::default();
            let (outcome, note) = save_for_script(&mut doc, &mut d, Some(&target), true);
            assert_eq!(outcome, FileOutcome::Saved, "{named}: {note}");
        }
    }

    #[test]
    fn save_as_then_open_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Comp1");

        // Save on an untitled project asks where; the extension is added.
        d.save.push_back(Some(dir.path().join("Film")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);
        let path = dir.path().join("Film.bae");
        assert_eq!(doc.location(), Some(path.as_path()));
        assert_eq!(d.suggested, ["Untitled Project.bae"]);
        assert!(!doc.is_dirty());

        // Save again writes in place without a dialog.
        edit(&mut doc, "/Comp2");
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saved);

        // New project (nothing unsaved: no question), then open the saved one.
        assert_eq!(
            cmd(&mut doc, &mut d, ids::NEW_PROJECT),
            FileOutcome::Replaced
        );
        assert!(doc.location().is_none() && !has(&doc, "/Comp1"));
        d.open.push_back(Some(path.clone()));
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        assert!(has(&doc, "/Comp1") && has(&doc, "/Comp2"));
        assert!(d.asked.is_empty(), "no unsaved changes, no question");

        // Save As to a package, then open it through the command's path param.
        d.save.push_back(Some(dir.path().join("Film.baez")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saved);
        assert_eq!(d.suggested.last().map(String::as_str), Some("Film.bae"));
        let mut other = Document::new(None);
        let inv = Invocation::with_params(
            ids::OPEN_PROJECT,
            serde_json::json!({ "path": dir.path().join("Film.baez") }),
        );
        let outcome = run(&mut other, &mut d, &inv, None).unwrap();
        assert_eq!(outcome, FileOutcome::Read(dir.path().join("Film.baez")));
        assert_eq!(finish(&mut other, &mut d, outcome), FileOutcome::Replaced);
        assert!(has(&other, "/Comp2"));
        assert!(d.errors.is_empty(), "{:?}", d.errors);
        assert_eq!(
            run(&mut other, &mut d, &Invocation::new(ids::UNDO), None),
            None
        );
    }

    /// #677: a missing project template still gives a new project (blank),
    /// after saying why.
    #[test]
    fn a_missing_template_falls_back_to_a_blank_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Old");
        d.answers.push_back(UnsavedChoice::DontSave);
        let missing = dir.path().join("Template.bae");
        let inv = Invocation::new(ids::NEW_PROJECT);
        assert_eq!(
            run(&mut doc, &mut d, &inv, Some(&missing)),
            Some(FileOutcome::Replaced)
        );
        assert_eq!(d.errors.len(), 1);
        assert!(!has(&doc, "/Old") && doc.location().is_none());
    }

    #[test]
    fn unsaved_changes_ask_before_the_project_goes_away() {
        let dir = tempfile::tempdir().unwrap();
        let saved = dir.path().join("Saved.bae");
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Keep");

        // Cancel keeps the project and its changes.
        d.answers.push_back(UnsavedChoice::Cancel);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::CLOSE_PROJECT),
            FileOutcome::Cancelled
        );
        assert!(has(&doc, "/Keep") && doc.is_dirty());
        assert_eq!(d.asked, ["Untitled Project"]);

        // Save, but cancel the Save As dialog: still nothing closes.
        d.answers.push_back(UnsavedChoice::Save);
        d.save.push_back(None);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::NEW_PROJECT),
            FileOutcome::Cancelled
        );
        assert!(has(&doc, "/Keep"));

        // Save for real, then the new project replaces it.
        d.answers.push_back(UnsavedChoice::Save);
        d.save.push_back(Some(saved.clone()));
        assert_eq!(
            cmd(&mut doc, &mut d, ids::NEW_PROJECT),
            FileOutcome::Replaced
        );
        assert!(!has(&doc, "/Keep"));
        let mut check = Document::new(None);
        check.open(&saved).unwrap();
        assert!(has(&check, "/Keep"));

        // AE asks before it reads: a file that does not open is reported
        // after the question, and the open project stays as it was.
        edit(&mut doc, "/Scratch");
        d.open.push_back(Some(dir.path().join("missing.bae")));
        d.answers.push_back(UnsavedChoice::DontSave);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Failed
        );
        assert_eq!(d.errors.len(), 1);
        assert_eq!(d.asked.len(), 4);
        assert!(has(&doc, "/Scratch") && doc.is_dirty());
        d.open.push_back(Some(saved.clone()));
        d.answers.push_back(UnsavedChoice::DontSave);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Replaced
        );
        assert!(has(&doc, "/Keep") && !has(&doc, "/Scratch"));

        // Cancelling the open dialog does nothing (and asks nothing).
        edit(&mut doc, "/More");
        d.open.push_back(None);
        assert_eq!(
            cmd(&mut doc, &mut d, ids::OPEN_PROJECT),
            FileOutcome::Cancelled
        );
        assert_eq!(d.asked.len(), 5);

        // Quit: the same question; Save writes in place (the project has a location).
        d.answers.push_back(UnsavedChoice::Save);
        assert!(confirm_discard(&mut doc, &mut d));
        assert!(!doc.is_dirty());
        assert!(confirm_discard(&mut doc, &mut d), "clean: no question");
        assert_eq!(
            d.asked,
            [
                "Untitled Project",
                "Untitled Project",
                "Untitled Project",
                "Untitled Project",
                "Untitled Project",
                "Saved.bae"
            ]
        );
    }

    #[test]
    fn failures_are_reported_and_keep_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Comp1");
        // A regular file where the folder should be.
        let file = dir.path().join("A file");
        fs::write(&file, "x").unwrap();
        let blocked = file.join("Blocked.bae");
        d.save.push_back(Some(blocked.clone()));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Failed);
        assert_eq!(d.errors.len(), 1);
        assert!(doc.is_dirty() && doc.location().is_none());
        // Quitting after a failed save keeps the app open.
        d.answers.push_back(UnsavedChoice::Save);
        d.save.push_back(Some(blocked));
        assert!(!confirm_discard(&mut doc, &mut d));
        // The non-interactive dialogs never discard changes.
        assert!(!confirm_discard(&mut doc, &mut NoDialogs));
        assert_eq!(open(&mut doc, &mut NoDialogs, None), FileOutcome::Cancelled);
        assert!(has(&doc, "/Comp1"));
    }

    /// Issue #126: paths inside an existing `.bae` project mean that project.
    #[test]
    fn save_targets_never_nest_projects() {
        let dir = tempfile::tempdir().unwrap();
        let outer = dir.path().join("outer.bae");
        fs::create_dir_all(outer.join("sublayers")).unwrap();
        fs::write(outer.join("project.json"), "{}").unwrap();
        // The project folder itself, a project picked inside it, any path inside.
        assert_eq!(save_target(&outer), outer);
        assert_eq!(save_target(&outer.join("outer.bae")), outer);
        assert_eq!(save_target(&outer.join("sublayers/x.bae")), outer);
        // Elsewhere: unchanged. A `.bae` folder without project.json is not a project.
        let plain = dir.path().join("new.bae");
        assert_eq!(save_target(&plain), plain);
        let fake = dir.path().join("fake.bae");
        fs::create_dir(&fake).unwrap();
        assert_eq!(save_target(&fake.join("a.bae")), fake.join("a.bae"));
        assert!(is_bae_project_dir(&outer) && !is_bae_project_dir(&fake));
    }

    #[test]
    fn project_extensions() {
        assert_eq!(with_project_extension("a".into()), PathBuf::from("a.bae"));
        assert_eq!(
            with_project_extension("a.BAE".into()),
            PathBuf::from("a.bae")
        );
        assert_eq!(
            with_project_extension("a.Baez".into()),
            PathBuf::from("a.baez")
        );
        assert_eq!(
            with_project_extension("a.baez".into()),
            PathBuf::from("a.baez")
        );
        assert_eq!(
            with_project_extension("a.v2".into()),
            PathBuf::from("a.v2.bae")
        );
    }

    /// One run of `inv` with the app's alert dialogs: the outcome and the
    /// alerts it leaves.
    fn ask(
        doc: &mut Document,
        d: &mut Script,
        inv: &Invocation,
    ) -> (FileOutcome, Vec<crate::ui::PendingAlert>) {
        let mut asking = Asking::new(d, inv);
        let outcome = run(doc, &mut asking, inv, None).expect("file command");
        (outcome, asking.alerts(inv))
    }

    #[test]
    fn save_as_25_keeps_that_version_until_the_next_save_as() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Film.aep");
        let mut doc = Document::new(None);
        let mut d = Script::default();
        let source = dir.path().join("Source.aep");
        aep_fixture("t2", &source);
        doc.open(&source).unwrap();
        doc.save_on_worker(std::sync::Arc::new(|| {}));
        let version = || bae_interop_ae::aep::older(&fs::read(&file).unwrap());
        let inv = Invocation::with_params(
            ids::SAVE_AS,
            serde_json::json!({"answers":[{"picked25": file}]}),
        );
        d.save.push_back(Some(file.clone()));
        assert_eq!(ask(&mut doc, &mut d, &inv).0, FileOutcome::Saving);
        doc.wait_save().unwrap().result.unwrap();
        assert_eq!(version().as_deref(), Some("25.6"));
        assert!(doc.title().contains("25.x") && !doc.is_dirty());
        assert_eq!(doc.location(), Some(file.as_path()));
        assert!(doc.take_save_notes().iter().any(|n| n.contains("25.x")));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE), FileOutcome::Saving);
        doc.wait_save().unwrap().result.unwrap();
        assert_eq!(version().as_deref(), Some("25.6"));
        let mut opened = Document::new(None);
        opened.open(&file).unwrap();
        assert_eq!(opened.converted(), Some("25.6"));
        assert_eq!(cmd(&mut doc, &mut d, ids::SAVE_AS), FileOutcome::Saving);
        doc.wait_save().unwrap().result.unwrap();
        assert!(version().is_none() && !doc.title().contains("25.x"));
    }

    #[test]
    fn ae_copies_run_in_order_without_adopting_the_file_or_clearing_edits() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Source.aep");
        aep_fixture("t2", &file);
        let before = fs::read(&file).unwrap();
        let mut doc = Document::new(None);
        doc.open(&file).unwrap();
        doc.save_on_worker(std::sync::Arc::new(|| {}));
        let comp = &bae_motion::query::comps(doc.stage())[0];
        let rename = Invocation::with_params(
            "attr.set",
            serde_json::json!({"path":comp, "attr":"name", "value":{"type":"string","value":"Edited"}}),
        );
        assert!(matches!(doc.run(&rename), Outcome::Changed));
        let current = dir.path().join("Copy.aep");
        let older = dir.path().join("Copy 25.aep");
        doc.save_a_copy(&current).unwrap();
        assert!(doc.is_saving());
        doc.save_older_copy(&older, Older::V25).unwrap();
        let late = dir.path().join("Taken.aep");
        doc.save_a_copy(&late).unwrap();
        fs::write(&late, &before).unwrap();
        for path in [&current, &older] {
            assert_eq!(doc.save_destination(), Some(file.as_path()));
            let done = doc.wait_save().unwrap();
            assert!(done.copy && &done.target == path);
            done.result.unwrap();
            assert!(doc.is_dirty());
        }
        let done = doc.wait_save().unwrap();
        assert!(done.copy && done.result.is_err());
        assert_eq!(fs::read(late).unwrap(), before);
        assert!(bae_interop_ae::aep::older(&fs::read(current).unwrap()).is_none());
        assert_eq!(
            bae_interop_ae::aep::older(&fs::read(older).unwrap()).as_deref(),
            Some("25.6")
        );
        assert_eq!(fs::read(&file).unwrap(), before);
    }

    #[test]
    fn a_late_ae_question_reports_which_file_was_not_saved() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Meshes.aep");
        aep_fixture("meshes", &file);
        let copy = dir.path().join("Without.aep");
        let mut doc = Document::new(None);
        doc.open(&file).unwrap();
        doc.save_on_worker(std::sync::Arc::new(|| {}));
        doc.save_older_copy(&copy, Older::V25).unwrap();
        doc.new_project();
        let deadline = Instant::now() + Duration::from_secs(30);
        let done = loop {
            if let Some(done) = doc.poll_save() {
                break done;
            }
            assert!(doc.save_question().is_none() && Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        };
        let error = done.result.unwrap_err();
        assert!(error.is::<AeRefused>());
        assert!(save_error(&done.target, &error).contains("Without.aep"));
        assert!(!copy.exists() && !doc.is_dirty());
    }

    /// The app asks in an alert: the run stops at the question (nothing
    /// closes), and the alert's Save / Don't Save run the command again with
    /// the answer; Cancel runs nothing. The save dialog is not shown twice.
    #[test]
    fn alerts_ask_and_run_the_command_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        edit(&mut doc, "/Keep");

        let close = Invocation::new(ids::CLOSE_PROJECT);
        let (outcome, alerts) = ask(&mut doc, &mut d, &close);
        assert_eq!(outcome, FileOutcome::Cancelled);
        assert!(has(&doc, "/Keep") && doc.is_dirty());
        let [question] = alerts.as_slice() else {
            panic!("one alert: {alerts:?}")
        };
        assert_eq!(
            question.alert.message,
            "Save changes to “Untitled Project” before closing?"
        );
        let labels: Vec<_> = question
            .alert
            .buttons
            .iter()
            .map(|b| b.label.as_str())
            .collect();
        assert_eq!(labels, ["Save", "Don't Save", "Cancel"]);
        assert!(question.alert.buttons[0].default && question.alert.buttons[2].cancel);
        assert!(question.then[2].is_none(), "Cancel runs nothing");

        // Save: an untitled project asks where, once, then closes.
        let save = question.then[0].clone().expect("Save runs the command");
        d.save.push_back(Some(dir.path().join("Kept")));
        let (outcome, alerts) = ask(&mut doc, &mut d, &save);
        assert_eq!(outcome, FileOutcome::Replaced);
        assert!(alerts.is_empty());
        assert!(dir.path().join("Kept.bae").exists() && !has(&doc, "/Keep"));

        // Save As onto a project folder of an earlier version (the system's
        // dialog only asks about files): the replace question, then the same
        // path again without a second save dialog.
        fs::remove_file(dir.path().join("Kept.bae")).unwrap();
        bae_model::Project::new()
            .save_as_folder(dir.path().join("Kept.bae"))
            .unwrap();
        edit(&mut doc, "/Other");
        d.save.push_back(Some(dir.path().join("Kept.bae")));
        let save_as = Invocation::new(ids::SAVE_AS);
        let (outcome, alerts) = ask(&mut doc, &mut d, &save_as);
        assert_eq!(outcome, FileOutcome::Cancelled);
        assert_eq!(alerts.len(), 1);
        assert!(
            alerts[0]
                .alert
                .message
                .starts_with("“Kept.bae” already exists.")
        );
        let replace = alerts[0].then[0].clone().expect("Replace");
        let (outcome, alerts) = ask(&mut doc, &mut d, &replace);
        assert_eq!(outcome, FileOutcome::Saved);
        assert!(alerts.is_empty() && d.save.is_empty());
        assert_eq!(d.suggested.len(), 2, "one save dialog per Save As");

        // Don't Save drops the changes.
        edit(&mut doc, "/Dropped");
        let (_, alerts) = ask(&mut doc, &mut d, &Invocation::new(ids::NEW_PROJECT));
        let dont = alerts[0].then[1].clone().expect("Don't Save");
        assert_eq!(ask(&mut doc, &mut d, &dont).0, FileOutcome::Replaced);
        assert!(!has(&doc, "/Dropped"));
    }

    /// Errors are OK alerts (AE: "Could not open the project.").
    #[test]
    fn errors_are_alerts() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = Document::new(None);
        let mut d = Script::default();
        let open = Invocation::with_params(
            ids::OPEN_PROJECT,
            serde_json::json!({ "path": dir.path().join("Missing.bae") }),
        );
        let mut asking = Asking::new(&mut d, &open);
        let outcome = run(&mut doc, &mut asking, &open, None).unwrap();
        assert_eq!(finish(&mut doc, &mut asking, outcome), FileOutcome::Failed);
        let alerts = asking.alerts(&open);
        let [error] = alerts.as_slice() else {
            panic!("one alert: {alerts:?}")
        };
        assert_eq!(error.alert.kind, bae_ui::dialog::AlertKind::Error);
        assert!(
            error.alert.message.contains("Missing.bae"),
            "{}",
            error.alert.message
        );
        assert_eq!(error.alert.buttons.len(), 1);
        assert!(error.then.iter().all(Option::is_none));
    }

    /// Saving as an AE project what it cannot have: the list is shown with
    /// Cancel as the default, and Save Anyway writes the rest. Nobody to ask
    /// (a script): it fails, and nothing is written.
    #[test]
    fn an_ae_project_can_be_saved_without_what_it_cannot_have() {
        let dir = tempfile::tempdir().unwrap();
        let aep = dir.path().join("Rest.aep");
        let mut doc = Document::new(None);
        let source = dir.path().join("Source.aep");
        aep_fixture("t2", &source);
        doc.open(&source).unwrap();
        let comps = bae_motion::query::comps(doc.stage());
        // Where a clip that was packed trimmed starts: AE's own files have no
        // place for it.
        let layer = bae_motion::query::comp_layers(doc.stage(), &comps[0])
            .into_iter()
            .find_map(|l| {
                doc.stage()
                    .prim(&l)?
                    .value("source")?
                    .as_prim_ref()
                    .cloned()
            });
        let item = layer.expect("a layer with a source");
        let start = bae_model::Value::Time(bae_model::Time::from_seconds(1.0));
        let set = Invocation::with_params(
            "attr.set",
            serde_json::json!({"path": item, "attr": "file:trim_start", "value": start}),
        );
        let done = doc.run(&set);
        assert!(
            matches!(done, crate::document::Outcome::Changed),
            "{done:?}"
        );
        let mut d = Script::default();
        d.save.push_back(Some(aep.clone()));
        assert_eq!(save_as(&mut doc, &mut d), FileOutcome::Failed);
        assert!(!aep.exists() && d.errors.len() == 1, "{:?}", d.errors);

        d.save.push_back(Some(aep.clone()));
        let (outcome, alerts) = ask(&mut doc, &mut d, &Invocation::new(ids::SAVE_AS));
        assert_eq!(outcome, FileOutcome::Cancelled);
        assert!(!aep.exists() && doc.is_dirty());
        let [question] = alerts.as_slice() else {
            panic!("one alert: {alerts:?}")
        };
        let message = &question.alert.message;
        assert!(message.contains("file:trim_start"), "{message}");
        let buttons = &question.alert.buttons;
        assert!(buttons[1].default && buttons[1].cancel && !buttons[0].default);
        assert!(question.then[1].is_none());

        let anyway = question.then[0].clone().expect("Save Anyway");
        let (outcome, alerts) = ask(&mut doc, &mut d, &anyway);
        assert_eq!(outcome, FileOutcome::Saved);
        assert!(alerts.is_empty() && d.save.is_empty() && !doc.is_dirty());
        // The open project keeps it; the file does not have it.
        let is_set = |doc: &Document| {
            let item = doc.stage().prim(&item).unwrap();
            item.value("file:trim_start") == Some(&start)
        };
        assert!(is_set(&doc));
        let mut back = Document::new(None);
        back.open(&aep).unwrap();
        assert!(!is_set(&back));
        // Asked again the next time.
        edit(&mut doc, "/More");
        let (outcome, alerts) = ask(&mut doc, &mut d, &Invocation::new(ids::SAVE));
        assert_eq!((outcome, alerts.len()), (FileOutcome::Cancelled, 1));

        // Desktop: the worker stops before writing, including before replacing
        // a file. Save Anyway uses that snapshot even after another edit.
        let before = fs::read(&aep).unwrap();
        doc.save_on_worker(std::sync::Arc::new(|| {}));
        for accept in [false, true] {
            doc.save().unwrap();
            let deadline = Instant::now() + Duration::from_secs(30);
            while doc.save_question().is_none() {
                assert!(doc.poll_save().is_none() && Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(2));
            }
            assert!(doc.is_saving() && fs::read(&aep).unwrap() == before);
            if accept {
                edit(&mut doc, "/Later");
            }
            doc.answer_save(accept);
            let done = doc.wait_save().unwrap();
            assert_eq!(done.result.is_ok(), accept, "{done:?}");
            assert!(doc.is_dirty());
        }
        back.open(&aep).unwrap();
        assert!(!has(&back, "/Later"));
        let (outcome, note) = save_for_script(&mut doc, &mut d, None, false);
        assert_eq!(outcome, FileOutcome::Saved, "{note}");
        assert!(note.contains("file:trim_start"), "{note}");
        assert!(!doc.is_saving() && !doc.is_dirty());
    }
}
