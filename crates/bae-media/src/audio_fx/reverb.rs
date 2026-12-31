use super::Processor;

/// A ring with a positive length. Reverb Time in AE is fixed for the layer.
#[derive(Default)]
struct Line {
    data: Vec<f32>,
    pos: usize,
}

impl Line {
    fn new(frames: usize) -> Self {
        Self {
            data: vec![0.; frames.max(1)],
            pos: 0,
        }
    }

    fn clear(&mut self) {
        self.data.fill(0.);
        self.pos = 0;
    }

    #[inline]
    fn tap(&mut self) -> &mut f32 {
        let i = self.pos;
        self.pos = if i + 1 == self.data.len() { 0 } else { i + 1 };
        &mut self.data[i]
    }

    /// (z^-N - g) / (1 - g z^-N). At unit gain this is just a sign change.
    #[inline]
    fn scatter(&mut self, input: f32, gain: f32) -> f32 {
        let slot = self.tap();
        let out = *slot - gain * input;
        *slot = input + gain * out;
        out
    }
}

#[derive(Default)]
struct Tail {
    first: Line,
    a: [Line; 3],
    second: Line,
    b: [Line; 2],
    damped: f32,
}

impl Tail {
    fn new(time: usize, right: bool) -> Self {
        // Distances are differences of two truncated tap positions. Rounding
        // the lengths independently moves early returns by a sample or two.
        let (a, b) = if right {
            ([(3, 21), (79, 98), (40, 61)], [(19, 41), (67, 92)])
        } else {
            ([(6, 17), (80, 96), (37, 65)], [(14, 47), (63, 96)])
        };
        let span = |n: usize, (start, end): (usize, usize)| n * end / 100 - n * start / 100;
        let a = a.map(|pair| span(time, pair));
        let first = time - a.iter().sum::<usize>();
        let longer = time * 174 / 100;
        let b = b.map(|pair| span(longer, pair));
        let second = longer.saturating_sub(1 + b.iter().sum::<usize>());
        Self {
            first: Line::new(first),
            a: a.map(Line::new),
            second: Line::new(second),
            b: b.map(Line::new),
            damped: 0.,
        }
    }

    fn clear(&mut self) {
        self.first.clear();
        self.second.clear();
        for line in self.a.iter_mut().chain(&mut self.b) {
            line.clear();
        }
        self.damped = 0.;
    }

    #[inline]
    fn process(&mut self, input: f32, d: f32, decay: f32, low: f32) -> f32 {
        // Each section adds its output back to the direct signal. Only the
        // change in the filtered second return is fed back to that section.
        let first = self.first.tap();
        let x = self.a[0].scatter(*first, d);
        let x = self.a[1].scatter(x, d * 0.25);
        let echo = self.a[2].scatter(x, d * 0.5);
        *first = input + decay * echo;
        let mid = input + echo;
        let second = self.second.tap();
        let x = self.b[0].scatter(*second, d);
        let x = self.b[1].scatter(x, d * 0.5);
        let delta = low * (-x - self.damped);
        self.damped += delta;
        // Full feedback with a bright high-frequency input can exceed
        // unity loop gain. Bound the return outside the audible range.
        *second = (mid + decay * delta).clamp(-64., 64.);
        mid + self.damped
    }
}

#[derive(Default)]
pub(super) struct Main {
    early: [Line; 3],
    tail: [Tail; 2],
    previous: f32,
    low: f32,
}

impl Processor for Main {
    fn prepare(&mut self, rate: u32, p: &[f64], _: u32) {
        let time = (p[0].clamp(0., 5000.) * f64::from(rate) / 1000.).ceil() as usize;
        self.early = [32, 64, 86].map(|n| Line::new(2 * (n * time / 100).max(1)));
        self.tail = [Tail::new(time, false), Tail::new(time, true)];
        self.previous = 0.;
        self.update(p, rate);
    }

    fn clear_history(&mut self) -> bool {
        for line in &mut self.early {
            line.clear();
        }
        for tail in &mut self.tail {
            tail.clear();
        }
        self.previous = 0.;
        true
    }

    fn update(&mut self, p: &[f64], _: u32) {
        // The one-pole filter is down 3 dB at Brightness times Nyquist.
        let x = 1. - (std::f64::consts::PI * p[3] * 0.01).cos();
        self.low = ((x * (x + 2.)).sqrt() - x) as f32;
    }

    fn apply(&mut self, frame: [f32; 2], p: &[f64], _: u32) -> [f32; 2] {
        let d = (p[1] * 0.01) as f32;
        let decay = (p[2] * 0.01) as f32;
        let dry = (p[4] * 0.01) as f32;
        let wet = (p[5] * 0.01) as f32;
        let mut output = frame;
        for (sample, tail) in output.iter_mut().zip(&mut self.tail) {
            // The input filter runs across interleaved samples. Reflections
            // have whole-frame delays and the late returns are independent.
            self.previous += self.low * (*sample - self.previous);
            let early = self.early[0].scatter(self.previous, d)
                + 0.5 * self.early[1].scatter(self.previous, d)
                + 0.25 * self.early[2].scatter(self.previous, d);
            *sample = *sample * dry + tail.process(early, d, decay, self.low) * wet;
        }
        output
    }
}

#[test]
fn stereo_impulse_has_a_decaying_diffuse_tail() {
    let mut fx = Main::default();
    let p = [100., 75., 25., 10., 0., 100.];
    fx.prepare(48000, &p, 0);
    let impulse = |fx: &mut Main| {
        (0..24000)
            .map(|i| fx.apply(if i == 0 { [0.5, 0.] } else { [0.; 2] }, &p, 48000))
            .collect::<Vec<_>>()
    };
    let y = impulse(&mut fx);
    // The dry mix is zero. Early taps share the filter and later ones
    // separate into two different sets of diffusion delays.
    for (i, c, v) in [
        (0, 0, -0.175698),
        (0, 1, -0.128658),
        (1536, 0, 0.058566),
        (2016, 1, 0.006785),
        (2160, 0, 0.009265),
        (2839, 0, 0.01323),
        (4425, 1, 0.009693),
    ] {
        assert!((y[i][c] - v).abs() < 0.000002, "{i} {c}: {:?}", y[i]);
    }
    let energy = |samples: &[[f32; 2]]| samples.as_flattened().iter().map(|x| x * x).sum::<f32>();
    assert!(energy(&y[16000..]) < energy(&y[..8000]));
    assert!(fx.clear_history());
    assert_eq!(y, impulse(&mut fx));
}

#[test]
fn fractional_time_uses_whole_sample_tap_positions() {
    let mut fx = Main::default();
    let p = [100.03, 75., 25., 10., 0., 100.];
    fx.prepare(48000, &p, 0);
    let indices: Vec<_> = (0..2700)
        .filter(|&i| {
            let v = fx.apply(if i == 0 { [0.5, 0.] } else { [0.; 2] }, &p, 48000);
            v[0].abs() > 1e-4
        })
        .collect();
    for n in [1536, 2161, 2689] {
        assert!(indices.contains(&n) && !indices.contains(&(n - 1)));
    }
}
