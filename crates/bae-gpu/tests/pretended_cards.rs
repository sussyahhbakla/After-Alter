//! What BAE does on graphics cards that are not there. `tools/linux/pretend_card` shows Mesa's
//! drawing with the processor as a card of a maker, with that one's kinds of memory, and with
//! other programs that have some of it. A process has one Vulkan, so each card is tried in one of
//! its own: this program again, with one of the tests marked `ignore`.
//!
//! Without a C compiler, Vulkan's headers or lavapipe nothing is tested.
#![cfg(target_os = "linux")]

use std::process::Command;
use std::sync::OnceLock;

use bae_gpu::{
    BufferInit as _, GpuContext, GpuContextDescriptor, SurfaceOptions, WindowSurface, level,
    testing::shared_context, wgpu,
};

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
    // (The tests may have been asked to draw with the processor.)
    command.env_remove("BAE_GPU_ADAPTER");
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
    for (card, settings) in cards.iter().filter(|_| can()) {
        said(card, settings, test);
    }
}

/// Runs `test` on `card`: what it says.
fn said(card: &str, settings: &[(&str, &str)], test: &str) -> String {
    let mut command = with(card, settings, std::env::current_exe().unwrap());
    let done = command.args(["--exact", test, "--ignored", "--nocapture"]);
    let done = done.output().unwrap();
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    assert!(
        done.status.success(),
        "{test} on {card} with {settings:?}: {}\n{said}{}",
        done.status,
        String::from_utf8_lossy(&done.stderr),
    );
    said
}

