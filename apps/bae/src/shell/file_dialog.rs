//! The desktop's dialogs for files and folders on Linux, with the methods of `rfd::FileDialog`.
//!
//! rfd asks the desktop's portal for them. Under Wayland that dialog is a window of Wayland's and
//! cannot belong to one of X11's, which BAE's is there (through XWayland): the first click into
//! BAE put it behind BAE, which waits for its answer and looked as if it hung. KDE's `kdialog`
//! shows the same dialog, but goes through XWayland if it is told to and belongs to BAE's window
//! then: it stays in front of it. Everywhere else, and where there is no `kdialog`, the portal's
//! is the right one. Where that does not come `kdialog`'s will do, and if nothing comes BAE says so
//! ([`none_came`]).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::ops::Range;
use std::os::fd::FromRawFd as _;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use bae_ui::theme::color::PANEL;
use winit::event::{ElementState, Ime, WindowEvent};
use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use winit::window::Window;
use x11rb::connection::Connection as _;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux,
    ConnectionExt as _, CreateGCAux, EventMask, PropMode, Rectangle,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::ends_linux::OpenDialog;
use crate::i18n::tr;

/// A dialog that is not there by then does not come any more.
const COMES_WITHIN: Duration = Duration::from_secs(20);
/// Nobody closes a dialog as soon as this: it did not come.
const AT_ONCE: Duration = Duration::from_millis(200);
/// A disk that does not say by then whether it has a folder is on a computer that is away.
const LOOKS_WITHIN: Duration = Duration::from_secs(1);
/// BAE's icon in the desktop's menu.
const ICON: &str = "io.github.felixdad.bae";

/// A dialog to be shown.
#[derive(Clone, Default)]
pub(super) struct FileDialog {
    /// The same, asked of the portal.
    portal: rfd::FileDialog,
    /// BAE's window that it belongs to, if that is one of X11's.
    owner: Option<Owner>,
    title: String,
    filters: Vec<(String, Vec<String>)>,
    directory: Option<PathBuf>,
    name: String,
}

/// From where to where something goes, across and down.
type Area = [Range<i32>; 2];

/// A window of BAE's by its number, and the screens there are.
#[derive(Clone)]
struct Owner {
    window: u32,
    screens: Vec<Area>,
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

    pub fn set_parent(mut self, parent: &Window) -> Self {
        // (An answer of the X server, so that it has heard all that was asked of it before: the
        // window of the menu that this was chosen in goes, and does not stay over the dialog.)
        let _ = parent.outer_position();
        let handle = parent.window_handle().ok().map(|handle| handle.as_raw());
        self.owner = handle.and_then(of_x11).map(|window| Owner {
            window,
            screens: parent
                .available_monitors()
                .map(|screen| area(screen.position().into(), screen.size().into()))
                .collect(),
        });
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
        self.directory = Some(folder.as_ref().to_owned()).filter(|f| f.is_absolute());
        self
    }

    pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
        // (A name, not a way into another folder.)
        self.name = in_a_line(&name.into()).replace('/', "-");
        self.portal = self.portal.set_file_name(&self.name);
        self
    }

    pub fn pick_file(self) -> Option<PathBuf> {
        self.shown(Wanted::File).into_iter().next()
    }

    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        Some(self.shown(Wanted::Files)).filter(|chosen| !chosen.is_empty())
    }

    pub fn pick_folder(self) -> Option<PathBuf> {
        self.shown(Wanted::Folder).into_iter().next()
    }

    pub fn save_file(self) -> Option<PathBuf> {
        self.shown(Wanted::NewFile).into_iter().next()
    }

    /// What the user chose, nothing if they closed the dialog.
    fn shown(self, wanted: Wanted) -> Vec<PathBuf> {
        let open = Open::over(self.owner.as_ref());
        let dialog = self.with_a_title(wanted);
        let said = |name| std::env::var(name).unwrap_or_default();
        let [display, session, desktop] =
            ["WAYLAND_DISPLAY", "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP"].map(said);
        let kdialogs = || dialog.by_kdialog(wanted, &open);
        let portals = || dialog.by_the_portal(wanted, &open);
        match portal_falls_behind(dialog.owner.is_some(), &display, &session, &desktop) {
            true => first_to_come([&kdialogs, &portals]),
            false => first_to_come([&portals, &kdialogs]),
        }
    }

    /// Those of other systems have one of their own where BAE gives none; here it would be
    /// "KDialog", or nothing.
    fn with_a_title(self, wanted: Wanted) -> Self {
        if !self.title.is_empty() {
            return self;
        }
        self.set_title(match wanted {
            Wanted::File | Wanted::Files => tr("Open"),
            Wanted::Folder => tr("Select Folder"),
            Wanted::NewFile => tr("Save As"),
        })
    }

    /// What the user chose in the portal's dialog, nothing if they closed it. `None`: it did not
    /// come.
    fn by_the_portal(&self, wanted: Wanted, open: &Open) -> Option<Vec<PathBuf>> {
        let (dialog, asked) = (self.for_the_portal(), Instant::now());
        let (chosen, is_left) = open.is_left_for(|| -> Vec<_> {
            match wanted {
                Wanted::File => dialog.pick_file().into_iter().collect(),
                Wanted::Files => dialog.pick_files().unwrap_or_default(),
                Wanted::Folder => dialog.pick_folder().into_iter().collect(),
                Wanted::NewFile => dialog.save_file().into_iter().collect(),
            }
        });
        if !chosen.is_empty() || came(is_left, asked.elapsed(), desktop_has_one) {
            return Some(chosen);
        }
        tracing::warn!("no dialog from the desktop in {:.1?}", asked.elapsed());
        None
    }

    /// In the folder asked for or what is left of it: `zenity`, which rfd takes where there is no
    /// portal, does not come at all for a folder that is not there (yet).
    fn for_the_portal(&self) -> rfd::FileDialog {
        let asked = self.directory.iter().cloned().collect();
        // (An empty one is none.)
        let folder = one_there(asked).unwrap_or_default();
        let portal = self.portal.clone().set_directory(&folder);
        match beside_folders(folder.join(&self.name)).file_name() {
            Some(name) if !self.name.is_empty() => portal.set_file_name(name.to_string_lossy()),
            _ => portal,
        }
    }

    /// The same in `kdialog`'s.
    fn by_kdialog(&self, wanted: Wanted, open: &Open) -> Option<Vec<PathBuf>> {
        let dirs = bae_platform::AppDirs::resolve().ok();
        let places = Places(dirs.map(|dirs| dirs.state_file("dialog-folders.json")));
        let start = self.start(wanted, &places);
        let program = OsStr::new("kdialog");
        let is_there = |process| open.look_after(process);
        let chosen = self.shown_by(program, wanted, &start, COMES_WITHIN, is_there)?;
        if let Some(first) = chosen.first() {
            places.note(&self.kind(wanted), &folder_of(first, wanted));
        }
        Some(chosen)
    }

    /// The folder it starts in: the one asked for, else the last one with such files, else the
    /// last one at all. (KDE's portal keeps that itself, `kdialog` does not.)
    fn start(&self, wanted: Wanted, places: &Places) -> PathBuf {
        let last = places.all();
        let last = [self.kind(wanted).as_str(), ""].map(|kind| last.get(kind).cloned());
        let folders = [self.directory.clone()].into_iter().chain(last).flatten();
        one_there(folders.collect())
            .or_else(bae_platform::dirs::home_dir)
            .unwrap_or_else(|| "/".into())
    }

    /// Which last folder it has in common with others: those for the same files, that is, with the
    /// same extension first. (Open Project and Save As.)
    fn kind(&self, wanted: Wanted) -> String {
        match wanted {
            Wanted::Folder => "/".to_owned(),
            _ => {
                let first = self.filters.first().and_then(|(_, all)| all.first());
                first.cloned().unwrap_or_default()
            }
        }
    }

    fn shown_by(
        &self,
        program: &OsStr,
        wanted: Wanted,
        start: &Path,
        comes_within: Duration,
        is_there: impl Fn(u32) -> bool,
    ) -> Option<Vec<PathBuf>> {
        let show = |asks| {
            let shown = run(self.command(program, asks), comes_within, &is_there);
            let shown = shown.inspect_err(|error| tracing::warn!("kdialog shows nothing: {error}"));
            shown.ok()
        };
        // (More often than anybody chooses what is not here: BAE does not hang on a `kdialog` that
        // gives nothing else.)
        for _ in 0..20 {
            let (ended, said, complained) = show(self.arguments(wanted, start))?;
            let answer = answer(ended, &said, |path| match wanted {
                Wanted::NewFile => path.parent().is_some_and(Path::is_dir),
                _ => path.exists(),
            });
            if let Answer::Chosen(chosen) = answer {
                return Some(chosen);
            }
            let complained = String::from_utf8_lossy(&complained);
            let complained = complained.trim().lines().next_back().unwrap_or_default();
            tracing::warn!("no file from kdialog ({ended}): {complained}");
            if answer == Answer::NoDialog {
                return None;
            }
            let (ended, ..) = show(self.not_here())?;
            // Ended by somebody, like the dialog when the desktop does. (Else it was read, and the
            // dialog comes again. It gives 0 for "OK", 2 for Escape and for its X.)
            if ended.code().is_none() {
                return Some(Vec::new());
            }
        }
        None
    }

    /// `program`, to be a window of X11's if it is to belong to one.
    fn command(&self, program: &OsStr, asks: Vec<OsString>) -> Command {
        let mut command = Command::new(program);
        command.args(asks);
        if self.owner.is_some() {
            command.env("QT_QPA_PLATFORM", "xcb");
        }
        command
    }

    /// What every window of `kdialog`'s is told: whose it is, and what it is called.
    fn beginning(&self) -> Vec<OsString> {
        let mut all: Vec<OsString> = Vec::new();
        if let Some(owner) = &self.owner {
            all.extend(["--attach".into(), owner.window.to_string().into()]);
        }
        all.push(format!("--title={}", self.title).into());
        all.push(format!("--icon={ICON}").into());
        all
    }

    /// Says why there is no folder from the dialog, which looked as if it had taken one.
    fn not_here(&self) -> Vec<OsString> {
        let why = tr(
            "BAE cannot use that: it is not on this computer. “Network”, “Trash” and “Recent” are \
             lists of KDE's.\n\nChoose one of your folders, or one of a server that is mounted.",
        );
        let mut all = self.beginning();
        all.extend(["--sorry".into(), why.into()]);
        all
    }

    fn arguments(&self, wanted: Wanted, start: &Path) -> Vec<OsString> {
        let mut all = self.beginning();
        let asks: &[&str] = match wanted {
            Wanted::File => &["--getopenfilename"],
            Wanted::Files => &["--multiple", "--separate-output", "--getopenfilename"],
            Wanted::Folder => &["--getexistingdirectory"],
            Wanted::NewFile => &["--getsavefilename"],
        };
        all.extend(asks.iter().map(Into::into));
        // (With the "/" at the end it is the folder it starts in, not a name in the one above.)
        let place = match wanted {
            Wanted::NewFile if !self.name.is_empty() => beside_folders(start.join(&self.name)),
            _ => start.join(""),
        };
        all.extend(["--".into(), place.into()]);
        if wanted != Wanted::Folder && !self.filters.is_empty() {
            all.push(patterns(&self.filters).into());
        }
        all
    }
}

