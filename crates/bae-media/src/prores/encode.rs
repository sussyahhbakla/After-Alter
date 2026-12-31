//! Apple ProRes encoding, written from SMPTE RDD 36:2022 like the decoder, whose tables it
//! shares: 422 Proxy, LT, 422 and HQ, 4444 and 4444 XQ, 16-bit alpha, progressive. For systems
//! without an encoder of their own (Windows); not certified by Apple.
//!
//! A frame gets the quantizer with which it comes to the data rate Apple publishes for the
//! profile, or the finest one the profile uses where that needs less. Mostly the rate lies
//! between two: then as many slices get the finer one as it allows. They are looked for on some
//! of the slices, then all are coded, each on its own: rows of slices on several threads.

use super::{Code, DC_CODES, LEVEL_CODES, PROGRESSIVE_SCAN, RUN_CODES, WIDEST, exp_golomb};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What differs between the profiles.
#[derive(Debug, PartialEq)]
pub(crate) struct Profile {
    pub fourcc: [u8; 4],
    pub name: &'static str,
    pub chroma444: bool,
    /// The published target of 1920 × 1080 at 29.97, in Mbit/s. (Alpha comes on top.)
    rate: u32,
    /// The finest quantizer.
    finest: i32,
    luma: &'static [u8; 64],
    chroma: &'static [u8; 64],
}

pub(crate) const PROXY: Profile = Profile {
    fourcc: *b"apco",
    name: "ProRes 422 Proxy",
    chroma444: false,
    rate: 45,
    finest: 4,
    luma: &STEEP,
    chroma: &STEEP,
};
pub(crate) const LT: Profile = Profile {
    fourcc: *b"apcs",
    name: "ProRes 422 LT",
    rate: 102,
    finest: 3,
    luma: &SLOPE,
    chroma: &SLOPE,
    ..PROXY
};
pub(crate) const STANDARD: Profile = Profile {
    fourcc: *b"apcn",
    name: "ProRes 422",
    rate: 147,
    finest: 2,
    luma: &GENTLE,
    chroma: &GENTLE,
    ..PROXY
};
pub(crate) const HQ: Profile = Profile {
    fourcc: *b"apch",
    name: "ProRes 422 HQ",
    rate: 220,
    finest: 1,
    luma: &LEVEL,
    chroma: &LEVEL,
    ..PROXY
};
pub(crate) const P4444: Profile = Profile {
    fourcc: *b"ap4h",
    name: "ProRes 4444",
    chroma444: true,
    rate: 330,
    ..HQ
};
pub(crate) const P4444_XQ: Profile = Profile {
    fourcc: *b"ap4x",
    name: "ProRes 4444 XQ",
    rate: 500,
    luma: &FINE,
    ..P4444
};

/// How coarse each frequency is (row by row) for each luma and chroma block: the higher ones are
/// seen less. By the sum of the two frequencies.
const fn weights(by_sum: [u8; 15]) -> [u8; 64] {
    let mut all = [0; 64];
    let mut i = 0;
    while i < 64 {
        all[i] = by_sum[i / 8 + i % 8];
        i += 1;
    }
    all
}
static STEEP: [u8; 64] = weights([4, 7, 9, 11, 13, 14, 30, 45, 63, 63, 63, 63, 63, 63, 63]);
static SLOPE: [u8; 64] = weights([4, 5, 6, 7, 9, 11, 13, 15, 16, 19, 22, 26, 30, 35, 41]);
static GENTLE: [u8; 64] = weights([4, 4, 5, 5, 6, 7, 7, 9, 9, 10, 11, 13, 15, 17, 21]);
static LEVEL: [u8; 64] = weights([4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 6, 7, 7]);
static FINE: [u8; 64] = weights([2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 4, 4]);

/// Frames to encode: RGBA, 16 bit in native byte order, full range.
#[derive(Clone, Copy)]
pub(crate) struct Movie {
    pub profile: &'static Profile,
    pub width: usize,
    pub height: usize,
    pub alpha: bool,
    /// Red's and blue's part of the luma.
    pub luma_weights: (f32, f32),
    /// H.273 code points: primaries, transfer, matrix.
    pub color: [u8; 3],
    pub rate: (u32, u32),
}

impl Movie {
    /// The bits a frame should have, without its alpha.
    fn target(&self) -> usize {
        let blocks = self.width.div_ceil(16) * self.height.div_ceil(16);
        // 8160 macroblocks at 30000 / 1001 frames a second.
        blocks * (f64::from(self.profile.rate) * 1e6 / (8160.0 * 30000.0 / 1001.0)) as usize
    }
}

