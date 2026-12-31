//! Interleaved bottom-up DIB and optional 16-bit PCM. Every RIFF has a
//! standard index per stream. The first RIFF also has idx1 and the directories.
use crate::export::{check_frame_size, convert_frame_cow};
use crate::{
    AlphaMode, CpuFrame, EncodeOutput, EncodeSettings, Encoder, EncoderFormat, MediaError,
    PixelFormat, VideoCodec,
};
use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};

const SLOTS: usize = 1024;
const HEADER: u32 = 512 + 16 * SLOTS as u32;
const LIMIT: u32 = 1 << 30;
const SOUND_HEADER: u32 = 132 + 16 * SLOTS as u32;

fn header(s: &EncodeSettings) -> u32 {
    HEADER + if s.audio.is_some() { SOUND_HEADER } else { 0 }
}

pub(crate) struct Avi;
impl EncoderFormat for Avi {
    fn id(&self) -> &str {
        "avi"
    }
    fn supports(&self, s: &EncodeSettings) -> bool {
        s.codec == VideoCodec::Avi
    }
    fn create(&self, s: &EncodeSettings) -> Result<Box<dyn Encoder>, MediaError> {
        s.validate()?;
        let stride = (s.width * 3).next_multiple_of(4);
        let size = stride * s.height;
        let mut file =
            BufWriter::new(File::create(&s.path).map_err(|e| MediaError::write(&s.path, e))?);
        file.seek(SeekFrom::Start(u64::from(header(s) + 12)))
            .map_err(|e| MediaError::write(&s.path, e))?;
        Ok(Box::new(Writer {
            settings: s.clone(),
            file,
            stride,
            size,
            total: 0,
            samples: 0,
            pcm: Vec::new(),
            entries: Vec::new(),
            length: 0,
            start: 0,
            directory: Default::default(),
            pixels: vec![0; size as usize],
        }))
    }
}

struct Writer {
    settings: EncodeSettings,
    file: BufWriter<File>,
    stride: u32,
    size: u32,
    total: u32,
    samples: u32,
    pcm: Vec<u8>,
    // Position of each video payload from LIST, and size of the PCM following it.
    entries: Vec<[u32; 2]>,
    length: u32,
    start: u64,
    directory: [Vec<[u32; 4]>; 2],
    pixels: Vec<u8>,
}

fn tag(id: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*id)
}

impl Writer {
    fn words(&mut self, data: &[u32]) -> io::Result<()> {
        for n in data {
            self.file.write_all(&n.to_le_bytes())?;
        }
        Ok(())
    }

    fn chunk(&self, index: usize, stream: usize) -> [u32; 2] {
        let [offset, bytes] = self.entries[index];
        if stream == 0 {
            [offset, self.size]
        } else {
            [offset + self.size + 8, bytes]
        }
    }

    fn close_segment(&mut self) -> io::Result<()> {
        let first = self.start == 0;
        let base = self.start
            + if first {
                u64::from(header(&self.settings))
            } else {
                12
            };
        let n = self.entries.len() as u32;
        let ids = [tag(b"00db"), tag(b"01wb")];
        let streams = 1 + usize::from(self.settings.audio.is_some());
        for (stream, &id) in ids[..streams].iter().enumerate() {
            let pos = self.file.stream_position()?;
            let ix = tag(if stream == 0 { b"ix00" } else { b"ix01" });
            self.words(&[
                ix,
                24 + n * 8,
                0x01000002,
                n,
                id,
                base as u32,
                (base >> 32) as u32,
                0,
            ])?;
            let mut duration = 0;
            for i in 0..self.entries.len() {
                let entry = self.chunk(i, stream);
                self.words(&entry)?;
                duration += if stream == 0 {
                    1
                } else {
                    entry[1] / self.align()
                };
            }
            self.directory[stream].push([pos as u32, (pos >> 32) as u32, 32 + n * 8, duration]);
        }
        if first {
            self.words(&[tag(b"idx1"), 16 * n * streams as u32])?;
            for i in 0..self.entries.len() {
                for (stream, &id) in ids[..streams].iter().enumerate() {
                    let [offset, bytes] = self.chunk(i, stream);
                    self.words(&[id, 16, offset - 16, bytes])?;
                }
            }
        }
        let end = self.file.stream_position()?;
        let riff = (end - self.start - 8) as u32;
        self.file.seek(SeekFrom::Start(self.start))?;
        self.words(&[
            tag(b"RIFF"),
            riff,
            tag(if first { b"AVI " } else { b"AVIX" }),
        ])?;
        self.file.seek(SeekFrom::Start(base))?;
        self.words(&[tag(b"LIST"), 4 + self.length, tag(b"movi")])?;
        self.start = end;
        self.length = 0;
        self.entries.clear();
        Ok(())
    }

