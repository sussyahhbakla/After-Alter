//! Plug-ins that could not be loaded: one short line in the corner however
//! many they are, whose link opens a box with which ones and why. Preferences has
//! them all with the same reasons (`crate::folders`).

use bae_aex::catalog::NotLoaded;
use bae_plugin::{Notice, NoticeKind};
use bae_ui::dialog::{Alert, AlertKind};
use bae_ui::{Invocation, tr};

use crate::ui::NoticeAction;

/// The link of the notice.
pub const SHOW: &str = "plugins.show_not_loaded";

pub const ONE: &str = "1 plug-in could not be loaded";
pub const MANY: &str = "{n} plug-ins could not be loaded";
pub const DETAILS: &str = "Show Why";
pub const INTRO: &str =
    "BAE runs without these plug-ins. Layers that use their effects are shown without them.";
pub const BLOCKED: &str = "macOS blocks it because it was downloaded. Allow it in System Settings > Privacy & Security, then restart BAE.";
pub const CRASHED: &str =
    "It crashed while BAE read its effects. BAE tries it again the next time it starts.";
pub const GAVE_UP: &str = "It crashed each time BAE read its effects. BAE tries it again when the plug-in or BAE is updated, or when you click Search Again in Preferences > Plug-in & Script Folders.";
pub const SILENT: &str = "It did not answer when BAE read its effects: it may be waiting for its licence, or for a part of the system that hangs. BAE tries it again the next time it starts, after all the others.";
pub const LACKS: &str = "It did not start. It asked for parts of After Effects that BAE does not have yet: {suites}. BAE tries it again when the plug-in or BAE is updated.";
pub const RUNNER: &str = "BAE's own program that runs plug-ins (bae-aex-runner) did not start. An antivirus program may have removed or blocked it: allow it there, unpack BAE again and restart it.";
pub const NO_WINE: &str = "Plug-ins for After Effects run with Wine, which is not installed. Install it (in a terminal: sudo pacman -S wine), then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const WINE: &str = "Wine did not run BAE's own program that runs plug-ins (bae-aex-runner.exe): {says}. Update or reinstall Wine, then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const RUNTIME: &str = "This computer does not have Microsoft's libraries it needs: {files}. Install \"Microsoft Visual C++ Redistributable\" (x64) from Microsoft's website, then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const FILES: &str = "These files it needs are missing: {files}. If you copied the plug-in, copy the files that were next to it too, or install it with its installer. Then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const OUTDATED: &str = "A library it needs is there, but too old. Install the newest \"Microsoft Visual C++ Redistributable\" (x64) and update Windows, then restart BAE.";
pub const OTHER_COMPUTER: &str = "It was made for other computers: for a 32-bit system or another processor. Install the version for this computer.";
pub const RUNNER_GONE: &str = "BAE's own program that runs plug-ins (bae-aex-runner.exe) is not there. Install BAE again, then restart it.";
pub const FORBIDDEN: &str = "Windows or an antivirus program does not let it run. Allow it there (on Windows 11 also look at Smart App Control), then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const NO_ACCESS: &str = "BAE may not read it. Give your account the right to read this file or folder, then click Search Again in Preferences > Plug-in & Script Folders.";
pub const LEADS_NOWHERE: &str = "It is an alias, and what it stands for is not there now. Connect its disk or server, then click Search Again in Preferences > Plug-in & Script Folders.";
pub const CLOSED: &str = "Its own window was closed before it was done, for example to sign in or for its licence. To have it ask again, click Search Again in Preferences > Plug-in & Script Folders.";
pub const REFUSED: &str = "It did not start. It says: {says}. See if it works and is activated in After Effects, or install it again with its installer. Then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const REFUSED_WITH: &str = "It did not start and does not say why (error {says}). See if it works and is activated in After Effects, or install it again with its installer. Then click Search Again in Preferences > Plug-in & Script Folders, or restart BAE.";
pub const NO_EFFECT: &str =
    "It has no effect in it that BAE could use. It may be for something else, or damaged.";
pub const MORE: &str = "And {n} more. Preferences > Plug-in & Script Folders has them all.";

/// The box names this many plug-ins.
const LISTED: usize = 8;

