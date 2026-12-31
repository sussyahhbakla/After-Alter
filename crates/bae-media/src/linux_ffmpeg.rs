//! Movies written and cut on Linux, and compressed sound files, by an `ffmpeg` program: the
//! distribution's, or one that came with BAE ([`candidates`]). It runs as a process of its
//! own, so any version of it works, and nothing of it is in BAE. Movies are read by the
//! decoder component, as on the other systems ([`crate::component`]).

use std::io::{self, BufWriter, PipeWriter, Read as _, Write as _};
use std::os::fd::AsRawFd as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use crate::audio::AudioBuffer;
use crate::export::{
    AudioEncodeSettings, EncodeOutput, EncodeSettings, EncodeStats, Encoder, EncoderFormat,
    ProResProfile, VideoCodec, check_frame_size, convert_frame_cow,
};
use crate::frame::{CpuFrame, FrameRequest, PixelFormat};
use crate::meta::{AlphaMode, MatrixCoefficients, MediaInfo, MediaKind, VideoInfo};
use crate::mp4::Picture;
use crate::source::{MediaError, MediaFormats, MediaSource, OpenOptions};
use crate::time::FrameRate;
use crate::trim::{PartSound, TrimMode, TrimPlan, TrimRequest, TrimResult, Trimmer, plan_trim};
use crate::yuv;

const MISSING: &str = "Exporting this format needs FFmpeg, which is not installed. Install it and render again. CachyOS, Arch: sudo pacman -S ffmpeg. Ubuntu, Debian: sudo apt install ffmpeg. Fedora: sudo dnf install ffmpeg.";
const LIMITED: &str = "The installed FFmpeg cannot write this format. Install a complete FFmpeg (on Fedora the one of RPM Fusion) and render again, or choose another format.";
const NO_ALPHA: &str =
    "HEVC movies written on Linux have no alpha channel. Choose ProRes 4444, or no alpha channel.";
const STUCK: &str =
    "FFmpeg stopped answering, so the movie could not be finished. Render it again.";

/// How long `ffmpeg` may do nothing at all once the render was stopped.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// The program at `path`, told what every call is told.
fn ffmpeg(path: &Path) -> Command {
    let mut command = Command::new(path);
    // Its messages are looked at.
    command
        .env("LC_ALL", "C")
        .args(["-hide_banner", "-v", "error", "-y"]);
    // SAFETY: both calls may be made between fork and exec.
    unsafe {
        command.pre_exec(|| {
            // It would get the signals that this thread holds back, and never end by one.
            let mut none = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            match libc::sigprocmask(libc::SIG_SETMASK, &none, std::ptr::null_mut()) {
                0 => Ok(()),
                _ => Err(io::Error::last_os_error()),
            }
        });
    }
    command
}

/// A file as the program is told of it: `a:b.mp4` alone would be a protocol, `-a.mp4` an option.
fn named(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

/// `ffmpeg` could not be started.
fn not_started(error: io::Error) -> MediaError {
    tracing::warn!("ffmpeg: {error}");
    MediaError::NoEncoder(MISSING)
}

/// The encoders BAE uses for `codec`, by their names in the program, the best first.
fn encoders(codec: VideoCodec) -> &'static [&'static str] {
    match codec {
        VideoCodec::H264 => &["libx264", "libopenh264"],
        VideoCodec::Hevc => &["libx265"],
        VideoCodec::ProRes(_) => &["prores_ks"],
        _ => &[],
    }
}

/// The same for the sound of a file: `codec` as in [`AudioEncodeSettings`].
fn sound_encoders(codec: &str) -> &'static [&'static str] {
    match codec {
        "aac" => &["aac"],
        "mp3" => &["libmp3lame"],
        _ => &[],
    }
}

/// Every encoder BAE asks for.
const ENCODERS: [&str; 6] = [
    "libx264",
    "libopenh264",
    "libx265",
    "prores_ks",
    "aac",
    "libmp3lame",
];

/// What is missing to write `codec`, as far as is known.
pub(crate) fn missing(codec: VideoCodec) -> Option<&'static str> {
    lacking(encoders(codec))
}

/// What is missing to write a sound file with `codec`, as far as is known.
pub(crate) fn missing_for_sound(codec: &str) -> Option<&'static str> {
    lacking(sound_encoders(codec))
}

/// Asked in every frame, so the programs are started on a thread.
fn lacking(encoders: &'static [&'static str]) -> Option<&'static str> {
    static ASKING: AtomicBool = AtomicBool::new(false);
    let known = Programs::known();
    if known.as_ref().is_none_or(|p| !p.holds(encoders)) && !ASKING.swap(true, Ordering::AcqRel) {
        let had = known.as_ref().map(|p| p.programs.clone());
        let asked = std::thread::Builder::new()
            .name("bae-ffmpeg".into())
            .spawn(move || {
                let found = Programs::get(encoders);
                ASKING.store(false, Ordering::Release);
                if had.as_ref() != Some(&found.programs) {
                    bae_gpu::warm_up::request_redraw();
                }
            });
        if asked.is_err() {
            ASKING.store(false, Ordering::Release);
        }
    }
    known.and_then(|programs| programs.with(encoders).err())
}

/// A program, and which of [`ENCODERS`] it has.
#[derive(Clone, Debug, PartialEq)]
struct Program {
    path: PathBuf,
    encoders: Vec<&'static str>,
}

/// The programs there are, in the order of [`candidates`].
struct Programs {
    asked: Instant,
    programs: Vec<Program>,
}

static PROGRAMS: Mutex<Option<Arc<Programs>>> = Mutex::new(None);

impl Programs {
    /// What was found the last time, however long ago.
    fn known() -> Option<Arc<Self>> {
        PROGRAMS.lock().clone()
    }

