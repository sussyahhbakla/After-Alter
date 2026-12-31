//! Scripts in the shell: what they choose from the menus is done before they go on
//! ([`crate::script_commands`]).

use super::*;
use crate::script_commands::{self, Host};

struct ForScript<'a> {
    shell: &'a mut Shell,
    event_loop: &'a ActiveEventLoop,
    /// AE plug-ins hear of what it does to their parameters ([`Shell::run_watched`]).
    watched: bool,
}

impl Host for ForScript<'_> {
    fn app(&self) -> &bae_app::App {
        &self.shell.app
    }

    fn document(&self) -> &Document {
        &self.shell.document
    }

    fn workspace(&mut self) -> &mut Workspace {
        &mut self.shell.workspace
    }

    fn run(&mut self, inv: &mut Invocation) -> (Outcome, serde_json::Value) {
        match self.watched {
            true => self.shell.run_watched(inv),
            false => self.shell.document.run_with_output(inv),
        }
    }

    fn dispatch(&mut self, inv: Invocation) {
        self.shell.dispatch(self.event_loop, inv);
    }

    fn later(&mut self, inv: Invocation) {
        self.shell.pending.push(inv);
    }
}

impl Shell {
    /// [`Self::run_watched`]; a script with the menu commands it chooses.
    pub(super) fn run_to_its_end(
        &mut self,
        event_loop: &ActiveEventLoop,
        inv: &mut Invocation,
    ) -> (Outcome, serde_json::Value) {
        if !script_commands::runs_script(inv) {
            return self.run_watched(inv);
        }
        let mut host = ForScript {
            shell: self,
            event_loop,
            watched: true,
        };
        script_commands::run(&mut host, inv.clone(), false)
    }

    /// Runs a script of an extension's page (`in_page`) or an AE plug-in with the menu
    /// commands it chooses, and shows its alerts: whether the project is another, and the
    /// report.
    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn run_session_script(
        &mut self,
        event_loop: &ActiveEventLoop,
        params: serde_json::Value,
        in_page: bool,
    ) -> (bool, Result<bae_script::ScriptReport, String>) {
        let mut host = ForScript {
            shell: self,
            event_loop,
            watched: false,
        };
        let inv = Invocation::with_params(bae_script::RUN_SCRIPT, params);
        let (outcome, output) = script_commands::run(&mut host, inv, in_page);
        let report = serde_json::from_value::<bae_script::ScriptReport>(output);
        for alert in report.iter().flat_map(|r| &r.alerts) {
            self.workspace.alert(PendingAlert::new(Alert::ok(
                AlertKind::Warning,
                alert.as_str(),
            )));
        }
        let changed = matches!(outcome, Outcome::Changed);
        (changed, report.map_err(|e| e.to_string()))
    }
}