/// The plug-ins that failed since the user last looked at them.
#[derive(Default)]
pub struct PluginFailures {
    failed: Vec<Notice>,
    /// Their line was not shown since the last of them.
    untold: bool,
    /// A dialog came over it ([`Self::is_covered`]).
    was_covered: bool,
}

impl PluginFailures {
    /// Takes the load failures out of `notices`; whether there were any.
    pub fn collect(&mut self, notices: &mut Vec<Notice>) -> bool {
        let before = notices.len();
        notices.retain(|notice| {
            if notice.kind != NoticeKind::LoadFailed {
                return true;
            }
            // Again, for example another effect of the same file.
            self.failed.retain(|n| n.plugin != notice.plugin);
            self.failed.push(notice.clone());
            false
        });
        let any = notices.len() < before;
        self.untold |= any;
        self.was_covered &= !any;
        any
    }

    /// A dialog has come over their line while that showed: the box about a project's missing
    /// fonts does a second after it. Nobody can reach the link then, so the line is said once
    /// more when the dialog is closed.
    pub fn is_covered(&mut self) {
        if !std::mem::replace(&mut self.was_covered, true) {
            self.untold = !self.failed.is_empty();
        }
    }

    /// Whether their line is to be shown now, where the user can see it: it is said once.
    pub fn take_news(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if self.untold {
            bae_aex::is_told();
        }
        std::mem::take(&mut self.untold)
    }

    /// The line for all of them, and its link.
    pub fn notice(&self) -> (String, NoticeAction) {
        let text = match self.failed.len() {
            1 => tr(ONE).to_owned(),
            n => tr(MANY).replace("{n}", &n.to_string()),
        };
        let action = NoticeAction {
            label: tr(DETAILS).to_owned(),
            invocation: Invocation::new(SHOW),
        };
        (text, action)
    }

    /// The box behind the link; the next failure starts a new line.
    pub fn take_alert(&mut self) -> Option<Alert> {
        let failed = std::mem::take(self).failed;
        if failed.is_empty() {
            return None;
        }
        let mut text = tr(INTRO).to_owned();
        // Those with one reason together: on Linux without Wine that is all of them.
        let mut reasons: Vec<(String, Vec<&str>)> = Vec::new();
        for notice in failed.iter().take(LISTED) {
            let why = reason(&notice.detail);
            match reasons.iter_mut().find(|(known, _)| *known == why) {
                Some((_, plugins)) => plugins.push(&notice.plugin),
                None => reasons.push((why, vec![&notice.plugin])),
            }
        }
        for (why, plugins) in reasons {
            text += &format!("\n\n{}\n{why}", plugins.join("\n"));
        }
        if failed.len() > LISTED {
            let more = (failed.len() - LISTED).to_string();
            text += &format!("\n\n{}", tr(MORE).replace("{n}", &more));
        }
        Some(Alert::ok(AlertKind::Warning, text))
    }
}

