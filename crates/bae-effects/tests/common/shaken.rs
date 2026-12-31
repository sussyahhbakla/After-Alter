//! A clip of a made-up scene, filmed by a camera that is jolted: what Camera-Shake Deblur is
//! tried on. The same frame of a camera that was not is known.

#![allow(dead_code)]

use bae_render::IRect;

use super::Pixels;

/// The power that takes the pictures' values to light (that of a project without a working
/// space): a shutter adds up light.
const GAMMA: f32 = 2.4;
/// Texels of the scene a pixel of the camera.
const DENSE: f64 = 2.;
/// Around the frame there is so much of the scene, in pixels.
const MARGIN: i32 = 100;

/// Where the camera looks: moved by so many pixels, turned (radians), nearer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    pub at: [f64; 2],
    pub turned: f64,
    pub nearer: f64,
}

impl Camera {
    pub fn at(x: f64, y: f64) -> Self {
        Self {
            at: [x, y],
            ..Self::default()
        }
    }

    /// On the way from this one to `to`.
    fn towards(self, to: Self, part: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * part;
        Self {
            at: [mix(self.at[0], to.at[0]), mix(self.at[1], to.at[1])],
            turned: mix(self.turned, to.turned),
            nearer: mix(self.nearer, to.nearer),
        }
    }
}

