//! The end of the desktop's session: a log-out, a restart, a shutdown.
//!
//! The program that looks after the session (KDE's `ksmserver`) asks those who take part in it
//! before anything ends. Each may ask its user first, and each can stop it all ([`Session`]).
//! Whoever does not take part hears nothing: a program of X11 loses the X server a second after
//! the order. The protocol (XSMP) is the same in a session of X11 and in one of Wayland. Its two
//! libraries come with every desktop that has it. They are looked for at run time, and without them
//! all goes on as if there were no session.
//!
//! What ends a program without a question is a signal ([`signals`]), that the desktop is gone
//! ([`display`]), or a crash in a library ([`faults`]).

use std::cell::RefCell;
use std::ffi::{CStr, CString, OsString, c_char, c_int, c_ulong, c_void};
use std::io;
use std::os::fd::{AsRawFd as _, FromRawFd as _, OwnedFd};
use std::os::unix::ffi::OsStringExt as _;
use std::ptr::{null, null_mut};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

pub mod display;
pub mod faults;
pub mod heap;
pub mod signals;

/// Where the program that looks after the session listens. It sets this for all it starts.
const ADDRESS: &str = "SESSION_MANAGER";

/// How long [`Said::Ends`] may stay without an answer. (KDE's own patience is 15 seconds; then it
/// goes on as if there was one.)
const ANSWER_WITHIN: Duration = Duration::from_secs(5);

/// What the session has to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// It is to end. The answer is [`Answer::Asks`] or [`Answer::Ready`]. `may_ask`: the user can
    /// be asked something first.
    Ends { may_ask: bool },
    /// It is this program's turn to ask the user. The answer is [`Answer::Ready`] or
    /// [`Answer::Stays`], and the session waits for it as long as it takes.
    Ask,
    /// Nobody answered [`Said::Ends`]: this program is ready now, unless [`Answer::Asks`] comes
    /// back.
    NoAnswer,
    /// It goes on after all.
    GoesOn,
    /// This program has to end now. Everything else waits until it has, or until its [`Session`]
    /// is dropped (KDE for 10 seconds).
    End,
}

/// What this program has to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The user has to be asked something.
    Asks,
    /// This program can end.
    Ready,
    /// The user wants to go on working: the session is not to end.
    Stays,
}

/// How this program is started again with the next session, if the user has that so.
#[derive(Clone, Debug, Default)]
pub struct StartsAgain {
    /// What the desktop calls it, when it says who stopped the end of the session.
    pub name: String,
    /// The program and what it is given.
    pub command: Vec<OsString>,
}

enum Order {
    Answer(Answer),
    /// This program ends by itself.
    Leave,
}

/// A place in the session, until this is dropped. (Nobody waits for the thread that talks to it:
/// whoever it talks to may not answer.)
#[derive(Debug)]
pub struct Session {
    orders: mpsc::Sender<Order>,
    wake: Arc<OwnedFd>,
}

impl Session {
    /// Takes part in the session, if there is one. `told` hears what it says, on a thread of its
    /// own, and can answer at once; else the answer is given with [`Session::answer`].
    pub fn join(
        starts_again: StartsAgain,
        told: impl FnMut(Said) -> Option<Answer> + Send + 'static,
    ) -> Option<Self> {
        let address = std::env::var_os(ADDRESS).filter(|address| !address.is_empty())?;
        let address = CString::new(address.into_vec()).ok()?;
        Self::join_at(address, ANSWER_WITHIN, starts_again, told)
    }

    fn join_at(
        address: CString,
        answer_within: Duration,
        starts_again: StartsAgain,
        told: impl FnMut(Said) -> Option<Answer> + Send + 'static,
    ) -> Option<Self> {
        let (orders, heard) = mpsc::channel();
        // SAFETY: the new descriptor is this one's alone.
        let wake = unsafe {
            match libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) {
                -1 => return None,
                descriptor => Arc::new(OwnedFd::from_raw_fd(descriptor)),
            }
        };
        let woken = wake.clone();
        let takes_part = move || {
            let library = match Library::load() {
                Ok(library) => library,
                Err(missing) => {
                    tracing::warn!("the end of the session is not heard of: {missing}");
                    return;
                }
            };
            // (Whoever listens there may take its time: nobody waits for this thread.)
            match Talk::begin(library, &address, answer_within, &starts_again, told) {
                Ok(mut talk) => talk.goes_on(&heard, &woken),
                Err(why) => tracing::warn!("the end of the session is not heard of: {why}"),
            }
        };
        let thread = std::thread::Builder::new().name("bae-session".into());
        match thread.spawn(takes_part) {
            Ok(_) => Some(Session { orders, wake }),
            Err(error) => {
                tracing::warn!("the end of the session is not heard of: {error}");
                None
            }
        }
    }

    /// Answers what the session said last. One that is late or does not fit is left out.
    pub fn answer(&self, answer: Answer) {
        self.order(Order::Answer(answer));
    }

    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
        let one = 1_u64;
        // SAFETY: eight bytes that are there, to a descriptor that is open as long as `self`.
        unsafe { libc::write(self.wake.as_raw_fd(), (&raw const one).cast(), 8) };
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.order(Order::Leave);
    }
}

