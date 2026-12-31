//! Mono or stereo sound files. WAV and AIFF take integer PCM, WAV also takes float.
//! AAC and MP3 are encoded by the operating system, on Linux by an `ffmpeg` program. The final
//! path is published only after the sizes and data have been flushed successfully.
use crate::pcm::{self, Pcm};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;

#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
use crate::AudioBuffer;
use crate::MediaError;
#[cfg(target_os = "macos")]
use crate::apple::AudioFile;
#[cfg(target_os = "linux")]
use crate::linux_ffmpeg::AudioFile;
#[cfg(windows)]
use crate::media_foundation::AudioFile;

/// Keep an incomplete native file private, just like a PCM output.
pub struct SoundWriter {
    path: PathBuf,
    file: File,
}
enum File {
    Pcm(WavWriter),
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    Native(AudioFile, AudioBuffer, PathBuf, tempfile::TempDir, usize),
}
/// Kilobits per second. The last choice is the default.
pub fn bitrates(format: &str, channels: u16) -> &'static [&'static str] {
    match format {
        "mp3" if channels == 1 => &["128"],
        "mp3" => &["128", "192", "256", "320"],
        "m4a" if cfg!(target_os = "macos") && channels == 1 => &["96", "128"],
        "m4a" => &["96", "128", "160", "192"],
        _ => &[],
    }
}
impl SoundWriter {
    pub fn create(
        path: &Path,
        format: &str,
        rate: u32,
        channels: u16,
        pcm: Pcm,
        kbps: Option<&str>,
    ) -> Result<Self, MediaError> {
        let choices = bitrates(format, channels);
        if kbps.is_some_and(|k| !choices.contains(&k)) {
            return Err(MediaError::Unsupported("audio bit rate".into()));
        }
        let file = match format {
            "wav" | "aiff" => File::Pcm(
                WavWriter::pcm_file(path, rate, channels, pcm, format == "aiff")
                    .map_err(|e| MediaError::write(path, e))?,
            ),
            #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
            "mp3" | "m4a" if matches!(rate, 44100 | 48000) && matches!(channels, 1 | 2) => {
                let parent = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let dir = std::fs::create_dir_all(parent)
                    .and_then(|_| tempfile::tempdir_in(parent))
                    .map_err(|e| MediaError::write(path, e))?;
                let temp = dir.path().join(format!("audio.{format}"));
                let settings = crate::export::AudioEncodeSettings {
                    sample_rate: rate,
                    channels,
                    codec: if format == "mp3" { "mp3" } else { "aac" }.into(),
                };
                let bps: u32 = kbps.unwrap_or(choices.last().unwrap()).parse().unwrap();
                let sink = AudioFile::new(&temp, &settings, bps * 1000)?;
                let buffer = AudioBuffer {
                    sample_rate: rate,
                    channels,
                    samples: Vec::new(),
                };
                // Keep a full final block. Short writes can lose the Windows MP3 tail.
                let keep = if cfg!(windows) && format == "mp3" {
                    4096
                } else {
                    0
                };
                File::Native(sink, buffer, temp, dir, keep)
            }
            _ => return Err(MediaError::Unsupported(format.into())),
        };
        Ok(Self {
            path: path.to_owned(),
            file,
        })
    }
    pub fn write_interleaved(&mut self, samples: &[f32]) -> Result<(), MediaError> {
        match &mut self.file {
            File::Pcm(w) => w
                .write_interleaved(samples)
                .map_err(|e| MediaError::write(&self.path, e)),
            #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
            File::Native(w, b, _, _, keep) => {
                b.samples.extend_from_slice(samples);
                if b.samples.len() >= 2 * *keep && !b.samples.is_empty() {
                    let tail = b.samples.split_off(b.samples.len() - *keep);
                    w.append(b).map_err(|e| asked_for(&self.path, e))?;
                    b.samples.clear();
                    b.samples.extend(tail);
                }
                Ok(())
            }
        }
    }
    pub fn finish(self) -> Result<u64, MediaError> {
        let path = &self.path;
        match self.file {
            File::Pcm(w) => w.finish().map_err(|e| MediaError::write(path, e)),
            #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
            File::Native(mut w, mut b, temp, _dir, keep) => {
                if !b.samples.is_empty() {
                    b.samples.resize(keep.max(b.samples.len()), 0.);
                    w.append(&b).map_err(|e| asked_for(path, e))?;
                }
                w.finish(&temp).map_err(|e| asked_for(path, e))?;
                let file = std::fs::metadata(&temp).map_err(|e| MediaError::write(path, e))?;
                std::fs::rename(temp, path).map_err(|e| MediaError::write(path, e))?;
                Ok(file.len())
            }
        }
    }
}

