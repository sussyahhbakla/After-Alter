//! Native preview and CTI scrubbing. One producer fills an SPSC ring. The device
//! callback copies those samples and publishes the DAC clock without taking locks.
mod clock;
#[cfg(test)]
mod measure;
mod producer;
#[cfg(target_os = "linux")]
mod server;

use crate::audio::sample_to_time;
use crate::mix::AudioMix;
use bae_model::{Time, TimeRange};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use rtrb::{Consumer, RingBuffer};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const BLOCK_FRAMES: usize = 512;
struct Block {
    epoch: u64,
    len: usize,
    samples: [[f32; 2]; BLOCK_FRAMES],
}
impl Default for Block {
    fn default() -> Self {
        Self {
            epoch: 0,
            len: 0,
            samples: [[0.0; 2]; BLOCK_FRAMES],
        }
    }
}

#[derive(Default)]
struct Monitor {
    epoch: AtomicU64,
    /// The epoch that is to be heard ([`AudioOutput::start`]).
    wanted: AtomicU64,
    repeat: AtomicBool,
    failed: AtomicBool,
    ended_epoch: AtomicU64,
    ended_at: AtomicU64,
    clock: clock::Clock,
    gain: AtomicU32,
    muted: AtomicBool,
    /// Silent, the sound kept at its place ([`AudioOutput::cue`]).
    held: AtomicBool,
    /// Silent while a picture is late ([`AudioOutput::hold_for_video`]).
    video_wait: AtomicBool,
    /// The epoch the producer has sound for.
    ready_epoch: AtomicU64,
    /// Stereo peaks (f32 bits; non-negative, so they order like integers) since
    /// the meter last read them: every block raises them, the meter takes them.
    peaks: [AtomicU32; 2],
    // Bit 0 routes L to output 2, bit 1 routes R to output 1. Zero is stereo.
    routing: AtomicU32,
    /// The last device buffer carried preview samples.
    audible: AtomicBool,
    /// How often the device has asked for sound: all the time, also where it gets silence.
    asks: AtomicU64,
    /// When that is heard which it is given next, by the clock of [`Sink::pull`].
    next: AtomicU64,
}

impl Monitor {
    /// The device was given `frames`, the first of which is heard at `nanos`.
    fn given(&self, nanos: u64, frames: usize, rate: u32) {
        let length = frames as u64 * 1_000_000_000 / u64::from(rate.max(1));
        self.next
            .store(nanos.saturating_add(length), Ordering::Relaxed);
    }

    /// There is sound to play, or to get ready for that.
    #[cfg(target_os = "linux")]
    fn plays(&self) -> bool {
        let epoch = self.epoch.load(Ordering::Acquire);
        self.wanted.load(Ordering::Acquire) == epoch
            && self.ended_epoch.load(Ordering::Acquire) != epoch
    }
}

/// A device that has not asked for this long does not play any more.
const QUIET: Duration = Duration::from_secs(3);

/// How often a device had asked, and since when it has not again.
#[derive(Clone, Copy, Debug)]
struct Asked(u64, Instant);

impl Asked {
    /// Looks again at `now`: whether it has been quiet for too long.
    fn quiet(&mut self, asks: u64, now: Instant) -> bool {
        if self.0 != asks {
            *self = Self(asks, now);
        }
        now.saturating_duration_since(self.1) > QUIET
    }
}

struct Sink {
    ring: Consumer<Block>,
    monitor: Arc<Monitor>,
    epoch: u64,
    offset: usize,
    consumed: u64,
}
impl Sink {
    /// For a device that takes `frames` at once, and the ring's other end.
    fn new(frames: u32, rate: u32) -> (Self, rtrb::Producer<Block>) {
        let (writer, ring) = RingBuffer::new(queued(frames, rate));
        let monitor = Arc::new(Monitor {
            gain: AtomicU32::new(1.0_f32.to_bits()),
            ..Monitor::default()
        });
        let sink = Self {
            ring,
            monitor,
            epoch: 0,
            offset: 0,
            consumed: 0,
        };
        (sink, writer)
    }

