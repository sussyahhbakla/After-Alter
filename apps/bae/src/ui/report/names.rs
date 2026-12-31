//! Whose folders they are and what is in them is nobody's business: the paths in a report of a
//! problem without the names that the user gave.

use std::path::Path;

/// The folders of the system itself, by their first name (`/org/freedesktop/…` are its services).
const SYSTEM: &[&str] = &[
    "app", "bin", "boot", "dev", "etc", "lib", "lib32", "lib64", "nix", "opt", "org", "proc",
    "run", "rustc", "sbin", "sys", "usr", "var",
];
/// In these are the users' folders and disks, and what programs hand on of their files.
const USERS: &[&str] = &[
    "/home",
    "/media",
    "/mnt",
    "/root",
    "/run/media",
    "/run/user",
    "/tmp",
    "/var/home",
    "/var/tmp",
];
/// Where the paths within a project begin (`/comps/main/layers/title`), and what of them the user
/// gave no name.
const PROJECT: &[&str] = &["artboards", "assets", "comps", "project"];
const PARTS: &[&str] = &["animators", "effects", "layers", "masks", "solids"];

/// `text` with only the kind of file of each path (`~/….mov`, `/mnt/….mov`), but for BAE's own
/// folders (`~/.cache/bae/media/…`) and those of the system.
pub fn left_out(text: &str, home: &str) -> String {
    match home.trim_end_matches('/') {
        "" => elsewhere(text),
        home => elsewhere(&at_home(text, home)),
    }
}

/// `text` without what the paths in the folder `home` say; it is called `~` there.
fn at_home(text: &str, home: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(home) {
        clean.push_str(&rest[..at]);
        let before = clean.chars().next_back();
        rest = &rest[at + home.len()..];
        // (`/home/ann` is not the beginning of `/home/anna`, `/home/ann.old` or "/home/ann (old)".)
        let in_name = |c: char| c.is_alphanumeric() || "-_".contains(c);
        let quoted = closes(before).is_some_and(|quote| !rest.starts_with(['/', quote]));
        if quoted || rest.trim_start_matches('.').starts_with(in_name) {
            clean.push_str(home);
            continue;
        }
        clean.push('~');
        if rest.starts_with('/') {
            let end = path_end(rest, before);
            clean.push_str(&kept(&rest[..end]));
            rest = &rest[end..];
        }
    }
    clean.push_str(rest);
    clean
}

/// `text` without what the other paths say, but for the system's, and without the names in those
/// within a project (`/comps/…/layers/…`).
fn elsewhere(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['/', '\\']) {
        clean.push_str(&rest[..at]);
        rest = &rest[at..];
        let taken = match rest.starts_with('/') {
            true => path(&clean, rest),
            false => windows_path(&clean, rest),
        };
        // (Else it is in the middle of one, or a page of the web, or `I/O`.)
        let (stays, end) = taken.unwrap_or_else(|| (rest[..1].to_owned(), 1));
        clean.push_str(&stays);
        rest = &rest[end..];
    }
    clean.push_str(rest);
    clean
}

/// What stays of the path that `rest` begins with, and how long it is; `before` is the text before
/// it. `None`: there begins none.
fn path(before: &str, rest: &str) -> Option<(String, usize)> {
    let in_name = |c: char| c.is_alphanumeric() || "._".contains(c);
    let last = before.chars().next_back();
    // (`file:///data/a.mov`, `smb://nas/a.mov`)
    let kind = before.strip_suffix("://").or(before.strip_suffix(":/"));
    let begins = match kind {
        Some(kind) => !kind.ends_with("http") && !kind.ends_with("https"),
        None => !last.is_some_and(|c| c.is_alphanumeric() || "~._-…/\\)]}+*%".contains(c)),
    };
    if !begins || !rest[1..].starts_with(in_name) {
        return None;
    }
    let end = path_end(rest, last);
    let path = &rest[..end];
    let below = |folder: &&&str| {
        let below = path.strip_prefix(**folder);
        below.is_some_and(|below| below.starts_with('/'))
    };
    if let Some(folder) = USERS.iter().find(below) {
        return Some((format!("{folder}{}", kept(&path[folder.len()..])), end));
    }
    // (What has a name in a project is called by letters, digits, `_` and `-`.)
    let in_name = |c: char| c.is_alphanumeric() || "_-".contains(c);
    let first = path[1..].split(|c| !in_name(c)).next().unwrap_or_default();
    if PROJECT.contains(&first) {
        let end = path.find(|c| c != '/' && !in_name(c)).unwrap_or(end);
        return Some((in_project(&path[..end]), end));
    }
    if SYSTEM.contains(&first) || !path[1..].contains(['/', '.']) {
        return None;
    }
    Some((kept(path), end))
}

