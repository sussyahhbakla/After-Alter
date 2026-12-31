use super::Processor;

/// Bilinear one-pole split. The complementary high pass is input minus low.
#[derive(Default)]
pub(super) struct LowPass {
    gain: f64,
    state: [f64; 2],
}
impl LowPass {
    pub fn tune(&mut self, hz: f64, rate: u32) {
        let t = (std::f64::consts::PI * (hz / f64::from(rate)).clamp(0., 0.499)).tan();
        self.gain = t / (1. + t);
    }
    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|ch| {
            let v = (f64::from(input[ch]) - self.state[ch]) * self.gain;
            let low = self.state[ch] + v;
            self.state[ch] = low + v;
            low as f32
        })
    }
}
#[derive(Default)]
pub(super) struct Main(LowPass);
impl Processor for Main {
    fn update(&mut self, p: &[f64], rate: u32) {
        self.0.tune(p[1], rate);
    }
    fn apply(&mut self, frame: [f32; 2], p: &[f64], _: u32) -> [f32; 2] {
        let low = self.0.process(frame);
        std::array::from_fn(|ch| {
            let wet = if p[0] < 1.5 {
                frame[ch] - low[ch]
            } else {
                low[ch]
            };
            frame[ch] * (p[2] * 0.01) as f32 + wet * (p[3] * 0.01) as f32
        })
    }
}
#[test]
fn high_and_low_pass_separate_dc() {
    for (mode, expected) in [(1.0, 0.0), (2.0, 1.0)] {
        let mut filter = Main::default();
        filter.update(&[mode, 1000.0, 0.0, 100.0], 48000);
        let mut last = [0.0; 2];
        for _ in 0..1000 {
            last = filter.apply([1.0; 2], &[mode, 1000.0, 0.0, 100.0], 48000);
        }
        assert!((last[0] - expected).abs() < 1e-5);
    }
}