/// Encodes a frame (`width * 8` bytes a row, `height` rows) to a QuickTime sample.
pub(crate) fn encode(movie: &Movie, pixels: &[u8], threads: usize) -> Vec<u8> {
    let Movie { width, height, .. } = *movie;
    assert_eq!(pixels.len(), width * height * 8);
    let slices = slices(width.div_ceil(16));
    let rows = height.div_ceil(16);
    let count = rows * slices.len();
    let quantizers = quantizers(movie, pixels, &slices, rows);
    let mut frame = Vec::with_capacity(movie.target() / 4 + 4096);
    frame_header(movie, &mut frame);
    let picture = frame.len();
    // Header of 8 bytes, its size and what the slices are of (8 macroblocks) set, no size yet.
    frame.extend_from_slice(&[8 << 3, 0, 0, 0, 0]);
    frame.extend_from_slice(&(u16::try_from(count).unwrap_or(0)).to_be_bytes());
    frame.push(3 << 4);
    let next = AtomicUsize::new(0);
    let coded = Mutex::new(vec![(Vec::new(), Vec::new()); rows]);
    let work = || {
        let mut scratch = Box::<Scratch>::default();
        loop {
            let row = next.fetch_add(1, Ordering::Relaxed);
            if row >= rows {
                break;
            }
            let (mut sizes, mut data) = (Vec::new(), Vec::new());
            for (i, &place) in slices.iter().enumerate() {
                let size = data.len();
                let quantizer = quantizers.of(row * slices.len() + i);
                slice(
                    movie,
                    pixels,
                    (place, row),
                    quantizer,
                    &mut scratch,
                    &mut data,
                );
                sizes.push((data.len() - size) as u16);
            }
            coded.lock().unwrap()[row] = (sizes, data);
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..threads.min(rows) {
            // (Without a thread the others code its rows.)
            let _ = std::thread::Builder::new()
                .name("bae-prores".into())
                .spawn_scoped(scope, work);
        }
        work();
    });
    let coded = coded.into_inner().unwrap();
    for size in coded.iter().flat_map(|(sizes, _)| sizes) {
        frame.extend_from_slice(&size.to_be_bytes());
    }
    for (_, data) in &coded {
        frame.extend_from_slice(data);
    }
    let size = (frame.len() - picture) as u32;
    frame[picture + 1..picture + 5].copy_from_slice(&size.to_be_bytes());
    let size = frame.len() as u32;
    frame[..4].copy_from_slice(&size.to_be_bytes());
    frame
}

/// The frame header (§5.1.1), with room for the frame's size before it.
fn frame_header(movie: &Movie, out: &mut Vec<u8>) {
    let profile = movie.profile;
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(b"icpf");
    out.extend_from_slice(&148_u16.to_be_bytes());
    // The version: 1 is for what 422 has not.
    out.extend_from_slice(&[0, u8::from(profile.chroma444)]);
    out.extend_from_slice(b"bae0");
    out.extend_from_slice(&(movie.width as u16).to_be_bytes());
    out.extend_from_slice(&(movie.height as u16).to_be_bytes());
    let chroma = if profile.chroma444 { 3 } else { 2 };
    out.extend_from_slice(&[chroma << 6, rate_code(movie.rate)]);
    out.extend_from_slice(&movie.color);
    // 16-bit alpha; both matrices follow.
    out.extend_from_slice(&[if movie.alpha { 2 } else { 0 }, 0, 3]);
    out.extend_from_slice(profile.luma);
    out.extend_from_slice(profile.chroma);
}

/// frame_rate_code (Table 4).
fn rate_code((num, den): (u32, u32)) -> u8 {
    const RATES: [(u32, u32); 11] = [
        (24000, 1001),
        (24, 1),
        (25, 1),
        (30000, 1001),
        (30, 1),
        (50, 1),
        (60000, 1001),
        (60, 1),
        (100, 1),
        (120_000, 1001),
        (120, 1),
    ];
    let same =
        |&(n, d): &(u32, u32)| u64::from(n) * u64::from(den) == u64::from(d) * u64::from(num);
    RATES.iter().position(same).map_or(0, |i| i as u8 + 1)
}