    fn align(&self) -> u32 {
        self.settings
            .audio
            .as_ref()
            .map_or(1, |a| u32::from(a.channels) * 2)
    }

    fn superindex(&mut self, stream: usize, id: u32) -> io::Result<()> {
        self.words(&[
            tag(b"indx"),
            24 + SLOTS as u32 * 16,
            4,
            self.directory[stream].len() as u32,
            id,
            0,
            0,
            0,
        ])?;
        for i in 0..self.directory[stream].len() {
            let entry = self.directory[stream][i];
            self.words(&entry)?;
        }
        Ok(())
    }

    fn finish_file(&mut self) -> io::Result<()> {
        self.close_segment()?;
        self.file.seek(SeekFrom::Start(12))?;
        let (s, size) = (&self.settings, self.size);
        let (w, h, r) = (s.width, s.height, s.frame_rate);
        let micros = (1e6 / r.as_f64()).round() as u32;
        let speed = (size as f64 * r.as_f64()).ceil() as u32;
        let frames = self.total;
        let head = header(s);
        let audio = s.audio.clone();
        let streams = 1 + u32::from(audio.is_some());
        self.words(&[tag(b"LIST"), head - 20, tag(b"hdrl")])?;
        self.words(&[
            tag(b"avih"),
            56,
            micros,
            speed.saturating_add(audio.as_ref().map_or(0, |a| a.sample_rate * self.align())),
            0,
            if streams == 2 { 0x110 } else { 16 },
            self.directory[0][0][3],
            0,
            streams,
            size,
            w,
            h,
            0,
            0,
            0,
            0,
        ])?;
        self.words(&[tag(b"LIST"), HEADER - 96 - 268, tag(b"strl")])?;
        self.words(&[
            tag(b"strh"),
            56,
            tag(b"vids"),
            tag(b"DIB "),
            0,
            0,
            0,
            r.den,
            r.num,
            0,
            frames,
            size,
            u32::MAX,
            0,
            0,
            w | (h << 16),
        ])?;
        self.words(&[tag(b"strf"), 40, 40, w, h, 0x00180001, 0, size, 0, 0, 0, 0])?;
        self.superindex(0, tag(b"00db"))?;
        if let Some(a) = audio {
            let (align, rate) = (self.align(), a.sample_rate);
            self.file.seek(SeekFrom::Start(u64::from(HEADER - 268)))?;
            self.words(&[tag(b"LIST"), SOUND_HEADER - 8, tag(b"strl")])?;
            self.words(&[
                tag(b"strh"),
                56,
                tag(b"auds"),
                0,
                0,
                0,
                0,
                align,
                align * rate,
                0,
                self.samples,
                rate * align,
                u32::MAX,
                align,
                0,
                0,
            ])?;
            self.words(&[
                tag(b"strf"),
                16,
                1 | (u32::from(a.channels) << 16),
                rate,
                rate * align,
                align | (16 << 16),
            ])?;
            self.superindex(1, tag(b"01wb"))?;
        }
        self.file.seek(SeekFrom::Start(u64::from(head - 268)))?;
        self.words(&[tag(b"LIST"), 260, tag(b"odml"), tag(b"dmlh"), 248, frames])?;
        self.file.flush()
    }

