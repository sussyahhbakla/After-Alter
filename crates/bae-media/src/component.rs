//! In-process optional decoder. Resolve only the pinned ABI in BAE's data
//! directory (on Linux also beside the program and among the system's
//! libraries). No external executable or temporary movie.
use crate::mp4::Fragments;
use crate::{
    AlphaMode, ColorInfo, CpuFrame, FrameRate, FrameRequest, GpuFrame, MediaError, MediaFormat,
    MediaGpu, MediaInfo, MediaKind, MediaSource, PixelAspect, SampleType, VideoInfo,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};
const BRIDGE_SLOTS: usize = 3;
const LOOKAHEAD: usize = 2;

mod admission;
#[cfg(windows)]
mod cuda;
#[cfg(any(
    test,
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
mod download;
mod ffi;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
mod install;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
pub use download::Progress;
#[cfg(any(
    all(windows, target_arch = "x86_64"),
    all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )
))]
pub use install::{DOWNLOAD, install};
mod pixels;
mod queue;
mod reader;
mod sound;
use reader::Reader;
pub(crate) use sound::Sound;
/// Directory for the separately installed shared libraries.
pub fn directory() -> Option<PathBuf> {
    bae_platform::dirs::AppDirs::resolve()
        .ok()
        .map(|d| d.data.join("Decoders").join("ffmpeg"))
}
/// The folders that can hold an FFmpeg for BAE, with the libraries in `lib` and the program in
/// `bin`, in the order they are looked at: the one `BAE_FFMPEG` names, what the user downloaded,
/// what came with BAE. The system's own is what is left.
#[cfg(target_os = "linux")]
pub(crate) fn folders() -> Vec<PathBuf> {
    let named = named().and_then(|named| {
        // (The program is in `bin`, or alone in its folder.)
        let folder = match named.is_dir() {
            true => return Some(named),
            false => named.parent()?,
        };
        let above = folder.parent().filter(|_| folder.ends_with("bin"));
        Some(above.unwrap_or(folder).to_path_buf())
    });
    let dirs = bae_platform::dirs::AppDirs::resolve().ok();
    let shipped = dirs.and_then(|d| d.shipped("ffmpeg"));
    let folders = [named, directory(), shipped];
    folders.into_iter().flatten().collect()
}
#[cfg(not(target_os = "linux"))]
fn folders() -> Vec<PathBuf> {
    directory().into_iter().collect()
}
/// What `BAE_FFMPEG` names, a folder or a program; not one that is only looked up in `PATH`.
#[cfg(target_os = "linux")]
pub(crate) fn named() -> Option<PathBuf> {
    let named = PathBuf::from(std::env::var_os("BAE_FFMPEG").filter(|v| !v.is_empty())?);
    let alone = named.components().count() == 1;
    std::path::absolute(&named).ok().filter(|_| !alone)
}
/// Every required library and entry point must be available at the expected ABI.
pub fn installed() -> bool {
    ffi::api().is_some()
}

