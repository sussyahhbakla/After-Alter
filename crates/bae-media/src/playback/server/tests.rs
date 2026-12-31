//! With a stand-in for the server, which plays by the clock, in steps as PipeWire does.

use std::io::{BufReader, Read as _, Write as _};
use std::net::Shutdown;
use std::os::unix::net::UnixListener;
use std::process::Command as Program;
use std::time::SystemTime;

use bae_model::{Time, TimeRange};
use pulseaudio::protocol::{
    self, AuthReply, Command, CommandReply, CreatePlaybackStreamReply, MAX_VERSION, PulseError,
    Request, ServerInfo, SetClientNameReply,
};

use super::*;
use crate::playback::measure::{Scene, busy};
use crate::playback::{AudioOutput, OutputConfig};

const RATE: u32 = 48_000;
/// 10 ms.
const STEP: u64 = 480;
/// The mix is loud from here on.
const LOUD: f64 = 0.5;

struct Server {
    client: Client,
    state: Arc<Mutex<Played>>,
}

/// One connection.
struct Played {
    socket: UnixStream,
    /// How it was asked for a stream.
    asked: Option<PlaybackStreamParams>,
    /// It has not ended. (One at a time has the number 0: PipeWire, too, gives the number of one
    /// that ended to the next.)
    there: bool,
    /// All that came, the left side of it.
    samples: Vec<f32>,
    /// The last step. `None`: it sleeps.
    step: Option<Instant>,
    /// Frames that had gone to the output by then, and those that were asked for.
    read: u64,
    wanted: u64,
    /// From there to the ear.
    latency: Duration,
    /// It has a third output, whose card another program holds.
    taken: bool,
    /// The second one is not there.
    unplugged: Arc<AtomicBool>,
}

impl Server {
    fn start() -> Self {
        let (socket, theirs) = UnixStream::pair().unwrap();
        let state = Played::serve(socket, Arc::default());
        let client = greeted(theirs, None).unwrap();
        Self { client, state }
    }

    fn open(&self, device_id: &str) -> AudioOutput {
        let request = OutputConfig {
            device_id: device_id.into(),
            latency_ms: 200,
        };
        AudioOutput::open_on(&self.client, &request).unwrap()
    }

    fn asleep(&self) -> bool {
        locked(&self.state).step.is_none()
    }

    /// How far the output's clock is from what is heard, in seconds: only when that is loud. It
    /// began to play after the first `before` samples.
    fn off(&self, output: &AudioOutput, before: usize) -> Option<f64> {
        let state = locked(&self.state);
        let loud = state.samples[before..].iter().position(|v| *v > 0.2)? + before;
        let ahead = (loud as f64 - state.read as f64) / f64::from(RATE);
        let since = state.step?.elapsed().as_secs_f64() - state.latency.as_secs_f64() - ahead;
        (since > 0.0).then(|| output.elapsed().as_seconds() - LOUD - since)
    }
}

impl Played {
    fn serve(socket: UnixStream, unplugged: Arc<AtomicBool>) -> Arc<Mutex<Self>> {
        let mut input = BufReader::new(socket.try_clone().unwrap());
        let state = Arc::new(Mutex::new(Self {
            socket,
            asked: None,
            there: false,
            samples: Vec::new(),
            step: None,
            read: 0,
            wanted: 0,
            latency: Duration::from_millis(20),
            taken: false,
            unplugged,
        }));
        let playing = Arc::downgrade(&state);
        thread::spawn(move || {
            while let Some(state) = playing.upgrade() {
                locked(&state).go_on();
                drop(state);
                thread::sleep(Duration::from_millis(2));
            }
        });
        let answering = state.clone();
        thread::spawn(move || {
            while let Ok(head) = protocol::read_descriptor(&mut input) {
                let mut body = vec![0; head.length as usize];
                input.read_exact(&mut body).unwrap();
                let mut state = locked(&answering);
                if head.channel == u32::MAX {
                    let (seq, command) =
                        Command::read_tag_prefixed(&mut &body[..], MAX_VERSION).unwrap();
                    state.answer(seq, command);
                } else {
                    let samples = bytemuck::pod_collect_to_vec::<u8, f32>(&body);
                    state.samples.extend(samples.iter().step_by(2));
                }
            }
        });
        state
    }

    fn unplugged(&self) -> bool {
        self.unplugged.load(Ordering::Relaxed)
    }

