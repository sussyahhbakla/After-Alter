//! BAE in a session whose manager is a process of these tests, made with the same two libraries.

use std::io::{BufRead as _, BufReader, Lines, Write as _};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard};

use super::*;

/// The libraries are not made for several connections at once.
static ONE: Mutex<()> = Mutex::new(());

struct Desktop {
    program: Child,
    orders: ChildStdin,
    says: Lines<BufReader<ChildStdout>>,
    address: CString,
    _alone: MutexGuard<'static, ()>,
}

impl Desktop {
    /// `None`: this computer has no such libraries.
    fn start() -> Option<Self> {
        let alone = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Err(missing) = Library::load() {
            eprintln!("not tested here: {missing}");
            return None;
        }
        let mut program = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--nocapture", "--exact"])
            .arg("session_end::tests::looks_after_a_session")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut says = BufReader::new(program.stdout.take().unwrap()).lines();
        let address = says.find_map(|line| line.unwrap().strip_prefix("at ").map(str::to_owned));
        Some(Desktop {
            orders: program.stdin.take().unwrap(),
            address: CString::new(address.expect("it listens")).unwrap(),
            program,
            says,
            _alone: alone,
        })
    }

    fn does(&mut self, order: &str) {
        writeln!(self.orders, "{order}").unwrap();
    }

    #[track_caller]
    fn hears(&mut self, what: &str) {
        let said = self.says.next().expect("it goes on").unwrap();
        assert_eq!(said, what);
    }

    fn program(&self, within: Duration) -> Program {
        self.program_that(within, |_| None)
    }

    fn program_that(
        &self,
        within: Duration,
        mut answers: impl FnMut(Said) -> Option<Answer> + Send + 'static,
    ) -> Program {
        let (tell, told) = mpsc::channel();
        let starts_again = StartsAgain {
            name: "BAE".into(),
            command: ["/usr/bin/bae", "/films/A film.bae"].map(Into::into).into(),
        };
        let told_to = move |said| {
            let _ = tell.send(said);
            answers(said)
        };
        let session = Session::join_at(self.address.clone(), within, starts_again, told_to);
        Program {
            session: session.unwrap(),
            told,
        }
    }