/// The slices of a macroblock row (§6.2), by their first macroblock and how many: 8, then
/// halves for what is left.
fn slices(blocks: usize) -> Vec<(usize, usize)> {
    let (mut all, mut at, mut size) = (Vec::new(), 0, 8);
    while at < blocks {
        if at + size <= blocks {
            all.push((at, size));
            at += size;
        } else {
            size /= 2;
        }
    }
    all
}

/// The scale factor of a quantization index (§7.3).
fn scale_of(index: i32) -> i32 {
    if index <= 128 {
        index
    } else {
        128 + 4 * (index - 128)
    }
}

/// The quantizers of a frame: the finer one is for `share` of the slices, the next for the rest.
#[derive(Clone, Copy)]
struct Quantizers {
    finer: i32,
    share: f64,
}

impl Quantizers {
    /// That of slice `i`: those with the finer one are spread evenly.
    fn of(self, i: usize) -> i32 {
        let before = |i: usize| (i as f64 * self.share) as usize;
        self.finer + i32::from(before(i) == before(i + 1) && self.share < 1.0)
    }
}

/// `$any` as it is, or compiled for processors since 2013: the same result, with longer vectors
/// and shifts that take one step.
macro_rules! as_wide_as_it_gets {
    ($any:ident($($name:ident: $kind:ty),* $(,)?) $(-> $out:ty)?) => {{
        #[cfg(target_arch = "x86_64")]
        {
            #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt")]
            fn wide($($name: $kind),*) $(-> $out)? {
                $any($($name),*)
            }
            if is_x86_feature_detected!("avx2")
                && is_x86_feature_detected!("bmi1")
                && is_x86_feature_detected!("bmi2")
                && is_x86_feature_detected!("lzcnt")
            {
                // SAFETY: the processor has all of it.
                return unsafe { wide($($name),*) };
            }
        }
        $any($($name),*)
    }};
}

/// A slice: its first macroblock and how many, and its row of them.
type Place = ((usize, usize), usize);

/// Looks for the quantizers of a frame.
fn quantizers(movie: &Movie, pixels: &[u8], slices: &[(usize, usize)], rows: usize) -> Quantizers {
    as_wide_as_it_gets!(
        any_quantizers(
            movie: &Movie,
            pixels: &[u8],
            slices: &[(usize, usize)],
            rows: usize,
        ) -> Quantizers
    )
}

#[inline(always)]
fn any_quantizers(
    movie: &Movie,
    pixels: &[u8],
    slices: &[(usize, usize)],
    rows: usize,
) -> Quantizers {
    /// Slices to look at.
    const SOME: usize = 60;
    let whole = rows * slices.len();
    // An odd step does not come to the same column again soon.
    let step = (whole / SOME) | 1;
    let mut scratch = Box::<Scratch>::default();
    let mut blocks = 0;
    let planes: Vec<_> = (step / 2..whole)
        .step_by(step)
        .map(|i| {
            let place @ (_, mbs) = slices[i % slices.len()];
            blocks += mbs;
            load(movie, pixels, (place, i / slices.len()), &mut scratch);
            transform(movie, mbs, &mut scratch);
            (mbs, scratch.blocks.clone())
        })
        .collect();
    let part = blocks as f64 / (movie.width.div_ceil(16) * rows) as f64;
    // Without the headers of the slices and their sizes.
    let target = movie.target() as f64 * part - (planes.len() * 64) as f64;
    let bits = |index: i32, scratch: &mut Scratch| {
        let mut count = Count(0);
        for (mbs, blocks) in &planes {
            for plane in 0..3 {
                let levels = quantize(movie, *mbs, plane, index, blocks, &mut scratch.levels);
                coefficients(levels, blocks_of(movie, *mbs, plane), &mut count);
            }
        }
        count.0 as f64
    };
    // Too fine, and coarse enough, with their bits.
    let mut low = (
        movie.profile.finest,
        bits(movie.profile.finest, &mut scratch),
    );
    if low.1 <= target {
        return Quantizers {
            finer: low.0,
            share: 1.0,
        };
    }
    let mut high = (224, 0.0);
    while high.0 - low.0 > 1 {
        // The first tries go up fast: most frames are near the finest.
        let at = match high.0 {
            224 => (low.0 * 2).min(223),
            high => (low.0 + high) / 2,
        };
        let found = (at, bits(at, &mut scratch));
        if found.1 <= target {
            high = found;
        } else {
            low = found;
        }
    }
    Quantizers {
        finer: low.0,
        share: ((target - high.1) / (low.1 - high.1)).clamp(0.0, 1.0),
    }
}

