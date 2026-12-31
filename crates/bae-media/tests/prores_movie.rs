//! ProRes movies of BAE's own encoder ([`bae_media::mov_animation`]), read again: on macOS by the
//! system's decoder, on Windows by BAE's. (Elsewhere the component reads ProRes.)
#![cfg(any(windows, target_vendor = "apple"))]

mod common;

use bae_media::export::{AudioEncodeSettings, EncoderFormat as _};
use bae_media::mov_animation::AnimationFormat;
use bae_media::{
    AlphaMode, AudioBuffer, AudioSource as _, ColorInfo, ColorPrimaries, CpuFrame, EncodeSettings,
    FileAudio, FrameRate, FrameRequest, MatrixCoefficients, MediaFormats, OpenOptions, PixelAspect,
    PixelFormat, ProResProfile, TransferFunction, VideoCodec,
};
use common::pattern::{code_pixel, frame_of};

const PROFILES: [(ProResProfile, &str); 6] = [
    (ProResProfile::Proxy, "prores422proxy"),
    (ProResProfile::Lt, "prores422lt"),
    (ProResProfile::Standard, "prores422"),
    (ProResProfile::Hq, "prores422hq"),
    (ProResProfile::P4444, "prores4444"),
    (ProResProfile::P4444Xq, "prores4444xq"),
];
const FRAMES: u32 = 7;

/// Frame `n` as bar code, 16 bit; with `clear` the alpha rises from the left to the right. (A
/// movie without alpha shows that over black: the bars on the left would not be seen.)
fn coded_frame(n: u32, [width, height]: [u32; 2], clear: bool) -> CpuFrame {
    let mut data = Vec::new();
    for _ in 0..height {
        for x in 0..width {
            let [r, g, b, _] = code_pixel(n, x, width).map(|v| u16::from(v) * 257);
            let alpha = match clear {
                true => (x * 65535 / width.max(2).saturating_sub(1)).min(65535) as u16,
                false => u16::MAX,
            };
            data.extend([r, g, b, alpha].into_iter().flat_map(u16::to_ne_bytes));
        }
    }
    CpuFrame {
        width,
        height,
        format: PixelFormat::Rgba16,
        data,
        alpha: AlphaMode::Straight,
        color: ColorInfo::srgb(),
        pixel_aspect: PixelAspect::SQUARE,
    }
}

#[test]
fn every_profile_is_read_with_its_alpha_tags_and_sound() {
    let dir = tempfile::tempdir().unwrap();
    // (Odd ones, too: the last macroblocks hang over.)
    for (size, rate) in [
        ([128, 64], FrameRate::FPS_25),
        ([131, 77], FrameRate::FPS_29_97),
    ] {
        for (profile, name) in PROFILES {
            let path = dir.path().join(format!("{name} {}.mov", size[0]));
            let [width, height] = size;
            let codec = VideoCodec::ProRes(profile);
            let mut settings = EncodeSettings::new(path.clone(), codec, width, height, rate);
            settings.color.primaries = ColorPrimaries::Bt2020;
            settings.color.transfer = TransferFunction::Pq;
            settings.color.matrix = MatrixCoefficients::Bt2020Ncl;
            let deep = profile.supports_alpha();
            if deep {
                settings = settings.with_alpha(AlphaMode::Straight);
            }
            let sound = AudioEncodeSettings {
                sample_rate: 48_000,
                channels: 2,
                codec: "pcm_s16le".into(),
            };
            settings.audio = Some(sound);
            let mut encoder = AnimationFormat.create(&settings).unwrap();
            for n in 0..FRAMES {
                encoder
                    .push_frame_owned(coded_frame(n, size, deep))
                    .unwrap();
            }
            let samples = (0..2 * 9600).map(|i| (i as f32 * 0.02).sin() * 0.5);
            let sound = AudioBuffer {
                sample_rate: 48_000,
                channels: 2,
                samples: samples.collect(),
            };
            encoder.push_audio(&sound).unwrap();
            let output = encoder.finish().unwrap();
            assert_eq!(output.frames, u64::from(FRAMES), "{name}");

            let mut movie = MediaFormats::builtin()
                .open(&path, &OpenOptions::default())
                .unwrap();
            let video = movie.info().video.clone().unwrap();
            assert_eq!(video.codec, name);
            assert_eq!([video.width, video.height], size, "{name}");
            assert_eq!(video.frame_rate, Some(rate), "{name}");
            assert_eq!(video.frame_count, Some(FRAMES.into()), "{name}");
            let color = &video.color;
            assert_eq!(color.primaries, ColorPrimaries::Bt2020, "{name}");
            assert_eq!(color.transfer, TransferFunction::Pq, "{name}");
            for n in [3, 0, 6, 1, 5] {
                let frame = movie.decode_cpu(&FrameRequest::new(n)).unwrap();
                let y = height / 2;
                let shown = frame_of(width, |x| {
                    let [r, g, b, _] = frame.pixel_f32(x, y);
                    [r, g, b, 1.0]
                });
                assert_eq!(i64::from(shown), n, "{name}");
                for x in (0..width).step_by(9) {
                    let (alpha, wanted) = (frame.pixel_f32(x, y)[3], x as f32 / (width - 1) as f32);
                    let wanted = if deep { wanted } else { 1.0 };
                    assert!((alpha - wanted).abs() < 1e-3, "{name} {x}: {alpha}");
                }
            }
            let mut sound = FileAudio::open(&path).unwrap();
            let heard = sound.read(0, 20_000).unwrap();
            assert_eq!((heard.sample_rate, heard.channels), (48_000, 2), "{name}");
            assert_eq!(heard.frames(), 9600, "{name}");
            let far = |(a, b): (&f32, f32)| (a - b).abs();
            let wanted = (0..2 * 9600).map(|i| (i as f32 * 0.02).sin() * 0.5);
            let most = heard
                .samples
                .iter()
                .zip(wanted)
                .map(far)
                .fold(0.0, f32::max);
            assert!(most < 1e-3, "{name}: {most}");
        }
    }
}