/// Why, in the user's language where BAE knows the cause; otherwise what the
/// plug-in or its host reported.
pub fn reason(detail: &str) -> String {
    let says =
        |text: &str, says: &str| tr(text).replace("{says}", says.trim_end_matches(['.', '。']));
    match NotLoaded::of(detail) {
        Some(NotLoaded::Blocked) => tr(BLOCKED).to_owned(),
        Some(NotLoaded::Crashed) => tr(CRASHED).to_owned(),
        Some(NotLoaded::GaveUp) => tr(GAVE_UP).to_owned(),
        Some(NotLoaded::Silent) => tr(SILENT).to_owned(),
        Some(NotLoaded::Lacks(suites)) => tr(LACKS).replace("{suites}", suites),
        Some(NotLoaded::Runner) => tr(RUNNER).to_owned(),
        Some(NotLoaded::NoWine) => tr(NO_WINE).to_owned(),
        Some(NotLoaded::Wine(what)) => says(WINE, what),
        Some(NotLoaded::Runtime(files)) => tr(RUNTIME).replace("{files}", files),
        Some(NotLoaded::Files(files)) => tr(FILES).replace("{files}", files),
        Some(NotLoaded::Outdated) => tr(OUTDATED).to_owned(),
        Some(NotLoaded::OtherComputer) => tr(OTHER_COMPUTER).to_owned(),
        Some(NotLoaded::RunnerGone) => tr(RUNNER_GONE).to_owned(),
        Some(NotLoaded::Forbidden) => tr(FORBIDDEN).to_owned(),
        Some(NotLoaded::NoAccess) => tr(NO_ACCESS).to_owned(),
        Some(NotLoaded::LeadsNowhere) => tr(LEADS_NOWHERE).to_owned(),
        Some(NotLoaded::Closed) => tr(CLOSED).to_owned(),
        Some(NotLoaded::NoEffect) => tr(NO_EFFECT).to_owned(),
        Some(NotLoaded::Refused(what)) if what.bytes().all(|b| b.is_ascii_digit() || b == b'-') => {
            says(REFUSED_WITH, what)
        }
        Some(NotLoaded::Refused(what)) => says(REFUSED, what),
        None => detail.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(plugin: &str, detail: &str) -> Notice {
        Notice {
            kind: NoticeKind::LoadFailed,
            plugin: plugin.into(),
            detail: detail.into(),
        }
    }

    /// Several failures are one line with their number, and one box that
    /// names each once with its reason; other notices are left alone.
    #[test]
    fn load_failures_are_one_line_and_one_box() {
        let mut failures = PluginFailures::default();
        let crash = Notice {
            kind: NoticeKind::Crashed,
            ..failed("Glow.plugin", "exit code 5")
        };
        let mut notices = vec![crash.clone()];
        assert!(!failures.collect(&mut notices));
        assert_eq!(notices, [crash]);
        assert_eq!(failures.take_alert(), None);

        assert!(failures.collect(&mut vec![failed("Fuse.plugin", "no entry point")]));
        assert_eq!(failures.notice().0, "1 plug-in could not be loaded");
        // More a moment later, one of them again.
        let mut later = vec![
            failed("Fuse.plugin", "bad signature"),
            failed("Warp.plugin", "missing library"),
        ];
        assert!(failures.collect(&mut later));
        assert!(later.is_empty());
        assert!(failures.take_news());
        assert!(!failures.collect(&mut Vec::new()) && !failures.take_news());
        let (text, action) = failures.notice();
        assert_eq!(text, "2 plug-ins could not be loaded");
        assert_eq!(action.invocation.id.as_str(), SHOW);

        let shown = failures.take_alert().unwrap().message;
        assert!(shown.contains("\n\nFuse.plugin\nbad signature"), "{shown}");
        assert!(
            shown.contains("\n\nWarp.plugin\nmissing library"),
            "{shown}"
        );
        assert_eq!(shown.matches("Fuse.plugin").count(), 1, "{shown}");
        // Seen: the next failure is counted from one again.
        assert!(failures.collect(&mut vec![failed("Late.plugin", "late")]));
        assert_eq!(failures.notice().0, "1 plug-in could not be loaded");
    }

    /// The line is said once, but once more when a dialog kept everybody from its link.
    #[test]
    fn a_line_that_a_dialog_covers_is_said_once_more() {
        let mut failures = PluginFailures::default();
        failures.collect(&mut vec![failed("Glow.aex", "no entry point")]);
        assert!(failures.take_news() && !failures.take_news());
        // (Asked in every picture, for as long as the dialog is open.)
        failures.is_covered();
        failures.is_covered();
        assert!(failures.take_news() && !failures.take_news());
        // Not after each dialog that the user opens.
        failures.is_covered();
        assert!(!failures.take_news());
        // Of others that failed since nobody knows yet.
        failures.collect(&mut vec![failed("Warp.aex", "no entry point")]);
        assert!(failures.take_news());
        failures.is_covered();
        assert!(failures.take_news());
        // The dialog may be the box behind the link: they were looked at.
        assert!(failures.take_alert().is_some());
        failures.is_covered();
        assert!(!failures.take_news());
    }

    /// A plug-in that asked for what BAE does not have: the box names it.
    #[test]
    fn the_box_names_what_a_plugin_lacks() {
        let detail = format!(
            "C:/P/Cineware.aex: GLOBAL_SETUP failed (13); {}SP Suites Suite v2",
            bae_aex::catalog::NOT_PROVIDED
        );
        let mut failures = PluginFailures::default();
        failures.collect(&mut vec![failed("Cineware.aex", &detail)]);
        let shown = failures.take_alert().unwrap().message;
        assert!(
            shown.contains("does not have yet: SP Suites Suite v2."),
            "{shown}"
        );
        assert!(!shown.contains("GLOBAL_SETUP"), "{shown}");
    }

    /// Without Wine none of them runs: what to do is said once.
    #[test]
    #[cfg(target_os = "linux")]
    fn plug_ins_without_wine_have_one_reason() {
        let mut failures = PluginFailures::default();
        let without = |name: &str, why: &str| {
            let why = format!("/plug-ins/{name}: cannot start the plug-in runner: {why}");
            failed(name, &why)
        };
        let none = "Wine is not installed";
        failures.collect(&mut vec![
            without("Glow.aex", none),
            without(
                "Broken.aex",
                "Wine did not run it (could not load kernel32.dll)",
            ),
            without("Warp.aex", none),
        ]);
        assert_eq!(failures.notice().0, "3 plug-ins could not be loaded");
        let shown = failures.take_alert().unwrap().message;
        let of_all = "\n\nGlow.aex\nWarp.aex\nPlug-ins for After Effects run with Wine";
        assert!(shown.contains(of_all), "{shown}");
        assert_eq!(shown.matches("sudo pacman -S wine").count(), 1, "{shown}");
        // Where it is there and does not work, its own words are said.
        assert!(shown.contains("(could not load kernel32.dll)"), "{shown}");
        // A BAE that lacks its own program is another matter.
        let missing = "cannot start the plug-in runner: it is not there";
        assert_eq!(reason(missing), RUNNER);
    }

    /// What to do is said with the cause.
    #[test]
    fn a_cause_comes_with_what_to_do() {
        let runtime = |files: &str| {
            let needs = bae_aex::catalog::NOT_HERE;
            format!("C:/P/X.aex: it cannot be loaded; {needs}{files}")
        };
        let setup = |said: &str| format!("C:/P/X.aex: GLOBAL_SETUP failed {said}");
        for (detail, says) in [
            (
                runtime("MSVCP140.dll"),
                "libraries it needs: MSVCP140.dll. Install",
            ),
            (
                runtime("beside.dll"),
                "it needs are missing: beside.dll. If you copied",
            ),
            (setup("(513): No licence."), "It says: No licence. See if"),
            (setup("(513)"), "(error 513)"),
            (setup("(512)"), "window was closed"),
        ] {
            let reason = reason(&detail);
            assert!(reason.contains(says), "{detail}: {reason}");
            assert!(reason.contains("Search Again"), "{reason}");
        }
    }

    /// Nor does the box repeat a reason: without BAE's own program for them none runs.
    #[test]
    fn a_reason_that_several_have_is_said_once() {
        let mut failures = PluginFailures::default();
        let none_runs = |plugin: &str| {
            let why = bae_aex::catalog::RUNNER_GONE;
            failed(plugin, &format!("/home/me/plug-ins/{plugin}: {why}"))
        };
        failures.collect(&mut vec![
            none_runs("Glow.aex"),
            none_runs("Warp.aex"),
            failed("Fuse.plugin", "broken"),
        ]);
        let shown = failures.take_alert().unwrap().message;
        let glow = format!("\n\nGlow.aex\nWarp.aex\n{RUNNER_GONE}\n\nFuse.plugin\nbroken");
        assert!(shown.ends_with(&glow), "{shown}");
    }

    /// The box stays on the screen with a folder full of broken plug-ins.
    #[test]
    fn the_box_names_a_few_and_counts_the_rest() {
        let mut failures = PluginFailures::default();
        let mut notices = (0..20)
            .map(|i| failed(&format!("P{i}.plugin"), "broken"))
            .collect();
        failures.collect(&mut notices);
        let shown = failures.take_alert().unwrap().message;
        assert_eq!(shown.matches(".plugin").count(), LISTED);
        assert!(shown.contains("And 12 more."), "{shown}");
    }
}