/// What came in while the library read.
#[derive(Clone, Copy, Debug)]
enum Heard {
    Save { ends: bool, may_ask: bool },
    Turn,
    GoesOn,
    Die,
}

type HeardAll = RefCell<Vec<Heard>>;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Nobody waits for anybody.
    Quiet,
    /// The session waits for an answer.
    Asked { may_ask: bool, until: Instant },
    /// This program waits for its turn to ask the user; what is known already of what comes then.
    Waits(Option<Answer>),
    /// The user is being asked.
    Asks,
}

struct Talk<T> {
    library: Library,
    connection: Connection,
    /// (The library has its address.)
    heard: Box<HeardAll>,
    state: State,
    answer_within: Duration,
    told: T,
}

impl<T: FnMut(Said) -> Option<Answer>> Talk<T> {
    fn begin(
        library: Library,
        address: &CStr,
        answer_within: Duration,
        starts_again: &StartsAgain,
        told: T,
    ) -> Result<Self, String> {
        let heard = Box::new(HeardAll::default());
        let data: *mut c_void = (&raw const *heard).cast_mut().cast();
        let mut callbacks = Callbacks {
            save: (save, data),
            die: (die, data),
            complete: (complete, data),
            cancelled: (cancelled, data),
        };
        const ALL_FOUR: c_ulong = 0b1111;
        let mut name = null_mut();
        let mut why = [0; 256];
        // SAFETY: the library's functions with values of the types it has for them (SMlib.h). They
        // are alive during the call, and `heard` as long as the connection.
        let connection = unsafe {
            // By itself it ends the process at an error, and when nobody is there any more.
            (library.on_error)(error);
            (library.ice_on_error)(error);
            (library.ice_on_end)(ended);
            let connection = (library.open)(
                address.as_ptr().cast_mut(),
                null_mut(),
                1,
                0,
                ALL_FOUR,
                &mut callbacks,
                null(),
                &mut name,
                why.len() as c_int,
                why.as_mut_ptr(),
            );
            libc::free(name.cast());
            connection
        };
        if connection.is_null() {
            why[255] = 0;
            // SAFETY: a text that ends within the array.
            let why = unsafe { CStr::from_ptr(why.as_ptr()) };
            return Err(why.to_string_lossy().into_owned());
        }
        let talk = Talk {
            library,
            connection,
            heard,
            state: State::Quiet,
            answer_within,
            told,
        };
        // SAFETY: a descriptor that is open. (Programs that are started do not get it.)
        unsafe { libc::fcntl(talk.descriptor(), libc::F_SETFD, libc::FD_CLOEXEC) };
        talk.introduces(starts_again);
        tracing::info!("the session tells BAE before it ends");
        Ok(talk)
    }

    fn descriptor(&self) -> c_int {
        // SAFETY: the connection is open as long as `self` is used.
        unsafe { (self.library.number)((self.library.ice)(self.connection)) }
    }

    fn introduces(&self, starts_again: &StartsAgain) {
        let command: Vec<Vec<u8>> = (starts_again.command.iter())
            .map(|part| part.clone().into_vec())
            .collect();
        let process = std::process::id().to_string();
        self.set(c"Program", c"ARRAY8", &[starts_again.name.as_bytes()]);
        self.set(c"ProcessID", c"ARRAY8", &[process.as_bytes()]);
        if let Some(user) = user_name() {
            self.set(c"UserID", c"ARRAY8", &[user.as_bytes()]);
        }
        let command: Vec<&[u8]> = command.iter().map(Vec::as_slice).collect();
        // The one starts it with the next session, the other a second one beside this.
        for name in [c"RestartCommand", c"CloneCommand"] {
            self.set(name, c"LISTofARRAY8", &command);
        }
    }