/// The same for `C:\Films\a.mov` and `\\nas\a.mov`, which a project from Windows has.
fn windows_path(before: &str, rest: &str) -> Option<(String, usize)> {
    let mut before = before.chars().rev();
    let mut last = before.next();
    let disk = last == Some(':') && before.next().is_some_and(|c| c.is_ascii_alphabetic());
    if disk {
        last = before.next();
    }
    let begins = disk || rest.starts_with(r"\\");
    let within = last.is_some_and(|c| c.is_alphanumeric() || c == '\\');
    let name = rest.trim_start_matches('\\');
    if !begins || within || !name.starts_with(char::is_alphanumeric) {
        return None;
    }
    let end = path_end(rest, last);
    Some((kept(&rest[..end].replace('\\', "/")), end))
}

/// What a path ends with that begins after `before`.
fn closes(before: Option<char>) -> Option<char> {
    match before? {
        quote @ ('"' | '\'' | '`') => Some(quote),
        '“' => Some('”'),
        '‘' => Some('’'),
        '(' => Some(')'),
        _ => None,
    }
}

/// How long the path is that `rest` begins with, after `before`.
fn path_end(rest: &str, before: Option<char>) -> usize {
    let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
    // It ends with the quote or the bracket it began with. (The last one: a name can have some,
    // too.)
    if let Some(end) = closes(before).and_then(|quote| line.rfind(quote)) {
        return end;
    }
    // Else where the log goes on with something else about the message.
    let fields = [" error=", " thread=", " location=", " source="];
    let field = fields.iter().filter_map(|field| line.find(field)).min();
    let line = &line[..field.unwrap_or(line.len())];
    // Or with a reason. A name can have `: ` in it, too: the last one behind the ending of a file,
    // or the last one of all.
    let reasons = line.match_indices(": ").map(|(at, _)| at);
    let (files, others): (Vec<_>, Vec<_>) = reasons.partition(|at| ends_as_file(&line[..*at]));
    let end = files.last().or(others.last());
    end.copied().unwrap_or(line.len())
}

/// Whether `path` ends with something like `.mov` or `.rs:12:5`.
fn ends_as_file(path: &str) -> bool {
    let path = path.trim_end_matches(|c: char| c.is_ascii_digit() || c == ':');
    let kind = path.rsplit_once('.').map_or("", |(_, kind)| kind);
    (2..=8).contains(&kind.len()) && kind.chars().all(|c| c.is_ascii_alphanumeric())
}

/// What stays of the path of something within a project. (What comes below `effects` is called
/// after the effect.)
fn in_project(path: &str) -> String {
    let (mut clean, mut before) = (String::new(), "effects");
    for part in path.split('/').skip(1) {
        let known = before == "effects" || PARTS.contains(&part);
        clean.push('/');
        clean.push_str(if known { part } else { "…" });
        before = part;
    }
    clean
}

