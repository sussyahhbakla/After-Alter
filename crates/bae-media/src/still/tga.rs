//! Truevision Targa (TGA 2.0): gray, 15 and 16 bits, 24 and 32 bits and palettes, plain or
//! run-length coded, with the first row at the top or at the bottom. And the writer.
//!
//! The files do not say what they are: they are known by their extension. As After Effects 26
//! reads them: a fourth byte is always alpha, whatever the header says of it, and nothing says
//! whether the colours are multiplied with it; a bit left over of 16, and the fourth byte of a
//! palette, are not alpha.

use super::*;

#[derive(Debug, Default, Clone, Copy)]
pub struct TgaFormat;

const HEADER: usize = 18;

/// What the header says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Image {
    width: u32,
    height: u32,
    /// Bytes of a pixel in the file.
    bytes: usize,
    /// Bytes of a colour in the palette; 0: there is none.
    palette: usize,
    /// The number of the first colour in the palette.
    first: usize,
    colors: usize,
    gray: bool,
    runs: bool,
    from_top: bool,
    from_right: bool,
    /// Where the palette begins, or else the pixels.
    offset: usize,
}

fn image(h: &[u8; HEADER]) -> Result<Image, String> {
    let short = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]);
    let bytes = |bits: u8| usize::from(bits).div_ceil(8);
    let (kind, bits, table) = (h[2] & 7, h[16], h[7]);
    let known = match kind {
        1 => h[1] == 1 && bits == 8 && matches!(table, 15 | 16 | 24 | 32),
        2 => matches!(bits, 15 | 16 | 24 | 32),
        3 => matches!(bits, 8 | 16),
        _ => false,
    };
    if !known || h[1] > 1 || h[2] & !15 != 0 {
        return Err(format!("Targa of type {} with {bits} bits", h[2]));
    }
    Ok(Image {
        width: short(12).into(),
        height: short(14).into(),
        bytes: bytes(bits),
        palette: if h[1] == 1 { bytes(table) } else { 0 },
        first: short(3).into(),
        colors: if h[1] == 1 { short(5).into() } else { 0 },
        gray: kind == 3,
        runs: h[2] & 8 != 0,
        from_top: h[17] & 0x20 != 0,
        from_right: h[17] & 0x10 != 0,
        offset: HEADER + usize::from(h[0]),
    })
}

/// A colour of the file: 5 bits each, or blue, green and red.
fn color(c: &[u8]) -> [u8; 4] {
    match *c {
        [low, high] => {
            let c = u16::from_le_bytes([low, high]);
            // The upper bits again below, as After Effects has it.
            let five = |at: u16| {
                let v = (c >> at) & 31;
                ((v << 3) | (v >> 2)) as u8
            };
            [five(10), five(5), five(0), 255]
        }
        [b, g, r, ..] => [r, g, b, 255],
        _ => [0, 0, 0, 255],
    }
}

impl Image {
    fn has_alpha(self) -> bool {
        self.bytes == 4 || self.gray && self.bytes == 2
    }

