//! Windows bitmaps: 1, 4, 8 bits and run-length coded ones, 16, 24 and 32 bits.
//!
//! As After Effects 26 has it, the fourth byte of 32 bits is alpha only where the header has a
//! mask for it (version 3 and later); there the colours are straight.

use super::*;
use image::{ImageDecoder, codecs::bmp::BmpDecoder};

#[derive(Debug, Default, Clone, Copy)]
pub struct BmpFormat;

fn decoder(path: &Path, input: Input) -> Result<BmpDecoder<Input>, MediaError> {
    let decoder = BmpDecoder::new(input).map_err(|e| MediaError::decode(path, e))?;
    let (width, height) = decoder.dimensions();
    check_dimensions(path, width.into(), height.into())?;
    Ok(decoder)
}

impl MediaFormat for BmpFormat {
    fn id(&self) -> &str {
        "bmp"
    }

    fn extensions(&self) -> &[&str] {
        &["bmp", "dib", "rle"]
    }

    fn sniff(&self, header: &[u8]) -> bool {
        // Two letters are not much: the size of the next header, too.
        let next = header.get(14..18).and_then(|size| size.first_chunk());
        let next = next.map_or(0, |size| u32::from_le_bytes(*size));
        header.starts_with(b"BM") && matches!(next, 12 | 40 | 52 | 56 | 108 | 124)
    }

    fn is_image(&self) -> bool {
        true
    }

    fn open(&self, path: &Path) -> Result<Box<dyn MediaSource>, MediaError> {
        let decoder = decoder(path, Input::open(path)?)?;
        let (width, height) = decoder.dimensions();
        let mut video = still_video(width, height, 8, SampleType::UInt, self.id());
        video.color.matrix = MatrixCoefficients::Identity;
        if decoder.color_type().has_alpha() {
            video.alpha = AlphaMode::Straight;
        }
        let codec = StillCodec::Bmp;
        Ok(Box::new(StillSource::new(path, self.id(), codec, video)))
    }
}

pub(super) fn decode(path: &Path, input: Input) -> Result<Decoded, MediaError> {
    let decoder = decoder(path, input)?;
    let (width, height) = decoder.dimensions();
    let channels = usize::from(decoder.color_type().channel_count());
    let mut data = vec![0; decoder.total_bytes() as usize];
    (decoder.read_image(&mut data)).map_err(|e| MediaError::decode(path, e))?;
    if channels != 4 {
        let pixels = data.chunks_exact(channels);
        let rgba = pixels.flat_map(|px| expand_to_rgba(channels, |i| px[i], u8::MAX));
        data = rgba.collect();
    }
    Ok((width, height, PixelFormat::Rgba8, data))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RGBA: [[u8; 4]; 4] = [
        [200, 100, 50, 0],
        [8, 16, 32, 128],
        [255, 0, 255, 64],
        [0, 248, 8, 255],
    ];

    /// 2 x 2 pixels, `rows` as they are in the file.
    fn file(
        header: u32,
        bits: u16,
        coding: u32,
        height: i32,
        extra: &[u8],
        rows: &[u8],
    ) -> Vec<u8> {
        let mut out = b"BM".to_vec();
        let data = 14 + header as usize + extra.len();
        for v in [(data + rows.len()) as u32, 0, data as u32, header, 2] {
            out.extend(v.to_le_bytes());
        }
        out.extend(height.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(bits.to_le_bytes());
        for v in [coding, rows.len() as u32, 0, 0, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        if header == 124 {
            for mask in [0xff_0000, 0xff00, 0xff, 0xff00_0000_u32] {
                out.extend(mask.to_le_bytes());
            }
            out.resize(14 + 124, 0);
        }
        out.extend(extra);
        out.extend(rows);
        out
    }

    /// The pixels from the last row to the first.
    fn rows(pixel: impl Fn([u8; 4]) -> Vec<u8>) -> Vec<u8> {
        let rows = [[RGBA[2], RGBA[3]], [RGBA[0], RGBA[1]]];
        let rows = rows.iter().flat_map(|row| {
            let mut row: Vec<u8> = row.iter().flat_map(|p| pixel(*p)).collect();
            row.resize(row.len().next_multiple_of(4), 0);
            row
        });
        rows.collect()
    }

    #[test]
    fn every_kind_is_read() {
        let bgra = rows(|[r, g, b, a]| vec![b, g, r, a]);
        let bgr = rows(|[r, g, b, _]| vec![b, g, r]);
        let mut colors: Vec<u8> = RGBA.iter().flat_map(|&[r, g, b, _]| [b, g, r, 0]).collect();
        colors.resize(1024, 0);
        let runs = [1, 2, 1, 3, 0, 0, 1, 0, 1, 1, 0, 1];
        let top = [&bgr[8..], &bgr[..8]].concat();
        let kinds = [
            ("24", file(40, 24, 0, 2, &[], &bgr), false),
            ("24, from the top", file(40, 24, 0, -2, &[], &top), false),
            ("32", file(40, 32, 0, 2, &[], &bgra), false),
            ("32 with alpha", file(124, 32, 3, 2, &[], &bgra), true),
            (
                "8",
                file(40, 8, 0, 2, &colors, &[2, 3, 0, 0, 0, 1, 0, 0]),
                false,
            ),
            ("8, runs", file(40, 8, 1, 2, &colors, &runs), false),
        ];
        let dir = tempfile::tempdir().unwrap();
        for (name, file, alpha) in kinds {
            // By what is in it, not by its name.
            let path = dir.path().join("picture.dat");
            std::fs::write(&path, &file).unwrap();
            let formats = crate::MediaFormats::builtin();
            let mut source = formats.open(&path, &crate::OpenOptions::default()).unwrap();
            let video = source.info().video.clone().unwrap();
            assert_eq!((video.width, video.height), (2, 2), "{name}");
            assert_eq!(video.alpha.has_alpha(), alpha, "{name}");
            assert!(!video.alpha_unlabeled);
            let shown = RGBA.map(|[r, g, b, a]| [r, g, b, if alpha { a } else { 255 }]);
            let frame = source.decode_cpu(&FrameRequest::new(0)).unwrap();
            assert_eq!(frame.data.as_chunks::<4>().0, shown, "{name}");
            assert_eq!(rgba8(&file).unwrap().unwrap().2, frame.data, "{name}");
            // Cut off anywhere: an error, or what is there.
            for end in 18..file.len() {
                let _ = rgba8(&file[..end]);
            }
        }
        assert!(!BmpFormat.sniff(b"BMW is a car, not a picture"));
    }
}