    fn pull<T: Sample + FromSample<f32>>(&mut self, data: &mut [T], channels: usize, nanos: u64) {
        data.fill(T::EQUILIBRIUM);
        self.monitor.asks.fetch_add(1, Ordering::Relaxed);
        let epoch = self.monitor.epoch.load(Ordering::Acquire);
        if epoch != self.epoch {
            self.epoch = epoch;
            self.offset = 0;
            self.consumed = 0;
        }
        if self.monitor.held.load(Ordering::Acquire) {
            // The sound from before the seek makes room for the new one.
            while self.ring.peek().is_ok_and(|block| block.epoch < epoch) {
                self.ring.pop().expect("peeked block");
            }
            self.monitor.audible.store(false, Ordering::Relaxed);
            return;
        }
        if self.monitor.video_wait.load(Ordering::Acquire) {
            self.monitor.audible.store(false, Ordering::Relaxed);
            return;
        }
        let gain = if self.monitor.muted.load(Ordering::Relaxed) {
            0.0
        } else {
            f32::from_bits(self.monitor.gain.load(Ordering::Relaxed))
        };
        let routing = self.monitor.routing.load(Ordering::Relaxed);
        let mut peaks = [0.0_f32; 2];
        let first = self.consumed;
        let mut output = data.chunks_exact_mut(channels);
        while output.len() > 0 {
            let Ok(block) = self.ring.peek() else { break };
            if block.epoch > epoch {
                break;
            }
            if block.epoch != epoch {
                self.ring.pop().expect("peeked block");
                self.offset = 0;
                continue;
            }
            if block.len == 0 {
                self.monitor
                    .ended_at
                    .store(self.consumed, Ordering::Relaxed);
                self.monitor.ended_epoch.store(epoch, Ordering::Release);
                self.ring.pop().expect("end marker");
                break;
            }
            let count = (block.len - self.offset).min(output.len());
            for (frame, out) in block.samples[self.offset..self.offset + count]
                .iter()
                .zip(output.by_ref())
            {
                let frame = frame.map(|v| v * gain);
                for (peak, sample) in peaks.iter_mut().zip(frame) {
                    *peak = peak.max(sample.abs());
                }
                if channels == 1 {
                    out[0] = T::from_sample(((frame[0] + frame[1]) * 0.5).clamp(-1.0, 1.0));
                } else {
                    let mut mapped = [0.0; 2];
                    mapped[usize::from(routing & 1 != 0)] += frame[0];
                    mapped[usize::from(routing & 2 == 0)] += frame[1];
                    out[0] = T::from_sample(mapped[0].clamp(-1.0, 1.0));
                    out[1] = T::from_sample(mapped[1].clamp(-1.0, 1.0));
                }
            }
            self.consumed += count as u64;
            self.offset += count;
            if self.offset == block.len {
                self.ring.pop().expect("consumed block");
                self.offset = 0;
            }
        }
        for (held, peak) in self.monitor.peaks.iter().zip(peaks) {
            held.fetch_max(peak.to_bits(), Ordering::Relaxed);
        }
        if self.consumed != first {
            self.monitor
                .clock
                .publish(epoch, nanos, first, self.consumed - first);
        }
        self.monitor
            .audible
            .store(self.consumed != first, Ordering::Relaxed);
    }
}

/// Devices visible on the native audio host when the output was negotiated.
#[derive(Debug, Default)]
pub struct OutputDevices {
    /// What the sound goes through.
    pub system: String,
    /// There are none now, but soon there may be: the sound server is away, or has just begun.
    pub away: bool,
    pub default_name: String,
    /// Stable backend ID and user-visible name.
    pub outputs: Arc<[(String, String)]>,
}