    /// The pixels as they are in the file, in its order, without the runs. `None`: some are not
    /// there.
    fn unpacked(self, mut file: &[u8]) -> Option<std::borrow::Cow<'_, [u8]>> {
        let (n, size) = (
            self.bytes,
            self.bytes * self.width as usize * self.height as usize,
        );
        if !self.runs {
            return file.get(..size).map(Into::into);
        }
        // The most a file can hold: 128 pixels in each packet of a byte and a pixel.
        if file.len() / (n + 1) * n * 128 + n * 128 < size {
            return None;
        }
        let mut out = Vec::with_capacity(size);
        while out.len() < size {
            let (&packet, rest) = file.split_first()?;
            let len = n * (usize::from(packet & 127) + 1);
            // A packet may go on into the next row, and at the end beyond the picture.
            let len = len.min(size - out.len());
            if packet < 128 {
                out.extend_from_slice(rest.get(..len)?);
                file = &rest[len..];
            } else {
                let start = out.len();
                out.extend_from_slice(rest.get(..n)?);
                while out.len() - start < len {
                    let done = out.len() - start;
                    out.extend_from_within(start..start + done.min(len - done));
                }
                file = &rest[n..];
            }
        }
        Some(out.into())
    }

    /// RGBA, the first row at the top.
    fn pixels<const N: usize>(self, raw: &[u8], rgba: impl Fn([u8; N]) -> [u8; 4]) -> Vec<u8> {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut out = vec![0; w * h * 4];
        for (y, row) in out.chunks_exact_mut(w * 4).enumerate() {
            let y = if self.from_top { y } else { h - 1 - y };
            let raw = raw[y * w * N..][..w * N].as_chunks::<N>().0;
            let row = row.as_chunks_mut::<4>().0;
            for (to, from) in row.iter_mut().zip(raw) {
                *to = rgba(*from);
            }
            if self.from_right {
                row.reverse();
            }
        }
        out
    }

    /// The picture in `file`; `None`: it ends too early.
    fn read(self, file: &[u8]) -> Option<Vec<u8>> {
        let rest = file.get(self.offset..)?;
        let (table, rest) = rest.split_at_checked(self.palette * self.colors)?;
        let raw = self.unpacked(rest)?;
        Some(match self.bytes {
            1 => {
                let mut colors: [[u8; 4]; 256] = std::array::from_fn(|i| {
                    let v = if self.gray { i as u8 } else { 0 };
                    [v, v, v, 255]
                });
                if !self.gray {
                    let table = table.chunks_exact(self.palette).map(color);
                    for (to, c) in colors.iter_mut().skip(self.first).zip(table) {
                        *to = c;
                    }
                }
                self.pixels(&raw, |[i]| colors[usize::from(i)])
            }
            2 if self.gray => self.pixels(&raw, |[v, a]| [v, v, v, a]),
            2 => self.pixels::<2>(&raw, |c| color(&c)),
            3 => self.pixels(&raw, |[b, g, r]| [r, g, b, 255]),
            _ => self.pixels(&raw, |[b, g, r, a]| [r, g, b, a]),
        })
    }

    pub(super) fn decode(self, path: &Path) -> Result<Decoded, MediaError> {
        let file = std::fs::read(path).map_err(|e| MediaError::io(path, e))?;
        let data = self.read(&file).ok_or_else(|| short(path))?;
        Ok((self.width, self.height, PixelFormat::Rgba8, data))
    }
}

fn short(path: &Path) -> MediaError {
    MediaError::decode(path, "the Targa file ends too early")
}

/// A Targa file in memory, of which the caller knows that it is one: nothing in it says so.
pub fn rgba8(bytes: &[u8]) -> Result<Rgba8, MediaError> {
    let path = Path::new("");
    let header = bytes.first_chunk().ok_or_else(|| short(path))?;
    let image = image(header).map_err(MediaError::Unsupported)?;
    check_dimensions(path, image.width.into(), image.height.into())?;
    let data = image.read(bytes).ok_or_else(|| short(path))?;
    Ok((image.width, image.height, data))
}

impl MediaFormat for TgaFormat {
    fn id(&self) -> &str {
        "tga"
    }

    fn extensions(&self) -> &[&str] {
        &["tga", "vda", "icb", "vst"]
    }

    fn sniff(&self, _header: &[u8]) -> bool {
        false
    }

    fn is_image(&self) -> bool {
        true
    }

    fn open(&self, path: &Path) -> Result<Box<dyn MediaSource>, MediaError> {
        let mut header = [0; HEADER];
        (open_file(path)?.read_exact(&mut header)).map_err(|e| MediaError::io(path, e))?;
        let image = image(&header).map_err(MediaError::Unsupported)?;
        check_dimensions(path, image.width.into(), image.height.into())?;
        let mut video = still_video(image.width, image.height, 8, SampleType::UInt, self.id());
        video.color.matrix = MatrixCoefficients::Identity;
        if image.has_alpha() {
            set_still_alpha(&mut video, None);
        }
        let codec = StillCodec::Tga(image);
        Ok(Box::new(StillSource::new(path, self.id(), codec, video)))
    }
}

/// A Targa file as After Effects writes it: 24 bits, or 32 with `alpha`, the first row at the
/// top. `runs`: "RLE Compression", every row by itself.
pub(crate) fn encode(rgba: &[u8], [w, h]: [u16; 2], alpha: bool, runs: bool) -> Vec<u8> {
    if alpha {
        written::<4>(rgba, [w, h], runs, |[r, g, b, a]| [b, g, r, a])
    } else {
        written::<3>(rgba, [w, h], runs, |[r, g, b, _]| [b, g, r])
    }
}

