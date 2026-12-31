//! The picture of a file as small as an icon, without decoding the file as it is: a document has
//! one in it (Photoshop, Illustrator), and the system's codecs decode at about the size asked for
//! (of a JPEG they leave most of the work out). Movies, OpenEXR and what else there is have to be
//! decoded ([`shrink`]).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::CpuFrame;

/// A small picture: 8 bits, sRGB, premultiplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Small {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

impl Small {
    /// It inside `room`: each pixel is the mean of what it covers. As it is where there is room.
    pub fn inside(&self, room: [u32; 2]) -> Small {
        let size = fit(self.size, room);
        if size == self.size {
            return self.clone();
        }
        let [width, height] = self.size.map(|side| side as usize);
        let [w, h] = size.map(|side| side as usize);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let rows = y * height / h..((y + 1) * height).div_ceil(h);
            for x in 0..w {
                let columns = x * width / w..((x + 1) * width).div_ceil(w);
                let count = (rows.len() * columns.len()) as u32;
                let mut sum = [0_u32; 4];
                for row in rows.clone() {
                    let row = &self.rgba[(row * width + columns.start) * 4..];
                    for pixel in row.as_chunks::<4>().0.iter().take(columns.len()) {
                        for (sum, value) in sum.iter_mut().zip(pixel) {
                            *sum += u32::from(*value);
                        }
                    }
                }
                rgba.extend(sum.map(|v| ((v + count / 2) / count) as u8));
            }
        }
        Small { size, rgba }
    }

    /// JPEG for opaque thumbnails, PNG for premultiplied thumbnails with alpha.
    pub fn packed(&self) -> Option<Vec<u8>> {
        let ([width, height], mut out) = (self.size, Vec::new());
        let pixels = self.rgba.as_chunks::<4>().0;
        if pixels.iter().all(|[.., alpha]| *alpha == 255) {
            let rgb: Vec<u8> = pixels
                .iter()
                .flat_map(|[r, g, b, _]| [*r, *g, *b])
                .collect();
            let mut jpeg = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
            let color = image::ExtendedColorType::Rgb8;
            jpeg.encode(&rgb, width, height, color).ok()?;
        } else {
            let mut png = png::Encoder::new(&mut out, width, height);
            png.set_color(png::ColorType::Rgba);
            png.set_compression(png::Compression::Fast);
            let mut writer = png.write_header().ok()?;
            writer.write_image_data(&self.rgba).ok()?;
            writer.finish().ok()?;
        }
        Some(out)
    }

    /// Decode a cached thumbnail with a strict pixel budget, including video strips.
    pub fn unpack(bytes: Vec<u8>, limit: usize) -> Option<Small> {
        if bytes.starts_with(&[0xff, 0xd8]) {
            let frame =
                crate::still::decode_jpeg_bounded(Path::new("thumbnail"), bytes, limit).ok()?;
            return Some(Small {
                size: [frame.width, frame.height],
                rgba: frame.data,
            });
        }
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .ok()?;
        let length = reader.output_buffer_size()?;
        if length > limit.saturating_mul(4)
            || reader.output_color_type() != (png::ColorType::Rgba, png::BitDepth::Eight)
        {
            return None;
        }
        let mut rgba = vec![0; length];
        let info = reader.next_frame(&mut rgba).ok()?;
        rgba.truncate(info.buffer_size());
        let size = [info.width, info.height];
        let whole = rgba.len() == size[0] as usize * size[1] as usize * 4;
        whole.then_some(Small { size, rgba })
    }
}

/// The picture of the file `path` inside `room`. `None`: it has none that is there without
/// decoding it whole.
pub fn of(path: &Path, room: [u32; 2]) -> Option<Small> {
    let mut head = [0; 64];
    let len = File::open(path).ok()?.read(&mut head).ok()?;
    let head = &head[..len];
    match head {
        [b'8', b'B', b'P', b'S', ..] => photoshop(path, room),
        [b'%', b'P', b'D', b'F', ..] | [b'%', b'!', b'P', b'S', ..] => document(path, room),
        [0xff, 0xd8, 0xff, ..]
        | [0x89, b'P', b'N', b'G', ..]
        | [b'G', b'I', b'F', b'8', ..]
        | [b'B', b'M', ..]
        | [b'I', b'I', b'*', 0, ..]
        | [b'M', b'M', 0, b'*', ..] => system::decoded(path, Some(room), false, false).map(|p| p.0),
        _ if crate::still::is_photo(head) => {
            system::decoded(path, Some(room), true, false).map(|p| p.0)
        }
        _ => None,
    }
}

