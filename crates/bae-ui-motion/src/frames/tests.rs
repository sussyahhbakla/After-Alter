//! The gallery's files, and its window over them.

use super::*;
use egui::{Event, Key, Modifiers, RawInput, Rect, vec2};

fn picture(folder: &Path, name: &str, pixel: [u8; 4]) -> PathBuf {
    let path = free(folder, name, "png");
    let image = bae_gpu::transfer::ImageData {
        width: 4,
        height: 2,
        format: bae_gpu::wgpu::TextureFormat::Rgba8Unorm,
        bytes_per_row: 16,
        data: pixel.repeat(8),
    };
    bae_render::png_out::write_rgba8(&path, &image).unwrap();
    path
}

#[test]
fn every_picture_has_a_name_of_its_own_and_the_newest_comes_first() {
    let dir = tempfile::tempdir().unwrap();
    assert!(kept(&dir.path().join("not there")).is_empty());
    let first = picture(dir.path(), "Comp 1 (0;00;01;00)", [255; 4]);
    let old = SystemTime::now() - std::time::Duration::from_secs(60);
    let file = std::fs::File::options().write(true).open(&first).unwrap();
    file.set_modified(old).unwrap();
    let second = picture(dir.path(), "Comp 1 (0;00;01;00)", [255; 4]);
    std::fs::write(dir.path().join("half.part"), b"").unwrap();
    assert_eq!(second.file_name().unwrap(), "Comp 1 (0;00;01;00) 2.png");
    let paths: Vec<PathBuf> = kept(dir.path()).into_iter().map(|p| p.path).collect();
    assert_eq!(paths, [second, first]);
}

#[test]
fn a_jpeg_is_over_black_and_a_png_keeps_its_transparency() {
    let dir = tempfile::tempdir().unwrap();
    let from = picture(dir.path(), "half", [200, 100, 50, 128]);
    let png = dir.path().join("copy.png");
    write(&from, &png).unwrap();
    assert_eq!(read(&png).unwrap().data[..4], [200, 100, 50, 128]);
    let jpg = dir.path().join("copy.JPG");
    write(&from, &jpg).unwrap();
    let mut jpeg = crate::import::formats()
        .open(&jpg, &Default::default())
        .unwrap();
    let frame = jpeg.decode_cpu(&bae_media::FrameRequest::new(0)).unwrap();
    let near = |a: u8, b: u8| a.abs_diff(b) < 6;
    let [r, g, b] = [frame.data[0], frame.data[1], frame.data[2]];
    assert!(near(r, 100) && near(g, 50) && near(b, 25), "{r} {g} {b}");
}

struct Window {
    ctx: egui::Context,
    open: window::Open,
}

impl Window {
    fn frame(&mut self, events: Vec<Event>) -> Option<window::Done> {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200.0, 800.0))),
            events,
            ..Default::default()
        };
        let mut done = None;
        let mut out = self.ctx.run_ui(raw, |ui| {
            done = window::show(ui.ctx(), &mut self.open, false);
        });
        out.textures_delta.clear();
        done
    }

    /// Clicks at a place of the window, which is in the middle.
    fn click(&mut self, x: f32, y: f32, modifiers: Modifiers) {
        let pos = egui::pos2(120.0 + x, 130.0 + y);
        let button = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        };
        self.frame(vec![
            Event::ModifiersChanged(modifiers),
            Event::PointerMoved(pos),
        ]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    }

    fn press(&mut self, key: Key, modifiers: Modifiers) -> Option<window::Done> {
        self.frame(vec![Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }])
    }
}

/// The arrows choose, Delete deletes, Esc closes.
#[test]
fn the_keys_do_what_the_buttons_do() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a", "b", "c"] {
        picture(dir.path(), name, [255; 4]);
    }
    let all = kept(dir.path());
    let paths: Vec<PathBuf> = all.iter().map(|p| p.path.clone()).collect();
    let ctx = bae_ui::testing::ctx_with_fonts();
    let open = window::Open::new(all, Some(dir.path().join("small")));
    let mut w = Window { ctx, open };
    assert!(w.frame(vec![]).is_none());
    assert_eq!(w.open.chosen(), [paths[0].clone()]);
    // (Shift and a click on the third one take in what is between.)
    w.click(110.0, 360.0, Modifiers::SHIFT);
    assert_eq!(w.open.chosen(), paths);
    w.click(110.0, 100.0, Modifiers::NONE);
    assert_eq!(w.open.chosen(), [paths[0].clone()]);
    w.press(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(w.open.chosen(), [paths[1].clone()]);
    w.press(Key::Delete, Modifiers::NONE);
    assert!(!paths[1].exists());
    assert_eq!(w.open.chosen(), [paths[2].clone()]);
    let copy = w.frame(vec![Event::Copy]);
    assert!(matches!(copy, Some(window::Done::Ask("clipboard"))));
    let closed = w.press(Key::Escape, Modifiers::NONE);
    assert!(matches!(closed, Some(window::Done::Closed)));
}

/// What a picture is called, from the words in brackets.
#[test]
fn a_picture_is_called_by_the_pattern() {
    let name = called("[project]_[comp]-[layer]", "Film: 1", "Title", "Logo");
    assert_eq!(name, "Film_ 1_Title-Logo");
    let name = called(&Naming::default().name, "Film", "Title", "");
    assert!(
        name.starts_with("Film_Title_20") && !name.contains('['),
        "{name}"
    );
}

/// The menu's commands reach the gallery, which draws with the renderer of the scripts.
#[test]
fn the_program_has_the_gallery() {
    let mut app = bae_app::AppBuilder::new();
    app.add_module(bae_ui::UiModule)
        .add_module(crate::MotionUiModule);
    let app = app.build();
    let gallery = app.resource::<Arc<Gallery>>().expect("it is registered");
    assert!(gallery.folder().is_none());
    let dir = tempfile::tempdir().unwrap();
    register_frame_gallery(&app, dir.path().to_owned());
    assert_eq!(gallery.folder().as_deref(), Some(dir.path()));
    let other = dir.path().join("other");
    set_naming(
        app.resources(),
        Naming {
            folder: Some(other.clone()),
            ..Default::default()
        },
    );
    assert_eq!(gallery.folder(), Some(other));
    gallery.show();
    assert!(gallery.is_open(app.resources()));
}