    fn set(&self, name: &CStr, kind: &CStr, values: &[&[u8]]) {
        let mut values: Vec<Value> = (values.iter())
            .map(|value| Value {
                length: value.len() as c_int,
                value: value.as_ptr().cast_mut().cast(),
            })
            .collect();
        let mut property = Property {
            name: name.as_ptr().cast_mut(),
            kind: kind.as_ptr().cast_mut(),
            count: values.len() as c_int,
            values: values.as_mut_ptr(),
        };
        let mut all = [&raw mut property];
        // SAFETY: the library reads them and keeps nothing.
        unsafe { (self.library.set)(self.connection, 1, all.as_mut_ptr()) };
    }

    /// Until the session or this program ends.
    fn goes_on(&mut self, orders: &mpsc::Receiver<Order>, wake: &OwnedFd) {
        let wait_for = |descriptor| libc::pollfd {
            fd: descriptor,
            events: libc::POLLIN,
            revents: 0,
        };
        let mut both = [wait_for(self.descriptor()), wait_for(wake.as_raw_fd())];
        loop {
            // First what was answered before the session said more, and not to that.
            while let Ok(order) = orders.try_recv() {
                match order {
                    Order::Answer(answer) => self.answers(answer),
                    Order::Leave => return self.leaves(),
                }
            }
            let heard = std::mem::take(&mut *self.heard.borrow_mut());
            for heard in heard {
                if self.hears(heard) {
                    while let Ok(Order::Answer(_)) = orders.recv() {}
                    return self.close();
                }
            }
            let wait = match self.state {
                State::Asked { until, .. } => {
                    let left = until.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        self.has_no_answer();
                        continue;
                    }
                    // (Not a moment too early, or it would look again and again.)
                    left.as_millis() as c_int + 1
                }
                _ => -1,
            };
            for one in &mut both {
                one.revents = 0;
            }
            // SAFETY: two entries, of descriptors that stay open meanwhile.
            if unsafe { libc::poll(both.as_mut_ptr(), 2, wait) } < 0
                && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted
            {
                return self.is_over();
            }
            if both[1].revents != 0 {
                let mut count = 0_u64;
                // SAFETY: eight bytes that are there.
                unsafe { libc::read(both[1].fd, (&raw mut count).cast(), 8) };
            }
            if both[0].revents != 0 {
                // SAFETY: the connection is open. One message is read, and the callbacks called.
                let read = unsafe {
                    let ice = (self.library.ice)(self.connection);
                    (self.library.process)(ice, null_mut(), null_mut())
                };
                if read != 0 {
                    return self.is_over();
                }
            }
        }
    }

    /// Whether that was the last there is to hear.
    fn hears(&mut self, heard: Heard) -> bool {
        tracing::debug!("the session: {heard:?}, while {:?}", self.state);
        match heard {
            // Only its state is to be noted, which BAE does by itself. It comes right after the
            // beginning, too.
            Heard::Save { ends: false, .. } => self.is_ready(true),
            Heard::Save { may_ask, .. } => {
                let until = Instant::now() + self.answer_within;
                self.state = State::Asked { may_ask, until };
                self.tell(Said::Ends { may_ask });
            }
            Heard::Turn => match self.state {
                State::Waits(None) => {
                    self.state = State::Asks;
                    self.tell(Said::Ask);
                }
                State::Waits(Some(answer)) => {
                    self.state = State::Asks;
                    self.answers(answer);
                }
                // (Somebody stopped it meanwhile. But whose turn it is has to say when it is over.)
                _ => self.has_asked(false),
            },
            Heard::GoesOn => {
                self.finishes(false);
                self.tell(Said::GoesOn);
            }
            Heard::Die => {
                (self.told)(Said::End);
                return true;
            }
        }
        false
    }

    fn tell(&mut self, said: Said) {
        if let Some(answer) = (self.told)(said) {
            self.answers(answer);
        }
    }

    fn answers(&mut self, answer: Answer) {
        tracing::debug!("BAE: {answer:?}, while {:?}", self.state);
        match (self.state, answer) {
            (State::Asked { may_ask: true, .. }, Answer::Asks | Answer::Stays) => {
                // (Only whose turn it is can stop it.)
                let known = Some(answer).filter(|answer| *answer == Answer::Stays);
                match self.wants_to_ask() {
                    true => self.state = State::Waits(known),
                    false => self.has_no_answer(),
                }
            }
            // It must not, and the session ends soon.
            (State::Asked { .. }, Answer::Asks) => self.has_no_answer(),
            (State::Asked { .. }, Answer::Stays) => self.finishes(false),
            (State::Asked { .. }, Answer::Ready) => self.finishes(true),
            (State::Waits(_), Answer::Ready | Answer::Stays) => {
                self.state = State::Waits(Some(answer));
            }
            (State::Asks, Answer::Stays) => {
                self.has_asked(true);
                self.state = State::Quiet;
                self.is_ready(false);
            }
            (State::Asks, Answer::Ready) => self.finishes(true),
            (State::Quiet, _) | (State::Waits(_) | State::Asks, Answer::Asks) => {}
        }
    }

    fn has_no_answer(&mut self) {
        let may_ask = matches!(self.state, State::Asked { may_ask: true, .. });
        let asks = (self.told)(Said::NoAnswer) == Some(Answer::Asks);
        if asks && may_ask && self.wants_to_ask() {
            self.state = State::Waits(None);
        } else {
            self.finishes(true);
        }
    }

    /// Nothing is open any more between the session and this program.
    fn finishes(&mut self, well: bool) {
        let before = std::mem::replace(&mut self.state, State::Quiet);
        if before == State::Asks {
            self.has_asked(false);
        }
        if before != State::Quiet {
            self.is_ready(well);
        }
    }

    fn leaves(&mut self) {
        self.finishes(true);
        self.close();
    }

    /// Nobody is there any more to talk to.
    fn is_over(&mut self) {
        tracing::warn!("the session does not answer any more");
        if std::mem::replace(&mut self.state, State::Quiet) != State::Quiet {
            (self.told)(Said::GoesOn);
        }
    }

    fn wants_to_ask(&self) -> bool {
        const ANYTHING: c_int = 1;
        let data = (&raw const *self.heard).cast_mut().cast();
        // SAFETY: as in `begin`.
        unsafe { (self.library.want)(self.connection, ANYTHING, turn, data) != 0 }
    }

    fn has_asked(&self, stop: bool) {
        // SAFETY: the connection is open.
        unsafe { (self.library.asked)(self.connection, c_int::from(stop)) };
    }

    fn is_ready(&self, well: bool) {
        // SAFETY: the connection is open.
        unsafe { (self.library.ready)(self.connection, c_int::from(well)) };
    }

    fn close(&self) {
        // SAFETY: the connection is open, and nobody uses it after this.
        unsafe { (self.library.close)(self.connection, 0, null_mut()) };
    }
}