/// `cargo test --release -p bae-media --test prores_movie -- --ignored --nocapture`: writes 5 GB.
#[test]
#[ignore = "writes 5 GB"]
fn a_movie_of_more_than_4_gib() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("long.mov");
    let [width, height] = [7680, 4320];
    let codec = VideoCodec::ProRes(ProResProfile::P4444);
    let settings = EncodeSettings::new(path.clone(), codec, width, height, FrameRate::FPS_25)
        .with_alpha(AlphaMode::Straight);
    let mut encoder = AnimationFormat.create(&settings).unwrap();
    // Noise is what takes most; its alpha says which frame it is.
    let mut seed = 1_u64;
    let mut noise = coded_frame(0, [width, height], true);
    for value in noise.data.as_chunks_mut::<2>().0 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        *value = ((seed >> 40) as u16).to_ne_bytes();
    }
    let count = 48_u16;
    let began = std::time::Instant::now();
    for n in 0..count {
        let mut frame = noise.clone();
        frame.data[6..8].copy_from_slice(&(n * 1000).to_ne_bytes());
        encoder.push_frame_owned(frame).unwrap();
    }
    encoder.finish().unwrap();
    let size = std::fs::metadata(&path).unwrap().len();
    println!("{size} bytes in {:.1} s", began.elapsed().as_secs_f64());
    assert!(size > 4 << 30, "{size}");
    let mut movie = MediaFormats::builtin()
        .open(&path, &OpenOptions::default())
        .unwrap();
    for n in [0, count - 1, 5] {
        let frame = movie.decode_cpu(&FrameRequest::new(n.into())).unwrap();
        let alpha = frame.pixel_f32(0, 0)[3] * 65535.0;
        assert!((alpha - f32::from(n * 1000)).abs() < 16.0, "{n}: {alpha}");
    }
}

/// `BAE_PRORES_SPEED=<threads>`: frames a second of 4K.
#[test]
#[ignore = "measurement"]
fn how_fast() {
    let dir = tempfile::tempdir().unwrap();
    let size @ [width, height] = [3840, 2160];
    let mut frame = coded_frame(5, size, true);
    // Waves with some grain.
    let mut seed = 1_u64;
    for (i, pixel) in frame.data.as_chunks_mut::<8>().0.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % width) as f32, (i as u32 / width) as f32);
        for c in 0..3 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let wave = ((x * 0.011 + y * 0.007 + c as f32) * (1.0 + 0.3 * c as f32)).sin();
            let grain = (seed >> 40) as u16 as f32 / 65535.0 - 0.5;
            let value = ((0.5 + 0.4 * wave + 0.03 * grain) * 65535.0) as u16;
            pixel[2 * c..2 * c + 2].copy_from_slice(&value.to_ne_bytes());
        }
    }
    let threads = std::env::var("BAE_PRORES_SPEED").ok();
    for (profile, name) in PROFILES {
        let path = dir.path().join("fast.mov");
        let codec = VideoCodec::ProRes(profile);
        let mut settings = EncodeSettings::new(path, codec, width, height, FrameRate::FPS_25);
        settings.threads = threads.as_ref().and_then(|n| n.parse().ok());
        if profile.supports_alpha() {
            settings = settings.with_alpha(AlphaMode::Straight);
        }
        let mut encoder = AnimationFormat.create(&settings).unwrap();
        let began = std::time::Instant::now();
        for _ in 0..40 {
            encoder.push_frame(&frame).unwrap();
        }
        let stats = encoder.finish().unwrap().stats;
        let seconds = began.elapsed().as_secs_f64();
        println!(
            "{name}: {:.1} frames a second, {} at a time, {:.0} Mbit/s at 25",
            40.0 / seconds,
            stats.threads,
            stats.bytes as f64 * 8.0 * 25.0 / 40.0 / 1e6
        );
    }
}