    /// Asks them, unless that was done and they have what is wanted; one thread at a time.
    fn get(encoders: &[&'static str]) -> Arc<Self> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock();
        if let Some(known) = Self::known().filter(|p| p.holds(encoders)) {
            return known;
        }
        let ask = |path: PathBuf| {
            let list = ffmpeg(&path).arg("-encoders").stdin(Stdio::null()).output();
            let list = list.inspect_err(|e| tracing::debug!("{}: {e}", path.display()));
            let encoders = in_list(&String::from_utf8_lossy(&list.ok()?.stdout));
            Some(Program { path, encoders })
        };
        let named = std::env::var_os("BAE_FFMPEG").filter(|v| !v.is_empty());
        let candidates = candidates(named.map(PathBuf::from), &crate::component::folders());
        let found = Arc::new(Self {
            programs: candidates.into_iter().filter_map(ask).collect(),
            asked: Instant::now(),
        });
        *PROGRAMS.lock() = Some(found.clone());
        found
    }

    /// While the best of `encoders` (or, with none, any program) is missing they are asked
    /// again every few seconds: it may be installed meanwhile.
    fn holds(&self, encoders: &[&'static str]) -> bool {
        let has = match encoders.first() {
            Some(best) => self.with(&[best]).is_ok(),
            None => !self.programs.is_empty(),
        };
        has || self.asked.elapsed() < Duration::from_secs(3)
    }

    /// The program that has the first of `encoders` any of them has, and which that is; or what
    /// is missing. (One that came with BAE can lack x264, which the system's has.)
    fn with(&self, encoders: &[&'static str]) -> Result<(&Path, &'static str), &'static str> {
        let found = encoders.iter().find_map(|name| {
            let has = |p: &&Program| p.encoders.contains(name);
            Some((self.programs.iter().find(has)?.path.as_path(), *name))
        });
        found.ok_or(match self.programs.is_empty() {
            true => MISSING,
            false => LIMITED,
        })
    }
}

/// The programs to ask: the one that is `named` and no other; else those in the `folders`, where
/// the libraries are looked for, too, and the system's.
fn candidates(named: Option<PathBuf>, folders: &[PathBuf]) -> Vec<PathBuf> {
    let within = |folder: &PathBuf| {
        let places = ["bin/ffmpeg", "ffmpeg"].map(|name| folder.join(name));
        places.into_iter().find(|p| p.is_file())
    };
    if let Some(named) = named {
        // (A folder can have the libraries only.)
        match named.is_dir() {
            true if within(&named).is_none() => {}
            true => return within(&named).into_iter().collect(),
            false => return vec![named],
        }
    }
    let own = folders.iter().filter_map(within);
    own.chain([PathBuf::from("ffmpeg")]).collect()
}

/// `list`: lines like ` V....D libx264   libx264 H.264 / AVC (codec h264)`.
fn in_list(list: &str) -> Vec<&'static str> {
    let names: Vec<_> = list
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();
    let has = |name: &&'static str| names.contains(name);
    ENCODERS.into_iter().filter(has).collect()
}

/// A running `ffmpeg`. Dropped, it is ended.
struct Running {
    child: Child,
    /// What it says is read as it comes: it would stop at a full pipe.
    said: Option<JoinHandle<String>>,
    /// Set when the user stops the render.
    stop: Option<Arc<AtomicBool>>,
    /// Since when it has done nothing after that, and how long it had computed by then.
    idle: Option<(Instant, u64)>,
    given_up: bool,
}

impl Running {
    fn start(command: &mut Command) -> Result<Self, MediaError> {
        let mut child = command
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(not_started)?;
        if let Some(input) = &child.stdin {
            // A frame does not fit in the 64 KiB a pipe has. And it does not wait: `write` does,
            // which also looks after the program. (That one's end of it stays as it is.)
            // SAFETY: the pipe's own descriptor; it stays as it is where that fails.
            unsafe {
                libc::fcntl(input.as_raw_fd(), libc::F_SETPIPE_SZ, 1 << 20);
                libc::fcntl(input.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
            }
        }
        let mut errors = child.stderr.take().expect("piped");
        let said = std::thread::spawn(move || {
            let mut said = Vec::new();
            let _ = errors.read_to_end(&mut said);
            String::from_utf8_lossy(&said).into_owned()
        });
        Ok(Self {
            child,
            said: Some(said),
            stop: None,
            idle: None,
            given_up: false,
        })
    }

    /// Looks after it while it is waited for: one that does nothing any more once the render
    /// was stopped is ended. (Else Stop would wait for it like everybody.)
    fn look_after(&mut self) {
        let stopped = self.stop.as_ref().map(|s| s.load(Ordering::Relaxed));
        if self.given_up || stopped != Some(true) {
            return;
        }
        let computed = self.computed();
        match self.idle {
            Some((since, before)) if before == computed => {
                if since.elapsed() > PATIENCE {
                    tracing::warn!("ffmpeg does nothing any more and is ended");
                    self.given_up = true;
                    let _ = self.child.kill();
                }
            }
            _ => self.idle = Some((Instant::now(), computed)),
        }
    }

    /// How long it has computed so far, in the system's unit.
    fn computed(&self) -> u64 {
        let stat = std::fs::read_to_string(format!("/proc/{}/stat", self.child.id()));
        // (The program's name can hold anything; it is in brackets.)
        let times = stat.ok().and_then(|stat| {
            let fields = stat.rsplit_once(')')?.1.split_whitespace();
            fields.skip(11).take(2).map(|t| t.parse::<u64>().ok()).sum()
        });
        times.unwrap_or_default()
    }

    /// Waits until it ends; what went wrong with the file `path` it writes.
    fn end(&mut self, path: &Path) -> Result<(), MediaError> {
        // No more pictures come.
        self.child.stdin = None;
        let status = loop {
            match self.child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(error) => return Err(MediaError::write(path, error)),
            }
            self.look_after();
        };
        let said = self.said.take().and_then(|s| s.join().ok());
        let said = said.unwrap_or_default();
        if status.success() {
            return Ok(());
        }
        if self.given_up {
            return Err(MediaError::NoEncoder(STUCK));
        }
        let kinds = [
            ("No space left on device", io::ErrorKind::StorageFull),
            ("Disk quota exceeded", io::ErrorKind::QuotaExceeded),
            ("Permission denied", io::ErrorKind::PermissionDenied),
            ("Read-only file system", io::ErrorKind::ReadOnlyFilesystem),
        ];
        if let Some((_, kind)) = kinds.iter().find(|(text, _)| said.contains(text)) {
            return Err(MediaError::write(path, (*kind).into()));
        }
        Err(MediaError::Platform {
            framework: "ffmpeg",
            message: match said.trim() {
                "" => status.to_string(),
                said => said.to_owned(),
            },
        })
    }
}

/// Its standard input.
impl io::Write for Running {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        loop {
            let Some(input) = &mut self.child.stdin else {
                return Err(io::ErrorKind::BrokenPipe.into());
            };
            match input.write(bytes) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let mut room = libc::pollfd {
                        fd: input.as_raw_fd(),
                        events: libc::POLLOUT,
                        revents: 0,
                    };
                    // SAFETY: one entry, which is this function's own.
                    unsafe { libc::poll(&mut room, 1, 250) };
                    self.look_after();
                }
                done => return done,
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // (Both do nothing where it has ended.)
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

// ---- encoder ---------------------------------------------------------------

/// H.264, HEVC and ProRes movies.
pub struct FfmpegWriterFormat;

impl EncoderFormat for FfmpegWriterFormat {
    fn id(&self) -> &str {
        "ffmpeg-program"
    }

    /// Also without the program: [`Self::create`] says what is missing, before
    /// the first frame.
    fn supports(&self, settings: &EncodeSettings) -> bool {
        matches!(
            settings.codec,
            VideoCodec::H264 | VideoCodec::Hevc | VideoCodec::ProRes(_)
        )
    }

    fn create(&self, settings: &EncodeSettings) -> Result<Box<dyn Encoder>, MediaError> {
        FfmpegEncoder::new(settings).map(|e| Box::new(e) as Box<dyn Encoder>)
    }
}

/// How the frames go to `ffmpeg`. Y'CbCr is made here, by what the Mac's encoder
/// gets it from: half the bytes, on several threads, and the same colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    Nv12,
    P010,
    /// ProRes: `ffmpeg` makes 4:2:2 and 4:4:4 of it.
    Rgba64,
}

impl Layout {
    fn of(settings: &EncodeSettings) -> Self {
        match settings.codec {
            VideoCodec::ProRes(_) => Self::Rgba64,
            _ if settings.bit_depth > 8 => Self::P010,
            _ => Self::Nv12,
        }
    }