pub(super) fn is_of_x11(window: &Window) -> bool {
    let handle = window.window_handle();
    handle.is_ok_and(|handle| of_x11(handle.as_raw()).is_some())
}

/// The number of a window of X11's.
fn of_x11(window: RawWindowHandle) -> Option<u32> {
    match window {
        RawWindowHandle::Xlib(handle) => handle.window.try_into().ok(),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

/// What was chosen in the first of these dialogs that comes. (`None` of one: it did not.)
fn first_to_come(dialogs: [&dyn Fn() -> Option<Vec<PathBuf>>; 2]) -> Vec<PathBuf> {
    let chosen = dialogs.into_iter().find_map(|dialog| dialog());
    if chosen.is_none() {
        tracing::error!("no dialog for files came, neither kdialog's nor the desktop's");
        NONE_CAME.store(true, Ordering::Relaxed);
    }
    chosen.unwrap_or_default()
}

static NONE_CAME: AtomicBool = AtomicBool::new(false);

/// What to tell the user if there should have been a dialog since the last time, and none came.
pub(super) fn none_came() -> Option<&'static str> {
    let none_came = NONE_CAME.swap(false, Ordering::Relaxed);
    none_came.then(|| {
        tr(
            "The window for choosing a file did not open. On Linux another program shows it for \
             BAE.\n\nInstall the package “kdialog” and try again.",
        )
    })
}

/// Whether there was a dialog that gave nothing `after` such a time. rfd says the same when the
/// desktop could not show one, at once or much later: then the keyboard never left BAE's window.
/// (`None`: nobody could see that.)
fn came(is_left: Option<bool>, after: Duration, can_come: impl Fn() -> bool) -> bool {
    is_left.unwrap_or_else(|| after > AT_ONCE && can_come())
}

/// Whether rfd can show a dialog: the desktop's portal has one for files, or there is `zenity`.
fn desktop_has_one() -> bool {
    let nothing = || Stdio::null();
    let portal = Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            "--reply-timeout=2000",
            "--dest=org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.DBus.Properties.Get",
            "string:org.freedesktop.portal.FileChooser",
            "string:version",
        ])
        .stdin(nothing())
        .stdout(nothing())
        .stderr(nothing())
        .status();
    // (Without `dbus-send` nobody knows.)
    portal.map_or(true, |ended| ended.success()) || is_installed("zenity")
}

/// `place` for a new file, or the next one after it (as Increment and Save counts) if that is a
/// folder. A dialog goes into it and asks for a name there, which is the inside of a project that
/// is still a folder, or of what was collected before.
fn beside_folders(place: PathBuf) -> PathBuf {
    let asked = place.clone();
    let look = move || match asked.is_dir() {
        true => crate::files::incremented(&asked),
        false => asked,
    };
    within(LOOKS_WITHIN, look).unwrap_or(place)
}

fn is_installed(program: &str) -> bool {
    let folders = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
}

