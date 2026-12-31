//! What BAE does on graphics cards that are not there. `tools/linux/pretend_card` shows Mesa's
//! drawing with the processor as a card of a maker, with that one's kinds of memory, and with
//! other programs that have some of it. A process has one Vulkan, so each card is tried in one of
//! its own: this program again, with one of the tests marked `ignore`.
//!
//! Without a C compiler, Vulkan's headers or lavapipe nothing is tested.
#![cfg(target_os = "linux")]

use std::process::Command;
use std::sync::OnceLock;

use bae_gpu::{BufferInit as _, testing::shared_context, wgpu};

const WITH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tools/linux/pretend_card/with.sh"
);

/// Set where a test runs with a card.
const HERE: &str = "BAE_TEST_PRETENDED_CARD";

/// `program` on a computer with `card`.
fn with(card: &str, settings: &[(&str, &str)], program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut command = Command::new(WITH);
    command.arg(card).arg(program);
    command.env("CARGO_TARGET_DIR", env!("CARGO_TARGET_TMPDIR"));
    command.env(HERE, card).envs(settings.iter().copied());
    command
}

/// Whether there can be such a card here.
fn can() -> bool {
    static CAN: OnceLock<bool> = OnceLock::new();
    *CAN.get_or_init(|| {
        let built = with("software", &[], "true").output();
        let built = built.is_ok_and(|built| built.status.success());
        if !built {
            eprintln!("skipping: {WITH} cannot be built here");
        }
        built
    })
}

/// Runs `test` on each of `cards`, which have the `settings` beside them.
fn on(cards: &[(&str, &[(&str, &str)])], test: &str) {
    if !can() {
        return;
    }
    let this = std::env::current_exe().unwrap();
    for (card, settings) in cards {
        let mut command = with(card, settings, &this);
        let done = command.args(["--exact", test, "--ignored", "--nocapture"]);
        let done = done.output().unwrap();
        assert!(
            done.status.success(),
            "{test} on {card} with {settings:?}: {}\n{}{}",
            done.status,
            String::from_utf8_lossy(&done.stdout),
            String::from_utf8_lossy(&done.stderr),
        );
    }
}

/// Without Resizable BAR the processor sees 256 MB of a card, and other programs have some of
/// that. BAE took it to be all there is: "out of memory", and the end of the program, with
/// gigabytes free on the card and in the computer.
#[test]
fn a_window_others_have_ends_nothing() {
    let others = |mib| [("PRETEND_BAR_OTHERS_MB", mib)];
    on(
        &[
            ("nvidia", &others("190")),
            ("nvidia", &others("256")),
            ("amd", &others("200")),
            ("amd", &others("256")),
            ("intel", &others("240")),
        ],
        "everything_is_made_and_written",
    );
}

/// Nor is a picture too large that is larger than the window. (A small one here: as large a
/// picture takes seconds.)
#[test]
fn a_picture_may_be_larger_than_the_window() {
    let window = [("PRETEND_BAR_MB", "32")];
    on(
        &[("nvidia", &window), ("amd", &window), ("intel", &window)],
        "everything_is_made_and_written",
    );
}

#[test]
fn other_cards_are_as_they_were() {
    on(
        &[
            ("nvidia-rebar", &[]),
            ("amd-rebar", &[]),
            ("intel-rebar", &[]),
            ("integrated", &[]),
            ("apu", &[]),
            ("software", &[]),
            ("nvidia", &[("PRETEND_NO_BUDGET", "1")]),
        ],
        "everything_is_made_and_written",
    );
}

/// What a window needs, and a picture that goes to the card and comes back.
#[test]
#[ignore = "another test starts it with a card"]
fn everything_is_made_and_written() {
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let Some(gpu) = shared_context() else { return };
    let (device, queue) = (gpu.device(), gpu.queue());
    let _uniforms = device.buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("uniforms"),
        contents: &[1; 256],
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let vertices = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("vertices"),
        size: 1 << 20,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    // (egui ends the program where it gets nothing here.)
    let size = wgpu::BufferSize::new(1 << 20).unwrap();
    queue
        .write_buffer_with(&vertices, 0, size)
        .expect("memory to write vertices into")
        .copy_from_slice(&vec![3; 1 << 20]);

    let size = wgpu::Extent3d {
        width: 4096,
        height: 2304,
        depth_or_array_layers: 1,
    };
    let row = 4 * size.width;
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row),
        rows_per_image: None,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Uint,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let bytes = u64::from(row) * u64::from(size.height);
    // One half as decoders bring it, the other as egui brings its own.
    let picture: Vec<u8> = (0..bytes / 4)
        .flat_map(|i| (i as u32).wrapping_mul(2_654_435_761).to_le_bytes())
        .collect();
    let upload = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("upload"),
        size: bytes,
        usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    (upload.slice(..).get_mapped_range_mut())
        .expect("memory to write the picture into")
        .copy_from_slice(&picture);
    upload.unmap();
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("read"),
        size: bytes,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let half = wgpu::Extent3d {
        height: size.height / 2,
        ..size
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_texture(
        wgpu::TexelCopyBufferInfo {
            buffer: &upload,
            layout,
        },
        texture.as_image_copy(),
        size,
    );
    queue.submit([encoder.finish()]);
    let below = wgpu::TexelCopyTextureInfo {
        origin: wgpu::Origin3d {
            x: 0,
            y: half.height,
            z: 0,
        },
        ..texture.as_image_copy()
    };
    queue.write_texture(below, &picture[..picture.len() / 2], layout, half);
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &read,
            layout,
        },
        size,
    );
    queue.submit([encoder.finish()]);
    (read.slice(..)).map_async(wgpu::MapMode::Read, |mapped| mapped.unwrap());
    gpu.wait_idle().unwrap();
    let back = read.slice(..).get_mapped_range().unwrap();
    let (above, below) = back.split_at(back.len() / 2);
    let first = &picture[..picture.len() / 2];
    assert!(above == first && below == first, "another picture");
    assert!(!gpu.is_lost());
    assert_eq!(gpu.uncaptured_error_count(), 0);
}
