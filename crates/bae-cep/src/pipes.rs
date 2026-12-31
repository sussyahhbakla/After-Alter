//! Named pipes for Node's `net` on Windows (`net.connect("\\\\.\\pipe\\name")`): what a socket
//! file is on a Mac. Overlapped, for a page reads and writes at the same time, which a plain
//! handle does only one after the other.

use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_NO_DATA,
    ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED,
    GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FlushFileBuffers,
    OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
    WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};

/// How long a write or a free pipe is waited for, in milliseconds: as with TCP.
const PATIENCE: u32 = 5000;

/// Whether `name` is a pipe of this computer. (One of another computer is not opened.)
pub fn is_name(name: &str) -> bool {
    let name = name.replace('/', "\\").to_ascii_lowercase();
    ["\\\\.\\pipe\\", "\\\\?\\pipe\\"]
        .iter()
        .any(|start| name.len() > start.len() && name.starts_with(start))
}

fn wide(name: &str) -> Vec<u16> {
    std::ffi::OsStr::new(name)
        .encode_wide()
        .chain([0])
        .collect()
}

fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a valid handle nobody else owns.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Something that goes on while the caller waits: its event, and what the system writes to.
/// (On the heap: it stays where it is.)
struct Going {
    event: OwnedHandle,
    state: Box<OVERLAPPED>,
}

// SAFETY: the pointers in it are the system's, and it is used by one thread at a time.
unsafe impl Send for Going {}

/// An event of its own, reset by hand, without a name.
fn event() -> io::Result<OwnedHandle> {
    // SAFETY: no pointers but null ones.
    owned(unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) })
}

impl Going {
    fn new() -> io::Result<Self> {
        let event = event()?;
        // SAFETY: all zeros is what an OVERLAPPED begins as.
        let mut state: Box<OVERLAPPED> = Box::new(unsafe { std::mem::zeroed() });
        state.hEvent = event.as_raw_handle();
        Ok(Self { event, state })
    }

    fn done(&self, wait: u32) -> bool {
        // SAFETY: a live event.
        unsafe { WaitForSingleObject(self.event.as_raw_handle(), wait) == WAIT_OBJECT_0 }
    }

    /// Whether it has ended within `wait` milliseconds, and before `stopped` was set.
    fn done_before(&self, stopped: &OwnedHandle, wait: u32) -> bool {
        let events = [self.event.as_raw_handle(), stopped.as_raw_handle()];
        // SAFETY: two live events.
        unsafe { WaitForMultipleObjects(2, events.as_ptr(), 0, wait) == WAIT_OBJECT_0 }
    }

    /// How much was moved once it has ended; `wait` milliseconds at most and until `stopped`, then
    /// it is called off.
    fn end(
        self,
        pipe: &OwnedHandle,
        started: bool,
        wait: u32,
        stopped: Option<&OwnedHandle>,
    ) -> io::Result<usize> {
        let error = io::Error::last_os_error();
        if !started && error.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
            return Err(error);
        }
        let late = !started
            && !match stopped {
                Some(stopped) => self.done_before(stopped, wait),
                None => self.done(wait),
            };
        let mut moved = 0;
        // SAFETY: the pipe and the OVERLAPPED of this operation; it has ended when this returns,
        // so nothing is written to `state` or the caller's buffer after that.
        let ok = unsafe {
            if late {
                CancelIoEx(pipe.as_raw_handle(), &*self.state);
            }
            GetOverlappedResult(pipe.as_raw_handle(), &*self.state, &mut moved, 1)
        };
        match ok {
            0 if late => Err(io::ErrorKind::TimedOut.into()),
            0 => Err(io::Error::last_os_error()),
            _ => Ok(moved as usize),
        }
    }
}

/// One end of a connection, and an event that is set once nobody is to wait here any more. (Only
/// to call off what goes on would miss a read that begins a moment later: it would wait for ever.)
pub struct Pipe(OwnedHandle, OwnedHandle);

impl Pipe {
    fn new(handle: OwnedHandle) -> io::Result<Self> {
        Ok(Self(handle, event()?))
    }

    pub fn connect(name: &str) -> io::Result<Self> {
        let name = wide(name);
        loop {
            // SAFETY: a NUL-terminated name; who listens may not act as this user.
            let opened = owned(unsafe {
                CreateFileW(
                    name.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    std::ptr::null_mut(),
                )
            });
            match opened {
                // All its instances are taken just now.
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                    // SAFETY: the same name.
                    if unsafe { WaitNamedPipeW(name.as_ptr(), PATIENCE) } == 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
                opened => return opened.and_then(Self::new),
            }
        }
    }

    pub fn read(&self, into: &mut [u8]) -> io::Result<usize> {
        let mut going = Going::new()?;
        // SAFETY: `into` lives until `end` returns, when the system is done with it.
        let started = unsafe {
            ReadFile(
                self.0.as_raw_handle(),
                into.as_mut_ptr(),
                into.len() as u32,
                std::ptr::null_mut(),
                &mut *going.state,
            )
        } != 0;
        let ended = [
            ERROR_BROKEN_PIPE,
            ERROR_OPERATION_ABORTED,
            ERROR_PIPE_NOT_CONNECTED,
            ERROR_NO_DATA,
        ];
        match going.end(&self.0, started, INFINITE, Some(&self.1)) {
            // The other end is gone, or this one was closed: nothing more comes.
            Err(e)
                if ended
                    .iter()
                    .any(|code| e.raw_os_error() == Some(*code as i32)) =>
            {
                Ok(0)
            }
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(0),
            result => result,
        }
    }

