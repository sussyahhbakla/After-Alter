//! From one version to the other: a program of its own, started by the BAE that ends. It
//! waits for that one, exchanges the files, starts the new version and watches it; when that
//! ends before it has shown a window, the old one is put back and started instead.
//!
//! Every file that is replaced is kept first. A power cut in between leaves programs that
//! start (each file is the old or the new one, never half of it), and whichever starts goes
//! back to the old version ([`crate::at_start`]).

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use crate::others::Others;
use crate::patience::patiently;
use crate::place::{Kind, Place, program_in};
use crate::state::{Phase, State};
use crate::{Problem, Product, Version};

/// The first argument of a program that is started for this.
pub const ARGUMENT: &str = "--update-step";

/// What happens once the files are exchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then {
    /// BAE was only closed: the new version is there at the next start.
    Nothing,
    /// BAE is started again with these arguments, and has to show its window.
    Start(Vec<OsString>),
    /// A program for the command line: it has to start.
    Try,
}

/// The one BAE that ends may take this long to save.
const ENDS_WITHIN: Duration = Duration::from_secs(20 * 60);
/// Others from the same folder, to end after it (plug-ins' processes).
const OTHERS_END_WITHIN: Duration = Duration::from_secs(30);
/// The connections of AI tools, to see that BAE has ended; and how long they are ended again and
/// again when the tool starts them anew, before the program is put aside under them.
const RELAYS_SEE_IT_WITHIN: Duration = Duration::from_millis(500);
const RELAYS_COME_BACK_FOR: Duration = Duration::from_secs(2);
/// Another step that is at work already, to end.
const OTHER_STEP_ENDS_WITHIN: Duration = Duration::from_secs(60);
/// How long the new version is watched. One that is only slow is left alone.
const WATCHED: Duration = Duration::from_secs(10 * 60);

/// Starts the step that puts the waiting version of `place` in place, or with `back` the old
/// one. The caller ends right after.
pub(crate) fn begin(product: &Product, place: &Place, back: bool, then: &Then) -> io::Result<()> {
    let program = match place.kind {
        // (Not one of those that are exchanged: a program that runs cannot be on Windows.)
        Kind::Folder => {
            if back {
                // (Kept is only what is another one in the new version.)
                let kept = place.kept();
                let has = program_in(place.kind, &kept, &product.program).is_file();
                let from = if has { &kept } else { &place.root };
                copy_for(
                    place,
                    product,
                    from,
                    &format!("step-{}", std::process::id()),
                )?
            } else {
                program_for(place, product)?
            }
        }
        // (After the exchange the old one is where the new one waited.)
        Kind::Bundle => program_in(place.kind, &place.new_root(), &product.program),
    };
    let mut command = Command::new(program);
    command
        .arg(ARGUMENT)
        .arg(if back { "back" } else { "install" });
    command.arg(&place.root).arg(std::process::id().to_string());
    match then {
        Then::Nothing => drop(command.arg("nothing")),
        Then::Try => drop(command.arg("try")),
        Then::Start(arguments) => drop(command.arg("start").args(arguments)),
    }
    on_its_own(&mut command);
    command.spawn().map(drop)
}

/// The program that puts the waiting version in place: a copy of the new one, which is there
/// since it was unpacked. (A virus scanner looks at a new program when it is started first.)
pub(crate) fn program_for(place: &Place, product: &Product) -> io::Result<PathBuf> {
    let there = program_in(place.kind, &place.waiting.join("step"), &product.program);
    let fresh = program_in(place.kind, &place.fresh(), &product.program);
    match crate::stage::same(&there, &fresh) {
        Ok(true) => Ok(there),
        _ => copy_for(place, product, &place.fresh(), "step"),
    }
}

fn copy_for(place: &Place, product: &Product, from: &Path, folder: &str) -> io::Result<PathBuf> {
    let folder = place.waiting.join(folder);
    fs::create_dir_all(&folder)?;
    let to = program_in(place.kind, &folder, &product.program);
    patiently(|| fs::copy(program_in(place.kind, from, &product.program), &to))?;
    Ok(to)
}

/// Keeps the installed ones of `files`, for the way back.
pub(crate) fn keep(place: &Place, files: &[String]) -> io::Result<()> {
    let old = place.kept();
    for file in files {
        let (from, to) = (place.root.join(file), old.join(file));
        if !from.exists() || crate::stage::same(&from, &to).map_err(|e| file_error(&from, e))? {
            continue;
        }
        fs::create_dir_all(to.parent().unwrap_or(&old))?;
        patiently(|| fs::copy(&from, &to)).map_err(|e| file_error(&from, e))?;
        // (Windows flushes only what is open for writing.)
        patiently(|| fs::OpenOptions::new().write(true).open(&to))?.sync_all()?;
    }
    Ok(())
}