    fn end(&mut self) {
        self.there = false;
        self.step = None;
    }

    fn answer(&mut self, seq: u32, command: Command) {
        self.go_on();
        // (It ends the sound that may not go elsewhere.)
        if self.unplugged() && self.asked.as_ref().is_some_and(|asked| asked.flags.no_move) {
            self.end();
        }
        match command {
            // (Both servers want it to be that long, whatever is in it.)
            Command::Auth(auth) if auth.cookie.len() != 256 => {
                let _ = protocol::write_error(&mut self.socket, seq, &PulseError::Invalid);
            }
            Command::Auth(_) => self.reply(
                seq,
                &AuthReply {
                    version: MAX_VERSION,
                    ..Default::default()
                },
            ),
            Command::SetClientName(_) => self.reply(seq, &SetClientNameReply { client_id: 1 }),
            Command::GetServerInfo => self.reply(
                seq,
                &ServerInfo {
                    server_name: Some(c"PulseAudio (on PipeWire 1.4.2)".into()),
                    server_version: Some(c"15.0.0".into()),
                    default_sink_name: Some(c"left".into()),
                    ..Default::default()
                },
            ),
            Command::GetSinkInfoList => {
                let mut all = vec![sink(c"left", c"Left"), sink(c"right", c"Right")];
                all.truncate(if self.unplugged() { 1 } else { 2 });
                if self.taken {
                    all.push(sink(c"taken", c"Taken"));
                }
                self.describe(seq, &all);
            }
            Command::GetSinkInfo(asked) => match asked.name.as_deref() {
                Some(name) if name == c"left" => self.describe(seq, &sink(name, c"Left")),
                Some(name) if name == c"right" && !self.unplugged() => {
                    self.describe(seq, &sink(name, c"Right"));
                }
                Some(name) if self.taken => self.describe(seq, &sink(name, c"Taken")),
                _ => self.unknown(seq),
            },
            Command::CreatePlaybackStream(params) => {
                let reply = CreatePlaybackStreamReply {
                    requested_bytes: params.buffer_attr.target_length,
                    buffer_attr: params.buffer_attr,
                    sample_spec: params.sample_spec,
                    channel_map: params.channel_map,
                    ..Default::default()
                };
                self.reply(seq, &reply);
                self.wanted = u64::from(reply.requested_bytes) / FRAME as u64;
                self.asked = Some(params);
                self.there = true;
            }
            Command::CorkPlaybackStream(_)
            | Command::GetPlaybackLatency(_)
            | Command::DeletePlaybackStream(_)
                if !self.there =>
            {
                self.unknown(seq);
            }
            Command::DeletePlaybackStream(_) => {
                self.end();
                self.done(seq);
            }
            Command::CorkPlaybackStream(params) => {
                self.step = (!params.cork).then(Instant::now);
                self.done(seq);
            }
            Command::GetPlaybackLatency(params) => {
                let reply = PlaybackLatency {
                    sink_usec: self.latency.as_micros() as u64,
                    source_usec: 0,
                    playing: self.step.is_some(),
                    local_time: params.now,
                    remote_time: SystemTime::now(),
                    write_offset: 0,
                    read_offset: self.read as i64 * FRAME as i64,
                    underrun_for: 0,
                    playing_for: 0,
                };
                self.reply(seq, &reply);
            }
            _ => self.done(seq),
        }
    }

    fn reply(&mut self, seq: u32, reply: &impl CommandReply) {
        let _ = protocol::write_reply_message(&mut self.socket, seq, reply, MAX_VERSION);
    }

    fn unknown(&mut self, seq: u32) {
        let _ = protocol::write_error(&mut self.socket, seq, &PulseError::NoEntity);
    }

    /// The state of an output that is taken is one that the protocol does not know.
    fn describe(&mut self, seq: u32, sinks: &impl CommandReply) {
        let mut message = Vec::new();
        protocol::write_reply_message(&mut message, seq, sinks, MAX_VERSION).unwrap();
        let find = |what: &[u8]| message.windows(what.len()).rposition(|bytes| bytes == what);
        // (It comes after the volume it has by itself.)
        if let Some(state) = find(b"V\0\0\0\0L\0\0\0\x01").filter(|_| find(b"Taken").is_some()) {
            message[state + 6..][..4].copy_from_slice(&(-3_i32).to_be_bytes());
        }
        let _ = self.socket.write_all(&message);
    }