/// `bytes` of memory that only the GPU uses, or what stands for it where there is none.
fn made(gpu: &bae_gpu::GpuContext, bytes: u64) -> wgpu::Texture {
    gpu.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("made"),
        size: wgpu::Extent3d {
            width: 4096,
            height: (bytes / (4 * 4096)) as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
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

/// BAE knows how much memory a card has, whatever its driver calls it, and goes by it.
#[test]
fn a_card_says_how_much_memory_it_has() {
    if !can() {
        return;
    }
    let says = |card, settings: &[(&str, &str)]| {
        let said = said(card, settings, "what_there_is_of_memory");
        let line = said.lines().find_map(|line| line.split_once("memory: "));
        line.expect("a line with it").1.to_owned()
    };
    for (size, level) in [("2048", "low"), ("8192", "high"), ("24576", "ultra")] {
        for card in ["nvidia", "nvidia-rebar", "amd", "amd-rebar", "intel"] {
            let says = says(card, &[("PRETEND_VRAM_MB", size)]);
            assert_eq!(says, format!("{size} MiB, Card, {level}"), "{card}");
        }
    }
    // As little as is asked for, not more.
    let small = says("nvidia", &[("BAE_GPU_MEMORY", "2007")]);
    assert_eq!(small, "8192 MiB, Card, low");
    let large = says("nvidia", &[("BAE_GPU_MEMORY", "99999")]);
    assert_eq!(large, "8192 MiB, Card, high");
    // Nor is the computer's memory a card's.
    for (card, kind) in [("integrated", "Integrated"), ("apu", "Integrated")] {
        assert!(says(card, &[]).contains(kind), "{card}");
    }
    assert!(says("software", &[]).contains("Software"));
}

#[test]
#[ignore = "another test starts it with a card"]
fn what_there_is_of_memory() {
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let Some(gpu) = shared_context() else { return };
    let before = bae_gpu::card_memory().expect("the driver says it");
    let own = matches!(level::machine().unwrap().kind, level::Kind::Card(_));
    let kind = match level::machine().unwrap().kind {
        level::Kind::Card(_) => "Card".to_owned(),
        kind => format!("{kind:?}"),
    };
    println!(
        "memory: {} MiB, {kind}, {}",
        before.total >> 20,
        level::automatic().key()
    );
    // What is made is in use, and what others have is not to be had. (It is larger than what
    // is asked for at a time, or it finds room in what BAE has.)
    const MADE: u64 = 256 << 20;
    let _picture = made(&gpu, MADE);
    let after = bae_gpu::card_memory().unwrap();
    assert!(after.used >= before.used + MADE, "{before:?} {after:?}");
    assert!(after.used <= before.used + 2 * MADE, "{before:?} {after:?}");
    assert!(after.budget >= after.used, "{after:?}");
    if own {
        assert_eq!(after.budget, after.total, "nobody else has any");
    }
    assert_eq!(gpu.uncaptured_error_count(), 0);
}

/// Other programs can have all of a card. AMD's and Intel's drivers make room, NVIDIA's refuses:
/// a picture that has none fails, and BAE goes on. Or it is in the computer's memory, where that
/// helps out ([`bae_gpu::LEND_ENV`]).
#[test]
fn a_card_others_have_all_of_ends_nothing() {
    let nvidia = [
        ("PRETEND_VRAM_OTHERS_MB", "8192"),
        ("PRETEND_BAR_OTHERS_MB", "256"),
    ];
    let whole = [("PRETEND_VRAM_OTHERS_MB", "8192")];
    let part = [
        ("PRETEND_VRAM_OTHERS_MB", "7936"),
        ("PRETEND_BAR_OTHERS_MB", "256"),
    ];
    let cards: [(&str, &[(&str, &str)]); 5] = [
        ("amd", &part),
        ("amd-rebar", &whole),
        ("intel", &part),
        ("nvidia", &nvidia),
        ("nvidia-rebar", &whole),
    ];
    on(&cards[..3], "everything_is_made_and_written");
    on(&cards, "what_has_no_room_goes_elsewhere_or_fails");
    for (card, settings) in cards {
        let lends = [settings, &[(bae_gpu::LEND_ENV, "1")]].concat();
        on(&[(card, &lends)], "everything_is_made_and_written");
        on(
            &[(card, &lends)],
            "what_has_no_room_goes_elsewhere_or_fails",
        );
    }
}

#[test]
#[ignore = "another test starts it with a full card"]
fn what_has_no_room_goes_elsewhere_or_fails() {
    let Ok(card) = std::env::var(HERE) else {
        return;
    };
    let Some(gpu) = shared_context() else { return };
    const MADE: u64 = 64 << 20;
    let (refuses, lends) = (card.starts_with("nvidia"), bae_gpu::lends());
    assert_eq!(lends, std::env::var_os(bae_gpu::LEND_ENV).is_some());
    // (The context has made a few things, small ones, which are there without being lent.)
    let before = bae_gpu::in_computers_memory();
    bae_gpu::made_in_computers_memory();
    let first = made(&gpu, MADE);
    assert_eq!(bae_gpu::made_in_computers_memory(), refuses && lends);
    let lent = bae_gpu::in_computers_memory() - before;
    assert_eq!(lent >= MADE, refuses && lends, "{lent}");
    let mut failed = u64::from(refuses && !lends);
    assert_eq!(bae_gpu::out_of_memory_errors(), failed);
    // Who has another way does not want it there.
    let only = bae_gpu::OnlyOnTheCard::begin();
    let second = made(&gpu, MADE);
    failed += u64::from(refuses);
    assert_eq!(bae_gpu::out_of_memory_errors(), failed);
    drop((only, first, second));
    gpu.wait_idle().unwrap();
    assert_eq!(bae_gpu::in_computers_memory(), before);
    // Nor is there anything where nothing is lent.
    bae_gpu::lend(0);
    let _third = made(&gpu, MADE);
    failed += u64::from(refuses);
    assert_eq!(bae_gpu::out_of_memory_errors(), failed);
    // What a window is drawn with is there all the same. (egui ends the program otherwise.)
    let vertices = gpu.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("vertices"),
        size: 1 << 20,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let size = wgpu::BufferSize::new(1 << 20).unwrap();
    let written = gpu.queue().write_buffer_with(&vertices, 0, size);
    assert!(written.is_some());
    drop(written);
    gpu.queue().submit([]);
    gpu.wait_idle().unwrap();
    assert!(!gpu.is_lost());
    assert_eq!(bae_gpu::out_of_memory_errors(), failed);
}

/// A driver that was reset, or a card that stopped: what is asked of the device from then on
/// fails. wgpu ended the program for the first question how far the work is.
#[test]
fn a_card_that_goes_ends_nothing() {
    let file = file_that_takes_it_away("asked");
    let lose = [("PRETEND_LOSE", &*file)];
    on(
        &[("nvidia", &lose), ("amd-rebar", &lose)],
        "another_device_comes_after_the_lost_one",
    );
}

fn file_that_takes_it_away(from: &str) -> String {
    let process = std::process::id();
    format!("{}/lose-{from}-{process}", env!("CARGO_TARGET_TMPDIR"))
}

/// The card goes while threads write pictures, as those that read movies do beside the window:
/// all of them get out. (In wgpu two waited for each other, and the window stood still.)
#[test]
fn threads_that_write_get_out_of_a_lost_device() {
    let file = file_that_takes_it_away("written");
    let lose = [("PRETEND_LOSE", &*file)];
    on(&[("nvidia", &lose)], "several_threads_write_when_it_goes");
}

#[test]
#[ignore = "another test starts it with a card that goes"]
fn several_threads_write_when_it_goes() {
    use std::time::Duration;
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let go = std::env::var_os("PRETEND_LOSE").expect("the file that takes it away");
    let Some(mut gpu) = shared_context() else {
        return;
    };
    // (Who waits for threads that wait for each other never says that they do.)
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(60));
        eprintln!("the threads wait for each other");
        std::process::exit(9);
    });
    let size = wgpu::Extent3d {
        width: 1024,
        height: 1024,
        depth_or_array_layers: 1,
    };
    let pixels = vec![7; 4 << 20];
    for _ in 0..4 {
        // The thread that lets go of all there is on the device takes a while for so many.
        let small = wgpu::BufferDescriptor {
            label: Some("small"),
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        };
        let _kept: Vec<_> = (0..2000)
            .map(|_| gpu.device().create_buffer(&small))
            .collect();
        std::thread::scope(|threads| {
            // One of them writes at any time, and the others wait for it.
            for _ in 0..3 {
                threads.spawn(|| {
                    let picture = gpu.device().create_texture(&wgpu::TextureDescriptor {
                        label: Some("picture"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    let layout = wgpu::TexelCopyBufferLayout {
                        bytes_per_row: Some(4 * size.width),
                        ..Default::default()
                    };
                    while !gpu.is_lost() {
                        let to = picture.as_image_copy();
                        gpu.queue().write_texture(to, &pixels, layout, size);
                    }
                });
            }
            threads.spawn(|| {
                while !gpu.is_lost() {
                    gpu.queue().submit([]);
                    _ = gpu.wait_idle();
                }
            });
            std::thread::sleep(Duration::from_millis(50));
            std::fs::write(&go, "").unwrap();
        });
        gpu = gpu.recreate().expect("the card is there again");
    }
    assert_eq!(gpu.uncaptured_error_count(), 0);
}

#[test]
#[ignore = "another test starts it with a card that goes"]
fn another_device_comes_after_the_lost_one() {
    use std::sync::mpsc;
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let go = std::env::var_os("PRETEND_LOSE").expect("the file that takes it away");
    let Some(mut gpu) = shared_context() else {
        return;
    };
    for asks in ["before a frame", "whether all is done", "for a picture"] {
        let buffer = |usage| {
            gpu.device().create_buffer(&wgpu::BufferDescriptor {
                label: Some("numbers"),
                size: 4096,
                usage,
                mapped_at_creation: false,
            })
        };
        let from = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC);
        let read = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
        gpu.queue().write_buffer(&from, 0, &[7; 4096]);
        let mut encoder = gpu.device().create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&from, 0, &read, 0, 4096);
        let submission = gpu.queue().submit([encoder.finish()]);
        let (send, told) = mpsc::channel();
        let done = send.clone();
        (gpu.queue()).on_submitted_work_done(move || done.send("done").unwrap());
        read.slice(..).map_async(wgpu::MapMode::Read, move |read| {
            send.send(if read.is_ok() { "read" } else { "nothing" })
                .unwrap();
        });

        std::fs::write(&go, "").unwrap();
        match asks {
            "before a frame" => assert!(gpu.notice_loss()),
            "whether all is done" => _ = gpu.wait_idle(),
            _ => _ = gpu.wait_for(submission, || false),
        }
        assert!(gpu.is_lost(), "{asks}");
        // Whoever waits is told, and gets no picture that never came.
        let mut told: Vec<&str> = told.iter().collect();
        told.sort_unstable();
        assert_eq!(told, ["done", "nothing"], "{asks}");
        let picture = made(&gpu, 1 << 20);
        let read = bae_gpu::transfer::read_texture(&gpu, &picture);
        let lost = matches!(read, Err(bae_gpu::GpuError::DeviceLost(_)));
        assert!(lost, "{asks}: {:?}", read.map(|_| "a picture"));

        // A frame that is being drawn goes on, to nowhere. (egui ends the program where it gets
        // nothing here.)
        let vertices = gpu.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("vertices"),
            size: 4096,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        for buffer in [&from, &vertices] {
            let size = wgpu::BufferSize::new(4096).unwrap();
            let view = gpu.queue().write_buffer_with(buffer, 0, size);
            view.expect("somewhere to write")
                .copy_from_slice(&[1; 4096]);
        }
        gpu.queue().submit([]);
        gpu.poll();

        gpu = gpu.recreate().expect("the card is there again");
        assert!(!gpu.notice_loss());
        gpu.wait_idle().unwrap();
        assert_eq!(gpu.uncaptured_error_count(), 0);
    }
}