type Picture = (Small, Option<std::sync::Arc<[u8]>>);

/// A probe returns the oriented dimensions and ICC, without the pixel buffer.
#[cfg(not(target_os = "linux"))]
pub(crate) fn photo(path: &Path, probe: bool) -> Option<Picture> {
    system::decoded(path, None, true, probe)
}

/// The largest size of the proportions of `size` inside `room`; never larger than it is.
pub(crate) fn fit([w, h]: [u32; 2], room: [u32; 2]) -> [u32; 2] {
    let (w, h) = (f64::from(w.max(1)), f64::from(h.max(1)));
    let scale = (f64::from(room[0]) / w)
        .min(f64::from(room[1]) / h)
        .min(1.0);
    [w, h].map(|side| (side * scale).round().max(1.0) as u32)
}

/// `frame` (its alpha straight, or there is none) inside `room`, `color` applied to its pixels.
/// Of each part of it a few pixels are looked at.
pub fn shrink(frame: &CpuFrame, room: [u32; 2], color: impl Fn([f32; 3]) -> [f32; 3]) -> Small {
    const MOST: u32 = 4;
    let size = fit([frame.width, frame.height], room);
    let (width, height) = (frame.width.max(1), frame.height.max(1));
    let steps = [
        width.div_ceil(size[0]).min(MOST),
        height.div_ceil(size[1]).min(MOST),
    ];
    let at = |i: u32, step: u32, steps: u32, of: u32, all: u32| {
        let place = u64::from(i * steps + step) * u64::from(all) / u64::from(of * steps);
        (place as u32).min(all - 1)
    };
    let mut rgba = Vec::with_capacity((size[0] * size[1] * 4) as usize);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let mut sum = [0.0; 4];
            for sy in 0..steps[1] {
                for sx in 0..steps[0] {
                    let [r, g, b, a] = frame.pixel_f32(
                        at(x, sx, steps[0], size[0], width),
                        at(y, sy, steps[1], size[1], height),
                    );
                    let a = a.clamp(0.0, 1.0);
                    let [r, g, b] = color([r, g, b]).map(|c| c.clamp(0.0, 1.0) * a);
                    for (sum, value) in sum.iter_mut().zip([r, g, b, a]) {
                        *sum += value;
                    }
                }
            }
            let count = (steps[0] * steps[1]) as f32;
            rgba.extend(sum.map(|v| (v / count * 255.0).round() as u8));
        }
    }
    Small { size, rgba }
}

/// The preview a Photoshop file has among its image resources (number 1036), a JPEG.
fn photoshop(path: &Path, room: [u32; 2]) -> Option<Small> {
    const PREVIEW: u16 = 1036;
    /// What is before the JPEG: its kind and sizes.
    const HEADER: u64 = 28;
    let mut file = File::open(path).ok()?;
    let number = |file: &mut File| {
        let mut four = [0; 4];
        file.read_exact(&mut four).ok()?;
        Some(u32::from_be_bytes(four))
    };
    file.seek(SeekFrom::Start(26)).ok()?;
    let colors = number(&mut file)?;
    file.seek(SeekFrom::Current(colors.into())).ok()?;
    let length = u64::from(number(&mut file)?);
    let end = file.stream_position().ok()? + length;
    while file.stream_position().ok()? + 12 <= end {
        // "8BIM", its number, a name (its length and it are even), its length.
        let mut start = [0; 7];
        file.read_exact(&mut start).ok()?;
        if &start[..4] != b"8BIM" {
            return None;
        }
        let name = i64::from(start[6]);
        file.seek(SeekFrom::Current(name + i64::from(name % 2 == 0)))
            .ok()?;
        let length = u64::from(number(&mut file)?);
        if u16::from_be_bytes([start[4], start[5]]) != PREVIEW {
            let even = i64::try_from(length + length % 2).ok()?;
            file.seek(SeekFrom::Current(even)).ok()?;
            continue;
        }
        let jpeg = length.checked_sub(HEADER)?;
        file.seek(SeekFrom::Current(HEADER as i64)).ok()?;
        let mut bytes = Vec::new();
        file.take(jpeg.min(4 << 20)).read_to_end(&mut bytes).ok()?;
        return jpeg_of(path, bytes, room);
    }
    None
}

