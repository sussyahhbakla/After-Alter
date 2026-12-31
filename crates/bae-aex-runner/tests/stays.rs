//! General plug-ins that stay ([`bae_aex_host::stay`]), with one of BAE's own
//! (`examples/stays.rs`), started, called and ended as those of others.

mod install;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use bae_aex_host::ipc::{PluginScript, Runner, RunnerError, ScriptOutcome};
use bae_aex_host::stay::{Keys, MenuCommand, Now, Resident, Serves};
use install::{RUNNER, install};

/// BAE comes to run this script so much later.
const SLOW: &str = "'slow'";
const TAKES: Duration = Duration::from_secs(3);

/// BAE for the plug-in.
struct Bae {
    ended: Sender<String>,
    commands: Sender<Vec<MenuCommand>>,
}

impl Serves for Bae {
    fn script(&mut self, asked: &PluginScript) -> ScriptOutcome {
        if asked.source == SLOW {
            std::thread::sleep(TAKES);
        }
        (Ok(format!("ran {}", asked.source)), 7)
    }

    fn commands(&mut self, all: Vec<MenuCommand>) {
        let _ = self.commands.send(all);
    }

    fn in_front(&mut self, _process: u32, _window: usize) {
        #[cfg(windows)]
        // SAFETY: a process and a window of it.
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging as ui;
            ui::AllowSetForegroundWindow(_process);
            ui::SetForegroundWindow(_window as _);
        }
    }

    fn ended(self, why: RunnerError) {
        let _ = self.ended.send(why.to_string());
    }
}

/// The plug-in, started, and what it writes down.
struct Trial {
    resident: Resident,
    ended: Receiver<String>,
    commands: Receiver<Vec<MenuCommand>>,
    /// The one it has.
    command: MenuCommand,
    log: PathBuf,
    _folder: tempfile::TempDir,
}

impl Trial {
    fn start(owner: usize) -> Trial {
        // (The runner has the variable from here; one at a time.)
        let folder = tempfile::tempdir().unwrap();
        let plugin = install(folder.path(), "stays", true);
        let log = folder.path().join("log.txt");
        // SAFETY: the tests that read or write it wait for each other ([`alone`]).
        unsafe { std::env::set_var("BAE_TEST_STAYS", &log) };
        let mut runner = Runner::start(Path::new(RUNNER)).unwrap();
        let stays = runner.stay(&plugin, owner).unwrap();
        assert!(stays.idle);
        let [command] = &stays.commands[..] else {
            panic!("{stays:?}");
        };
        let (window, by_name) = (7, -2);
        assert_eq!((command.menu, command.after), (window, by_name));
        assert_eq!(command.name, "BAE Stays");
        let (tell, ended) = channel();
        let (tell_commands, commands) = channel();
        let bae = Bae {
            ended: tell,
            commands: tell_commands,
        };
        let resident = Resident::new(runner, bae).unwrap();
        Trial {
            resident,
            ended,
            commands,
            command: command.clone(),
            log,
            _folder: folder,
        }
    }

    fn front(&self, front: bool) {
        self.is(front, Vec::new(), false);
    }

    /// BAE keeps the combinations of keys `kept` for itself.
    #[cfg(windows)]
    fn front_with(&self, front: bool, kept: Vec<Keys>) {
        self.is(front, kept, false);
    }

    fn is(&self, front: bool, kept: Vec<Keys>, rests: bool) {
        self.resident.tell(Now {
            front,
            active_comp: None,
            stamp: 1,
            selected: 0,
            chinese: false,
            kept,
            rests,
        });
    }

    fn lines(&self) -> Vec<String> {
        let log = std::fs::read_to_string(&self.log).unwrap_or_default();
        log.lines().map(str::to_owned).collect()
    }

    fn calls(&self) -> usize {
        self.lines().iter().filter(|line| *line == "idle").count()
    }

    fn does(&self, what: &str) {
        // (Whole at once: the plug-in looks for it all the time.)
        let new = self.log.with_extension("new");
        std::fs::write(&new, what).unwrap();
        std::fs::rename(new, self.log.with_extension("do")).unwrap();
    }

    fn waits_for(&self, line: &str) {
        until(line, || self.lines().iter().any(|l| l == line));
    }
}