/// Which call says that the card is gone (`PRETEND_LOSE`).
const SAYS_IT: &str = "BAE_TEST_LOST_AT";

/// The card goes while a window is drawn. Every driver says so in another call, and in each of
/// them BAE has something else of the window's in its hands. wgpu ended the program where it was
/// the submission: the picture that was fetched for it kept what goes back with the window.
#[test]
fn a_card_that_goes_while_a_window_is_drawn_ends_nothing() {
    let file = file_that_takes_it_away("drawn");
    for at in ["acquire", "submit", "present", "swapchain"] {
        let settings = [
            ("PRETEND_LOSE", &*file),
            (SAYS_IT, at),
            ("PRETEND_NO_SCREEN", "1"),
        ];
        on(&[("nvidia", &settings)], "the_window_is_drawn_again");
    }
}

/// A window without a screen: with `PRETEND_NO_SCREEN` nobody asks what is behind its handles.
struct Window;

impl wgpu::rwh::HasWindowHandle for Window {
    fn window_handle(&self) -> Result<wgpu::rwh::WindowHandle<'_>, wgpu::rwh::HandleError> {
        let window = wgpu::rwh::XcbWindowHandle::new(std::num::NonZeroU32::MIN);
        // SAFETY: see above.
        Ok(unsafe { wgpu::rwh::WindowHandle::borrow_raw(window.into()) })
    }
}