    /// The program is there, and has answered what comes first: nothing is told of that.
    fn greets(&mut self) {
        self.hears("a program came");
        self.hears("Program: BAE");
        self.hears(&format!("ProcessID: {}", std::process::id()));
        self.hears("RestartCommand: /usr/bin/bae|/films/A film.bae");
        self.hears("CloneCommand: /usr/bin/bae|/films/A film.bae");
        self.hears("saved 1");
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

struct Program {
    session: Session,
    told: Receiver<Said>,
}

impl Program {
    #[track_caller]
    fn hears(&self, what: Said) {
        assert_eq!(self.told.recv_timeout(Duration::from_secs(20)), Ok(what));
    }

    #[track_caller]
    fn hears_nothing(&self) {
        let told = self.told.recv_timeout(Duration::from_millis(200));
        assert_eq!(told, Err(RecvTimeoutError::Timeout));
    }

    /// It ends by itself. (The thread that tells is over then.)
    fn leaves(self) {
        drop(self.session);
        let told = self.told.recv_timeout(Duration::from_secs(20));
        assert_eq!(told, Err(RecvTimeoutError::Disconnected));
    }
}

const LONG: Duration = Duration::from_secs(60);
const ENDS: Said = Said::Ends { may_ask: true };

#[test]
fn the_user_is_asked_and_can_stop_the_end() {
    let Some(mut desktop) = Desktop::start() else {
        return;
    };
    let bae = desktop.program(LONG);
    desktop.greets();
    bae.hears_nothing();

    desktop.does("end");
    bae.hears(ENDS);
    bae.session.answer(Answer::Asks);
    desktop.hears("wants to ask 1");
    // Other programs may be asking their users: nobody asks before it is their turn.
    bae.hears_nothing();
    desktop.does("turn");
    bae.hears(Said::Ask);
    bae.session.answer(Answer::Stays);
    desktop.hears("has asked, stop 1");
    desktop.hears("saved 0");
    desktop.does("go on");
    bae.hears(Said::GoesOn);

    // The next time they are done, and it ends.
    desktop.does("end");
    bae.hears(ENDS);
    bae.session.answer(Answer::Asks);
    desktop.hears("wants to ask 1");
    desktop.does("turn");
    bae.hears(Said::Ask);
    // (A second answer is one too many.)
    bae.session.answer(Answer::Ready);
    bae.session.answer(Answer::Stays);
    desktop.hears("has asked, stop 0");
    desktop.hears("saved 1");
    bae.hears_nothing();
    desktop.does("die");
    bae.hears(Said::End);
    // The desktop goes when it has left: not while it still writes something.
    desktop.does("look");
    desktop.hears("a program is there");
    bae.leaves();
    desktop.hears("a program left");
}

#[test]
fn with_nothing_to_ask_it_ends_at_once() {
    let Some(mut desktop) = Desktop::start() else {
        return;
    };
    let bae = desktop.program_that(LONG, |said| {
        matches!(said, Said::Ends { .. }).then_some(Answer::Ready)
    });
    desktop.greets();
    // The session is saved, and goes on.
    desktop.does("save");
    desktop.hears("saved 1");
    bae.hears_nothing();
    desktop.does("end");
    bae.hears(ENDS);
    desktop.hears("saved 1");
    // Another program stops it, and all is as before.
    desktop.does("go on");
    bae.hears(Said::GoesOn);
    desktop.does("end");
    bae.hears(ENDS);
    desktop.hears("saved 1");
    // A program that ends by itself says so.
    bae.leaves();
    desktop.hears("a program left");
}

#[test]
fn nobody_waits_for_a_program_that_does_not_answer() {
    let Some(mut desktop) = Desktop::start() else {
        return;
    };
    let bae = desktop.program(Duration::from_millis(300));
    desktop.greets();
    desktop.does("end");
    bae.hears(ENDS);
    bae.hears(Said::NoAnswer);
    desktop.hears("saved 1");
    // Too late, and without a question from anybody.
    bae.session.answer(Answer::Asks);
    bae.session.answer(Answer::Stays);
    // One that must not ask cannot wait for the user either.
    desktop.does("end without a word");
    bae.hears(Said::Ends { may_ask: false });
    bae.session.answer(Answer::Asks);
    bae.hears(Said::NoAnswer);
    desktop.hears("saved 1");
    bae.leaves();
    desktop.hears("a program left");
}

/// Its user has a dialog open and comes to the question after that.
#[test]
fn a_program_that_is_held_up_keeps_its_turn() {
    let Some(mut desktop) = Desktop::start() else {
        return;
    };
    let bae = desktop.program_that(Duration::from_millis(100), |said| {
        (said == Said::NoAnswer).then_some(Answer::Asks)
    });
    desktop.greets();
    desktop.does("end");
    bae.hears(ENDS);
    bae.hears(Said::NoAnswer);
    desktop.hears("wants to ask 1");
    // It says so itself, now that it can.
    bae.session.answer(Answer::Asks);
    desktop.does("turn");
    bae.hears(Said::Ask);
    // As long as it takes.
    bae.hears_nothing();
    // Somebody else stops the end meanwhile.
    desktop.does("go on");
    bae.hears(Said::GoesOn);
    desktop.hears("has asked, stop 0");
    desktop.hears("saved 0");
    bae.session.answer(Answer::Stays);

    // The answer is known before it is their turn.
    for (answer, stop, saved) in [(Answer::Ready, 0, 1), (Answer::Stays, 1, 0)] {
        desktop.does("end");
        bae.hears(ENDS);
        bae.session.answer(Answer::Asks);
        desktop.hears("wants to ask 1");
        bae.session.answer(answer);
        desktop.does("turn");
        desktop.hears(&format!("has asked, stop {stop}"));
        desktop.hears(&format!("saved {saved}"));
    }
    bae.hears_nothing();

    // The desktop is gone, while BAE's question is open.
    desktop.does("end");
    bae.hears(ENDS);
    bae.session.answer(Answer::Asks);
    desktop.hears("wants to ask 1");
    desktop.does("turn");
    bae.hears(Said::Ask);
    desktop.program.kill().unwrap();
    bae.hears(Said::GoesOn);
    bae.leaves();
}

#[test]
fn without_a_session_there_is_nothing_to_hear() {
    let _alone = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let nowhere = c"local/nobody:@/tmp/.ICE-unix/0".to_owned();
    let (tell, told) = mpsc::channel();
    let session = Session::join_at(nowhere, LONG, StartsAgain::default(), move |said| {
        tell.send(said).unwrap();
        None
    });
    let session = session.unwrap();
    session.answer(Answer::Stays);
    let bae = Program { session, told };
    bae.leaves();
}

/// The desktop of the tests above: does what is written to it, and prints what it hears.
#[test]
#[ignore = "waits for orders"]
fn looks_after_a_session() {
    // SAFETY: the libraries' functions with values of the types they have for them (SMlib.h,
    // ICElib.h). There is one thread, and one program that takes part.
    unsafe { desktop::runs() }
}

// (What makes it safe is the same everywhere in it, and is said above.)
#[allow(clippy::undocumented_unsafe_blocks)]
mod desktop {
    use std::cell::Cell;

    use super::*;

    type Manager = *mut c_void;

    macro_rules! callbacks {
        ($($name:ident: fn($($type:ty),*) $(-> $back:ty)?,)*) => {
            /// `SmsCallbacks`.
            #[repr(C)]
            struct Callbacks {
                $($name: (unsafe extern "C" fn(Connection, Manager, $($type),*) $(-> $back)?, Manager),)*
            }
        };
    }
    callbacks! {
        register: fn(*mut c_char) -> c_int,
        want: fn(c_int),
        asked: fn(c_int),
        request_save: fn(c_int, c_int, c_int, c_int, c_int),
        request_second: fn(),
        saved: fn(c_int),
        close: fn(c_int, *mut *mut c_char),
        set: fn(c_int, *mut *mut Property),
        delete: fn(c_int, *mut *mut c_char),
        get: fn(),
    }

    fn library(name: &CStr) -> *mut c_void {
        // SAFETY: the system's own library.
        unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW) }
    }