impl OutputDevices {
    /// Enumerate on the device worker. Some drivers block while enumerating.
    pub fn enumerate() -> Self {
        #[cfg(target_os = "linux")]
        if let Some(server) = server::connect() {
            return server
                .and_then(|server| server::devices(&server))
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, "The sound outputs are not known");
                    Self {
                        away: true,
                        ..Self::default()
                    }
                });
        }
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|device| device.description().ok())
            .map(|description| description.name().to_owned())
            .unwrap_or_default();
        let outputs = host
            .output_devices()
            .into_iter()
            .flatten()
            .filter_map(|device| {
                Some((
                    device.id().ok()?.to_string(),
                    device.description().ok()?.name().to_owned(),
                ))
            })
            .collect();
        Self {
            system: host.id().name().to_owned(),
            away: false,
            default_name,
            outputs,
        }
    }
}

/// Native output selection and requested device buffer duration.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct OutputConfig {
    pub device_id: String,
    pub latency_ms: u32,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            device_id: "system_default".into(),
            latency_ms: 200,
        }
    }
}

/// Whether `device` is the system's default output now. Asks the system: not on the UI thread.
pub fn is_default(device: &cpal::DeviceId) -> bool {
    let now = cpal::default_host().default_output_device();
    now.and_then(|now| now.id().ok()).as_ref() == Some(device)
}

/// What takes the sound.
trait Stream: Send + Sync {
    /// The clock of [`Sink::pull`], in nanoseconds.
    fn now(&self) -> u64;

    /// An output may sleep while there is nothing to hear.
    fn asleep(&self) -> bool {
        false
    }

    /// Has it play again: whether it slept. Does not wait for it.
    fn wake(&self) -> bool {
        false
    }

    /// Since when it has been waking up, if it does not play yet.
    fn waking(&self) -> Option<Duration> {
        None
    }
}

impl Stream for cpal::Stream {
    fn now(&self) -> u64 {
        StreamTrait::now(self).as_nanos() as u64
    }
}

/// Longest that a preview waits for an output that slept.
const WAKING_MAX: Duration = Duration::from_millis(300);

/// Device with a reusable decoding/mixing thread.
pub struct AudioOutput {
    stream: Box<dyn Stream>,
    commands: Sender<producer::Command>,
    monitor: Arc<Monitor>,
    rate: u32,
    device_name: String,
    channels: u16,
    buffer_frames: Option<u32>,
    /// The sound goes along when another device becomes the system's default.
    follows: bool,
    by_name: Option<cpal::DeviceId>,
    asked: Mutex<Asked>,
}
impl std::fmt::Debug for AudioOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioOutput")
            .field("rate", &self.rate)
            .finish_non_exhaustive()
    }
}

impl AudioOutput {
    /// Negotiate the device's native sample format and start the producer.
    pub fn open() -> Result<Self, String> {
        Self::open_with(&OutputConfig::default())
    }

    /// Open the selected endpoint with a buffer supported by the device.
    pub fn open_with(request: &OutputConfig) -> Result<Self, String> {
        // (Past a server that has the devices they could not be opened, or it would lose them.)
        #[cfg(target_os = "linux")]
        if let Some(server) = server::connect() {
            server?;
            return Self::open_on(&server::connect_output()?, request);
        }
        let host = cpal::default_host();
        // A saved device that is gone (unplugged, renamed) plays on the
        // system's default output instead of going silent.
        let chosen = (request.device_id != "system_default")
            .then(|| request.device_id.parse().ok())
            .flatten()
            .and_then(|id| host.device_by_id(&id));
        if let Some(device) = chosen {
            return Self::open_device(&device, request.latency_ms);
        }
        let device = host
            .default_output_device()
            .ok_or("Audio output device unavailable")?;
        // Windows opens "the default device" on a thread of its own pool, and cannot for as
        // long as one of those is a COM single-threaded apartment (`RPC_E_CHANGED_MODE`,
        // #2820), which cpal makes of the thread it is told on that a device went. By its
        // name the same device is opened without that thread.
        let opened = Self::open_device(&device, request.latency_ms);
        let error = match opened {
            Err(error) if cfg!(windows) => error,
            Ok(mut output) => {
                output.follows = true;
                return Ok(output);
            }
            Err(error) => return Err(error),
        };
        let id = device.id().ok();
        let named = id.and_then(|id| Some((host.device_by_id(&id)?, id)));
        let Some((device, id)) = named else {
            return Err(error);
        };
        tracing::warn!(%error, "The default audio output is opened by its name");
        let mut output = Self::open_device(&device, request.latency_ms)?;
        output.by_name = Some(id);
        Ok(output)
    }