    pub fn write_all(&self, mut bytes: &[u8]) -> io::Result<()> {
        while !bytes.is_empty() {
            let mut going = Going::new()?;
            // SAFETY: `bytes` lives until `end` returns.
            let started = unsafe {
                WriteFile(
                    self.0.as_raw_handle(),
                    bytes.as_ptr(),
                    bytes.len().min(1 << 20) as u32,
                    std::ptr::null_mut(),
                    &mut *going.state,
                )
            } != 0;
            match going.end(&self.0, started, PATIENCE, Some(&self.1))? {
                0 => return Err(io::ErrorKind::BrokenPipe.into()),
                n => bytes = &bytes[n..],
            }
        }
        Ok(())
    }

    /// A pipe has no half that ends: once what was written is read, reading ends too, and the
    /// handle closes with the last who has it (as libuv does it).
    pub fn end(&self) {
        // SAFETY: a live handle.
        unsafe { FlushFileBuffers(self.0.as_raw_handle()) };
        self.stop();
    }

    /// Whoever waits here waits no more, nor does who comes later.
    pub fn stop(&self) {
        // SAFETY: a live event.
        unsafe { SetEvent(self.1.as_raw_handle()) };
    }
}

/// A pipe others connect to.
pub struct Listener {
    name: Vec<u16>,
    /// The instance the next one gets, and its waiting once [`Self::accept`] has begun it.
    next: Mutex<Option<(OwnedHandle, Option<Going>)>>,
}

impl Listener {
    pub fn bind(name: &str) -> io::Result<Self> {
        let name = wide(name);
        let first = instance(&name, true).map_err(|e| match e.raw_os_error() {
            // (Somebody else has the name.)
            Some(code) if code == ERROR_ACCESS_DENIED as i32 => io::ErrorKind::AddrInUse.into(),
            _ => e,
        })?;
        Ok(Self {
            name,
            next: Mutex::new(Some((first, None))),
        })
    }

    /// Who has connected; `WouldBlock` while nobody has. To be asked by a thread that stays: what
    /// one has begun Windows calls off when that one ends.
    pub fn accept(&self) -> io::Result<Pipe> {
        let mut next = self.next.lock().unwrap();
        let (pipe, waiting) = match next.take() {
            Some(next) => next,
            None => (instance(&self.name, false)?, None),
        };
        let going = match waiting {
            Some(going) => going,
            None => wait_for_somebody(&pipe)?,
        };
        if !going.done(0) {
            *next = Some((pipe, Some(going)));
            return Err(io::ErrorKind::WouldBlock.into());
        }
        // (One that cannot be made now is tried again when the next one is asked for.)
        *next = instance(&self.name, false).ok().map(|pipe| (pipe, None));
        match going.end(&pipe, true, 0, None) {
            Ok(_) => Pipe::new(pipe),
            // (Gone again at once: there is somebody to hear of when the next one comes.)
            Err(_) => Err(io::ErrorKind::WouldBlock.into()),
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some((pipe, Some(going))) = self.next.get_mut().unwrap().take()
            && !going.done(0)
        {
            // SAFETY: the handle and the OVERLAPPED of the waiting, which has ended before both go.
            unsafe { CancelIoEx(pipe.as_raw_handle(), &*going.state) };
            let _ = going.end(&pipe, true, 0, None);
        }
    }
}

/// A new instance of the pipe `name`. The default security: this user, and nobody from another
/// computer.
fn instance(name: &[u16], first: bool) -> io::Result<OwnedHandle> {
    let only = if first {
        FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        0
    };
    // SAFETY: a NUL-terminated name.
    owned(unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | only,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            65536,
            65536,
            0,
            std::ptr::null(),
        )
    })
}

/// Begins to wait until somebody connects to this instance.
fn wait_for_somebody(pipe: &OwnedHandle) -> io::Result<Going> {
    let mut going = Going::new()?;
    // SAFETY: a live handle and an OVERLAPPED that stays where it is.
    let connected = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), &mut *going.state) } != 0;
    let error = io::Error::last_os_error().raw_os_error();
    if !connected && error == Some(ERROR_PIPE_CONNECTED as i32) {
        // Somebody was faster than this call: nothing sets the event then.
        // SAFETY: a live event.
        unsafe { SetEvent(going.event.as_raw_handle()) };
        going.state.Internal = 0;
    } else if !connected && error != Some(ERROR_IO_PENDING as i32) {
        return Err(io::Error::from_raw_os_error(error.unwrap_or_default()));
    }
    Ok(going)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    /// Closed just as a read begins, before it or after: it ends every time, and with it the
    /// other end.
    #[test]
    fn a_read_ends_when_its_pipe_is_closed_at_that_moment() {
        let name = format!("\\\\.\\pipe\\bae-pipe-test-{}", std::process::id());
        let listener = Listener::bind(&name).unwrap();
        for round in 0..200 {
            let here = Arc::new(Pipe::connect(&name).unwrap());
            let there = loop {
                match listener.accept() {
                    Ok(pipe) => break pipe,
                    Err(_) => std::thread::yield_now(),
                }
            };
            let (tell, told) = mpsc::channel();
            let reader = here.clone();
            std::thread::spawn(move || {
                let read = reader.read(&mut [0; 16]);
                drop(reader);
                tell.send(read.map_err(|e| e.kind())).unwrap();
            });
            if round % 3 == 0 {
                std::thread::sleep(Duration::from_micros(round * 5));
            }
            here.stop();
            drop(here);
            assert_eq!(
                told.recv_timeout(Duration::from_secs(5)),
                Ok(Ok(0)),
                "{round}"
            );
            assert_eq!(there.read(&mut [0; 16]).unwrap(), 0, "{round}");
        }
    }
}
