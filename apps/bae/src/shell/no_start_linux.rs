//! What keeps BAE from starting, in a box of the desktop's. Whoever starts it from the menu would
//! see an icon that bounces for a while, and nothing else.

use bae_platform::crash::{self, EmergencyOutcome};
use bae_platform::{APP_NAME, message};

use crate::i18n::tr;

const CRASHED: &str = "BAE stopped while it was starting:";
const NO_WINDOW: &str = "BAE cannot open a window:";
const SILENT: &str = "BAE is running already (process {pid}) and does not answer. Wait a moment, or end that process, then start BAE again.";

pub(crate) const ZH: &[(&str, &str)] = &[
    (CRASHED, "BAE 在启动时出错退出："),
    (NO_WINDOW, "BAE 打不开窗口："),
    (
        SILENT,
        "BAE 已经在运行（进程 {pid}），但没有回应。请稍等，或者结束这个进程，再打开 BAE。",
    ),
];

/// From here on a crash says what it was, until the window shows a picture ([`is_up`]).
pub(super) fn begins() {
    crash::set_farewell(Some(crashed));
}

pub(super) fn is_up() {
    crash::set_farewell(None);
}

fn crashed(why: &str, _: &[EmergencyOutcome]) {
    let report = crash::last_report().map(|file| file.display().to_string());
    let words = [tr(CRASHED), why, &report.unwrap_or_default()].join("\n\n");
    message::say(APP_NAME, words.trim_end());
}

pub(super) fn no_window(why: &str) {
    message::say(APP_NAME, &[tr(NO_WINDOW), why].join("\n\n"));
}

/// The BAE that has the user's lock takes no files.
pub(super) fn other_is_silent(pid: Option<u32>) {
    let pid = pid.map_or("?".to_owned(), |pid| pid.to_string());
    message::say(APP_NAME, &tr(SILENT).replace("{pid}", &pid));
}
