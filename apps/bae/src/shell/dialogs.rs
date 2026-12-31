//! Native file dialogs for the file commands (rfd): NSOpenPanel / NSSavePanel
//! sheets on macOS, IFileOpenDialog / IFileSaveDialog on Windows, owned by the
//! main window; on Linux the desktop's ([`super::file_dialog`]). Other
//! platforms fall back to [`NoDialogs`]. Save As on Windows
//! is our own IFileSaveDialog ([`super::win_save`]), which treats a `.bae`
//! folder as the project it is instead of walking into it. Questions and errors
//! are AE-style alerts, not native message boxes ([`crate::files::Asking`]).
//!
//! A project is one file; an earlier version saved a `.bae` as a folder. macOS
//! panels can pick a file or a folder, so the open panel accepts both; Windows
//! dialogs pick one or the other, so there the user picks the `project.json`
//! inside such a folder (`document::project_path` maps it back).

use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(target_os = "linux")]
use std::sync::{Mutex, Weak};

#[cfg(any(target_os = "macos", windows))]
use rfd::FileDialog;
use winit::window::Window;

#[cfg(target_os = "linux")]
use super::file_dialog::FileDialog;

use crate::files::{FileDialogs, NoDialogs, UnsavedChoice};
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
use crate::i18n::tr;

/// The native dialogs, as sheets / owned windows of `parent`.
pub struct Native {
    #[cfg_attr(
        not(any(target_os = "macos", windows, target_os = "linux")),
        allow(dead_code)
    )]
    parent: Option<Arc<Window>>,
}

impl Native {
    pub fn new(parent: Option<Arc<Window>>) -> Self {
        Native { parent }
    }
}