fn written<const N: usize>(
    rgba: &[u8],
    [w, h]: [u16; 2],
    runs: bool,
    pixel: impl Fn([u8; 4]) -> [u8; N],
) -> Vec<u8> {
    let plain = usize::from(w) * usize::from(h) * N;
    let mut out = Vec::with_capacity(HEADER + if runs { plain / 2 } else { plain });
    out.extend_from_slice(&[0, 0, if runs { 10 } else { 2 }, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&[N as u8 * 8, if N == 4 { 0x28 } else { 0x20 }]);
    let mut line = Vec::with_capacity(usize::from(w));
    for row in rgba.chunks_exact(usize::from(w) * 4) {
        line.clear();
        line.extend(row.as_chunks::<4>().0.iter().map(|p| pixel(*p)));
        if !runs {
            out.extend_from_slice(line.as_flattened());
            continue;
        }
        let mut rest = &line[..];
        while let Some(first) = rest.first() {
            let most = &rest[..rest.len().min(128)];
            let same = most.iter().take_while(|p| *p == first).count();
            let n = if same > 1 {
                out.extend_from_slice(&[127 + same as u8]);
                out.extend_from_slice(first);
                same
            } else {
                // Up to where the next run begins.
                let run = most.windows(2).position(|p| p[0] == p[1]);
                let n = run.unwrap_or(most.len());
                out.push(n as u8 - 1);
                out.extend_from_slice(most[..n].as_flattened());
                n
            };
            rest = &rest[n..];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What to write: the kinds of colour, and the bits of the header.
    #[derive(Clone, Copy, Debug)]
    enum Kind {
        Gray,
        GrayAlpha,
        /// 16, 24 or 32 bits.
        Color(u8),
        Palette(u8),
    }

    const SIZE: [usize; 2] = [5, 4];

    fn pixel(x: usize, y: usize) -> [u8; 4] {
        // The first row is all one colour and goes on into the second one.
        let (x, y) = if y == 0 || (x, y) == (0, 1) {
            (0, 0)
        } else {
            (x, y)
        };
        let v = |n: usize| (n % 256) as u8;
        [v(40 + x * 50), v(y * 77), v(200 + x + y), v(x * y * 21)]
    }

    fn bits(c: [u8; 4], bits: u8) -> Vec<u8> {
        let [r, g, b, a] = c;
        let five = |v: u8, at: u16| u16::from(v >> 3) << at;
        match bits {
            // The bit left over is set: it is not alpha.
            16 => (five(r, 10) | five(g, 5) | five(b, 0) | 0x8000)
                .to_le_bytes()
                .to_vec(),
            24 => vec![b, g, r],
            _ => vec![b, g, r, a],
        }
    }

    /// A file of `kind`, its first pixel in the corner that `origin` (bits 4 and 5) says, and
    /// the picture that is in it.
    fn file(kind: Kind, origin: u8, runs: bool) -> (Vec<u8>, Vec<[u8; 4]>) {
        let [w, h] = SIZE;
        let at = |i: usize| pixel(i % w, i / w);
        let picture: Vec<_> = (0..w * h).map(at).collect();
        let order = |i: usize| {
            let x = if origin & 0x10 == 0 {
                i % w
            } else {
                w - 1 - i % w
            };
            let y = if origin & 0x20 == 0 {
                h - 1 - i / w
            } else {
                i / w
            };
            y * w + x
        };
        let mut table = Vec::new();
        let (n, depth) = match kind {
            Kind::Gray => (3, 8),
            Kind::GrayAlpha => (3, 16),
            Kind::Color(depth) => (2, depth),
            Kind::Palette(_) => (1, 8),
        };
        let mut out = vec![4, 0, n | (u8::from(runs) << 3), 0, 0, 0, 0, 0, 0, 0, 0, 0];
        if let Kind::Palette(depth) = kind {
            table = picture.clone();
            // The palette begins with the colour number 7.
            out[1] = 1;
            out[3] = 7;
            out[5] = table.len() as u8;
            out[7] = depth;
        }
        out.extend([w as u8, 0, h as u8, 0, depth, origin | 8]);
        out.extend(b"name");
        let raw = |i: usize| match kind {
            Kind::Gray => vec![picture[order(i)][0]],
            Kind::GrayAlpha => vec![picture[order(i)][0], picture[order(i)][3]],
            Kind::Color(depth) => bits(picture[order(i)], depth),
            Kind::Palette(_) => vec![7 + order(i) as u8],
        };
        if let Kind::Palette(depth) = kind {
            table.iter().for_each(|c| out.extend(bits(*c, depth)));
        }
        let raw: Vec<_> = (0..w * h).map(raw).collect();
        if runs {
            for run in raw.chunk_by(|a, b| a == b) {
                if let [one] = run {
                    out.push(0);
                    out.extend(one);
                } else {
                    out.push(127 + run.len() as u8);
                    out.extend(&run[0]);
                }
            }
        } else {
            out.extend(raw.concat());
        }
        let five = |v: u8| (v & 0xf8) | (v >> 5);
        let shown = |&[r, g, b, a]: &[u8; 4]| match kind {
            Kind::Gray => [r, r, r, 255],
            Kind::GrayAlpha => [r, r, r, a],
            Kind::Color(16) | Kind::Palette(16) => [five(r), five(g), five(b), 255],
            Kind::Color(32) => [r, g, b, a],
            _ => [r, g, b, 255],
        };
        let shown = picture.iter().map(shown).collect();
        (out, shown)
    }

    fn kinds() -> impl Iterator<Item = (Kind, Vec<u8>, Vec<[u8; 4]>)> {
        use Kind::*;
        let kinds = [Gray, GrayAlpha, Color(16), Color(24), Color(32)];
        let kinds = kinds.into_iter().chain([16, 24, 32].map(Palette));
        kinds.flat_map(|kind| {
            (0..8).map(move |i| {
                let (file, shown) = file(kind, (i & 3) << 4, i & 4 != 0);
                (kind, file, shown)
            })
        })
    }

    #[test]
    fn every_kind_is_read() {
        let dir = tempfile::tempdir().unwrap();
        for (i, (kind, file, shown)) in kinds().enumerate() {
            let path = dir.path().join(format!("{i}.TGA"));
            std::fs::write(&path, &file).unwrap();
            let formats = crate::MediaFormats::builtin();
            let mut source = formats.open(&path, &crate::OpenOptions::default()).unwrap();
            let video = source.info().video.clone().unwrap();
            assert_eq!([video.width as usize, video.height as usize], SIZE);
            // Alpha of which nothing says how it is meant.
            let alpha = matches!(kind, Kind::GrayAlpha | Kind::Color(32));
            assert_eq!(
                (video.alpha_unlabeled, video.alpha.has_alpha()),
                (alpha, alpha)
            );
            let frame = source.decode_cpu(&FrameRequest::new(0)).unwrap();
            assert_eq!(
                frame.data.as_chunks::<4>().0,
                shown,
                "{kind:?} {:02x?}",
                &file[..18]
            );
            assert_eq!(rgba8(&file).unwrap().2, frame.data);
        }
    }

    #[test]
    fn a_file_that_ends_too_early_is_an_error() {
        for (kind, file, _) in kinds() {
            for end in 0..file.len() {
                assert!(rgba8(&file[..end]).is_err(), "{kind:?}, {end} bytes");
            }
        }
        let (mut other, _) = file(Kind::Color(24), 0, false);
        other[2] = 33;
        assert!(matches!(rgba8(&other), Err(MediaError::Unsupported(_))));
        // The largest that a header can ask for, with nothing in it.
        other[2] = 10;
        other[12..16].fill(255);
        assert!(rgba8(&other).is_err());
    }

    #[test]
    fn what_is_written_is_read_back() {
        for [w, h] in [[1, 1], [2, 3], [300, 4], [129, 2]] {
            // Runs of every length up to more than a packet holds, and pixels alone.
            let mut picture = Vec::new();
            for n in 1.. {
                let c = [(n * 37) as u8, n as u8, 255 - n as u8, (n * 11) as u8];
                let run = if n % 3 == 0 { n % 140 } else { 1 };
                picture.extend(std::iter::repeat_n(c, run));
                if picture.len() >= w * h {
                    break;
                }
            }
            picture.truncate(w * h);
            for (alpha, runs) in [(false, false), (false, true), (true, false), (true, true)] {
                let size = [w as u16, h as u16];
                let file = encode(picture.as_flattened(), size, alpha, runs);
                let n = if alpha { 4 } else { 3 };
                assert_eq!(file[2], if runs { 10 } else { 2 });
                assert_eq!(
                    &file[16..18],
                    [n as u8 * 8, 0x20 + if alpha { 8 } else { 0 }]
                );
                assert!(runs || file.len() == HEADER + w * h * n);
                let read = rgba8(&file).unwrap();
                assert_eq!((read.0 as usize, read.1 as usize), (w, h));
                let shown = picture
                    .iter()
                    .map(|&[r, g, b, a]| [r, g, b, if alpha { a } else { 255 }]);
                assert!(read.2.as_chunks::<4>().0.iter().copied().eq(shown));
            }
        }
    }
}