/// The preview an Illustrator document has in its XMP metadata: a JPEG as text.
fn document(path: &Path, room: [u32; 2]) -> Option<Small> {
    let packet = crate::xmp::packet(path)?;
    let (_, rest) = packet.split_once("<xmpGImg:image>")?;
    let (text, _) = rest.split_once("</xmpGImg:image>")?;
    jpeg_of(path, base64(&text.replace("&#xA;", ""))?, room)
}

fn jpeg_of(path: &Path, bytes: Vec<u8>, room: [u32; 2]) -> Option<Small> {
    let frame = crate::still::decode_jpeg_from(path, bytes).ok()?;
    Some(shrink(&frame, room, |c| c))
}

fn base64(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut held) = (0_u32, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        (bits, held) = (bits << 6 | u32::from(value), held + 6);
        if held >= 8 {
            held -= 8;
            bytes.push((bits >> held) as u8);
        }
    }
    Some(bytes)
}

/// Windows' own codecs (WIC).
#[cfg(windows)]
mod system {
    use std::path::Path;

    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToUInt16};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::core::HSTRING;
    use windows::core::w;

    use super::{Small, fit};

    pub(super) fn decoded(
        path: &Path,
        room: Option<[u32; 2]>,
        photo: bool,
        probe: bool,
    ) -> Option<super::Picture> {
        // SAFETY: COM is there on this thread for as long as the objects made in `scaled` live.
        unsafe {
            let began = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let small = scaled(path, room, photo, probe);
            if began {
                CoUninitialize();
            }
            small.ok()
        }
    }

    /// # Safety
    /// COM has to be there on this thread.
    unsafe fn scaled(
        path: &Path,
        room: Option<[u32; 2]>,
        photo: bool,
        probe: bool,
    ) -> windows::core::Result<super::Picture> {
        let name = HSTRING::from(path.as_os_str());
        // SAFETY: what is written to has the size that is given.
        unsafe {
            let codecs: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let file = codecs.CreateDecoderFromFilename(
                &name,
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )?;
            let picture = file.GetFrame(0)?;
            let (mut width, mut height) = (0, 0);
            picture.GetSize(&mut width, &mut height)?;
            // Read EXIF Orientation through the photo policy or directly from IFD0.
            // Rotate after scaling so an icon doesn't rotate a full-sized picture.
            let orientation = if photo && let Ok(reader) = picture.GetMetadataQueryReader() {
                [
                    w!("System.Photo.Orientation"),
                    w!("/ifd/{ushort=274}"),
                    w!("/app1/ifd/{ushort=274}"),
                ]
                .into_iter()
                .find_map(|key| {
                    let mut value = PROPVARIANT::default();
                    reader.GetMetadataByName(key, &mut value).ok()?;
                    PropVariantToUInt16(&value).ok()
                })
                .unwrap_or(1)
            } else {
                1
            };
            let swap = (5..=8).contains(&orientation);
            let room = room.map(|[w, h]| if swap { [h, w] } else { [w, h] });
            let scaler;
            let source: &IWICBitmapSource = if let Some(room) = room {
                [width, height] = fit([width, height], room);
                scaler = codecs.CreateBitmapScaler()?;
                scaler.Initialize(&picture, width, height, WICBitmapInterpolationModeFant)?;
                &scaler
            } else {
                &picture
            };
            let size = if swap {
                [height, width]
            } else {
                [width, height]
            };
            let (cached, rotator);
            let source: &IWICBitmapSource = if !probe && (2..=8).contains(&orientation) {
                let transform = match orientation {
                    2 => WICBitmapTransformFlipHorizontal,
                    3 => WICBitmapTransformRotate180,
                    4 => WICBitmapTransformFlipVertical,
                    5 => WICBitmapTransformOptions(
                        WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0,
                    ),
                    6 => WICBitmapTransformRotate90,
                    7 => WICBitmapTransformOptions(
                        WICBitmapTransformRotate90.0 | WICBitmapTransformFlipVertical.0,
                    ),
                    _ => WICBitmapTransformRotate270,
                };
                rotator = codecs.CreateBitmapFlipRotator()?;
                // A quarter turn can read the source repeatedly by column.
                // Cache after scaling so an icon only needs a small bitmap.
                let pixels: &IWICBitmapSource = if swap {
                    cached = codecs.CreateBitmapFromSource(source, WICBitmapCacheOnLoad)?;
                    &cached
                } else {
                    source
                };
                rotator.Initialize(pixels, transform)?;
                &rotator
            } else {
                source
            };
            let converter = codecs.CreateFormatConverter()?;
            converter.Initialize(
                source,
                &GUID_WICPixelFormat32bppPRGBA,
                WICBitmapDitherTypeNone,
                None::<&IWICPalette>,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            if crate::still::check_dimensions(path, width.into(), height.into()).is_err() {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_INVALIDARG,
                ));
            }
            if probe {
                let one = WICRect {
                    X: 0,
                    Y: 0,
                    Width: 1,
                    Height: 1,
                };
                converter.CopyPixels(&one, 4, &mut [0; 4])?;
                let icc = || {
                    let mut contexts = [Some(codecs.CreateColorContext().ok()?)];
                    let mut n = 0;
                    picture.GetColorContexts(&mut contexts, &mut n).ok()?;
                    if n == 0 {
                        return None;
                    }
                    let ctx = contexts[0].as_ref()?;
                    let mut bytes = 0;
                    // GetProfileBytes requires a null pointer for the size query.
                    use windows::core::Interface;
                    (ctx.vtable().GetProfileBytes)(
                        ctx.as_raw(),
                        0,
                        std::ptr::null_mut(),
                        &mut bytes,
                    )
                    .ok()
                    .ok()?;
                    if !(1..=16 << 20).contains(&bytes) {
                        return None;
                    }
                    let mut profile = vec![0; bytes as usize];
                    ctx.GetProfileBytes(&mut profile, &mut bytes).ok()?;
                    Some(profile.into())
                };
                return Ok((
                    Small {
                        size,
                        rgba: Vec::new(),
                    },
                    icc(),
                ));
            }
            let mut rgba = vec![0; (size[0] * size[1] * 4) as usize];
            converter.CopyPixels(std::ptr::null(), size[0] * 4, &mut rgba)?;
            Ok((Small { size, rgba }, None))
        }
    }
}

