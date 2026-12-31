//! What winit leaves out on X11, asked of the X server over a connection of BAE's own. A server
//! that is gone, refuses, or does not answer in time gives no answer and the caller does without:
//! nothing here ends BAE or holds it up for long. (On Wayland there is never an answer.)

use std::cell::Cell;
use std::io;
use std::os::fd::AsRawFd as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};
use winit::window::Window;
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::cookie::Cookie;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConnectionExt as _, EventMask,
    GetPropertyReply, KeyButMask, PropMode, StackMode, Window as Number,
};
use x11rb::reexports::x11rb_protocol::{parse_display::parse_display, xauth::get_auth};
use x11rb::rust_connection::{DefaultStream, PollMode, RustConnection, Stream};
use x11rb::utils::RawFdContainer;
use x11rb::wrapper::ConnectionExt as _;

/// How long the first answer may take: XWayland may only start now.
const FIRST_ANSWER_WITHIN: Duration = Duration::from_secs(10);
/// And each one after it, for which the window waits. One that comes at all is there in less than
/// a thousandth.
const ANSWER_WITHIN: Duration = Duration::from_millis(250);
/// Without one the server is left alone for this long.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5);

/// What winit takes for granted: it ends BAE where one is missing.
const EXTENSIONS: [&str; 3] = ["RANDR", "XInputExtension", "XKEYBOARD"];

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _KDE_NET_WM_COLOR_SCHEME,
        _MOTIF_WM_HINTS,
        _NET_FRAME_EXTENTS,
        _NET_RESTACK_WINDOW,
        _NET_WM_ICON,
        _NET_WM_STATE,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_SKIP_TASKBAR,
        // Of the desktop as a whole and where a window is on it.
        _NET_CURRENT_DESKTOP,
        _NET_MOVERESIZE_WINDOW,
        _NET_SUPPORTED,
        _NET_WM_DESKTOP,
        _NET_WORKAREA,
    }
}

struct Server {
    connection: RustConnection<InTime>,
    root: Number,
    atoms: Atoms,
    is_xwayland: bool,
}

enum State {
    Unasked,
    Connected(Box<Server>),
    Silent { until: Instant },
}

static STATE: Mutex<State> = Mutex::new(State::Unasked);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Found {
    /// BAE's windows can go through it.
    Works,
    Nothing,
    /// It takes the connection and does not answer, or is out of reach.
    Silent,
}

/// Looks for the X server.
pub(super) fn connect() -> Found {
    let asked = Instant::now();
    match Server::reached(FIRST_ANSWER_WITHIN) {
        Ok(server) => {
            *STATE.lock().unwrap_or_else(|e| e.into_inner()) = State::Connected(Box::new(server));
            Found::Works
        }
        Err(error) => {
            tracing::info!("no X server: {error:#}");
            match asked.elapsed() < FIRST_ANSWER_WITHIN {
                true => Found::Nothing,
                false => Found::Silent,
            }
        }
    }
}

/// Whether the X server is a Wayland desktop's.
pub(super) fn is_xwayland() -> bool {
    match &*STATE.lock().unwrap_or_else(|e| e.into_inner()) {
        State::Connected(server) => server.is_xwayland,
        _ => false,
    }
}

impl Server {
    /// On a thread, as one on another computer can be out of reach for minutes.
    fn reached(within: Duration) -> anyhow::Result<Self> {
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("x11".to_owned())
            .spawn(move || drop(tell.send(Self::connect(within))))?;
        told.recv_timeout(within)?
    }

    fn connect(within: Duration) -> anyhow::Result<Self> {
        let display = parse_display(None)?;
        let mut failed = anyhow::anyhow!("nobody listens");
        for address in display.connect_instruction() {
            let (stream, (family, peer)) = match DefaultStream::connect(&address) {
                Ok(connected) => connected,
                Err(error) => {
                    failed = error.into();
                    continue;
                }
            };
            let (name, data) = (get_auth(family, &peer, display.display).ok())
                .flatten()
                .unwrap_or_default();
            let stream = InTime {
                stream,
                within: Cell::new(within),
            };
            let screen = usize::from(display.screen);
            let connection =
                RustConnection::connect_to_stream_with_auth_info(stream, screen, name, data)?;
            for extension in EXTENSIONS {
                if connection.extension_information(extension)?.is_none() {
                    anyhow::bail!("it has no {extension}");
                }
            }
            let atoms = Atoms::new(&connection)?.reply()?;
            connection.stream().within.set(ANSWER_WITHIN);
            return Ok(Server {
                is_xwayland: connection.extension_information("XWAYLAND")?.is_some(),
                // (There is such a screen: it looked.)
                root: connection.setup().roots[screen].root,
                atoms,
                connection,
            });
        }
        Err(failed)
    }
}

