//! A message in a box of the desktop's, for when BAE has no window to say it in: it cannot start,
//! or its windows are gone. (rfd shows one with `zenity` only, which a KDE desktop does not have.)

use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::{APP_NAME, Launch};

/// A program that has not ended by then shows its box. (Nobody waits for the user: the box is a
/// program of its own, and stays when BAE has ended.)
const COMES_WITHIN: Duration = Duration::from_secs(3);
/// Nobody closes a box this soon: the program could not show it.
const TOO_SOON: Duration = Duration::from_millis(300);

/// Shows `text` in a box. It is on standard error as well, and only there where no desktop is.
pub fn say(title: &str, text: &str) {
    // (Not `eprintln`, which panics where nobody listens any more.)
    let _ = writeln!(std::io::stderr(), "{title}: {text}");
    if crate::recorded(Launch::Message(text.to_owned())) {
        return;
    }
    let set = |name: &&str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    if !["WAYLAND_DISPLAY", "DISPLAY"].iter().any(|name| set(name)) {
        return;
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    match shown_by(programs(&desktop), title, text, |name| name.into()) {
        Some(program) => tracing::info!("said with {program}: {text}"),
        None => tracing::warn!("no program shows a message (kdialog, zenity, notify-send): {text}"),
    }
}

/// The desktop's own first.
fn programs(desktop: &str) -> [&'static str; 3] {
    match desktop.to_ascii_uppercase().contains("KDE") {
        true => ["kdialog", "zenity", "notify-send"],
        false => ["zenity", "kdialog", "notify-send"],
    }
}

/// The first of `programs` that shows the message.
fn shown_by(
    programs: [&'static str; 3],
    title: &str,
    text: &str,
    file: impl Fn(&str) -> PathBuf,
) -> Option<&'static str> {
    programs.into_iter().find(|program| {
        let mut command = Command::new(file(program));
        command.args(arguments(program, title, text));
        shows(command)
    })
}

fn arguments(program: &str, title: &str, text: &str) -> Vec<String> {
    match program {
        "kdialog" => ["--title", title, "--error", text]
            .map(str::to_owned)
            .into(),
        "zenity" => vec![
            "--error".to_owned(),
            "--no-markup".to_owned(),
            "--width=480".to_owned(),
            format!("--title={title}"),
            format!("--text={text}"),
        ],
        // A note, which stays till it is clicked away. (Its text is markup.)
        _ => {
            let text = (text.replace('&', "&amp;").replace('<', "&lt;")).replace('>', "&gt;");
            ["-u", "critical", "-a", APP_NAME, "-i", "dialog-error", "--"]
                .into_iter()
                .chain([title, &text])
                .map(str::to_owned)
                .collect()
        }
    }
}

/// Starts `command`; whether its box is there, or was.
fn shows(mut command: Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let began = Instant::now();
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    loop {
        match child.try_wait() {
            // (kdialog ends by a signal where it finds no screen; zenity says 1, as for a box
            // that was closed.)
            Ok(Some(ended)) => {
                let closed = matches!(ended.code(), Some(0..=125)) && began.elapsed() > TOO_SOON;
                return ended.success() || closed;
            }
            Ok(None) if began.elapsed() < COMES_WITHIN => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => return true,
            Err(_) => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// A stand-in for a program: writes down its arguments, then does `then`.
    fn stand_in(folder: &Path, name: &str, then: &str) {
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}/{name}.said'\n{then}\n",
            folder.display()
        );
        // (Written by another process: a file this one has open for writing cannot be started
        // while a test beside this one starts a program.)
        let written = Command::new("/bin/sh")
            .args([
                "-c",
                "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
                "sh",
            ])
            .arg(script)
            .arg(folder.join(name))
            .status();
        assert!(written.unwrap().success());
    }

    #[test]
    fn a_message_is_shown_by_the_first_program_that_can() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let text = "No graphics card <any> & why.\n\nInstall vulkan-radeon.";
        let say = || {
            for name in ["kdialog", "zenity", "notify-send"] {
                let _ = std::fs::remove_file(folder.join(format!("{name}.said")));
            }
            shown_by(programs("KDE"), "BAE", text, |name| folder.join(name))
        };
        let said = |name: &str| std::fs::read_to_string(folder.join(format!("{name}.said"))).ok();
        assert_eq!(say(), None);

        // Neither kdialog nor zenity: a note, whose markup is no markup.
        stand_in(folder, "notify-send", "exit 0");
        assert_eq!(say(), Some("notify-send"));
        let note = said("notify-send").unwrap();
        assert!(
            note.contains("--\nBAE\nNo graphics card &lt;any&gt; &amp; why.\n\nInstall"),
            "{note}"
        );

        // One that is closed with Esc after a while was seen.
        stand_in(folder, "zenity", "sleep 0.5; exit 1");
        assert_eq!(say(), Some("zenity"));
        assert!(
            said("zenity")
                .unwrap()
                .contains(&format!("--text={text}\n"))
        );
        assert_eq!(said("notify-send"), None);

        // One without a screen shows nothing.
        stand_in(folder, "kdialog", "kill -ABRT $$");
        assert_eq!(say(), Some("zenity"));
        stand_in(folder, "zenity", "exit 1");
        assert_eq!(say(), Some("notify-send"));

        // One that stays open is not waited for.
        stand_in(folder, "kdialog", "exec sleep 6");
        let began = Instant::now();
        assert_eq!(say(), Some("kdialog"));
        assert!(began.elapsed() < Duration::from_secs(5));
        assert_eq!(
            said("kdialog").unwrap(),
            format!("--title\nBAE\n--error\n{text}\n")
        );
        assert_eq!(said("zenity"), None);
    }

    #[test]
    fn the_desktops_own_program_is_asked_first() {
        assert_eq!(programs("KDE")[0], "kdialog");
        assert_eq!(programs("GNOME")[0], "zenity");
        assert_eq!(programs("")[2], "notify-send");
    }
}