    /// What it is made from.
    fn from(self) -> PixelFormat {
        match self {
            Self::Nv12 => PixelFormat::Bgra8,
            Self::P010 => PixelFormat::Rgba16Float,
            Self::Rgba64 => PixelFormat::Rgba16,
        }
    }
}

struct FfmpegEncoder {
    settings: EncodeSettings,
    layout: Layout,
    alpha: AlphaMode,
    /// The frame that is being sent, as [`Layout::Nv12`].
    planes: Vec<u8>,
    running: BufWriter<Running>,
    /// The sound goes to `ffmpeg` on a thread: it takes picture and sound in
    /// the order it needs them.
    sound: Option<mpsc::Sender<Vec<u8>>>,
    frames: u64,
    stats: EncodeStats,
}

impl FfmpegEncoder {
    fn new(settings: &EncodeSettings) -> Result<Self, MediaError> {
        let encoders = encoders(settings.codec);
        let programs = Programs::get(encoders);
        let (program, encoder) = programs.with(encoders).map_err(MediaError::NoEncoder)?;
        if settings.codec == VideoCodec::Hevc && settings.has_alpha() {
            return Err(MediaError::NoEncoder(NO_ALPHA));
        }
        if let Some(folder) = settings.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(folder).map_err(|e| MediaError::write(folder, e))?;
        }
        let layout = Layout::of(settings);
        let alpha = match settings.has_alpha() {
            true => settings.alpha,
            false => AlphaMode::Opaque,
        };
        tracing::info!("the movie is written by {} ({encoder})", program.display());
        let mut command = ffmpeg(program);
        arguments(&mut command, settings, layout, encoder);
        command.stdin(Stdio::piped());
        let sound = match &settings.audio {
            Some(_) => Some(sound_pipe(&mut command)?),
            None => None,
        };
        let running = Running::start(&mut command)?;
        // (With it goes the end of the sound's pipe that is `ffmpeg`'s.)
        drop(command);
        Ok(Self {
            settings: EncodeSettings {
                constant_bit_rate: holds_the_rate(settings, encoder),
                ..settings.clone()
            },
            layout,
            alpha,
            planes: Vec::new(),
            running: BufWriter::with_capacity(1 << 20, running),
            sound,
            frames: 0,
            stats: EncodeStats {
                threads: 1,
                ..Default::default()
            },
        })
    }

    /// Sends a frame of BGRA rows `stride` bytes apart as [`Layout::Nv12`].
    fn send_nv12(&mut self, bytes: &[u8], stride: usize) -> Result<(), MediaError> {
        let size = [self.settings.width, self.settings.height];
        let [width, height] = size.map(|v| v as usize);
        let start = Instant::now();
        let mut planes = std::mem::take(&mut self.planes);
        planes.resize(width * height * 3 / 2, 0);
        let (luma, chroma) = planes.split_at_mut(width * height);
        let out = yuv::Nv12 {
            luma,
            luma_stride: width,
            chroma,
            chroma_stride: width,
        };
        yuv::nv12_from_bgra(bytes, stride, size, self.settings.color.movie_matrix(), out);
        self.stats.encode += start.elapsed();
        let sent = self.send(std::iter::once(planes.as_slice()));
        self.planes = planes;
        sent
    }

    /// Sends a frame's rows.
    fn send<'a>(&mut self, mut rows: impl Iterator<Item = &'a [u8]>) -> Result<(), MediaError> {
        let start = Instant::now();
        let path = &self.settings.path;
        let sent = rows
            .try_for_each(|row| self.running.write_all(row))
            .and_then(|()| self.running.flush());
        if let Err(error) = sent {
            // It ended: why is in what it said.
            self.sound = None;
            self.running.get_mut().end(path)?;
            return Err(MediaError::write(path, error));
        }
        self.frames += 1;
        self.stats.encode += start.elapsed();
        Ok(())
    }
}

/// Gives `command` a pipe as descriptor 3, for the sound; what is sent to the
/// returned end is written there.
fn sound_pipe(command: &mut Command) -> Result<mpsc::Sender<Vec<u8>>, MediaError> {
    let failed = |e: io::Error| MediaError::Platform {
        framework: "ffmpeg",
        message: format!("no pipe for the sound: {e}"),
    };
    let (theirs, mut ours): (_, PipeWriter) = io::pipe().map_err(failed)?;
    // SAFETY: both calls may be made between fork and exec, on a descriptor the
    // closure owns.
    unsafe {
        command.pre_exec(move || {
            let from = theirs.as_raw_fd();
            // (The copy stays open in the program, the original does not.)
            let done = match from {
                3 => libc::fcntl(3, libc::F_SETFD, 0),
                _ => libc::dup2(from, 3),
            };
            match done {
                -1 => Err(io::Error::last_os_error()),
                _ => Ok(()),
            }
        });
    }
    let (sender, sounds) = mpsc::channel::<Vec<u8>>();
    std::thread::Builder::new()
        .name("bae-movie-sound".into())
        .spawn(move || {
            // (Where `ffmpeg` ended the frames say so.)
            for sound in sounds {
                if ours.write_all(&sound).is_err() {
                    break;
                }
            }
        })
        .map_err(failed)?;
    Ok(sender)
}

/// How `ffmpeg`'s AAC encoder chooses: the other way, usual in some versions, is a hundred
/// times less exact.
const AAC: [&str; 2] = ["-aac_coder", "twoloop"];

/// What `ffmpeg` is told for the movie `settings`: frames of `layout` on its
/// standard input, sound on descriptor 3.
fn arguments(command: &mut Command, settings: &EncodeSettings, layout: Layout, encoder: &str) {
    let FrameRate { num, den } = settings.frame_rate;
    // Code points (H.273); BT.709 where the output names none, as on the Mac.
    let or_709 = |code: u8| if code == 2 { 1 } else { code }.to_string();
    let matrix = settings.color.movie_matrix();
    let tags = [
        (
            "-color_primaries",
            or_709(settings.color.primaries.to_cicp()),
        ),
        ("-color_trc", or_709(settings.color.transfer.to_cicp())),
        ("-colorspace", matrix.to_cicp().to_string()),
        ("-color_range", "tv".to_owned()),
    ];
    let colours = |command: &mut Command| {
        for (name, value) in &tags {
            command.args([*name, value.as_str()]);
        }
    };
    let name = match layout {
        Layout::Nv12 => "nv12",
        Layout::P010 => "p010le",
        Layout::Rgba64 => "rgba64le",
    };
    command.args(["-f", "rawvideo", "-pix_fmt", name]);
    let mut filters = Vec::new();
    if layout == Layout::Rgba64 {
        // The matrix has to be named: by itself it is BT.601 for every size in
        // older versions (4.4 in Ubuntu 22.04), and what `-colorspace` says is
        // only written into the file.
        let name = match matrix {
            MatrixCoefficients::Bt601 => "bt601",
            MatrixCoefficients::Bt2020Ncl | MatrixCoefficients::Bt2020Cl => "bt2020",
            _ => "bt709",
        };
        filters.push(format!(
            "scale=in_range=pc:out_range=tv:out_color_matrix={name}\
             :flags=bicubic+full_chroma_inp+accurate_rnd"
        ));
        // What the ProRes frames say of themselves, in older versions.
        let [primaries, transfer, matrix, _] = &tags;
        filters.push(format!(
            "setparams=color_primaries={}:color_trc={}:colorspace={}",
            primaries.1, transfer.1, matrix.1
        ));
    } else {
        // Told what it gets as well, or newer versions convert it.
        colours(command);
    }
    command
        .args(["-s", &format!("{}x{}", settings.width, settings.height)])
        .args(["-r", &format!("{num}/{den}"), "-i", "pipe:0"]);
    if let Some(sound) = &settings.audio {
        // Up to version 8.0 it reads seconds of sound to learn when it begins (at 0), and no
        // picture meanwhile. It would wait for the sound and BAE for room for the picture.
        command
            .args(["-max_ts_probe", "0"])
            .args(["-f", "f32le", "-ar", &sound.sample_rate.to_string()])
            .args(["-ac", &sound.channels.to_string(), "-i", "pipe:3"])
            .args(["-map", "0:v", "-map", "1:a", "-c:a", &sound.codec]);
        if sound.codec == "aac" {
            command.args(["-b:a", "192k"]).args(AAC);
        }
    }
    if !settings.pixel_aspect.is_square() {
        let (num, den) = (settings.pixel_aspect.num, settings.pixel_aspect.den);
        filters.push(format!("setsar={num}/{den}"));
    }
    if !filters.is_empty() {
        command.args(["-vf", &filters.join(",")]);
    }
    command.args(["-c:v", encoder]);
    colours(command);

    let deep = settings.bit_depth > 8;
    // CRF: 18 and 20 are what these encoders show no loss at.
    let quality = |best: f32, usual: u32| {
        let of = |q: f32| (best + (1.0 - q.clamp(0.0, 1.0)) * 14.0).round() as u32;
        settings.quality.map_or(usual, of).to_string()
    };
    let crf = match (settings.codec, encoder) {
        (VideoCodec::H264, "libx264") => {
            command.args(["-pix_fmt", "nv12", "-preset", "faster"]);
            Some(quality(14.0, 18))
        }
        (VideoCodec::H264, _) => {
            command.args(["-pix_fmt", "yuv420p"]);
            None
        }
        (VideoCodec::Hevc, _) => {
            let layout = if deep { "yuv420p10le" } else { "yuv420p" };
            command
                .args(["-pix_fmt", layout, "-preset", "fast", "-tag:v", "hvc1"])
                .args(["-x265-params", "log-level=error"]);
            Some(quality(16.0, 20))
        }
        (codec, _) => {
            let (profile, layout) = match codec {
                VideoCodec::ProRes(ProResProfile::Proxy) => ("0", "yuv422p10le"),
                VideoCodec::ProRes(ProResProfile::Lt) => ("1", "yuv422p10le"),
                VideoCodec::ProRes(ProResProfile::Standard) => ("2", "yuv422p10le"),
                VideoCodec::ProRes(ProResProfile::P4444) => ("4", "444"),
                VideoCodec::ProRes(ProResProfile::P4444Xq) => ("5", "444"),
                _ => ("3", "yuv422p10le"),
            };
            let layout = match (layout, settings.has_alpha()) {
                ("444", true) => "yuva444p10le",
                ("444", false) => "yuv444p10le",
                (layout, _) => layout,
            };
            command
                .args(["-pix_fmt", layout, "-profile:v", profile])
                .args(["-vendor", "apl0"]);
            None
        }
    };
    if matches!(settings.codec, VideoCodec::H264 | VideoCodec::Hevc) {
        // (What Windows' encoder gets where none is asked for.)
        let rate = settings.bit_rate.unwrap_or(16_000_000);
        match (settings.bit_rate, crf) {
            (None, Some(crf)) => {
                command.args(["-crf", &crf]);
            }
            _ => {
                command.args(["-b:v", &rate.to_string()]);
            }
        }
        if holds_the_rate(settings, encoder) {
            let rate = rate.to_string();
            command
                .args(["-minrate", &rate, "-maxrate", &rate, "-bufsize", &rate])
                .args(match encoder {
                    "libx265" => ["-x265-params", "log-level=error:strict-cbr=1"],
                    // (Filled up where a picture needs less.)
                    _ => ["-x264-params", "nal-hrd=cbr"],
                });
        }
    }
    if let Some(distance) = settings.effective_keyframe_interval() {
        command.args(["-g", &distance.to_string()]);
    }
    if let Some(timecode) = settings.start_timecode {
        command.args(["-timecode", &timecode.to_string()]);
    }
    let mp4 = settings
        .path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
    if mp4 {
        command.args(["-movflags", "+faststart"]);
    }
    command.arg(named(&settings.path));
}