/// To be kept for as long as a window or a menu of the system's is open that BAE waits for: plug-ins that
/// stay rest meanwhile, and wait for nothing of BAE's.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
pub(crate) fn in_a_window() -> bae_aex::effect::scripts::Away {
    bae_aex::effect::scripts::away()
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
impl Native {
    #[cfg(windows)]
    fn save_windows(
        &self,
        name: &str,
        dir: Option<&Path>,
        offer_25: bool,
    ) -> Option<(PathBuf, bool)> {
        let types = [
            (tr("BAE Project"), "bae"),
            (tr("BAE Package"), "baez"),
            (tr("After Effects Project (.aep)"), "aep"),
            (tr("After Effects 25.x Project (.aep)"), "aep"),
        ];
        let (path, selected) = super::win_save::pick(&super::win_save::SaveRequest {
            title: tr("Save As"),
            name,
            dir,
            types: if offer_25 { &types } else { &types[..3] },
            parent: self.parent.as_deref().and_then(hwnd),
        })?;
        Some((path, selected == 4))
    }

    fn files(&self) -> FileDialog {
        files(self.parent.as_ref())
    }
}

/// A dialog that belongs to `parent`, BAE's main window.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
pub(super) fn files(parent: Option<&Arc<Window>>) -> FileDialog {
    #[cfg(target_os = "linux")]
    let floating = FLOATING.lock().ok().and_then(|window| window.upgrade());
    // (Among Wayland's windows the keyboard is not handed on to the dialog: there it is to stay
    // in front of the large one.)
    #[cfg(target_os = "linux")]
    let floating = floating.filter(|window| super::file_dialog::is_of_x11(window));
    #[cfg(target_os = "linux")]
    let parent = floating.as_ref().or(parent);
    let dialog = FileDialog::new();
    match parent.map(Arc::as_ref) {
        Some(window) => dialog.set_parent(window),
        None => dialog,
    }
}

/// The floating window with the keyboard. A dialog that belonged to the main window would be
/// behind it after a click into it.
#[cfg(target_os = "linux")]
static FLOATING: Mutex<Weak<Window>> = Mutex::new(Weak::new());

/// The keyboard went to `floating`, or to the main window (`None`).
#[cfg(target_os = "linux")]
pub(super) fn keyboard_in(floating: Option<&Arc<Window>>) {
    if let Ok(mut window) = FLOATING.lock() {
        *window = floating.map(Arc::downgrade).unwrap_or_default();
    }
}

#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
impl FileDialogs for Native {
    fn pick_project(&mut self) -> Option<PathBuf> {
        let _away = in_a_window();
        // After Effects projects open too (#866).
        let dialog = self.files().set_title(tr("Open Project"));
        #[cfg(target_os = "macos")]
        return dialog
            .add_filter(
                tr("All Acceptable Files"),
                &["bae", "baez", "aep", "aepx", "aet", "mogrt"],
            )
            .pick_file_or_folder();
        #[cfg(any(windows, target_os = "linux"))]
        return dialog
            .add_filter(
                tr("All Acceptable Files"),
                &["bae", "baez", "json", "aep", "aepx", "aet", "mogrt"],
            )
            .add_filter(
                tr("BAE Project (.bae, .baez, project.json)"),
                &["bae", "baez", "json"],
            )
            .add_filter(
                tr("After Effects Project (.aep, .aepx, .aet)"),
                &bae_interop_ae::AE_EXTENSIONS,
            )
            .add_filter(tr("Motion Graphics Template (.mogrt)"), &["mogrt"])
            .pick_file();
    }

    fn pick_save_path(&mut self, name: &str, dir: Option<&Path>) -> Option<PathBuf> {
        let _away = in_a_window();
        #[cfg(target_os = "macos")]
        {
            let mut dialog = self
                .files()
                .set_title(tr("Save As"))
                .set_file_name(name)
                .set_format_label(tr("Format:"))
                .add_filter(tr("BAE Project"), &["bae"])
                .add_filter(tr("BAE Package"), &["baez"])
                .add_filter(tr("After Effects Project (.aep)"), &["aep"])
                .add_filter(tr("After Effects XML Project (.aepx)"), &["aepx"]);
            if let Some(dir) = dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.save_file()
        }
        // Our own IFileSaveDialog: rfd's walks into `.bae` folders (issue #126).
        #[cfg(windows)]
        {
            self.save_windows(name, dir, false).map(|(path, _)| path)
        }
        #[cfg(target_os = "linux")]
        {
            let mut kinds = [
                (tr("BAE Project"), "bae"),
                (tr("BAE Package"), "baez"),
                (tr("After Effects Project (.aep)"), "aep"),
                (tr("After Effects XML Project (.aepx)"), "aepx"),
            ];
            // The dialog starts with the first, and KDE's gives the name its extension.
            kinds.sort_by_key(|(_, ext)| !bae_interop_ae::has_extension(Path::new(name), ext));
            let mut dialog = self.files().set_title(tr("Save As")).set_file_name(name);
            for (title, ext) in kinds {
                dialog = dialog.add_filter(title, &[ext]);
            }
            if let Some(dir) = dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.save_file()
        }
    }

    #[cfg(windows)]
    fn pick_save_as(&mut self, name: &str, dir: Option<&Path>) -> Option<(PathBuf, bool)> {
        self.save_windows(name, dir, true)
    }

    fn save_dialog_confirms_replace(&self) -> bool {
        // In BAE.app, a `.bae` folder is a package (Info.plist), so the save
        // panel treats it as a file and asks before replacing; a bare binary
        // does not. (It always asks about files.) Every Linux desktop's asks
        // about files.
        cfg!(target_os = "linux")
            || cfg!(target_os = "macos")
                && std::env::current_exe()
                    .is_ok_and(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"))
    }

    // The questions and errors are alerts ([`crate::files::Asking`]); a run
    // without them asks nothing.
    fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice {
        NoDialogs.ask_unsaved(name)
    }

    fn confirm_replace(&mut self, name: &str) -> bool {
        NoDialogs.confirm_replace(name)
    }

    fn error(&mut self, message: &str) {
        NoDialogs.error(message);
    }
}

/// The window's Win32 handle, to own the save dialog.
#[cfg(windows)]
pub(super) fn hwnd(window: &Window) -> Option<windows::Win32::Foundation::HWND> {
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(windows::Win32::Foundation::HWND(
            handle.hwnd.get() as *mut std::ffi::c_void
        )),
        _ => None,
    }
}

/// Has BAE's window take the pointer and the keys again. A plug-in's window that waits for an
/// answer stops that ("modal"), and only the plug-in undoes it: not one that crashed or was
/// ended meanwhile, after which nothing in BAE could be clicked any more, nor saved.
#[cfg(windows)]
pub(super) fn take_input_again(window: &Window) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GW_OWNER, GetWindow, GetWindowThreadProcessId, IsWindowVisible,
    };
    let Some(ours) = hwnd(window) else {
        return;
    };
    // SAFETY: the window is alive and of this thread; the others are only asked about.
    unsafe {
        if IsWindowEnabled(ours).as_bool() {
            return;
        }
        // (BAE's own system dialogs do the same, for as long as they are open.)
        let mut last = None;
        while let Ok(dialog) = FindWindowExW(
            None,
            last,
            windows::core::w!("#32770"),
            windows::core::PCWSTR::null(),
        ) {
            let mut process = 0;
            GetWindowThreadProcessId(dialog, Some(&mut process));
            let owned = GetWindow(dialog, GW_OWNER).is_ok_and(|owner| owner == ours);
            if process == std::process::id() && owned && IsWindowVisible(dialog).as_bool() {
                return;
            }
            last = Some(dialog);
        }
        tracing::warn!("a plug-in ended and left BAE's window without input: given back");
        let _ = EnableWindow(ours, true);
    }
}

