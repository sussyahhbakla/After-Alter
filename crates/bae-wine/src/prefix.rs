//! The folders a Windows lives in: BAE's own, and those of the user.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::Wine;

/// Environment variable with a prefix to use in place of BAE's own.
pub const PREFIX_ENV: &str = "BAE_WINEPREFIX";

/// BAE's own prefix is `wine` in its data folder.
static DATA: Mutex<Option<PathBuf>> = Mutex::new(None);

/// How long making a prefix may take (it is 10 to 20 s), and Wine to end after it.
const MAKING: Duration = Duration::from_secs(300);
const ENDING: Duration = Duration::from_secs(60);

/// Which Wine did not make BAE's own where, when, and why: every plug-in asks for it, and need
/// not wait for the same again.
static FAILED: Mutex<Option<(Wine, PathBuf, Instant, String)>> = Mutex::new(None);
const ONCE_MORE_AFTER: Duration = Duration::from_secs(30);

/// In BAE's own: which Wine put it in order last ([`Wine::mark`]).
const IN_ORDER_FOR: &str = ".in-order-for-bae";

/// The same for this BAE, where that cannot be written: once is enough.
static TRIED: Mutex<Option<(String, PathBuf)>> = Mutex::new(None);

/// How long to wait for the server that put it in order: the desktop it began has no display.
/// (Other programs may need it, then the desktop is theirs.)
const LEAVING: Duration = Duration::from_secs(15);

/// How many seconds Wine's server stays after the last program that ran in a prefix of BAE's.
/// (With it a program starts in a fiftieth of a second, without it takes up to one.)
const STAYS: &str = "-p60";

/// What no program in Wine does for BAE: entries in the desktop's menus and what opens which
/// file, and the debugger's window after a crash.
const LEFT_OUT: &str = "winemenubuilder.exe,winedbg.exe=d";

/// Those two would ask the user whether to download Mono and Gecko while a prefix is made.
const NO_QUESTIONS: &str = "mscoree,mshtml=";

/// BAE's data folder, where its own prefix is, is `data` from now on.
pub fn keep_in(data: &Path) {
    *DATA.lock().unwrap_or_else(PoisonError::into_inner) = Some(data.to_owned());
}

/// The folder a Windows lives in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefix {
    folder: PathBuf,
    /// It is for BAE to make.
    own: bool,
}

impl Prefix {
    /// BAE's own one, or the one [`PREFIX_ENV`] names. `None`: there is no folder for data.
    pub fn own() -> Option<Prefix> {
        let named = std::env::var_os(PREFIX_ENV).filter(|folder| !folder.is_empty());
        let folder = match named {
            Some(folder) => std::path::absolute(folder).ok()?,
            None => {
                let data = DATA.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let usual = || Some(bae_platform::dirs::AppDirs::resolve().ok()?.data);
                data.or_else(usual)?.join("wine")
            }
        };
        Some(Prefix { folder, own: true })
    }

    /// Those there are that plug-ins may have been installed into: BAE's own, and the one Wine
    /// takes when nobody says which, for an installer the user starts themselves.
    pub fn all() -> Vec<Prefix> {
        let var = |name| std::env::var_os(name).filter(|value| !value.is_empty());
        let usual = || Some(PathBuf::from(var("HOME")?).join(".wine"));
        let theirs = var("WINEPREFIX").map(PathBuf::from).or_else(usual);
        let theirs = theirs.map(|folder| Prefix { folder, own: false });
        let mut all: Vec<Prefix> = Self::own().into_iter().collect();
        all.extend(theirs.filter(|theirs| all.iter().all(|own| own.folder != theirs.folder)));
        all.retain(Prefix::is_made);
        all
    }

    /// The one the program or library `file` runs in: the prefix of the user's it was
    /// installed into, or BAE's own.
    pub fn of(file: &Path) -> Option<Prefix> {
        Self::of_or(file, Self::own())
    }

    fn of_or(file: &Path, own: Option<Prefix>) -> Option<Prefix> {
        // (Someone may have a link in BAE's folder to what is in theirs.)
        let real = std::fs::canonicalize(file).ok();
        let around = Self::around(file).or_else(|| Self::around(&real?));
        let is_own = |there: &Prefix| {
            let same = |own: &Prefix| std::fs::canonicalize(&own.folder).ok();
            let there = std::fs::canonicalize(&there.folder).ok();
            own.as_ref().is_some_and(|own| same(own) == there)
        };
        around.filter(|there| !is_own(there)).or(own)
    }