/// Whether the portal's dialog would be a window of Wayland's in front of one `of_x11`, on a
/// desktop that has a better one. (Without a `display` of Wayland's for BAE the session is still
/// the one it is.)
fn portal_falls_behind(of_x11: bool, display: &str, session: &str, desktop: &str) -> bool {
    let mut names = desktop.split(':');
    let is_kde = names.any(|name| name.eq_ignore_ascii_case("KDE"));
    of_x11 && is_kde && (!display.is_empty() || session == "wayland")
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

/// Runs `command`, which ends with BAE: how it ended, what it said and what it complained about.
/// One whose dialog does not come is ended. (`is_there` is asked with the number of its process
/// until it has ended.)
fn run(
    mut command: Command,
    comes_within: Duration,
    is_there: impl Fn(u32) -> bool,
) -> io::Result<(ExitStatus, Vec<u8>, Vec<u8>)> {
    // Files, not pipes: a program that KDE starts for the dialog and keeps (for a network folder,
    // say) has what the dialog has open, and the end of a pipe would never come.
    let (mut said, mut complained) = (note()?, note()?);
    command
        // BAE's own libraries are not KDE's, and what it was started with is long used up.
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("DESKTOP_STARTUP_ID")
        .env_remove("XDG_ACTIVATION_TOKEN")
        .stdin(Stdio::null())
        .stdout(said.try_clone()?)
        .stderr(complained.try_clone()?);
    let bae = std::process::id();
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
            match libc::getppid().cast_unsigned() == bae {
                true => Ok(()),
                false => Err(io::Error::from_raw_os_error(libc::ESRCH)),
            }
        });
    }
    let mut child = command.spawn()?;
    OpenDialog::shown_by(child.id());
    let (began, mut came) = (Instant::now(), false);
    let ended = loop {
        if let Some(ended) = child.try_wait()? {
            break ended;
        }
        came |= is_there(child.id());
        if !came && began.elapsed() > comes_within {
            let _ = child.kill();
            child.wait()?;
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(match came {
            // It is the user's turn, for as long as they like.
            true => 30,
            // (Soon, so that nobody sees the dialog in the place it leaves then.)
            false => 5,
        }));
    };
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

/// What `kdialog`'s dialog gave.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// Nothing if the dialog was closed, or its program was ended by somebody.
    Chosen(Vec<PathBuf>),
    /// Something that is no file here: "Network", "Trash", a server that is not mounted.
    NotHere,
    NoDialog,
}

/// Going by how the dialog's program `ended` and what it `said`.
fn answer(ended: ExitStatus, said: &[u8], is_one: impl Fn(&Path) -> bool) -> Answer {
    match (ended.code(), ended.signal()) {
        (Some(0), _) => {
            let mut chosen = paths(said);
            chosen.retain(|path| is_one(path));
            match chosen.is_empty() {
                false => Answer::Chosen(chosen),
                true if said.trim_ascii().is_empty() => Answer::NoDialog,
                true => Answer::NotHere,
            }
        }
        (Some(1), _) | (_, Some(libc::SIGTERM | libc::SIGKILL)) => Answer::Chosen(Vec::new()),
        _ => Answer::NoDialog,
    }
}

/// The paths in what `kdialog` said, a line for each, without the "/" at the end of a folder's.
/// (A line that is no path is the rest of a name with a line break in it.)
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
    let all = all.map(|path| PathBuf::from(OsString::from_vec(path)));
    all.map(|path| path.components().collect()).collect()
}

/// Where the next dialog starts. That is not the inside of a project of BAE's which is still a
/// folder: a new one would be saved in it.
fn folder_of(chosen: &Path, wanted: Wanted) -> PathBuf {
    let folder = match wanted {
        Wanted::Folder => chosen,
        _ => chosen.parent().unwrap_or(chosen),
    };
    let project = crate::files::save_target(folder);
    match (crate::files::is_bae_project_dir(&project), project.parent()) {
        (true, Some(above)) => above.to_owned(),
        _ => folder.to_owned(),
    }
}

/// The first of `folders` that is there, or what is left of it. (All are looked for at once: one
/// on a disk that does not answer takes the time of no other.)
fn one_there(folders: Vec<PathBuf>) -> Option<PathBuf> {
    let looks = folders.into_iter();
    let looks = looks.map(|folder| answer_of(move || there(&folder, Path::is_dir)));
    first_told(looks.collect())
}

fn first_told(looks: Vec<Receiver<Option<PathBuf>>>) -> Option<PathBuf> {
    let began = Instant::now();
    looks.into_iter().find_map(|told| {
        let left = LOOKS_WITHIN.saturating_sub(began.elapsed());
        told.recv_timeout(left).ok().flatten()
    })
}

/// `folder`, or the next one above it that `is_one`, if it was deleted. Of a disk that is not there
/// any more nothing is near: above it are only the folders of other disks.
fn there(folder: &Path, is_one: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let near = folder.ancestors().find(|folder| is_one(folder))?;
    let everybodys = [
        "/",
        "/home",
        "/mnt",
        "/run",
        "/run/user",
        "/media",
        "/run/media",
    ];
    // (Below these it is one of each user.)
    let users = ["/run/user", "/media", "/run/media"].map(Path::new);
    let is_near = !everybodys.map(Path::new).contains(&near)
        && !near.parent().is_some_and(|above| users.contains(&above));
    (near == folder || is_near).then(|| near.to_owned())
}

/// What `look` finds, if it does in time: a disk on another computer can take minutes to say that
/// it is not there.
fn within<T: Send + 'static>(
    time: Duration,
    look: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    answer_of(look).recv_timeout(time).ok()
}

/// Where to wait for what `look` finds, on a thread of its own.
fn answer_of<T: Send + 'static>(look: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (tell, told) = std::sync::mpsc::channel();
    let thread = std::thread::Builder::new().name("bae-dialog-folder".into());
    // (Where there is none nobody tells, and nobody waits.)
    drop(thread.spawn(move || tell.send(look())));
    told
}

/// The last folder of each [`FileDialog::kind`], and "": of any. A file, or nowhere.
struct Places(Option<PathBuf>);

impl Places {
    fn all(&self) -> BTreeMap<String, PathBuf> {
        let text = self
            .0
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok());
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

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        WM_PROTOCOLS,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_WM_PID,
        _NET_WM_PING,
    }
}

/// BAE for as long as a dialog is open, when it answers nobody.
struct Open {
    server: Option<Server>,
    /// What each of BAE's windows takes part in, to be told again.
    protocols: Vec<(u32, Vec<u32>)>,
    pictures: Vec<Picture>,
    /// The windows there were before the dialog.
    before: Vec<u32>,
    /// The dialog's process and its window, once that is there.
    dialog: Cell<Option<(u32, u32)>>,
    /// The window that had the keyboard when it was looked last.
    active: Cell<u32>,
}

/// What a window of BAE's shows where it has to be drawn again: BAE paints nothing while a dialog
/// is open, and one that was minimised or made larger came back empty.
struct Picture {
    window: u32,
    /// As large as the window can get. (The server puts one that is smaller there side by side.)
    picture: u32,
    pen: u32,
}

/// The X server, asked about the window `owner` of BAE's.
struct Server {
    connection: RustConnection,
    root: u32,
    owner: Owner,
    atoms: Atoms,
}

impl Open {
    /// A desktop asks a window whether it is still alive, KDE when it is to be closed: BAE would be
    /// said not to respond, and be offered to be ended with all that is not saved. Nobody asks a
    /// window that does not say that it answers.
    fn over(owner: Option<&Owner>) -> Self {
        OpenDialog::opens();
        let server = owner.and_then(|owner| Server::reached(owner.clone()));
        let mut protocols = Vec::new();
        let mut pictures = Vec::new();
        for (server, window) in server.iter().flat_map(|s| s.windows().map(move |w| (s, w))) {
            let all = server.numbers(window, server.atoms.WM_PROTOCOLS);
            let ping = server.atoms._NET_WM_PING;
            if all.contains(&ping) {
                let others: Vec<_> = all.iter().copied().filter(|p| *p != ping).collect();
                server.set_protocols(window, &others);
                pictures.extend(server.picture_for(window));
                protocols.push((window, all));
            }
        }
        Open {
            before: server.iter().flat_map(Server::all_windows).collect(),
            server,
            protocols,
            pictures,
            dialog: Cell::default(),
            active: Cell::default(),
        }
    }

