//! The desktop's dialogs for files and folders on Linux, with the methods of `rfd::FileDialog`.
//!
//! rfd asks the desktop's portal for them. Under Wayland that dialog is a window of Wayland's and
//! cannot belong to one of X11's, which BAE's is there (through XWayland): the first click into
//! BAE put it behind BAE, which waits for its answer and looked as if it hung. KDE's `kdialog`
//! shows the same dialog, but goes through XWayland if it is told to and belongs to BAE's window
//! then: it stays in front of it. Everywhere else, and where there is no `kdialog`, the portal's
//! is the right one.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::os::fd::FromRawFd as _;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use winit::event::{ElementState, WindowEvent};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawWindowHandle};

/// A disk that does not say by then whether it has a folder is on a computer that is away.
const LOOKS_WITHIN: Duration = Duration::from_secs(1);

/// A dialog to be shown.
#[derive(Clone, Default)]
pub(super) struct FileDialog {
    /// The same, asked of the portal.
    portal: rfd::FileDialog,
    /// The number of BAE's window it belongs to, if that is one of X11's.
    owner: Option<u32>,
    title: String,
    filters: Vec<(String, Vec<String>)>,
    directory: Option<PathBuf>,
    name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    File,
    Files,
    Folder,
    NewFile,
}

impl FileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_parent(mut self, parent: &(impl HasWindowHandle + HasDisplayHandle)) -> Self {
        let handle = parent.window_handle().ok().map(|handle| handle.as_raw());
        self.owner = match handle {
            Some(RawWindowHandle::Xlib(handle)) => handle.window.try_into().ok(),
            Some(RawWindowHandle::Xcb(handle)) => Some(handle.window.get()),
            _ => None,
        };
        self.portal = self.portal.set_parent(parent);
        self
    }

    pub fn set_title(mut self, title: impl Into<String>) -> Self {
        self.title = in_a_line(&title.into());
        self.portal = self.portal.set_title(&self.title);
        self
    }

    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        let name = in_a_line(&name.into());
        let extensions = extensions.iter().map(|e| in_a_line(&e.to_string()));
        let extensions: Vec<_> = extensions.collect();
        self.portal = self.portal.add_filter(&name, &extensions);
        self.filters.push((name, extensions));
        self
    }

    pub fn set_directory(mut self, folder: impl AsRef<Path>) -> Self {
        let folder = folder.as_ref();
        self.portal = self.portal.set_directory(folder);
        self.directory = Some(folder.to_owned()).filter(|f| f.is_absolute());
        self
    }

    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        // (A name, not a way into another folder.)
        self.name = in_a_line(&name.into()).replace('/', "-");
        self.portal = self.portal.set_file_name(&self.name);
        self
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        let _over = Over;
        match self.with_kdialog(Wanted::File) {
            Some(chosen) => chosen.into_iter().next(),
            None => self.portal.pick_file(),
        }
    }

    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        let _over = Over;
        match self.with_kdialog(Wanted::Files) {
            Some(chosen) => Some(chosen).filter(|chosen| !chosen.is_empty()),
            None => self.portal.pick_files(),
        }
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        let _over = Over;
        match self.with_kdialog(Wanted::Folder) {
            Some(chosen) => chosen.into_iter().next(),
            None => self.portal.pick_folder(),
        }
    }

    pub fn save_file(self) -> Option<PathBuf> {
        let _over = Over;
        match self.with_kdialog(Wanted::NewFile) {
            Some(chosen) => chosen.into_iter().next(),
            None => self.portal.save_file(),
        }
    }

    /// What the user chose in `kdialog`'s dialog, nothing if they closed it. `None`: the portal's
    /// is the one to show.
    fn with_kdialog(&self, wanted: Wanted) -> Option<Vec<PathBuf>> {
        let session = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_default();
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if !portals_falls_behind(self.owner, &session, &desktop) {
            return None;
        }
        let dirs = bae_platform::AppDirs::resolve().ok();
        let places = Places(dirs.map(|dirs| dirs.state_file("dialog-folders.json")));
        let chosen = self.shown_by(OsStr::new("kdialog"), wanted, &self.start(wanted, &places))?;
        if let Some(first) = chosen.first() {
            places.note(&self.kind(wanted), folder_of(first, wanted));
        }
        Some(chosen)
    }

    /// The folder it starts in: the one asked for, else the last one with such files, else the
    /// last one at all. (KDE's portal keeps that itself, `kdialog` does not.)
    fn start(&self, wanted: Wanted, places: &Places) -> PathBuf {
        let last = places.all();
        let last = [self.kind(wanted).as_str(), ""].map(|kind| last.get(kind).cloned());
        let folders = [self.directory.clone()].into_iter().chain(last).flatten();
        let folders: Vec<_> = folders.collect();
        within(LOOKS_WITHIN, move || folders.iter().find_map(|f| there(f)))
            .flatten()
            .or_else(bae_platform::home_dir)
            .unwrap_or_else(|| "/".into())
    }

    /// Which last folder it has in common with others: those for the same files.
    fn kind(&self, wanted: Wanted) -> String {
        match wanted {
            Wanted::Folder => "/".to_owned(),
            _ => {
                let all = self.filters.iter().flat_map(|(_, extensions)| extensions);
                all.map(String::as_str).collect::<Vec<_>>().join(" ")
            }
        }
    }

    fn shown_by(&self, program: &OsStr, wanted: Wanted, start: &Path) -> Option<Vec<PathBuf>> {
        let mut command = Command::new(program);
        command.args(self.arguments(wanted, start));
        let (ended, said, complained) = match run(command) {
            Ok(done) => done,
            Err(error) => {
                tracing::info!("no kdialog, the portal's dialog will do: {error}");
                return None;
            }
        };
        let chosen = answer(ended, &said, |path| match wanted {
            Wanted::NewFile => path.parent().is_some_and(Path::is_dir),
            _ => path.exists(),
        });
        if chosen.is_none() {
            let complained = String::from_utf8_lossy(&complained);
            let complained = complained.trim().lines().next_back().unwrap_or_default();
            tracing::warn!("kdialog showed no dialog ({ended}): {complained}");
        }
        chosen
    }

    fn arguments(&self, wanted: Wanted, start: &Path) -> Vec<OsString> {
        let mut all: Vec<OsString> = Vec::new();
        if let Some(owner) = self.owner {
            all.extend(["--attach".into(), owner.to_string().into()]);
        }
        if !self.title.is_empty() {
            all.push(format!("--title={}", self.title).into());
        }
        let asks: &[&str] = match wanted {
            Wanted::File => &["--getopenfilename"],
            Wanted::Files => &["--multiple", "--separate-output", "--getopenfilename"],
            Wanted::Folder => &["--getexistingdirectory"],
            Wanted::NewFile => &["--getsavefilename"],
        };
        all.extend(asks.iter().map(Into::into));
        // (With the "/" at the end it is the folder it starts in, not a name in the one above.)
        let name = match wanted {
            Wanted::NewFile => self.name.as_str(),
            _ => "",
        };
        all.extend(["--".into(), start.join(name).into()]);
        if wanted != Wanted::Folder && !self.filters.is_empty() {
            all.push(patterns(&self.filters).into());
        }
        all
    }
}