    /// The sound goes to the system's default device, whichever that is now: [`Self::device_info`]
    /// has the name of the one it was when it was opened.
    pub fn follows_default(&self) -> bool {
        self.follows
    }

    /// The default device that had to be opened by its name: the sound stays there when
    /// another one becomes the default ([`is_default`]).
    pub fn by_name(&self) -> Option<&cpal::DeviceId> {
        self.by_name.as_ref()
    }

    fn open_device(device: &cpal::Device, latency_ms: u32) -> Result<Self, String> {
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let rate = config.sample_rate();
        let channels = config.channels();
        let device_name = device
            .description()
            .map(|d| d.name().to_owned())
            .unwrap_or_default();
        let requested_frames =
            (u64::from(rate) * u64::from(latency_ms.clamp(1, 500))).div_ceil(1000) as u32;
        let mut stream_config = config.config();
        // Audio Hardware > Latency caps the device buffer (AE): the device's
        // own buffer unless the setting asks for less, so the default never
        // plays later than the device would by itself.
        let device_frames = default_buffer_frames(device, &stream_config, config.sample_format());
        let mut frames = device_frames.unwrap_or(requested_frames);
        if let cpal::SupportedBufferSize::Range { min, max } = *config.buffer_size()
            && device_frames.is_none_or(|d| requested_frames < d)
        {
            frames = requested_frames.clamp(min, max);
            stream_config.buffer_size = cpal::BufferSize::Fixed(frames);
        }
        let (sink, writer) = Sink::new(frames, rate);
        let monitor = sink.monitor.clone();
        macro_rules! build {
            ($t:ty) => {
                stream::<$t>(device, stream_config, sink)
            };
        }
        let stream = match config.sample_format() {
            SampleFormat::F32 => build!(f32),
            SampleFormat::I16 => build!(i16),
            SampleFormat::I24 => build!(cpal::I24),
            SampleFormat::U16 => build!(u16),
            SampleFormat::I32 => build!(i32),
            SampleFormat::F64 => build!(f64),
            format => return Err(format!("Unsupported output format: {format}")),
        }
        .map_err(|e| e.to_string())?;
        let buffer_frames = stream.buffer_size().ok().filter(|size| *size > 0);
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            stream: Box::new(stream),
            commands: producer(writer, &monitor, rate)?,
            monitor,
            rate,
            device_name,
            channels,
            buffer_frames,
            follows: false,
            by_name: None,
            asked: Mutex::new(Asked(0, Instant::now())),
        })
    }

    #[cfg(target_os = "linux")]
    fn open_on(server: &pulseaudio::Client, request: &OutputConfig) -> Result<Self, String> {
        let output = server::output(server, &request.device_id)?;
        let rate = output.rate;
        let latency = request.latency_ms.clamp(10, server::LATENCY_MS);
        let frames = (u64::from(rate) * u64::from(latency)).div_ceil(1000) as u32;
        let (sink, writer) = Sink::new(frames, rate);
        let monitor = sink.monitor.clone();
        let stream = server::Playing::open(server, &output, frames, sink)?;
        Ok(Self {
            buffer_frames: Some(stream.buffer_frames()),
            stream: Box::new(stream),
            commands: producer(writer, &monitor, rate)?,
            monitor,
            rate,
            follows: output.follows(),
            device_name: output.name,
            channels: 2,
            by_name: None,
            asked: Mutex::new(Asked(0, Instant::now())),
        })
    }

    /// Install a snapshot on the producer. Media probing happens there.
    pub fn prepare(&self, mix: AudioMix) {
        self.monitor.epoch.fetch_add(1, Ordering::AcqRel);
        let _ = self.commands.send(producer::Command::Prepare(mix));
    }
    /// Start or seek within the prepared mix; retain its decoders.
    pub fn seek(&self, from: Time, range: TimeRange, repeat: bool) {
        self.hold(false);
        self.start(from, range, repeat);
    }

    /// Get the sound from `from` on ready ([`AudioOutput::ready`]) without
    /// playing it: opening a file and reading its first samples takes a
    /// while, on a network drive seconds. [`AudioOutput::release`] plays it.
    pub fn cue(&self, from: Time, range: TimeRange, repeat: bool) {
        self.hold(true);
        self.start(from, range, repeat);
    }

    /// The sound asked for last can be heard at once.
    pub fn ready(&self) -> bool {
        self.monitor.ready_epoch.load(Ordering::Acquire)
            == self.monitor.epoch.load(Ordering::Acquire)
            && !self.stream.asleep()
            && self.stream.waking().is_none()
    }

    /// The device slept, and is about to play: a preview that begins waits for it, or its first
    /// sounds were lost. (Not for long: a headset can take a second.)
    pub fn waking(&self) -> bool {
        self.stream.waking().is_some_and(|since| since < WAKING_MAX)
    }

    /// Play what was [cued](AudioOutput::cue), from its first sample.
    pub fn release(&self) {
        self.hold(false);
    }

    fn start(&self, from: Time, range: TimeRange, repeat: bool) {
        self.hold_for_video(false);
        self.set_loop(repeat);
        let epoch = self.monitor.epoch.fetch_add(1, Ordering::AcqRel) + 1;
        self.monitor.wanted.store(epoch, Ordering::Release);
        if self.stream.wake() {
            // It has not asked for anything meanwhile.
            let asks = self.monitor.asks.load(Ordering::Relaxed);
            *self.asked() = Asked(asks, Instant::now());
        }
        let _ = self.commands.send(producer::Command::Seek {
            epoch,
            at: from,
            range,
        });
    }
    fn heard(&self) -> u64 {
        let now = self.stream.now();
        self.monitor
            .clock
            .heard(self.monitor.epoch.load(Ordering::Acquire), now, self.rate)
    }
    /// Samples heard since the latest seek, measured against DAC presentation time.
    pub fn elapsed(&self) -> Time {
        sample_to_time(self.heard() as i64, self.rate)
    }
    /// How long sound that is played now is on its way to the ear: through the device's buffer,
    /// and through the air to a headset or a loudspeaker in the network.
    pub fn later(&self) -> Duration {
        let next = self.monitor.next.load(Ordering::Relaxed);
        Duration::from_nanos(next.saturating_sub(self.stream.now()))
    }
    /// The negotiated device sample rate, in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// Name and channel count of the stream negotiated during device warm-up.
    pub fn device_info(&self) -> (&str, u16) {
        (&self.device_name, self.channels)
    }
    /// Buffer length actually negotiated by the driver, when provided.
    pub fn buffer_frames(&self) -> Option<u32> {
        self.buffer_frames
    }

    /// Route the left and right program channels on the running output stream.
    pub fn set_channel_mapping(&self, left_to_second: bool, right_to_first: bool) {
        let routing = u32::from(left_to_second) | (u32::from(right_to_first) << 1);
        self.monitor.routing.store(routing, Ordering::Relaxed);
    }
    /// Looks whether the device still asks for sound, again and again while it should play. One
    /// can go without a word (a headset that plays a phone's sound now): it is lost then, too.
    pub fn watch(&self) {
        if self.stream.asleep() {
            return;
        }
        let asks = self.monitor.asks.load(Ordering::Relaxed);
        let quiet = self.asked().quiet(asks, Instant::now());
        if quiet && !self.monitor.failed.swap(true, Ordering::Relaxed) {
            tracing::warn!("The audio device does not ask for sound any more");
        }
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The operating system invalidated the audio stream.
    pub fn device_lost(&self) -> bool {
        self.monitor.failed.load(Ordering::Relaxed)
    }
    /// The last queued sample has reached the speakers, or the device was lost.
    pub fn finished(&self) -> bool {
        let epoch = self.monitor.epoch.load(Ordering::Acquire);
        self.device_lost()
            || (epoch != 0
                && self.monitor.ended_epoch.load(Ordering::Acquire) == epoch
                && self.heard() >= self.monitor.ended_at.load(Ordering::Relaxed))
    }
    /// Change the active work area's repeat mode.
    pub fn set_loop(&self, repeat: bool) {
        self.monitor.repeat.store(repeat, Ordering::Relaxed);
    }
    /// Mute monitoring while the device clock and producer continue advancing.
    pub fn set_muted(&self, muted: bool) {
        self.monitor.muted.store(muted, Ordering::Relaxed);
    }

    /// Pause the sound while the picture due is late: the callback outputs
    /// silence and keeps its exact position in the ring.
    pub fn hold_for_video(&self, hold: bool) {
        self.monitor.video_wait.store(hold, Ordering::Release);
    }

    /// The callback outputs silence and keeps its exact position in the ring.
    fn hold(&self, hold: bool) {
        self.monitor.held.store(hold, Ordering::Release);
    }

    /// Change the monitor gain in linear amplitude.
    pub fn set_gain(&self, gain: f32) {
        self.monitor.gain.store(gain.to_bits(), Ordering::Relaxed);
    }

    /// Stereo peaks after monitor gain and before device clipping, since the
    /// last call (the meter reads once per frame and sees every block's peak).
    pub fn peaks(&self) -> [f32; 2] {
        self.monitor
            .peaks
            .each_ref()
            .map(|p| f32::from_bits(p.swap(0, Ordering::Relaxed)))
    }

    /// The device's last buffer carried preview samples: false from the first
    /// buffer after [`Self::stop`] (or the end of the range) on.
    pub fn audible(&self) -> bool {
        self.monitor.audible.load(Ordering::Relaxed)
    }

    /// Silence queued audio while retaining the device and the prepared sources.
    pub fn stop(&self) {
        self.hold(false);
        self.hold_for_video(false);
        self.monitor.epoch.fetch_add(1, Ordering::AcqRel);
        let _ = self.commands.send(producer::Command::Stop);
    }
}

