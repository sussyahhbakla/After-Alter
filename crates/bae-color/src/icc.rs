//! Matrix/TRC RGB profiles from still images. ICC colorants already refer
//! to D50, so applying the profile's chromatic adaptation tag again is wrong.

use std::sync::{Arc, Mutex, OnceLock};

use crate::{
    Adaptation, Affine, Chromaticities, ColorOp, ColorSpace, ColorSpaceKind, ColorTransform,
    Encoding, Lut1d, math, primaries::white,
};

/// An input profile's encoded and linear interpretations share the matrix.
pub struct Profile {
    standard: Option<ColorSpace>,
    matrix: Affine,
    curve: Option<Arc<Lut1d>>,
}

impl Profile {
    pub(crate) fn space(&self, linear: bool) -> ColorSpace {
        if let Some(space) = &self.standard {
            if linear && let Some(light) = space.linearized() {
                return light;
            }
            return space.clone();
        }
        let mut to_reference = ColorTransform::identity();
        let linear = linear || self.curve.is_none();
        if !linear && let Some(lut) = &self.curve {
            to_reference.push(ColorOp::Lut1d(lut.clone()));
        }
        to_reference.push(ColorOp::Matrix(self.matrix));
        ColorSpace {
            id: "embedded:rgb".into(),
            name: "Embedded RGB".into(),
            encoding: if linear {
                Encoding::SceneLinear
            } else {
                Encoding::Sdr
            },
            kind: ColorSpaceKind::Transform {
                to_reference,
                from_reference: None,
            },
        }
    }
}

/// Share successful and failed reads across media sources, sequence frames
/// and Interpret Footage. Keep at most 32 recent profiles and 4 MiB of keys.
pub fn read(bytes: &Arc<[u8]>) -> Option<Arc<Profile>> {
    type Entry = (Arc<[u8]>, Arc<OnceLock<Option<Arc<Profile>>>>);
    static CACHE: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
    const LIMIT: usize = 4 * 1024 * 1024;
    if bytes.len() > LIMIT {
        return None;
    }
    let slot = {
        let mut cache = CACHE.lock().unwrap();
        let entry = cache
            .iter()
            .position(|(key, _)| key == bytes)
            .map(|i| cache.remove(i))
            .unwrap_or_else(|| (bytes.clone(), Arc::default()));
        let slot = entry.1.clone();
        cache.push(entry);
        let mut size = cache.iter().map(|(key, _)| key.len()).sum::<usize>();
        while cache.len() > 32 || size > LIMIT {
            size -= cache.remove(0).0.len();
        }
        slot
    };
    slot.get_or_init(|| parse(bytes).map(Arc::new)).clone()
}

fn word(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn fixed(bytes: &[u8], at: usize) -> Option<f64> {
    Some(f64::from(i32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?)) / 65536.)
}

fn parse(bytes: &[u8]) -> Option<Profile> {
    let bytes = bytes.get(..word(bytes, 0)?)?;
    if bytes.get(16..24)? != b"RGB XYZ " || bytes.get(36..40)? != b"acsp" {
        return None;
    }
    let count = word(bytes, 128)?;
    let table = bytes.get(132..)?.get(..count.checked_mul(12)?)?;
    let tag = |key: &[u8; 4]| {
        let entry = table.as_chunks::<12>().0.iter().find(|e| &e[..4] == key)?;
        bytes.get(word(entry, 4)?..)?.get(..word(entry, 8)?)
    };
    let column = |key| {
        let xyz = tag(key)?;
        if xyz.get(..4)? != b"XYZ " {
            return None;
        }
        Some([fixed(xyz, 8)?, fixed(xyz, 12)?, fixed(xyz, 16)?])
    };
    let cols = [column(b"rXYZ")?, column(b"gXYZ")?, column(b"bXYZ")?];
    let xyz = [0, 1, 2].map(|i| cols.map(|col| col[i]));
    math::inverse(&xyz)?;
    let ap0 = Chromaticities::ACES_AP0;
    let adapt = Adaptation::Bradford.matrix(white::D50, ap0.white);
    let matrix = Affine::from_mat3(math::mul(&ap0.xyz_to_rgb(), &math::mul(&adapt, &xyz)));
    let mut lut = Lut1d::identity(2048);
    let mut identity = true;
    for (c, key) in [b"rTRC", b"gTRC", b"bTRC"].into_iter().enumerate() {
        let curve = curve(tag(key)?)?;
        for entry in &mut lut.entries {
            let x = entry[c];
            let y = curve(f64::from(x)) as f32;
            if !y.is_finite() {
                return None;
            }
            identity &= (x - y).abs() < 1e-6;
            entry[c] = y;
        }
    }
    // Standard profiles keep their exact analytical curves. In particular,
    // a tagged sRGB picture in an sRGB project needs no GPU conversion.
    use crate::builtin;
    let standard = [builtin::SRGB, builtin::ADOBE_RGB, builtin::DISPLAY_P3]
        .into_iter()
        .find(|space| {
            let gamut = space.gamut().unwrap();
            let cat = Adaptation::Bradford.matrix(gamut.white, white::D50);
            let reference = math::mul(&cat, &gamut.rgb_to_xyz());
            let transfer = space.transfer().unwrap();
            reference
                .iter()
                .flatten()
                .zip(xyz.iter().flatten())
                .all(|(a, b)| (a - b).abs() < 0.001)
                && lut.entries.iter().enumerate().all(|(i, rgb)| {
                    let y = transfer.decode(i as f64 / (lut.entries.len() - 1) as f64);
                    rgb.iter().all(|&c| (f64::from(c) - y).abs() < 0.5 / 255.)
                })
        });
    let keep_curve = standard.is_none() && !identity;
    Some(Profile {
        standard,
        matrix,
        curve: keep_curve.then(|| Arc::new(lut)),
    })
}

