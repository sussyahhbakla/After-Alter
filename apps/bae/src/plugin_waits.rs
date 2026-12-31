//! A plug-in that waits for the user in a window that is not shown (a question, a licence, an
//! error, while BAE reads it or draws with it): a line in the corner for as long as it waits,
//! whose link shows the window.

use std::collections::HashSet;
use std::path::PathBuf;

use bae_aex::windows::Waiting;
use bae_ui::{Invocation, tr};

use crate::ui::NoticeAction;

/// The link of the notice.
pub const SHOW: &str = "plugins.show_window";
/// Dismisses the notice for this waiting plug-in window in the current session.
pub const DISMISS: &str = "plugins.dismiss_waiting";

pub const ASKS: &str = "The plug-in {plugin} waits for your answer: {says}";
pub const IS_OPEN: &str = "The plug-in {plugin} has a window open: {says}";
pub const SILENT: &str = "The plug-in {plugin} has a window open";
pub const OPEN: &str = "Open Window";
pub const CLOSE: &str = "Close";

/// The line has so many characters of what is in the window.
const LONGEST: usize = 80;

/// The notices the user has closed: they do not come again for as long as their
/// window waits (#2836). The next time the plug-in waits it is said again.
#[derive(Default)]
pub struct Dismissed {
    entries: HashSet<(PathBuf, String)>,
}

impl Dismissed {
    /// Remembers that the user closed the waiting notice for `(plugin, says)`.
    pub fn dismiss(&mut self, plugin: PathBuf, says: String) {
        self.entries.insert((plugin, says));
    }

    /// The first that waits whose notice was not closed. Notices of windows that
    /// are gone are forgotten.
    pub fn first<'a>(&mut self, waiting: &'a [Waiting]) -> Option<&'a Waiting> {
        self.entries.retain(|(plugin, says)| {
            (waiting.iter()).any(|w| w.plugin == *plugin && w.says == *says)
        });
        waiting
            .iter()
            .find(|w| !self.entries.contains(&(w.plugin.clone(), w.says.clone())))
    }
}

/// The line for `waiting`, and its primary link.
pub fn notice(waiting: &Waiting) -> (String, NoticeAction) {
    let name = waiting.plugin.file_stem().unwrap_or_default();
    let line = match (waiting.says.is_empty(), waiting.asks) {
        (true, _) => tr(SILENT),
        (_, true) => tr(ASKS),
        _ => tr(IS_OPEN),
    };
    let mut says: String = waiting.says.chars().take(LONGEST).collect();
    if says.len() < waiting.says.len() {
        says.push('…');
    }
    let text = line
        .replace("{plugin}", &name.to_string_lossy())
        .replace("{says}", &says);
    let action = NoticeAction {
        label: tr(OPEN).to_owned(),
        invocation: Invocation::with_params(SHOW, serde_json::json!({ "plugin": waiting.plugin })),
    };
    (text, action)
}

/// The dismiss link for `waiting`, paired with [`notice`].
pub fn dismiss_action(waiting: &Waiting) -> NoticeAction {
    NoticeAction {
        label: tr(CLOSE).to_owned(),
        invocation: Invocation::with_params(
            DISMISS,
            serde_json::json!({
                "plugin": waiting.plugin,
                "says": waiting.says,
            }),
        ),
    }
}

/// Notice text together with its open and dismiss actions.
pub fn notice_with_dismiss(waiting: &Waiting) -> (String, NoticeAction, NoticeAction) {
    let (text, action) = notice(waiting);
    (text, action, dismiss_action(waiting))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_that_waits_is_named_with_what_it_says() {
        let mut waiting = Waiting {
            plugin: "folder/Some Glow.aex".into(),
            says: "Some Glow: Enter your licence".into(),
            asks: true,
        };
        let (text, action) = notice(&waiting);
        assert!(text.contains(" Some Glow "), "{text}");
        assert!(text.ends_with("Some Glow: Enter your licence"), "{text}");
        assert_eq!(action.invocation.id, SHOW);
        assert_eq!(action.invocation.params["plugin"], "folder/Some Glow.aex");
        waiting.says = "é".repeat(200);
        let (text, _) = notice(&waiting);
        assert!(
            text.ends_with(&format!("{}…", "é".repeat(LONGEST))),
            "{text}"
        );
        waiting.says.clear();
        assert!(!notice(&waiting).0.contains('{'));
    }

    #[test]
    fn dismissed_waiting_notice_is_skipped_until_prompt_changes() {
        let a = Waiting {
            plugin: "folder/A.aex".into(),
            says: "Enter licence".into(),
            asks: true,
        };
        let b = Waiting {
            plugin: "folder/B.aex".into(),
            says: "Warning".into(),
            asks: false,
        };
        let mut dismissed = Dismissed::default();
        assert_eq!(dismissed.first(&[a.clone(), b.clone()]), Some(&a));

        let dismiss = dismiss_action(&a);
        assert_eq!(dismiss.invocation.id, DISMISS);
        assert_eq!(dismiss.invocation.params["plugin"], "folder/A.aex");
        assert_eq!(dismiss.invocation.params["says"], "Enter licence");

        dismissed.dismiss(a.plugin.clone(), a.says.clone());
        assert_eq!(dismissed.first(&[a.clone(), b.clone()]), Some(&b));
        assert_eq!(dismissed.first(std::slice::from_ref(&a)), None);

        // A different prompt from the same plug-in is still shown.
        let a_new = Waiting {
            says: "New error".into(),
            ..a
        };
        assert_eq!(dismissed.first(std::slice::from_ref(&a_new)), Some(&a_new));

        // Its window went away meanwhile: when it asks the same again, it is said again.
        dismissed.dismiss(a_new.plugin.clone(), a_new.says.clone());
        assert_eq!(dismissed.first(std::slice::from_ref(&a_new)), None);
        assert_eq!(dismissed.first(&[]), None);
        assert_eq!(dismissed.first(std::slice::from_ref(&a_new)), Some(&a_new));
    }
}