    fn append(&mut self) -> io::Result<()> {
        let audio = self.settings.audio.is_some();
        let len = self.pcm.len() as u32;
        let added = 8 + self.size + if audio { 8 + len } else { 0 };
        // At most two standard indexes, two legacy entries per frame.
        let n = self.entries.len() as u32 + 1;
        if n > 1_000_000 || header(&self.settings) + 128 + self.length + added + 48 * n > LIMIT {
            if self.directory[0].len() + 1 == SLOTS {
                return Err(io::Error::other("AVI index full"));
            }
            self.close_segment()?;
            self.file.seek(SeekFrom::Start(self.start + 24))?;
        }
        self.words(&[tag(b"00db"), self.size])?;
        self.file.write_all(&self.pixels)?;
        if audio {
            self.words(&[tag(b"01wb"), len])?;
            self.file.write_all(&self.pcm)?;
            self.pcm.clear();
            self.samples = self
                .samples
                .checked_add(len / self.align())
                .ok_or_else(|| io::Error::other("AVI audio stream too long"))?;
        }
        self.entries.push([20 + self.length, len]);
        self.length += added;
        self.total += 1;
        Ok(())
    }
}

impl Encoder for Writer {
    fn settings(&self) -> &EncodeSettings {
        &self.settings
    }
    fn frames_written(&self) -> u64 {
        self.total.into()
    }
    fn push_audio(&mut self, input: &crate::AudioBuffer) -> Result<(), MediaError> {
        let Some(a) = &self.settings.audio else {
            return Err(MediaError::Unsupported("no AVI audio stream".into()));
        };
        a.validate_input(input)?;
        if self.pcm.len() + input.samples.len() * 2 > 64 << 20 {
            return Err(MediaError::Unsupported("AVI audio chunk too large".into()));
        }
        crate::pcm::Pcm::Int16.write(&input.samples, &mut self.pcm);
        Ok(())
    }
    fn push_frame(&mut self, frame: &CpuFrame) -> Result<(), MediaError> {
        check_frame_size(&self.settings, frame)?;
        let frame = convert_frame_cow(frame, PixelFormat::Rgba8, AlphaMode::Opaque);
        let rows = frame.data.chunks_exact(frame.width as usize * 4);
        for (src, dst) in rows
            .rev()
            .zip(self.pixels.chunks_exact_mut(self.stride as usize))
        {
            for (p, q) in src
                .as_chunks::<4>()
                .0
                .iter()
                .zip(dst.as_chunks_mut::<3>().0)
            {
                q.copy_from_slice(&[p[2], p[1], p[0]]);
            }
        }
        self.append()
            .map_err(|e| MediaError::write(&self.settings.path, e))
    }
    fn finish(mut self: Box<Self>) -> Result<EncodeOutput, MediaError> {
        if !self.pcm.is_empty() {
            return Err(MediaError::Unsupported(
                "AVI sound without a video frame".into(),
            ));
        }
        self.finish_file()
            .map_err(|e| MediaError::write(&self.settings.path, e))?;
        Ok(EncodeOutput {
            files: vec![self.settings.path],
            frames: self.total.into(),
            ..Default::default()
        })
    }
    fn abort(self: Box<Self>) {
        drop(self.file);
        let _ = std::fs::remove_file(self.settings.path);
    }
}

