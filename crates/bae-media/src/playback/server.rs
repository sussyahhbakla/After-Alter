//! The sound server of a Linux desktop: PipeWire, which speaks PulseAudio's protocol, or
//! PulseAudio itself. Unless an output was chosen the sound is for the server's default one:
//! the server takes it along when another becomes that, or when the one in use goes away. An
//! output that was chosen keeps it. It knows the program by its name, and keeps the volume that
//! was set for it.
//!
//! (cpal's host for this server ties a stream to one output, under another name in each run.)

use std::error::Error;
use std::ffi::{CStr, CString};
use std::io;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use pulseaudio::protocol::stream::{BufferAttr, StreamFlags};
use pulseaudio::protocol::{
    ChannelMap, PlaybackLatency, PlaybackStreamParams, Prop, SampleFormat, SampleSpec, ServerInfo,
    SinkInfo,
};
use pulseaudio::{AsPlaybackSource as _, Client, ClientError, PlaybackStream};

use super::{Monitor, OutputDevices, Sink, Stream};

/// What the desktop's mixer calls the program, and the icon beside it.
const NAME: &CStr = c"BAE";
const ICON: &CStr = c"io.github.felixdad.bae";
/// The longest that sound waits in the server, in milliseconds. (With less a computer that is
/// busy drawing all the pictures leaves gaps.)
pub(super) const LATENCY_MS: u32 = 100;
/// How long the server may take for an answer.
const PATIENCE: Duration = Duration::from_secs(2);
const SILENT: &str = "The sound server does not answer";
/// With nothing to play the output may sleep after this long. (Until then a headset stays
/// awake, and the desktop shows that the program plays sound.)
const IDLE: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 10_000 });
/// An output is awake after this long, whatever the server says.
const WAKING: Duration = Duration::from_secs(1);
/// How often the server is asked where the sound is: at the beginning, then, and asleep.
const LOOK_AT_FIRST: Duration = Duration::from_millis(10);
const LOOK: Duration = Duration::from_millis(100);
const LOOK_ASLEEP: Duration = Duration::from_secs(5);
/// How often it is asked for an output that was chosen and is away.
const LOOK_FOR: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 1000 });
/// An output that is lost at once is not opened again before this.
const LOST_AT_ONCE: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 1000 });
/// So many of its answers count: it goes on in steps, and says a little less between them.
const ANSWERS: usize = 8;
/// Two numbers, left and right.
const FRAME: usize = 8;

/// The program's connection to the server, for its questions. `None`: this system has none.
pub(super) fn connect() -> Option<Result<Client, String>> {
    static SERVER: Mutex<Option<Client>> = Mutex::new(None);
    let mut server = locked(&SERVER);
    // (One that was started again since does not know this program.)
    if let Some(client) = &*server
        && wait(client.server_info()).is_ok()
    {
        return Some(Ok(client.clone()));
    }
    match connected() {
        Ok(client) => {
            if let Ok(info) = wait(client.server_info()) {
                tracing::info!("sound goes through {}", called(&info));
            }
            *server = Some(client.clone());
            Some(Ok(client))
        }
        // It comes back: nobody else may take its devices meanwhile.
        Err(error) if server.is_some() => Some(Err(error.to_string())),
        Err(error) => match error.kind() {
            // (Its socket can be left over from another day.)
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => None,
            _ => Some(Err(error.to_string())),
        },
    }
}

fn connected() -> io::Result<Client> {
    let path = pulseaudio::socket_path_from_env().ok_or(io::ErrorKind::NotFound)?;
    let socket = UnixStream::connect(path)?;
    greeted(socket, pulseaudio::cookie_path_from_env())
}

/// A connection for one output. On a common one PipeWire gives the number of a stream that it
/// has ended, with its output, to the next: the farewell to the first would end that one, too.
pub(super) fn connect_output() -> Result<Client, String> {
    connected().map_err(|error| error.to_string())
}

/// `cookie`: the file whose contents open the door to the server of somebody else. One's own
/// opens without it, but not for a cookie of another length than this.
fn greeted(socket: UnixStream, cookie: Option<PathBuf>) -> io::Result<Client> {
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.set_write_timeout(Some(PATIENCE))?;
    let mut cookie = cookie.and_then(|path| std::fs::read(path).ok());
    cookie.get_or_insert_default().resize(256, 0);
    let client = Client::new_unix(NAME, socket, cookie);
    client.map_err(|error| io::Error::other(said(&error)))
}