/// Brings BAE's window in front of other programs' and gives it the keyboard: after a plug-in's
/// window, or when a file is opened from elsewhere.
///
/// Windows lets a program do that while Alt is down, so winit presses it, and lets it go when the
/// window has the keyboard already or not yet: then that Alt opened the menu bar, and the next
/// key was the menu's (Ctrl+Z did nothing). Another key in between, one nobody has, and it does
/// not.
pub(super) fn to_front(window: &Window) {
    #[cfg(not(windows))]
    window.focus_window();
    #[cfg(windows)]
    if let Some(ours) = hwnd(window) {
        handle_to_front(ours);
    }
}

/// [`to_front`], also from the task bar, when the user wants something of BAE from outside its
/// window: they opened a file, or end their session.
pub(super) fn to_front_for_the_user(window: &Window) {
    #[cfg(target_os = "linux")]
    {
        if super::x11::chosen_by_the_user(window) {
            return;
        }
        // (Wayland lets no program bring itself to the front. The desktop marks it in the task bar.)
        if super::window_system::is_wayland() {
            let mark = winit::window::UserAttentionType::Critical;
            return window.request_user_attention(Some(mark));
        }
    }
    window.set_minimized(false);
    to_front(window);
}

/// [`to_front`] where nobody is: a plug-in's window went with its process, and Windows put its
/// desktop there, as BAE's own could not be used yet.
#[cfg(windows)]
pub(super) fn to_front_of_nobody(window: &Window) {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetShellWindow};
    // SAFETY: gives windows or none.
    let (front, desktop) = unsafe { (GetForegroundWindow(), GetShellWindow()) };
    if front.is_invalid() || front == desktop {
        to_front(window);
    }
}