/// Buffers of a slice.
struct Scratch {
    /// Samples of Y, Cb and Cr, −256..256, 16 rows as wide as the slice's plane.
    planes: [Vec<f32>; 3],
    /// Their coefficients, by plane and block, each divided by its weight.
    blocks: Vec<[f32; 64]>,
    /// The quantized ones of a plane in the order they are coded.
    levels: [i16; 64 * 32],
    alpha: [u16; WIDEST * 16],
}

impl Default for Scratch {
    fn default() -> Self {
        Scratch {
            planes: std::array::from_fn(|_| vec![0.0; WIDEST * 16]),
            blocks: Vec::new(),
            levels: [0; 64 * 32],
            alpha: [0; WIDEST * 16],
        }
    }
}

/// How many blocks a plane of a slice has.
#[inline(always)]
fn blocks_of(movie: &Movie, mbs: usize, plane: usize) -> usize {
    if plane == 0 || movie.profile.chroma444 {
        4 * mbs
    } else {
        2 * mbs
    }
}

/// Codes a slice (§5.3).
fn slice(
    movie: &Movie,
    pixels: &[u8],
    place: Place,
    index: i32,
    scratch: &mut Scratch,
    out: &mut Vec<u8>,
) {
    as_wide_as_it_gets!(
        any_slice(
            movie: &Movie,
            pixels: &[u8],
            place: Place,
            index: i32,
            scratch: &mut Scratch,
            out: &mut Vec<u8>,
        )
    )
}

#[inline(always)]
fn any_slice(
    movie: &Movie,
    pixels: &[u8],
    place @ ((_, mbs), _): Place,
    index: i32,
    scratch: &mut Scratch,
    out: &mut Vec<u8>,
) {
    load(movie, pixels, place, scratch);
    transform(movie, mbs, scratch);
    let at = out.len();
    let header = if movie.alpha { 8 } else { 6 };
    out.extend_from_slice(&[(header << 3) as u8, index as u8, 0, 0, 0, 0, 0, 0][..header]);
    for plane in 0..3 {
        let from = out.len();
        let levels = quantize(
            movie,
            mbs,
            plane,
            index,
            &scratch.blocks,
            &mut scratch.levels,
        );
        let mut bits = Put::new(out);
        coefficients(levels, blocks_of(movie, mbs, plane), &mut bits);
        bits.end();
        if plane < 2 || movie.alpha {
            let size = ((out.len() - from) as u16).to_be_bytes();
            out[at + 2 + 2 * plane..at + 4 + 2 * plane].copy_from_slice(&size);
        }
    }
    if movie.alpha {
        let mut bits = Put::new(out);
        alpha(&scratch.alpha[..256 * mbs], &mut bits);
        bits.end();
    }
}

