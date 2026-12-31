//! Sound layers in the outline: Audio with its waveform, and no Transform (#2552).

use super::*;
use crate::actions::ids;
use crate::props::Node;

/// A second of 8 kHz stereo: the left channel is as loud as `left`, the right
/// one silent.
fn wav(file: &std::path::Path, left: i16) {
    let frames = 8000_u32;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + frames * 4).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    wav.extend(8000_u32.to_le_bytes());
    wav.extend(32000_u32.to_le_bytes());
    wav.extend(b"\x04\0\x10\0data");
    wav.extend((frames * 4).to_le_bytes());
    for i in 0..frames {
        wav.extend((if i % 2 == 0 { left } else { -left }).to_le_bytes());
        wav.extend(0_i16.to_le_bytes());
    }
    std::fs::write(file, wav).unwrap();
}

/// The comp of [`H`] with a sound layer in it, selected.
pub(super) fn with_sound(dir: &std::path::Path) -> (H, PrimPath) {
    let mut h = H::new();
    let file = dir.join("tone.wav");
    wav(&file, 8192);
    let probed = crate::import::probe(std::slice::from_ref(&file), &Default::default());
    h.run("item.import", json!({"files": probed.files}));
    let asset = h
        .stage
        .children(&path(&json!(query::ASSETS_FOLDER)))
        .into_iter()
        .find(|p| query::display_name_of(&h.stage, p) == "tone.wav")
        .unwrap();
    let comp = h.comp.clone();
    let layer = path(
        &h.run(
            "layer.create",
            json!({"comp": comp, "kind": "footage", "source": asset}),
        )["path"],
    );
    h.session().lock().selected_layers = vec![layer.clone()];
    (h, layer)
}

fn outline(nodes: &[Node], depth: usize, out: &mut Vec<String>) {
    for node in nodes {
        let (label, children) = match node {
            Node::Group {
                label, children, ..
            } => (label, children.as_slice()),
            Node::Prop { label, .. } => (label, &[][..]),
        };
        out.push(format!("{}{label}", "  ".repeat(depth)));
        outline(children, depth + 1, out);
    }
}

fn press_l(h: &H, tl: &mut TimelinePanel) {
    let params = json!({"what": "audio:levels", "add": false});
    h.action(tl, Invocation::with_params(ids::REVEAL, params));
}

#[test]
fn sound_alone_has_audio_and_no_transform() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let listed = |h: &H| {
        let mut out = Vec::new();
        outline(&crate::props::layer_tree(&h.stage, &layer), 0, &mut out);
        out
    };
    assert_eq!(listed(&h), ["Audio", "  Audio Levels", "  Waveform"]);
    // What a project has on the Transform of such a layer is not listed, and
    // stays in it.
    h.run(
        "attr.set_animated",
        json!({"path": layer, "attr": "transform:position", "animated": true, "time": 0}),
    );
    assert_eq!(listed(&h), ["Audio", "  Audio Levels", "  Waveform"]);
    let position = query::attr_spec(&h.stage, &layer, "transform:position").unwrap();
    assert_eq!(position.keyframes.len(), 1);
    // A layer with a picture has it as before.
    let solid = h.layer.clone();
    let mut out = Vec::new();
    outline(&crate::props::layer_tree(&h.stage, &solid), 0, &mut out);
    assert_eq!(out[0], "Transform");
}

#[test]
fn l_twice_draws_the_waveform() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let color = crate::timeline::waveform::tint(&h.stage, &layer);
    let mut tl = TimelinePanel::default();
    // The meshes in the waveform's color, as far as they are not clipped.
    let drawn = |h: &mut H, tl: &mut TimelinePanel| -> Option<(Rect, Rect)> {
        h.painted_meshes = Some(Vec::new());
        h.frame(tl, vec![], Modifiers::NONE);
        let found = h.painted_meshes.take().unwrap().into_iter();
        found
            .filter(|(_, mesh)| mesh.vertices.iter().any(|v| v.color == color))
            .map(|(clip, mesh)| (clip.intersect(mesh.calc_bounds()), mesh.calc_bounds()))
            .find(|(seen, _)| seen.is_positive())
    };
    press_l(&h, &mut tl);
    assert!(drawn(&mut h, &mut tl).is_none(), "L: Audio Levels");
    press_l(&h, &mut tl);
    // Another thread reads the file.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let (seen, whole) = loop {
        if let Some(found) = drawn(&mut h, &mut tl) {
            break found;
        }
        assert!(std::time::Instant::now() < until, "LL: no waveform");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(seen, whole, "all of it is seen");
    // Two channels in four rows of 17: a quarter as loud as can be reaches half
    // of the first one's height, and the silent one is a line.
    assert!((whole.height() - (16.0 + 34.0)).abs() < 0.6, "{whole:?}");
}

