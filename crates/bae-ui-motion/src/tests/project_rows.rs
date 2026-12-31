//! The small pictures before the names in the Project panel.

use super::*;
use crate::thumbnails::Thumbnails;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A project with `count` pictures of `size` in `dir`.
pub(super) fn pictures(dir: &Path, count: usize, size: [u32; 2]) -> Harness {
    let first = dir.join("picture 0 of them.png");
    let mut file = png::Encoder::new(std::fs::File::create(&first).unwrap(), size[0], size[1]);
    file.set_color(png::ColorType::Rgb);
    let pixel = |i: u32| [(i % size[0] / 5) as u8, (i / size[0] / 3) as u8, 120];
    let pixels: Vec<u8> = (0..size[0] * size[1]).flat_map(pixel).collect();
    let mut file = file.write_header().unwrap();
    file.write_image_data(&pixels).unwrap();
    file.finish().unwrap();
    let files: Vec<_> = (0..count)
        .map(|i| {
            let path = dir.join(format!("picture {i} of them.png"));
            if i > 0 {
                std::fs::copy(&first, &path).unwrap();
            }
            json!({"path": path, "name": format!("picture {i}"), "attrs": {
                "width": {"type": "int", "value": size[0]},
                "height": {"type": "int", "value": size[1]},
                "has_audio": {"type": "bool", "value": false},
            }})
        })
        .collect();
    let mut h = Harness::new();
    h.resources.insert(Arc::new(Thumbnails::default()));
    h.run("item.import", json!({ "files": files }));
    h
}

/// Frames until every row that is seen has its picture.
fn settle(h: &Harness, panel: &mut ProjectPanel) {
    let mut patience = Patience::new(0);
    // (The files are looked for on a thread of its own first.)
    while panel.row_pictures.count() == 0 || panel.row_pictures.is_waiting() {
        h.frame("project", panel, Vec::new());
        patience.check(panel.row_pictures.count(), "the pictures of the rows");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Only the rows that are seen get one, the others when they come into sight; none is left of
/// a project that was closed.
#[test]
fn the_rows_that_are_seen_have_their_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let h = pictures(dir.path(), 90, [320, 180]);
    let mut panel = ProjectPanel::default();
    h.frame("project", &mut panel, Vec::new());
    assert_eq!(panel.row_pictures.count(), 0, "nothing is waited for");
    settle(&h, &mut panel);
    let seen = panel.row_pictures.count();
    assert!((10..60).contains(&seen), "{seen}");
    scroll(&h, &mut panel, -400.0);
    // (A turn of the wheel goes on for some frames.)
    for _ in 0..30 {
        h.frame("project", &mut panel, Vec::new());
    }
    settle(&h, &mut panel);
    let now = panel.row_pictures.count();
    assert!(now > seen && now < 90, "{seen}, then {now}");
    assert!(panel.row_pictures.bytes() <= 2 << 20);
    h.session().lock().project += 1;
    h.frame("project", &mut panel, Vec::new());
    assert_eq!(panel.row_pictures.bytes(), 0);
}

/// After the graphics card was lost BAE goes on with another context, in which the pictures are
/// others or none: they are loaded into it again.
#[test]
fn another_context_gets_its_own_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = pictures(dir.path(), 5, [320, 180]);
    let mut panel = ProjectPanel::default();
    settle(&h, &mut panel);
    assert_eq!(panel.row_pictures.count(), 5);
    h.ctx = bae_ui::testing::ctx_with_fonts();
    h.frame("project", &mut panel, Vec::new());
    assert_eq!(panel.row_pictures.bytes(), 0);
    settle(&h, &mut panel);
    assert_eq!(panel.row_pictures.count(), 5);
}