fn user_name() -> Option<CString> {
    let (mut text, mut found) = ([0; 4096], null_mut());
    // SAFETY: the entry and its texts have room here, and are read before that is gone. (Nothing
    // but numbers and pointers is in it.)
    unsafe {
        let mut entry: libc::passwd = std::mem::zeroed();
        let user = libc::getuid();
        libc::getpwuid_r(user, &mut entry, text.as_mut_ptr(), text.len(), &mut found);
        (!found.is_null()).then(|| CStr::from_ptr(entry.pw_name).to_owned())
    }
}

/// `SmcConn` and `IceConn`.
type Connection = *mut c_void;
type Ice = *mut c_void;

type OnSave = unsafe extern "C" fn(Connection, *mut c_void, c_int, c_int, c_int, c_int);
type OnOther = unsafe extern "C" fn(Connection, *mut c_void);
type OnError = unsafe extern "C" fn(Connection, c_int, c_int, c_ulong, c_int, c_int, *mut c_void);
type OnEnd = unsafe extern "C" fn(Ice);

/// `SmcCallbacks`.
#[repr(C)]
struct Callbacks {
    save: (OnSave, *mut c_void),
    die: (OnOther, *mut c_void),
    complete: (OnOther, *mut c_void),
    cancelled: (OnOther, *mut c_void),
}

/// `SmPropValue`.
#[repr(C)]
struct Value {
    length: c_int,
    value: *mut c_void,
}

/// `SmProp`.
#[repr(C)]
struct Property {
    name: *mut c_char,
    kind: *mut c_char,
    count: c_int,
    values: *mut Value,
}

/// Notes `what` for [`Talk::goes_on`]. (The library calls these while it reads.)
///
/// # Safety
/// `data` is the list [`Talk::begin`] gave the library.
unsafe fn note(data: *mut c_void, what: Heard) {
    // SAFETY: it lives as long as the connection, and only this thread has it.
    let heard = unsafe { &*data.cast::<HeardAll>() };
    heard.borrow_mut().push(what);
}

unsafe extern "C" fn save(
    _: Connection,
    data: *mut c_void,
    _what: c_int,
    ends: c_int,
    asking: c_int,
    fast: c_int,
) {
    const ANYTHING: c_int = 2;
    let may_ask = asking == ANYTHING && fast == 0;
    let ends = ends != 0;
    // SAFETY: the data given with it.
    unsafe { note(data, Heard::Save { ends, may_ask }) }
}