/// The Mac's own codecs (ImageIO).
#[cfg(target_vendor = "apple")]
mod system {
    use std::ffi::c_void;
    use std::os::unix::ffi::OsStrExt as _;
    use std::path::Path;
    use std::ptr::{null, null_mut};

    use super::{Small, fit};

    type Ref = *const c_void;

    #[repr(C)]
    struct Rect {
        origin: [f64; 2],
        size: [f64; 2],
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFBooleanTrue: Ref;
        static kCFBooleanFalse: Ref;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        fn CFRelease(object: Ref);
        fn CFDictionaryGetValue(dictionary: Ref, key: Ref) -> Ref;
        fn CFNumberGetValue(number: Ref, kind: isize, value: *mut c_void) -> u8;
        fn CFDataGetLength(data: Ref) -> isize;
        fn CFDataGetBytePtr(data: Ref) -> *const u8;
        fn CFURLCreateFromFileSystemRepresentation(
            allocator: Ref,
            path: *const u8,
            length: isize,
            folder: u8,
        ) -> Ref;
        fn CFNumberCreate(allocator: Ref, kind: isize, value: *const c_void) -> Ref;
        fn CFDictionaryCreate(
            allocator: Ref,
            keys: *const Ref,
            values: *const Ref,
            count: isize,
            of_keys: *const c_void,
            of_values: *const c_void,
        ) -> Ref;
    }