const LEVELS: &str = "audio:levels";

fn levels(h: &H, layer: &PrimPath) -> [f64; 2] {
    match query::sample_attr(&h.stage, layer, LEVELS, Time::ZERO) {
        Some(Value::Vec2(v)) => v,
        _ => [0.0; 2],
    }
}

fn set_levels(h: &mut H, layer: &PrimPath, v: [f64; 2]) {
    h.run(
        "attr.set",
        json!({"path": layer, "attr": LEVELS, "value": {"type": "vec2", "value": v}}),
    );
}

/// What `panel` writes that says so of `wanted`, from the left, and where.
fn written(h: &mut H, panel: &mut dyn Panel, wanted: impl Fn(&str) -> bool) -> Vec<(String, Rect)> {
    h.painted_text = Some(Vec::new());
    for _ in 0..3 {
        h.frame(panel, vec![], Modifiers::NONE);
    }
    let mut found = h.painted_text.take().unwrap();
    found.retain(|(text, _)| wanted(text));
    found.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    found
}

/// The numbers of the Audio Levels row.
fn row(h: &mut H, tl: &mut TimelinePanel) -> Vec<(String, Rect)> {
    let mut found = written(h, tl, |t| {
        t.len() > 4 && t.trim_end_matches("dB").parse::<f64>().is_ok() && t.contains('.')
    });
    // (The ruler and the other rows have none with two decimals.)
    found.retain(|(t, _)| t.trim_end_matches("dB").rsplit('.').next().unwrap().len() == 2);
    found
}

#[test]
fn audio_levels_read_as_in_ae() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let mut tl = TimelinePanel::default();
    press_l(&h, &mut tl);
    // AE 26.2.1: one number where both sides are as loud, else the left and the right one.
    for (v, shown) in [
        ([0.0, 0.0], vec!["+0.00dB"]),
        ([4.4, 6.8], vec!["+4.40", "6.80dB"]),
        ([-20.0, -6.0], vec!["-20.00", "-6.00dB"]),
        ([2.345, -3.456], vec!["+2.35", "-3.46dB"]),
        ([-0.004, 0.0], vec!["-0.00dB"]),
        ([-192.0, -192.0], vec!["-192.00dB"]),
    ] {
        set_levels(&mut h, &layer, v);
        let texts: Vec<String> = row(&mut h, &mut tl).into_iter().map(|t| t.0).collect();
        // (2.345 is a little less than that in binary.)
        let texts: Vec<_> = texts.iter().map(|t| t.replace("2.34", "2.35")).collect();
        assert_eq!(texts, shown, "{v:?}");
    }
}

#[test]
fn audio_levels_are_dragged_a_decibel_a_point_up_to_12() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let mut tl = TimelinePanel::default();
    press_l(&h, &mut tl);
    let mut dragged = |v: [f64; 2], number: usize, by: f32, mods: Modifiers| {
        set_levels(&mut h, &layer, v);
        let at = row(&mut h, &mut tl)[number].1.center();
        let r = h.drag(&mut tl, at, at + vec2(by, 0.0), mods);
        h.apply(&r);
        let now = levels(&h, &layer);
        h.undo();
        assert_eq!(levels(&h, &layer), v, "one step back");
        now
    };
    let none = Modifiers::NONE;
    assert_eq!(dragged([0.0, 0.0], 0, -10.0, none), [-10.0, -10.0]);
    assert_eq!(dragged([0.0, 0.0], 0, 20.0, none), [12.0, 12.0]);
    assert_eq!(dragged([4.4, 6.8], 0, 20.0, none), [12.0, 6.8]);
    assert_eq!(dragged([4.4, 6.8], 1, -20.0, none), [4.4, -13.2]);
    assert_eq!(
        dragged([-5.0, -9.0], 0, -10.0, Modifiers::SHIFT),
        [-105.0, -9.0]
    );
    // Past what the other side has, it is still only this one.
    assert_eq!(dragged([-9.0, -5.0], 0, 8.0, none), [-1.0, -5.0]);
}

