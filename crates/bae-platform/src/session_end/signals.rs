//! What ends a program without asking it: `kill`, the system when it shuts down and KDE ten
//! seconds after a log-out (SIGTERM), Ctrl+C (SIGINT), a terminal that is closed (SIGHUP), and
//! KDE's "Terminate" for a window that does not answer (SIGABRT, and four seconds later SIGKILL,
//! which nobody hears).
//!
//! They are caught, not held back: a program that BAE starts would get held back ones from it and
//! never end by one again. Caught ones are as they were once the other program runs.

use std::ffi::{c_int, c_void};
use std::io;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicI32, Ordering};

/// A signal, and the process it came from, where that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signal {
    pub number: i32,
    pub from: Option<u32>,
}

impl Signal {
    pub fn name(self) -> &'static str {
        match self.number {
            libc::SIGTERM => "SIGTERM",
            libc::SIGINT => "SIGINT",
            libc::SIGHUP => "SIGHUP",
            libc::SIGABRT => "SIGABRT",
            _ => "a signal",
        }
    }

    /// Whether the process ends within seconds, whatever it does.
    pub fn is_the_last(self) -> bool {
        self.number == libc::SIGABRT
    }
}

const ALL: [c_int; 4] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGABRT];

/// Where the handler writes.
static HEARD: AtomicI32 = AtomicI32::new(-1);

