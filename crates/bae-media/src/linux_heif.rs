//! HEIC, HEIF and AVIF photos on Linux, by the system's libheif, which is loaded when the first
//! one is opened. It puts the tiles of a photo together and turns it upright itself.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::mem::ManuallyDrop;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::slice::from_raw_parts;
use std::sync::Arc;
use std::time::{Duration, Instant};

use libloading::Library;
use parking_lot::{Mutex, RwLock, RwLockReadGuard};

use crate::small::Small;
use crate::{AlphaMode, ColorInfo, PixelFormat};

/// What is said where the library is missing: English, for the import's table.
pub(crate) const MISSING: &str = "HEIC and HEIF photos need libheif with a decoder for HEVC. Install it and import again. CachyOS, Arch: sudo pacman -S libheif. Ubuntu, Debian: sudo apt install libheif1 libheif-plugin-libde265. Fedora: libheif-freeworld of RPM Fusion.";

/// The same for AVIF photos that nothing else can read whole.
pub(crate) const MISSING_AVIF: &str = "AVIF photos with transparency, and very large ones, need libheif with a decoder for AV1. Install it and import again. CachyOS, Arch: sudo pacman -S libheif. Ubuntu, Debian: sudo apt install libheif1 libheif-plugin-aomdec. Fedora: sudo dnf install libheif.";

type Ptr = *mut c_void;

/// `heif_error`: 0 is none.
#[repr(C)]
struct Error {
    code: c_int,
    detail: c_int,
    message: *const c_char,
}

/// The first fields of `heif_color_profile_nclx`: code points of H.273.
#[repr(C)]
struct Codes {
    version: u8,
    primaries: c_int,
    transfer: c_int,
    matrix: c_int,
}

/// `heif_colorspace_RGB`
const RGB: c_int = 1;
/// `heif_chroma_interleaved_RGBA`, of 8 bits.
const RGBA: c_int = 11;
/// `heif_chroma_interleaved_RRGGBBAA_LE` or `_BE`: numbers of 16 bits, of which it uses as many
/// as the photo has.
const RGBA_DEEP: c_int = if cfg!(target_endian = "little") {
    15
} else {
    13
};
/// `heif_channel_interleaved`
const INTERLEAVED: c_int = 10;

macro_rules! functions {
    ($($name:ident: fn($($argument:ty),*) $(-> $result:ty)?;)*) => {
        /// The functions of `libheif/heif.h` that are used here.
        #[allow(non_snake_case)]
        struct Api {
            begin: Option<unsafe extern "C" fn(Ptr) -> Error>,
            end: Option<unsafe extern "C" fn()>,
            $($name: unsafe extern "C" fn($($argument),*) $(-> $result)?,)*
        }

        impl Api {
            fn load() -> Result<Self, libloading::Error> {
                // SAFETY: the library belongs to the system, and the functions are declared as in
                // its header. It stays loaded.
                unsafe {
                    let library = ManuallyDrop::new(Library::new("libheif.so.1")?);
                    let api = Self {
                        // (Versions before 1.13 do without them.)
                        begin: library.get(b"heif_init").ok().map(|begin| *begin),
                        end: library.get(b"heif_deinit").ok().map(|end| *end),
                        $($name: *library.get(stringify!($name).as_bytes())?,)*
                    };
                    if let Some(begin) = api.begin {
                        begin(null_mut());
                    }
                    Ok(api)
                }
            }
        }
    };
}
functions! {
    heif_get_version: fn() -> *const c_char;
    heif_have_decoder_for_format: fn(c_int) -> c_int;
    heif_context_alloc: fn() -> Ptr;
    heif_context_free: fn(Ptr);
    heif_context_read_from_file: fn(Ptr, *const c_char, *const c_void) -> Error;
    heif_context_get_primary_image_handle: fn(Ptr, *mut Ptr) -> Error;
    heif_image_handle_release: fn(Ptr);
    heif_image_handle_get_width: fn(Ptr) -> c_int;
    heif_image_handle_get_height: fn(Ptr) -> c_int;
    heif_image_handle_get_luma_bits_per_pixel: fn(Ptr) -> c_int;
    heif_image_handle_has_alpha_channel: fn(Ptr) -> c_int;
    heif_image_handle_is_premultiplied_alpha: fn(Ptr) -> c_int;
    heif_image_handle_get_raw_color_profile_size: fn(Ptr) -> usize;
    heif_image_handle_get_raw_color_profile: fn(Ptr, *mut u8) -> Error;
    heif_image_handle_get_nclx_color_profile: fn(Ptr, *mut *mut Codes) -> Error;
    heif_nclx_color_profile_free: fn(*mut Codes);
    heif_image_handle_get_number_of_thumbnails: fn(Ptr) -> c_int;
    heif_image_handle_get_list_of_thumbnail_IDs: fn(Ptr, *mut u32, c_int) -> c_int;
    heif_image_handle_get_thumbnail: fn(Ptr, u32, *mut Ptr) -> Error;
    heif_decode_image: fn(Ptr, *mut Ptr, c_int, c_int, *const c_void) -> Error;
    heif_image_release: fn(Ptr);
    heif_image_get_width: fn(Ptr, c_int) -> c_int;
    heif_image_get_height: fn(Ptr, c_int) -> c_int;
    heif_image_get_bits_per_pixel_range: fn(Ptr, c_int) -> c_int;
    heif_image_get_plane_readonly: fn(Ptr, c_int, *mut c_int) -> *const u8;
}

