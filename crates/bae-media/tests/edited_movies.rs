//! Movies whose edit lists say when picture and sound begin: a click stays with the picture it was
//! made with, also in what is cut out without encoding again. Each picture says which one it is, and
//! with every tenth comes a click (`fixtures/generate_uneven.py`).
#![cfg(any(windows, target_os = "macos", feature = "movie-tests"))]

use std::path::{Path, PathBuf};

use bae_media::{
    AudioSource, CpuFrame, FileAudio, FrameRate, FrameRequest, MediaError, MediaFormats,
    OpenOptions, Time, TimeRange, TrimMode, TrimRequest, VideoCodec,
};

const RATE: FrameRate = FrameRate::FPS_25;
/// Of the sound, for each picture.
const SAMPLES: usize = 48_000 / 25;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Which picture `frame` is.
fn number(frame: &CpuFrame) -> i64 {
    (0..8).fold(0, |number, bit| {
        let x = frame.width * (2 * bit + 1) / 16;
        number * 2 + i64::from(frame.pixel_f32(x, frame.height / 4)[1] > 0.5)
    })
}

/// The pictures of `path` in turn; `None` where the system has no decoder for them.
fn pictures(path: &Path) -> Option<Vec<i64>> {
    let mut source = match MediaFormats::builtin().open(path, &OpenOptions::default()) {
        Ok(source) => source,
        Err(MediaError::Unsupported(reason)) => {
            eprintln!("SKIP {}: {reason}", path.display());
            return None;
        }
        Err(error) => panic!("{}: {error}", path.display()),
    };
    let count = source.info().video.as_ref().unwrap().frame_count.unwrap();
    let picture = |index| number(&source.decode_cpu(&FrameRequest::new(index)).unwrap());
    Some((0..count as i64).map(picture).collect())
}

/// The samples at which the clicks of `path` begin.
fn clicks(path: &Path) -> Vec<usize> {
    let mut sound = FileAudio::open(path).unwrap();
    let sound = sound.read(0, 5 * 48_000).unwrap();
    assert_eq!(sound.sample_rate, 48_000);
    let loud = |sample: &&[f32]| sample[0].abs() > 0.3;
    let mut found: Vec<usize> = Vec::new();
    for (at, _) in (sound
        .samples
        .chunks_exact(usize::from(sound.channels))
        .enumerate())
    .filter(|(_, sample)| loud(sample))
    {
        if found.last().is_none_or(|last| at > last + SAMPLES) {
            found.push(at);
        }
    }
    found
}

/// That frame `k` of `path` is picture `first + k`, and each click from frame `heard` on comes with
/// a tenth picture.
fn check(path: &Path, first: i64, count: usize, heard: usize, wrong: &mut Vec<String>) {
    let name = path.file_name().unwrap().to_string_lossy();
    let Some(shown) = pictures(path) else { return };
    let due: Vec<i64> = (first..).take(count).collect();
    if shown != due {
        wrong.push(format!("{name}: {shown:?}, not from {first} on, {count}"));
    }
    // (The last packet of copied sound can have the start of what comes after the end.)
    let whole = heard * SAMPLES..shown.len() * SAMPLES - 480;
    let mut clicks = clicks(path);
    clicks.retain(|at| whole.contains(at));
    // By the pictures that are shown, not by those that should be.
    let with = (shown.iter().enumerate()).filter(|(_, number)| *number % 10 == 0);
    let with = with.map(|(frame, _)| frame * SAMPLES);
    let with: Vec<usize> = with.filter(|at| whole.contains(at)).collect();
    // (AAC spreads each a little.)
    let near = |(a, b): (&usize, &usize)| a.abs_diff(*b) < 480;
    println!("new pictures| {name}: {clicks:?}, {with:?}");
    if clicks.len() != with.len() || !clicks.iter().zip(&with).all(near) {
        wrong.push(format!(
            "{name}: clicks at {clicks:?}, pictures at {with:?}"
        ));
    }
}

