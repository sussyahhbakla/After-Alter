//! The file of the program that runs. The system's package manager puts another one in its place
//! while BAE runs, and does not ask. Linux says `/usr/bin/bae (deleted)` from then on, which nobody
//! can start, while the file itself is there as long as a process runs from it.

use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Where it was when this was asked first: `main` does so before anything else.
pub fn own_program() -> io::Result<PathBuf> {
    static AT_START: OnceLock<PathBuf> = OnceLock::new();
    if let Some(program) = AT_START.get() {
        return Ok(program.clone());
    }
    let program = std::env::current_exe()?;
    Ok(AT_START.get_or_init(|| program).clone())
}

/// What starts BAE anew: after an update that is the new version.
pub fn to_start_anew() -> io::Result<PathBuf> {
    let program = own_program()?;
    // (Moved: the desktop finds it by its name, too.)
    match cfg!(target_os = "linux") && !program.exists() {
        true => Ok(crate::BINARY_NAME.into()),
        false => Ok(program),
    }
}

/// What starts this very version once more, for a process that is to understand this one: also
/// after an update, when its file has no name any more.
pub fn this_version() -> io::Result<PathBuf> {
    let program = own_program()?;
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt as _;
        const RUNS: &str = "/proc/self/exe";
        let file = |path: &std::path::Path| {
            let file = std::fs::metadata(path).ok()?;
            Some((file.dev(), file.ino()))
        };
        let runs = file(RUNS.as_ref());
        if runs.is_some() && file(&program) != runs {
            return Ok(RUNS.into());
        }
    }
    Ok(program)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::fs::Permissions;
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;
    use std::process::{Command, Stdio};

    /// Stands for BAE: says what it would start, before and after an update.
    #[test]
    #[ignore = "started by the test below"]
    fn says_what_it_starts() {
        let _ = own_program();
        let mut lines = std::io::stdin().lines();
        for _ in 0..3 {
            let line = |path: io::Result<PathBuf>| path.unwrap().display().to_string();
            println!("anew: {}", line(to_start_anew()));
            println!("once more: {}", line(this_version()));
            let again = Command::new(this_version().unwrap())
                .args(["--ignored", "--exact", "--nocapture"])
                .arg("own_program::tests::is_this_version")
                .output();
            let said = String::from_utf8_lossy(&again.unwrap().stdout).into_owned();
            println!("it works: {}", said.contains("the old version"));
            let _ = lines.next();
        }
    }

    #[test]
    #[ignore = "started by the test above"]
    fn is_this_version() {
        println!("the old version");
    }

    #[test]
    fn after_an_update_the_new_version_starts_and_helpers_are_of_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        // (A name as the kernel's own note, which is no part of it.)
        let program = dir.path().join("bae (deleted)");
        std::fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        let mut start = Command::new(&program);
        start
            .args(["--ignored", "--exact", "--nocapture"])
            .arg("own_program::tests::says_what_it_starts")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        // (Other tests start programs, too, which have the new file open for a moment.)
        let mut bae = loop {
            match start.spawn() {
                Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                started => break started.unwrap(),
            }
        };
        let mut orders = bae.stdin.take().unwrap();
        let said = BufReader::new(bae.stdout.take().unwrap()).lines();
        let mut said = said.map(Result::unwrap);
        let mut says = |what: &str, path: &Path| {
            let line = said.find(|line| line.starts_with(what)).unwrap();
            assert_eq!(line, format!("{what}: {}", path.display()));
        };
        says("anew", &program);
        says("once more", &program);
        says("it works", "true".as_ref());

        // As pacman does it: the old file goes, another one gets its name.
        std::fs::remove_file(&program).unwrap();
        std::fs::write(&program, "#!/bin/sh\necho the new version\n").unwrap();
        std::fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
        writeln!(orders).unwrap();
        says("anew", &program);
        says("once more", "/proc/self/exe".as_ref());
        says("it works", "true".as_ref());

        // The program is somewhere else now.
        std::fs::remove_file(&program).unwrap();
        writeln!(orders).unwrap();
        says("anew", crate::BINARY_NAME.as_ref());
        says("once more", "/proc/self/exe".as_ref());
        says("it works", "true".as_ref());
        drop(orders);
        assert!(bae.wait().unwrap().success());
    }
}