#[test]
fn a_typed_level_goes_up_to_24_and_may_have_its_unit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let mut tl = TimelinePanel::default();
    press_l(&h, &mut tl);
    let mut typed = |v: [f64; 2], number: usize, text: &str| {
        set_levels(&mut h, &layer, v);
        let at = row(&mut h, &mut tl)[number].1.center();
        h.click(&mut tl, at, Modifiers::NONE);
        h.frame(&mut tl, vec![], Modifiers::NONE);
        h.frame(&mut tl, vec![Event::Text(text.into())], Modifiers::NONE);
        let enter = [true, false].map(|pressed| Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        let r = h.frame(&mut tl, enter.to_vec(), Modifiers::NONE);
        h.apply(&r);
        h.frame(&mut tl, vec![], Modifiers::NONE);
        levels(&h, &layer)
    };
    assert_eq!(typed([0.0, 0.0], 0, "3.5"), [3.5, 3.5]);
    assert_eq!(typed([0.0, 0.0], 0, "-3.5 dB"), [-3.5, -3.5]);
    assert_eq!(typed([0.0, 0.0], 0, "40"), [24.0, 24.0]);
    assert_eq!(typed([4.4, 6.8], 0, "3"), [3.0, 6.8]);
    assert_eq!(typed([4.4, 6.8], 1, "3dB"), [4.4, 3.0]);
}

/// With percent chosen in its options the panel's numbers are in percent as well: 166 and 218.8,
/// and 50 typed is −6.02 dB (AE 26.2.1).
#[test]
fn the_audio_panel_writes_levels_in_the_unit_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    set_levels(&mut h, &layer, [4.4, 6.8]);
    let state = json!({"percentage": true, "minimum_db": -12});
    let mut panel = crate::panels::audio::AudioPanel::from_state(Some(&state));
    let found = written(&mut h, &mut panel, |t| t == "166" || t == "218.8");
    let texts: Vec<_> = found.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(texts, ["166", "218.8"]);
    h.click(&mut panel, found[0].1.center(), Modifiers::NONE);
    h.frame(&mut panel, vec![], Modifiers::NONE);
    h.frame(&mut panel, vec![Event::Text("50".into())], Modifiers::NONE);
    let enter = [true, false].map(|pressed| Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let r = h.frame(&mut panel, enter.to_vec(), Modifiers::NONE);
    h.apply(&r);
    let [left, right] = levels(&h, &layer);
    assert!(
        (left + 6.0206).abs() < 1e-3 && right == 6.8,
        "{left} {right}"
    );
}

/// AE's Audio panel: the left side, both and the right one, of the one layer selected.
#[test]
fn the_audio_panel_sets_the_levels_of_the_selected_layer() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let mut panel = crate::panels::audio::AudioPanel::from_state(None);
    // The rings, from the left, on lines from −12 to 12 dB.
    let ring = |h: &mut H, panel: &mut dyn Panel| -> Vec<Pos2> {
        h.painted_text = Some(Vec::new());
        h.frame(panel, vec![], Modifiers::NONE);
        h.frame(panel, vec![], Modifiers::NONE);
        h.painted_text = None;
        let mut lines: std::collections::BTreeMap<i32, Vec<f32>> = Default::default();
        for (r, _) in &h.painted_lines {
            let ends = lines.entry((r.left() * 2.0) as i32).or_default();
            ends.extend([r.top(), r.bottom()]);
        }
        let middle = |(x, mut y): (i32, Vec<f32>)| {
            y.sort_by(f32::total_cmp);
            (y.len() == 4).then(|| pos2(x as f32 / 2.0, (y[1] + y[2]) / 2.0))
        };
        lines.into_iter().filter_map(middle).collect()
    };
    set_levels(&mut h, &layer, [4.4, 6.8]);
    let at = ring(&mut h, &mut panel);
    assert_eq!(at.len(), 3, "{at:?}");
    assert!(at[0].y > at[1].y && at[1].y > at[2].y, "{at:?}");
    let a_decibel = (at[0].y - at[2].y) / 2.4;
    for (slider, wanted) in [(0, [2.4, 6.8]), (1, [2.4, 4.8]), (2, [4.4, 4.8])] {
        let r = h.drag(
            &mut panel,
            at[slider],
            at[slider] + vec2(0.0, 2.0 * a_decibel),
            Modifiers::NONE,
        );
        h.apply(&r);
        let got = levels(&h, &layer);
        let near = got.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 0.1);
        assert!(near, "slider {slider}: {got:?}, not {wanted:?}");
        h.undo();
    }
    // Several layers, or one without sound: nothing to set.
    let solid = h.layer.clone();
    for selected in [vec![layer.clone(), solid.clone()], vec![solid]] {
        h.session().lock().selected_layers = selected;
        let at = ring(&mut h, &mut panel);
        let r = h.drag(&mut panel, at[0], at[0] + vec2(0.0, 30.0), Modifiers::NONE);
        assert!(r.invocations.is_empty());
    }
}

