//! HEIF and AVIF share their box layout with movies. Read the primary image
//! as one still even if the container has auxiliary images or a timeline.
use super::*;

pub(crate) fn is_photo(head: &[u8]) -> bool {
    Photo::Heif.sniff(head) || Photo::Avif.sniff(head)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Photo {
    Avif,
    Heif,
}

impl MediaFormat for Photo {
    fn id(&self) -> &str {
        match self {
            Self::Avif => "avif",
            Self::Heif => "heif",
        }
    }

    fn extensions(&self) -> &[&str] {
        match self {
            Self::Avif => &["avif"],
            Self::Heif => &["heic", "heif"],
        }
    }

    fn sniff(&self, header: &[u8]) -> bool {
        if header.len() < 16 || &header[4..8] != b"ftyp" {
            return false;
        }
        let size = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        if size < 16 {
            return false;
        }
        let major = &header[8..12];
        let compatible = &header[16..size.min(header.len())];
        let avif = matches!(major, b"avif" | b"avis")
            || (matches!(major, b"mif1" | b"msf1")
                && compatible
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|brand| matches!(brand, b"avif" | b"avis")));
        match self {
            Self::Avif => avif,
            Self::Heif => {
                !avif
                    && matches!(
                        major,
                        b"heic"
                            | b"heix"
                            | b"heim"
                            | b"heis"
                            | b"hevc"
                            | b"hevx"
                            | b"mif1"
                            | b"msf1"
                    )
            }
        }
    }

    fn is_image(&self) -> bool {
        true
    }

    fn open(&self, path: &Path) -> Result<Box<dyn MediaSource>, MediaError> {
        #[cfg(target_os = "linux")]
        let photo = crate::linux_heif::reads(*self == Self::Avif)
            .then(|| crate::linux_heif::described(path))
            .flatten();
        #[cfg(target_os = "linux")]
        let photo = photo.map(|photo| {
            let [w, h] = photo.size;
            let mut video = still_video(w, h, photo.bits, SampleType::UInt, self.id());
            (video.color, video.alpha) = (photo.color, photo.alpha);
            video
        });
        #[cfg(not(target_os = "linux"))]
        let photo = crate::small::photo(path, true).map(|(picture, icc)| {
            let [w, h] = picture.size;
            let mut video = still_video(w, h, 8, SampleType::UInt, self.id());
            video.color = ColorInfo::srgb();
            video.color.icc_profile = icc;
            video.alpha = AlphaMode::Premultiplied;
            video
        });
        let (codec, video) = if let Some(video) = photo {
            (StillCodec::Photo(*self), video)
        } else if cfg!(target_os = "linux") && *self == Self::Avif && in_parts(path) == Some(true) {
            return Err(self.error());
        } else if *self == Self::Avif && crate::component::installed() {
            let movie = crate::component::Movies.open_as(path, true)?;
            let mut video = movie.info().video.clone().ok_or_else(|| self.error())?;
            video.frame_count = None;
            video.frame_rate = None;
            (StillCodec::AvifComponent, video)
        } else if cfg!(target_os = "linux") && *self == Self::Avif {
            return Err(MediaError::DecoderComponentRequired);
        } else {
            return Err(self.error());
        };
        Ok(Box::new(StillSource::new(path, self.id(), codec, video)))
    }
}