/// Starts the thread that mixes.
fn producer(
    ring: rtrb::Producer<Block>,
    monitor: &Arc<Monitor>,
    rate: u32,
) -> Result<Sender<producer::Command>, String> {
    let (commands, messages) = mpsc::channel();
    let monitor = monitor.clone();
    std::thread::Builder::new()
        .name("bae-audio-mix".into())
        .spawn(move || producer::run(&messages, ring, &monitor, rate))
        .map_err(|e| e.to_string())?;
    Ok(commands)
}

/// How much sound waits for the device, in milliseconds: what the thread that mixes
/// can be held up by without anybody hearing it. A seek, and a stop, pass over it.
const QUEUED_MS: u64 = 250;

/// How many blocks wait for a device that takes `frames` at once.
fn queued(frames: u32, rate: u32) -> usize {
    let blocks = |frames: u64| frames.div_ceil(BLOCK_FRAMES as u64) as usize;
    let spare = u64::from(rate) * QUEUED_MS / 1000;
    (blocks(u64::from(frames)) * 2).max(blocks(spare))
}

/// The buffer the device picks on its own (a silent probe stream).
fn default_buffer_frames(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    format: SampleFormat,
) -> Option<u32> {
    let probe = device
        .build_output_stream_raw(*config, format, |_, _| {}, |_| {}, None)
        .ok()?;
    probe.buffer_size().ok().filter(|n| *n > 0)
}