    #[link(name = "ImageIO", kind = "framework")]
    unsafe extern "C" {
        static kCGImageSourceCreateThumbnailFromImageAlways: Ref;
        static kCGImageSourceCreateThumbnailFromImageIfAbsent: Ref;
        fn CGImageSourceCreateImageAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
        static kCGImageSourceThumbnailMaxPixelSize: Ref;
        static kCGImageSourceShouldCache: Ref;
        static kCGImageSourceCreateThumbnailWithTransform: Ref;
        fn CGImageSourceGetPrimaryImageIndex(source: Ref) -> usize;
        static kCGImagePropertyOrientation: Ref;
        static kCGImagePropertyPixelWidth: Ref;
        static kCGImagePropertyPixelHeight: Ref;
        fn CGImageSourceCopyPropertiesAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
        fn CGImageSourceCreateWithURL(url: Ref, options: Ref) -> Ref;
        fn CGImageSourceCreateThumbnailAtIndex(source: Ref, index: usize, options: Ref) -> Ref;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        static kCGColorSpaceSRGB: Ref;
        fn CGColorSpaceCreateWithName(name: Ref) -> Ref;
        fn CGImageGetColorSpace(image: Ref) -> Ref;
        fn CGColorSpaceGetModel(space: Ref) -> i32;
        fn CGColorSpaceCopyICCData(space: Ref) -> Ref;
        fn CGImageCreateWithImageInRect(image: Ref, rect: Rect) -> Ref;
        fn CGImageGetWidth(image: Ref) -> usize;
        fn CGImageGetHeight(image: Ref) -> usize;
        fn CGBitmapContextCreate(
            data: *mut c_void,
            width: usize,
            height: usize,
            bits: usize,
            row: usize,
            space: Ref,
            info: u32,
        ) -> *mut c_void;
        fn CGContextSetInterpolationQuality(context: *mut c_void, quality: i32);
        fn CGContextDrawImage(context: *mut c_void, rect: Rect, image: Ref);
    }

    /// Given back at the end.
    struct Owned(Ref);

