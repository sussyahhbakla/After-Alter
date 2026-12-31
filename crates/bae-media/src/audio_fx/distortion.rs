use super::Processor;

// Lambert's continued fraction for atan(t)/t, through 11^2:
// 1 / (1 + t^2 / (3 + 4t^2 / (5 + ...))). Expand once at compile
// time so the two channels can evaluate the polynomials in parallel.
const fn atan_ratio() -> ([f64; 7], [f64; 7]) {
    let mut top = [0.; 7];
    let mut bottom = [0.; 7];
    top[0] = 1.;
    bottom[0] = 23.;
    let mut n = 11;
    while n > 0 {
        let mut next = [0.; 7];
        let mut k = 0;
        while k < 7 {
            next[k] = (2 * n - 1) as f64 * bottom[k];
            if k > 0 {
                next[k] += (n * n) as f64 * top[k - 1];
            }
            k += 1;
        }
        top = bottom;
        bottom = next;
        n -= 1;
    }
    (top, bottom)
}

fn soft_clip(x: f64) -> f64 {
    if x == 0. {
        return x;
    }
    // Subtract pi/4 to bound the argument by one even at maximum drive.
    // The normalized error at either endpoint is below 6e-10.
    let t = (x.abs() - 1.) / (x.abs() + 1.);
    let v = t * t;
    const RATIO: ([f64; 7], [f64; 7]) = atan_ratio();
    let poly = |c: [f64; 7]| {
        let v2 = v * v;
        let v4 = v2 * v2;
        (c[0] + c[1] * v) + (c[2] + c[3] * v) * v2 + ((c[4] + c[5] * v) + c[6] * v2) * v4
    };
    (0.5 + std::f64::consts::FRAC_2_PI * t * poly(RATIO.0) / poly(RATIO.1)).copysign(x)
}

#[derive(Default)]
pub(super) struct Distortion {
    remaining: u32,
    held: [f32; 2],
    drive: f64,
    wet: f64,
    volume: f64,
    scale: f64,
    step: f64,
    hold: u32,
}
impl Processor for Distortion {
    fn update(&mut self, p: &[f64], _: u32) {
        self.drive = p[1] * p[2] * 0.01;
        self.wet = p[3] * 0.01;
        self.volume = p[4] * 0.033;
        self.scale = p[5].clamp(1., 24.).exp2();
        self.step = self.scale.recip();
        self.hold = p[6].ceil().clamp(1., 48.) as u32;
    }
    fn apply(&mut self, frame: [f32; 2], p: &[f64], _: u32) -> [f32; 2] {
        if self.remaining > 0 {
            self.remaining -= 1;
            return self.held;
        }
        use std::f64::consts::PI;
        self.remaining = self.hold - 1;
        if frame == [0.; 2] {
            self.held = frame;
            return frame;
        }
        self.held = frame.map(|sample| {
            let dry = f64::from(sample);
            let x = dry * self.drive;
            let shaped = match p[7] as u32 {
                1 => soft_clip(x),
                2 => x,
                3 => x.tanh(),
                4 => x.sin(),
                5 => (1.5 * x).tanh() + 0.2 * (1.5 * PI * x).sin(),
                _ => {
                    x.signum() * (1. - (-2. * x.abs()).exp())
                        + 0.15 * (6. * PI * x).sin()
                        + 0.3 * (4. * PI * x).sin()
                }
            };
            let out = (dry + (shaped.clamp(-1., 1.) - dry) * self.wet) * self.volume;
            // Each bit doubles the number of steps per half-wave. Negative samples
            // also use the lower boundary of their interval.
            ((out * self.scale).floor() * self.step) as f32
        });
        self.held
    }
}

#[test]
fn bitcrusher_holds_the_quantized_stereo_sample() {
    let mut fx = Distortion::default();
    let parameters = [0., 0., 100., 0., 1. / 0.033, 3., 3., 1.];
    fx.update(&parameters, 48000);
    assert_eq!(fx.apply([0.33, -0.6], &parameters, 48000), [0.25, -0.625]);
    for _ in 0..2 {
        assert_eq!(fx.apply([0.9; 2], &parameters, 48000), [0.25, -0.625]);
    }
    assert_eq!(fx.apply([0.9; 2], &parameters, 48000), [0.875; 2]);
}

#[test]
fn soft_clip_tracks_atan_across_the_drive_range() {
    for n in -32768..=32768 {
        let x = f64::from(n) / 64.;
        let expected = std::f64::consts::FRAC_2_PI * x.atan();
        assert!((soft_clip(x) - expected).abs() < 6e-10);
    }
    assert_eq!(soft_clip(0.), 0.);
}