    /// The function of this name in either library.
    macro_rules! function {
        ($name:literal, fn($($type:ty),* $(,)?) $(-> $back:ty)?) => {{
            let all = [library(c"libSM.so.6"), library(c"libICE.so.6")];
            let found = all.map(|one| libc::dlsym(one, $name.as_ptr()));
            let found = found.into_iter().find(|found| !found.is_null());
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn($($type),*) $(-> $back)?>(
                found.expect("a function of the libraries"),
            )
        }};
    }

    thread_local! {
        static PROGRAM: Cell<Connection> = const { Cell::new(null_mut()) };
    }

    const NEVER: c_int = 0;
    const ANYTHING: c_int = 2;

    unsafe fn save(ends: c_int, asking: c_int) {
        let save = unsafe {
            function!(
                c"SmsSaveYourself",
                fn(Connection, c_int, c_int, c_int, c_int)
            )
        };
        unsafe { save(PROGRAM.get(), 2, ends, asking, 0) };
    }

    unsafe extern "C" fn comes(
        _: Connection,
        _: Manager,
        mask: *mut c_ulong,
        callbacks: *mut Callbacks,
        _: *mut *mut c_char,
    ) -> c_int {
        unsafe extern "C" fn register(program: Connection, _: Manager, _: *mut c_char) -> c_int {
            println!("a program came");
            PROGRAM.set(program);
            unsafe {
                let reply = function!(
                    c"SmsRegisterClientReply",
                    fn(Connection, *const c_char) -> c_int
                );
                reply(program, c"1test".as_ptr());
                // As KDE does it with every one that is new.
                save(0, NEVER);
            }
            1
        }
        unsafe extern "C" fn want(_: Connection, _: Manager, what: c_int) {
            println!("wants to ask {what}");
        }
        unsafe extern "C" fn asked(_: Connection, _: Manager, stop: c_int) {
            println!("has asked, stop {stop}");
        }
        unsafe extern "C" fn request_save(
            _: Connection,
            _: Manager,
            _: c_int,
            _: c_int,
            _: c_int,
            _: c_int,
            _: c_int,
        ) {
        }
        unsafe extern "C" fn nothing(_: Connection, _: Manager) {}
        unsafe extern "C" fn saved(_: Connection, _: Manager, well: c_int) {
            println!("saved {well}");
        }
        unsafe extern "C" fn close(_: Connection, _: Manager, _: c_int, _: *mut *mut c_char) {
            println!("a program left");
            PROGRAM.set(null_mut());
        }
        unsafe extern "C" fn set(_: Connection, _: Manager, count: c_int, all: *mut *mut Property) {
            unsafe {
                for property in std::slice::from_raw_parts(all, count as usize) {
                    let property = &**property;
                    let name = CStr::from_ptr(property.name).to_str().unwrap();
                    let values =
                        std::slice::from_raw_parts(property.values, property.count as usize);
                    let values = values.iter().map(|value| {
                        let bytes = value.value.cast::<u8>();
                        let bytes = std::slice::from_raw_parts(bytes, value.length as usize);
                        String::from_utf8_lossy(bytes).into_owned()
                    });
                    let values = values.collect::<Vec<_>>().join("|");
                    // (Not everybody's name is the same.)
                    if name != "UserID" {
                        println!("{name}: {values}");
                    }
                }
            }
        }
        unsafe extern "C" fn delete(_: Connection, _: Manager, _: c_int, _: *mut *mut c_char) {}
        let none = null_mut();
        unsafe {
            *mask = 0x3ff;
            callbacks.write(Callbacks {
                register: (register, none),
                want: (want, none),
                asked: (asked, none),
                request_save: (request_save, none),
                request_second: (nothing, none),
                saved: (saved, none),
                close: (close, none),
                set: (set, none),
                delete: (delete, none),
                get: (nothing, none),
            });
        }
        1
    }