/// The library. Looked for again while there is none: it may be installed meanwhile.
fn api() -> Option<&'static Api> {
    static API: Mutex<Option<&'static Api>> = Mutex::new(None);
    let mut api = API.lock();
    if api.is_none() {
        // (It can decode with an FFmpeg of its own: BAE's has to be there before that one.)
        crate::component::installed();
        match Api::load() {
            Ok(loaded) => {
                // SAFETY: a constant text.
                let version = unsafe { CStr::from_ptr((loaded.heif_get_version)()) };
                tracing::info!("photos are read by libheif {}", version.to_string_lossy());
                *api = Some(Box::leak(Box::new(loaded)));
            }
            Err(error) => tracing::debug!(%error, "no libheif"),
        }
    }
    *api
}

/// Whoever has a photo of the library open shares this.
static AT_WORK: RwLock<()> = RwLock::new(());

/// Whether there is a library that can decode what is in AVIF, or in HEIC. (Some systems have
/// the decoders in packages of their own.)
pub(crate) fn reads(avif: bool) -> bool {
    // `heif_compression_AV1`, `heif_compression_HEVC`
    let codec = if avif { 4 } else { 1 };
    api().is_some_and(|api| {
        let decodes = || {
            let _at_work = AT_WORK.read();
            // SAFETY: it takes any number.
            unsafe { (api.heif_have_decoder_for_format)(codec) != 0 }
        };
        decodes() || api.begun_again() && decodes()
    })
}

impl Api {
    /// The library looks for its decoders when it begins, and only then: one may have been
    /// installed since. Whether it has looked again now.
    fn begun_again(&self) -> bool {
        static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
        let (Some(begin), Some(end)) = (self.begin, self.end.filter(|_| false)) else {
            return false;
        };
        let mut looked = LOOKED.lock();
        // (Not for each of many photos.)
        if looked.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return false;
        }
        let Some(_alone) = AT_WORK.try_write() else {
            return false;
        };
        *looked = Some(Instant::now());
        // SAFETY: nobody has anything of the library: its photos are read by this file alone.
        unsafe {
            end();
            begin(null_mut());
        }
        true
    }
}

/// The main picture of a file.
struct Photo<'a> {
    _at_work: RwLockReadGuard<'static, ()>,
    api: &'static Api,
    path: &'a Path,
    context: Ptr,
    picture: Ptr,
}

impl Drop for Photo<'_> {
    fn drop(&mut self) {
        // SAFETY: both are its own, and it has no other.
        unsafe {
            if !self.picture.is_null() {
                (self.api.heif_image_handle_release)(self.picture);
            }
            (self.api.heif_context_free)(self.context);
        }
    }
}

/// What a photo is, without decoding it.
pub(crate) struct Described {
    pub size: [u32; 2],
    pub bits: u8,
    pub color: ColorInfo,
    pub alpha: AlphaMode,
}

pub(crate) fn described(path: &Path) -> Option<Described> {
    let photo = Photo::open(path)?;
    Some(Described {
        size: photo.size(photo.picture)?,
        bits: photo.bits(),
        color: photo.color(),
        alpha: photo.alpha(),
    })
}

