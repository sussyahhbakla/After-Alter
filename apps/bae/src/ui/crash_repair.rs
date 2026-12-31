//! AE's Crash Repair Options: the launch after a crash asks how to go on. BAE
//! draws it itself, the same on every platform (title, text and buttons in
//! AE 26's words), and adds Open Project when the crash left a recovery copy that is there.

use std::path::{Path, PathBuf};

use crate::i18n::tr;
use bae_ui::dialog;
use egui::{Align, Layout, vec2};

/// The Settings-style host request the shell answers by restarting in Safe Mode.
pub const START_IN_SAFE_MODE: &str = "crash_repair.start_in_safe_mode";

/// The text: AE 26's crash alert, with what BAE's Safe Mode does.
pub const MESSAGE: &str = "We detected a crash in your last session. Crashes can potentially be caused by faulty plugins. We recommend starting a Safe Mode session in order to diagnose the problem. During a Safe Mode session installed plugins are not loaded.";
/// The text instead where no plug-in is to blame: the graphics card stopped.
pub const CARD_MESSAGE: &str =
    "The graphics driver stopped in your last session, and BAE had to end.";
/// The recovery copy line (AE 26's words from its crash alert).
pub const COPY_SAVED: &str = "A copy of your project was saved at: {path}.";

/// What the user chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    StartInSafeMode,
    OpenCopy(PathBuf),
    Continue,
}

/// The dialog while it is open.
#[derive(Debug, Clone)]
pub struct CrashRepair {
    copy: Option<PathBuf>,
    there: bool,
    card: bool,
}

impl CrashRepair {
    /// `copy`: the recovery copy the crash wrote; `there`: that is on disk (else its disk may
    /// come later, and the user knows where it is); `card`: it was the graphics card.
    pub fn new(copy: Option<PathBuf>, there: bool, card: bool) -> Self {
        Self { copy, there, card }
    }

    /// The copy that Open Project opens.
    pub fn offers(&self) -> Option<&Path> {
        self.copy.as_deref().filter(|_| self.there)
    }

    /// Draws the dialog; the choice once a button (or Enter / Esc / the close
    /// button, which mean Continue) closes it.
    pub fn show(&self, ctx: &egui::Context) -> Option<Choice> {
        let id = egui::Id::new("bae.crash-repair-options");
        let shown = dialog::window(ctx, id, tr("Crash Repair Options"), |ui| {
            ui.set_max_width(460.0);
            ui.label(tr(if self.card { CARD_MESSAGE } else { MESSAGE }));
            if let Some(copy) = &self.copy {
                ui.add_space(4.0);
                ui.label(tr(COPY_SAVED).replace("{path}", &copy.display().to_string()));
            }
            ui.add_space(8.0);
            let mut choice = None;
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 24.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    // Right to left: Continue (the default) is the rightmost.
                    let button = |ui: &mut egui::Ui, label: &str, default: bool| {
                        bae_ui::dialog::pill_width(ui, tr(label), default, true, 72.0)
                    };
                    if button(ui, "Continue", true).clicked() {
                        choice = Some(Choice::Continue);
                    }
                    if let Some(copy) = self.offers()
                        && button(ui, "Open Project", false).clicked()
                    {
                        choice = Some(Choice::OpenCopy(copy.to_owned()));
                    }
                    if button(ui, "Start in Safe Mode", false).clicked() {
                        choice = Some(Choice::StartInSafeMode);
                    }
                },
            );
            choice.or_else(|| {
                (dialog::keys(ui.ctx(), true) != dialog::Outcome::None).then_some(Choice::Continue)
            })
        });
        match shown {
            Some(choice) => choice,
            None if dialog::closed_by_title_bar(ctx, id) => Some(Choice::Continue),
            None => None,
        }
    }
}