    /// The user's prefix `file` is in, if a runner can run there.
    fn around(file: &Path) -> Option<Prefix> {
        let disk = file
            .ancestors()
            .find(|folder| folder.ends_with("drive_c"))?;
        let folder = disk.parent()?.to_owned();
        let prefix = Prefix { folder, own: false };
        let usable = prefix.is_made() && prefix.has_64_bits() && !prefix.is_of_steam();
        usable.then_some(prefix)
    }

    /// Its folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Its disk `C:`.
    pub fn disk(&self) -> PathBuf {
        self.folder.join("drive_c")
    }

    /// What its drives are on Linux, by their letters.
    pub fn drives(&self) -> BTreeMap<char, PathBuf> {
        let links = std::fs::read_dir(self.folder.join("dosdevices"));
        let drive = |link: std::fs::DirEntry| {
            let name = link.file_name().into_string().ok()?;
            let letter = name.strip_suffix(':')?.parse().ok();
            let letter = letter.filter(char::is_ascii_alphabetic)?;
            Some((letter, std::fs::canonicalize(link.path()).ok()?))
        };
        links
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(drive)
            .collect()
    }

    /// Whether there is a Windows in it.
    pub fn is_made(&self) -> bool {
        self.disk().is_dir() && self.registry().is_file()
    }

    fn registry(&self) -> PathBuf {
        self.folder.join("system.reg")
    }

    /// Whether programs of 64 bits run in it: Wine writes that down at the head of its
    /// registry, and only of those for 32 bits it matters.
    fn has_64_bits(&self) -> bool {
        let mut head = Vec::new();
        let file = File::open(self.registry());
        let read = file.and_then(|file| file.take(1000).read_to_end(&mut head));
        read.is_ok() && !String::from_utf8_lossy(&head).contains("#arch=win32")
    }

    /// Whether it is one Steam's Proton takes care of, with a Wine of its own.
    fn is_of_steam(&self) -> bool {
        let beside = |name| self.folder.with_file_name(name).exists();
        self.folder.ends_with("pfx") && (beside("version") || beside("pfx.lock"))
    }

    /// Makes it, if it is BAE's own and not there yet, or has it put in order for another Wine
    /// than last time: 10 to 20 s, so never on the interface's thread. Who needs it meanwhile
    /// waits, also in another BAE.
    pub fn make(&self, wine: &Wine) -> Result<(), String> {
        let folder = self.folder.display();
        if !self.own {
            let gone = || format!("Wine's folder {folder} is gone");
            return self.is_made().then_some(()).ok_or_else(gone);
        }
        if self.is_in_order_for(wine) {
            return Ok(());
        }
        let said = |e: std::io::Error| format!("Wine's folder {folder} cannot be made: {e}");
        let beside = |ending: &str| {
            let mut name = self.folder.file_name().unwrap_or_default().to_owned();
            name.push(ending);
            self.folder.with_file_name(name)
        };
        let (new, log) = (beside(".new"), beside(".log"));
        std::fs::create_dir_all(self.folder.parent().unwrap_or(Path::new("/"))).map_err(said)?;
        let lock = File::create(beside(".lock")).map_err(said)?;
        lock.lock().map_err(said)?;
        if self.is_in_order_for(wine) {
            return Ok(());
        }
        if self.is_made() {
            self.put_in_order(wine, &log);
            return Ok(());
        }
        let mut failed = FAILED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((with, folder, when, why)) = &*failed
            && (with, folder) == (wine, &self.folder)
            && when.elapsed() < ONCE_MORE_AFTER
        {
            return Err(why.clone());
        }
        // It is made under another name: what has the right one is complete.
        if new.exists() {
            std::fs::remove_dir_all(&new).map_err(said)?;
        }
        let started = Instant::now();
        let unfinished = Prefix {
            folder: new,
            own: true,
        };
        let made = unfinished.make_here(wine, &log);
        if let Err(why) = made {
            let _ = std::fs::remove_dir_all(&unfinished.folder);
            let why = format!("Wine could not make {folder}: {why}");
            let folder = self.folder.clone();
            *failed = Some((wine.clone(), folder, Instant::now(), why.clone()));
            return Err(why);
        }
        std::fs::rename(&unfinished.folder, &self.folder).map_err(said)?;
        let _ = std::fs::remove_file(&log);
        let took = started.elapsed().as_secs_f32();
        tracing::info!("made {folder} for Windows programs in {took:.0} s");
        Ok(())
    }