fn until(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One of these tests at a time.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// It is told that the program is AE. Called over and over while BAE is in front, and not else;
/// its scripts run in BAE; it is told when BAE ends.
#[test]
fn it_is_called_while_bae_is_in_front() {
    let _alone = alone();
    let trial = Trial::start(0);
    let program = bae_aex_host::scan::ae_program(2026);
    trial.waits_for(&format!("program {}", program.display()));
    if cfg!(windows) {
        trial.waits_for("pixels of its own true");
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(trial.calls(), 0);

    trial.front(true);
    let began = Instant::now();
    until("thirty calls", || trial.calls() >= 30);
    let took = began.elapsed();
    assert!(took > Duration::from_millis(600), "30 calls in {took:?}");
    trial.does("script 1 + 1");
    trial.waits_for("script 0 ran 1 + 1");

    trial.front(false);
    std::thread::sleep(Duration::from_millis(300));
    let calls = trial.calls();
    // (Longer than it takes to rest: BAE wakes it.)
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(trial.calls(), calls);
    trial.front(true);
    until("calls again", || trial.calls() > calls);

    // A window of the system's is open in BAE.
    trial.is(true, Vec::new(), true);
    std::thread::sleep(Duration::from_millis(300));
    let calls = trial.calls();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(trial.calls(), calls);
    trial.front(true);
    until("calls after it", || trial.calls() > calls);

    let Trial {
        resident,
        log,
        _folder,
        ..
    } = trial;
    drop(resident);
    until("its end", || {
        std::fs::read_to_string(&log).is_ok_and(|log| log.ends_with("over\n"))
    });
}

/// While it waits for BAE to run a script its windows are told what others send them: Windows
/// has a system's window that opens in BAE wait for them.
#[cfg(windows)]
#[test]
fn its_windows_hear_while_a_script_waits() {
    use windows_sys::Win32::UI::WindowsAndMessaging as ui;

    let _alone = alone();
    let trial = Trial::start(0);
    trial.front(true);
    until("the first calls", || trial.calls() > 3);
    let name = windows_sys::core::w!("BaeTestStays");
    // SAFETY: a name of a class; gives a window or null.
    let window = unsafe { ui::FindWindowW(name, std::ptr::null()) };
    assert!(!window.is_null());
    trial.does(&format!("script {SLOW}"));
    std::thread::sleep(Duration::from_millis(500));
    let calls = trial.calls();
    for _ in 0..5 {
        let (began, mut said) = (Instant::now(), 0);
        // SAFETY: a message without data to the window above, and an out value.
        let heard = unsafe {
            ui::SendMessageTimeoutW(window, ui::WM_NULL, 0, 0, ui::SMTO_NORMAL, 1000, &mut said)
        };
        assert_ne!(heard, 0);
        assert!(began.elapsed() < Duration::from_millis(300));
    }
    assert_eq!(trial.calls(), calls, "it waited no longer");
    trial.waits_for(&format!("script 0 ran {SLOW}"));
}

/// A command of its in the menus runs when the user chooses it, and shows its panel; BAE
/// hears that it is checked then. The same again hides it.
#[test]
fn its_command_shows_its_panel() {
    let _alone = alone();
    let trial = Trial::start(0);
    trial.front(true);
    // (Without windows, on Linux, it is an error and nothing shows.)
    let windows = cfg!(any(target_os = "macos", windows));
    let id = trial.command.id;
    trial.resident.choose(id);
    if !windows {
        return trial.waits_for("command 1 false");
    }
    trial.waits_for("panel 7 true");
    trial.waits_for("command 0 true");
    trial.resident.choose(id);
    trial.waits_for("command 0 false");
    let told: Vec<MenuCommand> = trial.commands.try_iter().flatten().collect();
    assert!(
        told.iter().any(|c| c.id == id && c.enabled && c.checked),
        "{told:?}"
    );
}

/// One that crashes is gone, and BAE is told once.
#[test]
fn a_crash_ends_it() {
    let _alone = alone();
    let trial = Trial::start(0);
    trial.front(true);
    trial.does("crash");
    let why = trial.ended.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(why.contains("crashed"), "{why}");
    trial.front(true);
    assert!(trial.ended.recv_timeout(Duration::from_secs(1)).is_err());
}

/// A window it opens is in front of BAE's and gets what is typed, and BAE's is in front again
/// when it is gone. What BAE's windows know of the keys stays as it is meanwhile: Windows has
/// one table for both once that window is there. (On the desktop, with real keys.)
#[cfg(windows)]
#[test]
fn its_window_gets_the_keys() {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse as keys;
    use windows_sys::Win32::UI::WindowsAndMessaging as ui;

    /// To BAE's thread: a key nobody presses is down for it; whether it still is.
    const DOWN: u32 = ui::WM_APP;
    const STILL: u32 = ui::WM_APP + 1;

    fn key(key: u16, up: bool) {
        // SAFETY: one key, as the call wants it.
        unsafe {
            let mut input: keys::INPUT = std::mem::zeroed();
            input.r#type = keys::INPUT_KEYBOARD;
            input.Anonymous.ki.wVk = key;
            input.Anonymous.ki.dwFlags = if up { keys::KEYEVENTF_KEYUP } else { 0 };
            keys::SendInput(1, &input, size_of::<keys::INPUT>() as i32);
        }
    }

    fn press(it: u16) {
        key(it, false);
        key(it, true);
    }

    fn front() -> HWND {
        // SAFETY: gives a window or null.
        unsafe { ui::GetForegroundWindow() }
    }

    let _alone = alone();
    // BAE's main window, on a thread that looks after it.
    let (made, main) = channel();
    let (says, said) = channel();
    std::thread::spawn(move || {
        // SAFETY: a window of a class of Windows' own, and this thread's messages.
        unsafe {
            let none = std::ptr::null_mut();
            let window = ui::CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                windows_sys::core::w!("BAE"),
                ui::WS_OVERLAPPEDWINDOW | ui::WS_VISIBLE,
                50,
                50,
                600,
                400,
                none,
                none,
                none,
                std::ptr::null(),
            );
            made.send(window as usize).unwrap();
            let mut message = std::mem::zeroed();
            while ui::GetMessageW(&mut message, none, 0, 0) > 0 {
                if message.message == DOWN {
                    let mut all = [0; 256];
                    keys::GetKeyboardState(all.as_mut_ptr());
                    all[usize::from(keys::VK_F24)] = 0x80;
                    keys::SetKeyboardState(all.as_ptr());
                }
                if message.message == STILL {
                    let down = keys::GetKeyState(i32::from(keys::VK_F24)) < 0;
                    says.send(down).unwrap();
                }
                ui::DispatchMessageW(&message);
            }
        }
    });
    let main = main.recv().unwrap();
    // (Who has pressed a key last may come to the front.)
    until("BAE's window in front", || {
        press(keys::VK_F15);
        // SAFETY: the window above.
        unsafe { ui::SetForegroundWindow(main as HWND) };
        front() as usize == main
    });

    let trial = Trial::start(main);
    // (What BAE's window says each time it gets or loses the front.)
    let tell = || trial.front(front() as usize == main);
    tell();
    until("the first calls", || trial.calls() > 3);
    let lines = trial.lines();
    let popups: Vec<_> = lines
        .iter()
        .filter_map(|s| s.strip_prefix("hidden "))
        .collect();
    let [popup] = popups.as_slice() else {
        panic!("{lines:?}")
    };
    let hidden = popup.parse::<usize>().unwrap() as HWND;
    // SAFETY: the popup reported by our plug-in and its owner.
    let check_hidden = || unsafe {
        assert_eq!(ui::GetWindow(hidden, ui::GW_OWNER) as usize, main);
        assert_eq!(ui::IsWindowVisible(hidden), 0);
    };
    check_hidden();
    // SAFETY: a message without data, to the window above.
    let ask = |what| unsafe { ui::PostMessageW(main as HWND, what, 0, 0) };
    ask(DOWN);
    let calls = trial.calls();
    until("ten more calls", || trial.calls() > calls + 10);
    ask(STILL);
    let down = said.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(down, "BAE's keys were changed");
    // (As long as a finger is on them: the plug-in looks thirty times a second.)
    let hold = || {
        key(keys::VK_CONTROL, false);
        key(keys::VK_SPACE, false);
        std::thread::sleep(Duration::from_millis(100));
        key(keys::VK_SPACE, true);
        key(keys::VK_CONTROL, true);
    };
    // What BAE keeps for itself it does not see, however often it looks; then it does again.
    let ctrl_space = Keys {
        ctrl: true,
        key: "Space".into(),
        ..Keys::default()
    };
    trial.front_with(true, vec![ctrl_space]);
    std::thread::sleep(Duration::from_millis(100));
    let calls = trial.calls();
    for _ in 0..5 {
        hold();
    }
    until("calls after the keys", || trial.calls() > calls + 20);
    let lines = trial.lines();
    assert!(!lines.iter().any(|line| line == "window"), "{lines:?}");
    // With other keys for BAE's own both have theirs.
    let shift_space = Keys {
        shift: true,
        key: "Space".into(),
        ..Keys::default()
    };
    trial.front_with(true, vec![shift_space]);
    std::thread::sleep(Duration::from_millis(100));
    hold();
    trial.waits_for("window");
    until("the plug-in's window in front", || {
        tell();
        let mut process = 0;
        // SAFETY: a window or null, and an out value.
        unsafe { ui::GetWindowThreadProcessId(front(), &mut process) };
        process == trial.resident.process()
    });
    tell();
    check_hidden();
    assert_ne!(front(), hidden);
    // (Longer than it takes to rest where nobody is in front.)
    std::thread::sleep(Duration::from_millis(1500));
    let calls = trial.calls();
    until("calls meanwhile", || trial.calls() > calls + 5);
    for key in [keys::VK_G, keys::VK_L, keys::VK_RETURN] {
        press(key);
    }
    for key in ["key 'g'", "key 'l'", "key '\\r'", "closed"] {
        trial.waits_for(key);
    }
    until("BAE's window in front again", || {
        tell();
        front() as usize == main
    });
    check_hidden();
}