    fn done(&mut self, seq: u32) {
        let _ = protocol::write_ack_message(&mut self.socket, seq);
    }

    /// Plays what is due by now.
    fn go_on(&mut self) {
        let Some(mut step) = self.step else {
            return;
        };
        let length = Duration::from_millis(10);
        while step.elapsed() >= length {
            step += length;
            // (Too late, and there is a gap.)
            if self.samples.len() as u64 >= self.read + STEP {
                self.read += STEP;
            }
        }
        self.step = Some(step);
        let buffer = &self.asked.as_ref().unwrap().buffer_attr;
        let [full, least] = [buffer.target_length, buffer.minimum_request_length]
            .map(|bytes| u64::from(bytes) / FRAME as u64);
        let more = (self.read + full).saturating_sub(self.wanted);
        if more >= least {
            self.wanted += more;
            let request = Command::Request(Request {
                channel: 0,
                length: more as u32 * FRAME as u32,
            });
            let _ =
                protocol::write_command_message(&mut self.socket, u32::MAX, &request, MAX_VERSION);
        }
    }
}

fn sink(name: &CStr, description: &CStr) -> SinkInfo {
    SinkInfo {
        name: name.into(),
        description: Some(description.into()),
        sample_spec: SampleSpec {
            sample_rate: RATE,
            ..Default::default()
        },
        ..SinkInfo::new_dummy(1)
    }
}

/// An output with a mix that is silent at first, and loud then.
fn prepare(output: &AudioOutput) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sound.wav");
    let mut file = crate::wav::WavWriter::create(&path, RATE).unwrap();
    // (Five seconds of it are left out.)
    let loud = ((5.0 + LOUD) * f64::from(RATE)) as usize;
    let mut samples = vec![[0.0; 2]; loud];
    samples.resize(20 * RATE as usize, [0.4; 2]);
    file.write(&samples).unwrap();
    file.finish().unwrap();
    let mut scene = Scene::new();
    let item = scene.item("sound", &path);
    scene.layer("/main", "sound", &item, 0.0, 100.0);
    output.prepare(scene.mix());
    dir
}

fn play(output: &AudioOutput) {
    let range = TimeRange::new(Time::ZERO, Time::from_seconds(60.0));
    output.seek(Time::ZERO, range, false);
}

fn soon(what: &str, mut is: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < Duration::from_secs(10), "{what}");
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_clock_is_where_the_sound_is() {
    let server = Server::start();
    let output = server.open("system_default");
    let _file = prepare(&output);
    play(&output);
    let right = |off: Option<f64>| off.is_some_and(|off| off.abs() < 0.008);
    soon("the clock is off", || right(server.off(&output, 0)));
    // Another output, further away.
    locked(&server.state).latency = Duration::from_millis(180);
    assert!(!right(server.off(&output, 0)));
    soon("the clock did not follow", || right(server.off(&output, 0)));
}

/// A wireless headset, and a loudspeaker in the network.
#[test]
fn an_output_says_how_much_later_it_is_heard() {
    for latency in [20, 400, 2000] {
        let server = Server::start();
        locked(&server.state).latency = Duration::from_millis(latency);
        let output = server.open("system_default");
        let _file = prepare(&output);
        play(&output);
        soon("it does not wake up", || output.ready());
        // (On top of what waits in the server.)
        let least = Duration::from_millis(latency + u64::from(LATENCY_MS) / 2);
        let most = Duration::from_millis(latency + u64::from(LATENCY_MS) + 30);
        soon("it does not say so", || output.later() > least);
        assert!(output.later() < most, "{latency}: {:?}", output.later());
        let right = |off: Option<f64>| off.is_some_and(|off| off.abs() < 0.008);
        soon("the clock is off", || right(server.off(&output, 0)));
    }
}

#[test]
fn an_output_sleeps_while_there_is_nothing_to_hear() {
    let server = Server::start();
    let output = server.open("system_default");
    let _file = prepare(&output);
    assert!(server.asleep() && !output.ready() && !output.waking());
    for _ in 0..2 {
        let before = locked(&server.state).samples.len();
        play(&output);
        soon("it does not wake up", || output.ready());
        assert!(!output.waking());
        // The clock is right as soon as there is something to hear: not only when all answers
        // from before are forgotten.
        soon("silence", || server.off(&output, before).is_some());
        let right = |off: Option<f64>| off.is_some_and(|off| off.abs() < 0.008);
        assert!((0..80).any(|_| {
            thread::sleep(Duration::from_millis(5));
            right(server.off(&output, before))
        }));
        // As long as there is something it stays awake.
        thread::sleep(IDLE * 2);
        assert!(!server.asleep());
        output.stop();
        soon("it does not sleep", || server.asleep());
        output.watch();
        assert!(!output.device_lost());
        // (What was said before that does not count after it.)
        thread::sleep(Duration::from_millis(50));
    }
}

