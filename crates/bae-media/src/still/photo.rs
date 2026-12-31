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
        } else if *self == Self::Avif && crate::component::installed() {
            let movie = crate::component::Movies.open(path)?;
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
            Self::Avif => "Cannot read AVIF. Check the file or convert the image to PNG.",
            Self::Heif => "Cannot read HEIC or HEIF. Check the file or convert the image to PNG.",
        };
        MediaError::Photo(message)
    }
}