    impl Owned {
        fn new(object: Ref) -> Option<Self> {
            if object.is_null() {
                return None;
            }
            Some(Self(object))
        }
    }

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: it was made by a function that creates it, and is not null.
            unsafe { CFRelease(self.0) }
        }
    }

    /// `kCFNumberSInt32Type`
    const INT: isize = 3;
    /// `kCGImageAlphaPremultipliedLast`
    const RGBA: u32 = 1;

    pub(super) fn decoded(
        path: &Path,
        room: Option<[u32; 2]>,
        photo: bool,
        probe: bool,
    ) -> Option<super::Picture> {
        let name = path.as_os_str().as_bytes();
        // SAFETY: the objects live until the end of this function; what is drawn into has the
        // size that is given.
        unsafe {
            let url = Owned::new(CFURLCreateFromFileSystemRepresentation(
                null(),
                name.as_ptr(),
                name.len() as isize,
                0,
            ))?;
            let file = Owned::new(CGImageSourceCreateWithURL(url.0, null()))?;
            let index = if photo {
                CGImageSourceGetPrimaryImageIndex(file.0)
            } else {
                0
            };
            let full = photo && room.is_none() && !probe;
            let mut orientation = crate::Orientation::default();
            let original = if let Some(room) = room {
                room
            } else {
                let info = Owned::new(CGImageSourceCopyPropertiesAtIndex(file.0, index, null()))?;
                let number = |key| {
                    let value = CFDictionaryGetValue(info.0, key);
                    let mut n = 0i32;
                    if value.is_null() || CFNumberGetValue(value, INT, (&raw mut n).cast()) == 0 {
                        return None;
                    }
                    u32::try_from(n).ok()
                };
                let (w, h) = (
                    number(kCGImagePropertyPixelWidth)?,
                    number(kCGImagePropertyPixelHeight)?,
                );
                crate::still::check_dimensions(path, w.into(), h.into()).ok()?;
                let tag = number(kCGImagePropertyOrientation).unwrap_or(1);
                orientation = crate::Orientation::exif(tag);
                let (w, h) = orientation.size(w, h);
                [w, h]
            };
            let side = original[0].max(original[1]) as i32;
            let side = Owned::new(CFNumberCreate(null(), INT, (&raw const side).cast()))?;
            let thumbnail = if photo && room.is_some() {
                kCGImageSourceCreateThumbnailFromImageIfAbsent
            } else {
                kCGImageSourceCreateThumbnailFromImageAlways
            };
            let keys = [
                kCGImageSourceShouldCache,
                thumbnail,
                kCGImageSourceThumbnailMaxPixelSize,
                kCGImageSourceCreateThumbnailWithTransform,
            ];
            let transform = if photo {
                kCFBooleanTrue
            } else {
                kCFBooleanFalse
            };
            let values = [kCFBooleanFalse, kCFBooleanTrue, side.0, transform];
            let options = Owned::new(CFDictionaryCreate(
                null(),
                keys.as_ptr(),
                values.as_ptr(),
                if full { 1 } else { keys.len() as isize },
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            ))?;
            let picture = if full {
                // A transformed ImageIO thumbnail can resample chroma even at 1:1.
                Owned::new(CGImageSourceCreateImageAtIndex(file.0, index, options.0))?
            } else if probe {
                // A thumbnail request may decode the entire HEIF. Crop the lazy
                // image before drawing, without requesting an oriented bitmap.
                let image = Owned::new(CGImageSourceCreateImageAtIndex(file.0, index, options.0))?;
                let pixel = Rect {
                    origin: [0.; 2],
                    size: [1.; 2],
                };
                Owned::new(CGImageCreateWithImageInRect(image.0, pixel))?
            } else {
                Owned::new(CGImageSourceCreateThumbnailAtIndex(
                    file.0, index, options.0,
                ))?
            };
            let whole = [CGImageGetWidth(picture.0), CGImageGetHeight(picture.0)];
            let size = whole.map(|side| u32::try_from(side).ok());
            let size = [size[0]?, size[1]?];
            let size = room.map_or(size, |room| fit(size, room));
            crate::still::check_dimensions(path, size[0].into(), size[1].into()).ok()?;
            let mut rgba = vec![0_u8; (size[0] * size[1] * 4) as usize];
            // Only panel previews are drawn into sRGB.
            let native = CGImageGetColorSpace(picture.0);
            let srgb;
            let space = if room.is_none() && !native.is_null() && CGColorSpaceGetModel(native) == 1
            {
                native
            } else {
                srgb = Owned::new(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
                srgb.0
            };
            let context = CGBitmapContextCreate(
                if rgba.is_empty() {
                    null_mut()
                } else {
                    rgba.as_mut_ptr().cast()
                },
                size[0] as usize,
                size[1] as usize,
                8,
                size[0] as usize * 4,
                space,
                RGBA,
            );
            let context = Owned::new(context.cast_const())?;
            let all = Rect {
                origin: [0.0; 2],
                size: size.map(f64::from),
            };
            if full {
                CGContextSetInterpolationQuality(context.0.cast_mut(), 1); // kCGInterpolationNone
            }
            CGContextDrawImage(context.0.cast_mut(), all, picture.0);
            drop(context);
            if probe {
                let icc = Owned::new(CGColorSpaceCopyICCData(space)).and_then(|data| {
                    let n = usize::try_from(CFDataGetLength(data.0)).ok()?;
                    (1..=16 << 20).contains(&n).then(|| {
                        std::sync::Arc::from(std::slice::from_raw_parts(
                            CFDataGetBytePtr(data.0),
                            n,
                        ))
                    })
                });
                return Some((
                    Small {
                        size: original,
                        rgba: Vec::new(),
                    },
                    icc,
                ));
            }
            if full {
                drop(picture);
                drop(file);
                let rgba = orientation.pixels(rgba, size[0], size[1], 4);
                let (w, h) = orientation.size(size[0], size[1]);
                let size = [w, h];
                return Some((Small { size, rgba }, None));
            }
            Some((Small { size, rgba }, None))
        }
    }
}