/// Until the server says where the sound is, the time it slept is added to what was known.
#[test]
fn the_clock_of_an_output_that_sleeps_stands_still() {
    let server = Server::start();
    let output = output(&server.client, "system_default").unwrap();
    let sink = Sink {
        ring: rtrb::RingBuffer::new(1).1,
        monitor: Arc::default(),
        epoch: 0,
        offset: 0,
        consumed: 0,
    };
    let playing = Playing::open(&server.client, &output, 4800, sink).unwrap();
    thread::sleep(IDLE);
    let _silent = locked(&server.state);
    assert!(playing.wake());
    assert!(playing.place.heard(0, RATE) >= IDLE.as_nanos() as u64);
}

#[test]
fn a_chosen_output_is_taken_if_it_is_there() {
    let server = Server::start();
    let there = devices(&server.client).unwrap();
    assert_eq!(there.system, "PipeWire 1.4.2");
    assert_eq!((&*there.default_name, there.away), ("Left", false));
    let names = [("pulseaudio:left", "Left"), ("pulseaudio:right", "Right")];
    assert_eq!(
        *there.outputs,
        names.map(|(id, name)| (id.into(), name.into()))
    );
    for (wanted, sink, name) in [
        // (The server chooses, now and later.)
        ("system_default", None, "Left"),
        ("pulseaudio:right", Some(c"right"), "Right"),
        ("pulseaudio:unplugged", None, "Left"),
        ("alsa:hw:CARD=0", None, "Left"),
    ] {
        let output = server.open(wanted);
        assert_eq!(output.device_info(), (name, 2));
        assert_eq!(output.sample_rate(), RATE);
        let asked = locked(&server.state).asked.take().unwrap();
        assert_eq!((asked.sink_index, asked.sink_name.as_deref()), (None, sink));
        // (Its default output may become another one.)
        let follows = sink.is_none();
        assert_eq!(
            (output.follows_default(), asked.flags.no_move),
            (follows, !follows)
        );
        assert!(asked.flags.start_corked && asked.flags.early_requests);
        let buffer = asked.buffer_attr.target_length / FRAME as u32;
        assert_eq!(buffer, RATE * LATENCY_MS / 1000);
    }
}

/// The sound does not stop, and the one that was chosen gets it back.
#[test]
fn a_chosen_output_may_go_and_come_back() {
    let server = Server::start();
    let play_on = |name: &str| {
        let output = server.open("pulseaudio:right");
        assert_eq!(output.device_info().0, name);
        play(&output);
        (output, Instant::now())
    };
    let stays = |output: &AudioOutput| {
        thread::sleep(LOOK_FOR.max(LOST_AT_ONCE) * 2);
        assert!(!output.device_lost());
    };
    let (chosen, _) = play_on("Right");
    stays(&chosen);
    let (chosen, opened) = play_on("Right");
    let unplug = |gone| {
        let state = locked(&server.state);
        state.unplugged.store(gone, Ordering::Relaxed);
    };
    unplug(true);
    soon("nobody noticed", || chosen.device_lost());
    // (It would be opened many times a second if it went each time.)
    assert!(opened.elapsed() >= LOST_AT_ONCE);
    let (other, _) = play_on("Left");
    stays(&other);
    unplug(false);
    soon("it is not looked for", || other.device_lost());
    let (chosen, _) = play_on("Right");
    stays(&chosen);
}