/// The samples of a slice, those of the last column and row again beyond the picture.
#[inline(always)]
fn load(movie: &Movie, pixels: &[u8], ((x, mbs), row): Place, scratch: &mut Scratch) {
    let (kr, kb) = movie.luma_weights;
    let kg = 1.0 - kr - kb;
    let wide = 16 * mbs;
    let (cb_gain, cr_gain) = (
        448.0 / 65535.0 / (2.0 * (1.0 - kb)),
        448.0 / 65535.0 / (2.0 * (1.0 - kr)),
    );
    let x0 = 16 * x;
    // With some more to each side, for the chroma of half the columns.
    const SIDE: usize = 2;
    type Row = [f32; WIDEST + 2 * SIDE];
    const EMPTY: Row = [0.0; WIDEST + 2 * SIDE];
    let (mut cb, mut cr, mut whole) = (EMPTY, EMPTY, EMPTY);
    let (mut red, mut green, mut blue) = (EMPTY, EMPTY, EMPTY);
    let mut colors = [[0_u16; 4]; WIDEST + 2 * SIDE];
    let all = wide + 2 * SIDE;
    // How many of them are in the picture, and those before it.
    let before = SIDE.saturating_sub(x0);
    let first = x0.saturating_sub(SIDE);
    let inside = (movie.width - first).min(all - before);
    for y in 0..16 {
        let line = (16 * row + y).min(movie.height - 1) * movie.width;
        let line = &pixels.as_chunks::<8>().0[line..line + movie.width];
        for (to, p) in colors[before..before + inside]
            .iter_mut()
            .zip(&line[first..])
        {
            *to = [0, 2, 4, 6].map(|c| u16::from_ne_bytes([p[c], p[c + 1]]));
        }
        let (left, right) = (colors[before], colors[before + inside - 1]);
        colors[..before].fill(left);
        colors[before + inside..all].fill(right);
        for (k, p) in colors.iter().enumerate() {
            red[k] = f32::from(p[0]);
            green[k] = f32::from(p[1]);
            blue[k] = f32::from(p[2]);
        }
        let from = red.iter().zip(&green).zip(&blue);
        let to = whole.iter_mut().zip(&mut cb).zip(&mut cr);
        for (((r, g), b), ((y, cb), cr)) in from.zip(to) {
            *y = r * kr + g * kg + b * kb;
            *cb = (b - *y) * cb_gain;
            *cr = (r - *y) * cr_gain;
        }
        let luma = &mut scratch.planes[0][y * wide..(y + 1) * wide];
        for (to, y) in luma.iter_mut().zip(&whole[SIDE..]) {
            *to = y * (438.0 / 65535.0) - 224.0;
        }
        for (plane, from) in [(1, &cb), (2, &cr)] {
            let plane = &mut scratch.planes[plane];
            if movie.profile.chroma444 {
                plane[y * wide..(y + 1) * wide].copy_from_slice(&from[SIDE..SIDE + wide]);
            } else {
                let half = wide / 2;
                let to = plane[y * half..(y + 1) * half].iter_mut();
                // Decoders put the mean of two between them. This comes nearer to what was there
                // than every other sample, or than the mean of each with its neighbours.
                for (to, from) in to.zip(from.windows(2 * SIDE + 1).step_by(2)) {
                    *to = 0.7072 * from[2] + 0.1768 * (from[1] + from[3])
                        - 0.0304 * (from[0] + from[4]);
                }
            }
        }
        if movie.alpha {
            for (to, p) in scratch.alpha[y * wide..(y + 1) * wide]
                .iter_mut()
                .zip(&colors[SIDE..])
            {
                *to = p[3];
            }
        }
    }
}

/// The coefficients of a slice's planes, block by block (Figures 6–8), divided by their weights:
/// a quantizer is all that is missing.
#[inline(always)]
fn transform(movie: &Movie, mbs: usize, scratch: &mut Scratch) {
    let all = (0..3).map(|plane| blocks_of(movie, mbs, plane)).sum();
    scratch.blocks.resize(all, [0.0; 64]);
    let mut out = scratch.blocks.iter_mut();
    for (plane, samples) in scratch.planes.iter().enumerate() {
        let count = blocks_of(movie, mbs, plane);
        let per = count / mbs;
        let width = 4 * per * mbs;
        let scales = scales(if plane == 0 {
            movie.profile.luma
        } else {
            movie.profile.chroma
        });
        for (k, out) in (0..count).zip(&mut out) {
            let (m, b) = (k / per, k % per);
            let (bx, by) = match (plane, per) {
                (0, _) => (2 * m + (b & 1), b >> 1),
                (_, 2) => (m, b),
                _ => (2 * m + (b >> 1), b & 1),
            };
            dct(&samples[(by * width + bx) * 8..], width, out);
            for (value, scale) in out.iter_mut().zip(&scales) {
                *value *= scale;
            }
        }
    }
}

/// What [`dct`]'s values are multiplied by: 8 by the weight, and the factors it leaves.
/// Transposed, as they come out.
fn scales(weights: &[u8; 64]) -> [f32; 64] {
    // cos(k π / 16) · √2, the first 1.
    const FACTORS: [f32; 8] = [
        1.0,
        1.387_039_8,
        1.306_563,
        1.175_875_6,
        1.0,
        0.785_694_96,
        0.541_196_1,
        0.275_899_38,
    ];
    std::array::from_fn(|at| {
        let (u, v) = (at / 8, at % 8);
        1.0 / (f32::from(weights[v * 8 + u]) * FACTORS[u] * FACTORS[v])
    })
}