/// Whether the movie gets the same bit rate all the time.
fn holds_the_rate(settings: &EncodeSettings, encoder: &str) -> bool {
    settings.constant_bit_rate
        && settings.bit_rate.is_some()
        && matches!(encoder, "libx264" | "libx265")
}

impl Encoder for FfmpegEncoder {
    fn settings(&self) -> &EncodeSettings {
        &self.settings
    }

    fn input_format(&self) -> Option<(PixelFormat, AlphaMode)> {
        Some((self.layout.from(), self.alpha))
    }

    fn push_frame(&mut self, frame: &CpuFrame) -> Result<(), MediaError> {
        check_frame_size(&self.settings, frame)?;
        let frame = convert_frame_cow(frame, self.layout.from(), self.alpha);
        match self.layout {
            Layout::Nv12 => self.send_nv12(&frame.data, frame.width as usize * 4),
            Layout::P010 => {
                let mut color = self.settings.color.clone();
                color.matrix = color.movie_matrix();
                let planes = yuv::p010_from_rgba_half(&frame, &color);
                self.send(std::iter::once(planes.as_slice()))
            }
            Layout::Rgba64 => self.send(std::iter::once(frame.data.as_slice())),
        }
    }

    fn push_mapped_rows(
        &mut self,
        format: PixelFormat,
        alpha: AlphaMode,
        size: [u32; 2],
        stride: usize,
        bytes: &[u8],
    ) -> Result<bool, MediaError> {
        let row = size[0] as usize * format.bytes_per_pixel() as usize;
        let rows = size[1] as usize;
        if format != self.layout.from()
            || self.layout == Layout::P010
            || size != [self.settings.width, self.settings.height]
            || (self.alpha != AlphaMode::Opaque && alpha != self.alpha)
            || stride < row
            || bytes.len() < stride * (rows - 1) + row
        {
            return Ok(false);
        }
        match self.layout {
            Layout::Nv12 => self.send_nv12(bytes, stride)?,
            _ => self.send(bytes.chunks(stride).take(rows).map(|r| &r[..row]))?,
        }
        Ok(true)
    }

    fn push_audio(&mut self, audio: &AudioBuffer) -> Result<(), MediaError> {
        let Some(settings) = &self.settings.audio else {
            return Err(MediaError::Unsupported(
                "audio pushed to an encoder without an audio track".into(),
            ));
        };
        settings.validate_input(audio)?;
        if let Some(sound) = &self.sound {
            let bytes = audio.samples.iter().flat_map(|s| s.to_le_bytes()).collect();
            // (Where `ffmpeg` ended the next frame says why.)
            let _ = sound.send(bytes);
        }
        Ok(())
    }

    fn end_audio(&mut self) -> Result<(), MediaError> {
        self.sound = None;
        Ok(())
    }

    fn stop_with(&mut self, stop: Arc<AtomicBool>) {
        self.running.get_mut().stop = Some(stop);
    }

    fn frames_written(&self) -> u64 {
        self.frames
    }

    fn finish(mut self: Box<Self>) -> Result<EncodeOutput, MediaError> {
        let start = Instant::now();
        self.sound = None;
        self.running.get_mut().end(&self.settings.path)?;
        self.stats.write += start.elapsed();
        self.stats.bytes = self.bytes_written();
        Ok(EncodeOutput {
            files: vec![self.settings.path.clone()],
            frames: self.frames,
            stats: self.stats,
        })
    }

    fn abort(self: Box<Self>) {
        let path = self.settings.path.clone();
        drop(self);
        let _ = std::fs::remove_file(path);
    }
}

// ---- sound files -----------------------------------------------------------

/// An M4A (AAC) or MP3 file, as the encoders of the other systems write it.
pub(crate) struct AudioFile {
    running: Running,
    path: PathBuf,
}

impl AudioFile {
    pub fn new(
        path: &Path,
        settings: &AudioEncodeSettings,
        bits_per_second: u32,
    ) -> Result<Self, MediaError> {
        let encoders = sound_encoders(&settings.codec);
        let programs = Programs::get(encoders);
        let (program, encoder) = programs.with(encoders).map_err(MediaError::NoEncoder)?;
        tracing::info!("the sound is written by {} ({encoder})", program.display());
        let mut command = ffmpeg(program);
        command
            .args(["-f", "f32le", "-ar", &settings.sample_rate.to_string()])
            .args(["-ac", &settings.channels.to_string(), "-i", "pipe:0"])
            .args(["-c:a", encoder, "-b:a", &bits_per_second.to_string()]);
        if encoder == "aac" {
            command.args(AAC).args(["-movflags", "+faststart"]);
        }
        Ok(Self {
            running: Running::start(command.arg(named(path)).stdin(Stdio::piped()))?,
            path: path.to_owned(),
        })
    }