type Curve<'a> = Box<dyn Fn(f64) -> f64 + 'a>;

fn curve(bytes: &[u8]) -> Option<Curve<'_>> {
    match bytes.get(..4)? {
        b"curv" => {
            let len = word(bytes, 8)?;
            let table = bytes.get(12..)?.get(..len.checked_mul(2)?)?;
            let value =
                move |i: usize| f64::from(u16::from_be_bytes([table[2 * i], table[2 * i + 1]]));
            match len {
                0 => Some(Box::new(|x| x)),
                1 => power(value(0) / 256.),
                _ => Some(Box::new(move |x| {
                    let at = x * (len - 1) as f64;
                    let i = at as usize;
                    let left = value(i);
                    (left + (value((i + 1).min(len - 1)) - left) * at.fract()) / 65535.
                })),
            }
        }
        b"para" => {
            let kind = u16::from_be_bytes(bytes.get(8..10)?.try_into().ok()?);
            let n = *[1, 3, 4, 5, 7].get(usize::from(kind))?;
            let mut params = [0.; 7];
            for (i, p) in params[..n].iter_mut().enumerate() {
                *p = fixed(bytes, 12 + i * 4)?;
            }
            let [g, a, b, c, d, e, f] = params;
            if kind == 0 {
                return power(g);
            }
            if g <= 0. || a <= 0. {
                return None;
            }
            // Types 1 and 2 have a constant toe. Type 2 adds the same
            // offset on both sides. Types 3 and 4 have a linear toe.
            let (slope, split, hi, lo) = if kind <= 2 {
                (0., -b / a, c, c)
            } else {
                (c, d, e, f)
            };
            Some(Box::new(move |x| {
                if x < split {
                    slope * x + lo
                } else {
                    (a * x + b).max(0.).powf(g) + hi
                }
            }))
        }
        _ => None,
    }
}

fn power(g: f64) -> Option<Curve<'static>> {
    if g <= 0. {
        return None;
    }
    Some(Box::new(move |x| x.powf(g)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parametric_toes_and_sample_tables_are_bounded() {
        for (kind, expected) in [
            (0u16, 0.0625),
            (1, 0.),
            (2, 0.125),
            (3, 0.03125),
            (4, 0.53125),
        ] {
            let mut bytes = b"para\0\0\0\0".to_vec();
            bytes.extend(kind.to_be_bytes());
            bytes.extend([0; 2]);
            for value in [2., 1., -0.5, 0.125, 0.5, 0.25, 0.5] {
                bytes.extend(((value * 65536.) as i32).to_be_bytes());
            }
            let f = curve(&bytes).unwrap();
            assert!((f(0.25) - expected).abs() < 1e-6);
            assert!((f(1.) - [1., 0.25, 0.375, 0.25, 0.5][kind as usize]).abs() < 1e-6);
        }
        assert!(curve(b"curv\0\0\0\0\xff\xff\xff\xff").is_none());
        let table = curve(b"curv\0\0\0\0\0\0\0\x02\0\0\xff\xff").unwrap();
        assert_eq!(table(0.5), 0.5);
        assert_eq!(table(1.), 1.);
    }
}