pub(super) fn devices(client: &Client) -> Result<OutputDevices, String> {
    let info = wait(client.server_info())?;
    let default = info.default_sink_name.as_deref();
    let sinks = sinks(client, [default, None]);
    let default = sinks.iter().find(|sink| Some(&*sink.name) == default);
    Ok(OutputDevices {
        system: called(&info),
        away: sinks.is_empty(),
        default_name: default.map(name).unwrap_or_default(),
        outputs: sinks.iter().map(|sink| (id(sink), name(sink))).collect(),
    })
}

/// Where the sound goes: to an output that was chosen and is there, or to the default one.
pub(super) struct Output {
    chosen: Option<CString>,
    /// Chosen, and not there now.
    missed: Option<CString>,
    pub name: String,
    pub rate: u32,
    /// It is one of PipeWire's.
    pipewire: bool,
}

pub(super) fn output(client: &Client, wanted: &str) -> Result<Output, String> {
    let info = wait(client.server_info())?;
    let default = info.default_sink_name.as_deref();
    let named = wanted.strip_prefix(KIND).map(CString::new);
    let named = named.and_then(Result::ok);
    let sinks = sinks(client, [default, named.as_deref()]);
    let find = |name: &dyn Fn(&&SinkInfo) -> bool| sinks.iter().find(name);
    let chosen = find(&|sink| id(sink) == wanted);
    let sink = chosen.or_else(|| find(&|sink| Some(&*sink.name) == default));
    let rate = sink.map_or(info.sample_spec, |sink| sink.sample_spec);
    let missed = chosen.is_none().then(|| named.clone()).flatten();
    Ok(Output {
        chosen: chosen.map(|sink| sink.name.clone()),
        missed,
        name: sink.map(name).unwrap_or_default(),
        rate: rate.sample_rate.clamp(8_000, 192_000),
        pipewire: called(&info).starts_with("PipeWire"),
    })
}

impl Output {
    /// It is the server's default one, whichever that is.
    pub(super) fn follows(&self) -> bool {
        self.chosen.is_none()
    }
}

/// The outputs. The whole list cannot be read while PipeWire says of one that it is out of order
/// (another program has its card): only those that are `named` are known then.
fn sinks(client: &Client, named: [Option<&CStr>; 2]) -> Vec<SinkInfo> {
    wait(client.list_sinks()).unwrap_or_else(|error| {
        tracing::warn!(%error, "Not all sound outputs are known");
        let ask = |name: &CStr| wait(client.sink_info_by_name(name.into())).ok();
        named.into_iter().flatten().filter_map(ask).collect()
    })
}

/// (As cpal writes it.)
fn id(sink: &SinkInfo) -> String {
    format!("{KIND}{}", sink.name.to_string_lossy())
}

const KIND: &str = "pulseaudio:";

fn name(sink: &SinkInfo) -> String {
    let name = sink.description.as_ref().unwrap_or(&sink.name);
    name.to_string_lossy().into_owned()
}

/// What people call the server. (PipeWire says "PulseAudio (on PipeWire 1.4.2)", and which
/// version of PulseAudio it is like.)
fn called(info: &ServerInfo) -> String {
    let [name, version] = [&info.server_name, &info.server_version]
        .map(|text| text.as_deref().unwrap_or_default().to_string_lossy());
    let real = name.split_once("(on ");
    match real.and_then(|(_, real)| real.strip_suffix(')')) {
        Some(real) => real.to_owned(),
        None if name == "pulseaudio" => format!("PulseAudio {version}"),
        None => format!("{name} {version}"),
    }
}

/// Sound on its way to the server.
pub(super) struct Playing {
    stream: PlaybackStream,
    place: Arc<Place>,
    follower: Thread,
}

/// Where the sound of a stream is, for the program, for the thread that hands it over and for
/// the one that asks the server.
struct Place {
    begun: Instant,
    /// When its first frame would have been heard, going by those that are heard now: in
    /// nanoseconds after `begun`.
    first: AtomicI64,
    /// `first` was measured since the output woke up.
    known: AtomicBool,
    state: Mutex<State>,
    over: AtomicBool,
}

/// What the output does, and since when.
#[derive(Clone, Copy)]
enum State {
    Asleep(Instant),
    Awake(Instant),
}

impl Place {
    fn new() -> Self {
        let begun = Instant::now();
        Self {
            begun,
            first: AtomicI64::new(0),
            known: AtomicBool::new(false),
            state: Mutex::new(State::Asleep(begun)),
            over: AtomicBool::new(false),
        }
    }

    fn now(&self) -> i64 {
        self.begun.elapsed().as_nanos() as i64
    }