/// Where the pointer is on the desktop, in its pixels, and whether the left button is down.
pub(super) fn pointer() -> Option<(i16, i16, bool)> {
    ask(|server| {
        let at = server.connection.query_pointer(server.root)?.reply()?;
        Ok((at.root_x, at.root_y, at.mask.contains(KeyButMask::BUTTON1)))
    })
}

/// The same in `window`, also beyond its edges or under another one.
pub(super) fn pointer_in(window: &Window) -> Option<PhysicalPosition<f64>> {
    let window = number(window)?;
    ask(|server| {
        let at = server.connection.query_pointer(window)?.reply()?;
        Ok(PhysicalPosition::new(at.win_x.into(), at.win_y.into()))
    })
}

/// How far the frame of `window` reaches around its content: to the left, to the right, above it
/// (the title bar) and below, in pixels. Only where the window manager draws it without a window
/// of its own around this one, as KWin 6 does: winit takes that for no frame most of the time
/// (not while a menu lies over the corner), so count from the content there.
pub(super) fn frame(window: &Window) -> Option<[u16; 4]> {
    let window = number(window)?;
    ask(|server| {
        let (connection, extents) = (&server.connection, server.atoms._NET_FRAME_EXTENTS);
        let around = connection.query_tree(window)?;
        let frame = connection.get_property(false, window, extents, AtomEnum::CARDINAL, 0, 4)?;
        let (around, frame) = (around.reply()?, frame.reply()?);
        let sides = frame.value32().filter(|_| around.parent == server.root);
        let sides = sides.into_iter().flatten().map(|side| side as u16);
        Ok(sides.collect::<Vec<_>>().try_into().ok())
    })?
}

/// The corner of `window` with its frame, where it is to be put again.
pub(super) fn corner(window: &Window) -> Option<PhysicalPosition<i32>> {
    let Some([left, _, above, _]) = frame(window) else {
        return window.outer_position().ok();
    };
    let content = window.inner_position().ok()?;
    Some(PhysicalPosition::new(
        content.x - i32::from(left),
        content.y - i32::from(above),
    ))
}

/// Has `window`, not shown yet, belong to `owner` as Windows has it with an owned tool window:
/// above it, minimised and back with it, not in the task bar, with no button that minimises it.
/// (Nor one that maximises it, where the window manager heeds that: KWin and Openbox do not.)
pub(super) fn belong(window: &Window, owner: &Window) {
    const FUNCTIONS_AND_DECORATIONS: u32 = 1 | 2;
    const RESIZE_MOVE_CLOSE: u32 = 2 | 4 | 32;
    const DECORATED: u32 = 1;
    let (Some(window), Some(owner)) = (number(window), number(owner)) else {
        return;
    };
    ask(|server| {
        let atoms = &server.atoms;
        let hints = atoms._MOTIF_WM_HINTS;
        let buttons = [
            FUNCTIONS_AND_DECORATIONS,
            RESIZE_MOVE_CLOSE,
            DECORATED,
            0,
            0,
        ];
        server.set(
            window,
            AtomEnum::WM_TRANSIENT_FOR,
            AtomEnum::WINDOW,
            &[owner],
        )?;
        server.set(window, hints, hints, &buttons)?;
        server.set_state(window, &[atoms._NET_WM_STATE_SKIP_TASKBAR])
    });
}

/// Whether `window` is on a virtual desktop that is not shown.
pub(super) fn is_elsewhere(window: &Window) -> bool {
    const ON_ALL: u32 = u32::MAX;
    let Some(window) = number(window) else {
        return false;
    };
    let desktops = ask(|server| {
        let own = server.numbers(window, server.atoms._NET_WM_DESKTOP, 0, 1)?;
        let shown = server.numbers(server.root, server.atoms._NET_CURRENT_DESKTOP, 0, 1)?;
        Ok((first(&own.reply()?), first(&shown.reply()?)))
    });
    let Some((Some(own), Some(shown))) = desktops else {
        return false;
    };
    own != shown && own != ON_ALL
}