unsafe extern "C" fn turn(_: Connection, data: *mut c_void) {
    // SAFETY: the data given with it.
    unsafe { note(data, Heard::Turn) }
}

unsafe extern "C" fn die(_: Connection, data: *mut c_void) {
    // SAFETY: the data given with it.
    unsafe { note(data, Heard::Die) }
}

unsafe extern "C" fn cancelled(_: Connection, data: *mut c_void) {
    // SAFETY: the data given with it.
    unsafe { note(data, Heard::GoesOn) }
}

unsafe extern "C" fn complete(_: Connection, _: *mut c_void) {}

unsafe extern "C" fn ended(_: Ice) {}

unsafe extern "C" fn error(
    _: Connection,
    _: c_int,
    message: c_int,
    _: c_ulong,
    class: c_int,
    severity: c_int,
    _: *mut c_void,
) {
    tracing::warn!("the session refuses {message}: error {class:#x}, severity {severity}");
}

/// # Safety
/// `F` is the type of the function at `found`.
unsafe fn as_function<F: Copy>(found: *mut c_void) -> F {
    const { assert!(size_of::<F>() == size_of::<*mut c_void>()) };
    // SAFETY: as the caller says. Both are pointers.
    unsafe { std::mem::transmute_copy(&found) }
}

/// The functions of `libSM` and `libICE` that are needed.
struct Library {
    open: unsafe extern "C" fn(
        *mut c_char,
        *mut c_void,
        c_int,
        c_int,
        c_ulong,
        *mut Callbacks,
        *const c_char,
        *mut *mut c_char,
        c_int,
        *mut c_char,
    ) -> Connection,
    close: unsafe extern "C" fn(Connection, c_int, *mut *mut c_char) -> c_int,
    set: unsafe extern "C" fn(Connection, c_int, *mut *mut Property),
    want: unsafe extern "C" fn(Connection, c_int, OnOther, *mut c_void) -> c_int,
    asked: unsafe extern "C" fn(Connection, c_int),
    ready: unsafe extern "C" fn(Connection, c_int),
    on_error: unsafe extern "C" fn(OnError) -> Option<OnError>,
    ice: unsafe extern "C" fn(Connection) -> Ice,
    number: unsafe extern "C" fn(Ice) -> c_int,
    process: unsafe extern "C" fn(Ice, *mut c_void, *mut c_int) -> c_int,
    ice_on_error: unsafe extern "C" fn(OnError) -> Option<OnError>,
    ice_on_end: unsafe extern "C" fn(OnEnd) -> Option<OnEnd>,
}

impl Library {
    /// `Err`: what is missing. (They stay loaded.)
    fn load() -> Result<Self, String> {
        let open = |name: &CStr| {
            // SAFETY: the system's own libraries.
            let library = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_NOW) };
            match library.is_null() {
                true => Err(format!("no {}", name.to_string_lossy())),
                false => Ok(library),
            }
        };
        let (sm, ice) = (open(c"libSM.so.6")?, open(c"libICE.so.6")?);
        let find = |library, name: &CStr| {
            // SAFETY: a library that is open, and a name that ends.
            let found = unsafe { libc::dlsym(library, name.as_ptr()) };
            match found.is_null() {
                true => Err(format!("no {}", name.to_string_lossy())),
                false => Ok(found),
            }
        };
        macro_rules! function {
            ($library:ident, $name:literal) => {
                // SAFETY: the function of this name has the type of its field (SMlib.h, ICElib.h).
                unsafe { as_function(find($library, $name)?) }
            };
        }
        Ok(Library {
            open: function!(sm, c"SmcOpenConnection"),
            close: function!(sm, c"SmcCloseConnection"),
            set: function!(sm, c"SmcSetProperties"),
            want: function!(sm, c"SmcInteractRequest"),
            asked: function!(sm, c"SmcInteractDone"),
            ready: function!(sm, c"SmcSaveYourselfDone"),
            on_error: function!(sm, c"SmcSetErrorHandler"),
            ice: function!(sm, c"SmcGetIceConnection"),
            number: function!(ice, c"IceConnectionNumber"),
            process: function!(ice, c"IceProcessMessages"),
            ice_on_error: function!(ice, c"IceSetErrorHandler"),
            ice_on_end: function!(ice, c"IceSetIOErrorHandler"),
        })
    }
}

#[cfg(test)]
mod tests;