/// Goes on after the program that starts it ended, and is not ended with it.
fn on_its_own(command: &mut Command) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
        std::os::windows::process::CommandExt::creation_flags(
            command,
            DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP,
        );
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
}

/// The program was started for this: `arguments` are those after [`ARGUMENT`].
pub fn run(product: &Product, arguments: Vec<OsString>, log: &dyn Fn(&str)) -> ExitCode {
    let mut arguments = arguments.into_iter();
    let mut next = || arguments.next().unwrap_or_default();
    let (what, root, pid, then) = (next(), PathBuf::from(next()), next(), next());
    let then = match then.to_str() {
        Some("start") => Then::Start(arguments.collect()),
        Some("try") => Then::Try,
        _ => Then::Nothing,
    };
    let bundle = root.extension().is_some_and(|e| e == "app");
    let kind = if bundle { Kind::Bundle } else { Kind::Folder };
    let place = match Place::of(product, &program_in(kind, &root, &product.program)) {
        Ok(place) => place,
        Err(problem) => {
            log(&format!("{}: {problem:?}", root.display()));
            return ExitCode::FAILURE;
        }
    };
    if let Some(pid) = pid.to_str().and_then(|p| p.parse().ok())
        && !ended(pid, ENDS_WITHIN)
    {
        log("the program that started this did not end");
        return ExitCode::FAILURE;
    }
    let step = Step {
        product,
        place: &place,
        log,
    };
    let install = what == "install";
    // (One at a time. The way back is gone once. To install, the user's BAE has ended and has
    // to come again, whatever the other one does.)
    let until = Instant::now() + OTHER_STEP_ENDS_WITHIN;
    let held = loop {
        match place.hold() {
            Ok(None) if install && Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(100));
            }
            held => break held,
        }
    };
    let _held = match held {
        Ok(Some(held)) => held,
        Ok(None) => {
            log("another step goes on");
            if install {
                step.start(&then);
            }
            return ExitCode::FAILURE;
        }
        Err(error) => {
            log(&format!("{}: {error}", place.waiting.display()));
            step.start(&then);
            return ExitCode::FAILURE;
        }
    };
    let done = match what.to_str() {
        Some("install") => step.install(&then),
        Some("back") => step.back(None, &then),
        _ => Err(Problem::Other("unknown step".into())),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            log(&format!("not installed: {problem:?}"));
            ExitCode::FAILURE
        }
    }
}

struct Step<'a> {
    product: &'a Product,
    place: &'a Place,
    log: &'a dyn Fn(&str),
}