    fn make_here(&self, wine: &Wine, log: &Path) -> Result<(), String> {
        std::fs::create_dir(&self.folder).map_err(|e| e.to_string())?;
        let booted = self.boot(wine, log);
        // What is in the registry is written when Wine's server ends. (It ends by itself.)
        if !self.server_ends(wine, ENDING) {
            self.end_server(wine);
        }
        booted?;
        if !self.is_made() {
            return Err("it left no Windows there".into());
        }
        self.keep_the_desktop_apart();
        self.is_now_in_order_for(wine);
        Ok(())
    }

    /// Has Wine make its Windows here, or put it in order, without a window or a question: the
    /// user did not start this.
    fn boot(&self, wine: &Wine, log: &Path) -> Result<(), String> {
        let mut boot = self.command(wine, "wineboot");
        boot.arg("--init")
            .env(OVERRIDES, format!("{LEFT_OUT};{NO_QUESTIONS}"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        let ended = File::create(log).and_then(|log| {
            boot.stdin(Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log);
            run(&mut boot, MAKING)
        });
        let why = match ended.map_err(|e| e.to_string())? {
            Some(status) if status.success() => return Ok(()),
            Some(status) => format!("it ended with {status}"),
            None => format!("it was not done within {} s", MAKING.as_secs()),
        };
        let more = last_line(log).map(|line| format!(" ({line})"));
        Err(why + &more.unwrap_or_default())
    }

    /// Whether it is there, and no other Wine than the last one is to use it.
    fn is_in_order_for(&self, wine: &Wine) -> bool {
        let mark = wine.mark();
        let last = std::fs::read_to_string(self.folder.join(IN_ORDER_FOR));
        let tried = || {
            let tried = TRIED.lock().unwrap_or_else(PoisonError::into_inner);
            tried
                .as_ref()
                .is_some_and(|(by, folder)| (by, folder) == (&mark, &self.folder))
        };
        self.is_made() && (last.is_ok_and(|last| last == mark) || tried())
    }

    fn is_now_in_order_for(&self, wine: &Wine) {
        if let Err(e) = std::fs::write(self.folder.join(IN_ORDER_FOR), wine.mark()) {
            tracing::warn!("{}: {e}", self.folder.join(IN_ORDER_FOR).display());
        }
    }

    /// Wine does this itself when the first program starts after an update, but then the user
    /// is asked whether to download Mono, and every plug-in waits for the answer.
    fn put_in_order(&self, wine: &Wine, log: &Path) {
        let started = Instant::now();
        let mut done = self.boot(wine, log);
        if done.is_err() {
            // The server of the Wine before may still run: the new one cannot speak with it.
            self.end_server(wine);
            done = self.boot(wine, log);
        }
        self.server_ends(wine, LEAVING);
        *TRIED.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((wine.mark(), self.folder.clone()));
        let (folder, took) = (self.folder.display(), started.elapsed().as_secs_f32());
        match done {
            Ok(()) => {
                let _ = std::fs::remove_file(log);
                self.is_now_in_order_for(wine);
                tracing::info!(
                    "put {folder} in order for {} in {took:.0} s",
                    wine.mark().trim()
                );
            }
            // (A plug-in's start says whether it matters.)
            Err(why) => tracing::warn!("Wine could not put {folder} in order: {why}"),
        }
    }

    /// Wine makes the Windows desktop a link to the user's: what an installer puts there, a
    /// `.lnk` file nothing on Linux opens, would be on theirs. (Their documents stay linked:
    /// plug-ins keep presets there.)
    fn keep_the_desktop_apart(&self) {
        let users = std::fs::read_dir(self.disk().join("users"));
        for user in users.into_iter().flatten().flatten() {
            let desktop = user.path().join("Desktop");
            if !desktop.is_symlink() || std::fs::remove_file(&desktop).is_err() {
                continue;
            }
            // (Wine puts the link back in place of an empty folder.)
            let kept = std::fs::create_dir(&desktop)
                .and_then(|()| std::fs::write(desktop.join(".kept-apart-by-bae"), ""));
            if let Err(e) = kept {
                tracing::warn!("{}: {e}", desktop.display());
            }
        }
    }

    /// Has Wine's server started and stay for a while after the programs that come: they
    /// follow one another, and each would start it again. (Not in the user's own: they may use
    /// another Wine there next.)
    pub fn keep_server(&self, wine: &Wine) {
        if !self.own {
            return;
        }
        let mut server = self.server(wine);
        let quiet = server.stdin(Stdio::null()).stdout(Stdio::null());
        // (It says 2 where one runs.)
        if let Err(e) = run(quiet.stderr(Stdio::null()).arg(STAYS), ENDING) {
            tracing::warn!("{}: {e}", wine.server().display());
        }
    }

    /// Whether Wine's server ends within that time. (One that is not there has.)
    fn server_ends(&self, wine: &Wine, within: Duration) -> bool {
        let mut server = self.server(wine);
        let quiet = server.stdin(Stdio::null()).stdout(Stdio::null());
        let waited = run(quiet.stderr(Stdio::null()).arg("-w"), within);
        !matches!(waited, Ok(None))
    }

    /// Ends the server, and with it every program that runs here.
    fn end_server(&self, wine: &Wine) {
        let mut server = self.server(wine);
        let quiet = server.stdin(Stdio::null()).stdout(Stdio::null());
        let _ = run(quiet.stderr(Stdio::null()).arg("-k"), ENDING);
    }

    /// Wine's server of this prefix, to ask something of.
    fn server(&self, wine: &Wine) -> Command {
        let mut command = Command::new(wine.server());
        command.env("WINEPREFIX", &self.folder);
        for name in NOT_FOR_WINE {
            command.env_remove(name);
        }
        command
    }

    /// What starts `program`, one of Windows, in this prefix: a file, or the name of one that
    /// is part of Wine. (The process that starts is that program's own.)
    pub fn command(&self, wine: &Wine, program: impl AsRef<OsStr>) -> Command {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let mut command = Command::new(&wine.program);
        command.arg(program);
        command.env("WINEPREFIX", &self.folder);
        command.env(OVERRIDES, overrides(var(OVERRIDES)));
        // Nothing of what Wine itself has to say, unless someone looks for a fault.
        if var("WINEDEBUG").is_none() {
            command.env("WINEDEBUG", "-all");
        }
        if let Some((name, value)) = utf8(var) {
            command.env(name, value);
        }
        for name in NOT_FOR_WINE {
            command.env_remove(name);
        }
        let disk = self.disk();
        if disk.is_dir() {
            command.current_dir(disk);
        }
        command
    }
}

const OVERRIDES: &str = "WINEDLLOVERRIDES";

/// Wine 9 crashes with a TMPDIR, libraries that are BAE's are not Wine's, and of which kind a
/// prefix is stands in it.
const NOT_FOR_WINE: [&str; 3] = ["TMPDIR", "LD_LIBRARY_PATH", "WINEARCH"];

/// What the user has set, and [`LEFT_OUT`].
fn overrides(set: Option<String>) -> String {
    match set {
        Some(set) => format!("{};{LEFT_OUT}", set.trim_end_matches(';')),
        None => LEFT_OUT.into(),
    }
}

/// What to set so that Wine takes file names for UTF-8, which they are, if the user's language
/// settings do not say so.
fn utf8(var: impl Fn(&str) -> Option<String>) -> Option<(&'static str, &'static str)> {
    let is = |value: &str| {
        let value = value.to_lowercase();
        value.ends_with("utf-8") || value.ends_with("utf8")
    };
    // The first of these that is set counts.
    let all = ["LC_ALL", "LC_CTYPE", "LANG"];
    let set = all.into_iter().find_map(|name| Some((name, var(name)?)));
    match set {
        Some((_, value)) if is(value.split('@').next().unwrap_or_default()) => None,
        Some(("LC_ALL", _)) => Some(("LC_ALL", "C.UTF-8")),
        _ => Some(("LC_CTYPE", "C.UTF-8")),
    }
}

/// Runs `command` to its end; `None`: it took longer than `within` and was stopped.
fn run(command: &mut Command, within: Duration) -> std::io::Result<Option<ExitStatus>> {
    let mut child = command.spawn()?;
    let until = Instant::now() + within;
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if Instant::now() >= until {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(pause);
        pause = (2 * pause).min(Duration::from_millis(50));
    }
}

/// The last line a program wrote into `log`.
fn last_line(log: &Path) -> Option<String> {
    let text = std::fs::read(log).ok()?;
    let text = String::from_utf8_lossy(&text);
    let line = text.lines().rev().find(|line| !line.trim().is_empty())?;
    Some(line.trim().to_owned())
}

#[cfg(test)]
#[path = "prefix_test.rs"]
mod tests;