/// Files that are saved again while their pictures are on the way: what comes is of the files as
/// they were, and is asked for once more, also when nobody touches the list.
#[test]
fn files_that_change_meanwhile_have_their_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let h = pictures(dir.path(), 5, [320, 180]);
    let mut panel = ProjectPanel::default();
    let mut patience = Patience::new(0);
    while !panel.row_pictures.is_asked() {
        h.frame("project", &mut panel, Vec::new());
        patience.check(0, "the rows");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(panel.row_pictures.count(), 0);
    for i in 0..5 {
        let file = dir.path().join(format!("picture {i} of them.png"));
        let mut bytes = std::fs::read(&file).unwrap();
        bytes.push(0);
        // (Windows lets nobody write it as long as the worker reads it.)
        while std::fs::write(&file, &bytes).is_err() {
            patience.check(0, "the file");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let status = crate::footage_status::FootageStatus::shared(&h.ctx);
    let before = status.latest().generation;
    status.look_again();
    while status.latest().generation == before {
        status.snapshot(&h.stage, &h.resources, &h.ctx);
        patience.check(1, "the files as they are now");
        std::thread::sleep(Duration::from_millis(5));
    }
    settle(&h, &mut panel);
    assert_eq!(panel.row_pictures.count(), 5);
}

/// A row whose file is in the cloud only keeps its icon, and the file is not fetched; it has a
/// picture some time after the file is here. (`attrib +O` marks it as OneDrive does.)
#[cfg(windows)]
#[test]
fn a_file_in_the_cloud_only_keeps_its_icon() {
    let dir = tempfile::tempdir().unwrap();
    let h = pictures(dir.path(), 5, [320, 180]);
    let mark = |mark: &str| {
        let mut attrib = std::process::Command::new("attrib");
        let file = dir.path().join("picture 3 of them.png");
        assert!(attrib.arg(mark).arg(file).status().unwrap().success());
    };
    let mut panel = ProjectPanel::default();
    for (away, count) in [("+O", 4), ("-O", 5)] {
        mark(away);
        let mut patience = Patience::new(0);
        while panel.row_pictures.count() < count {
            h.frame("project", &mut panel, Vec::new());
            patience.check(panel.row_pictures.count(), "the pictures of the rows");
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..60 {
            h.frame("project", &mut panel, Vec::new());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(panel.row_pictures.count(), count, "{away}");
    }
}

fn scroll(h: &Harness, panel: &mut ProjectPanel, by: f32) {
    let wheel = Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    };
    let over = Event::PointerMoved(pos2(300.0, 400.0));
    h.frame("project", panel, vec![over, wheel]);
}

/// What the pictures cost the window while a list of a thousand is scrolled up and down, without
/// a stop and with stops long enough for them to be made:
/// `cargo test --release -p bae-ui-motion --lib -- --ignored --nocapture a_thousand_rows`
#[test]
#[ignore = "a measurement"]
fn a_thousand_rows_go_by() {
    const FRAMES: usize = 1200;
    let dir = tempfile::tempdir().unwrap();
    let mut h = pictures(dir.path(), 1000, [1280, 720]);
    let mean = |times: &[f64]| times.iter().sum::<f64>() / times.len().max(1) as f64;
    let mut run = |pictures: bool, stops: bool| {
        let mut prefs = bae_prefs::Preferences::default();
        prefs.set("appearance.disable_thumbnails_in_project_panel", !pictures);
        (h.resources).insert(Arc::new(bae_prefs::PrefsStore::new(prefs)));
        let mut panel = ProjectPanel::default();
        h.frame("project", &mut panel, Vec::new());
        if pictures {
            settle(&h, &mut panel);
        }
        // The frames in which pictures arrived, and all others.
        let (mut arrived, mut others) = (Vec::new(), Vec::new());
        let mut frame = |panel: &mut ProjectPanel, wheel: Option<f32>| {
            let before = panel.row_pictures.count();
            let began = Instant::now();
            match wheel {
                Some(by) => scroll(&h, panel, by),
                None => drop(h.frame("project", panel, Vec::new())),
            }
            let time = began.elapsed().as_secs_f64() * 1000.0;
            match panel.row_pictures.count() == before {
                true => others.push(time),
                false => arrived.push(time),
            }
        };
        for i in 0..FRAMES {
            let by = if i / 200 % 2 == 0 { -90.0 } else { 90.0 };
            frame(&mut panel, Some(by));
            if stops && i % 40 == 39 {
                for _ in 0..80 {
                    frame(&mut panel, None);
                    std::thread::sleep(Duration::from_millis(7));
                }
            }
        }
        let count = panel.row_pictures.count();
        others.sort_by(f64::total_cmp);
        let half = others[others.len() / 2];
        println!(
            "pictures {pictures}, stops {stops}: {:.3} ms a frame, half of them under {half:.3}, 99 of 100 under {:.3}; {} frames with new pictures, {:.3} ms each; {count} pictures, {:.1} MB",
            mean(&others),
            others[others.len() * 99 / 100],
            arrived.len(),
            mean(&arrived),
            panel.row_pictures.bytes() as f64 / 1e6
        );
        assert!(!(pictures && stops) || count > 100, "{count}");
        half
    };
    for stops in [false, true] {
        let mut more = Vec::new();
        for _ in 0..3 {
            let without = run(false, stops);
            more.push(run(true, stops) - without);
        }
        println!("stops {stops}: {more:.3?} ms more a frame");
    }
}

#[test]
#[ignore = "timing the project panel with synthesized media"]
fn project_scroll_sample() {
    for icons in [false, true] {
        for count in [500, 5000] {
            let dir = tempfile::tempdir().unwrap();
            let cache = tempfile::tempdir().unwrap();
            let mut h = pictures(dir.path(), count, [960, 540]);
            h.resources
                .insert(bae_platform::AppDirs::under_root(cache.path()));
            for pass in 0..if count == 500 { 2 } else { 1 } {
                h.resources.insert(Arc::new(Thumbnails::default()));
                let mut panel = ProjectPanel::default();
                if icons {
                    panel.measure_icons();
                }
                let start = Instant::now();
                h.frame("project", &mut panel, vec![]);
                let first = start.elapsed();
                let visible = if icons {
                    let mut patience = Patience::new(0);
                    loop {
                        let (count, waiting) = panel.measure_icons();
                        if count > 0 && !waiting {
                            break count;
                        }
                        patience.check(count, "visible icons");
                        std::thread::sleep(Duration::from_millis(5));
                        h.frame("project", &mut panel, vec![]);
                    }
                } else {
                    settle(&h, &mut panel);
                    panel.row_pictures.count()
                };
                let ready = start.elapsed();
                assert!(visible > 0 && visible < count);
                let mut times = Vec::new();
                for frame in 0..240 {
                    let t = Instant::now();
                    scroll(
                        &h,
                        &mut panel,
                        if frame % 120 < 60 { -100.0 } else { 100.0 },
                    );
                    times.push(t.elapsed());
                }
                times.sort_unstable();
                println!(
                    "icons={icons} {count}, pass {pass}: first={first:?}, ready={ready:?}, visible={visible}, scroll p50={:?} p99={:?}",
                    times[120], times[237]
                );
            }
        }
    }
}