#[cfg(test)]
#[test]
fn avi_interleaves_pcm_with_video_and_indexes_both() {
    use crate::{AudioBuffer, ColorInfo, FrameRate, PixelAspect, export::AudioEncodeSettings};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clip.avi");
    let mut s = EncodeSettings::new(&path, VideoCodec::Avi, 3, 2, FrameRate::FPS_25);
    s.audio = Some(AudioEncodeSettings {
        sample_rate: 48000,
        channels: 2,
        codec: "pcm_s16le".into(),
    });
    let mut enc = Avi.create(&s).expect("AVI PCM");
    let frame = CpuFrame {
        width: 3,
        height: 2,
        format: PixelFormat::Rgba8,
        alpha: AlphaMode::Opaque,
        data: vec![255; 24],
        color: ColorInfo::srgb(),
        pixel_aspect: PixelAspect::SQUARE,
    };
    for _ in 0..3 {
        enc.push_audio(&AudioBuffer {
            sample_rate: 48000,
            channels: 2,
            samples: [0.5, -0.5].repeat(1920),
        })
        .unwrap();
        enc.push_frame(&frame).unwrap();
    }
    enc.finish().unwrap();
    let bytes = std::fs::read(path).unwrap();
    let at = |tag: &[u8]| bytes.windows(4).position(|s| s == tag).unwrap();
    let get = |i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    assert_eq!(get(at(b"idx1") + 4), 6 * 16);
    for stream in [b"ix00", b"ix01"] {
        assert_eq!(get(at(stream) + 12), 3);
    }
    let mut p = at(b"movi") + 4;
    for _ in 0..3 {
        assert_eq!(&bytes[p..p + 4], b"00db");
        p += 8 + get(p + 4) as usize;
        assert_eq!(&bytes[p..p + 4], b"01wb");
        assert_eq!(get(p + 4), 1920 * 4);
        assert_eq!(&bytes[p + 8..p + 12], &[0, 64, 0, 192]);
        p += 8 + 1920 * 4;
    }
}

/// By another reader than Windows' own: every pixel and every sample.
#[cfg(all(test, target_os = "linux", feature = "movie-tests"))]
#[test]
fn an_avi_is_read_as_it_was_written() {
    use crate::export::AudioEncodeSettings;
    use crate::{AudioBuffer, AudioSource as _, ColorInfo, FileAudio, FrameRate, FrameRequest};
    use crate::{MediaFormats, OpenOptions, PixelAspect};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("clip.avi");
    // (Rows are filled up to four bytes.)
    let (width, height) = (35, 18);
    let rate = FrameRate::new(30_000, 1001);
    let mut s = EncodeSettings::new(&path, VideoCodec::Avi, width, height, rate);
    s.audio = Some(AudioEncodeSettings {
        sample_rate: 48_000,
        channels: 2,
        codec: "pcm_s16le".into(),
    });
    let picture = |n: u32| -> Vec<u8> {
        let pixels = (0..width * height).flat_map(|i| [i, i / 7, n * 40, 255].map(|v| v as u8));
        pixels.collect()
    };
    let wave: Vec<f32> = (0..2 * 8008)
        .map(|i| (i as f32 * 0.03).sin() / 2.0)
        .collect();
    let mut writer = Avi.create(&s).unwrap();
    for (n, samples) in wave.chunks(2 * 1602).enumerate() {
        let samples = samples.to_vec();
        writer
            .push_audio(&AudioBuffer {
                sample_rate: 48_000,
                channels: 2,
                samples,
            })
            .unwrap();
        writer
            .push_frame(&CpuFrame {
                width,
                height,
                format: PixelFormat::Rgba8,
                alpha: AlphaMode::Opaque,
                data: picture(n as u32),
                color: ColorInfo::srgb(),
                pixel_aspect: PixelAspect::SQUARE,
            })
            .unwrap();
    }
    writer.finish().unwrap();
    let mut movie = MediaFormats::builtin()
        .open(&path, &OpenOptions::default())
        .unwrap();
    let video = movie.info().video.clone().unwrap();
    assert_eq!((video.width, video.height), (width, height));
    assert_eq!((video.frame_rate, video.frame_count), (Some(rate), Some(5)));
    for n in [4, 0, 2, 3, 1] {
        let frame = movie.decode_cpu(&FrameRequest::new(n)).unwrap();
        let shown = convert_frame_cow(&frame, PixelFormat::Rgba8, AlphaMode::Opaque);
        assert!(shown.data == picture(n as u32), "frame {n}");
    }
    let mut sound = FileAudio::open(&path).unwrap();
    let heard = sound.read(0, 20_000).unwrap();
    assert_eq!((heard.sample_rate, heard.channels), (48_000, 2));
    assert_eq!(heard.samples.len(), wave.len());
    let off = heard.samples.iter().zip(&wave).map(|(a, b)| (a - b).abs());
    assert!(off.fold(0.0, f32::max) < 1e-4);
}
