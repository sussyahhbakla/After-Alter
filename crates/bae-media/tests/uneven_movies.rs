//! Movies whose pictures are not evenly spaced (recorded screens, telephones): each picture belongs
//! to the frame it is nearest to, a frame with none shows the one before, one with several the last
//! of them, whichever way the decoder got there. Each picture says which one it is
//! (`fixtures/generate_uneven.py`).
#![cfg(any(windows, target_os = "macos", feature = "movie-tests"))]

use bae_media::{
    CpuFrame, FrameRate, FrameRequest, MediaError, MediaFormats, MediaSource, OpenOptions,
};
use std::path::{Path, PathBuf};

/// The files and when their pictures come, in 90000ths of a second.
fn movies() -> Vec<(PathBuf, Vec<i64>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/uneven");
    let times = std::fs::read_to_string(folder.join("times.txt")).unwrap();
    let movie = |line: &str| {
        let mut words = line.split_whitespace();
        let file = folder.join(words.next().unwrap());
        (file, words.map(|time| time.parse().unwrap()).collect())
    };
    times.lines().map(movie).collect()
}

/// Which picture `frame` is.
fn number(frame: &CpuFrame) -> i64 {
    let light = |bit: u32, y| frame.pixel_f32(frame.width * (2 * bit + 1) / 16, y)[1] > 0.5;
    let (top, bottom) = (frame.height / 4, frame.height * 3 / 4);
    (0..8).fold(0, |number, bit| {
        assert_ne!(light(bit, top), light(bit, bottom), "field {bit}");
        number * 2 + i64::from(light(bit, top))
    })
}

/// The picture to show at frame `index`.
fn due(times: &[i64], rate: FrameRate, index: i64) -> i64 {
    let (count, second) = (i64::from(rate.num), 90_000 * i64::from(rate.den));
    let frame = |at: i64| (2 * at * count + second).div_euclid(2 * second);
    let shown = times.iter().filter(|at| frame(**at) <= index).count();
    (shown as i64 - 1).max(0)
}

/// Asks `source` for the frames `asked`, and says of those that are wrong the first ones and
/// how many there are.
fn wrong(source: &mut dyn MediaSource, times: &[i64], asked: &[i64]) -> Option<String> {
    let rate = source.info().video.as_ref().unwrap().frame_rate.unwrap();
    let mut wrong = Vec::new();
    for &index in asked {
        let due = due(times, rate, index);
        // (Of two that come at one time Media Foundation gives the second a time of its own.)
        let right = |shown: i64| times.get(shown as usize) == Some(&times[due as usize]);
        match source.decode_cpu(&FrameRequest::new(index)) {
            Ok(frame) if right(number(&frame)) => {}
            Ok(frame) => wrong.push(format!("{index}: {} for {due}", number(&frame))),
            Err(error) => wrong.push(format!("{index}: none for {due} ({error})")),
        }
    }
    let last = wrong.last()?.clone();
    let first = wrong[..wrong.len().min(4)].join(", ");
    Some(format!(
        "{} of {} are wrong: {first} ... {last}",
        wrong.len(),
        asked.len()
    ))
}

fn every_way(formats: &MediaFormats) {
    let mut found = Vec::new();
    for (path, times) in movies() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let open = || match formats.open(&path, &OpenOptions::default()) {
            Ok(source) => Some(source),
            Err(MediaError::Unsupported(reason)) => {
                eprintln!("SKIP {name}: {reason}");
                None
            }
            Err(error) => panic!("{name}: {error}"),
        };
        let Some(mut source) = open() else { continue };
        let video = source.info().video.clone().unwrap();
        let count = video.frame_count.unwrap() as i64;
        println!(
            "{name}: {} pictures, {count} frames at {:?}",
            times.len(),
            video.frame_rate
        );
        let on: Vec<i64> = (0..count).collect();
        let back: Vec<i64> = (0..count).rev().collect();
        // Far and near, forth and back, some twice.
        let mut at = 1_u64;
        let jumps: Vec<i64> = (0..200)
            .map(|_| {
                at = at
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ((at >> 33) as i64) % count
            })
            .collect();
        // Played from each jump on for a while.
        let runs = jumps
            .iter()
            .step_by(8)
            .flat_map(|&from| from..(from + 12).min(count));
        for (way, asked) in [
            ("from the start", on),
            ("jumps", jumps.clone()),
            ("runs", runs.collect()),
            ("backwards", back),
        ] {
            if let Some(what) = wrong(source.as_mut(), &times, &asked) {
                found.push(format!("{name}, {way}: {what}"));
            }
        }
    }
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

/// The system's own decoder.
#[test]
#[cfg_attr(target_os = "macos", ignore = "not looked at on a Mac yet")]
fn each_frame_shows_its_picture_or_the_one_before() {
    every_way(&MediaFormats::builtin());
}

/// The decoder component, also of files the system reads.
#[test]
#[ignore = "needs the decoder component in a BAE_HOME of its own"]
fn the_decoder_component_does_the_same() {
    assert!(bae_media::component::installed());
    let all = MediaFormats::builtin();
    let only = all.iter().filter(|format| format.id() == "ffmpeg");
    every_way(&MediaFormats::from_formats(only.cloned()));
}