/// Has `window`, which belongs to `owner` ([`belong`]), lie behind that one, until [`lay_over`].
pub(super) fn lay_behind(window: &Window, owner: &Window) {
    let (Some(window), Some(owner)) = (number(window), number(owner)) else {
        return;
    };
    ask(|server| {
        let of = AtomEnum::WM_TRANSIENT_FOR.into();
        server.connection.delete_property(window, of)?.check()?;
        server.restack(window, StackMode::BELOW, owner)
    });
}

/// Has `window` lie in front of its `owner` again, over `under`: that one or another window of it.
pub(super) fn lay_over(window: &Window, owner: &Window, under: &Window) {
    let (Some(window), Some(owner), Some(under)) = (number(window), number(owner), number(under))
    else {
        return;
    };
    ask(|server| {
        let of = AtomEnum::WM_TRANSIENT_FOR;
        server.set(window, of, AtomEnum::WINDOW, &[owner])?;
        server.restack(window, StackMode::ABOVE, under)
    });
}

/// Has `window`, not shown yet, come maximised.
pub(super) fn maximize(window: &Window) {
    let Some(window) = number(window) else { return };
    ask(|server| {
        let atoms = &server.atoms;
        let both = [
            atoms._NET_WM_STATE_MAXIMIZED_HORZ,
            atoms._NET_WM_STATE_MAXIMIZED_VERT,
        ];
        server.set_state(window, &both)
    });
}

/// Moves `window`, with its frame, as the user does it, who drags it by its tab: KWin keeps a
/// window that a program moves within its screen. Only as far as enough of the title bar can be
/// seen to take it by, which the task bar may hide. Whether the window manager does so.
pub(super) fn carry(window: &Window, to: PhysicalPosition<i32>) -> bool {
    // Its upper left corner is told, and nothing of its size, by the user.
    const HOW: u32 = 1 | 1 << 8 | 1 << 9 | 2 << 12;
    let (size, scale) = (window.outer_size(), window.scale_factor());
    let Some(window) = number(window) else {
        return false;
    };
    let carried = ask(|server| {
        let atoms = &server.atoms;
        let known = server.connection.get_property(
            false,
            server.root,
            atoms._NET_SUPPORTED,
            AtomEnum::ATOM,
            0,
            1024,
        )?;
        let shown = server.numbers(server.root, atoms._NET_CURRENT_DESKTOP, 0, 1)?;
        let areas = server.numbers(server.root, atoms._NET_WORKAREA, 0, 4 * 64)?;
        let (known, shown, areas) = (known.reply()?, shown.reply()?, areas.reply()?);
        let message = atoms._NET_MOVERESIZE_WINDOW;
        if !known.value32().into_iter().flatten().any(|m| m == message) {
            return Ok(false);
        }
        // (Four for each virtual desktop.)
        let areas: Vec<u32> = areas.value32().into_iter().flatten().collect();
        let shown = first(&shown).unwrap_or_default() as usize;
        let mut corner = [to.x, to.y];
        if let Some(area) = areas.as_chunks::<4>().0.get(shown) {
            corner = within_reach(corner, size.width, scale, *area);
        }
        let [x, y] = corner.map(|side| side as u32);
        server.tell_manager(window, message, [HOW, x, y, 0, 0])?;
        Ok(true)
    });
    carried == Some(true)
}

/// `corner` of a window `width` wide, or the nearest place for it that has a bit of the title bar
/// in the `area` (its corner and its size) beside the task bar.
fn within_reach(corner: [i32; 2], width: u32, scale: f64, area: [u32; 4]) -> [i32; 2] {
    let [wide, high] = [60.0, 30.0].map(|points: f64| (points * scale) as i64);
    let [left, top, area_wide, area_high] = area.map(i64::from);
    let [x, y] = corner.map(i64::from);
    let nearest = [
        (x.min(left + area_wide - wide)).max(left + wide - i64::from(width)),
        y.min(top + area_high - high).max(top),
    ];
    nearest.map(|side| side as i32)
}

/// Has KDE draw the title bar of `window` in the colours of the file `scheme`, without one in the
/// desktop's own.
pub(super) fn color_title(window: &Window, scheme: Option<&Path>) {
    let Some(window) = number(window) else { return };
    ask(|server| {
        let (connection, property) = (&server.connection, server.atoms._KDE_NET_WM_COLOR_SCHEME);
        let told = match scheme.map(|file| file.as_os_str().as_bytes()) {
            Some(file) => {
                let (replace, text) = (PropMode::REPLACE, AtomEnum::STRING);
                connection.change_property8(replace, window, property, text, file)?
            }
            None => connection.delete_property(window, property)?,
        };
        told.check()
    });
}