const MOVIES: &[&str] = &[
    "mp4", "mov", "m4v", "qt", "3gp", "mkv", "avi", "webm", "wmv", "mxf", "mts", "m2ts", "m2t",
    "ts", "mpg", "mpeg", "vob", "m1v", "m2v", "flv", "dv", "dif", "h263", "263", "ogv",
];
pub(crate) fn supports(path: &Path) -> bool {
    crate::audio::is_audio_file(path)
        || path
            .extension()
            .is_some_and(|ext| MOVIES.iter().any(|s| ext.eq_ignore_ascii_case(s)))
}
fn dimensions(path: &Path, w: i32, h: i32) -> Result<(u32, u32), MediaError> {
    if !(1..=32768).contains(&w)
        || !(1..=32768).contains(&h)
        || i64::from(w) * i64::from(h) > 134_217_728
    {
        return Err(MediaError::decode(path, "invalid video dimensions"));
    }
    Ok((w as u32, h as u32))
}
/// The pixels of a camera's tape (DV). It says 4:3 or 16:9, which FFmpeg takes for the shape of
/// all 720 columns. By the standard some of them are the edges, and AE's pixels are those: footage
/// and the composition presets for it fit.
fn of_a_tape(aspect: PixelAspect) -> PixelAspect {
    let (num, den) = match (aspect.num, aspect.den) {
        (8, 9) => (10, 11),
        (32, 27) => (40, 33),
        (16, 15) => (128, 117),
        (64, 45) => (512, 351),
        other => other,
    };
    PixelAspect::new(num, den)
}
fn metadata(reader: &Reader, fragments: Option<Fragments>) -> Result<MediaInfo, MediaError> {
    let s = reader.stream();
    let p = reader.params();
    let (width, height) = dimensions(&reader.path, p.width, p.height)?;
    let rates = [s.rate, s.guessed].into_iter().filter(|r| r.valid());
    let mut rates = rates.map(|r| FrameRate::new(r.num as u32, r.den as u32));
    // (Of a camera's tape the first is the unit of FFmpeg's times: 60000.)
    let usual = rates.clone().find(|rate| rate.as_f64() < 1000.0);
    let rate = (usual.or_else(|| rates.next()))
        .ok_or_else(|| MediaError::decode(&reader.path, "unknown frame rate"))?;
    // (FFmpeg counts the pictures the header has and takes the wait on the first into the rate.)
    let rate = fragments
        .and_then(|f| crate::time::frame_rate_from_f64(f.rate()))
        .unwrap_or(rate);
    let by_length = reader
        .duration(s)
        .map(|v| (v * rate.as_f64()).round().max(1.) as u64);
    let count = if let Some(fragments) = fragments {
        Some(fragments.samples)
    } else if s.frames > 0 {
        // (Among them are those that the edits of the movie cut away.)
        Some(by_length.unwrap_or(u64::MAX).min(s.frames as u64))
    } else {
        by_length
    };
    let aspect = if p.aspect.valid() {
        PixelAspect::new(p.aspect.num as u32, p.aspect.den as u32)
    } else {
        PixelAspect::new(1, 1)
    };
    let codec = reader.name(p);
    let tape = codec == "dvvideo";
    let pixel = pixels::descriptor(reader.api, p.format)?;
    let depth = pixel.planes[0].bits as u8;
    let rgb = pixel.flags & 32 != 0;
    let video = VideoInfo {
        width,
        height,
        frame_rate: Some(rate),
        frame_count: count,
        pixel_aspect: if tape { of_a_tape(aspect) } else { aspect },
        bit_depth: depth,
        sample_type: SampleType::UInt,
        alpha: if pixel.flags & 128 != 0 {
            AlphaMode::Straight
        } else {
            AlphaMode::Opaque
        },
        alpha_unlabeled: false,
        matte: [0; 3],
        color: ColorInfo::from_cicp(
            p.primaries as u8,
            p.transfer as u8,
            if rgb { 0 } else { p.matrix as u8 },
            rgb || p.range == 2,
        ),
        codec,
    };
    Ok(MediaInfo {
        path: reader.path.clone(),
        kind: MediaKind::Movie,
        format: "ffmpeg".into(),
        video: Some(video),
        audio: reader.audio_tracks(),
        timecode: None,
        sequence: None,
    })
}
#[derive(Debug)]
pub(crate) struct Movies;
impl MediaFormat for Movies {
    fn id(&self) -> &str {
        "ffmpeg"
    }
    fn extensions(&self) -> &[&str] {
        MOVIES
    }
    /// On Linux, where nothing else reads them, MP4 and QuickTime movies whatever their name is.
    /// (Photos have the same boxes, and a format of their own before this one.)
    fn sniff(&self, header: &[u8]) -> bool {
        cfg!(target_os = "linux") && crate::source::sniff_iso_bmff(header)
    }
    fn priority(&self) -> i32 {
        -1
    }
    fn is_image(&self) -> bool {
        false
    }
    fn open(&self, path: &Path) -> Result<Box<dyn MediaSource>, MediaError> {
        self.open_as(path, false)
    }
}
impl Movies {
    /// `photo`: where it does not say what its colours are they are those of photos, not of a
    /// movie of that size.
    pub(crate) fn open_as(
        &self,
        path: &Path,
        photo: bool,
    ) -> Result<Box<dyn MediaSource>, MediaError> {
        let cancel = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        let try_hw = crate::media_foundation::hardware_enabled();
        #[cfg(not(windows))]
        let try_hw = cfg!(target_os = "macos");
        let reader = Reader::open(path, 0, try_hw, cancel)?;
        let moov = crate::mp4::read_moov(path);
        let moov = moov.as_deref();
        let fragments = moov.and_then(|moov| crate::mp4::fragments(path, moov));
        let mut info = metadata(&reader, fragments)?;
        if let Some(video) = info.video.as_mut().filter(|_| photo) {
            video.color.as_a_photo();
        }
        let orientation = moov.and_then(crate::mp4::orientation).unwrap_or_default();
        let display = crate::orientation::Display::new(&info, orientation);
        let video = info.video.as_ref().unwrap();
        let wait = fragments.map_or(0.0, |f| f.wait(1_000_000) as f64 / 1e6);
        Ok(Box::new(Movie {
            queue: queue::Queue::new(reader, video, wait),
            #[cfg(windows)]
            wait,
            info,
            display,
            #[cfg(windows)]
            bridge: None,
        }))
    }
}
struct Movie {
    queue: queue::Queue,
    /// The first picture is shown so much longer than the others, in seconds.
    #[cfg(windows)]
    wait: f64,
    info: MediaInfo,
    display: crate::orientation::Display,
    #[cfg(windows)]
    bridge: Option<cuda::Bridge>,
}
impl Movie {
    fn get(&mut self, index: i64) -> Result<reader::Image, MediaError> {
        crate::source::check_index(&self.info, index)?;
        self.queue.get(index)
    }
    fn cpu_picture<'a>(
        &'a self,
        img: &'a mut reader::Image,
    ) -> Result<pixels::Picture<'a>, MediaError> {
        crate::timing::note_decoder(
            match img.frame().format {
                ffi::CUDA => "FFmpeg NVDEC readback",
                ffi::VIDEOTOOLBOX => "FFmpeg VideoToolbox",
                _ => "FFmpeg software",
            }
            .into(),
        );
        img.download()?;
        pixels::Picture::new(
            img.api,
            img.frame(),
            self.info.video.as_ref().unwrap(),
            self.display.orientation,
        )
    }
}
impl MediaSource for Movie {
    fn info(&self) -> &MediaInfo {
        self.display.info(&self.info)
    }
    fn interrupt_handle(&self) -> Option<Arc<AtomicBool>> {
        Some(self.queue.cancel())
    }
    /// From the sample table, for the clips a package is cut to (the other
    /// systems cut with their own readers).
    #[cfg(target_os = "linux")]
    fn sync_frames(&mut self) -> Option<Vec<i64>> {
        let video = self.info.video.as_ref()?;
        let (rate, count) = (video.frame_rate?, video.frame_count? as i64);
        let moov = crate::mp4::read_moov(&self.info.path)?;
        let pictures = crate::mp4::pictures(&moov, rate)?;
        let keys = pictures.iter().filter(|p| p.time.sync && p.frame < count);
        let mut sync: Vec<i64> = keys.map(|p| p.frame).collect();
        sync.dedup();
        Some(sync)
    }
    fn decode_cpu(&mut self, request: &FrameRequest) -> Result<CpuFrame, MediaError> {
        let mut img = self.get(request.index)?;
        self.cpu_picture(&mut img)?.cpu()
    }
    fn decode_gpu(
        &mut self,
        request: &FrameRequest,
        gpu: &MediaGpu,
    ) -> Result<GpuFrame, MediaError> {
        let mut img = self.get(request.index)?;
        #[cfg(windows)]
        if img.frame().format == ffi::CUDA {
            let frame = img.frame();
            let video = self.info.video.as_ref().unwrap();
            let result = (|| {
                if self.bridge.is_none() {
                    self.bridge = Some(cuda::Bridge::new(gpu, img.api, frame)?);
                }
                self.bridge.as_mut().unwrap().convert(
                    gpu,
                    request,
                    frame,
                    video,
                    self.display.orientation,
                )
            })();
            match result {
                Ok(out) => {
                    crate::timing::note_decoder("FFmpeg NVDEC D3D12".into());
                    return Ok(out);
                }
                Err(e) => {
                    tracing::warn!("Direct CUDA handoff unavailable: {e}");
                    self.bridge = None;
                    // Avoid a device-to-host transfer on every subsequent
                    // frame when the renderer uses a different adapter.
                    let reader = Reader::open(&self.info.path, 0, false, self.queue.cancel())?;
                    self.queue = queue::Queue::new(reader, video, self.wait);
                    img = self.get(request.index)?;
                }
            }
        }
        self.cpu_picture(&mut img)?.gpu(request, gpu)
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::MediaFormats;

    /// The name says nothing: a movie is told by its first bytes, and a photo in the same kind of
    /// boxes stays one.
    #[test]
    fn a_movie_is_known_under_any_name() {
        let dir = tempfile::tempdir().unwrap();
        let formats = MediaFormats::builtin();
        for (brand, names, id) in [
            (
                b"isom",
                ["clip", "clip.dat", "clip.mp4", "clip.png"],
                "ffmpeg",
            ),
            (
                b"qt  ",
                ["clip", "clip.dat", "clip.mov", "clip.avi"],
                "ffmpeg",
            ),
            (
                b"heic",
                ["photo", "photo.mp4", "photo.heic", "p.jpg"],
                "heif",
            ),
            (
                b"avif",
                ["photo", "photo.mp4", "photo.avif", "p.mov"],
                "avif",
            ),
        ] {
            let boxes: [&[u8]; 5] = [b"\0\0\0\x18ftyp", brand, &[0; 4], brand, b"mif1"];
            for name in names {
                let path = dir.path().join(name);
                std::fs::write(&path, boxes.concat()).unwrap();
                assert_eq!(formats.find(&path).unwrap().id(), id, "{name}");
            }
        }
        // Nor is the decoder offered for movies with the usual names only.
        if !installed() {
            let cache = Arc::new(crate::FrameCache::new(1 << 20));
            let library = crate::MediaLibrary::new(formats, cache);
            std::fs::write(dir.path().join("clip"), b"\0\0\0\x18ftypisom").unwrap();
            assert!(library.needs_component(&dir.path().join("clip")));
        }
    }

    #[test]
    #[cfg(feature = "movie-tests")]
    fn a_movie_opens_under_any_name() {
        use std::os::unix::ffi::OsStrExt as _;
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let dir = tempfile::tempdir().unwrap();
        // (Old archives have names in other encodings than UTF-8.)
        for name in [
            &b"clip"[..],
            b"clip.dat",
            b"\x83\x8b\xff.mp4",
            b"100% \"a\":b?.mp4",
        ] {
            let path = dir.path().join(std::ffi::OsStr::from_bytes(name));
            std::fs::copy(fixtures.join("h264-422-10-rows.mp4"), &path).unwrap();
            let mut movie = MediaFormats::builtin()
                .open(&path, &crate::OpenOptions::default())
                .unwrap();
            let frame = movie.decode_cpu(&FrameRequest::new(0)).unwrap();
            assert_eq!((frame.width, frame.height), (128, 64));
        }
    }
}
