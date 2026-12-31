//! A crash that is no panic: in a library, the graphics driver's or FFmpeg's, that touches memory
//! it must not (SIGSEGV, SIGBUS) or gives up by itself (`abort`), or where a stack is full. No code
//! of BAE's runs then, and what was not saved went with the process.
//!
//! The thread that crashed is held where it is, and another one saves what there is to save, with
//! memory of its own ([`super::heap`]). Then the signal does what it would have done, at the same
//! place: the system's own report of the crash (`coredumpctl`) says how it came to that.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::fmt;
use std::io;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;

/// (`abort` sends SIGABRT, which [`super::signals`] hears.)
const FAULTS: [c_int; 4] = [libc::SIGSEGV, libc::SIGBUS, libc::SIGILL, libc::SIGFPE];

const ABORT: &str = "SIGABRT";

/// How long the thread is held at most: whoever saves may need what this one has locked.
const HELD_WITHIN: Duration = Duration::from_secs(20);
/// How often it looks whether all is saved.
const LOOKS_EVERY: Duration = Duration::from_millis(10);

/// A crash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub signal: &'static str,
    /// The thread's name, and its number.
    pub thread: String,
    pub number: i32,
    /// What it was at: the library, and how far into it.
    pub at: String,
}

impl Fault {
    /// Whether the library noticed the fault itself, and ended the process.
    pub fn gives_up(&self) -> bool {
        self.signal == ABORT
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a crash in {} ({})", self.at, self.signal)
    }
}

struct Listens {
    process: libc::pid_t,
    /// Where the thread that crashed says so.
    end: c_int,
    held: Duration,
    /// What each of [`FAULTS`] did before.
    before: [libc::sigaction; 4],
}

static LISTENS: OnceLock<Listens> = OnceLock::new();
static CRASHED: AtomicBool = AtomicBool::new(false);
/// The thread that saves, or waits for a crash.
static SAVES: AtomicI32 = AtomicI32::new(0);
static SAVED: AtomicBool = AtomicBool::new(false);

/// From now on `saves` is called when this process crashes, on a thread of its own, and has some
/// seconds.
pub fn listen(saves: impl FnOnce(Fault) + Send + 'static) -> io::Result<()> {
    listen_for(HELD_WITHIN, saves)
}