/// The program opens an output before it lets go of the one that went.
#[test]
fn an_output_that_went_does_not_take_the_next_one_along() {
    const FOLDER: &str = "BAE_TEST_SOUND_SERVER";
    let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) else {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("native");
        let name = "an_output_that_went_does_not_take_the_next_one_along";
        let out = Program::new(std::env::current_exe().unwrap())
            .args([&format!("playback::server::tests::{name}"), "--exact"])
            .env("PULSE_SERVER", format!("unix:{}", socket.display()))
            .env(FOLDER, folder.path())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success() && said.contains("1 passed"),
            "{said}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        return;
    };
    let unplugged = Arc::new(AtomicBool::new(false));
    let listener = UnixListener::bind(folder.join("native")).unwrap();
    let there = unplugged.clone();
    thread::spawn(move || {
        for socket in listener.incoming() {
            Played::serve(socket.unwrap(), there.clone());
        }
    });
    let open = |name: &str| {
        let request = OutputConfig {
            device_id: "pulseaudio:right".into(),
            latency_ms: 200,
        };
        let output = AudioOutput::open_with(&request).unwrap();
        assert_eq!(output.device_info().0, name);
        output
    };
    let gone = open("Right");
    unplugged.store(true, Ordering::Relaxed);
    let next = open("Left");
    drop(gone);
    let _file = prepare(&next);
    play(&next);
    soon("silence", || next.elapsed().as_seconds() > LOUD);
    thread::sleep(LOST_AT_ONCE * 2);
    assert!(!next.device_lost());
}

#[test]
fn an_output_that_is_taken_does_not_hide_the_one_in_use() {
    let server = Server::start();
    locked(&server.state).taken = true;
    assert!(wait(server.client.list_sinks()).is_err());
    let there = devices(&server.client).unwrap();
    assert_eq!(there.system, "PipeWire 1.4.2");
    assert_eq!((&*there.default_name, there.away), ("Left", false));
    assert_eq!(*there.outputs, [("pulseaudio:left".into(), "Left".into())]);
    for (wanted, sink, name) in [
        ("system_default", None, "Left"),
        ("pulseaudio:right", Some(c"right"), "Right"),
        ("pulseaudio:taken", None, "Left"),
    ] {
        assert_eq!(server.open(wanted).device_info(), (name, 2));
        let asked = locked(&server.state).asked.take().unwrap();
        assert_eq!(asked.sink_name.as_deref(), sink);
    }
}

#[test]
fn an_output_is_lost_with_its_server() {
    for playing in [true, false] {
        let server = Server::start();
        let output = server.open("system_default");
        if playing {
            play(&output);
            soon("it does not wake up", || output.ready());
        }
        let ended = locked(&server.state).socket.shutdown(Shutdown::Both);
        ended.unwrap();
        // (One that sleeps is told by the next preview.)
        play(&output);
        soon("nobody noticed", || output.device_lost());
        assert!(wait(server.client.server_info()).is_err());
    }
}

#[test]
fn a_server_that_says_nothing_is_not_waited_for() {
    let (socket, _theirs) = UnixStream::pair().unwrap();
    let error = greeted(socket, None).unwrap_err();
    assert_eq!(error.to_string(), SILENT);
    let answer = wait(std::future::pending::<Result<(), ClientError>>());
    assert_eq!(answer, Err(SILENT.to_owned()));
}