impl wgpu::rwh::HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<wgpu::rwh::DisplayHandle<'_>, wgpu::rwh::HandleError> {
        let server = wgpu::rwh::XcbDisplayHandle::new(Some(std::ptr::NonNull::dangling()), 0);
        // SAFETY: see above.
        Ok(unsafe { wgpu::rwh::DisplayHandle::borrow_raw(server.into()) })
    }
}

/// Draws the window as the program does. Whether it got a picture to draw on.
fn draw(gpu: &GpuContext, window: &mut WindowSurface) -> bool {
    let Ok(Some(frame)) = window.acquire() else {
        return false;
    };
    let mut encoder = gpu.device().create_command_encoder(&Default::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: frame.view(),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations::default(),
        })],
        ..Default::default()
    }));
    gpu.queue().submit([encoder.finish()]);
    frame.present();
    true
}

#[test]
#[ignore = "another test starts it with a card that goes"]
fn the_window_is_drawn_again() {
    if std::env::var_os(HERE).is_none() {
        return;
    }
    let go = std::env::var_os("PRETEND_LOSE").expect("the file that takes it away");
    let at = std::env::var(SAYS_IT).expect("where it says so");
    // Somebody still has the lost device when there is a new one, but the window is free: it
    // has one swapchain at a time.
    let mut lost = Vec::new();
    for _ in 0..3 {
        let (gpu, surface) =
            GpuContext::new_with_surface(GpuContextDescriptor::default().with_env(), Window)
                .expect("the card is there");
        let options = SurfaceOptions::default();
        let mut window = WindowSurface::new(&gpu, surface, 640, 360, options).unwrap();
        for _ in 0..4 {
            assert!(draw(&gpu, &mut window), "{:?}", gpu.lost_info());
        }
        assert_eq!(gpu.uncaptured_error_count(), 0);

        std::fs::write(&go, &at).unwrap();
        if at == "swapchain" {
            window.resize(720, 405);
        }
        draw(&gpu, &mut window);
        assert!(gpu.is_lost());
        // (Nobody asked the device for anything since.)
        drop(window);
        lost.push(gpu);
    }
}
