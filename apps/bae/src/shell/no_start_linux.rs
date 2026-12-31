//! What keeps BAE from starting, in a box of the desktop's. Whoever starts it from the menu would
//! see an icon that bounces for a while, and nothing else.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use bae_platform::crash::{self, EmergencyOutcome};
use bae_platform::{APP_NAME, message};

use crate::i18n::tr;

const CRASHED: &str = "BAE stopped while it was starting:";
const DRIVER: &str = "BAE stopped while the graphics driver was starting.\n\nIf the system was updated since the computer was started, restart the computer. Otherwise install the newest driver of the graphics card. The command “bae report” in a terminal names the card and its drivers.";
const NO_WINDOW: &str = "BAE cannot open a window:";
const SILENT: &str = "BAE is running already (process {pid}) and does not answer. Wait a moment, or end that process, then start BAE again.";
const NOT_AGAIN: &str = "BAE could not start again: {reason}. Start it from the menu.";

pub(crate) const ZH: &[(&str, &str)] = &[
    (CRASHED, "BAE 在启动时出错退出："),
    (
        DRIVER,
        "BAE 在启动显卡驱动时意外退出。\n\n如果开机后更新过系统，请重新启动电脑；否则请安装最新的显卡驱动。在终端中运行“bae report”可以查看显卡及其驱动。",
    ),
    (NO_WINDOW, "BAE 打不开窗口："),
    (
        SILENT,
        "BAE 已经在运行（进程 {pid}），但没有回应。请稍等，或者结束这个进程，再打开 BAE。",
    ),
    (NOT_AGAIN, "BAE 没能重新启动：{reason}。请从菜单中打开它。"),
];

/// From here on a crash says what it was, until the window shows a picture ([`is_up`]).
pub(super) fn begins() {
    crash::set_farewell(Some(crashed));
}

static WATCH: Mutex<Option<message::Watch>> = Mutex::new(None);
/// What crashed is a library's code, not BAE's.
static IN_A_LIBRARY: AtomicBool = AtomicBool::new(false);

/// The graphics driver starts next. One that crashes can take BAE with it before [`crashed`] is there.
pub(super) fn opens_driver() {
    match message::watch(tr(DRIVER)) {
        Ok(watch) => *WATCH.lock().unwrap_or_else(PoisonError::into_inner) = Some(watch),
        Err(error) => tracing::warn!("nobody tells of a graphics driver that crashes: {error}"),
    }
    // (Another thread has crashed meanwhile and shows its box: BAE ends in a moment, and this would
    // be a second one.)
    if crash::last_report().is_some() {
        drop((WATCH.lock().unwrap_or_else(PoisonError::into_inner)).take());
    }
}

/// The window shows a picture, or BAE ends as it should.
pub(super) fn is_up() {
    crash::set_farewell(None);
    drop((WATCH.lock().unwrap_or_else(PoisonError::into_inner)).take());
}

/// A library crashes, which is told as [`crashed`] in a moment.
pub(super) fn library_crashes() {
    IN_A_LIBRARY.store(true, Ordering::Release);
}

fn crashed(why: &str, _: &[EmergencyOutcome]) {
    // (It is told here.)
    let watch = WATCH.try_lock().ok().and_then(|mut watch| watch.take());
    let report = crash::last_report().map(|file| file.display().to_string());
    let is_driver = watch.is_some() && IN_A_LIBRARY.load(Ordering::Acquire);
    message::say(APP_NAME, &last_words(is_driver, why, report.as_deref()));
}

/// (Something can be done about a driver that crashes.)
fn last_words(is_driver: bool, why: &str, report: Option<&str>) -> String {
    let begins = tr(if is_driver { DRIVER } else { CRASHED });
    let words = [Some(begins), Some(why), report].into_iter().flatten();
    words.collect::<Vec<_>>().join("\n\n")
}

pub(super) fn no_window(why: &str) {
    message::say(APP_NAME, &[tr(NO_WINDOW), reason(why)].join("\n\n"));
}

/// What winit says without where in its code that is: `os error at /…/mod.rs:765: neither …`.
fn reason(why: &str) -> &str {
    let place = why.strip_prefix("os error at ");
    let reason = place.and_then(|place| place.split_once(": "));
    reason.map_or(why, |(_, reason)| reason)
}

/// The BAE that has the user's lock takes no files.
pub(super) fn other_is_silent(pid: Option<u32>) {
    let pid = pid.map_or("?".to_owned(), |pid| pid.to_string());
    message::say(APP_NAME, &tr(SILENT).replace("{pid}", &pid));
}

/// BAE ended to start again, and does not.
pub(super) fn not_again(why: &str) {
    message::say(APP_NAME, &tr(NOT_AGAIN).replace("{reason}", why));
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_reason_is_without_its_place_in_the_code() {
        let whole = "os error at /a b/winit-0.30.13/src/linux/mod.rs:765: neither A: nor B";
        assert_eq!(super::reason(whole), "neither A: nor B");
        for other in ["Exit Failure: 1", "os error at the end", ""] {
            assert_eq!(super::reason(other), other);
        }
    }

    #[test]
    fn what_can_be_done_about_a_driver_is_said_first() {
        let why = "a crash in libvulkan_radeon.so+0x1 (SIGSEGV)";
        let driver = super::last_words(true, why, Some("/a/crash.txt"));
        let expected = format!("{}\n\n{why}\n\n/a/crash.txt", super::tr(super::DRIVER));
        assert_eq!(driver, expected);
        let other = super::last_words(false, "no such layer", None);
        let expected = format!("{}\n\nno such layer", super::tr(super::CRASHED));
        assert_eq!(other, expected);
    }

    #[test]
    fn a_cause_that_is_named_already_is_not_told_again() {
        let error = anyhow::anyhow!("no driver").context("no surface: no driver");
        let told = super::super::told_once(&error.context("no window"));
        assert_eq!(told, "no window: no surface: no driver");
    }
}