    unsafe extern "C" fn everybody(_: *mut c_char) -> c_int {
        1
    }

    pub(super) unsafe fn runs() {
        type Allows = unsafe extern "C" fn(*mut c_char) -> c_int;
        type Comes = unsafe extern "C" fn(
            Connection,
            Manager,
            *mut c_ulong,
            *mut Callbacks,
            *mut *mut c_char,
        ) -> c_int;
        let mut why = [0; 256];
        let (mut count, mut listens) = (0, null_mut::<*mut c_void>());
        unsafe {
            let on_end = function!(c"IceSetIOErrorHandler", fn(OnEnd) -> Option<OnEnd>);
            on_end(ended);
            let begin = function!(
                c"SmsInitialize",
                fn(
                    *const c_char,
                    *const c_char,
                    Comes,
                    Manager,
                    Allows,
                    c_int,
                    *mut c_char,
                ) -> c_int
            );
            let name = c"test".as_ptr();
            assert_eq!(
                1,
                begin(
                    name,
                    name,
                    comes,
                    null_mut(),
                    everybody,
                    256,
                    why.as_mut_ptr()
                )
            );
            let listen = function!(
                c"IceListenForConnections",
                fn(*mut c_int, *mut *mut *mut c_void, c_int, *mut c_char) -> c_int
            );
            assert_eq!(1, listen(&mut count, &mut listens, 256, why.as_mut_ptr()));
            let allow = function!(c"IceSetHostBasedAuthProc", fn(*mut c_void, Allows));
            for one in std::slice::from_raw_parts(listens, count as usize) {
                allow(*one, everybody);
            }
            let compose = function!(
                c"IceComposeNetworkIdList",
                fn(c_int, *mut *mut c_void) -> *mut c_char
            );
            let address = CStr::from_ptr(compose(count, listens)).to_str().unwrap();
            println!("at {address}");
            serves(std::slice::from_raw_parts(listens, count as usize));
        }
    }

    unsafe fn serves(listens: &[*mut c_void]) {
        let (number, accept, status, number_of, process, turn, die, go_on) = unsafe {
            (
                function!(c"IceGetListenConnectionNumber", fn(*mut c_void) -> c_int),
                function!(c"IceAcceptConnection", fn(*mut c_void, *mut c_int) -> Ice),
                function!(c"IceConnectionStatus", fn(Ice) -> c_int),
                function!(c"IceConnectionNumber", fn(Ice) -> c_int),
                function!(
                    c"IceProcessMessages",
                    fn(Ice, *mut c_void, *mut c_int) -> c_int
                ),
                function!(c"SmsInteract", fn(Connection)),
                function!(c"SmsDie", fn(Connection)),
                function!(c"SmsShutdownCancelled", fn(Connection)),
            )
        };
        let wait_for = |fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut program: Option<Ice> = None;
        loop {
            // The orders first, then those who may come, then the one who came.
            let mut all = vec![wait_for(0)];
            all.extend(listens.iter().map(|one| wait_for(unsafe { number(*one) })));
            all.extend(program.map(|ice| wait_for(unsafe { number_of(ice) })));
            unsafe { libc::poll(all.as_mut_ptr(), all.len() as libc::nfds_t, -1) };
            if let (Some(ice), Some(it)) = (program, all.get(1 + listens.len()))
                && it.revents != 0
                && unsafe { process(ice, null_mut(), null_mut()) } != 0
            {
                program = None;
            }
            for (one, it) in listens.iter().zip(&all[1..]) {
                if it.revents == 0 {
                    continue;
                }
                unsafe {
                    let mut accepted = 0;
                    let ice = accept(*one, &mut accepted);
                    while !ice.is_null() && status(ice) == 0 {
                        process(ice, null_mut(), null_mut());
                    }
                    program = Some(ice).filter(|ice| !ice.is_null() && status(*ice) == 1);
                }
            }
            if all[0].revents != 0 {
                // (A byte at a time, so that none waits where `poll` does not see it.)
                let mut order = Vec::new();
                loop {
                    let mut byte = 0_u8;
                    match unsafe { libc::read(0, (&raw mut byte).cast(), 1) } {
                        1 if byte == b'\n' => break,
                        1 => order.push(byte),
                        _ => return,
                    }
                }
                let it = PROGRAM.get();
                unsafe {
                    match order.as_slice() {
                        b"save" => save(0, NEVER),
                        b"end" => save(1, ANYTHING),
                        b"end without a word" => save(1, NEVER),
                        b"turn" => turn(it),
                        b"go on" => go_on(it),
                        b"die" => die(it),
                        b"look" if it.is_null() => println!("nobody is there"),
                        b"look" => println!("a program is there"),
                        other => panic!("{}", String::from_utf8_lossy(other)),
                    }
                }
            }
        }
    }
}