/// One dimension of the DCT for eight rows or columns at once (Arai, Agui and Nakajima's: the
/// output is scaled).
#[inline(always)]
fn dct_1d(r: &mut [[f32; 8]; 8]) {
    use std::f32::consts::FRAC_1_SQRT_2;
    for x in 0..8 {
        let (s0, d0) = (r[0][x] + r[7][x], r[0][x] - r[7][x]);
        let (s1, d1) = (r[1][x] + r[6][x], r[1][x] - r[6][x]);
        let (s2, d2) = (r[2][x] + r[5][x], r[2][x] - r[5][x]);
        let (s3, d3) = (r[3][x] + r[4][x], r[3][x] - r[4][x]);
        // Even coefficients.
        let (a, d) = (s0 + s3, s0 - s3);
        let (b, c) = (s1 + s2, s1 - s2);
        (r[0][x], r[4][x]) = (a + b, a - b);
        let z = (c + d) * FRAC_1_SQRT_2;
        (r[2][x], r[6][x]) = (d + z, d - z);
        // Odd ones.
        let (a, b, c) = (d3 + d2, d2 + d1, d1 + d0);
        let z5 = (a - c) * 0.382_683_43;
        let (z2, z4) = (a * 0.541_196_1 + z5, c * 1.306_563 + z5);
        let z3 = b * FRAC_1_SQRT_2;
        let (z11, z13) = (d0 + z3, d0 - z3);
        (r[5][x], r[3][x]) = (z13 + z2, z13 - z2);
        (r[1][x], r[7][x]) = (z11 + z4, z11 - z4);
    }
}

/// The scaled transform of the first 8 columns of 8 rows, `width` long, transposed.
#[inline(always)]
fn dct(from: &[f32], width: usize, out: &mut [f32; 64]) {
    let mut r: [[f32; 8]; 8] =
        std::array::from_fn(|y| std::array::from_fn(|x| from[y * width + x]));
    dct_1d(&mut r);
    let mut r: [[f32; 8]; 8] = std::array::from_fn(|x| std::array::from_fn(|y| r[y][x]));
    dct_1d(&mut r);
    for (to, r) in out.as_chunks_mut::<8>().0.iter_mut().zip(&r) {
        *to = *r;
    }
}

/// The place in `levels` of each coefficient of a transposed block, by frequency.
const SCANNED: [u8; 64] = {
    let mut all = [0; 64];
    let mut i = 0;
    while i < 64 {
        all[i % 8 * 8 + i / 8] = PROGRESSIVE_SCAN[i];
        i += 1;
    }
    all
};

/// A plane's coefficients by the quantizer `index`, in the order they are coded: of all blocks the first ones,
/// then the second ones (§7.2.1).
#[inline(always)]
fn quantize<'a>(
    movie: &Movie,
    mbs: usize,
    plane: usize,
    index: i32,
    blocks: &[[f32; 64]],
    levels: &'a mut [i16; 64 * 32],
) -> &'a [i16] {
    let first: usize = (0..plane).map(|plane| blocks_of(movie, mbs, plane)).sum();
    let count = blocks_of(movie, mbs, plane);
    let gain = 1.0 / scale_of(index) as f32;
    for (b, block) in blocks[first..first + count].iter().enumerate() {
        let mut whole = [0_i16; 64];
        for (to, value) in whole.iter_mut().zip(block) {
            let value = value * gain;
            let value = value + 0.5_f32.copysign(value);
            // SAFETY: finite and far from the ends of an i32: samples are within ±512, and a
            // block has 64 of them.
            *to = unsafe { value.to_int_unchecked::<i32>() } as i16;
        }
        for (value, &k) in whole.iter().zip(&SCANNED) {
            levels[usize::from(k) * count + b] = *value;
        }
    }
    &levels[..64 * count]
}

/// Takes codes: writes them, or counts their bits.
trait Bits {
    fn put(&mut self, bits: u64, length: u32);
}

struct Count(usize);

impl Bits for Count {
    #[inline(always)]
    fn put(&mut self, _bits: u64, length: u32) {
        self.0 += length as usize;
    }
}

/// Writes bits most significant first.
struct Put<'a> {
    out: &'a mut Vec<u8>,
    word: u64,
    /// How many of `word` are not filled.
    free: u32,
}

impl<'a> Put<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        Put {
            out,
            word: 0,
            free: 64,
        }
    }

    /// The rest, up to a whole byte.
    fn end(self) {
        let used = (64 - self.free).div_ceil(8) as usize;
        self.out.extend_from_slice(&self.word.to_be_bytes()[..used]);
    }
}

impl Bits for Put<'_> {
    #[inline(always)]
    fn put(&mut self, bits: u64, length: u32) {
        if length < self.free {
            self.free -= length;
            self.word |= bits << self.free;
            return;
        }
        let over = length - self.free;
        self.word |= bits >> over;
        self.out.extend_from_slice(&self.word.to_be_bytes());
        self.free = 64 - over;
        self.word = if over == 0 { 0 } else { bits << self.free };
    }
}