    /// Whether the dialog of `process` is there by now. (Nobody knows without the server: then it
    /// is taken to be.) It stays in front of BAE for as long as this is asked.
    fn look_after(&self, process: u32) -> bool {
        let Some(server) = &self.server else {
            return true;
        };
        if let Some((_, dialog)) = self.dialog.get().filter(|(whose, _)| *whose == process) {
            self.keep_in_front(server, dialog);
            return true;
        }
        let dialog = the_dialog(
            &server.all_windows(),
            &self.before,
            |window| server.numbers(window, server.atoms._NET_WM_PID) == [process],
            |window| {
                let owner = server.numbers(window, AtomEnum::WM_TRANSIENT_FOR.into());
                owner == [server.owner.window] && !server.is_baes(window)
            },
        );
        if let Some(dialog) = dialog {
            server.tie(dialog);
            server.center(dialog);
            // (What BAE painted last may have come only after the first time: that was still with
            // the menu that the dialog was chosen from.)
            for picture in &self.pictures {
                server.take(picture);
            }
            self.dialog.set(Some((process, dialog)));
        }
        dialog.is_some()
    }

    /// What `shown` gives, and whether the keyboard went from BAE to another window meanwhile.
    /// (`None`: nobody knows, or BAE did not have it.)
    fn is_left_for<T>(&self, shown: impl FnOnce() -> T) -> (T, Option<bool>) {
        let server = self.server.as_ref();
        let server = server.filter(|server| server.is_baes(server.active()) && server.tells_news());
        let given = shown();
        let is_left = server.map(|server| {
            // (Its answer comes behind all the news there were before.)
            server.active();
            let news = || server.connection.poll_for_event().ok().flatten();
            std::iter::from_fn(news).any(|news| match news {
                Event::PropertyNotify(news) => news.atom == server.atoms._NET_ACTIVE_WINDOW,
                _ => false,
            })
        });
        (given, is_left)
    }

    /// Hands the keyboard on to `dialog` where a window of BAE's gets it. KDE does that for the one
    /// the dialog belongs to, but not for a floating panel: a click into that put it over the
    /// dialog, and BAE, which waits for the answer, looked as if it hung again.
    fn keep_in_front(&self, server: &Server, dialog: u32) {
        let active = server.active();
        // (Once each time: it does not fight with a desktop that will not.)
        if self.active.replace(active) != active && server.is_baes(active) {
            server.activate(dialog);
        }
    }
}

/// Which of the windows there are `now` is the dialog: one `of_its_process`, or one of another that
/// belongs to BAE's and came after those there were `before`. (A plug-in's window does, too.)
fn the_dialog(
    now: &[u32],
    before: &[u32],
    of_its_process: impl Fn(u32) -> bool,
    is_baes_own: impl Fn(u32) -> bool,
) -> Option<u32> {
    let own = now.iter().find(|window| of_its_process(**window));
    let new = || {
        let mut new = now.iter().filter(|window| !before.contains(window));
        new.find(|window| is_baes_own(**window))
    };
    own.or_else(new).copied()
}

impl Drop for Open {
    fn drop(&mut self) {
        OpenDialog::closes();
        if let Some(server) = &self.server {
            for (window, protocols) in &self.protocols {
                server.set_protocols(*window, protocols);
                server.set_background(*window, x11rb::NONE);
            }
        }
        // The rest of this round, and the next.
        MEANWHILE.set(2);
    }
}

impl Server {
    fn reached(owner: Owner) -> Option<Self> {
        let (connection, screen) = RustConnection::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        let atoms = Atoms::new(&connection).ok()?.reply().ok()?;
        Some(Server {
            connection,
            root,
            owner,
            atoms,
        })
    }

    fn all_windows(&self) -> Vec<u32> {
        self.numbers(self.root, self.atoms._NET_CLIENT_LIST)
    }

    /// BAE's windows, the floating ones too.
    fn windows(&self) -> impl Iterator<Item = u32> {
        let all = self.all_windows();
        all.into_iter().filter(|window| self.is_baes(*window))
    }

    /// Whether it says from now on what changes on the desktop, as which window has the keyboard.
    fn tells_news(&self) -> bool {
        let news = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        let asked = self.connection.change_window_attributes(self.root, &news);
        asked.is_ok_and(|asked| asked.check().is_ok())
    }

    /// The window with the keyboard. (0: one of Wayland's, or none.)
    fn active(&self) -> u32 {
        let active = self.numbers(self.root, self.atoms._NET_ACTIVE_WINDOW);
        active.first().copied().unwrap_or_default()
    }

    /// (The numbers a program gives its windows begin alike.)
    fn is_baes(&self, window: u32) -> bool {
        (window ^ self.owner.window) & !self.connection.setup().resource_id_mask == 0
    }

    /// Has `dialog` belong to BAE's window. (It does so by itself, but for a `kdialog` that was
    /// built without X11 and passes `--attach` over.)
    fn tie(&self, dialog: u32) {
        let (name, owner) = (AtomEnum::WM_TRANSIENT_FOR, [self.owner.window]);
        self.set(dialog, name.into(), AtomEnum::WINDOW, &owner);
    }

    /// Asks for `window` to come to the front and get the keyboard, as a task bar does for the
    /// user. (A program that asks for itself may be refused.)
    fn activate(&self, window: u32) {
        let (kind, for_the_user) = (self.atoms._NET_ACTIVE_WINDOW, [2_u32, 0, 0, 0, 0]);
        let asks = ClientMessageEvent::new(32, window, kind, for_the_user);
        let to = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let asked = self.connection.send_event(false, self.root, to, asks);
        if let Some(error) = asked.ok().and_then(|asked| asked.check().err()) {
            tracing::debug!("the X server refuses: {error}");
        }
    }

    /// Puts `dialog` in the middle of BAE's window. (It comes in the middle of the screen the
    /// pointer is on, by a size it had before.)
    fn center(&self, dialog: u32) -> Option<()> {
        let x11 = &self.connection;
        let size = |window| {
            let size = x11.get_geometry(window).ok()?.reply().ok()?;
            Some((size.width.into(), size.height.into()))
        };
        let corner = x11.translate_coordinates(self.owner.window, self.root, 0, 0);
        let corner = corner.ok()?.reply().ok()?;
        let corner = (corner.dst_x.into(), corner.dst_y.into());
        let window = area(corner, size(self.owner.window)?);
        let [left, top] = in_the_middle(size(dialog)?, &window, &self.owner.screens);
        // (Asked for like this, KWin keeps it clear of the desktop's panels as well. What it says
        // of the room they leave is wrong after the scale was changed.)
        let moved = ConfigureWindowAux::new().x(left).y(top);
        x11.configure_window(dialog, &moved).ok()?;
        x11.flush().ok()
    }

    fn numbers(&self, window: u32, property: u32) -> Vec<u32> {
        let asked = (self.connection).get_property(
            false,
            window,
            property,
            AtomEnum::ANY,
            0,
            u32::from(u16::MAX),
        );
        let answer = asked.ok().and_then(|asked| asked.reply().ok());
        answer
            .and_then(|answer| Some(answer.value32()?.collect()))
            .unwrap_or_default()
    }

    fn set_protocols(&self, window: u32, protocols: &[u32]) {
        self.set(window, self.atoms.WM_PROTOCOLS, AtomEnum::ATOM, protocols);
    }

