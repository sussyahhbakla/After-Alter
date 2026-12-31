//! The in and out point in the Footage panel, and putting what lies between them into the comp
//! that is open (AE 26.2.1).

use super::Harness;
use crate::footage_panel::FootagePanel;
use bae_model::{PrimPath, Time, Value};
use bae_motion::query;
use egui::{Event, Key, PointerButton, Pos2, pos2};
use serde_json::json;

struct Film {
    h: Harness,
    panel: FootagePanel,
    /// Three seconds, 25 frames each.
    take: PrimPath,
    comp: PrimPath,
}

/// The ruler is above the row with the buttons and the bar, 24 points each (the window is
/// 1280 × 800), and its times begin 10 points from the left.
fn on_ruler(seconds: f64) -> Pos2 {
    pos2(10.0 + (seconds / 3.0) as f32 * 1260.0, 800.0 - 48.0 - 5.0)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

impl Film {
    fn new() -> Self {
        let mut h = Harness::new();
        let file = std::env::temp_dir().join("bae-footage-points.mov");
        std::fs::write(&file, "take").unwrap();
        let attrs = json!({
            "width": Value::Int(64), "height": Value::Int(36),
            "duration": Value::Time(Time::from_seconds(3.0)),
            "frame_rate": Value::FrameRate(bae_model::FrameRate::FPS_25),
            "has_video": Value::Bool(true), "has_audio": Value::Bool(false),
        });
        let files = json!({"files": [{"path": file, "attrs": attrs}]});
        let path = |v: &serde_json::Value| PrimPath::new(v.as_str().unwrap()).unwrap();
        let take = path(&h.run("item.import", files)["items"][0]);
        let film = json!({"name": "Film", "width": 64, "height": 36, "fps": 25});
        let comp = path(&h.run("comp.create", film)["path"]);
        h.run(
            "layer.create",
            json!({"comp": comp, "kind": "null", "name": "Below"}),
        );
        {
            let session = h.session();
            let mut s = session.lock();
            s.open_comp(&comp);
            s.footage_view = Some(take.clone());
        }
        let mut film = Film {
            h,
            panel: FootagePanel::default(),
            take,
            comp,
        };
        film.frame(Vec::new());
        film
    }

    /// A frame, and what it asks for done.
    fn frame(&mut self, events: Vec<Event>) -> usize {
        let r = self.h.frame("footage", &mut self.panel, events);
        let asked = r.invocations.len();
        self.h.apply(r);
        self.h.session().lock().sync(&self.h.stage);
        asked
    }

    fn drag(&mut self, from: f64, to: f64, last: Event) -> usize {
        let (from, to) = (on_ruler(from), on_ruler(to));
        self.frame(vec![Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        for i in 1..=4_u8 {
            let at = from + (to - from) * (f32::from(i) / 4.0);
            self.frame(vec![Event::PointerMoved(at)]);
        }
        let asked = self.frame(vec![last]);
        asked + self.frame(vec![button(to, false)])
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![button(at, true)]);
        self.frame(vec![button(at, false)]);
        self.frame(Vec::new());
    }

    fn space(&mut self) {
        let play = bae_ui::Invocation::new(crate::actions::ids::PLAY);
        let r = self.h.action(&mut self.panel, play);
        self.h.apply(r);
    }

    fn marks(&self) -> [f64; 2] {
        let three = Time::from_seconds(3.0);
        let (first, end) = query::footage_range(&self.h.stage, &self.take, three);
        [first.as_seconds(), end.as_seconds()]
    }

    /// Each layer from the top: its name, in and out point.
    fn layers(&self) -> Vec<(String, f64, f64)> {
        let stage = &self.h.stage;
        let layers = query::comp_layers(stage, &self.comp);
        let layer = |l: &PrimPath| {
            let t = query::layer_timing(stage, l);
            let name = query::display_name_of(stage, l);
            (name, t.in_point.as_seconds(), t.out_point.as_seconds())
        };
        layers.iter().map(layer).collect()
    }
}

/// The ends of the ruler's colored part are the in and the out point, the grip in its middle
/// moves both; each drag is one step, Esc takes it back, and the current time stays.
#[test]
fn the_in_and_out_points_are_dragged_in_the_ruler() {
    let mut f = Film::new();
    f.click(on_ruler(2.0));
    let up = |s: f64| button(on_ruler(s), false);
    assert_eq!(f.drag(0.0, 1.0, up(1.0)), 1);
    assert_eq!(f.marks(), [1.0, 3.0]);
    assert_eq!(f.drag(3.0, 2.4, up(2.4)), 1);
    assert_eq!(f.marks(), [1.0, 2.4]);
    let undone = |f: &mut Film| f.h.stage.undo(&f.h.author).unwrap();
    // The grip: both at once, in one step, and no further than the footage goes.
    f.drag(1.7, 1.9, up(1.9));
    assert_eq!(f.marks(), [1.2, 2.6]);
    undone(&mut f);
    assert_eq!(f.marks(), [1.0, 2.4]);
    f.drag(1.7, 0.2, up(0.2));
    assert_eq!(f.marks(), [0.0, 1.4]);
    undone(&mut f);
    // Not past each other.
    f.drag(1.0, 2.9, up(2.9));
    assert_eq!(f.marks(), [2.36, 2.4]);
    undone(&mut f);
    let esc = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    assert_eq!(f.drag(1.0, 0.2, esc), 0);
    assert_eq!(f.marks(), [1.0, 2.4]);
    // The buttons go by the current time, which none of that moved.
    f.click(f.panel.buttons[1].center());
    assert_eq!(f.marks(), [1.0, 2.04]);
}

/// Overlay Edit puts what lies between the points on top, from the comp's current time on;
/// Ripple Insert Edit makes room for it. One step each, and the new layer is selected.
#[test]
fn the_part_between_the_points_goes_into_the_open_comp() {
    let mut f = Film::new();
    f.click(on_ruler(2.0));
    f.drag(0.0, 1.0, button(on_ruler(1.0), false));
    f.drag(3.0, 1.6, button(on_ruler(1.6), false));
    let info = query::comp_info(&f.h.stage, &f.comp).unwrap();
    let four = Time::from_seconds(4.0);
    f.h.session().lock().set_time(&info, four);
    let end = info.duration.as_seconds();
    let take = query::display_name_of(&f.h.stage, &f.take);
    let below = |from: f64, to: f64| ("Below".to_owned(), from, to);
    let had = f.layers();
    assert_eq!(had, [below(0.0, end)]);

    f.click(f.panel.buttons[3].center());
    assert_eq!(f.layers(), [(take.clone(), 4.0, 4.6), below(0.0, end)]);
    let top = query::comp_layers(&f.h.stage, &f.comp)[0].clone();
    assert_eq!(
        f.h.session().lock().selected_layers,
        std::slice::from_ref(&top)
    );
    let start = query::layer_timing(&f.h.stage, &top).start_time;
    assert_eq!(start.as_seconds(), 3.0, "it shows the take from 1 s on");
    f.h.stage.undo(&f.h.author).unwrap();
    assert_eq!(f.layers(), had);

    f.click(f.panel.buttons[2].center());
    let layers = f.layers();
    assert_eq!(layers[0], (take, 4.0, 4.6));
    assert_eq!((layers[1].1, layers[1].2), (4.6, end + 0.6));
    assert_eq!(layers[2], below(0.0, 4.0));
    let top = query::comp_layers(&f.h.stage, &f.comp)[0].clone();
    assert_eq!(f.h.session().lock().selected_layers, [top]);
    f.h.stage.undo(&f.h.author).unwrap();
    assert_eq!(f.layers(), had, "one step");
}

/// The spacebar plays from the in to the out point, over and over; from the current time on
/// where that is before them, and to the end of the footage where it is after them (AE 26.2.1).
#[test]
fn only_what_is_between_the_points_plays() {
    use std::time::Duration;
    let mut f = Film::new();
    // (The indicator away from the end that is dragged: it is taken before it.)
    f.click(on_ruler(1.5));
    f.drag(0.0, 1.0, button(on_ruler(1.0), false));
    f.drag(3.0, 2.0, button(on_ruler(2.0), false));
    assert_eq!(f.marks(), [1.0, 2.0]);
    // Played from there: where it is then, and from where to where it plays.
    let play = |f: &mut Film, from: f64| {
        f.click(on_ruler(from));
        f.space();
        let (at, range) = f.panel.plays();
        let range = range.expect("it plays");
        let [start, end] = [range.start, range.end].map(Time::as_seconds);
        (at.as_seconds(), start, end)
    };
    assert_eq!(play(&mut f, 1.4), (1.4, 1.0, 2.0));
    // (A second is once around, and the frame it is at is a few more by now.)
    f.panel.play_on(Duration::from_secs(1));
    f.frame(Vec::new());
    let at = f.panel.plays().0.as_seconds();
    assert!((1.4..1.9).contains(&at), "around once: {at}");
    f.space();
    assert_eq!(f.panel.plays().1, None);
    assert_eq!(play(&mut f, 0.4), (0.4, 0.4, 2.0));
    f.space();
    assert_eq!(play(&mut f, 2.6), (2.6, 1.0, 3.0));
    f.space();
    // Once only: it stays on the last frame.
    f.h.session().lock().preview.profiles[0].repeat = false;
    assert_eq!(play(&mut f, 1.4), (1.4, 1.0, 2.0));
    f.panel.play_on(Duration::from_secs(1));
    f.frame(Vec::new());
    let (at, playing) = f.panel.plays();
    assert_eq!((at.as_seconds(), playing), (1.96, None));
}

/// Another output for the sound, as when a headset is switched off: it goes on through that one,
/// from where the picture is by then. Skipped without an output device.
#[test]
fn its_sound_goes_on_through_another_device() {
    use std::time::{Duration, Instant};
    let mut f = Film::new();
    let session = f.h.session();
    let opened = || {
        let start = Instant::now();
        while session.lock().audio_device().0 && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        session.lock().audio_device().1
    };
    session.retry_audio();
    if !opened() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("silence.wav");
    let seconds = 3_u32;
    let mut wave =
        b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data"
            .to_vec();
    wave.extend((seconds * 16_000).to_le_bytes());
    wave.resize(wave.len() + seconds as usize * 16_000, 0);
    let length = wave.len() as u32 - 8;
    wave[4..8].copy_from_slice(&length.to_le_bytes());
    std::fs::write(&file, wave).unwrap();
    let attrs = json!({
        "duration": Value::Time(Time::from_seconds(3.0)),
        "has_audio": Value::Bool(true),
    });
    let made = f.h.run(
        "item.import",
        json!({"files": [{"path": file, "attrs": attrs}]}),
    );
    let sound = PrimPath::new(made["items"][0].as_str().unwrap()).unwrap();
    session.lock().footage_view = Some(sound);
    f.frame(Vec::new());
    f.space();
    f.frame(Vec::new());
    let plays = |f: &Film| {
        let s = session.lock();
        (
            f.panel.plays().1.is_some(),
            s.footage_heard().is_some(),
            s.footage_waits(),
        )
    };
    assert_eq!(plays(&f), (true, true, false));
    session.configure_output("system_default", 77);
    assert!(opened());
    assert_eq!(plays(&f), (true, false, true));
    f.panel.play_on(Duration::from_secs(1));
    f.frame(Vec::new());
    assert_eq!(plays(&f), (true, true, false));
    let at = f.panel.plays().0.as_seconds();
    assert!((1.0..2.0).contains(&at), "{at}");
    f.space();
    assert_eq!(plays(&f), (false, false, false));
}