/// A photo as it is in the file, in the colours and with the alpha of [`described`].
pub(crate) fn decoded(path: &Path) -> Option<(u32, u32, PixelFormat, Vec<u8>)> {
    let photo = Photo::open(path)?;
    let ([width, height], pixels) = photo.pixels(photo.picture, photo.bits() > 8)?;
    let format = match photo.bits() > 8 {
        true => PixelFormat::Rgba16,
        false => PixelFormat::Rgba8,
    };
    Some((width, height, format, pixels))
}

/// A photo inside `room`, from the small one that is in most files.
pub(crate) fn small(path: &Path, room: [u32; 2]) -> Option<Small> {
    let photo = Photo::open(path)?;
    let (size, mut rgba) = match photo.thumbnail(room) {
        Some(small) => small,
        None => photo.pixels(photo.picture, false)?,
    };
    if photo.alpha() == AlphaMode::Straight {
        for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
            for c in [r, g, b] {
                *c = ((u32::from(*c) * u32::from(*a) + 127) / 255) as u8;
            }
        }
    }
    Some(Small { size, rgba }.inside(room))
}

impl<'a> Photo<'a> {
    fn open(path: &'a Path) -> Option<Self> {
        let api = api()?;
        let at_work = AT_WORK.read();
        let name = CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: the context is this photo's own, and the name ends with a zero.
        let photo = unsafe {
            let context = (api.heif_context_alloc)();
            if context.is_null() {
                return None;
            }
            let mut photo = Self {
                _at_work: at_work,
                api,
                path,
                context,
                picture: null_mut(),
            };
            let read = (api.heif_context_read_from_file)(context, name.as_ptr(), null());
            fine(path, &read)?;
            let main = (api.heif_context_get_primary_image_handle)(context, &mut photo.picture);
            fine(path, &main)?;
            photo
        };
        let [width, height] = photo.size(photo.picture)?;
        crate::still::check_dimensions(path, width.into(), height.into()).ok()?;
        Some(photo)
    }

    /// As it is seen: upright, and without what is cut off.
    fn size(&self, picture: Ptr) -> Option<[u32; 2]> {
        if picture.is_null() {
            return None;
        }
        // SAFETY: a picture of this file.
        let size = unsafe {
            [
                (self.api.heif_image_handle_get_width)(picture),
                (self.api.heif_image_handle_get_height)(picture),
            ]
        };
        let size = size.map(|side| u32::try_from(side).unwrap_or(0));
        (!size.contains(&0)).then_some(size)
    }

    fn bits(&self) -> u8 {
        // SAFETY: the picture of this file.
        let bits = unsafe { (self.api.heif_image_handle_get_luma_bits_per_pixel)(self.picture) };
        // (Below 0: it is not known.)
        bits.clamp(8, 16) as u8
    }

    fn alpha(&self) -> AlphaMode {
        // SAFETY: the picture of this file.
        let multiplied =
            unsafe { (self.api.heif_image_handle_is_premultiplied_alpha)(self.picture) != 0 };
        match (self.has_alpha(self.picture), multiplied) {
            (false, _) => AlphaMode::Opaque,
            (true, true) => AlphaMode::Premultiplied,
            (true, false) => AlphaMode::Straight,
        }
    }

    fn has_alpha(&self, picture: Ptr) -> bool {
        // SAFETY: a picture of this file.
        unsafe { (self.api.heif_image_handle_has_alpha_channel)(picture) != 0 }
    }

    /// The profile in it, or else the colours it names; sRGB where it says nothing.
    fn color(&self) -> ColorInfo {
        let mut color = ColorInfo::srgb();
        // SAFETY: the profile is written into memory of the size that is said; what is made for
        // the codes is given back.
        unsafe {
            let size = (self.api.heif_image_handle_get_raw_color_profile_size)(self.picture);
            if (1..=16 << 20).contains(&size) {
                let mut profile = vec![0; size];
                let get = self.api.heif_image_handle_get_raw_color_profile;
                if get(self.picture, profile.as_mut_ptr()).code == 0 {
                    color.icc_profile = Some(Arc::from(profile));
                    return color;
                }
            }
            let mut codes: *mut Codes = null_mut();
            let get = self.api.heif_image_handle_get_nclx_color_profile;
            if get(self.picture, &mut codes).code == 0 && !codes.is_null() {
                let of = |code: c_int| u8::try_from(code).ok().filter(|code| *code != 2);
                let [primaries, transfer] = [(*codes).primaries, (*codes).transfer].map(of);
                (self.api.heif_nclx_color_profile_free)(codes);
                if let (Some(primaries), Some(transfer)) = (primaries, transfer)
                    && (primaries, transfer) != (1, 13)
                {
                    color = ColorInfo::from_cicp(primaries, transfer, 0, true);
                }
            }
        }
        color
    }