/// The codeword of `value` and its length (§7.1.1).
#[inline(always)]
fn codeword((last_rice_q, k_rice, k_exp): Code, value: u32) -> (u64, u32) {
    let q = value >> k_rice;
    if q <= last_rice_q {
        let low = value & ((1 << k_rice) - 1);
        return (u64::from(1 << k_rice | low), q + 1 + k_rice);
    }
    let value = value - ((last_rice_q + 1) << k_rice) + (1 << k_exp);
    let length = value.ilog2();
    (u64::from(value), last_rice_q + 1 + 2 * length + 1 - k_exp)
}

/// S(n) (Table 8).
#[inline(always)]
fn symbol(n: i32) -> u32 {
    ((n << 1) ^ (n >> 31)) as u32
}

/// scanned_coefficients() of a plane with `blocks` blocks.
#[inline(always)]
fn coefficients(levels: &[i16], blocks: usize, bits: &mut impl Bits) {
    let mut put = |(word, length): (u64, u32)| bits.put(word, length);
    let (first, rest) = levels.split_at(blocks);
    put(codeword(exp_golomb(5), symbol(i32::from(first[0]))));
    let mut previous = 3_i32;
    for pair in first.windows(2) {
        let difference = i32::from(pair[1]) - i32::from(pair[0]);
        let code = DC_CODES[previous.unsigned_abs().min(3) as usize];
        // Its sign is told against the one before.
        let n = if previous >= 0 {
            difference
        } else {
            -difference
        };
        put(codeword(code, symbol(n)));
        previous = difference;
    }
    let (mut run, mut level, mut after) = (4_u32, 1_u32, 0_usize);
    for (i, some) in rest.chunks(64).enumerate() {
        let mut bytes = [0_u8; 64];
        for (byte, &value) in bytes.iter_mut().zip(some) {
            *byte = u8::from(value != 0);
        }
        let mut seen = 0_u64;
        for (k, eight) in bytes.as_chunks::<8>().0.iter().enumerate() {
            // Moves the lowest bit of each byte into the highest one.
            let bits = u64::from_le_bytes(*eight).wrapping_mul(0x0102_0408_1020_4080) >> 56;
            seen |= bits << (8 * k);
        }
        while seen != 0 {
            let at = 64 * i + seen.trailing_zeros() as usize;
            seen &= seen - 1;
            let value = i32::from(rest[at]);
            let now = (at - after) as u32;
            let size = value.unsigned_abs() - 1;
            after = at + 1;
            let (a, b) = (
                codeword(RUN_CODES[run.min(15) as usize], now),
                codeword(LEVEL_CODES[level.min(8) as usize], size),
            );
            put((a.0 << b.1 | b.0, a.1 + b.1));
            put((u64::from(value < 0), 1));
            (run, level) = (now, size);
        }
    }
}