    pub fn append(&mut self, audio: &AudioBuffer) -> Result<(), MediaError> {
        let bytes: Vec<u8> = audio.samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.running.write_all(&bytes).or_else(|error| {
            // It ended: why is in what it said.
            self.running.end(&self.path)?;
            Err(MediaError::write(&self.path, error))
        })
    }

    pub fn finish(mut self, path: &Path) -> Result<(), MediaError> {
        self.running.end(path)
    }
}

// ---- trimmer ---------------------------------------------------------------

/// Cuts clips out of movies: whole keyframe groups copied, or the exact frames
/// encoded again.
pub struct FfmpegTrimmer;

impl Trimmer for FfmpegTrimmer {
    fn id(&self) -> &str {
        "ffmpeg-program"
    }

    /// Without the program the movie goes into the package whole.
    fn supports(&self, info: &MediaInfo) -> bool {
        info.kind == MediaKind::Movie && !Programs::get(&[]).programs.is_empty()
    }

    fn trim(&self, request: &TrimRequest) -> Result<TrimResult, MediaError> {
        let mut source = MediaFormats::builtin().open(&request.source, &OpenOptions::default())?;
        let info = source.info().clone();
        let rate = info
            .video
            .as_ref()
            .and_then(|v| v.frame_rate)
            .ok_or_else(|| MediaError::Unsupported("movie without a frame rate".into()))?;
        let sync = source.sync_frames();
        let mut plan = plan_trim(&info, sync.as_deref(), request)?;
        let exact = TrimRequest {
            mode: TrimMode::Reencode,
            ..request.clone()
        };
        let exact = plan_trim(&info, None, &exact)?;
        prepare_output(&request.source, &request.output)?;
        if plan.passthrough {
            let copied = match plan.first_frame <= exact.first_frame {
                true => copy(&info, request, &plan, rate),
                false => Err(not_copied("the movie does not show the keyframe before")),
            };
            if let Err(error) = copied {
                let _ = std::fs::remove_file(&request.output);
                if request.mode == TrimMode::Passthrough {
                    return Err(error);
                }
                tracing::warn!(%error, source = %request.source.display(), "clip not copied; encoding it again");
                plan = exact;
            }
        }
        let output = match plan.passthrough {
            true => request.output.clone(),
            false => encode_again(source.as_mut(), request, &plan, rate)?,
        };
        Ok(TrimResult {
            files: vec![output],
            source_range: plan.source_range(rate),
            first_frame: plan.first_frame,
            frame_count: plan.frame_count(),
            passthrough: plan.passthrough,
        })
    }
}

fn prepare_output(source: &Path, output: &Path) -> Result<(), MediaError> {
    if let Some(folder) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|e| MediaError::write(folder, e))?;
    }
    if output.exists() {
        if std::fs::canonicalize(output).ok() == std::fs::canonicalize(source).ok() {
            return Err(MediaError::Unsupported(format!(
                "trimming {} would overwrite it",
                source.display()
            )));
        }
        std::fs::remove_file(output).map_err(|e| MediaError::write(output, e))?;
    }
    Ok(())
}

/// Why a clip cannot be a copy of a part.
fn not_copied(why: &str) -> MediaError {
    MediaError::Unsupported(format!("Copying a part of a movie: {why}"))
}

/// Copies the frames of `plan`, which begin at a keyframe and end before one.
fn copy(
    info: &MediaInfo,
    request: &TrimRequest,
    plan: &TrimPlan,
    rate: FrameRate,
) -> Result<(), MediaError> {
    let count = plan.frame_count();
    // The picture may begin later than the sound.
    let moov = crate::mp4::read_moov(&request.source);
    let shown = moov.as_deref().and_then(crate::mp4::video_range);
    let shown = shown.map_or(0.0, |(start, _)| start as f64 / 1e7);
    let mut first = plan.first_frame as f64 / rate.as_f64();
    let mut length = count as f64 / rate.as_f64();
    let pictures = |moov: &[u8]| crate::mp4::pictures(moov, rate);
    let all = moov.as_deref().and_then(pictures);
    let mut wanted = None;
    if let Some(all) = &all {
        let is_key = |p: &Picture| p.time.sync && p.frame == plan.first_frame;
        let key = all.iter().position(is_key);
        let part = key.and_then(|key| all.get(key..)?.get(..count as usize));
        let part = part.filter(|part| part.last().is_some_and(|p| p.frame == plan.last_frame));
        let part = part.ok_or_else(|| not_copied("its pictures are not one a frame"))?;
        // The program looks for the keyframe by when pictures are decoded, counted from the
        // first one that is shown. Where the movie's edits begin within a group that is later
        // than when the keyframe is shown.
        let begun = all.iter().map(|p| p.time.decode).min().unwrap_or(0);
        let key = part[0].time;
        let late = (key.decode - begun - key.presentation).max(0) as f64 / 1e7;
        first = key.presentation as f64 / 1e7 + late;
        length = (length - late).max(1.0 / rate.as_f64());
        wanted = Some(part);
    }
    // A little after the keyframe: at a time rounded to before it the group
    // before would be copied.
    let start = shown + first + 0.25 / rate.as_f64();
    // How much later than the sound the picture begins is rounded, by up to a millisecond,
    // unless a second has a whole number both of samples and of the picture's units.
    let quicktime = request.output.extension().is_some_and(|e| {
        let kinds = ["mp4", "m4v", "mov"];
        kinds.iter().any(|k| e.eq_ignore_ascii_case(k))
    });
    let sound = info.audio.first().filter(|_| quicktime);
    let scale = moov.as_deref().and_then(crate::mp4::video_timescale);
    let scale = scale.and_then(|scale| common_scale(scale, sound?.sample_rate));

    let programs = Programs::get(&[]);
    let program = programs.programs.first();
    let program = &program.ok_or(MediaError::NoEncoder(MISSING))?.path;
    let run = |scale: Option<i32>| {
        let mut command = ffmpeg(program);
        command
            .args(["-protocol_whitelist", "file"])
            // (Else it is counted from where the first of the two begins.)
            .args(["-seek_timestamp", "1", "-ss", &format!("{start:.6}"), "-i"])
            .arg(named(&request.source))
            .args(["-map", "0:V:0", "-map", "0:a?", "-c", "copy"])
            .args(["-t", &format!("{length:.6}")])
            .args(["-frames:v", &count.to_string()])
            .args(["-avoid_negative_ts", "make_zero"]);
        if let Some(scale) = scale.map(|s| s.to_string()) {
            command.args(["-movie_timescale", &scale, "-video_track_timescale", &scale]);
        }
        command.arg(named(&request.output)).stdin(Stdio::null());
        Running::start(&mut command)?.end(&request.output)
    };
    match run(scale) {
        // (FFmpeg 4.4 does not know the first of the two.)
        Err(_) if scale.is_some() => run(None)?,
        done => done?,
    }

    has_pictures(&request.output, count)?;
    // (Where the first pictures need some from before the keyframe others come along.)
    if let Some(wanted) = wanted {
        let clip = crate::mp4::read_moov(&request.output);
        let clip = clip.as_deref().and_then(pictures).unwrap_or_default();
        let sizes = |pictures: &[Picture]| pictures.iter().map(|p| p.bytes).collect::<Vec<_>>();
        if sizes(&clip) != sizes(wanted) {
            return Err(not_copied("other pictures than these came along"));
        }
    }
    PartSound::check(info, plan, rate, &request.output)
}