    /// When the frame number `frame` is heard.
    fn heard(&self, frame: u64, rate: u32) -> u64 {
        let first = self.first.load(Ordering::Relaxed);
        first.saturating_add(nanos(frame, rate)).max(0) as u64
    }

    /// When the first frame would have been heard, by what the server said between `asked`
    /// and `now`.
    fn first_by(answer: &PlaybackLatency, asked: i64, now: i64, rate: u32) -> i64 {
        // (Both looked at the clock of this computer.)
        let after = answer.remote_time.duration_since(answer.local_time);
        let after = after.unwrap_or_default().as_nanos() as i64;
        let now = asked + after.clamp(0, now - asked);
        // The frame that it reads then is heard so much later.
        let later = (answer.sink_usec.min(60_000_000) * 1000) as i64;
        let read = nanos(answer.read_offset.max(0) as u64 / FRAME as u64, rate);
        now.saturating_add(later).saturating_sub(read)
    }

    fn measured(&self, answers: &[i64]) {
        // What it said right after a step is the least, and right.
        let Some(first) = answers.iter().copied().min() else {
            return;
        };
        let off = first.abs_diff(self.first.load(Ordering::Relaxed));
        // (A clock that trembles is worse than one that is a little off.)
        if off > 3_000_000 || !self.known.load(Ordering::Relaxed) {
            self.first.store(first, Ordering::Relaxed);
        }
        self.known.store(true, Ordering::Release);
    }
}

fn nanos(frames: u64, rate: u32) -> i64 {
    (u128::from(frames) * 1_000_000_000 / u128::from(rate.max(1))) as i64
}

impl Playing {
    /// At most `frames` wait in the server.
    pub(super) fn open(
        client: &Client,
        output: &Output,
        frames: u32,
        mut sound: Sink,
    ) -> Result<Self, String> {
        let rate = output.rate;
        let place = Arc::new(Place::new());
        let monitor = sound.monitor.clone();
        let mut samples = Vec::<f32>::new();
        let mut given = 0;
        let at = place.clone();
        let source = move |bytes: &mut [u8]| {
            let frames = bytes.len() / FRAME;
            samples.resize(frames * 2, 0.0);
            let heard = at.heard(given, rate);
            sound.pull(&mut samples, 2, heard);
            sound.monitor.given(heard, frames, rate);
            bytes[..frames * FRAME].copy_from_slice(bytemuck::cast_slice(&samples));
            given += frames as u64;
            bytes.len()
        };
        let format = match cfg!(target_endian = "little") {
            true => SampleFormat::Float32Le,
            false => SampleFormat::Float32Be,
        };
        let mut params = PlaybackStreamParams {
            sample_spec: SampleSpec {
                format,
                channels: 2,
                sample_rate: rate,
            },
            channel_map: ChannelMap::stereo(),
            sink_name: output.chosen.clone(),
            buffer_attr: BufferAttr {
                target_length: frames * FRAME as u32,
                minimum_request_length: frames.div_ceil(5) * FRAME as u32,
                ..Default::default()
            },
            flags: StreamFlags {
                start_corked: true,
                // The server would take the sound along from a chosen output, too, when another
                // becomes the default. (It ends it instead when that output goes.)
                no_move: output.chosen.is_some(),
                // The output's own buffer is part of that length: but PipeWire then asks for more
                // when a third of it is left. A busy computer has no time for the answer.
                // (PulseAudio leaves more gaps when it is told to ask early.)
                adjust_latency: !output.pipewire,
                early_requests: output.pipewire,
                ..Default::default()
            },
            ..Default::default()
        };
        params.props.set(Prop::MediaName, c"Preview");
        params.props.set(Prop::ApplicationIconName, ICON);
        let stream = wait(client.create_playback_stream(params, source.as_playback_source()))?;
        let (followed, its) = (stream.clone(), place.clone());
        let missed = output.missed.clone().map(|name| (client.clone(), name));
        let follower = thread::Builder::new()
            .name("bae-audio-clock".into())
            .spawn(move || follow(&followed, &its, &monitor, rate, missed))
            .map_err(|error| error.to_string())?;
        Ok(Self {
            stream,
            place,
            follower: follower.thread().clone(),
        })
    }

    /// Frames that wait in the server's buffer.
    pub(super) fn buffer_frames(&self) -> u32 {
        self.stream.buffer_attr().target_length / FRAME as u32
    }
}

impl Stream for Playing {
    fn now(&self) -> u64 {
        self.place.now() as u64
    }

    fn asleep(&self) -> bool {
        matches!(*locked(&self.place.state), State::Asleep(_))
    }