/// Has `window`, not shown yet, come in `color`: a menu would be black until its first picture is
/// there.
pub(super) fn fill(window: &Window, color: egui::Color32) {
    let Some(window) = number(window) else { return };
    let [red, green, blue, _] = color.to_array();
    let pixel = u32::from_be_bytes([0, red, green, blue]);
    let filled = ChangeWindowAttributesAux::new().background_pixel(pixel);
    ask(|server| {
        (server
            .connection
            .change_window_attributes(window, &filled)?)
        .check()
    });
}

/// Gives `window` BAE's icon: for its title bar, and wherever its entry in the menu of programs,
/// which has one too, is not looked at or not installed.
pub(super) fn set_icon(window: &Window) {
    let (Some(window), Some(icon)) = (number(window), icon()) else {
        return;
    };
    ask(|server| server.set(window, server.atoms._NET_WM_ICON, AtomEnum::CARDINAL, &icon));
}

/// BAE's icon in every size of the one for Windows, one after the other: its width, its height
/// and its pixels, ARGB.
fn icon() -> Option<Vec<u32>> {
    // Six bytes, then sixteen about each picture: the last eight are its length and its place.
    const FILE: &[u8] = include_bytes!("../../../../assets/icons/app/bae.ico");
    let mut all = Vec::new();
    let (about, _) = FILE.get(6..)?.as_chunks::<16>();
    for about in about.iter().take(usize::from(FILE[4])) {
        let number = |at: usize| {
            about[at..at + 4]
                .iter()
                .rev()
                .fold(0, |n, b| n << 8 | usize::from(*b))
        };
        let picture = FILE.get(number(12)..)?.get(..number(8))?;
        let mut reader = png::Decoder::new(io::Cursor::new(picture))
            .read_info()
            .ok()?;
        let mut rgba = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut rgba).ok()?;
        all.extend([frame.width, frame.height]);
        let (pixels, _) = rgba.as_chunks();
        all.extend((pixels.iter()).map(|[r, g, b, a]| u32::from_be_bytes([*a, *r, *g, *b])));
    }
    Some(all)
}

fn number(window: &Window) -> Option<Number> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => handle.window.try_into().ok(),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

impl Server {
    /// Sets a property and waits until the server has it: winit shows the window over another
    /// connection, and the window manager reads this one then.
    fn set(
        &self,
        window: Number,
        property: impl Into<Atom>,
        type_: impl Into<Atom>,
        value: &[u32],
    ) -> Result<(), ReplyError> {
        let replace = PropMode::REPLACE;
        (self
            .connection
            .change_property32(replace, window, property, type_, value)?)
        .check()
    }

    fn set_state(&self, window: Number, states: &[Atom]) -> Result<(), ReplyError> {
        self.set(window, self.atoms._NET_WM_STATE, AtomEnum::ATOM, states)
    }

    /// Asks for a property that is a list of numbers.
    fn numbers(
        &self,
        window: Number,
        property: Atom,
        from: u32,
        count: u32,
    ) -> Result<Cookie<'_, RustConnection<InTime>, GetPropertyReply>, ConnectionError> {
        let numbers = AtomEnum::CARDINAL;
        (self.connection).get_property(false, window, property, numbers, from, count)
    }

    /// Asks the window manager to have `window` lie on that `side` of `other`.
    fn restack(&self, window: Number, side: StackMode, other: Number) -> Result<(), ReplyError> {
        // (As if the user asked: Openbox does not heed the program's own wish.)
        const SOURCE: u32 = 2;
        let data = [SOURCE, other, side.into(), 0, 0];
        self.tell_manager(window, self.atoms._NET_RESTACK_WINDOW, data)
    }

    fn tell_manager(
        &self,
        window: Number,
        message: Atom,
        data: [u32; 5],
    ) -> Result<(), ReplyError> {
        let message = ClientMessageEvent::new(32, window, message, data);
        let manager = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        (self
            .connection
            .send_event(false, self.root, manager, message)?)
        .check()
    }
}

fn first(numbers: &GetPropertyReply) -> Option<u32> {
    numbers.value32()?.next()
}