/// What went wrong with the file the encoder writes, said of `path`, which it becomes.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn asked_for(path: &Path, error: MediaError) -> MediaError {
    if std::env::var("BAE_MUT").is_ok_and(|m| m == "name") { return error; }
    match error {
        MediaError::Write { source, .. } => MediaError::write(path, source),
        error => error,
    }
}

pub struct WavWriter {
    out: BufWriter<NamedTempFile>,
    path: PathBuf,
    channels: u16,
    pcm: Pcm,
    /// Header bytes before the samples.
    header: u32,
    bytes: u32,
    aiff: bool,
    scratch: Vec<u8>,
}

impl WavWriter {
    /// Stereo 24-bit.
    pub fn create(path: &Path, rate: u32) -> io::Result<Self> {
        Self::create_with(path, rate, 2, Pcm::Int24)
    }

    pub fn create_with(path: &Path, rate: u32, channels: u16, pcm: Pcm) -> io::Result<Self> {
        Self::pcm_file(path, rate, channels, pcm, false)
    }

    fn pcm_file(path: &Path, rate: u32, channels: u16, pcm: Pcm, aiff: bool) -> io::Result<Self> {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir)?;
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut temp = tempfile::Builder::new();
        // Temporary files are the user's alone; this one becomes the export,
        // which others may read (a shared folder).
        #[cfg(unix)]
        temp.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
        let mut out = BufWriter::new(temp.tempfile_in(dir)?);
        let align = channels
            .checked_mul(pcm.bytes())
            .filter(|a| *a > 0)
            .ok_or_else(|| io::Error::other("Invalid WAV channel count"))?;
        let byte_rate = rate
            .checked_mul(u32::from(align))
            .filter(|r| *r > 0)
            .ok_or_else(|| io::Error::other("Invalid WAV sample rate"))?;
        if aiff {
            if pcm.is_float() {
                return Err(io::Error::other("AIFF needs integer PCM"));
            }
            out.write_all(b"FORM\0\0\0\0AIFFCOMM\0\0\0\x12")?;
            out.write_all(&channels.to_be_bytes())?;
            out.write_all(&[0; 4])?;
            out.write_all(&pcm.bits().to_be_bytes())?;
            // AIFF stores the sample rate as an 80-bit extended float.
            let exp = 31 - rate.leading_zeros();
            out.write_all(&(16383 + exp as u16).to_be_bytes())?;
            out.write_all(&(u64::from(rate) << (63 - exp)).to_be_bytes())?;
            out.write_all(b"SSND")?;
            out.write_all(&[0; 12])?;
            return Ok(Self {
                out,
                path: path.to_owned(),
                channels,
                pcm,
                header: 54,
                bytes: 0,
                aiff,
                scratch: Vec::new(),
            });
        }
        out.write_all(b"RIFF\0\0\0\0WAVEfmt ")?;
        // Float data: WAVE_FORMAT_IEEE_FLOAT with an empty extension and the
        // `fact` chunk it requires.
        let float = pcm.is_float();
        out.write_all(&(if float { 18_u32 } else { 16 }).to_le_bytes())?;
        out.write_all(&(if float { 3_u16 } else { 1 }).to_le_bytes())?;
        out.write_all(&channels.to_le_bytes())?;
        out.write_all(&rate.to_le_bytes())?;
        out.write_all(&byte_rate.to_le_bytes())?;
        out.write_all(&align.to_le_bytes())?;
        out.write_all(&pcm.bits().to_le_bytes())?;
        if float {
            out.write_all(&0_u16.to_le_bytes())?;
            out.write_all(b"fact\x04\0\0\0\0\0\0\0")?;
        }
        out.write_all(b"data\0\0\0\0")?;
        Ok(Self {
            out,
            path: path.to_owned(),
            channels,
            pcm,
            header: if float { 58 } else { 44 },
            bytes: 0,
            aiff,
            scratch: Vec::new(),
        })
    }

    /// Stereo sample frames (a stereo writer).
    pub fn write(&mut self, frames: &[[f32; 2]]) -> io::Result<()> {
        if self.channels != 2 {
            return Err(io::Error::other("the WAV file is not stereo"));
        }
        self.write_interleaved(frames.as_flattened())
    }

    /// Samples interleaved by the writer's channel count.
    pub fn write_interleaved(&mut self, samples: &[f32]) -> io::Result<()> {
        let size = samples.len() as u64 * u64::from(self.pcm.bytes());
        let bytes = u64::from(self.bytes).saturating_add(size);
        if bytes > u64::from(u32::MAX - self.header) {
            return Err(io::Error::other("PCM data exceeds the file size limit"));
        }
        self.scratch.clear();
        if self.pcm == Pcm::Int8 && !self.aiff {
            // WAV's 8-bit samples are unsigned.
            self.scratch
                .extend(samples.iter().map(|&s| (pcm::int(s, 8) + 128) as u8));
        } else {
            self.pcm.write(samples, &mut self.scratch);
            if self.aiff && self.pcm != Pcm::Int8 {
                for sample in self.scratch.chunks_exact_mut(self.pcm.bytes() as usize) {
                    sample.reverse();
                }
            }
        }
        self.out.write_all(&self.scratch)?;
        self.bytes = bytes as u32;
        Ok(())
    }

    fn patch_wav(&mut self) -> io::Result<()> {
        self.out.seek(SeekFrom::Start(4))?;
        self.out
            .write_all(&(self.bytes + self.header - 8).to_le_bytes())?;
        if self.pcm.is_float() {
            let frames = self.bytes / u32::from(self.channels * self.pcm.bytes());
            self.out.seek(SeekFrom::Start(46))?;
            self.out.write_all(&frames.to_le_bytes())?;
        }
        self.out.seek(SeekFrom::Start(u64::from(self.header) - 4))?;
        self.out.write_all(&self.bytes.to_le_bytes())?;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<u64> {
        if self.aiff {
            let pad = self.bytes % 2;
            if pad != 0 {
                self.out.write_all(&[0])?;
            }
            let frames = self.bytes / u32::from(self.channels * self.pcm.bytes());
            self.out.seek(SeekFrom::Start(4))?;
            self.out
                .write_all(&(self.bytes + (self.header - 8) + pad).to_be_bytes())?;
            self.out.seek(SeekFrom::Start(22))?;
            self.out.write_all(&frames.to_be_bytes())?;
            self.out.seek(SeekFrom::Start(42))?;
            self.out.write_all(&(self.bytes + 8).to_be_bytes())?;
            self.bytes += pad;
        } else {
            self.patch_wav()?;
        }
        self.out.flush()?;
        let temp = self.out.into_inner().map_err(|e| e.into_error())?;
        temp.persist(&self.path)?;
        Ok(u64::from(self.bytes) + u64::from(self.header))
    }
}

#[cfg(all(test, target_os = "linux", feature = "movie-tests"))]
mod tests {
    use super::*;

    /// The file the encoder writes has a name that nobody knows.
    #[test]
    fn a_full_disk_is_said_of_the_file_that_was_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.mp3");
        let temp = dir.path().join("audio.mp3");
        std::os::unix::fs::symlink("/dev/full", &temp).unwrap();
        let settings = crate::export::AudioEncodeSettings {
            sample_rate: 48000,
            channels: 2,
            codec: "mp3".into(),
        };
        let buffer = AudioBuffer {
            sample_rate: 48000,
            channels: 2,
            samples: Vec::new(),
        };
        let sink = AudioFile::new(&temp, &settings, 128_000).unwrap();
        let mut writer = SoundWriter {
            path: path.clone(),
            file: File::Native(sink, buffer, temp, dir, 0),
        };
        let written = writer.write_interleaved(&vec![0.5; 960_000]);
        match written.and_then(|()| writer.finish()).unwrap_err() {
            MediaError::Write { path: said, source } => {
                assert_eq!(said, path);
                assert_eq!(source.kind(), io::ErrorKind::StorageFull);
            }
            error => panic!("{error}"),
        }
    }
}