/// Whether the portal's dialog would be a window of Wayland's in front of one of X11's, on a
/// desktop that has a better one.
fn portals_falls_behind(owner: Option<u32>, wayland: &OsStr, desktop: &str) -> bool {
    let is_kde = desktop
        .split(':')
        .any(|name| name.eq_ignore_ascii_case("KDE"));
    owner.is_some() && !wayland.is_empty() && is_kde
}

/// The kinds of files as KDE reads them, "Movies (.mov) (*.mov *.mp4)|All Files (*)": what is
/// before the last bracket is the name. A name with what separates them would be several.
fn patterns(filters: &[(String, Vec<String>)]) -> String {
    let kinds = filters.iter().map(|(name, extensions)| {
        let extensions = extensions.iter().map(|extension| match extension.as_str() {
            "" | "*" => "*".to_owned(),
            extension => format!("*.{extension}"),
        });
        let extensions = extensions.collect::<Vec<_>>().join(" ");
        let name = name.replace(['|', '\\'], "/").replace(";;", ";");
        format!("{name} ({extensions})")
    });
    kinds.collect::<Vec<_>>().join("|")
}

/// A script's texts may have anything in them.
fn in_a_line(text: &str) -> String {
    text.replace(char::is_control, " ")
}

/// Runs `command`, which goes through XWayland and ends with BAE: how it ended, what it said and
/// what it complained about.
fn run(mut command: Command) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    // Files, not pipes: a program that KDE starts for the dialog and keeps (for a network folder,
    // say) has what the dialog has open, and the end of a pipe would never come.
    let (mut said, mut complained) = (note()?, note()?);
    command
        .env("QT_QPA_PLATFORM", "xcb")
        // BAE's own libraries are not KDE's, and what it was started with is long used up.
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("DESKTOP_STARTUP_ID")
        .env_remove("XDG_ACTIVATION_TOKEN")
        .stdin(Stdio::null())
        .stdout(said.try_clone()?)
        .stderr(complained.try_clone()?);
    // SAFETY: asks nothing of the process it is a copy of but its number.
    let bae = unsafe { libc::getpid() };
    // SAFETY: all of these may be called between fork and exec.
    unsafe {
        command.pre_exec(move || {
            // It would get the signals this thread holds back, and never end by one.
            let mut none = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            if libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut()) != 0
                || libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0
            {
                return Err(io::Error::last_os_error());
            }
            // (BAE may have ended before that.)
            match libc::getppid() == bae {
                true => Ok(()),
                false => Err(io::Error::from_raw_os_error(libc::ESRCH)),
            }
        });
    }
    let ended = command.spawn()?.wait()?;
    let mut texts = [Vec::new(), Vec::new()];
    for (file, text) in [&mut said, &mut complained].into_iter().zip(&mut texts) {
        file.seek(SeekFrom::Start(0))?;
        file.read_to_end(text)?;
    }
    let [said, complained] = texts;
    Ok((ended, said, complained))
}

