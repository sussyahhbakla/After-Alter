//! Scripts that choose menu commands: `app.executeCommand` does them at once, as After Effects
//! does, whether the script comes from the menu, a script panel, an extension's page or an AE
//! plug-in. The command sees the selection, the time and the comp the script has just set, and
//! the script reads the new layers and the new selection in its next line.

use bae_app::App;
use bae_script::Waits;
use bae_ui::Invocation;
use bae_ui::action::ids;
use bae_ui_motion::script_services::{Desktop, Menus};
use serde_json::Value;

use crate::document::{Document, Outcome};
use crate::files;
use crate::ui::Workspace;

/// Actions that ask for actions: no more in a row.
const DEEP: usize = 8;

/// The app a script runs in: the shell, or the tests' without a window.
pub(crate) trait Host {
    fn app(&self) -> &App;
    fn document(&self) -> &Document;
    fn workspace(&mut self) -> &mut Workspace;
    /// Runs the command `script.run`: the outcome and the report.
    fn run(&mut self, inv: &mut Invocation) -> (Outcome, Value);
    fn dispatch(&mut self, inv: Invocation);
    /// Dispatches `inv` once the script is at its end.
    fn later(&mut self, inv: Invocation);
}

/// Whether `inv` runs a script.
pub(crate) fn runs_script(inv: &Invocation) -> bool {
    inv.id == bae_script::RUN_SCRIPT && inv.params.is_object()
}

/// Runs the script `inv` to its end, or until it waits for something else. `in_page`: an
/// extension's page asked for it, which is in front for After Effects (a click in it is not
/// heard by the dock).
pub(crate) fn run(host: &mut impl Host, mut inv: Invocation, in_page: bool) -> (Outcome, Value) {
    inv.params["waits"] = true.into();
    let desktop = host.app().resource::<Desktop>().cloned();
    let viewer_asked = || desktop.as_ref().is_some_and(Desktop::take_viewer_asked);
    viewer_asked();
    let mut changed = false;
    loop {
        let (outcome, report) = host.run(&mut inv);
        changed |= matches!(outcome, Outcome::Changed);
        let waits = report.get("waits").cloned();
        let Some(waits) = waits.and_then(|w| serde_json::from_value::<Waits>(w).ok()) else {
            let outcome = match outcome {
                Outcome::Unchanged if changed => Outcome::Changed,
                outcome => outcome,
            };
            return (outcome, report);
        };
        // (It opened a comp in the viewer, which is in front then.)
        if viewer_asked() && !in_page {
            let panel = serde_json::json!({ "id": "composition" });
            host.dispatch(Invocation::with_params(ids::OPEN_PANEL, panel));
        }
        choose(host, &waits, in_page);
        waits.goes_on(&mut inv.params);
    }
}

/// Does the menu command the script chose, with all it asks for.
fn choose(host: &mut impl Host, waits: &Waits, in_page: bool) {
    let menus = host.app().resource::<Menus>();
    let chosen = menus.and_then(|menus| {
        let (stage, resources) = (host.document().stage(), host.app().resources());
        menus.chosen(stage, resources, waits.menu, waits.step)
    });
    let Some(inv) = chosen else {
        return;
    };
    // Another project in the open one's place, and what reads all edits before it.
    if files::waits_for_edits(&inv.id) {
        return host.later(inv);
    }
    let front = in_page
        .then(|| host.workspace().step_back(&inv.id))
        .flatten();
    host.dispatch(inv);
    for _ in 0..DEEP {
        let asked = host.workspace().take_invocations();
        if asked.is_empty() {
            break;
        }
        for inv in asked {
            host.dispatch(inv);
        }
    }
    if let Some(front) = front {
        host.workspace().step_forward(front);
    }
    // What the command made is selected.
    if let Some(session) = host.app().resource::<bae_ui_motion::SharedSession>() {
        session.lock().sync(host.document().stage());
    }
}