/// With the server of this computer, whose default output is changed: it needs two of them,
/// "left" and "right". `tools/linux/sound.sh` runs this with a server of its own.
#[test]
#[ignore = "needs a sound server: see tools/linux/sound.sh"]
fn the_sound_server_plays() {
    let pactl = |words: &str| {
        let output = Program::new("pactl").args(words.split(' ')).output();
        let output = output.unwrap();
        assert!(output.status.success(), "pactl {words}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    // One line for each: its number, its name…
    let number = |what: &str, name: &str| {
        let all = pactl(&format!("list short {what}"));
        let line = all.lines().find(|line| line.contains(name));
        let line = line.unwrap_or_else(|| panic!("{name} is not among the {what}"));
        line.split('\t').next().unwrap().to_owned()
    };
    let plays_on = |sink: &str| {
        let all = pactl("list short sink-inputs");
        let mut columns = all.lines().map(|line| line.split('\t').nth(1));
        columns.any(|on| on == Some(&number("sinks", sink)))
    };
    let corked = || pactl("list sink-inputs").contains("Corked: yes");
    let volume = || {
        let all = pactl("list sink-inputs");
        let line = all.lines().find(|line| line.contains("Volume:"));
        line.unwrap().contains(" 40% ")
    };

    pactl("set-default-sink left");
    let output = AudioOutput::open().unwrap();
    println!("{:?}, {:?}", output.device_info(), output.buffer_frames());
    let stream = pactl("list sink-inputs");
    assert!(stream.contains(r#"application.name = "BAE""#), "{stream}");
    assert!(corked());
    let _file = prepare(&output);
    for _ in 0..2 {
        soon("it does not sleep", corked);
        let start = Instant::now();
        play(&output);
        soon("it does not wake up", || output.ready());
        println!("awake after {:?}", start.elapsed());
        soon("silence", || output.elapsed().as_seconds() > LOUD);
        assert!(!corked() && plays_on("left"));

        // The clock goes as fast as this computer's.
        let (from, clock) = (Instant::now(), output.elapsed().as_seconds());
        thread::sleep(Duration::from_secs(2));
        let gone = output.elapsed().as_seconds() - clock;
        let off = gone - from.elapsed().as_secs_f64();
        println!("off after two seconds: {:.1} ms", off * 1e3);
        assert!(off.abs() < 0.02);
        output.stop();
    }
    play(&output);
    soon("silence", || output.elapsed().as_seconds() > LOUD);

    // What comes out, with all cores busy.
    let cores = thread::available_parallelism().map_or(4, usize::from);
    let recorded = tempfile::NamedTempFile::new().unwrap();
    let record = "--device=left.monitor --format=float32le --rate=48000 --channels=1 --raw \
                  --latency-msec=100";
    let mut recorder = Program::new("parec")
        .args(record.split(' '))
        .stdout(recorded.reopen().unwrap())
        .spawn()
        .unwrap();
    busy(cores * 2, || thread::sleep(Duration::from_secs(5)));
    recorder.kill().unwrap();
    recorder.wait().unwrap();
    let heard = std::fs::read(recorded.path()).unwrap();
    let whole = heard.len() / 4 * 4;
    let heard = bytemuck::pod_collect_to_vec::<u8, f32>(&heard[..whole]);
    let first = heard.iter().position(|v| *v > 0.3).expect("silence");
    let silent = heard[first..].iter().filter(|v| **v < 0.3).count();
    println!("{} samples recorded, {silent} of them silent", heard.len());
    assert!(heard.len() - first > 3 * 48_000 && silent == 0);

    // It goes along when another output becomes the default one, and when that goes away.
    pactl("set-default-sink right");
    soon("it stayed", || plays_on("right"));
    pactl(&format!(
        "unload-module {}",
        number("modules", "sink_name=right")
    ));
    soon("it did not come back", || plays_on("left"));
    let clock = output.elapsed();
    thread::sleep(Duration::from_millis(500));
    output.watch();
    assert!(!output.device_lost() && output.elapsed() > clock);
    output.stop();
    soon("it does not sleep", corked);

    // Its volume in the desktop's mixer is remembered.
    pactl(&format!(
        "set-sink-input-volume {} 40%",
        number("sink-inputs", "")
    ));
    soon("it is as loud as before", volume);
    drop(output);
    soon("it stays", || !pactl("list sink-inputs").contains("BAE"));
    let output = AudioOutput::open().unwrap();
    soon("it is loud again", volume);
    drop(output);

    // One that was chosen keeps it when another becomes the default. When it goes the sound
    // goes on elsewhere, and comes back with it.
    let plug = || pactl("load-module module-null-sink sink_name=right rate=48000");
    let play_on = |name: &str| {
        let request = OutputConfig {
            device_id: "pulseaudio:right".into(),
            ..OutputConfig::default()
        };
        let output = AudioOutput::open_with(&request).unwrap();
        let file = prepare(&output);
        play(&output);
        soon("silence", || output.elapsed().as_seconds() > LOUD);
        soon(name, || plays_on(name));
        (output, file)
    };
    plug();
    pactl("set-default-sink right");
    let (chosen, _file) = play_on("right");
    pactl("set-default-sink left");
    thread::sleep(Duration::from_secs(1));
    assert!(plays_on("right") && !chosen.device_lost());
    pactl(&format!(
        "unload-module {}",
        number("modules", "sink_name=right")
    ));
    soon("nobody noticed", || chosen.device_lost());
    // (The program opens the next one before it lets go of the last.)
    let (other, _file) = play_on("left");
    drop(chosen);
    thread::sleep(Duration::from_secs(3));
    assert!(plays_on("left") && !other.device_lost());
    plug();
    soon("it is not looked for", || other.device_lost());
    let (chosen, _file) = play_on("right");
    drop(other);
    thread::sleep(Duration::from_secs(1));
    assert!(plays_on("right") && !chosen.device_lost());
}