/// What stays of `path`, which begins with `/` below such a folder.
fn kept(path: &str) -> String {
    // (The source of a library, where BAE was built by hand: everybody knows it.)
    let library = path.split_once("/registry/src/");
    if let Some((_, file)) = library.and_then(|(_, file)| file.split_once('/')) {
        return format!("/…/{file}");
    }
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    let hidden = parts.first().is_some_and(|part| part.starts_with('.'));
    let own = parts.iter().position(|part| *part == "bae");
    let keep = match (hidden, own) {
        (true, Some(own)) => (own + 2).min(parts.len()),
        (true, None) => 1,
        (false, _) => 0,
    };
    let mut kept: String = parts[..keep]
        .iter()
        .map(|part| format!("/{part}"))
        .collect();
    if keep < parts.len() {
        kept.push_str("/…");
        let kind = Path::new(path).extension().and_then(|kind| kind.to_str());
        let known = |kind: &&str| kind.len() <= 8 && kind.chars().all(char::is_alphanumeric);
        if let Some(kind) = kind.filter(known) {
            kept.push_str(&format!(".{kind}"));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_does_not_say_whose_files_they_are() {
        for (line, clean) in [
            ("/home/ann", "~"),
            ("nothing in /home/ann.", "nothing in ~."),
            ("/home/ann/.local/state/bae/logs", "~/.local/state/bae/logs"),
            (
                "/home/ann/.local/share/bae/autosave/For Anna.bae: full",
                "~/.local/share/bae/autosave/….bae: full",
            ),
            (
                "/home/ann/.cache/bae/media/a.pcm",
                "~/.cache/bae/media/….pcm",
            ),
            ("/home/ann/.wine/drive_c/Anna.aex", "~/.wine/….aex"),
            (
                "cannot open /home/ann/My Films/Film (Anna).aep: No such file",
                "cannot open ~/….aep: No such file",
            ),
            (
                "\"/home/ann/Tom's \\\"b\\\".mov\" is gone",
                "\"~/….mov\" is gone",
            ),
            ("'/home/ann/Tom's film' is gone", "'~/…' is gone"),
            ("(/home/ann/a (1) b)", "(~/…)"),
            ("“/home/ann/长/片.MOV”\n/home/ann/x", "“~/….MOV”\n~/…"),
            ("/home/ann/notes. all of them", "~/…"),
            ("file:///home/ann/a%20b.mov", "file://~/….mov"),
            // A name with what else ends a path.
            (
                "/home/ann/Anna: a film.aep: it is damaged: 12 bytes",
                "~/….aep: it is damaged: 12 bytes",
            ),
            ("/home/ann/Anna: a film: not found", "~/…: not found"),
            (
                "no cache path=/home/ann/x error=/home/ann/x: full thread=main",
                "no cache path=~/… error=~/…: full thread=main",
            ),
            // Of others, and on other disks.
            ("/home/anna/a.mov", "/home/….mov"),
            ("/home/ann.old/a.mov is gone: 2", "/home/…: 2"),
            ("\"/home/ann (old)/a.mov\"", "\"/home/….mov\""),
            ("/run/media/ann/Disk/a.mov", "/run/media/….mov"),
            ("/run/user/1000/doc/1f/Anna.aep", "/run/user/….aep"),
            ("/mnt/nas/Anna/a.mov: gone", "/mnt/….mov: gone"),
            ("/data/For Anna/a.mov: gone", "/….mov: gone"),
            ("a=/Volumes/Anna/a.mov", "a=/….mov"),
            ("smb://nas/Anna/a.mov", "smb://….mov"),
            (r"C:\Users\Anna\a b.mov: gone", "C:/….mov: gone"),
            (r#""\\\\nas\\Anna\\a.mov" is gone"#, r#""/….mov" is gone"#),
        ] {
            assert_eq!(left_out(line, "/home/ann"), clean, "{line}");
        }
        // (Who has no home folder of their own.)
        for home in ["", "/"] {
            assert_eq!(left_out("/home/ann/b.mov", home), "/home/….mov");
        }
    }

    /// Layers and compositions have names, too: `/comps/<one>/layers/<one>`.
    #[test]
    fn a_report_does_not_say_what_is_in_a_project() {
        for (line, clean) in [
            (
                "/comps/Hochzeit_Meier/Anna is not drawn",
                "/comps/…/… is not drawn",
            ),
            (
                "/comps/Für-Anna/layers/Anna/effects/Glow/effects/x: 1/2",
                "/comps/…/layers/…/effects/Glow/effects/x: 1/2",
            ),
            ("(\"/comps/Anna\")", "(\"/comps/…\")"),
        ] {
            assert_eq!(left_out(line, "/home/ann"), clean, "{line}");
        }
    }

    /// What helps to find the fault stays.
    #[test]
    fn a_report_says_where_the_system_and_the_program_are() {
        for line in [
            "Program: /usr/lib/bae/bae",
            "/usr/share/media/a.mov",
            "error=I/O error, 48000 Hz/2, +/-1, and / or, //",
            "FFmpeg 8.1 --prefix=/usr --extra-ldflags='-L/a/b' /etc/vulkan/icd.d/a.json",
            "https://example.org/a/b.html, http://127.0.0.1:80/a.b",
            "org.freedesktop.DBus.Error: /org/freedesktop/portal/desktop/request/1_2/t",
            "/rustc/20ddd01716/library/std/src/io/stdio.rs:1209:9",
            "crates/bae-gpu/src/context.rs:686:21",
            "/dev/dri/renderD128, /dev/nvidia0: Permission denied",
            r#"a \"b\" \n \\"#,
        ] {
            assert_eq!(left_out(line, "/home/ann"), line);
        }
        assert_eq!(
            left_out(
                "at /root/.cargo/registry/src/index.crates.io-1/winit-0.30/src/x.rs:788: no X",
                "/home/ann"
            ),
            "at /root/…/winit-0.30/src/x.rs:788: no X"
        );
    }
}