fn stream<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut sink: Sink,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    let monitor = sink.monitor.clone();
    device.build_output_stream(
        config,
        move |data: &mut [T], info| {
            let nanos = info.timestamp().playback.as_nanos() as u64;
            sink.pull(data, channels, nanos);
            let frames = data.len() / channels.max(1);
            sink.monitor.given(nanos, frames, config.sample_rate);
        },
        move |error| {
            tracing::warn!(%error, "Audio device callback");
            if !matches!(
                error.kind(),
                cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied
            ) {
                monitor.failed.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_that_does_not_ask_any_more_is_quiet() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut asked = Asked(0, start);
        assert!(!asked.quiet(0, at(2)), "it may take a moment to begin");
        assert!(!asked.quiet(7, at(20)), "nobody looked for a while");
        assert!(!asked.quiet(7, at(23)));
        assert!(asked.quiet(7, at(24)));
        assert!(!asked.quiet(8, at(60)), "it goes on");
    }

    #[test]
    fn seek_discards_queued_audio_and_underruns_hold_the_dac_clock() {
        let (mut writer, ring) = RingBuffer::new(4);
        let monitor = Arc::new(Monitor {
            gain: AtomicU32::new(1.0_f32.to_bits()),
            ..Monitor::default()
        });
        let mut sink = Sink {
            ring,
            monitor: monitor.clone(),
            epoch: 0,
            offset: 0,
            consumed: 0,
        };
        for (epoch, value) in [(1, 0.25), (2, 0.75)] {
            let mut chunk = writer.write_chunk(1).unwrap();
            let block = &mut chunk.as_mut_slices().0[0];
            block.epoch = epoch;
            block.len = 3;
            block.samples[..3].fill([value; 2]);
            chunk.commit_all();
        }
        let mut mono = [0.0; 2];
        monitor.epoch.store(1, Ordering::Release);
        sink.pull(&mut mono, 1, 1_000_000);
        assert_eq!(mono, [0.25; 2]);
        monitor.epoch.store(2, Ordering::Release);
        sink.pull(&mut mono, 1, 3_000_000);
        assert_eq!(mono, [0.75; 2]);
        sink.pull(&mut mono, 1, 5_000_000);
        assert_eq!(mono, [0.75, 0.0]);
        assert_eq!(monitor.clock.heard(2, 2_500_000, 1000), 0);
        assert_eq!(monitor.clock.heard(2, 4_000_000, 1000), 1);
        assert_eq!(monitor.clock.heard(2, 8_000_000, 1000), 3);

        // The meter keeps the loudest block until it reads it.
        let peak = |i: usize| f32::from_bits(monitor.peaks[i].swap(0, Ordering::Relaxed));
        assert_eq!([peak(0), peak(1)], [0.75, 0.75]);
        // The master fader changes the actual samples. Meters see each peak before clipping.
        monitor.gain.store(2.0_f32.to_bits(), Ordering::Relaxed);
        let mut chunk = writer.write_chunk(1).unwrap();
        let block = &mut chunk.as_mut_slices().0[0];
        block.epoch = 2;
        block.len = 1;
        block.samples[0] = [-0.75, 0.25];
        chunk.commit_all();
        let mut stereo = [0.0; 2];
        sink.pull(&mut stereo, 2, 9_000_000);
        assert_eq!(stereo, [-1.0, 0.5]);
        assert_eq!([peak(0), peak(1)], [1.5, 0.5]);

        // Routing changes on the existing stream. The two sources may share an output.
        for (routing, expected) in [(3, [0.5, -1.0]), (1, [0.0, -1.0]), (2, [-1.0, 0.0])] {
            monitor.routing.store(routing, Ordering::Relaxed);
            let mut chunk = writer.write_chunk(1).unwrap();
            let block = &mut chunk.as_mut_slices().0[0];
            block.epoch = 2;
            block.len = 1;
            block.samples[0] = [-0.75, 0.25];
            chunk.commit_all();
            sink.pull(&mut stereo, 2, 10_000_000);
            assert_eq!(stereo, expected);
        }
    }

    /// Windows does not open "the default device" while a thread of the system's pool is
    /// single-threaded (#2820): it is opened by its name then. In a process of its own, whose
    /// pool stays like that; nothing without an output device.
    #[cfg(windows)]
    #[test]
    #[ignore = "leaves the process's thread pool single-threaded, needs an output device"]
    fn the_default_output_opens_whatever_the_systems_threads_are() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        use windows::Win32::System::Threading::{
            PTP_CALLBACK_INSTANCE, TrySubmitThreadpoolCallback,
        };
        unsafe extern "system" fn single(_: PTP_CALLBACK_INSTANCE, _: *mut std::ffi::c_void) {
            // SAFETY: no reserved pointer; never undone, as cpal does it.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let before = AudioOutput::open().expect("an output device");
        assert_eq!(before.by_name(), None);
        // SAFETY: a callback without context.
        unsafe { TrySubmitThreadpoolCallback(Some(single), None, None) }.unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let after = AudioOutput::open().unwrap();
        assert!(is_default(after.by_name().expect("opened by its name")));
    }

    /// Cued: silent, the sound from before the seek gives its place in the
    /// ring to the new one, which then plays from its first sample.
    #[test]
    fn a_held_output_keeps_the_new_sound_and_lets_go_of_the_old() {
        let (mut writer, ring) = RingBuffer::new(2);
        let monitor = Arc::new(Monitor {
            gain: AtomicU32::new(1.0_f32.to_bits()),
            ..Monitor::default()
        });
        let mut sink = Sink {
            ring,
            monitor: monitor.clone(),
            epoch: 0,
            offset: 0,
            consumed: 0,
        };
        let mut write = |epoch, value| {
            let mut chunk = writer.write_chunk(1).unwrap();
            let block = &mut chunk.as_mut_slices().0[0];
            block.epoch = epoch;
            block.len = 2;
            block.samples[..2].fill([value; 2]);
            chunk.commit_all();
        };
        // Full of the old sound.
        write(1, 0.25);
        write(1, 0.25);
        monitor.epoch.store(2, Ordering::Release);
        monitor.held.store(true, Ordering::Release);
        let mut mono = [1.0; 2];
        sink.pull(&mut mono, 1, 0);
        assert_eq!(mono, [0.0; 2]);
        write(2, 0.5);
        write(2, 0.75);
        sink.pull(&mut mono, 1, 1000);
        assert_eq!(mono, [0.0; 2]);
        assert_eq!(monitor.clock.heard(2, 1_000_000_000, 1000), 0);
        monitor.held.store(false, Ordering::Release);
        sink.pull(&mut mono, 1, 2000);
        assert_eq!(mono, [0.5; 2]);
        sink.pull(&mut mono, 1, 3000);
        assert_eq!(mono, [0.75; 2]);
    }

    #[test]
    fn muted_monitor_keeps_consuming_pcm_and_recovers_its_gain() {
        let (mut writer, ring) = RingBuffer::new(1);
        let monitor = Arc::new(Monitor {
            gain: AtomicU32::new(0.5_f32.to_bits()),
            ..Monitor::default()
        });
        let mut sink = Sink {
            ring,
            monitor: monitor.clone(),
            epoch: 0,
            offset: 0,
            consumed: 0,
        };
        let mut chunk = writer.write_chunk(1).unwrap();
        let block = &mut chunk.as_mut_slices().0[0];
        block.len = 4;
        block.samples[..4].fill([0.5, -0.5]);
        chunk.commit_all();
        let mut stereo = [1.; 4];
        monitor.muted.store(true, Ordering::Relaxed);
        sink.pull(&mut stereo, 2, 0);
        assert_eq!(stereo, [0.; 4]);
        assert_eq!(sink.consumed, 2);
        monitor.muted.store(false, Ordering::Relaxed);
        sink.pull(&mut stereo, 2, 1000);
        assert_eq!(stereo, [0.25, -0.25, 0.25, -0.25]);
        assert_eq!(sink.consumed, 4);
    }
}