/// An error when the clip `path` has more or less than `count` pictures.
fn has_pictures(path: &Path, count: u64) -> Result<(), MediaError> {
    let clip = MediaFormats::builtin().open(path, &OpenOptions::default())?;
    match clip.info().video.as_ref().and_then(|v| v.frame_count) {
        Some(n) if n != count => Err(MediaError::Unsupported(format!(
            "the clip has {n} frames instead of {count}"
        ))),
        _ => Ok(()),
    }
}

/// The smallest time scale both fit into; `None`: more than the program takes.
fn common_scale(picture: u32, sound: u32) -> Option<i32> {
    let (mut a, mut b) = (picture, sound);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let both = u64::from(picture.checked_div(a)?) * u64::from(sound);
    i32::try_from(both).ok().filter(|both| *both > 0)
}

/// Codecs of movies that are made for watching: eight bits, and colour at half the size.
const WATCHED: [&str; 19] = [
    "h264",
    "hevc",
    "av1",
    "vp8",
    "vp9",
    "mpeg1video",
    "mpeg2video",
    "mpeg4",
    "msmpeg4v1",
    "msmpeg4v2",
    "msmpeg4v3",
    "wmv1",
    "wmv2",
    "wmv3",
    "vc1",
    "flv1",
    "vp6f",
    "h263",
    "theora",
];

/// What a part that is not copied is encoded as, and the file for it. A movie made for watching
/// becomes H.264, what H.264 would take something from ProRes, as every movie on the Mac.
/// Neither goes into any file: H.264 comes late in AVI and WMV and lacks the last pictures, in
/// an MPEG program stream it lacks most, and WebM takes no H.264.
fn encoded(request: &TrimRequest, video: &VideoInfo) -> (VideoCodec, PathBuf) {
    let output = &request.output;
    let is = |kinds: &[&str]| {
        let kind = output.extension().unwrap_or_default();
        kinds.iter().any(|k| kind.eq_ignore_ascii_case(k))
    };
    let rgb = video.color.matrix == MatrixCoefficients::Identity;
    let codec = request.reencode_codec.unwrap_or(match &*video.codec {
        _ if video.alpha.has_alpha() || rgb => VideoCodec::ProRes(ProResProfile::P4444),
        codec if !is(&["mov"]) && video.bit_depth <= 8 && WATCHED.contains(&codec) => {
            VideoCodec::H264
        }
        _ => VideoCodec::ProRes(ProResProfile::Hq),
    });
    let kinds: &[&str] = match codec {
        VideoCodec::ProRes(_) => &["mov"],
        _ => &["mp4", "m4v", "mov"],
    };
    match is(kinds) {
        true => (codec, output.clone()),
        false => (codec, output.with_extension(kinds[0])),
    }
}

