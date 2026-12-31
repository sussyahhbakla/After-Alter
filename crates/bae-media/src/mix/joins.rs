//! What is read of a file in parts is one sound: an export mixes each second with files
//! opened for it, the preview a few milliseconds at a time. MP3 used to be 47 samples early
//! from its beginning to the first jump, with a click there.

use std::path::{Path, PathBuf};

use super::AudioMix;

const RATE: u32 = 48_000;
const PITCH: f64 = 700.0;

/// Of 700 Hz for 2.4 s: as WAV, made here, and compressed, of
/// `tests/fixtures/generate_sound.py`.
fn sines(dir: &Path) -> Vec<PathBuf> {
    let made = [22_050_u32, 44_100, 96_000].map(|rate| {
        let path = dir.join(format!("sine-{rate}.wav"));
        let mut wav = crate::wav::WavWriter::create(&path, rate).unwrap();
        let step = std::f64::consts::TAU * PITCH / f64::from(rate);
        let samples: Vec<[f32; 2]> = (0..rate * 12 / 5)
            .map(|i| [(0.25 * (f64::from(i) * step).sin()) as f32; 2])
            .collect();
        wav.write(&samples).unwrap();
        wav.finish().unwrap();
        path
    });
    let sound = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sound");
    let mut compressed = vec![
        "sine-22050.mp3",
        "sine-44100.mp3",
        "sine-22050.m4a",
        "sine-44100.m4a",
    ];
    // (More than an MP4's field for the rate holds: the system's decoder reads it.)
    if cfg!(any(
        windows,
        target_vendor = "apple",
        feature = "movie-tests"
    )) {
        compressed.push("sine-96000.m4a");
    }
    let compressed = compressed.iter().map(|name| sound.join(name));
    made.into_iter().chain(compressed).collect()
}

/// The place where `sound` is least a sine of [`PITCH`], and by how much of its height: of
/// three samples in a row the one in the middle tells the sum of the others.
fn worst(sound: &[f32]) -> (usize, f64) {
    let twice = 2.0 * (std::f64::consts::TAU * PITCH / f64::from(RATE)).cos();
    // (Not where it begins and ends: a filter reaches over that, and AAC fades in.)
    let inside = 4_000..RATE as usize * 23 / 10;
    let off = inside.map(|i| {
        let [a, b, c] = [sound[i - 1], sound[i], sound[i + 1]].map(f64::from);
        (i, (a + c - twice * b).abs() / 0.25)
    });
    off.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
}

#[test]
fn parts_of_a_sound_join() {
    let dir = tempfile::tempdir().unwrap();
    for path in sines(dir.path()) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mix = || AudioMix::of_file(path.clone());
        let render = |of: &mut AudioMix, at: usize, part: &mut [[f32; 2]]| {
            of.render(at as i64, RATE, part).unwrap();
        };
        let mut exported = vec![[0.0; 2]; RATE as usize * 12 / 5];
        let mut played = exported.clone();
        for (i, second) in exported.chunks_mut(RATE as usize).enumerate() {
            render(&mut mix(), i * RATE as usize, second);
        }
        let mut plays = mix();
        plays.prepare(RATE);
        for (i, block) in played.chunks_mut(480).enumerate() {
            render(&mut plays, i * 480, block);
        }
        for (how, sound) in [("exported", exported), ("played", played)] {
            let left: Vec<f32> = sound.iter().map(|s| s[0]).collect();
            let loudest = left.iter().fold(0.0_f32, |most, s| most.max(s.abs()));
            assert!((0.2..0.3).contains(&loudest), "{name} {how}: {loudest}");
            let (at, off) = worst(&left);
            println!("{name} {how}: {off:.4} at {at}");
            assert!(off < 0.02, "{name} {how}: {off} at sample {at}");
        }
    }
}