/// Linux: photos inside a room. The others are decoded whole ([`crate::still`]).
#[cfg(not(any(windows, target_vendor = "apple")))]
mod system {
    pub(super) fn decoded(
        path: &std::path::Path,
        room: Option<[u32; 2]>,
        photo: bool,
        _: bool,
    ) -> Option<super::Picture> {
        #[cfg(target_os = "linux")]
        if photo && let Some(room) = room {
            return Some((crate::linux_heif::small(path, room)?, None));
        }
        let _ = (path, room, photo);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: [u32; 2] = [48, 32];

    /// Orange, its right half blue.
    fn jpeg(width: u32, height: u32) -> Vec<u8> {
        let picture = image::RgbImage::from_fn(width, height, |x, _| match x < width / 2 {
            true => image::Rgb([240, 120, 20]),
            false => image::Rgb([20, 60, 220]),
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Jpeg)
            .unwrap();
        bytes.into_inner()
    }

    fn is_it(small: &Small, size: [u32; 2]) {
        assert_eq!(small.size, size);
        assert_eq!(small.rgba.len(), (size[0] * size[1] * 4) as usize);
        let pixel = |x: u32| {
            let at = ((size[1] / 2 * size[0] + x) * 4) as usize;
            [small.rgba[at], small.rgba[at + 1], small.rgba[at + 2]]
        };
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 12);
        assert!(near(pixel(3), [240, 120, 20]), "{:?}", pixel(3));
        assert!(
            near(pixel(size[0] - 4), [20, 60, 220]),
            "{:?}",
            pixel(size[0] - 4)
        );
    }

    #[test]
    fn the_preview_of_a_document_is_found() {
        let dir = tempfile::tempdir().unwrap();
        // Photoshop: header, no colour table, a resource before the preview.
        let preview = jpeg(160, 90);
        let mut resources = b"8BIM\x03\xed\0\0\0\0\0\x03abc\0".to_vec();
        resources.extend(b"8BIM\x04\x0c\0\0");
        resources.extend((28 + preview.len() as u32).to_be_bytes());
        resources.extend([0; 28]);
        resources.extend(&preview);
        let mut psd = b"8BPS\0\x01\0\0\0\0\0\0\0\x03\0\0\x10\0\0\0\x20\0\0\x08\0\x03".to_vec();
        psd.extend([0; 4]);
        psd.extend((resources.len() as u32).to_be_bytes());
        psd.extend(&resources);
        let file = dir.path().join("Layers.psd");
        std::fs::write(&file, psd).unwrap();
        is_it(&of(&file, ROOM).unwrap(), [48, 27]);

        // Illustrator: a PDF whose metadata has it.
        let text = {
            const SIGNS: &[u8] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            let sign = |n: u32| char::from(SIGNS[(n & 63) as usize]);
            let mut text = String::new();
            for three in preview.chunks(3) {
                let of = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
                let bits = of(0) << 16 | of(1) << 8 | of(2);
                text.extend([bits >> 18, bits >> 12, bits >> 6, bits].map(sign));
                if text.len() % 77 == 76 {
                    text += "&#xA;";
                }
            }
            text
        };
        let packet = format!(
            "%PDF-1.6\n<x:xmpmeta><xmpGImg:image>{text}</xmpGImg:image></x:xmpmeta>\n%%EOF"
        );
        let file = dir.path().join("Logo.ai");
        std::fs::write(&file, packet).unwrap();
        is_it(&of(&file, ROOM).unwrap(), [48, 27]);

        // One without, and something else altogether.
        std::fs::write(&file, "%PDF-1.6\n nothing here").unwrap();
        assert_eq!(of(&file, ROOM), None);
        std::fs::write(&file, "a text of its own").unwrap();
        assert_eq!(of(&file, ROOM), None);
    }

    #[test]
    fn a_frame_gets_as_small_as_asked_for() {
        let (width, height) = (200, 100);
        let pixel = |x: u32| match x < 100 {
            true => [240, 120, 20, 255],
            false => [20, 60, 220, 255],
        };
        let frame = CpuFrame {
            width,
            height,
            format: crate::PixelFormat::Rgba8,
            data: (0..width * height).flat_map(|i| pixel(i % width)).collect(),
            alpha: crate::AlphaMode::Straight,
            color: crate::ColorInfo::srgb(),
            pixel_aspect: crate::PixelAspect::SQUARE,
        };
        is_it(&shrink(&frame, ROOM, |c| c), [48, 24]);
        // Not larger than it is.
        assert_eq!(shrink(&frame, [400, 400], |c| c).size, [200, 100]);
    }

    /// `cargo test -p bae-media --lib small -- --nocapture` says how long it takes, decoded as
    /// it is and like this.
    #[cfg(any(windows, target_vendor = "apple"))]
    #[test]
    fn the_system_decodes_at_the_small_size() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Large.jpg");
        std::fs::write(&file, jpeg(6000, 4000)).unwrap();
        let began = std::time::Instant::now();
        let small = of(&file, ROOM).unwrap();
        let took = began.elapsed();
        is_it(&small, [48, 32]);
        let began = std::time::Instant::now();
        crate::still::decode_jpeg(&file).unwrap();
        println!(
            "24 megapixels: {took:.1?}, decoded as it is {:.1?}",
            began.elapsed()
        );

        // Transparent on the left, premultiplied.
        let picture = image::RgbaImage::from_fn(300, 100, |x, _| match x < 150 {
            true => image::Rgba([255, 0, 0, 0]),
            false => image::Rgba([20, 60, 220, 255]),
        });
        let file = dir.path().join("Mark.png");
        let bytes = {
            let mut bytes = Vec::new();
            let mut png = png::Encoder::new(&mut bytes, 300, 100);
            png.set_color(png::ColorType::Rgba);
            let mut png = png.write_header().unwrap();
            png.write_image_data(picture.as_raw()).unwrap();
            png.finish().unwrap();
            bytes
        };
        std::fs::write(&file, bytes).unwrap();
        let small = of(&file, ROOM).unwrap();
        assert_eq!(small.size, [48, 16]);
        assert_eq!(small.rgba[..4], [0; 4]);
        let last = &small.rgba[small.rgba.len() - 4..];
        assert!(last[2].abs_diff(220) < 6 && last[3] == 255, "{last:?}");
    }