#[test]
fn a_click_stays_with_its_picture() {
    let dir = tempfile::tempdir().unwrap();
    let mut wrong = Vec::new();
    check(&fixture("clicks.mp4"), 0, 100, 0, &mut wrong);
    check(&fixture("clicks-cut.mp4"), 25, 75, 0, &mut wrong);
    for (name, before, from, to) in [
        ("clicks.mp4", 0, 0, 20),
        ("clicks.mp4", 0, 33, 58),
        ("clicks.mp4", 0, 85, 100),
        ("clicks-cut.mp4", 25, 20, 41),
    ] {
        let source = fixture(name);
        let opened = MediaFormats::builtin().open(&source, &OpenOptions::default());
        let info = match opened {
            Ok(source) => source.info().clone(),
            Err(MediaError::Unsupported(_)) => continue,
            Err(error) => panic!("{name}: {error}"),
        };
        for mode in [TrimMode::Passthrough, TrimMode::Reencode] {
            let request = TrimRequest {
                source: source.clone(),
                output: dir.path().join(format!("{from}-{mode:?}-{name}")),
                range: TimeRange::new(RATE.frame_to_time(from), RATE.frame_to_time(to)),
                handles: Time::ZERO,
                mode,
                reencode_codec: Some(VideoCodec::H264),
            };
            let trimmers = bae_media::builtin_trimmers();
            let trimmer = trimmers.iter().find(|t| t.supports(&info)).unwrap();
            let cut = trimmer.trim(&request).unwrap();
            assert_eq!(cut.passthrough, mode == TrimMode::Passthrough);
            let (first, count) = (before + cut.first_frame, cut.frame_count as usize);
            // (AAC needs the packet before the first one: Windows has none at the start of a file
            // it wrote, and gives none of a copied one.)
            check(&request.output, first, count, 1, &mut wrong);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Of movies as other programs write them: without edits, where the first picture comes as late as
/// the others are reordered; whose edits begin within a group; whose groups begin with pictures that
/// need the group before. What cannot be copied is encoded again.
#[cfg(target_os = "linux")]
#[test]
fn a_part_has_the_pictures_it_was_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    let make = |name: &str, options: &[&str]| {
        let path = dir.path().join(name);
        let named = std::env::var_os("BAE_FFMPEG").filter(|v| !v.is_empty());
        let mut command = std::process::Command::new(named.unwrap_or_else(|| "ffmpeg".into()));
        command
            .args(["-nostdin", "-v", "error", "-i"])
            .arg(fixture("clicks.mp4"));
        let done = command.arg("-an").args(options).arg(&path).status();
        assert!(done.unwrap().success());
        path
    };
    let plain = make("plain.mp4", &["-c", "copy", "-use_editlist", "0"]);
    let groups = "keyint=10:min-keyint=10:scenecut=0:bframes=3:b-adapt=0:open-gop=1";
    let open = make("open.mp4", &["-c:v", "libx264", "-x264-params", groups]);
    let cut = fixture("clicks-cut.mp4");
    for (source, before, from, to, copied) in [
        (&plain, 0, 0, 20, Some(0)),
        (&plain, 0, 33, 58, Some(30)),
        (&cut, 25, 0, 20, None),
        (&cut, 25, 7, 20, Some(5)),
        (&open, 0, 33, 58, None),
        (&open, 0, 0, 15, None),
    ] {
        let name = source.file_name().unwrap().to_string_lossy();
        assert!(
            pictures(source).unwrap().into_iter().eq(before..100),
            "{name}"
        );
        let info = MediaFormats::builtin().open(source, &OpenOptions::default());
        let info = info.unwrap().info().clone();
        let trimmers = bae_media::builtin_trimmers();
        let trimmer = trimmers.iter().find(|t| t.supports(&info)).unwrap();
        let request = |mode| TrimRequest {
            source: source.clone(),
            output: dir.path().join(format!("{from}-{mode:?}-{name}")),
            range: TimeRange::new(RATE.frame_to_time(from), RATE.frame_to_time(to)),
            handles: Time::ZERO,
            mode,
            reencode_codec: None,
        };
        let part = request(TrimMode::PreferPassthrough);
        let done = trimmer.trim(&part).unwrap();
        let (first, end) = (done.first_frame, done.first_frame + done.frame_count as i64);
        assert_eq!(
            (done.passthrough, first),
            (copied.is_some(), copied.unwrap_or(from)),
            "{name}"
        );
        assert!(end >= to, "{name}: {end}");
        let shown = pictures(&part.output).unwrap();
        assert_eq!(
            shown,
            (before + first..before + end).collect::<Vec<_>>(),
            "{name} {from}"
        );
        let only = trimmer.trim(&request(TrimMode::Passthrough));
        assert_eq!(only.is_ok(), copied.is_some(), "{name} {from}: {only:?}");
    }
}