    /// Has `window` keep the picture it has now.
    fn picture_for(&self, window: u32) -> Option<Picture> {
        let x11 = &self.connection;
        let now = x11.get_geometry(window).ok()?.reply().ok()?;
        let [width, height] = largest([now.width, now.height], &self.owner.screens);
        let (picture, pen) = (x11.generate_id().ok()?, x11.generate_id().ok()?);
        x11.create_pixmap(now.depth, picture, window, width, height)
            .ok()?;
        let empty = u32::from_be_bytes(PANEL.to_array()).rotate_right(8);
        let quiet = CreateGCAux::new().graphics_exposures(0).foreground(empty);
        x11.create_gc(pen, picture, &quiet).ok()?;
        let all = Rectangle {
            width,
            height,
            ..Default::default()
        };
        x11.poly_fill_rectangle(picture, pen, &[all]).ok()?;
        // (Both go with the connection.)
        let picture = Picture {
            window,
            picture,
            pen,
        };
        self.take(&picture)?;
        Some(picture)
    }

    /// Takes the `picture` again. (Without a compositor what lies behind another window stays as it
    /// was in it.)
    fn take(&self, picture: &Picture) -> Option<()> {
        let x11 = &self.connection;
        let (window, to) = (picture.window, picture.picture);
        let now = x11.get_geometry(window).ok()?.reply().ok()?;
        x11.copy_area(window, to, picture.pen, 0, 0, 0, 0, now.width, now.height)
            .ok()?;
        self.set_background(window, to);
        Some(())
    }

    fn set_background(&self, window: u32, picture: u32) {
        let picture = ChangeWindowAttributesAux::new().background_pixmap(picture);
        let set = self.connection.change_window_attributes(window, &picture);
        if let Some(error) = set.ok().and_then(|set| set.check().err()) {
            tracing::debug!("the X server refuses: {error}");
        }
    }

    fn set(&self, window: u32, property: u32, kind: AtomEnum, numbers: &[u32]) {
        let (x11, replace) = (&self.connection, PropMode::REPLACE);
        let set = x11.change_property32(replace, window, property, kind, numbers);
        if let Some(error) = set.ok().and_then(|set| set.check().err()) {
            tracing::debug!("the X server refuses: {error}");
        }
    }
}

/// The size of a window that is so large `now`, or of one on any of the screens.
fn largest(now: [u16; 2], screens: &[Area]) -> [u16; 2] {
    let of_screens = |axis: usize| {
        let sizes = screens.iter().map(move |screen| screen[axis].len());
        sizes.filter_map(|size| u16::try_from(size).ok())
    };
    [0, 1].map(|axis| of_screens(axis).fold(now[axis], u16::max))
}

fn area((left, top): (i32, i32), (width, height): (u32, u32)) -> Area {
    let to = |from: i32, length| from.saturating_add_unsigned(length);
    [left..to(left, width), top..to(top, height)]
}

/// Left and top of a dialog so big in the middle of `window`, but with all of it on the one of
/// `screens` that has that middle.
fn in_the_middle(size: (u32, u32), window: &Area, screens: &[Area]) -> [i32; 2] {
    let middle = window
        .clone()
        .map(|side| i32::midpoint(side.start, side.end));
    let has_it = |screen: &&Area| (0..2).all(|axis| screen[axis].contains(&middle[axis]));
    let screen = screens.iter().find(has_it);
    let size = [size.0, size.1].map(u32::cast_signed);
    [0, 1].map(|axis| {
        let start = middle[axis].saturating_sub(size[axis] / 2);
        match screen.map(|screen| &screen[axis]) {
            Some(room) => start
                .min(room.end.saturating_sub(size[axis]))
                .max(room.start),
            None => start,
        }
    })
}

thread_local! {
    /// For how many more rounds of the event loop there may be events from when a dialog was open.
    /// BAE gets them all when the dialog is closed, and would do then what was clicked before.
    static MEANWHILE: Cell<u8> = const { Cell::new(0) };
    /// A menu was closed in the last pass of BAE's windows: their picture still has it.
    static MENU_CLOSED: Cell<bool> = const { Cell::new(false) };
}

/// The event loop is about to read what there is for BAE's windows, `window` among them.
pub(super) fn events_come(window: Option<&Window>) {
    let rounds = MEANWHILE.get();
    if rounds == 2
        && let Some(window) = window
    {
        // (The X server's answer comes behind all it had for BAE before.)
        let _ = window.outer_position();
    }
    MEANWHILE.set(rounds.saturating_sub(1));
}

/// Whether `event` is a click, a key or the like from when a dialog was open: as with the dialogs
/// of other systems, BAE does not hear of those, nor of a window that was to be closed then: BAE
/// was gone when the project had just been saved. (It hears of what was let go.)
pub(super) fn is_of_meanwhile(event: &WindowEvent) -> bool {
    MEANWHILE.get() > 0
        && match event {
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Pressed,
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Pressed,
            WindowEvent::MouseWheel { .. }
            | WindowEvent::Ime(Ime::Commit(_))
            | WindowEvent::CloseRequested => true,
            _ => false,
        }
}

/// Is there while a window's pass runs, to see whether a menu is closed in it.
pub(super) struct Menus {
    ctx: egui::Context,
    open: bool,
}

impl Menus {
    pub fn before(ctx: &egui::Context) -> Self {
        // (The floating windows' passes run inside the main one.)
        if ctx.viewport_id() == egui::ViewportId::ROOT {
            MENU_CLOSED.set(false);
        }
        Menus {
            ctx: ctx.clone(),
            open: egui::Popup::is_any_open(ctx),
        }
    }
}

impl Drop for Menus {
    fn drop(&mut self) {
        if self.open && !egui::Popup::is_any_open(&self.ctx) {
            MENU_CLOSED.set(true);
        }
    }
}