/// scanned_alpha(): 16 bit, the difference to the value before and how often it comes.
#[inline(always)]
fn alpha(values: &[u16], bits: &mut impl Bits) {
    let mut previous = u16::MAX;
    let mut at = 0;
    while at < values.len() {
        let value = values[at];
        let run = values[at..]
            .iter()
            .take(2048)
            .take_while(|&&v| v == value)
            .count();
        at += run;
        let difference = value.wrapping_sub(previous) as i16;
        previous = value;
        match difference.unsigned_abs() {
            size @ 1..=64 => {
                bits.put(u64::from(size - 1) << 1 | u64::from(difference < 0), 8);
            }
            _ => bits.put(1 << 16 | u64::from(difference as u16), 17),
        }
        match run - 1 {
            0 => bits.put(1, 1),
            more @ 1..=15 => bits.put(more as u64, 5),
            more => bits.put(more as u64, 16),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prores::{Wish, decode, header};

    const ALL: [&Profile; 6] = [&PROXY, &LT, &STANDARD, &HQ, &P4444, &P4444_XQ];

    fn movie(profile: &'static Profile, width: usize, height: usize, alpha: bool) -> Movie {
        Movie {
            profile,
            width,
            height,
            alpha,
            luma_weights: (0.2126, 0.0722),
            color: [1, 1, 1],
            rate: (30000, 1001),
        }
    }

    /// Soft waves with some grain, and an alpha with runs of all lengths and any difference.
    fn picture(width: usize, height: usize, grain: f32) -> Vec<u16> {
        let mut seed = 5_u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 16
        };
        let (mut run, mut a) = (0, 0_u16);
        let mut all = Vec::with_capacity(width * height * 4);
        for i in 0..width * height {
            let (x, y) = ((i % width) as f32, (i / width) as f32);
            for c in 0..3 {
                let wave = ((x * 0.021 + y * 0.013 + c as f32) * (1.0 + 0.2 * c as f32)).sin();
                let grain = (random() as f32 / 65535.0 - 0.5) * grain;
                all.push(((0.5 + 0.4 * wave + grain).clamp(0.0, 1.0) * 65535.0) as u16);
            }
            if run == 0 {
                run = [1, 2, 15, 16, 17, 40, 3000][random() as usize % 7];
                a = [
                    0,
                    65535,
                    a.wrapping_add(64),
                    a.wrapping_sub(65),
                    random() as u16,
                ][random() as usize % 5];
            }
            run -= 1;
            all.push(a);
        }
        all
    }

    fn bytes(pixels: &[u16]) -> Vec<u8> {
        pixels.iter().flat_map(|v| v.to_ne_bytes()).collect()
    }

    /// Encoded and decoded: the pixels, and how many bytes that took.
    fn again(movie: &Movie, pixels: &[u16], threads: usize) -> (Vec<u16>, usize) {
        let frame = encode(movie, &bytes(pixels), threads);
        assert_eq!(
            frame.len(),
            u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize
        );
        let mut out = vec![0; pixels.len() * 2];
        let read = decode(&frame, &mut *out, movie.width * 8, 2, Wish::default()).unwrap();
        assert_eq!((read.width, read.height), (movie.width, movie.height));
        assert_eq!(
            (read.interlace, read.alpha),
            (0, if movie.alpha { 2 } else { 0 })
        );
        assert_eq!(header(&frame), Ok(read));
        let pair = |b: &[u8; 2]| u16::from_ne_bytes(*b);
        (
            out.as_chunks::<2>().0.iter().map(pair).collect(),
            frame.len(),
        )
    }

    /// The mean and the largest difference of the colours, of 65535.
    fn apart(a: &[u16], b: &[u16]) -> (f64, u16) {
        let mut sum = 0.0;
        let mut most = 0;
        for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
            for c in 0..3 {
                sum += f64::from(a[c].abs_diff(b[c]));
                most = most.max(a[c].abs_diff(b[c]));
            }
        }
        (sum / (a.len() / 4 * 3) as f64, most)
    }

    #[test]
    fn every_profile_and_size_comes_back() {
        for (width, height) in [(1, 1), (2, 3), (15, 17), (16, 16), (129, 31), (322, 181)] {
            let pixels = picture(width, height, 0.0);
            for profile in ALL {
                let alpha = profile.chroma444;
                let (out, _) = again(&movie(profile, width, height, alpha), &pixels, 3);
                let (mean, most) = apart(&pixels, &out);
                // 422 has half the columns of colour.
                let (all, one) = if alpha { (60.0, 500) } else { (900.0, 9000) };
                let at = format!("{} {width}×{height}", profile.name);
                assert!(mean < all && most < one, "{at}: {mean} {most}");
                let same = |a: &[u16], b: &[u16]| {
                    a.iter().skip(3).step_by(4).eq(b.iter().skip(3).step_by(4))
                };
                assert!(!alpha || same(&pixels, &out), "{at}: the alpha");
                assert!(alpha || out.iter().skip(3).step_by(4).all(|&a| a == u16::MAX));
            }
        }
    }

    #[test]
    fn a_frame_is_as_large_as_the_profile_says() {
        let (width, height) = (1280, 720);
        for grain in [0.1, 0.6] {
            let pixels = picture(width, height, grain);
            for profile in ALL {
                let movie = movie(profile, width, height, false);
                let (_, size) = again(&movie, &pixels, 8);
                let part = size as f64 * 8.0 / movie.target() as f64;
                assert!((0.95..1.05).contains(&part), "{}: {part}", profile.name);
            }
        }
        // Nothing to see: next to nothing to write.
        let (out, size) = again(
            &movie(&HQ, width, height, false),
            &vec![65535; width * height * 4],
            1,
        );
        assert!(size < 40_000 && out.iter().all(|&v| v > 65500), "{size}");
    }

    #[test]
    fn threads_do_not_change_the_frame() {
        let pixels = bytes(&picture(700, 300, 0.3));
        let movie = movie(&P4444, 700, 300, true);
        assert_eq!(encode(&movie, &pixels, 1), encode(&movie, &pixels, 7));
    }
}