/// Whether the main picture of a file has its transparency in a picture beside it, or is itself
/// put together from tiles: a movie decoder shows one of them only, and nobody would know.
fn in_parts(path: &Path) -> Option<bool> {
    use crate::mp4::{children, locate_box};
    const ALPHA: [&[u8]; 2] = [
        b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha",
        b"urn:mpeg:hevc:2015:auxid:1",
    ];
    let mut file = File::open(path).ok()?;
    let (_, size, header) = locate_box(&mut file, b"meta")?;
    let mut meta = Vec::new();
    let most = (size - header).min(4 << 20);
    file.take(most).read_to_end(&mut meta).ok()?;
    let find = |body: &[u8], kind: &[u8; 4]| {
        let mut found = children(body).filter(|(is, _)| is == kind);
        found.next().map(|(_, body)| body.to_vec())
    };
    // These boxes begin with their version and three bytes of flags. From some version on the
    // first number after them is a long one: that, and where it ends.
    let number = |body: &[u8], from: u8| -> Option<(u32, usize)> {
        let (version, bytes) = (body.first()?, body.get(4..)?);
        Some(match *version >= from {
            true => (u32::from_be_bytes(*bytes.first_chunk()?), 8),
            false => (u16::from_be_bytes(*bytes.first_chunk()?).into(), 6),
        })
    };
    let meta = meta.get(4..)?;
    let properties = find(meta, b"iprp").and_then(|all| find(&all, b"ipco"))?;
    let alpha = children(&properties).any(|(kind, body)| {
        let what = body.get(4..).unwrap_or_default();
        &kind == b"auxC" && ALPHA.iter().any(|alpha| what.starts_with(alpha))
    });
    let (main, _) = number(&find(meta, b"pitm")?, 1)?;
    let pictures = find(meta, b"iinf")?;
    let (_, first) = number(&pictures, 1)?;
    let tiles = children(&pictures[first..]).any(|(_, picture)| {
        // (Two bytes between its number and its kind say how it is protected.)
        number(picture, 3).is_some_and(|(is, end)| {
            is == main && picture.get(end + 2..end + 6) == Some(&b"grid"[..])
        })
    });
    Some(alpha || tiles)
}

impl Photo {
    pub(super) fn error(self) -> MediaError {
        let message = match self {
            Self::Avif if cfg!(windows) => {
                "Cannot read AVIF. Check the file and install HEIF Image Extensions and AV1 Video Extension from Microsoft Store."
            }
            Self::Heif if cfg!(windows) => {
                "Cannot read HEIC or HEIF. Check the file and install HEIF Image Extensions and HEVC Video Extensions from Microsoft Store."
            }
            #[cfg(target_os = "linux")]
            Self::Heif if !crate::linux_heif::reads(false) => crate::linux_heif::MISSING,
            #[cfg(target_os = "linux")]
            Self::Avif if !crate::linux_heif::reads(true) => crate::linux_heif::MISSING_AVIF,
            Self::Avif => "Cannot read AVIF. Check the file or convert the image to PNG.",
            Self::Heif => "Cannot read HEIC or HEIF. Check the file or convert the image to PNG.",
        };
        MediaError::Photo(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/photos");

    /// It is larger than the movies that have the same matrix.
    #[test]
    #[cfg_attr(
        not(all(target_os = "linux", feature = "movie-tests")),
        ignore = "requires the optional decoder component"
    )]
    fn a_photo_that_does_not_say_its_colors_is_no_movie() {
        let path = Path::new(PHOTOS).join("untagged.avif");
        let mut photo = crate::component::Movies.open_as(&path, true).unwrap();
        let color = &photo.info().video.as_ref().unwrap().color;
        assert_eq!(color.primaries, ColorPrimaries::Bt709);
        assert_eq!(color.transfer, TransferFunction::Srgb);
        let frame = photo.decode_cpu(&FrameRequest::new(0)).unwrap();
        let [r, g, b, _] = frame.pixel_f32(500, 400);
        assert!(r < 0.01 && g > 0.99 && b < 0.01, "{r} {g} {b}");
    }

    #[test]
    fn a_photo_in_parts_is_known() {
        let photos = Path::new(PHOTOS);
        assert_eq!(in_parts(&photos.join("alpha.avif")), Some(true));
        let untagged = photos.join("untagged.avif");
        assert_eq!(in_parts(&untagged), Some(false));

        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("photo.avif");
        let one = std::fs::read(untagged).unwrap();
        // As if its picture was put together.
        let kind = one.windows(4).position(|bytes| bytes == b"av01").unwrap();
        let mut tiles = one.clone();
        tiles[kind..kind + 4].copy_from_slice(b"grid");
        std::fs::write(&path, tiles).unwrap();
        assert_eq!(in_parts(&path), Some(true));
        // Whatever is left of it, or wrong in it.
        for len in 0..one.len() {
            std::fs::write(&path, &one[..len]).unwrap();
            in_parts(&path);
        }
        for at in 0..one.len() {
            for wrong in [0, 1, 0x7f, 0xff] {
                let mut damaged = one.clone();
                damaged[at] = wrong;
                std::fs::write(&path, damaged).unwrap();
                in_parts(&path);
            }
        }
    }
}