    /// Smaller by the mean of what a pixel covers, never larger; written and read again: exactly
    /// where something is transparent, else as good as a JPEG is.
    #[test]
    fn small_pictures_are_scaled_and_kept() {
        let ramp = |alpha: u8| {
            let pixel = |i: u32| [(i % 90) as u8 * 2, (i / 90) as u8 * 3, 90, alpha];
            Small {
                size: [90, 60],
                rgba: (0..90 * 60).flat_map(pixel).collect(),
            }
        };
        let half = ramp(200).inside([45, 45]);
        assert_eq!(half.size, [45, 30]);
        assert_eq!(half.rgba[..4], [1, 2, 90, 200]);
        assert_eq!(ramp(200).inside([200, 200]), ramp(200));
        assert_eq!(ramp(255).inside([7, 60]).size, [7, 5]);

        let read = |s: Small| Small::unpack(s.packed().unwrap(), 90 * 60);
        assert_eq!(read(ramp(200)), Some(ramp(200)));
        let read = read(ramp(255)).unwrap();
        assert_eq!(read.size, [90, 60]);
        let pairs = read.rgba.iter().zip(ramp(255).rgba);
        assert!(pairs.clone().all(|(a, b)| a.abs_diff(b) < 24));
        assert_eq!(Small::unpack(vec![0xff, 0xd8, 1, 2], 100), None);
        for alpha in [200, 255] {
            assert_eq!(Small::unpack(ramp(alpha).packed().unwrap(), 10), None);
        }
    }
}