/// Encodes the frames of `plan` and returns the file ([`encoded`]).
fn encode_again(
    source: &mut dyn MediaSource,
    request: &TrimRequest,
    plan: &TrimPlan,
    rate: FrameRate,
) -> Result<PathBuf, MediaError> {
    let info = source.info().clone();
    let video = info.video.as_ref().expect("a movie has a picture");
    let (codec, output) = encoded(request, video);
    if output != request.output && output.exists() {
        // (Nobody said that this one may be replaced.)
        return Err(MediaError::write(
            &output,
            io::ErrorKind::AlreadyExists.into(),
        ));
    }
    let (width, height) = (video.width, video.height);
    let mut settings = EncodeSettings::new(&output, codec, width, height, rate);
    if codec.supports_alpha() && codec != VideoCodec::Hevc {
        settings.alpha = video.alpha;
    }
    if codec == VideoCodec::Hevc && video.bit_depth > 8 {
        settings.bit_depth = 10;
    }
    settings.color = video.color.clone();
    // Tagged with the matrix BAE reads the source with, also where that is
    // because of its size.
    settings.color.matrix = video.color.matrix.resolved(width, height);
    settings.pixel_aspect = video.pixel_aspect;
    if settings.codec == VideoCodec::H264 || settings.codec == VideoCodec::Hevc {
        // Half a bit per pixel, about four times what a delivery gets.
        let pixels = f64::from(width) * f64::from(height) * rate.as_f64();
        settings.bit_rate = Some((0.5 * pixels).clamp(20e6, 240e6) as u64);
    }
    let mut sound = PartSound::of(&info, plan, rate, &output);
    settings.audio = sound.as_ref().map(|s| s.settings().clone());
    let mut encoder = Box::new(FfmpegEncoder::new(&settings)?);
    for index in plan.first_frame..=plan.last_frame {
        let result = sound
            .as_mut()
            .map_or(Ok(()), |s| s.send(&mut *encoder, index))
            .and_then(|()| source.decode_cpu(&FrameRequest::new(index)))
            .and_then(|frame| encoder.push_frame(&frame));
        if let Err(error) = result {
            encoder.abort();
            return Err(error);
        }
    }
    let written = encoder.finish();
    match written.and_then(|_| has_pictures(&output, plan.frame_count())) {
        Ok(()) => Ok(output),
        Err(error) => {
            let _ = std::fs::remove_file(&output);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ColorPrimaries;

    #[test]
    fn encoders_are_found_in_the_list() {
        let list = "Encoders:\n V..... = Video\n ------\n \
                    V....D h264_nvenc           NVIDIA NVENC H.264 encoder (codec h264)\n \
                    V....D libopenh264          OpenH264 (codec h264)\n \
                    VFS..D prores_ks            Apple ProRes (codec prores)\n";
        let program = |path: &str, list: &str| Program {
            path: path.into(),
            encoders: in_list(list),
        };
        let programs = |programs| Programs {
            asked: Instant::now(),
            programs,
        };
        let own = program("/own/ffmpeg", list);
        let prores = encoders(VideoCodec::ProRes(ProResProfile::Hq));
        let found = programs(vec![own.clone()]);
        let own_path = Path::new("/own/ffmpeg");
        let h264 = encoders(VideoCodec::H264);
        assert_eq!(found.with(h264), Ok((own_path, "libopenh264")));
        assert_eq!(found.with(encoders(VideoCodec::Hevc)), Err(LIMITED));
        assert_eq!(found.with(prores), Ok((own_path, "prores_ks")));

        // The better encoder of the system's is taken before the one that came along.
        let system = program(
            "ffmpeg",
            " V....D libx264  H.264\n V....D prores_ks  ProRes\n",
        );
        let found = programs(vec![own, system]);
        assert_eq!(found.with(h264), Ok((Path::new("ffmpeg"), "libx264")));
        assert_eq!(found.with(prores), Ok((own_path, "prores_ks")));
        assert_eq!(programs(vec![]).with(h264), Err(MISSING));
    }

    #[test]
    fn the_named_program_is_the_only_one() {
        let dir = tempfile::tempdir().unwrap();
        let folder = |name: &str, program: &str| {
            let folder = dir.path().join(name);
            let program = folder.join(program);
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::write(&program, "").unwrap();
            (folder, program)
        };
        let system = PathBuf::from("ffmpeg");
        let (user, _) = folder("user", "lib/libavutil.so.60");
        let (shipped, of_it) = folder("shipped", "bin/ffmpeg");
        let folders = [dir.path().join("nothing"), user.clone(), shipped];
        let usual = [of_it, system.clone()];
        assert_eq!(candidates(None, &[]), [system]);
        assert_eq!(candidates(None, &folders), usual);
        // A folder without a program names none.
        assert_eq!(candidates(Some(user), &folders), usual);
        let (named, of_it) = folder("named", "ffmpeg");
        for name in [named, of_it.clone()] {
            assert_eq!(
                candidates(Some(name), &folders),
                std::slice::from_ref(&of_it)
            );
        }
        let gone = PathBuf::from("/nowhere/ffmpeg");
        assert_eq!(candidates(Some(gone.clone()), &folders), [gone]);
    }

    /// The signals that a thread of BAE holds back, for BAE's own end, reach the program.
    #[test]
    fn the_program_can_be_ended() {
        // SAFETY: a set of this thread's own.
        unsafe {
            let mut all = std::mem::zeroed();
            libc::sigfillset(&mut all);
            libc::pthread_sigmask(libc::SIG_BLOCK, &all, std::ptr::null_mut());
        }
        let program = Running::start(&mut ffmpeg(Path::new("echo"))).unwrap();
        let status = format!("/proc/{}/status", program.child.id());
        let status = std::fs::read_to_string(status).unwrap();
        assert!(status.contains("SigBlk:\t0000000000000000\n"), "{status}");
    }

    #[test]
    fn a_disk_that_takes_no_more_is_told_from_other_errors() {
        let end = |said: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", "echo \"$0\" >&2; exit 1", said]);
            let mut program = Running::start(&mut command).unwrap();
            program.end(Path::new("a.mp4")).unwrap_err()
        };
        for (said, kind) in [
            ("a.mp4: No space left on device", io::ErrorKind::StorageFull),
            ("a.mp4: Disk quota exceeded", io::ErrorKind::QuotaExceeded),
        ] {
            let error = end(said);
            let known = matches!(&error, MediaError::Write { source, .. } if source.kind() == kind);
            assert!(known, "{error}");
        }
        let other = end("Invalid argument").to_string();
        assert!(other.contains("Invalid argument"), "{other}");
    }

    /// Stop waits for a movie that is being finished, but not for a program that hangs.
    #[test]
    fn stop_ends_a_program_that_does_nothing_any_more() {
        let stop = Arc::new(AtomicBool::new(false));
        let start = |what: &str| {
            let mut command = Command::new("bash");
            command.args(["-c", what]).stdin(Stdio::piped());
            let mut program = Running::start(&mut command).unwrap();
            program.stop = Some(stop.clone());
            program
        };
        let path = Path::new("a.mp4");
        let begun = Instant::now();
        let mut hangs = start("exec sleep 60");
        let pressed = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            pressed.store(true, Ordering::Relaxed);
        });
        // It takes no more pictures; and it does not end.
        assert!(hangs.write_all(&vec![0; 1 << 22]).is_err());
        for mut program in [hangs, start("exec sleep 60")] {
            let error = program.end(path).unwrap_err();
            assert!(matches!(error, MediaError::NoEncoder(STUCK)), "{error}");
        }
        assert!(begun.elapsed() < Duration::from_secs(30));
        // One that computes is waited for.
        let mut works = start("while ((SECONDS < 3)); do :; done");
        works.end(path).unwrap();
    }

    /// Versions up to 8.0 took no picture before they had seconds of sound.
    #[test]
    #[cfg(feature = "movie-tests")]
    fn picture_and_sound_do_not_wait_for_each_other() {
        const HZ: u32 = 48_000;
        let rate = FrameRate::FPS_30;
        let folder = tempfile::tempdir().unwrap();
        // How many frames the sound is ahead: a second, as the export sends it, and the least.
        for ahead in [30, 1] {
            let path = folder.path().join(format!("{ahead}.mp4"));
            let mut settings = EncodeSettings::new(&path, VideoCodec::H264, 1280, 720, rate);
            settings.audio = Some(AudioEncodeSettings::aac_stereo());
            let mut encoder = FfmpegEncoder::new(&settings).unwrap();
            let stop = Arc::new(AtomicBool::new(false));
            encoder.stop_with(stop.clone());
            let writing = std::thread::spawn(move || {
                let picture = CpuFrame {
                    width: 1280,
                    height: 720,
                    format: PixelFormat::Bgra8,
                    data: vec![90; 1280 * 720 * 4],
                    alpha: AlphaMode::Opaque,
                    color: crate::ColorInfo::srgb(),
                    pixel_aspect: crate::PixelAspect::SQUARE,
                };
                let sound = |frames: u32| AudioBuffer {
                    sample_rate: HZ,
                    channels: 2,
                    samples: vec![0.1; (frames * HZ / 30 * 2) as usize],
                };
                encoder.push_audio(&sound(ahead))?;
                for frame in 1..=150 {
                    encoder.push_frame(&picture)?;
                    match frame + ahead <= 150 {
                        true => encoder.push_audio(&sound(1))?,
                        false => encoder.end_audio()?,
                    }
                }
                Box::new(encoder).finish()
            });
            let begun = Instant::now();
            while !writing.is_finished() && begun.elapsed() < Duration::from_secs(60) {
                std::thread::sleep(Duration::from_millis(20));
            }
            stop.store(true, Ordering::Relaxed);
            let written = writing.join().unwrap().unwrap();
            assert_eq!(written.frames, 150);
        }
    }

    fn told(settings: &EncodeSettings) -> String {
        let mut command = Command::new("ffmpeg");
        let layout = Layout::of(settings);
        arguments(&mut command, settings, layout, "libx264");
        let words = command.get_args().map(|a| a.to_string_lossy());
        words.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_name_of_a_movie_is_not_a_protocol() {
        let rate = FrameRate::FPS_25;
        let settings = EncodeSettings::new("a:b.mp4", VideoCodec::H264, 64, 64, rate);
        let whole = std::env::current_dir().unwrap().join("a:b.mp4");
        let said = told(&settings);
        assert!(said.ends_with(&format!(" {}", whole.display())), "{said}");
    }

    #[test]
    fn the_matrix_is_always_named() {
        let rate = FrameRate::FPS_25;
        let settings = EncodeSettings::new("a.mp4", VideoCodec::H264, 1920, 1080, rate);
        let said = told(&settings);
        // Of what goes in and of what comes out.
        assert_eq!(said.matches("-colorspace 1 ").count(), 2, "{said}");
        let codec = VideoCodec::ProRes(ProResProfile::Hq);
        let mut settings = EncodeSettings::new("a.mov", codec, 1920, 1080, rate);
        let said = told(&settings);
        assert!(said.contains("out_color_matrix=bt709"), "{said}");
        assert!(said.contains("-colorspace 1 "), "{said}");
        // Where the output names none, it is that of its primaries.
        settings.color.primaries = ColorPrimaries::Bt2020;
        settings.color.matrix = MatrixCoefficients::Unspecified;
        let said = told(&settings);
        assert!(said.contains("out_color_matrix=bt2020"), "{said}");
        let frames = "setparams=color_primaries=9:color_trc=1:colorspace=9";
        assert!(said.contains(frames), "{said}");
        assert!(said.contains("-colorspace 9 "), "{said}");
    }

    /// The colours a movie is written with, by the `ffmpeg` that is there. Both
    /// kinds are tried: the one of Ubuntu 22.04 (4.4), which takes BT.601 where
    /// nobody names a matrix, and FFmpeg 8, which converts where the input's is
    /// not named.
    #[test]
    #[cfg(feature = "movie-tests")]
    fn a_movie_has_the_colours_it_was_given() {
        let prores = VideoCodec::ProRes(ProResProfile::Hq);
        let folder = tempfile::tempdir().unwrap();
        for (codec, bits, name) in [
            (VideoCodec::H264, 8, "colour.mp4"),
            (VideoCodec::Hevc, 10, "colour.mp4"),
            (prores, 10, "colour.mov"),
        ] {
            // Below 720 lines the matrix is that of BT.601, as in After Effects.
            for (width, height, matrix, weights) in [
                (1280, 720, MatrixCoefficients::Bt709, [0.2126, 0.0722]),
                (640, 480, MatrixCoefficients::Bt601, [0.299, 0.114]),
            ] {
                for rgb in [
                    [200, 60, 30],
                    [30, 180, 60],
                    [20, 40, 220],
                    [255, 255, 255],
                    [0, 0, 0],
                ] {
                    let path = folder.path().join(name);
                    let rate = FrameRate::FPS_24;
                    let mut settings = EncodeSettings::new(&path, codec, width, height, rate);
                    settings.bit_depth = bits;
                    settings.quality = Some(1.0);
                    write(&settings, rgb);
                    let got = numbers(&path, (width * height) as usize);
                    let want = ycbcr(rgb, weights);
                    let off = got.iter().zip(want).map(|(a, b)| (a - b).abs());
                    assert!(
                        off.fold(0.0, f64::max) <= 1.5,
                        "{codec:?}, {rgb:?} at {width}×{height}: {got:?}, not {want:?}"
                    );
                    let movie = MediaFormats::builtin()
                        .open(&path, &OpenOptions::default())
                        .unwrap();
                    let color = &movie.info().video.as_ref().unwrap().color;
                    // (BAE's own reader gives RGB, which has none.)
                    let matrix = match codec {
                        VideoCodec::ProRes(_) => MatrixCoefficients::Identity,
                        _ => matrix,
                    };
                    assert_eq!(color.matrix, matrix, "{codec:?}");
                }
            }
        }
    }

    #[test]
    fn picture_and_sound_have_a_common_scale() {
        assert_eq!(common_scale(12_800, 48_000), Some(192_000));
        assert_eq!(common_scale(30_000, 44_100), Some(4_410_000));
        assert_eq!(common_scale(600, 48_000), Some(48_000));
        for (picture, sound) in [(0, 0), (0, 48_000), (600, 0), (4_294_967_291, 44_100)] {
            assert_eq!(common_scale(picture, sound), None);
        }
    }

    /// The times of the pictures and of the sound have nothing in common here, and older
    /// versions count them in milliseconds.
    #[test]
    #[cfg(feature = "movie-tests")]
    fn a_copied_clip_has_its_sound_where_it_was() {
        const HZ: u32 = 44_100;
        let rate = FrameRate::new(30_000, 1001);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("whole.mp4");
        let mut settings = EncodeSettings::new(&path, VideoCodec::H264, 160, 96, rate);
        settings.keyframe_interval = Some(10);
        settings.audio = Some(crate::export::AudioEncodeSettings {
            sample_rate: HZ,
            ..crate::export::AudioEncodeSettings::aac_stereo()
        });
        let mut encoder = FfmpegWriterFormat.create(&settings).unwrap();
        let tone = |i: u32| (f64::from(i).powi(2) / 4e6).sin() as f32 * 0.5;
        let samples = (0..HZ * 4).flat_map(|i| [tone(i); 2]).collect();
        let sound = AudioBuffer {
            sample_rate: HZ,
            channels: 2,
            samples,
        };
        encoder.push_audio(&sound).unwrap();
        encoder.end_audio().unwrap();
        for _ in 0..120 {
            let grey = CpuFrame {
                width: 160,
                height: 96,
                format: PixelFormat::Rgba8,
                data: vec![128; 160 * 96 * 4],
                alpha: AlphaMode::Opaque,
                color: crate::ColorInfo::srgb(),
                pixel_aspect: crate::PixelAspect::SQUARE,
            };
            encoder.push_frame(&grey).unwrap();
        }
        encoder.finish().unwrap();
        for first in [20, 40, 70] {
            let request = TrimRequest {
                source: path.clone(),
                output: folder.path().join(format!("{first}.mp4")),
                range: crate::TimeRange::new(
                    rate.frame_to_time(first),
                    rate.frame_to_time(first + 30),
                ),
                handles: crate::Time::ZERO,
                mode: TrimMode::Passthrough,
                reencode_codec: None,
            };
            let cut = FfmpegTrimmer.trim(&request).unwrap();
            assert!(cut.passthrough && cut.first_frame <= first, "{cut:?}");
        }
    }

    /// Wide gamuts and HDR: in the numbers of the file, and in what it says of them.
    #[test]
    #[cfg(feature = "movie-tests")]
    fn a_movie_says_which_colours_it_has() {
        const BT2020: [f64; 2] = [0.2627, 0.0593];
        let folder = tempfile::tempdir().unwrap();
        for (codec, bits, name, codes, weights) in [
            (VideoCodec::Hevc, 10, "pq.mp4", [9, 16, 9], BT2020),
            (VideoCodec::Hevc, 10, "hlg.mov", [9, 18, 9], BT2020),
            (VideoCodec::Hevc, 8, "wide.mp4", [9, 1, 9], BT2020),
            (VideoCodec::H264, 8, "wide.mov", [9, 1, 9], BT2020),
            (VideoCodec::H264, 8, "p3.mp4", [12, 13, 1], [0.2126, 0.0722]),
        ] {
            let path = folder.path().join(name);
            let mut settings = EncodeSettings::new(&path, codec, 640, 480, FrameRate::FPS_24);
            let [primaries, transfer, matrix] = codes;
            settings.color = crate::ColorInfo::from_cicp(primaries, transfer, matrix, false);
            settings.bit_depth = bits;
            settings.quality = Some(1.0);
            let rgb = [200, 60, 30];
            write(&settings, rgb);
            let got = numbers(&path, 640 * 480);
            let want = ycbcr(rgb, weights);
            let off = got.iter().zip(want).map(|(a, b)| (a - b).abs());
            let most = off.fold(0.0, f64::max);
            assert!(most <= 1.5, "{name}: {got:?}, not {want:?}");
            let movie = MediaFormats::builtin()
                .open(&path, &OpenOptions::default())
                .unwrap();
            let video = movie.info().video.as_ref().unwrap();
            assert_eq!(video.color, settings.color, "{name}");
            assert_eq!(video.bit_depth, bits, "{name}");
        }
    }

    /// 8-bit Y'CbCr of the matrix with these weights of red and blue, from its definition.
    #[cfg(feature = "movie-tests")]
    fn ycbcr(rgb: [u8; 3], [kr, kb]: [f64; 2]) -> [f64; 3] {
        let [r, g, b] = rgb.map(|v| f64::from(v) / 255.0);
        let y = kr * r + (1.0 - kr - kb) * g + kb * b;
        let (cb, cr) = ((b - y) / 2.0 / (1.0 - kb), (r - y) / 2.0 / (1.0 - kr));
        [16.0 + 219.0 * y, 128.0 + 224.0 * cb, 128.0 + 224.0 * cr]
    }

    /// Three frames of one colour.
    #[cfg(feature = "movie-tests")]
    fn write(settings: &EncodeSettings, [r, g, b]: [u8; 3]) {
        let (width, height) = (settings.width, settings.height);
        let frame = CpuFrame {
            width,
            height,
            format: PixelFormat::Rgba8,
            data: [r, g, b, 255].repeat((width * height) as usize),
            alpha: AlphaMode::Opaque,
            color: crate::ColorInfo::srgb(),
            pixel_aspect: crate::PixelAspect::SQUARE,
        };
        let mut encoder = FfmpegWriterFormat.create(settings).unwrap();
        for _ in 0..3 {
            encoder.push_frame(&frame).unwrap();
        }
        encoder.finish().unwrap();
    }

    /// Y', Cb and Cr in the middle of the first frame of `path`: the numbers in the file, not
    /// what a reader makes of them.
    #[cfg(feature = "movie-tests")]
    fn numbers(path: &Path, luma: usize) -> [f64; 3] {
        let read = ffmpeg(&Programs::get(&[]).programs[0].path)
            .arg("-i")
            .arg(path)
            .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "yuv420p"])
            .arg("pipe:1")
            .output()
            .unwrap();
        let at = [luma / 2, luma + luma / 8, luma + luma / 4 + luma / 8];
        at.map(|i| f64::from(read.stdout[i]))
    }
}