/// From now on none of them ends the process: `told` hears of each, on a thread of its own.
pub fn listen(mut told: impl FnMut(Signal) + Send + 'static) -> io::Result<()> {
    let mut ends = [0; 2];
    // SAFETY: room for the two. They stay open as long as the process.
    unsafe {
        if libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) != 0
            // (The handler never waits.)
            || libc::fcntl(ends[1], libc::F_SETFL, libc::O_NONBLOCK) != 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    HEARD.store(ends[1], Ordering::Release);
    let thread = std::thread::Builder::new().name("bae-signals".into());
    thread.spawn(move || {
        loop {
            let mut said = [0_i32; 2];
            // SAFETY: room for eight bytes. (Each was written in one piece and is read so.)
            match unsafe { libc::read(ends[0], said.as_mut_ptr().cast(), 8) } {
                8 => {
                    let [number, from] = said;
                    let from = u32::try_from(from).ok().filter(|from| *from != 0);
                    told(Signal { number, from });
                }
                _ if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => {}
                _ => return,
            }
        }
    })?;
    for number in ALL {
        // SAFETY: a handler of the type that goes with its flags, which calls only what may be
        // called in one.
        unsafe {
            let mut before: libc::sigaction = zeroed();
            libc::sigaction(number, null(), &mut before);
            // (Started with `nohup` it ignores SIGHUP, and goes on doing so.)
            if before.sa_sigaction != libc::SIG_DFL {
                continue;
            }
            let mut action: libc::sigaction = zeroed();
            let handler: Handler = heard;
            action.sa_sigaction = handler as libc::sighandler_t;
            // (On the thread's own stack: the one Rust has for the overflow of that is too small
            // for two of them, and at a shutdown SIGHUP follows SIGTERM at once.)
            action.sa_flags = libc::SA_SIGINFO | libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            for other in ALL {
                libc::sigaddset(&mut action.sa_mask, other);
            }
            if libc::sigaction(number, &action, null_mut()) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
    }
    Ok(())
}

type Handler = extern "C" fn(c_int, *mut libc::siginfo_t, *mut c_void);

/// No memory, no lock: whatever thread this is, it may have been in the middle of either.
extern "C" fn heard(number: c_int, about: *mut libc::siginfo_t, context: *mut c_void) {
    // SAFETY: what the system says about the signal, and functions that may be called here.
    unsafe {
        let error = *libc::__errno_location();
        let from = match (*about).si_code {
            libc::SI_USER | libc::SI_QUEUE | libc::SI_TKILL => (*about).si_pid(),
            _ => 0,
        };
        if number == libc::SIGABRT && from == libc::getpid() {
            // (`abort`, which ends the process once this returns.)
            super::faults::crashed(number, about, context);
        } else {
            let said = [number, from];
            libc::write(HEARD.load(Ordering::Acquire), said.as_ptr().cast(), 8);
        }
        *libc::__errno_location() = error;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead as _, BufReader, Lines};
    use std::process::{Child, ChildStdout, Command, Stdio};
    use std::time::{Duration, Instant};

    /// What the tests below start, in a process of its own.
    #[test]
    #[ignore = "waits for signals"]
    fn waits_for_signals() {
        listen(|signal| {
            println!("heard {} from {:?}", signal.name(), signal.from);
            if signal.is_the_last() {
                // SAFETY: the process ends here.
                unsafe { libc::_exit(7) };
            }
        })
        .unwrap();
        if std::env::var_os("BAE_TEST_ABORTS").is_some() {
            println!("ready");
            std::process::abort();
        }
        // (It ends with this one, whose end of the pipe goes then.)
        let mut other = Command::new("cat").stdin(Stdio::piped()).spawn().unwrap();
        let _open = other.stdin.take();
        println!("ready, with {}", other.id());
        let ended = other.wait().unwrap();
        println!("the other one: {ended}");
        std::thread::sleep(Duration::from_secs(60));
    }

    struct Program(Child, Lines<BufReader<ChildStdout>>);

    impl Program {
        /// `ignored`: as `nohup` starts one, with a signal that does nothing.
        fn start(ignored: Option<c_int>, change: impl FnOnce(&mut Command)) -> Self {
            use std::os::unix::process::CommandExt as _;
            let mut command = Command::new(std::env::current_exe().unwrap());
            command
                .args(["--ignored", "--nocapture", "--exact"])
                .arg("session_end::signals::tests::waits_for_signals")
                .stdout(Stdio::piped());
            change(&mut command);
            // (The tests may have been started like that themselves. And it ends with them, whatever
            // ends them, and after a minute.)
            // SAFETY: calls that are allowed there.
            unsafe {
                command.pre_exec(move || {
                    libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                    libc::alarm(60);
                    for number in ALL {
                        let does = match ignored == Some(number) {
                            true => libc::SIG_IGN,
                            false => libc::SIG_DFL,
                        };
                        libc::signal(number, does);
                    }
                    Ok(())
                });
            }
            let mut child = command.spawn().unwrap();
            let said = BufReader::new(child.stdout.take().unwrap()).lines();
            Program(child, said)
        }

        /// The rest of the next line that begins with `with`.
        fn says(&mut self, with: &str) -> String {
            let mut lines = self.1.by_ref().map(Result::unwrap);
            let found = lines.find_map(|line| line.split_once(with).map(|(_, rest)| rest.into()));
            found.unwrap_or_else(|| panic!("{:?} instead of {with:?}", self.0.wait()))
        }

        fn send(&self, number: c_int) {
            // SAFETY: a process of this test's that nobody waited for yet.
            unsafe { libc::kill(self.0.id().cast_signed(), number) };
        }
    }

    impl Drop for Program {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn signals_are_heard_and_end_nothing() {
        let mut program = Program::start(None, |_| ());
        program.says("ready, with ");
        let from = format!("Some({})", std::process::id());
        for number in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP, libc::SIGTERM] {
            program.send(number);
            let name = Signal { number, from: None }.name();
            assert_eq!(program.says("heard "), format!("{name} from {from}"));
        }
        // Several at once, as at a shutdown.
        let at_once = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT];
        for number in at_once {
            program.send(number);
        }
        for _ in at_once {
            assert!(program.says("heard ").ends_with(&from));
        }
        assert!(program.0.try_wait().unwrap().is_none());
        // One that has to end does it at once.
        let began = Instant::now();
        program.send(libc::SIGABRT);
        assert_eq!(program.says("heard "), format!("SIGABRT from {from}"));
        assert_eq!(program.0.wait().unwrap().code(), Some(7));
        assert!(began.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn programs_started_meanwhile_end_by_a_signal() {
        let mut program = Program::start(None, |_| ());
        let other: i32 = program.says("ready, with ").parse().unwrap();
        // SAFETY: the process the program waits for.
        unsafe { libc::kill(other, libc::SIGTERM) };
        let ended = program.says("the other one: ");
        assert!(ended.contains("15"), "{ended}");
    }

    #[test]
    fn a_crash_ends_as_before() {
        use std::os::unix::process::ExitStatusExt as _;
        let mut program = Program::start(None, |command| {
            command.env("BAE_TEST_ABORTS", "1");
        });
        program.says("ready");
        assert_eq!(program.0.wait().unwrap().signal(), Some(libc::SIGABRT));
    }

    #[test]
    fn what_was_ignored_stays_so() {
        let mut program = Program::start(Some(libc::SIGHUP), |_| ());
        program.says("ready, with ");
        program.send(libc::SIGHUP);
        program.send(libc::SIGTERM);
        assert!(program.says("heard ").starts_with("SIGTERM"));
    }
}
