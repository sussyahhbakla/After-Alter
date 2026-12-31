//! The small test movies of `movie.rs`, written by the `ffmpeg` program: frame `i` shows its number
//! ([`frame_of`]).

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

// Each test crate uses a different part of them.
#[allow(unused_imports)]
pub use super::pattern::{ALPHA, BITS, CODE_ROWS, Content, OPAQUE, code_pixel, frame_of, pixel};

/// Codec of a test movie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// H.264 with a keyframe every `gop` frames.
    H264 {
        gop: u32,
    },
    /// HEVC with a keyframe every `gop` frames.
    Hevc {
        gop: u32,
    },
    /// With alpha.
    ProRes4444,
    ProRes4444Xq,
    ProRes422,
    ProRes422Proxy,
    ProRes422Lt,
    ProRes422Hq,
    /// A camera's tape: PAL with 576 lines, NTSC with 480.
    Dv,
    /// What else `ffmpeg` is told.
    Told(&'static [&'static str]),
}

/// How many descriptions the pictures of a movie have. (The movie box is the
/// last one.)
pub fn descriptions(path: &Path) -> u32 {
    let bytes = std::fs::read(path).unwrap();
    let find = |from: usize, name: &[u8; 4]| {
        let at = bytes[from..].windows(4).position(|w| w == name);
        at.map(|at| from + at)
    };
    let mut at = bytes.windows(4).rposition(|w| w == b"moov").unwrap();
    loop {
        at = find(at, b"stsd").unwrap() + 4;
        let kind = &bytes[at + 12..at + 16];
        if kind != b"tmcd" && kind != b"lpcm" && kind != b"mp4a" {
            return u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap());
        }
    }
}

/// Writes `frames` frames of `width`×`height` at `rate` to `path`.
pub fn write_movie(
    path: &Path,
    codec: Codec,
    width: u32,
    height: u32,
    rate: bae_media::FrameRate,
    frames: u32,
) {
    write_movie_with(path, codec, width, height, rate, frames, Content::Bars);
}

/// [`write_movie`] with a choice of [`Content`].
pub fn write_movie_with(
    path: &Path,
    codec: Codec,
    width: u32,
    height: u32,
    rate: bae_media::FrameRate,
    frames: u32,
    content: Content,
) {
    let named = std::env::var_os("BAE_FFMPEG").filter(|v| !v.is_empty());
    let mut command = Command::new(named.unwrap_or_else(|| "ffmpeg".into()));
    command
        .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"])
        .args(["-s", &format!("{width}x{height}")])
        .args(["-r", &format!("{}/{}", rate.num, rate.den), "-i", "pipe:0"]);
    let prores = |command: &mut Command, profile, layout| {
        command.args([
            "-c:v",
            "prores_ks",
            "-profile:v",
            profile,
            "-pix_fmt",
            layout,
        ]);
    };
    match codec {
        Codec::H264 { gop } => {
            command.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "12"]);
            command.args(["-g", &gop.to_string()]);
        }
        Codec::Hevc { gop } => {
            command.args(["-c:v", "libx265", "-pix_fmt", "yuv420p", "-crf", "12"]);
            command.args(["-x265-params", &format!("log-level=error:keyint={gop}")]);
        }
        Codec::ProRes422Proxy => prores(&mut command, "0", "yuv422p10le"),
        Codec::ProRes422Lt => prores(&mut command, "1", "yuv422p10le"),
        Codec::ProRes422 => prores(&mut command, "2", "yuv422p10le"),
        Codec::ProRes422Hq => prores(&mut command, "3", "yuv422p10le"),
        Codec::ProRes4444 => prores(&mut command, "4", "yuva444p10le"),
        Codec::ProRes4444Xq => prores(&mut command, "5", "yuva444p10le"),
        Codec::Dv => {
            // (It is not written without sound.)
            command.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"]);
            command.args(["-shortest", "-c:v", "dvvideo", "-pix_fmt"]);
            command.arg(if height == 576 { "yuv420p" } else { "yuv411p" });
        }
        Codec::Told(options) => {
            command.args(options);
        }
    }
    let mut running = command.arg(path).stdin(Stdio::piped()).spawn().unwrap();
    let mut pictures = running.stdin.take().unwrap();
    for i in 0..frames {
        let rows = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let picture = rows.flat_map(|(x, y)| pixel(content, i, x, y, width));
        pictures.write_all(&picture.collect::<Vec<_>>()).unwrap();
    }
    drop(pictures);
    assert!(running.wait().unwrap().success());
}