    /// `picture` as RGBA: bytes, or (`deep`) numbers of 16 bits.
    fn pixels(&self, picture: Ptr, deep: bool) -> Option<([u32; 2], Vec<u8>)> {
        struct Image(&'static Api, Ptr);
        impl Drop for Image {
            fn drop(&mut self) {
                // SAFETY: it is its own.
                unsafe { (self.0.heif_image_release)(self.1) }
            }
        }
        let api = self.api;
        let mut image = null_mut();
        // SAFETY: a picture of this file; what comes out has rows of the length that is said.
        unsafe {
            let layout = if deep { RGBA_DEEP } else { RGBA };
            let made = (api.heif_decode_image)(picture, &mut image, RGB, layout, null());
            fine(self.path, &made)?;
            if image.is_null() {
                return None;
            }
            let image = Image(api, image);
            let size = [
                (api.heif_image_get_width)(image.1, INTERLEAVED),
                (api.heif_image_get_height)(image.1, INTERLEAVED),
            ];
            let [width, height] = size.map(|side| u32::try_from(side).unwrap_or(0));
            crate::still::check_dimensions(self.path, width.into(), height.into()).ok()?;
            let row = width as usize * if deep { 8 } else { 4 };
            let mut stride = 0;
            let rows = (api.heif_image_get_plane_readonly)(image.1, INTERLEAVED, &mut stride);
            let stride = usize::try_from(stride).ok().filter(|s| *s >= row)?;
            if rows.is_null() {
                return None;
            }
            let mut pixels = Vec::with_capacity(row * height as usize);
            for y in 0..height as usize {
                pixels.extend_from_slice(from_raw_parts(rows.add(y * stride), row));
            }
            if deep {
                let bits = (api.heif_image_get_bits_per_pixel_range)(image.1, INTERLEAVED);
                let most = (1_u32 << bits.clamp(8, 16)) - 1;
                for value in pixels.as_chunks_mut::<2>().0 {
                    let v = u32::from(u16::from_ne_bytes(*value)).min(most);
                    *value = (((v * 65_535 + most / 2) / most) as u16).to_ne_bytes();
                }
            }
            Some(([width, height], pixels))
        }
    }

    /// The smallest of the pictures beside the main one that is enough for `room`.
    fn thumbnail(&self, room: [u32; 2]) -> Option<([u32; 2], Vec<u8>)> {
        struct Beside(&'static Api, Ptr);
        impl Drop for Beside {
            fn drop(&mut self) {
                if !self.1.is_null() {
                    // SAFETY: it is its own.
                    unsafe { (self.0.heif_image_handle_release)(self.1) }
                }
            }
        }
        let whole = self.size(self.picture)?;
        let wanted = crate::small::fit(whole, room);
        let mut ids = [0; 16];
        // SAFETY: no more are written than there is room for.
        let count = unsafe {
            let count = (self.api.heif_image_handle_get_number_of_thumbnails)(self.picture);
            let count = count.clamp(0, ids.len() as c_int);
            let list = self.api.heif_image_handle_get_list_of_thumbnail_IDs;
            list(self.picture, ids.as_mut_ptr(), count).clamp(0, count) as usize
        };
        let all = ids[..count].iter().filter_map(|id| {
            let mut beside = Beside(self.api, null_mut());
            // SAFETY: one of the pictures that were named.
            let got = unsafe {
                (self.api.heif_image_handle_get_thumbnail)(self.picture, *id, &mut beside.1)
            };
            let size = self.size(beside.1).filter(|_| got.code == 0)?;
            // (Large enough, and of the same shape: some are not turned with it.)
            let enough = size[0] >= wanted[0] && size[1] >= wanted[1];
            let [ours, its] = [whole, size].map(|[w, h]| f64::from(w) / f64::from(h));
            let same = (ours / its - 1.0).abs() < 0.05
                && self.has_alpha(beside.1) == self.has_alpha(self.picture);
            (enough && same).then_some((size, beside))
        });
        let (_, best) = all.min_by_key(|(size, _)| size[0])?;
        self.pixels(best.1, false)
    }
}

/// `None`, and why in the log, where `error` is one.
fn fine(path: &Path, error: &Error) -> Option<()> {
    if error.code == 0 {
        return Some(());
    }
    // SAFETY: a text of the library, or none.
    let said = unsafe { error.message.as_ref().map(|text| CStr::from_ptr(text)) };
    let said = said.unwrap_or_default().to_string_lossy();
    let (code, detail) = (error.code, error.detail);
    tracing::warn!(path = %path.display(), "libheif: {said} ({code}, {detail})");
    None
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::*;
    use crate::{
        ColorPrimaries, FrameRequest, MediaError, MediaFormats, OpenOptions, TransferFunction,
        VideoInfo,
    };

    const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/photos");
    const RED: [u8; 3] = [200, 60, 30];
    const GREEN: [u8; 3] = [30, 180, 60];
    const BLUE: [u8; 3] = [20, 40, 220];
    const YELLOW: [u8; 3] = [220, 200, 40];

    fn heic() -> bool {
        let reads = reads(false);
        if !reads {
            eprintln!("skipped: libheif cannot decode HEVC here");
        }
        reads
    }

    /// What a photo is, and its corners from the top left on, line by line.
    fn seen(path: &Path) -> Result<(VideoInfo, [[f32; 4]; 4]), MediaError> {
        let mut source = MediaFormats::builtin().open(path, &OpenOptions::default())?;
        let video = source.info().video.clone().unwrap();
        let frame = source.decode_cpu(&FrameRequest::new(0))?;
        assert_eq!([frame.width, frame.height], [video.width, video.height]);
        let [right, bottom] = [frame.width - 4, frame.height - 4];
        let corners = [(3, 3), (right, 3), (3, bottom), (right, bottom)];
        Ok((video, corners.map(|(x, y)| frame.pixel_f32(x, y))))
    }

    fn assert_corners(name: &str, seen: [[f32; 4]; 4], colors: [[u8; 3]; 4], alpha: [u8; 4]) {
        for (i, (seen, (color, alpha))) in seen.iter().zip(colors.iter().zip(alpha)).enumerate() {
            let wanted = [color[0], color[1], color[2], alpha];
            for (seen, wanted) in seen.iter().zip(wanted) {
                let off = seen * 255.0 - f32::from(wanted);
                assert!(off.abs() < 3.0, "{name}, corner {i}: {seen}, not {wanted}");
            }
        }
    }

    #[test]
    fn heic_photos_are_read() {
        if !heic() {
            return;
        }
        let (video, corners) = seen(&Path::new(PHOTOS).join("plain.heic")).unwrap();
        assert_eq!([video.width, video.height], [64, 48]);
        assert_eq!((video.bit_depth, video.alpha), (8, AlphaMode::Opaque));
        let profile = video.color.icc_profile.as_deref();
        assert_eq!(profile, Some(&b"the profile of plain.heic"[..]));
        assert_corners("plain", corners, [RED, GREEN, BLUE, YELLOW], [255; 4]);

        // Tiles put together, cut to size and turned, as phones write them.
        let (video, corners) = seen(&Path::new(PHOTOS).join("phone.heic")).unwrap();
        assert_eq!([video.width, video.height], [100, 120]);
        assert_eq!(video.color.primaries, ColorPrimaries::DisplayP3);
        assert_eq!(video.color.transfer, TransferFunction::Srgb);
        assert_corners("phone", corners, [GREEN, YELLOW, RED, BLUE], [255; 4]);

        let (video, corners) = seen(&Path::new(PHOTOS).join("deep.heic")).unwrap();
        assert_eq!(video.bit_depth, 10);
        assert_eq!(video.color.primaries, ColorPrimaries::Bt2020);
        assert_eq!(video.color.transfer, TransferFunction::Pq);
        assert_corners("deep", corners, [RED, GREEN, BLUE, YELLOW], [255; 4]);
    }

    #[test]
    fn photos_keep_their_alpha() {
        for (name, avif) in [("alpha.avif", true), ("alpha.heic", false)] {
            if !reads(avif) {
                eprintln!("skipped: libheif cannot decode {name} here");
                continue;
            }
            let path = Path::new(PHOTOS).join(name);
            let (video, corners) = seen(&path).unwrap();
            assert_eq!(video.alpha, AlphaMode::Straight, "{name}");
            let colors = [RED, GREEN, BLUE, YELLOW];
            assert_corners(name, corners, colors, [255, 128, 255, 128]);

            let small = crate::small::of(&path, [32, 32]).unwrap();
            assert_eq!(small.size, [32, 24]);
            let right = &small.rgba[31 * 4..][..4];
            for (seen, wanted) in right.iter().zip([15, 90, 30, 128_u8]) {
                assert!(seen.abs_diff(wanted) < 4, "{name}: {right:?}");
            }
        }
    }

    /// Runs in a process of its own, where the library finds no decoders at first.
    #[test]
    fn a_decoder_that_is_installed_later_is_found() {
        const PLUGINS: &str = "LIBHEIF_PLUGIN_PATH";
        const CHILD: &str = "BAE_TEST_NO_DECODER";
        let Some(folder) = std::env::var_os(CHILD) else {
            if !reads(true) {
                eprintln!("skipped: libheif cannot decode AV1 here");
                return;
            }
            let folder = tempfile::tempdir().unwrap();
            let name = "linux_heif::tests::a_decoder_that_is_installed_later_is_found";
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args([name, "--exact", "--nocapture"])
                .env(PLUGINS, folder.path())
                .env(CHILD, folder.path())
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
            return;
        };
        if reads(true) {
            eprintln!("skipped: the decoders of libheif are not files of their own here");
            return;
        }
        // Without it the transparency would be lost.
        let photo = Path::new(PHOTOS).join("alpha.avif");
        let said = seen(&photo).map(|(video, _)| video);
        assert!(
            matches!(said, Err(MediaError::Photo(MISSING_AVIF))),
            "{said:?}"
        );

        // Those of the system are beside the library.
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        let mut loaded = maps
            .lines()
            .filter_map(|line| line.split_whitespace().last());
        let library = loaded.find(|file| file.contains("/libheif.so")).unwrap();
        let beside = Path::new(library).parent().unwrap().join("libheif");
        for file in [beside.join("plugins"), beside]
            .iter()
            .filter_map(|folder| folder.read_dir().ok())
            .flatten()
            .map(|file| file.unwrap().path())
            .filter(|file| file.extension().is_some_and(|kind| kind == "so"))
        {
            std::fs::copy(&file, Path::new(&folder).join(file.file_name().unwrap())).unwrap();
        }
        let start = Instant::now();
        while !reads(true) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "it is not looked for"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let (video, _) = seen(&photo).unwrap();
        assert_eq!(video.alpha, AlphaMode::Straight);
    }

    #[test]
    fn a_small_photo_is_the_one_beside_it() {
        if !heic() {
            return;
        }
        let path = Path::new(PHOTOS).join("phone.heic");
        // It is grey, unlike the photo.
        let small = crate::small::of(&path, [20, 24]).unwrap();
        assert_eq!(small.size, [20, 24]);
        assert!(
            small
                .rgba
                .iter()
                .zip([120, 120, 120, 255].iter().cycle())
                .all(|(a, b)| a.abs_diff(*b) < 3)
        );
        // It is too small for this room.
        let small = crate::small::of(&path, [50, 60]).unwrap();
        assert_eq!(small.size, [50, 60]);
        assert!(
            small.rgba[..3]
                .iter()
                .zip(GREEN)
                .all(|(a, b)| a.abs_diff(b) < 4)
        );
    }

    #[test]
    fn photos_that_cannot_be_read_say_so() {
        let folder = tempfile::tempdir().unwrap();
        // A name that is no UTF-8 is none of the reasons.
        let path: PathBuf = folder
            .path()
            .join(OsStr::from_bytes(b"ph\xffoto: 100%.heic"));
        let whole = std::fs::read(Path::new(PHOTOS).join("phone.heic")).unwrap();
        std::fs::write(&path, &whole).unwrap();
        let opened = seen(&path);
        if !heic() {
            assert!(matches!(opened, Err(MediaError::Photo(MISSING))));
            return;
        }
        assert!(opened.is_ok());
        for len in [16, 24, 200, whole.len() - 300, whole.len() - 1] {
            std::fs::write(&path, &whole[..len]).unwrap();
            match seen(&path) {
                Err(MediaError::Photo(said)) => assert!(said.starts_with("Cannot read HEIC")),
                Err(other) => panic!("{len}: {other}"),
                // (The last bytes are the small one's.)
                Ok(_) => assert_eq!(len, whole.len() - 1),
            }
        }
    }
}
