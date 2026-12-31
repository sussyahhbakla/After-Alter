//! Stand-ins for the programs of a Mac that scripts start.
//!
//! Scripts are told that they run on a Mac: they know only two systems, and the paths of that one
//! are as on Linux. So some of them open pages with `open` and copy texts with `pbcopy`.

use std::path::{Path, PathBuf};

const PROGRAM: &str = include_str!("mac_commands.sh");
/// It does what the name says that it is started by.
const NAMES: [&str; 5] = ["afplay", "open", "osascript", "pbcopy", "pbpaste"];

/// `PATH` for a command of a script: what is installed, and after it a folder with the
/// stand-ins.
pub fn path() -> std::ffi::OsString {
    let set = std::env::var_os("PATH").filter(|path| !path.is_empty());
    let mut path = set.unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into());
    let made = crate::AppDirs::resolve()
        .map_err(std::io::Error::other)
        .and_then(|dirs| folder_in(&dirs.cache));
    match made {
        Ok(folder) => {
            path.push(":");
            path.push(folder);
        }
        Err(error) => tracing::warn!("no stand-ins for the programs of a Mac: {error}"),
    }
    path
}

/// The folder in the cache folder, which somebody may have emptied.
fn folder_in(cache: &Path) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    let folder = cache.join("mac-commands");
    let program = folder.join("run");
    if !std::fs::read(&program).is_ok_and(|text| text == PROGRAM.as_bytes()) {
        std::fs::create_dir_all(&folder)?;
        crate::settings::write_atomic(&program, PROGRAM.as_bytes())?;
    }
    // (Also where a BAE was killed that had only written it.)
    if std::fs::metadata(&program)?.permissions().mode() & 0o100 == 0 && std::env::var_os("BAE_RED").is_none() { // RED
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))?;
    }
    for name in NAMES {
        let link = folder.join(name);
        // (Another BAE may be making it, too.)
        if !link.exists() && symlink("run", &link).is_err() && !link.exists() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    /// Runs `command` where the programs `there` are installed, which note what they are given:
    /// what it printed, its errors last, and the notes.
    fn run(there: &[&str], command: &str) -> (String, String) {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let (bin, notes) = (dir.path().join("bin"), dir.path().join("notes"));
        std::fs::create_dir(&bin).unwrap();
        for tool in ["od", "tr", "sed", "cat", "realpath", "dirname", "touch"] {
            let system = ["/usr/bin", "/bin"].map(|d| Path::new(d).join(tool));
            let system = system.iter().find(|p| p.exists()).unwrap();
            std::os::unix::fs::symlink(system, bin.join(tool)).unwrap();
        }
        for name in there {
            let (name, rest) = name.split_once(' ').unwrap_or((name, ""));
            let file = bin.join(name);
            let text = format!(
                "#!/bin/sh\n{{ printf '%s' {name}; printf ' [%s]' \"$@\"; echo; }} >>'{}'\n{rest}\n",
                notes.display()
            );
            std::fs::write(&file, text).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let stand_ins = folder_in(&dir.path().join("cache")).unwrap();
        // (A program that another test starts just now has what was written still open, and
        // nothing runs until it lets go.)
        let new = there
            .iter()
            .map(|name| bin.join(name.split(' ').next().unwrap()));
        for new in new.chain([stand_ins.join("open")]) {
            let run = || {
                Command::new(&new)
                    .current_dir(&bin)
                    .stdin(Stdio::null())
                    .output()
            };
            let busy = |e: std::io::Error| e.kind() == std::io::ErrorKind::ExecutableFileBusy;
            while run().is_err_and(busy) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        _ = std::fs::remove_file(&notes);
        let path = format!("{}:{}", bin.display(), stand_ins.display());
        // (What is opened is not waited for, but it has the pipe for as long as it runs.)
        let command = format!("exec 3>&1; cd '{}'; {command}", dir.path().display());
        let out = Command::new("/bin/sh")
            .args(["-c", &command])
            .env_clear()
            .env("PATH", path)
            .env("WAYLAND_DISPLAY", "wayland-0")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let said = [out.stdout, out.stderr].concat();
        let here = dir.path().to_str().unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace(here, "@");
        let notes = std::fs::read(&notes).unwrap_or_default();
        (
            text(&said).trim_end().to_owned(),
            text(&notes).trim_end().to_owned(),
        )
    }

    #[test]
    fn pages_and_files_are_opened() {
        let opened = |command: &str| run(&["xdg-open"], command);
        let page = "xdg-open [https://example.com/a b?c=1&d]";
        for command in [
            r#"open "https://example.com/a b?c=1&d""#,
            r#"open -a "Google Chrome" "https://example.com/a b?c=1&d""#,
            r#"osascript -e 'open location "https://example.com/a b?c=1&d"'"#,
        ] {
            assert_eq!(opened(command), (String::new(), page.into()), "{command}");
        }
        assert_eq!(opened("open .").1, "xdg-open [.]");
        let (said, notes) = opened("open 'no such file.mov'");
        assert_eq!(said, "open: The file no such file.mov does not exist.");
        assert_eq!(notes, "");
        let (said, _) = opened("open -a 'Adobe Media Encoder'");
        assert_eq!(
            said,
            "open: Unable to find application named 'Adobe Media Encoder'"
        );
        // A program that is installed goes first.
        assert_eq!(run(&["open"], "open -a X").1, "open [-a] [X]");
    }

    #[test]
    fn files_are_shown_in_their_folder() {
        let file = "touch 'ä, b.mov'; ";
        let asked = |there: &[&str], command: &str| run(there, &format!("{file}{command}"));
        let (_, notes) = asked(&["dbus-send", "xdg-open"], "open -R 'ä, b.mov'");
        assert!(notes.starts_with("dbus-send [--session]"), "{notes}");
        assert!(!notes.contains("xdg-open"), "{notes}");
        let uri = notes.split("array:string:").nth(1).unwrap();
        let uri = uri.split(']').next().unwrap();
        assert!(uri.starts_with("file:///"), "{uri}");
        assert!(uri.ends_with("/%c3%a4%2c%20%62%2e%6d%6f%76"), "{uri}");
        // A file manager that does not know how opens the folder.
        let (_, notes) = asked(&["dbus-send exit 1", "xdg-open"], "open -R 'ä, b.mov'");
        assert!(notes.ends_with("xdg-open [@]"), "{notes}");
        let finder = r#"osascript -e 'tell application "Finder" to reveal POSIX file "ä, b.mov"'"#;
        assert!(asked(&["dbus-send"], finder).1.contains("ShowItems"));
    }

    #[test]
    fn texts_are_copied_and_sounds_played() {
        let (_, notes) = run(
            &["wl-copy cat >copied"],
            "printf 'a b' | pbcopy; cat copied",
        );
        assert_eq!(notes, "wl-copy []");
        assert_eq!(
            run(
                &["wl-copy cat >copied"],
                "printf 'a\n b' | pbcopy; cat copied"
            )
            .0,
            "a\n b"
        );
        assert_eq!(run(&["wl-paste printf 'x\\ny'"], "pbpaste").0, "x\ny");
        let none = "pbcopy: The clipboard needs wl-clipboard or xclip.";
        assert_eq!(run(&[], "echo a | pbcopy").0, none);
        let play = "touch a.wav; afplay -v 0.5 a.wav";
        assert_eq!(run(&["pw-play", "paplay"], play).1, "pw-play [a.wav]");
        assert_eq!(run(&["paplay"], play).1, "paplay [a.wav]");
        let gone = "afplay: The file gone.wav does not exist.";
        assert_eq!(run(&["pw-play"], "afplay gone.wav").0, gone);
    }

    #[test]
    fn single_commands_of_apple_script_run() {
        let says = |there: &[&str], script: &str| run(there, &format!("osascript {script}"));
        assert_eq!(
            says(&[], r#"-e 'do shell script "echo \"a  b\" | tr a c"'"#).0,
            "c  b"
        );
        let from_stdin = "<<EOF\ntell application \"X\"\ndo shell script \"echo 1\"\nend tell\nEOF";
        assert_eq!(says(&[], from_stdin).0, "1");
        let dialog = r#"-e 'display dialog "Go \"on\"?" buttons {"No", "Yes"} default button 2'"#;
        let (said, asked) = says(&["kdialog"], dialog);
        assert_eq!(said, "button returned:Yes");
        assert_eq!(
            asked,
            r#"kdialog [--title] [] [--yes-label] [Yes] [--no-label] [No] [--yesno] [Go "on"?]"#
        );
        assert_eq!(says(&["zenity exit 1"], dialog).0, "button returned:No");
        let plain = r#"-e 'display dialog "Go?" with title "T"'"#;
        let canceled = "osascript: execution error: User canceled. (-128)";
        assert_eq!(says(&["kdialog exit 1"], plain).0, canceled);
        let (said, asked) = says(&["kdialog"], plain);
        assert_eq!(said, "button returned:OK");
        assert!(asked.contains("[--title] [T]"), "{asked}");
        let name = r#"-e 'display dialog "Name?" default answer "me"'"#;
        assert_eq!(
            says(&["kdialog echo you"], name).0,
            "button returned:OK, text returned:you"
        );
        let (_, told) = says(
            &["notify-send"],
            r#"-e 'display notification "Done" with title "BAE"'"#,
        );
        assert_eq!(told, "notify-send [--] [BAE] [Done]");
        // Anything else is refused in plain words, also what is only half of it.
        for script in [
            r#"-e 'tell application "Finder" to activate'"#,
            r#"-e 'do shell script "echo " & quoted form of "a"'"#,
        ] {
            let (said, _) = says(&[], script);
            let refused = "osascript: AppleScript cannot run on Linux: ";
            assert!(said.starts_with(refused), "{said}");
        }
        let root = r#"-e 'do shell script "ls" with administrator privileges'"#;
        assert_eq!(
            says(&[], root).0,
            "osascript: Rights of an administrator are not asked for."
        );
    }

    /// Made once, and again when it is gone, of another version or not finished.
    #[test]
    fn the_stand_ins_are_kept_up_to_date() {
        use std::os::unix::fs::PermissionsExt as _;
        let cache = tempfile::tempdir().unwrap();
        let folder = folder_in(cache.path()).unwrap();
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
        assert!(NAMES.iter().all(|name| read(name) == PROGRAM));
        std::fs::write(folder.join("run"), "old").unwrap();
        std::fs::remove_file(folder.join("open")).unwrap();
        folder_in(cache.path()).unwrap();
        assert!(NAMES.iter().all(|name| read(name) == PROGRAM));
        let written = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(folder.join("run"), written).unwrap();
        folder_in(cache.path()).unwrap();
        let mode = std::fs::metadata(folder.join("open")).unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o755);
    }
}