impl Step<'_> {
    fn install(&self, then: &Then) -> Result<(), Problem> {
        let place = self.place;
        let state = place.state();
        let waits = state.as_ref().ok().cloned().flatten();
        let Some(mut state) = waits.filter(|s| s.phase == Phase::Ready) else {
            self.start(then);
            return Err(match state {
                Err(error) => Problem::of(&error, &place.root),
                Ok(_) => Problem::Other("no version waits".into()),
            });
        };
        let began = Instant::now();
        loop {
            let others = Others::of(self.product, place);
            let Some(problem) = others.still_there() else {
                break;
            };
            // Give the plug-ins a chance to finish on their own first.
            #[cfg(windows)]
            if began.elapsed() >= Duration::from_millis(500) {
                others.finish_runners(place);
            }
            if began.elapsed() > OTHERS_END_WITHIN {
                // (It goes on waiting for the next time.)
                state.why = Some(problem.clone());
                let _ = place.set_state(&state);
                self.start(then);
                return Err(problem);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if let Some(name) = &state.keep {
            match place.keep_own(name) {
                Ok(to) => {
                    (self.log)(&format!("the changed one is kept: {}", to.display()));
                    state.kept = Some(to);
                }
                // (Nothing is exchanged then. It goes on waiting for the next time.)
                Err(error) => {
                    let problem = Problem::of(&error, &place.root);
                    state.why = Some(problem.clone());
                    let _ = place.set_state(&state);
                    self.start(then);
                    return Err(problem);
                }
            }
        }
        // BAE has ended, and AI tools' connections to it have nothing left to say: a moment for
        // those that see it themselves.
        if Others::of(self.product, place).has_relays() {
            std::thread::sleep(RELAYS_SEE_IT_WITHIN);
        }
        (self.log)(&format!("{} becomes {}", state.from, state.to));
        state.why = None;
        let began = Instant::now();
        if let Err(error) = exchange(self.product, place, &mut state) {
            let problem = Problem::of(&error, &place.root);
            self.back(Some(problem.clone()), then)?;
            return Err(problem);
        }
        state.phase = Phase::Trying;
        state.starts = 0;
        let _ = place.set_state(&state);
        (self.log)(&format!("in place after {:.1?}", began.elapsed()));
        match then {
            Then::Nothing => Ok(()),
            Then::Try => {
                let version = Version::parse(&state.to).unwrap_or(self.product.version);
                match crate::stage::starts(&place.program(self.product), version) {
                    Ok(()) => {
                        state.phase = Phase::Good;
                        let _ = place.set_state(&state);
                        sweep(place, &state);
                        Ok(())
                    }
                    Err(problem) => {
                        self.back(Some(problem.clone()), then)?;
                        Err(problem)
                    }
                }
            }
            Then::Start(_) => match self.start(then) {
                Some(running) => self.watch(running, then),
                None => self.back(Some(Problem::DoesNotStart(String::new())), then),
            },
        }
    }

    /// Until the new version says that it works ([`crate::good`]), or ends without.
    fn watch(&self, mut running: Child, then: &Then) -> Result<(), Problem> {
        let began = Instant::now();
        while began.elapsed() < WATCHED {
            let ended = running.try_wait().ok().flatten();
            // (Read after that: it may say so and end at once.)
            if self.place.works() {
                (self.log)(&format!(
                    "it works, {:.1?} after its start",
                    began.elapsed()
                ));
                return Ok(());
            }
            if let Some(status) = ended {
                (self.log)(&format!(
                    "the new version ended before it had a window: {status}"
                ));
                return self.back(Some(Problem::Ended(status.to_string())), then);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        (self.log)("the new version is slow, it is left alone");
        Ok(())
    }

    /// The old version again. BAE starts in any case: where that did not work it tries again,
    /// and says so in the end ([`crate::at_start`]).
    fn back(&self, why: Option<Problem>, then: &Then) -> Result<(), Problem> {
        let done = self.put_back(why);
        self.start(then);
        done
    }

    fn put_back(&self, why: Option<Problem>) -> Result<(), Problem> {
        let place = self.place;
        let mut state = place
            .state()
            .map_err(|error| Problem::of(&error, &place.root))?
            .ok_or(Problem::Other("no old version is kept".into()))?;
        (self.log)(&format!("back to {}: {why:?}", state.from));
        state.why = why.or(state.why);
        state.phase = Phase::Returning;
        let of = |error: io::Error| Problem::of(&error, &place.root);
        place.set_state(&state).map_err(of)?;
        restore(self.product, place, &state).map_err(of)?;
        state.phase = Phase::Back;
        place.set_state(&state).map_err(of)
    }

    fn start(&self, then: &Then) -> Option<Child> {
        let Then::Start(arguments) = then else {
            return None;
        };
        let mut command = Command::new(self.place.program(self.product));
        command.args(arguments);
        on_its_own(&mut command);
        let started = command.spawn();
        started
            .inspect_err(|error| (self.log)(&format!("cannot be started: {error}")))
            .ok()
    }
}

/// Puts the files of the waiting version in place of the old ones.
fn exchange(product: &Product, place: &Place, state: &mut State) -> io::Result<()> {
    if place.kind == Kind::Bundle {
        state.phase = Phase::Swapping;
        place.set_state(state)?;
        return swap(&place.new_root(), &place.root);
    }
    // All the old ones are kept before the first is replaced: they are since it was unpacked,
    // but for what was changed after that.
    keep(place, &state.files)?;
    let gone = |file: &&String| !place.root.join(file).exists();
    state.added = state.files.iter().filter(gone).cloned().collect();
    // (Now the new version is still complete beside the old one: what stays as it is, too.)
    state.gone = obsolete(place);
    state.phase = Phase::Swapping;
    place.set_state(state)?;
    for file in &state.files {
        #[cfg(debug_assertions)]
        if std::env::var("BAE_UPDATE_TEST_CUT").is_ok_and(|at| at == *file) {
            std::process::abort(); // (A power cut, for the tests.)
        }
        move_over(product, place, &place.fresh().join(file), file)?;
    }
    Ok(())
}

/// The folders of a package that hold only what came with it. (Plug-ins and scripts the user puts
/// beside the program are elsewhere, and what is installed from the market is with the settings.)
const OWN: [&str; 2] = ["shaders", "market/packages"];

/// What earlier versions had in [`OWN`] and the new one has not.
fn obsolete(place: &Place) -> Vec<String> {
    let mut gone = Vec::new();
    for own in OWN {
        let (old, new) = (place.root.join(own), place.fresh().join(own));
        // (Without the folder something else is meant than a few files less.)
        if !new.is_dir() {
            continue;
        }
        let files = crate::stage::files_in(&old).unwrap_or_default();
        let old = files.into_iter().filter(|file| !new.join(file).exists());
        gone.extend(old.map(|file| format!("{own}/{file}")));
    }
    gone
}

/// The new version works: what it has no more goes.
pub(crate) fn sweep(place: &Place, state: &State) {
    let own = |file: &&String| {
        let plain = Path::new(file)
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        plain && OWN.iter().any(|own| Path::new(file).starts_with(own))
    };
    for file in state.gone.iter().filter(own) {
        if let Err(error) = fs::remove_file(place.root.join(file)) {
            tracing::info!("{file} of an earlier version stays: {error}");
        }
    }
}

/// What [`exchange`] did is undone, also when it, or this, was interrupted anywhere.
fn restore(product: &Product, place: &Place, state: &State) -> io::Result<()> {
    if place.kind == Kind::Bundle {
        return match bundle_version(&place.root) {
            // It never got there, or is back already.
            Some(version) if version == state.from => Ok(()),
            _ => swap(&place.new_root(), &place.root),
        };
    }
    for file in &state.files {
        let (kept, to) = (place.kept().join(file), place.root.join(file));
        // A failed rename leaves the new file in staging. Its destination
        // was never changed and may still be locked by another program.
        if cfg!(windows) && place.fresh().join(file).is_file() && to.exists() {
            continue;
        }
        if kept.exists() {
            move_over(product, place, &kept, file)?;
        } else if state.added.contains(file) && to.exists() {
            patiently(|| fs::remove_file(&to))?;
        }
    }
    Ok(())
}

/// `from` in the place of the installed `file`, in one step: there is no moment without it.
fn move_over(product: &Product, place: &Place, from: &Path, file: &str) -> io::Result<()> {
    let to = &place.root.join(file);
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    if cfg!(windows) && *to == place.program(product) && Others::of(product, place).has_relays() {
        return replace_running(product, place, from, to);
    }
    patiently(|| fs::rename(from, to)).map_err(|e| file_error(to, e))
}

fn file_error(_file: &Path, error: io::Error) -> io::Error {
    #[cfg(windows)]
    let error = crate::windows::explain_lock(_file, error);
    error
}

/// The program, where an AI tool is connected to it. Windows replaces none that runs, and some
/// tools start theirs again as soon as it ended. But one that runs may be called something else:
/// what runs goes on, and what is started from then on is the new version.
fn replace_running(product: &Product, place: &Place, from: &Path, to: &Path) -> io::Result<()> {
    let until = Instant::now() + RELAYS_COME_BACK_FOR;
    while Instant::now() < until {
        Others::of(product, place).end_relays();
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // (There may be one from the last time, which still runs.)
    let folder = crate::others::aside(place).join(std::process::id().to_string());
    fs::create_dir_all(&folder)?;
    let aside = folder.join(to.file_name().unwrap_or_default());
    fs::rename(to, &aside)?;
    if let Err(error) = patiently(|| fs::rename(from, to)) {
        fs::rename(&aside, to)?;
        return Err(error);
    }
    // The tool's next one is the new version.
    Others::of(product, place).end_relays();
    Ok(())
}

/// The two bundles change places, in one step.
fn swap(one: &Path, two: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let name = |path: &Path| std::ffi::CString::new(path.as_os_str().as_bytes());
        let (a, b) = (name(one)?, name(two)?);
        // SAFETY: both are names that end in a zero.
        if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
            return Ok(());
        }
        let error = io::Error::last_os_error();
        // A disk that cannot do that (exFAT): one after the other.
        if error.raw_os_error() != Some(libc::ENOTSUP) {
            return Err(error);
        }
    }
    let aside = one.with_extension("aside");
    fs::rename(two, &aside)?;
    if let Err(error) = fs::rename(one, two) {
        fs::rename(&aside, two)?;
        return Err(error);
    }
    fs::rename(&aside, one)
}

/// `CFBundleShortVersionString` of a bundle.
pub(crate) fn bundle_version(bundle: &Path) -> Option<String> {
    let text = fs::read_to_string(bundle.join("Contents/Info.plist")).ok()?;
    let (_, after) = text.split_once("<key>CFBundleShortVersionString</key>")?;
    let (_, value) = after.split_once("<string>")?;
    Some(value.split_once("</string>")?.0.trim().to_owned())
}

/// Whether the process `pid` ended within that time.
fn ended(pid: u32, within: Duration) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        // SAFETY: a handle that is closed here.
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if handle.is_null() {
                return true;
            }
            let waited = WaitForSingleObject(handle, within.as_millis() as u32);
            CloseHandle(handle);
            waited == WAIT_OBJECT_0
        }
    }
    #[cfg(unix)]
    {
        let until = Instant::now() + within;
        // SAFETY: signal 0 only asks whether there is such a process.
        while unsafe { libc::kill(pid as libc::pid_t, 0) } == 0 {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        true
    }
}