/// The waveform is as high as the sound is loud: Audio Levels, their keyframes, each side its
/// own; with the sound off nothing is drawn, the rows stay (AE 26.2.1).
#[test]
fn the_waveform_follows_the_levels() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, layer) = with_sound(dir.path());
    let color = crate::timeline::waveform::tint(&h.stage, &layer);
    let mut tl = TimelinePanel::default();
    // How high the first channel is at the left end and at the right one.
    let drawn = |h: &mut H, tl: &mut TimelinePanel| -> Option<(f32, f32)> {
        h.painted_meshes = Some(Vec::new());
        h.frame(tl, vec![], Modifiers::NONE);
        let mut found = h.painted_meshes.take().unwrap().into_iter();
        let (_, mesh) = found.find(|(_, m)| m.vertices.iter().any(|v| v.color == color))?;
        let whole = mesh.calc_bounds();
        // (Half of the four rows are the first channel's.)
        let height = |x: f32| {
            let first = whole.bottom() - 2.0 * crate::timeline::ROW_H + 0.5;
            let near = mesh.vertices.iter().map(|v| v.pos);
            let near = near.filter(|p| (p.x - x).abs() < 2.0 && p.y < first);
            let (top, bottom) =
                near.fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
            bottom - top
        };
        Some((height(whole.left() + 3.0), height(whole.right() - 3.0)))
    };
    press_l(&h, &mut tl);
    press_l(&h, &mut tl);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let (plain, _) = loop {
        if let Some(found) = drawn(&mut h, &mut tl) {
            break found;
        }
        assert!(std::time::Instant::now() < until, "no waveform");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let set = |h: &mut H, time: f64, db: [f64; 2]| {
        h.run(
            "attr.set_at",
            json!({"path": layer, "attr": LEVELS, "time": Time::from_seconds(time),
                "value": {"type": "vec2", "value": db}}),
        );
    };
    // A quarter as loud is half as high.
    set(&mut h, 0.0, [-12.041, 0.0]);
    let (quiet, end) = drawn(&mut h, &mut tl).unwrap();
    assert!((quiet - plain / 2.0).abs() < 1.0, "{quiet} of {plain}");
    assert!((end - quiet).abs() < 0.5);
    // Keyframes: up to 0 dB at the end.
    h.run(
        "attr.set_animated",
        json!({"path": layer, "attr": LEVELS, "animated": true, "time": 0}),
    );
    set(&mut h, 1.0, [0.0, 0.0]);
    let (start, end) = drawn(&mut h, &mut tl).unwrap();
    assert!((start - quiet).abs() < 1.0, "{start} of {quiet}");
    assert!((end - plain).abs() < 1.5, "{end} of {plain}");
    let off =
        json!({"path": layer, "attr": "audio_enabled", "value": {"type": "bool", "value": false}});
    h.run("attr.set", off);
    assert!(drawn(&mut h, &mut tl).is_none(), "off");
    let s = h.session();
    let layers = tl.layer_list(&h.stage, &h.comp);
    let rows = tl.rows(&h.stage, &layers, &s.lock());
    assert!(
        rows.iter()
            .any(|r| matches!(r.kind, crate::timeline::RowKind::Waveform { .. })),
        "its rows stay"
    );
}
