use super::{Processor, filter::LowPass};
use std::f64::consts::{PI, TAU};

fn band_gain(boost: f64) -> f64 {
    (boost / 50.).exp2()
}

// The frequency control spans 49% of the sample rate. Bandwidth is
// independent of the center frequency and spans a half turn.
fn tuning(hz: f64, width: f64, rate: u32) -> (f64, f64) {
    let center = PI * (hz / (0.49 * f64::from(rate))).clamp(0., 1.);
    (center.cos(), (PI * width.clamp(0.1, 99.) / 200.).tan())
}

/// Magnitude in dB of one parametric EQ band at the requested frequency.
pub fn eq_band_response_db(hz: f64, center: f64, width: f64, boost: f64, rate: u32) -> f64 {
    let (c, t) = tuning(center, width, rate);
    let (sin, cos) = (TAU * hz / f64::from(rate)).sin_cos();
    let real = (cos - c).powi(2);
    let imag = (t * sin).powi(2);
    if real + imag == 0. {
        return 0.;
    }
    10. * ((real + band_gain(boost).powi(2) * imag) / (real + imag)).log10()
}
#[derive(Default)]
struct Band {
    b: f64,
    a1: f64,
    a2: f64,
    gain: f64,
    x1: [f64; 2],
    x2: [f64; 2],
    y1: [f64; 2],
    y2: [f64; 2],
}
impl Band {
    fn tune(&mut self, hz: f64, width: f64, boost: f64, rate: u32) {
        let (c, t) = tuning(hz, width, rate);
        self.b = t / (1. + t);
        self.a1 = 2. * (1. - self.b) * c;
        self.a2 = 2. * self.b - 1.;
        self.gain = band_gain(boost) - 1.;
    }
    fn equalize(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let x = frame.map(f64::from);
        let pass = std::array::from_fn(|ch| {
            self.b * (x[ch] - self.x2[ch]) + self.a1 * self.y1[ch] + self.a2 * self.y2[ch]
        });
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = pass;
        std::array::from_fn(|ch| (x[ch] + pass[ch] * self.gain) as f32)
    }
}
#[derive(Default)]
pub(super) struct Main([Band; 3]);
impl Processor for Main {
    fn update(&mut self, p: &[f64], rate: u32) {
        for (band, v) in self.0.iter_mut().zip(p[1..].as_chunks::<4>().0) {
            if v[0] >= 0.5 {
                band.tune(v[1], v[2], v[3], rate);
            }
        }
    }
    fn apply(&mut self, mut frame: [f32; 2], p: &[f64], _: u32) -> [f32; 2] {
        for (band, v) in self.0.iter_mut().zip(p[1..].as_chunks::<4>().0) {
            if v[0] >= 0.5 {
                frame = band.equalize(frame);
            }
        }
        frame
    }
}
/// Parallel shelves with linear gain controls.
#[derive(Default)]
pub(super) struct Shelves {
    low: LowPass,
    high: LowPass,
}
impl Processor for Shelves {
    fn update(&mut self, _: &[f64], rate: u32) {
        self.low.tune(500., rate);
        self.high.tune(1000., rate);
    }
    fn apply(&mut self, frame: [f32; 2], p: &[f64], _: u32) -> [f32; 2] {
        let low = self.low.process(frame);
        let high = self.high.process(frame);
        std::array::from_fn(|ch| {
            frame[ch]
                + low[ch] * (p[0] * 0.01) as f32
                + (frame[ch] - high[ch]) * (p[1] * 0.01) as f32
        })
    }
}
#[test]
fn displayed_band_response_matches_filtered_audio() {
    for (hz, boost) in [(1000.0, 50.0), (3000.0, -50.0)] {
        let mut band = Band::default();
        band.tune(1000., 20., boost, 48000);
        let mut energy = 0.0;
        for i in 0..9600 {
            let input = (std::f64::consts::TAU * hz * f64::from(i) / 48_000.0).sin() as f32;
            let output = band.equalize([input; 2])[0];
            if i >= 4800 {
                energy += f64::from(output).powi(2);
            }
        }
        let measured_db = 10.0 * (energy / 2400.0).log10();
        assert!((measured_db - eq_band_response_db(hz, 1000.0, 20.0, boost, 48_000)).abs() < 0.001);
    }
}

#[test]
fn bass_and_treble_shelve_the_low_and_high_ends() {
    let gain = |boosts: [f64; 2], hz: f64| {
        let mut shelves = Shelves::default();
        shelves.update(&boosts, 48000);
        let mut peak = 0.0_f32;
        for i in 0..48_000 {
            let input = (std::f64::consts::TAU * hz * f64::from(i) / 48_000.0).sin() as f32;
            let out = shelves.apply([input; 2], &boosts, 48_000)[0];
            if i >= 24_000 {
                peak = peak.max(out.abs());
            }
        }
        f64::from(peak)
    };
    let boost = 1.5;
    assert!(
        (gain([50.0, 0.0], 30.0) / boost - 1.0).abs() < 0.05,
        "bass shelf"
    );
    assert!(
        (gain([50.0, 0.0], 3000.0) - 1.0).abs() < 0.02,
        "mids untouched"
    );
    assert!(
        (gain([0.0, 50.0], 18_000.0) / boost - 1.0).abs() < 0.08,
        "treble shelf"
    );
}