fn listen_for(held: Duration, saves: impl FnOnce(Fault) + Send + 'static) -> io::Result<()> {
    let mut ends = [0; 2];
    // SAFETY: room for the two. They stay open as long as the process.
    if unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let [heard, end] = ends;
    // SAFETY: nothing but numbers. What each does is only asked for.
    let before = FAULTS.map(|number| unsafe {
        let mut before: libc::sigaction = zeroed();
        libc::sigaction(number, null(), &mut before);
        before
    });
    let listens = Listens {
        process: std::process::id().cast_signed(),
        end,
        held,
        before,
    };
    if LISTENS.set(listens).is_err() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let (says, who) = std::sync::mpsc::channel();
    let thread = std::thread::Builder::new().name("bae-faults".into());
    thread.spawn(move || {
        let number = this_thread();
        let _ = says.send(number);
        if let Some(message) = Message::read_from(heard) {
            let (signal, came_here) = (message.signal, message.number == number);
            saves(message.into());
            SAVED.store(true, Ordering::Release);
            if came_here {
                // SAFETY: this ends the process, as the signal was to.
                unsafe { ends_by(signal) };
            }
        }
    })?;
    let who = who.recv().map_err(io::Error::other)?;
    SAVES.store(who, Ordering::Release);
    for number in FAULTS {
        // SAFETY: a handler of the type that goes with its flags, which calls only what may be
        // called in one.
        unsafe {
            let mut action: libc::sigaction = zeroed();
            let handler: unsafe extern "C" fn(_, _, _) = crashed;
            action.sa_sigaction = handler as libc::sighandler_t;
            // (Its own stack may be what is full.)
            action.sa_flags = libc::SA_SIGINFO | libc::SA_ONSTACK;
            libc::sigfillset(&mut action.sa_mask);
            if libc::sigaction(number, &action, null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

/// The number of this thread. (It may be asked for anywhere.)
pub(crate) fn this_thread() -> i32 {
    // SAFETY: it only gives a number.
    unsafe { libc::syscall(libc::SYS_gettid) as i32 }
}

/// What the thread that crashed can say of it.
#[repr(C)]
struct Message {
    signal: c_int,
    number: c_int,
    thread: [c_char; 16],
    at: usize,
}

impl Message {
    fn read_from(heard: c_int) -> Option<Self> {
        loop {
            // SAFETY: numbers all of it, and room for them. (It was written in one piece.)
            unsafe {
                let mut message: Message = zeroed();
                let read = libc::read(heard, (&raw mut message).cast(), size_of::<Message>());
                if read == size_of::<Message>().cast_signed() {
                    message.thread[15] = 0;
                    return Some(message);
                }
            }
            if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return None;
            }
        }
    }
}

impl From<Message> for Fault {
    fn from(message: Message) -> Self {
        // SAFETY: it ends with a zero.
        let thread = unsafe { CStr::from_ptr(message.thread.as_ptr()) };
        Fault {
            signal: match message.signal {
                libc::SIGSEGV => "SIGSEGV",
                libc::SIGBUS => "SIGBUS",
                libc::SIGILL => "SIGILL",
                libc::SIGFPE => "SIGFPE",
                _ => ABORT,
            },
            thread: thread.to_string_lossy().into_owned(),
            number: message.number,
            at: place(message.at),
        }
    }
}

/// Which file is at `address`, and how far into it that is. (The loader knows it, too, but whoever
/// crashed may have been in the middle of loading something.)
fn place(address: usize) -> String {
    let all = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let parts = all.lines().filter_map(|line| {
        let (from, rest) = line.split_once('-')?;
        let (to, _) = rest.split_once(' ')?;
        let number = |text| usize::from_str_radix(text, 16).ok();
        Some((number(from)?..number(to)?, &line[line.find('/')?..]))
    });
    let parts: Vec<_> = parts.collect();
    let Some((_, file)) = parts.iter().find(|(part, _)| part.contains(&address)) else {
        return format!("{address:#x}");
    };
    let first = parts.iter().find(|(_, other)| other == file);
    let start = first.map_or(0, |(part, _)| part.start);
    let name = file.rsplit('/').next().unwrap_or(file);
    format!("{name}+{:#x}", address - start)
}

/// The handler. Nothing here takes memory or a lock: the thread may have been in the middle of
/// either.
///
/// # Safety
/// Called by the system, with what it says of the signal.
pub(super) unsafe extern "C" fn crashed(
    signal: c_int,
    about: *mut libc::siginfo_t,
    context: *mut c_void,
) {
    let Some(listens) = LISTENS.get() else {
        return;
    };
    // SAFETY: what the system says about the signal, and functions that may be called here.
    unsafe {
        // (A program that is just being started is a copy of this one for a moment.)
        if libc::getpid() == listens.process {
            let number = this_thread();
            let is_first = !CRASHED.swap(true, Ordering::AcqRel);
            if is_first {
                if std::env::var_os("WITHOUT_IT").is_none() {
                    super::heap::leave();
                }
                let mut message = Message {
                    signal,
                    number,
                    thread: [0; 16],
                    at: instruction(context),
                };
                libc::prctl(libc::PR_GET_NAME, message.thread.as_mut_ptr());
                let message = (&raw const message).cast();
                libc::write(listens.end, message, size_of::<Message>());
            }
            // Others may crash as well because of the first. They are held, too: the process would
            // end with any of them. (Whoever saves cannot wait for itself.)
            let saves = SAVES.load(Ordering::Acquire) == number;
            if saves && is_first && (*about).si_code <= 0 {
                // Somebody sent the signal, and it came to this thread: it begins now.
                return;
            }
            let mut left = match saves {
                true => Duration::ZERO,
                false => listens.held,
            };
            while !SAVED.load(Ordering::Acquire) && !left.is_zero() {
                let pause = libc::timespec {
                    tv_sec: 0,
                    tv_nsec: i64::from(LOOKS_EVERY.subsec_nanos()),
                };
                libc::nanosleep(&pause, null_mut());
                left = left.saturating_sub(LOOKS_EVERY);
            }
        }
        match FAULTS.iter().position(|fault| *fault == signal) {
            // It happens again when this returns, and does then what it did before.
            Some(which) if (*about).si_code > 0 => {
                libc::sigaction(signal, &listens.before[which], null_mut());
            }
            // Somebody sent it.
            Some(_) => ends_by(signal),
            // `abort` ends the process itself after this.
            None => {}
        }
    }
}

/// What the signal does where nobody handles it.
///
/// # Safety
/// One of those that end the process. (It may be called anywhere.)
unsafe fn ends_by(signal: c_int) {
    // SAFETY: as the caller says.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

/// Where the thread was.
///
/// # Safety
/// `context` is what the system gives a handler.
unsafe fn instruction(context: *mut c_void) -> usize {
    // SAFETY: as the caller says.
    let of_the_processor = unsafe { &(*context.cast::<libc::ucontext_t>()).uc_mcontext };
    #[cfg(target_arch = "x86_64")]
    return of_the_processor.gregs[libc::REG_RIP as usize] as usize;
    #[cfg(target_arch = "aarch64")]
    return of_the_processor.pc as usize;
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        let _ = of_the_processor;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
    use std::process::{Command, Output};
    use std::time::Instant;

    const HOW: &str = "BAE_TEST_CRASHES";

    fn touches() {
        // SAFETY: none. It crashes.
        unsafe { std::ptr::without_provenance_mut::<u8>(8).write_volatile(1) };
    }

    fn fills(stack: &[u8; 4096]) -> u8 {
        let more = std::hint::black_box([stack[0]; 4096]);
        match more[17] {
            0 => 0,
            one => fills(&more) + one,
        }
    }

    /// As a library does that writes beyond the end of its memory. The C library finds that out,
    /// with the heap locked.
    fn breaks_the_heap() {
        // (It is of the same heap.)
        *KEPT.lock().unwrap() = (0..1000).map(|n| format!("{n:040}")).collect();
        // SAFETY: none. It crashes.
        unsafe {
            let at = std::hint::black_box(libc::malloc(50_000));
            let next = at.byte_add(libc::malloc_usable_size(at));
            next.cast::<usize>().write(usize::MAX);
            std::hint::black_box(libc::malloc(50_000));
        }
    }

    /// What there is to save.
    static KEPT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    fn on_threads(does: impl Fn() + Copy + Send + 'static, names: &[&str]) {
        let threads: Vec<_> = (names.iter())
            .map(|name| std::thread::Builder::new().name((*name).into()))
            .map(|thread| thread.spawn(does).unwrap())
            .collect();
        for thread in threads {
            let _ = thread.join();
        }
    }

    /// What the tests below start, in a process of its own.
    #[test]
    #[ignore = "it crashes"]
    fn crashes() {
        let how = std::env::var(HOW).unwrap();
        let (saves_for, held) = match how.as_str() {
            "saves for ever" => (Duration::from_secs(60), Duration::from_millis(500)),
            _ => (Duration::from_millis(200), HELD_WITHIN),
        };
        let saver_crashes = how == "crashes while it saves";
        super::super::signals::listen(|signal| println!("heard {}", signal.name())).unwrap();
        listen_for(held, move |fault| {
            if saver_crashes {
                touches();
            }
            std::thread::sleep(saves_for);
            let mut kept = std::mem::take(&mut *KEPT.lock().unwrap());
            kept.iter_mut().for_each(|one| one.push_str(" and more"));
            drop(kept);
            println!("{} saved after {fault}", fault.thread);
        })
        .unwrap();
        match how.as_str() {
            "two at once" => on_threads(touches, &["one", "one"]),
            "aborts" => on_threads(|| std::process::abort(), &["gives up"]),
            "breaks the heap" => on_threads(breaks_the_heap, &["writer"]),
            "is full" => on_threads(|| println!("{}", fills(&[1; 4096])), &["deep"]),
            // SAFETY: a signal to this process. (Which thread it comes to is the system's choice.)
            "is sent" => unsafe {
                libc::kill(libc::getpid(), libc::SIGSEGV);
                std::thread::sleep(Duration::from_secs(60));
            },
            // SAFETY: as above, to one thread of it.
            "is sent to the one that saves" => unsafe {
                let saves = SAVES.load(Ordering::Acquire);
                libc::syscall(libc::SYS_tgkill, libc::getpid(), saves, libc::SIGSEGV);
                std::thread::sleep(Duration::from_secs(60));
            },
            _ => on_threads(touches, &["library"]),
        }
        println!("it goes on");
    }

    fn crash(how: &str) -> Output {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--ignored", "--nocapture", "--exact"])
            .arg("session_end::faults::tests::crashes")
            .env(HOW, how);
        let none = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: calls that are allowed there. (Nobody wants its memory in a file.)
        unsafe {
            command.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                libc::setrlimit(libc::RLIMIT_CORE, &none);
                Ok(())
            });
        }
        command.output().unwrap()
    }

    #[test]
    fn there_is_time_to_save_before_a_crash_ends_the_process() {
        for (how, says, ends_by) in [
            (
                "in a library",
                "library saved after a crash in",
                libc::SIGSEGV,
            ),
            ("two at once", "one saved after a crash in", libc::SIGSEGV),
            (
                "aborts",
                "gives up saved after a crash in libc",
                libc::SIGABRT,
            ),
            (
                "breaks the heap",
                "writer saved after a crash in libc",
                libc::SIGABRT,
            ),
            ("is full", "deep saved after a crash in", libc::SIGABRT),
            ("is sent", "saved after a crash in", libc::SIGSEGV),
            (
                "is sent to the one that saves",
                "bae-faults saved after a crash in",
                libc::SIGSEGV,
            ),
        ] {
            let ended = crash(how);
            let said = String::from_utf8_lossy(&ended.stdout);
            assert_eq!(said.matches("saved after").count(), 1, "{how}: {said}");
            assert!(said.contains(says) && said.contains("+0x"), "{how}: {said}");
            assert!(!said.contains("it goes on"), "{how}: {said}");
            assert_eq!(ended.status.signal(), Some(ends_by), "{how}");
        }
    }

    #[test]
    fn a_crash_ends_the_process_also_if_nothing_can_be_saved() {
        for how in ["saves for ever", "crashes while it saves"] {
            let began = Instant::now();
            let ended = crash(how);
            assert_eq!(ended.status.signal(), Some(libc::SIGSEGV), "{how}");
            assert!(began.elapsed() < Duration::from_secs(10), "{how}");
        }
    }
}