/// [`to_front`], from any thread.
#[cfg(windows)]
pub(super) fn handle_to_front(ours: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        VIRTUAL_KEY, VK_MENU,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsIconic, IsWindowVisible, SetForegroundWindow,
    };
    /// Not the number of any key.
    const NOBODYS: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);
    let key = |key, up| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: match up {
                    true => KEYEVENTF_KEYUP,
                    false => KEYBD_EVENT_FLAGS(0),
                },
                ..Default::default()
            },
        },
    };
    let keys = [
        key(VK_MENU, false),
        key(NOBODYS, false),
        key(NOBODYS, true),
        key(VK_MENU, true),
    ];
    // SAFETY: BAE's window, which may be gone; four keys as the system has them.
    unsafe {
        if GetForegroundWindow() == ours
            || !IsWindowVisible(ours).as_bool()
            || IsIconic(ours).as_bool()
        {
            return;
        }
        SendInput(&keys, size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(ours);
    }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
impl FileDialogs for Native {
    fn pick_project(&mut self) -> Option<PathBuf> {
        NoDialogs.pick_project()
    }

    fn pick_save_path(&mut self, name: &str, dir: Option<&Path>) -> Option<PathBuf> {
        NoDialogs.pick_save_path(name, dir)
    }

    fn ask_unsaved(&mut self, name: &str) -> UnsavedChoice {
        NoDialogs.ask_unsaved(name)
    }

    fn confirm_replace(&mut self, name: &str) -> bool {
        NoDialogs.confirm_replace(name)
    }

    fn error(&mut self, message: &str) {
        NoDialogs.error(message);
    }
}

/// The native open panel for modules ([`bae_ui::files::FilePicker`]): File >
/// Import and other choosers, owned by the main window.
pub struct NativePicker {
    #[cfg_attr(
        not(any(target_os = "macos", windows, target_os = "linux")),
        allow(dead_code)
    )]
    parent: Option<Arc<Window>>,
}

impl NativePicker {
    pub fn new(parent: Option<Arc<Window>>) -> Self {
        NativePicker { parent }
    }
}

impl bae_ui::files::FilePicker for NativePicker {
    #[cfg(target_os = "macos")]
    fn import(&self, request: &bae_ui::files::OpenRequest) -> bae_ui::files::ImportSelection {
        let _away = in_a_window();
        super::mac_panels::import(self.parent.as_deref(), request)
    }

    #[cfg(windows)]
    fn import(&self, request: &bae_ui::files::OpenRequest) -> bae_ui::files::ImportSelection {
        let _away = in_a_window();
        super::win_import::pick(request, self.parent.as_deref().and_then(hwnd))
    }

    #[cfg(target_os = "linux")]
    fn import(&self, request: &bae_ui::files::OpenRequest) -> bae_ui::files::ImportSelection {
        super::import_options::selection(self.open(&super::import_options::with_filters(request)))
    }

    #[cfg(target_os = "linux")]
    fn asks_how(&self) -> bool {
        false
    }

    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    fn pick_folder(&self, title: &str) -> Option<PathBuf> {
        let _away = in_a_window();
        Native::new(self.parent.clone())
            .files()
            .set_title(title)
            .pick_folder()
    }
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    fn open(&self, request: &bae_ui::files::OpenRequest) -> Vec<PathBuf> {
        let _away = in_a_window();
        let mut dialog = Native::new(self.parent.clone())
            .files()
            .set_title(&request.title);
        for (label, extensions) in &request.filters {
            dialog = dialog.add_filter(label, extensions);
        }
        #[cfg(target_os = "macos")]
        if request.folders {
            return if request.multiple {
                dialog.pick_files_or_folders().unwrap_or_default()
            } else {
                dialog.pick_file_or_folder().into_iter().collect()
            };
        }
        if request.multiple {
            dialog.pick_files().unwrap_or_default()
        } else {
            dialog.pick_file().into_iter().collect()
        }
    }

    #[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
    fn open(&self, _request: &bae_ui::files::OpenRequest) -> Vec<PathBuf> {
        Vec::new()
    }