fn hash(x: i64, y: i64, seed: i64) -> f32 {
    let mut h = (x.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ y.wrapping_mul(0x09E3_779B_97F4_A7C1))
        .wrapping_add(seed.wrapping_mul(0x5851_F42D_4C95_7F2D)) as u64;
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Something to film: patches, bars and spots of all sizes on an uneven ground, so that every
/// direction has edges everywhere.
pub struct Scene {
    size: [i32; 2],
    texels: Vec<[f32; 3]>,
}

impl Scene {
    pub fn new([w, h]: [u32; 2]) -> Self {
        let size = [w, h].map(|n| ((n as i32 + 2 * MARGIN) as f64 * DENSE) as i32);
        let drawn: Vec<_> = (0..size[1])
            .flat_map(|y| (0..size[0]).map(move |x| Self::color(x, y)))
            .collect();
        // A lens is no sharper than that.
        let at = |x: i32, y: i32| {
            drawn[(y.clamp(0, size[1] - 1) * size[0] + x.clamp(0, size[0] - 1)) as usize]
        };
        let texels = (0..size[1])
            .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
            .map(|(x, y)| {
                let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                std::array::from_fn(|k| four.iter().map(|c| c[k]).sum::<f32>() / 4.)
            })
            .collect();
        Self { size, texels }
    }

    fn color(x: i32, y: i32) -> [f32; 3] {
        let noise = |cell: i32, seed: i64| {
            let (i, j) = (x.div_euclid(cell), y.div_euclid(cell));
            let f = |v: i32| v.rem_euclid(cell) as f32 / cell as f32;
            let (u, v) = (f(x), f(y));
            let at = |a, b| hash(i64::from(i + a), i64::from(j + b), seed);
            let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
            mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
        };
        let mut c: [f32; 3] = std::array::from_fn(|k| {
            let k = k as i64;
            0.12 + 0.45 * noise(150, k) + 0.12 * noise(23, 7 + k) + 0.12 * noise(6, 20)
        });
        // Patches in cells, the smaller ones over the larger.
        for (cell, seed) in [(170, 31), (90, 32), (46, 33), (22, 34)] {
            let (i, j) = (x.div_euclid(cell), y.div_euclid(cell));
            let at = |n: i64| hash(i64::from(i), i64::from(j), 100 * seed + n);
            if at(0) > 0.55 {
                continue;
            }
            let [u, v] = [x.rem_euclid(cell), y.rem_euclid(cell)].map(|v| v as f32 / cell as f32);
            let [l, t] = [0.05 + 0.4 * at(1), 0.05 + 0.4 * at(2)];
            let [r, b] = [l + 0.2 + 0.3 * at(3), t + 0.2 + 0.3 * at(4)];
            let inside = if at(5) < 0.6 {
                u > l && u < r && v > t && v < b
            } else {
                let [p, q] = [(u - (l + r) / 2.) / (r - l), (v - (t + b) / 2.) / (b - t)];
                p * p + q * q < 0.25
            };
            // Some have bars.
            let bar = at(6) < 0.4 && (u * at(7) + v * at(8)) * 9. % 1. < 0.4;
            if inside && !bar {
                c = std::array::from_fn(|k| 0.04 + 0.9 * at(10 + k as i64));
            }
        }
        c
    }

    /// The scene at a place, in pixels of an unmoved camera.
    fn seen(&self, x: f64, y: f64) -> [f32; 3] {
        let place = |v: f64, n: i32| {
            let v = ((v + f64::from(MARGIN)) * DENSE - 0.5).clamp(0., f64::from(n) - 1.001);
            (v as usize, (v - v.floor()) as f32)
        };
        let ((i, u), (j, v)) = (place(x, self.size[0]), place(y, self.size[1]));
        let row = self.size[0] as usize;
        let [a, b] = [
            &self.texels[j * row + i..],
            &self.texels[(j + 1) * row + i..],
        ];
        std::array::from_fn(|k| {
            let top = a[0][k] + (a[1][k] - a[0][k]) * u;
            let bottom = b[0][k] + (b[1][k] - b[0][k]) * u;
            top + (bottom - top) * v
        })
    }

    /// A frame of `size` taken while the camera goes from one place to another. `object`:
    /// what is in front of the scene and goes on its own: the picture of a pixel from its
    /// place in the scene, if it is there, by how far the shutter has gone (0 to 1).
    pub fn shot(
        &self,
        [w, h]: [u32; 2],
        [from, to]: [Camera; 2],
        object: impl Fn(f64, f64, f64) -> Option<[f32; 3]>,
    ) -> Pixels {
        let far = (to.at[0] - from.at[0]).hypot(to.at[1] - from.at[1])
            + ((to.turned - from.turned).abs() + (to.nearer - from.nearer).abs()) * f64::from(w);
        // Every half a pixel or so.
        let n = (2. * far).ceil().clamp(1., 64.) as usize;
        let mut sum = vec![[0f32; 3]; (w * h) as usize];
        for i in 0..n {
            let gone = (i as f64 + 0.5) / n as f64;
            let camera = from.towards(to, gone);
            let (sin, cos) = camera.turned.sin_cos();
            let zoom = 1. / (1. + camera.nearer);
            let middle = [f64::from(w) / 2., f64::from(h) / 2.];
            for (at, sum) in sum.iter_mut().enumerate() {
                let x = f64::from(at as u32 % w) + 0.5 - middle[0];
                let y = f64::from(at as u32 / w) + 0.5 - middle[1];
                let u = (cos * x - sin * y) * zoom + middle[0] + camera.at[0];
                let v = (sin * x + cos * y) * zoom + middle[1] + camera.at[1];
                let c = object(u, v, gone).unwrap_or_else(|| self.seen(u, v));
                for k in 0..3 {
                    sum[k] += if n == 1 { c[k] } else { c[k].powf(GAMMA) };
                }
            }
        }
        let light = |v: f32| match n {
            1 => v,
            _ => (v / n as f32).powf(1. / GAMMA),
        };
        Pixels {
            rect: IRect::from_size(w, h),
            data: (sum.iter())
                .map(|c| [light(c[0]), light(c[1]), light(c[2]), 1.])
                .collect(),
        }
    }
}

/// A frame taken from `at` as it would look from `to`: the best a neighbour can do for a frame.
pub fn brought(p: &Pixels, at: Camera, to: Camera) -> Pixels {
    let middle = p.rect.size().map(|n| f64::from(n) / 2.);
    let cubic = |f: f64| {
        let f = f as f32;
        [
            0.5 * f * (-1. + f * (2. - f)),
            0.5 * (2. + f * f * (3. * f - 5.)),
            0.5 * f * (1. + f * (4. - 3. * f)),
            0.5 * f * f * (f - 1.),
        ]
    };
    Pixels::new(p.rect, |x, y| {
        let c = [
            f64::from(x) + 0.5 - middle[0],
            f64::from(y) + 0.5 - middle[1],
        ];
        let ((sin, cos), near) = (to.turned.sin_cos(), 1. / (1. + to.nearer));
        let c = [
            (cos * c[0] - sin * c[1]) * near + to.at[0] - at.at[0],
            (sin * c[0] + cos * c[1]) * near + to.at[1] - at.at[1],
        ];
        let ((sin, cos), near) = (at.turned.sin_cos(), 1. + at.nearer);
        let u = (cos * c[0] + sin * c[1]) * near + middle[0] - 0.5;
        let v = (cos * c[1] - sin * c[0]) * near + middle[1] - 0.5;
        let (wx, wy) = (cubic(u - u.floor()), cubic(v - v.floor()));
        let mut sum = [0.; 4];
        for i in 0..16 {
            let (dx, dy) = (i % 4, i / 4);
            let q = p.get_clamped(u.floor() as i32 + dx - 1, v.floor() as i32 + dy - 1);
            let w = wx[dx as usize] * wy[dy as usize];
            for k in 0..4 {
                sum[k] += w * q[k];
            }
        }
        sum
    })
}

/// How far two pictures are apart: the root of the mean square over their colours and alpha,
/// `edge` pixels at the rim left out.
pub fn apart(a: &Pixels, b: &Pixels, edge: i32) -> f32 {
    let r = a.rect.inflate(-edge);
    let mut sum = 0f64;
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            let (a, b) = (a.get(x, y), b.get(x, y));
            sum += (0..4).map(|k| f64::from(a[k] - b[k]).powi(2)).sum::<f64>();
        }
    }
    (sum / (4 * r.area()) as f64).sqrt() as f32
}

/// Mean light of a picture, `edge` pixels at the rim left out.
pub fn light(a: &Pixels, edge: i32) -> f32 {
    let r = a.rect.inflate(-edge);
    let all = (r.y0..r.y1).flat_map(|y| (r.x0..r.x1).map(move |x| (x, y)));
    let sum: f32 = all.map(|(x, y)| a.get(x, y)[1].max(0.).powf(GAMMA)).sum();
    sum / r.area() as f32
}
