//! The desktop's file manager (Dolphin, Nautilus, Nemo …) shows a file.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Opens the folder of `path` with the file selected; a file manager that cannot do that opens
/// the folder. On a thread: it may have to start first.
pub fn show(path: PathBuf) -> std::io::Result<()> {
    let run = std::thread::Builder::new().name("bae-show-in-folder".into());
    run.spawn(move || {
        let folder = path.parent().unwrap_or(&path);
        if !selected(&path) && !done(Command::new("xdg-open").arg(folder)) {
            tracing::warn!("could not show {} in its folder", path.display());
        }
    })?;
    Ok(())
}

/// The way all of them have (freedesktop.org's file manager interface).
fn selected(path: &Path) -> bool {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    done(Command::new("dbus-send").args([
        "--session",
        "--print-reply",
        "--dest=org.freedesktop.FileManager1",
        "/org/freedesktop/FileManager1",
        "org.freedesktop.FileManager1.ShowItems",
        &format!("array:string:{}", address(&path)),
        "string:",
    ]))
}

fn done(command: &mut Command) -> bool {
    let quiet = command.stdin(Stdio::null()).stdout(Stdio::null());
    let ended = quiet.stderr(Stdio::null()).status();
    ended.is_ok_and(|status| status.success())
}

/// `path` as an address, `file:///home/me/a%20b.mov`. (A comma, too: `dbus-send` parts its lists
/// there.)
fn address(path: &Path) -> String {
    let mut address = "file://".to_owned();
    for &byte in path.as_os_str().as_encoded_bytes() {
        match byte {
            b'/' | b'-' | b'_' | b'.' | b'~' => address.push(byte.into()),
            _ if byte.is_ascii_alphanumeric() => address.push(byte.into()),
            _ => address.push_str(&format!("%{byte:02X}")),
        }
    }
    address
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_an_address() {
        for (path, is) in [
            ("/home/me/a.mov", "file:///home/me/a.mov"),
            (
                "/a b/100%, #1?.mov",
                "file:///a%20b/100%25%2C%20%231%3F.mov",
            ),
            ("/图/é~_-.png", "file:///%E5%9B%BE/%C3%A9~_-.png"),
        ] {
            assert_eq!(address(Path::new(path)), is);
        }
    }
}