/// What `question` gets as an answer.
fn ask<T>(question: impl FnOnce(&Server) -> Result<T, ReplyError>) -> Option<T> {
    if !super::window_system::is_x11() {
        return None;
    }
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    match &*state {
        State::Connected(_) => {}
        State::Silent { until } if Instant::now() < *until => return None,
        State::Unasked | State::Silent { .. } => match Server::reached(ANSWER_WITHIN) {
            Ok(server) => *state = State::Connected(Box::new(server)),
            Err(error) => {
                silent(&mut state, &error);
                return None;
            }
        },
    }
    let State::Connected(server) = &*state else {
        return None;
    };
    match question(server) {
        Ok(answer) => Some(answer),
        // (A window that has just closed, for one.)
        Err(ReplyError::X11Error(error)) => {
            tracing::debug!("the X server refuses: {error:?}");
            None
        }
        // What is still to come would be taken for the next answer.
        Err(ReplyError::ConnectionError(error)) => {
            silent(&mut state, &error);
            None
        }
    }
}

fn silent(state: &mut State, why: &dyn std::fmt::Display) {
    tracing::warn!("no answer from the X server: {why}");
    *state = State::Silent {
        until: Instant::now() + ASK_AGAIN_AFTER,
    };
}

/// A connection that waits for the server only so long.
struct InTime {
    stream: DefaultStream,
    within: Cell<Duration>,
}

impl Stream for InTime {
    fn poll(&self, mode: PollMode) -> io::Result<()> {
        let mut events = 0;
        if mode.readable() {
            events |= libc::POLLIN;
        }
        if mode.writable() {
            events |= libc::POLLOUT;
        }
        let mut asked = libc::pollfd {
            fd: self.stream.as_raw_fd(),
            events,
            revents: 0,
        };
        let until = Instant::now() + self.within.get();
        loop {
            let left = until.saturating_duration_since(Instant::now());
            // SAFETY: one entry, of a file that is open as long as `self`.
            match unsafe { libc::poll(&mut asked, 1, left.as_millis() as libc::c_int) } {
                0 => return Err(io::ErrorKind::TimedOut.into()),
                1.. => return Ok(()),
                _ => {
                    let error = io::Error::last_os_error();
                    if error.kind() != io::ErrorKind::Interrupted {
                        return Err(error);
                    }
                }
            }
        }
    }

    fn read(&self, buf: &mut [u8], fds: &mut Vec<RawFdContainer>) -> io::Result<usize> {
        self.stream.read(buf, fds)
    }

    fn write(&self, buf: &[u8], fds: &mut Vec<RawFdContainer>) -> io::Result<usize> {
        self.stream.write(buf, fds)
    }

    fn write_vectored(
        &self,
        bufs: &[io::IoSlice<'_>],
        fds: &mut Vec<RawFdContainer>,
    ) -> io::Result<usize> {
        self.stream.write_vectored(bufs, fds)
    }
}

#[cfg(test)]
mod tests {
    /// One let go over the task bar could not be taken again.
    #[test]
    fn a_window_goes_no_further_than_it_can_be_taken_from() {
        // A task bar of 44 pixels below.
        let beside = |at: [i32; 2]| super::within_reach(at, 400, 1.0, [0, 0, 1920, 1036]);
        for free in [[200, 300], [-300, 0], [1800, 1000]] {
            assert_eq!(beside(free), free, "over the edge is as well");
        }
        assert_eq!(beside([200, 1040]), [200, 1006]);
        assert_eq!(beside([-390, -20]), [-340, 0]);
        assert_eq!(beside([1900, 500]), [1860, 500]);
        // The second screen, at 150 %.
        let second = super::within_reach([1000, 1079], 400, 1.5, [1920, 0, 1920, 1080]);
        assert_eq!(second, [1610, 1035]);
        // Whatever the window manager says.
        for area in [[0; 4], [u32::MAX; 4]] {
            super::within_reach([i32::MIN, i32::MAX], u32::MAX, 1.0, area);
        }
    }

    #[test]
    fn the_icon_comes_in_every_size() {
        let mut icon = super::icon().unwrap();
        let mut sizes = Vec::new();
        while let [width, height, ..] = icon[..] {
            let pixels: Vec<u32> = icon
                .drain(..2 + (width * height) as usize)
                .skip(2)
                .collect();
            // Its corners are round, its middle is not empty.
            assert_eq!(pixels[0] >> 24, 0);
            assert_eq!(pixels[(height / 2 * width + width / 2) as usize] >> 24, 255);
            assert_eq!(width, height);
            sizes.push(width);
        }
        assert!(icon.is_empty());
        assert_eq!(sizes, [16, 20, 24, 32, 40, 48, 64, 256]);
    }
}