    fn wake(&self) -> bool {
        let mut state = locked(&self.place.state);
        let State::Asleep(since) = *state else {
            return false;
        };
        // All is heard so much later than it would have been.
        let slept = since.elapsed().as_nanos() as i64;
        self.place.first.fetch_add(slept, Ordering::Relaxed);
        self.place.known.store(false, Ordering::Relaxed);
        *state = State::Awake(Instant::now());
        send(self.stream.uncork());
        self.follower.unpark();
        true
    }

    fn waking(&self) -> Option<Duration> {
        let State::Awake(since) = *locked(&self.place.state) else {
            return None;
        };
        let since = since.elapsed();
        (since < WAKING && !self.place.known.load(Ordering::Acquire)).then_some(since)
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        // The thread lets go of the stream, too, and the server is told then.
        self.place.over.store(true, Ordering::Release);
        self.follower.unpark();
    }
}

/// Asks the server again and again where the sound is, notices when it is gone, and lets the
/// output sleep when there is nothing to play. `missed`: the output that was chosen, if the
/// sound goes elsewhere because it is away. When it is back this one counts as gone.
fn follow(
    stream: &PlaybackStream,
    place: &Place,
    monitor: &Monitor,
    rate: u32,
    missed: Option<(Client, CString)>,
) {
    let mut answers = Vec::with_capacity(ANSWERS);
    let mut awake = None;
    let mut played = Instant::now();
    let mut looked = Instant::now();
    while !place.over.load(Ordering::Acquire) {
        let asked = place.now();
        let answer = match wait(stream.timing_info()) {
            Ok(answer) => answer,
            Err(error) => {
                // (It is opened again when this is known: not many times a second.)
                while place.begun.elapsed() < LOST_AT_ONCE && !place.over.load(Ordering::Acquire) {
                    thread::park_timeout(LOST_AT_ONCE.saturating_sub(place.begun.elapsed()));
                }
                if !place.over.load(Ordering::Acquire) {
                    tracing::warn!(%error, "The sound server or its output is gone");
                    monitor.failed.store(true, Ordering::Relaxed);
                }
                return;
            }
        };
        if let Some((client, name)) = &missed
            && looked.elapsed() >= LOOK_FOR
        {
            looked = Instant::now();
            if wait(client.sink_info_by_name(name.clone())).is_ok() {
                tracing::info!("The chosen sound output is back");
                monitor.failed.store(true, Ordering::Relaxed);
                return;
            }
        }
        let now = place.now();
        let state = *locked(&place.state);
        let pause = match state {
            State::Asleep(_) => LOOK_ASLEEP,
            State::Awake(since) => {
                // (Those from before it slept are of another time.)
                if awake.replace(since) != Some(since) {
                    answers.clear();
                }
                if answer.playing {
                    if answers.len() == ANSWERS {
                        answers.remove(0);
                    }
                    answers.push(Place::first_by(&answer, asked, now, rate));
                    place.measured(&answers);
                }
                played = played.max(since);
                if monitor.plays() {
                    played = Instant::now();
                } else if played.elapsed() > IDLE {
                    sleep(stream, place, monitor);
                }
                if answers.len() < ANSWERS {
                    LOOK_AT_FIRST
                } else {
                    LOOK
                }
            }
        };
        thread::park_timeout(pause);
    }
}

fn sleep(stream: &PlaybackStream, place: &Place, monitor: &Monitor) {
    let mut state = locked(&place.state);
    // (It may have begun to play just now.)
    if !monitor.plays() {
        *state = State::Asleep(Instant::now());
        send(stream.cork());
    }
}

/// Tells the server something, without waiting for its answer.
fn send(request: impl Future<Output = Result<(), ClientError>>) {
    let _ = pin!(request).poll(&mut Context::from_waker(Waker::noop()));
}

/// The server's answer, unless it takes too long. (Its client would wait for ever.)
fn wait<T>(answer: impl Future<Output = Result<T, ClientError>>) -> Result<T, String> {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut answer = pin!(answer);
    let until = Instant::now() + PATIENCE;
    loop {
        if let Poll::Ready(answer) = answer.as_mut().poll(&mut Context::from_waker(&waker)) {
            return answer.map_err(|error| said(&error));
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(SILENT.into());
        }
        thread::park_timeout(left);
    }
}

/// What went wrong in the end.
fn said(error: &ClientError) -> String {
    let mut last: &(dyn Error + 'static) = error;
    while let Some(cause) = last.source() {
        last = cause;
    }
    match last.downcast_ref::<io::Error>() {
        // (Too slow for the socket.)
        Some(slow) if slow.kind() == io::ErrorKind::WouldBlock => SILENT.into(),
        _ => last.to_string(),
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