/// Whether BAE's windows are to be drawn once more before a dialog opens, which stops that: the
/// menu it was chosen from would stay there behind it.
pub(super) fn a_closed_menu_is_shown() -> bool {
    MENU_CLOSED.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_dialog() -> FileDialog {
        FileDialog {
            owner: Some(Owner {
                window: 0x2a00007,
                screens: Vec::new(),
            }),
            ..FileDialog::new()
        }
    }

    /// A program that does `script`, in place of `kdialog`.
    fn stand_in(folder: &Path, script: &str) -> PathBuf {
        let program = folder.join("kdialog");
        // (Written by another process: a file this one has open for writing cannot be started
        // while a test beside this one starts a program.)
        let written = Command::new("/bin/sh")
            .args([
                "-c",
                "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
                "sh",
            ])
            .arg(format!("#!/bin/sh\n{script}\n"))
            .arg(&program)
            .status();
        assert!(written.unwrap().success());
        program
    }

    fn shown(program: &Path, wanted: Wanted, start: &Path) -> Option<Vec<PathBuf>> {
        a_dialog().shown_by(program.as_os_str(), wanted, start, COMES_WITHIN, |_| true)
    }

    #[test]
    fn kdialog_is_for_a_window_of_x11s_on_kdes_wayland() {
        let display = "wayland-0";
        assert!(portal_falls_behind(true, display, "wayland", "KDE"));
        assert!(portal_falls_behind(true, display, "", "cachyos:KDE"));
        // (Started with `WAYLAND_DISPLAY=`, to be sure that it is one of X11's.)
        assert!(portal_falls_behind(true, "", "wayland", "KDE"));
        // A window of Wayland's, an X11 session, another desktop: the portal's dialog stays in
        // front, or nothing is known that does.
        assert!(!portal_falls_behind(false, display, "wayland", "KDE"));
        assert!(!portal_falls_behind(true, "", "x11", "KDE"));
        assert!(!portal_falls_behind(true, "", "", "KDE"));
        assert!(!portal_falls_behind(true, display, "wayland", "GNOME"));
        assert!(!portal_falls_behind(true, display, "wayland", ""));
    }

    #[test]
    fn kdialog_is_told_the_whole_request() {
        let words = |dialog: &FileDialog, wanted| {
            let words = dialog.arguments(wanted, Path::new("/home/me/My Films"));
            words.into_iter().map(|w| w.into_string().unwrap())
        };
        let open = a_dialog()
            .set_title("-Open\nProject")
            .add_filter("After Effects Project (.aep, .aet)", &["aep", "aet"])
            .add_filter("A|B\\n;;C\0", &["*"]);
        let kinds = "After Effects Project (.aep, .aet) (*.aep *.aet)|A/B/n;C  (*)";
        let attach = ["--attach", "44040199"];
        assert!(words(&open, Wanted::File).eq(attach.into_iter().chain([
            "--title=-Open Project",
            "--icon=io.github.felixdad.bae",
            "--getopenfilename",
            "--",
            "/home/me/My Films/",
            kinds,
        ])));
        assert!(words(&open, Wanted::Files).eq(attach.into_iter().chain([
            "--title=-Open Project",
            "--icon=io.github.felixdad.bae",
            "--multiple",
            "--separate-output",
            "--getopenfilename",
            "--",
            "/home/me/My Films/",
            kinds,
        ])));
        let save = a_dialog().set_file_name("A/B 50%.bae");
        let save = save.with_a_title(Wanted::NewFile);
        assert!(words(&save, Wanted::NewFile).eq(attach.into_iter().chain([
            "--title=Save As",
            "--icon=io.github.felixdad.bae",
            "--getsavefilename",
            "--",
            "/home/me/My Films/A-B 50%.bae",
        ])));
        assert!(words(&open, Wanted::Folder).eq(attach.into_iter().chain([
            "--title=-Open Project",
            "--icon=io.github.felixdad.bae",
            "--getexistingdirectory",
            "--",
            "/home/me/My Films/",
        ])));
    }

    #[test]
    fn the_answer_is_what_was_chosen_or_nothing_or_no_dialog() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let films = ["Über uns.bae", "two\nlines.bae", "b.bae"].map(|name| folder.join(name));
        for film in &films {
            std::fs::write(film, "").unwrap();
        }
        let says = |text: &str| stand_in(folder, &format!("printf '%s' '{text}'"));
        let here = folder.display();

        let all = says(&format!(
            "{here}/Über uns.bae\n{here}/two\nlines.bae\n{here}/b.bae\n"
        ));
        assert_eq!(shown(&all, Wanted::Files, folder), Some(films.to_vec()));
        // A new file has a folder, a chosen one is there.
        let new = says(&format!("{here}/new.bae\n"));
        assert_eq!(
            shown(&new, Wanted::NewFile, folder),
            Some(vec![folder.join("new.bae")])
        );
        assert_eq!(shown(&new, Wanted::File, folder), None);
        let chosen = shown(&says(&format!("{here}/\n")), Wanted::Folder, folder).unwrap();
        assert_eq!(chosen[0].as_os_str(), folder.as_os_str());
        // (One that never gives anything else is none.)
        let nowhere = says("smb://server/films\n");
        assert_eq!(shown(&nowhere, Wanted::Folder, folder), None);

        // Closed, or its program ended by somebody: nothing chosen, and no second dialog.
        for script in ["exit 1", "kill -TERM $$", "kill -KILL $$"] {
            let closed = stand_in(folder, script);
            let nothing = Some(Vec::new());
            assert_eq!(shown(&closed, Wanted::File, folder), nothing, "{script}");
        }
        // It could not show one, or is not there.
        for script in ["exit 0", "exit 127", "kill -ABRT $$"] {
            let failed = stand_in(folder, script);
            assert_eq!(shown(&failed, Wanted::File, folder), None, "{script}");
        }
        assert_eq!(shown(&folder.join("none"), Wanted::File, folder), None);
    }

    /// KDE's dialog for folders lists "Network", "Trash" and "Recent", too, which are none for BAE.
    /// It took the portal's then, and that fell behind BAE.
    #[test]
    fn what_is_no_folder_here_is_said_and_the_dialog_comes_again() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let notes = folder.join("notes");
        let here = folder.display();
        let kdialog = |the_box: &str| {
            let script = format!(
                "for last; do :; done\n\
                 case \"$*\" in\n\
                 *--sorry*) echo \"$last\" >> '{here}/notes'; {the_box};;\n\
                 *) echo dialog >> '{here}/notes'\n\
                 case $(grep -c dialog '{here}/notes') in\n\
                 1) echo remote:/;; 2) echo trash:/;; *) echo '{here}/';; esac;;\n\
                 esac"
            );
            stand_in(folder, &script)
        };
        // Closed with "OK", and with Escape or its X.
        for closed in ["exit 0", "exit 2"] {
            let chosen = shown(&kdialog(closed), Wanted::Folder, folder);
            assert_eq!(chosen, Some(vec![folder.to_owned()]), "{closed}");
            let said = std::fs::read_to_string(&notes).unwrap();
            assert_eq!(said.matches("dialog").count(), 3, "{said}");
            assert_eq!(said.matches("not on this computer").count(), 2, "{said}");
            std::fs::remove_file(&notes).unwrap();
        }
        // Ended with the desktop, while the box was open: nothing chosen, and nothing comes after.
        let ended = kdialog("kill -TERM $$");
        assert_eq!(shown(&ended, Wanted::Folder, folder), Some(Vec::new()));
        let said = std::fs::read_to_string(&notes).unwrap();
        assert_eq!(said.matches("dialog").count(), 1, "{said}");
    }

    /// A line in a menu of a panel's, or in one that opens beside that: one more picture is enough
    /// to have neither in it.
    #[test]
    fn the_picture_after_a_choice_has_no_menu() {
        use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
        let ctx = bae_ui::testing::ctx_with_fonts();
        let mut time = 0.0;
        // Where everything is that the window shows, and whether "File" was chosen.
        let mut draw = |events: Vec<Event>| {
            time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let (mut shown, mut chosen) = (BTreeMap::new(), false);
            let mut picture = ctx.run_ui(input, |ui| {
                let _menus = Menus::before(ui.ctx());
                let project = ui.menu_button("Project", |ui| {
                    let import = ui.menu_button("Import", |ui| {
                        let file = ui.button("File");
                        shown.insert("File", file.rect.center());
                        chosen = file.clicked();
                    });
                    shown.insert("Import", import.response.rect.center());
                });
                shown.insert("Project", project.response.rect.center());
            });
            picture.textures_delta.clear();
            (shown, chosen)
        };
        let mut click = |name: &str| {
            let pos = draw(Vec::new()).0[name];
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            draw(vec![Event::PointerMoved(pos), button(true)]);
            draw(vec![button(false)])
        };
        click("Project");
        click("Import");
        assert!(!a_closed_menu_is_shown());
        let (shown, chosen) = click("File");
        assert!(chosen && shown.len() == 3, "{shown:?}");
        assert!(a_closed_menu_is_shown());
        let (shown, _) = draw(Vec::new());
        assert!(shown.keys().eq(&["Project"]), "{shown:?}");
        assert!(!a_closed_menu_is_shown());
    }

    /// Nothing keeps BAE from coming back: not a dialog that never comes, nor a program that the
    /// dialog leaves behind.
    #[test]
    fn a_dialog_that_hangs_does_not_hold_bae() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let began = Instant::now();
        let hangs = stand_in(folder, "exec sleep 60");
        let soon = Duration::from_millis(300);
        let dialog = a_dialog();
        let chosen = dialog.shown_by(hangs.as_os_str(), Wanted::File, folder, soon, |_| false);
        assert_eq!(chosen, None);

        let here = folder.display();
        let leaves = stand_in(folder, &format!("sleep 60 &\necho '{here}/'"));
        let chosen = shown(&leaves, Wanted::Folder, folder);
        assert_eq!(chosen, Some(vec![folder.to_owned()]));
        assert!(began.elapsed() < Duration::from_secs(20));
    }

    /// It is looked after until its program has ended, which has its window go before it says what
    /// was chosen: that is no dialog that does not come.
    #[test]
    fn a_dialog_that_was_there_may_take_its_time() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let slow = format!("sleep 0.5; echo '{}/'", folder.display());
        let program = stand_in(folder, &slow);
        let looks = Cell::new(0);
        let is_there = |_| {
            looks.set(looks.get() + 1);
            looks.get() < 3
        };
        let soon = Duration::from_millis(100);
        let dialog = a_dialog();
        let chosen = dialog.shown_by(program.as_os_str(), Wanted::Folder, folder, soon, is_there);
        assert_eq!(chosen, Some(vec![folder.to_owned()]));
        assert!(looks.get() > 3);
    }

    /// What BAE's thread holds back (for its own end) or has for its own libraries is not the
    /// dialog's.
    #[test]
    fn the_dialogs_program_starts_afresh() {
        let folder = tempfile::tempdir().unwrap();
        let script = "grep SigBlk /proc/self/status; echo \"$QT_QPA_PLATFORM\"";
        let program = stand_in(folder.path(), script);
        // SAFETY: a set of this thread's own.
        unsafe {
            let mut all = std::mem::zeroed();
            libc::sigfillset(&mut all);
            libc::pthread_sigmask(libc::SIG_BLOCK, &all, std::ptr::null_mut());
        }
        let says = |dialog: FileDialog| {
            let asks = dialog.arguments(Wanted::File, folder.path());
            let command = dialog.command(program.as_os_str(), asks);
            let (_, said, _) = run(command, COMES_WITHIN, |_| true).unwrap();
            String::from_utf8(said).unwrap()
        };
        assert_eq!(says(a_dialog()), "SigBlk:\t0000000000000000\nxcb\n");
        // One that belongs to no window of X11's goes the way of the desktop.
        let desktops = std::env::var("QT_QPA_PLATFORM").unwrap_or_default();
        let said = format!("SigBlk:\t0000000000000000\n{desktops}\n");
        assert_eq!(says(FileDialog::new()), said);
    }

    /// A command after which nothing happened looked like a fault of BAE's.
    #[test]
    fn if_no_dialog_comes_the_other_is_tried_and_then_bae_says_it() {
        let chosen = vec![PathBuf::from("/home/me/a.mov")];
        let asked = Cell::new(0);
        let ask = |answer: &Option<Vec<PathBuf>>| {
            asked.set(asked.get() + 1);
            answer.clone()
        };
        let first = |answers: [Option<Vec<PathBuf>>; 2]| {
            asked.set(0);
            let [one, other] = &answers;
            let chosen = first_to_come([&|| ask(one), &|| ask(other)]);
            (chosen, asked.get(), none_came().is_some())
        };
        let file = || Some(chosen.clone());
        assert_eq!(first([file(), None]), (chosen.clone(), 1, false));
        assert_eq!(first([None, file()]), (chosen.clone(), 2, false));
        // Closed by the user: no other one.
        assert_eq!(first([Some(Vec::new()), file()]), (Vec::new(), 1, false));
        assert_eq!(first([None, None]), (Vec::new(), 2, true));
        assert_eq!(none_came(), None, "said once");
    }

    /// rfd says the same of a dialog that was closed and of one that the desktop could not show.
    #[test]
    fn a_dialog_of_the_desktops_that_never_had_the_keyboard_did_not_come() {
        let [soon, late] = [100, 25_000].map(Duration::from_millis);
        assert!(!came(Some(false), late, || true));
        assert!(came(Some(true), soon, || false), "closed quickly");
        // Where nobody sees the keyboard go it is as it was.
        assert!(came(None, late, || true));
        assert!(!came(None, soon, || true) && !came(None, late, || false));
    }

    #[test]
    fn a_program_is_looked_for_where_programs_are() {
        assert!(is_installed("sh") && !is_installed("no such program"));
        assert!(!is_installed(""), "a folder is none");
    }

    #[test]
    fn a_dialog_starts_where_the_last_one_for_such_files_was() {
        let folder = tempfile::tempdir().unwrap();
        let [films, music, given] = ["films", "music", "given"].map(|n| folder.path().join(n));
        for folder in [&films, &music, &given] {
            std::fs::create_dir(folder).unwrap();
        }
        let places = Places(Some(folder.path().join("state/dialog-folders.json")));
        let movies = a_dialog().add_filter("Movies", &["mov", "mp4"]);
        let sounds = a_dialog().add_filter("Sounds", &["wav"]);
        let start = |dialog: &FileDialog, wanted| dialog.start(wanted, &places);
        let home = bae_platform::dirs::home_dir().unwrap();
        assert_eq!(start(&movies, Wanted::File), home);

        places.note(&movies.kind(Wanted::Files), &films);
        assert_eq!(start(&movies, Wanted::File), films);
        // Others begin with the last one of all.
        assert_eq!(start(&sounds, Wanted::File), films);
        places.note(&sounds.kind(Wanted::File), &music);
        assert_eq!(start(&movies, Wanted::File), films);
        assert_eq!(start(&sounds, Wanted::File), music);
        assert_eq!(start(&movies, Wanted::Folder), music);
        // The folder asked for goes before it, or what is left of it.
        let asked = movies.clone().set_directory(given.join("gone"));
        assert_eq!(start(&asked, Wanted::NewFile), given);
        // One that is gone with all around it is none.
        let gone = Path::new("/no/such/disk/films");
        places.note(&movies.kind(Wanted::File), gone);
        assert_eq!(start(&movies, Wanted::File), home);

        // So it is with the portal's, which finds its last folder itself.
        let portals = |asked: &Path| {
            let dialog = a_dialog().set_directory(asked).for_the_portal();
            format!("{dialog:?}")
        };
        let what_is_left = format!("starting_directory: Some({given:?})");
        assert!(portals(&given.join("gone")).contains(&what_is_left));
        assert!(portals(gone).contains("starting_directory: None"));
    }

    /// A name that is a folder already (a project of an older BAE, collected files): `kdialog` went
    /// into it, and what was typed there was saved in it, or over it.
    #[test]
    fn a_new_file_is_offered_beside_a_folder_of_its_name() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        for there in ["Old.bae", "Film folder", "Film folder 2", "Shot_v09.bae"] {
            std::fs::create_dir(folder.join(there)).unwrap();
        }
        std::fs::write(folder.join("One.bae"), "").unwrap();
        for (name, offered) in [
            ("Old.bae", "Old 2.bae"),
            ("Film folder", "Film folder 3"),
            ("Shot_v09.bae", "Shot_v10.bae"),
            // KDE's dialog asks whether a file is to be replaced.
            ("One.bae", "One.bae"),
            ("New.bae", "New.bae"),
            // The folder itself, to begin in.
            ("", ""),
        ] {
            let dialog = a_dialog().set_file_name(name).set_directory(folder);
            let place = dialog.arguments(Wanted::NewFile, folder).pop().unwrap();
            assert_eq!(place, folder.join(offered).into_os_string(), "{name}");
            let portals = format!("{:?}", dialog.for_the_portal());
            let offered = format!("file_name: Some({offered:?})");
            assert!(portals.contains(&offered), "{name}: {portals}");
        }
        let open = a_dialog().set_file_name("Old.bae");
        let place = open.arguments(Wanted::File, folder).pop().unwrap();
        assert_eq!(place, folder.join("").into_os_string());
    }

    /// The next dialog did start in the project then, where nobody wants to save another.
    #[test]
    fn the_inside_of_a_project_is_no_folder_to_come_back_to() {
        let folder = tempfile::tempdir().unwrap();
        let films = folder.path();
        let old = films.join("Old.bae");
        bae_model::Project::new().save_as_folder(&old).unwrap();
        std::fs::create_dir(films.join("Footage")).unwrap();
        for (chosen, wanted, next) in [
            ("Old.bae/project.json", Wanted::File, films.to_owned()),
            ("Old.bae/New.bae", Wanted::NewFile, films.to_owned()),
            (
                "Old.bae/sublayers/New.bae",
                Wanted::NewFile,
                films.to_owned(),
            ),
            ("Old.bae", Wanted::Folder, films.to_owned()),
            ("New.bae", Wanted::NewFile, films.to_owned()),
            ("Footage/a.mov", Wanted::File, films.join("Footage")),
            ("Footage", Wanted::Folder, films.join("Footage")),
        ] {
            assert_eq!(folder_of(&films.join(chosen), wanted), next, "{chosen}");
        }
    }

    /// A window of BAE's is made larger while a dialog is open: what the server puts there is
    /// BAE's last picture once, not side by side.
    #[test]
    fn the_picture_that_is_kept_is_as_large_as_a_window_can_get() {
        let screens = [area((0, 0), (1600, 1000)), area((1600, 100), (1080, 1920))];
        assert_eq!(largest([1200, 700], &screens), [1600, 1920]);
        // One that is larger than the screens, or whose screens nobody knows, has its own size.
        assert_eq!(largest([3000, 700], &screens), [3000, 1920]);
        assert_eq!(largest([1200, 700], &[]), [1200, 700]);
    }

    /// Whose window it is counts first, and then only a new one: a plug-in's may be there already
    /// and belong to BAE's as well.
    #[test]
    fn a_window_that_was_there_before_is_not_the_dialog() {
        let (plug_ins, dialogs, wrapped) = (7, 8, 9);
        let find = |now: &[u32], of_its_process: &[u32]| {
            let is_baes_own = |window| [plug_ins, dialogs, wrapped].contains(&window);
            let of_its_process = |window| of_its_process.contains(&window);
            the_dialog(now, &[1, plug_ins], of_its_process, is_baes_own)
        };
        assert_eq!(find(&[1, plug_ins], &[]), None);
        assert_eq!(find(&[1, plug_ins, 3], &[]), None);
        assert_eq!(find(&[1, plug_ins, 3, dialogs], &[dialogs]), Some(dialogs));
        // One that `kdialog` leaves to another process.
        assert_eq!(find(&[1, plug_ins, wrapped], &[]), Some(wrapped));
        assert_eq!(find(&[1, wrapped, dialogs], &[dialogs]), Some(dialogs));
    }

    /// A disk that does not answer takes the time of no other: the folder of the last dialog is
    /// there when the one asked for is on a computer that is away.
    #[test]
    fn all_folders_are_looked_for_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let films = folder.path().to_owned();
        let deep = films.join("a/b/c/d/e/f");
        assert_eq!(one_there(vec![deep.clone()]), Some(films.clone()));
        let (_silent, never) = std::sync::mpsc::channel();
        let began = Instant::now();
        let looks = vec![never, answer_of(move || Some(films))];
        assert_eq!(first_told(looks).as_deref(), Some(folder.path()));
        assert!(began.elapsed() < LOOKS_WITHIN * 3);
        assert_eq!(first_told(Vec::new()), None);
    }

    #[test]
    fn of_a_folder_that_is_gone_the_one_above_is_left_but_not_that_of_its_disk() {
        let there = |folder: &str, left: &str| {
            let near = there(Path::new(folder), |one| one == Path::new(left));
            near.map(|near| near.display().to_string())
        };
        let films = "/home/me/Films/2026/One/Two";
        for left in [
            films,
            "/home/me/Films/2026/One",
            "/home/me/Films/2026",
            "/home/me/Films",
            "/home/me",
        ] {
            assert_eq!(there(films, left).as_deref(), Some(left));
        }
        let films = "/run/media/me/Disk/Films/One";
        assert!(there(films, "/run/media/me/Disk").is_some());
        for (gone, left) in [
            ("/run/media/me/Disk/Films", "/run/media/me"),
            ("/run/media/me/Disk/Films/One", "/run/media/me"),
            ("/run/media/me/Disk", "/run/media"),
            ("/run/media/me/Disk", "/run"),
            ("/run/user/1000/gvfs/films", "/run/user/1000"),
            ("/media/me/Disk", "/media/me"),
            ("/mnt/disk/Films", "/mnt"),
            ("/home/you/Films", "/home"),
            ("/disk/Films/One/Two", "/"),
        ] {
            assert_eq!(there(gone, left), None, "{gone}");
            // Who was in that one itself comes back to it.
            assert_eq!(there(left, left).as_deref(), Some(left));
        }
    }

    /// Not on two screens, nor with its buttons beyond the edge, also over a floating panel in
    /// a corner.
    #[test]
    fn a_dialog_is_in_the_middle_of_its_window_but_on_one_screen() {
        let screens = [area((0, 0), (1600, 1000)), area((1600, 100), (1920, 1080))];
        for (corner, size, left_top) in [
            ((1600, 130), (1920, 1050), [2160, 355]),
            ((1650, 200), (300, 400), [1600, 100]),
            ((3300, 800), (300, 400), [2720, 580]),
            ((1250, 700), (300, 400), [800, 400]),
            // Of a window whose middle is on none it is that.
            ((1500, 1100), (100, 200), [1150, 900]),
        ] {
            let window = area(corner, size);
            assert_eq!(in_the_middle((800, 600), &window, &screens), left_top);
        }
        // One that is too big has its left side and its title there.
        let window = &screens[0];
        assert_eq!(in_the_middle((1700, 1100), window, &screens), [0, 0]);
    }

    /// Clicks and keys that BAE's windows got while a dialog was open do nothing after it.
    #[test]
    fn what_was_clicked_beside_a_dialog_is_not_done_after_it() {
        let click = |state| WindowEvent::MouseInput {
            device_id: winit::event::DeviceId::dummy(),
            state,
            button: winit::event::MouseButton::Left,
        };
        let press = click(ElementState::Pressed);
        events_come(None);
        assert!(!is_of_meanwhile(&press));

        drop(Open::over(None));
        // (An event of this round may have opened the dialog: more of them may follow.)
        assert!(is_of_meanwhile(&press));
        events_come(None);
        assert!(is_of_meanwhile(&press));
        // The X of a window too: whoever has saved the project goes on with it.
        assert!(is_of_meanwhile(&WindowEvent::CloseRequested));
        // What was let go, and what is of the window itself, it hears of.
        assert!(!is_of_meanwhile(&click(ElementState::Released)));
        assert!(!is_of_meanwhile(&WindowEvent::Focused(true)));
        events_come(None);
        assert!(!is_of_meanwhile(&press));
        assert!(!is_of_meanwhile(&WindowEvent::CloseRequested));
    }
}