/// A file in memory that nobody else finds.
fn note() -> io::Result<File> {
    // SAFETY: a name that ends, and a descriptor that is this file's alone.
    unsafe {
        match libc::memfd_create(c"bae-dialog".as_ptr(), libc::MFD_CLOEXEC) {
            -1 => Err(io::Error::last_os_error()),
            descriptor => Ok(File::from_raw_fd(descriptor)),
        }
    }
}

/// What was chosen, going by how the dialog's program `ended` and what it `said`: nothing if the
/// dialog was closed, or its program was ended by somebody. `None`: there was no dialog, or it gave
/// something that is no file here (a folder of a server that is not mounted).
fn answer(
    ended: ExitStatus,
    said: &[u8],
    is_one: impl Fn(&Path) -> bool,
) -> Option<Vec<PathBuf>> {
    match (ended.code(), ended.signal()) {
        (Some(0), _) => {
            let mut chosen = paths(said);
            chosen.retain(|path| is_one(path));
            Some(chosen).filter(|chosen| !chosen.is_empty())
        }
        (Some(1), _) | (_, Some(libc::SIGTERM | libc::SIGKILL)) => Some(Vec::new()),
        _ => None,
    }
}

/// The paths in what `kdialog` said, a line for each. (A line that is no path is the rest of a
/// name with a line break in it.)
fn paths(said: &[u8]) -> Vec<PathBuf> {
    let mut all: Vec<Vec<u8>> = Vec::new();
    let said = said.strip_suffix(b"\n").unwrap_or(said);
    for line in said.split(|byte| *byte == b'\n') {
        match all.last_mut() {
            Some(name) if !line.starts_with(b"/") => {
                name.push(b'\n');
                name.extend(line);
            }
            _ => all.push(line.to_vec()),
        }
    }
    let all = all.into_iter().filter(|path| path.starts_with(b"/"));
    all.map(|path| OsString::from_vec(path).into()).collect()
}

fn folder_of(chosen: &Path, wanted: Wanted) -> &Path {
    match wanted {
        Wanted::Folder => chosen,
        _ => chosen.parent().unwrap_or(chosen),
    }
}

/// `folder`, or the next one above it if it was deleted. (Of a disk that is not there any more
/// nothing is near.)
fn there(folder: &Path) -> Option<PathBuf> {
    let near = folder.ancestors().take(3).find(|folder| folder.is_dir())?;
    Some(near.to_owned())
}

/// What `look` finds, if it does in time: a disk on another computer can take minutes to say that
/// it is not there.
fn within<T: Send + 'static>(
    time: Duration,
    look: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("bae-dialog-folder".into())
        .spawn(move || tell.send(look()))
        .ok()?;
    told.recv_timeout(time).ok()
}

/// The last folder of each [`FileDialog::kind`], and "": of any. A file, or nowhere.
struct Places(Option<PathBuf>);

impl Places {
    fn all(&self) -> BTreeMap<String, PathBuf> {
        let text = self.0.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        text.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn note(&self, kind: &str, folder: &Path) {
        let Some(file) = &self.0 else { return };
        let mut all = self.all();
        for kind in [kind, ""] {
            all.insert(kind.to_owned(), folder.to_owned());
        }
        let kept = serde_json::to_string_pretty(&all).map_err(io::Error::from);
        if let Err(error) = kept.and_then(|text| {
            std::fs::create_dir_all(file.parent().unwrap_or(file))?;
            std::fs::write(file, text)
        }) {
            tracing::warn!("cannot keep {}: {error}", file.display());
        }
    }
}

/// What the X server or Wayland had for BAE's windows while a dialog was open: BAE gets it all at
/// once when the dialog is closed, and would do it then.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Meanwhile {
    Nothing,
    /// A dialog was closed.
    Waits,
    /// It is being read.
    Comes,
}

thread_local! {
    static MEANWHILE: Cell<Meanwhile> = const { Cell::new(Meanwhile::Nothing) };
}

/// Ends with a dialog.
struct Over;

impl Drop for Over {
    fn drop(&mut self) {
        MEANWHILE.set(Meanwhile::Waits);
    }
}

/// The event loop begins to read what there is for BAE's windows.
pub(super) fn events_come() {
    MEANWHILE.set(match MEANWHILE.get() {
        Meanwhile::Waits => Meanwhile::Comes,
        _ => Meanwhile::Nothing,
    });
}

/// Whether `event` is a click, a key or the like from when a dialog was in front: as the system's own
/// dialogs have it, BAE does not hear of it. (It does of what was let go.)
pub(super) fn is_of_meanwhile(event: &WindowEvent) -> bool {
    MEANWHILE.get() == Meanwhile::Comes
        && match event {
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
            WindowEvent::MouseWheel { .. } | WindowEvent::CloseRequested => true,
            _ => false,
        }
}