    #[cfg(any(target_os = "macos", windows, target_os = "linux"))]
    fn save(&self, request: &bae_ui::files::SaveRequest) -> Option<PathBuf> {
        let _away = in_a_window();
        let ask = |request: &bae_ui::files::SaveRequest| {
            let mut dialog = files(self.parent.as_ref())
                .set_title(&request.title)
                .set_file_name(&request.file_name);
            if let Some(dir) = &request.directory {
                dialog = dialog.set_directory(dir);
            }
            for (label, extensions) in &request.filters {
                dialog = dialog.add_filter(label, extensions);
            }
            dialog.save_file()
        };
        #[cfg(target_os = "linux")]
        return with_its_extension(request, ask);
        #[cfg(not(target_os = "linux"))]
        ask(request)
    }
}

/// What the save dialog `ask` gives, with the extension that one of a Linux desktop may leave out,
/// or add to one that was typed. It asked about the name without it then, or with both: if there is
/// a file of the whole name, the dialog comes again with that one, and asks.
#[cfg(target_os = "linux")]
fn with_its_extension(
    request: &bae_ui::files::SaveRequest,
    mut ask: impl FnMut(&bae_ui::files::SaveRequest) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let mut request = request.clone();
    // (More often than anybody leaves it out: BAE does not hang on a dialog that always does.)
    for _ in 0..20 {
        let given = ask(&request)?;
        let kinds = request.filters.iter().flat_map(|(_, kinds)| kinds);
        let kinds: Vec<_> = kinds.map(String::as_str).collect();
        let typed = crate::files::as_typed(&request.file_name, given.clone(), &kinds);
        let whole = request.with_extension(typed);
        if whole == given || !whole.exists() {
            return Some(whole);
        }
        request.directory = whole.parent().map(Path::to_owned);
        request.file_name = whole.file_name()?.to_string_lossy().into_owned();
    }
    None
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use bae_ui::files::SaveRequest;

    use super::*;

    /// A picture `still` is kept as `still.png`. If there is one, the desktop asks before it is
    /// replaced, which it can only do about the whole name.
    #[test]
    fn a_file_is_not_replaced_under_a_name_without_its_extension() {
        let folder = tempfile::tempdir().unwrap();
        let there = folder.path().join("still.png");
        std::fs::write(&there, "theirs").unwrap();
        let request = SaveRequest {
            filters: vec![("PNG".to_owned(), vec!["png".to_owned()])],
            file_name: "frame.png".to_owned(),
            ..Default::default()
        };
        let save = |answers: &[Option<&str>]| {
            let mut answers = answers.iter();
            let mut asked = Vec::new();
            let chosen = with_its_extension(&request, |request| {
                asked.push((request.directory.clone(), request.file_name.clone()));
                let name = answers.next().expect("one dialog too many");
                name.map(|name| folder.path().join(name))
            });
            assert!(answers.next().is_none(), "one dialog too few");
            (chosen, asked)
        };
        let first = (None, "frame.png".to_owned());
        let again = (Some(folder.path().to_owned()), "still.png".to_owned());

        // It comes again with the whole name, and what it gives then it has asked about.
        let (chosen, asked) = save(&[Some("still"), Some("still.png")]);
        assert_eq!(chosen.as_ref(), Some(&there));
        assert_eq!(asked, [first.clone(), again.clone()]);
        // Closed then, nothing is written.
        assert_eq!(
            save(&[Some("still"), None]),
            (None, vec![first.clone(), again.clone()])
        );
        // The same with one too many.
        let (chosen, asked) = save(&[Some("still.png.png"), Some("still.png")]);
        assert_eq!(chosen.as_ref(), Some(&there));
        assert_eq!(asked, [first.clone(), again.clone()]);
        // No question is open: one dialog.
        for (given, kept) in [
            ("new", "new.png"),
            ("new.png.png", "new.png"),
            ("still.png", "still.png"),
        ] {
            let (chosen, asked) = save(&[Some(given)]);
            assert_eq!(chosen, Some(folder.path().join(kept)));
            assert_eq!(asked, std::slice::from_ref(&first));
        }
        // One that always leaves it out does not go on for ever.
        let stubborn = with_its_extension(&request, |_| Some(folder.path().join("still")));
        assert_eq!(stubborn, None);
    }
}
