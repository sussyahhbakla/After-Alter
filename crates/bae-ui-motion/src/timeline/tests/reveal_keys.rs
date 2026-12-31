//! The keys P, S, R, T, A, M, F, L, E and U, alone, twice and with Shift, one
//! after the other: every case was pressed in AE 26.2 and says what that listed
//! (docs/reference/ae/interaction/reveal-keys.md).

use super::reveal::with_effects;
use super::*;
use crate::actions::ids;
use crate::timeline::RowKind;

const M: &str = "Mask 1/|Mask Path|Mask 2/|Mask Path";
const MM: &str = "Mask 1/|Mask Path|Mask Feather|Mask Opacity|Mask Expansion|Mask 2/|Mask Path|Mask Feather|Mask Opacity|Mask Expansion";
const F: &str = "Mask 1/|Mask Feather|Mask 2/|Mask Feather";
const TT: &str = "Mask 1/|Mask Opacity|Mask 2/|Mask Opacity";
const E: &str = "Gaussian Blur>|Fill>";
const EE: &str = "Fill/|Color|=|Rotation|=";
const U: &str = "Gaussian Blur/|Blurriness|Position";
const UU: &str = "Masks/|Mask 1/|Mask Path|Mask 2/|Mask Path|Effects/|Gaussian Blur/|Blurriness|Fill/|Color|=|Transform/|Position|Scale|Rotation|=";
const OPEN: &str = "Masks/|*|Anchor Point|Position|Scale|Rotation|Opacity";
const TURNS: &str = "Orientation|X Rotation|Y Rotation|Z Rotation";

impl H {
    pub(super) fn animate(&mut self, prim: &PrimPath, attr: &str) {
        let params = json!({"path": prim, "attr": attr, "animated": true, "time": 0});
        self.run("attr.set_animated", params);
    }

    pub(super) fn express(&mut self, prim: &PrimPath, attr: &str) {
        let params = json!({"path": prim, "attr": attr, "source": "value"});
        self.run("attr.set_expression", params);
    }

    pub(super) fn mask(&mut self, layer: &PrimPath) {
        self.run(
            "mask.create",
            json!({"layer": layer, "kind": "rect", "position": [10.0, 10.0], "size": [20.0, 20.0]}),
        );
    }

    pub(super) fn effect(&mut self, layer: &PrimPath, name: &str) -> PrimPath {
        let params = json!({"layers": [layer], "match_name": name});
        path(&self.run("effect.apply", params)["effects"][0])
    }

    pub(super) fn layer(&mut self, kind: &str) -> PrimPath {
        let params = json!({"comp": self.comp, "kind": kind});
        path(&self.run("layer.create", params)["path"])
    }
}

/// Presses `keys` with `layers` selected: `P` and `P`, long after each other;
/// `UU` at once; `` ` `` is Ctrl+`; `@0+1` selects these of `all`; `^Mask_1` clicks the arrow
/// of the first group called so.
pub(super) fn press_keys(h: &mut H, tl: &mut TimelinePanel, all: &[PrimPath], keys: &str) {
    let bound = crate::actions::bindings().bindings;
    let session = h.session();
    for key in keys.split(' ') {
        if let Some(which) = key.strip_prefix('@') {
            let chosen = which.split('+').filter_map(|i| i.parse::<usize>().ok());
            session.lock().selected_layers = chosen.map(|i| all[i].clone()).collect();
            continue;
        }
        if let Some(label) = key.strip_prefix('^') {
            h.frame(tl, Vec::new(), Modifiers::NONE);
            let label = label.replace('_', " ");
            let layers = tl.layer_list(&h.stage, &h.comp);
            let rows = tl.rows(&h.stage, &layers, &session.lock());
            let called = rows.iter().find_map(|row| match &row.kind {
                RowKind::Group { id, label: l, .. } if *l == label => Some(id.clone()),
                _ => None,
            });
            let called = called.unwrap_or_else(|| panic!("{keys}: no group {label}"));
            let arrow = tl.last_groups.iter().find(|g| g.0 == called).unwrap().1;
            h.click(tl, arrow, Modifiers::NONE);
            h.frame(tl, Vec::new(), Modifiers::NONE);
            continue;
        }
        session.lock().last_reveal = None;
        let (shift, letters) = match key.strip_prefix("Shift+") {
            Some(letters) => ("Shift+", letters),
            None => ("", key),
        };
        let inv = if letters == "`" {
            let params = json!({"explode": true, "preserve_solo": false});
            Invocation::with_params(ids::TWIRL, params)
        } else {
            let chord = bae_ui::Chord::parse(&format!("{shift}{}", &letters[..1])).unwrap();
            let key = |b: &&bae_ui::Binding| b.chord == chord && b.action == ids::REVEAL;
            let params = bound.iter().find(key).expect("a key").params.clone();
            Invocation::with_params(ids::REVEAL, params)
        };
        for _ in letters.chars() {
            // (At once, however slow the computer is.)
            if let Some(last) = &mut session.lock().last_reveal {
                last.at = std::time::Instant::now();
            }
            let r = h.action(tl, inv.clone());
            assert!(r.invocations.is_empty(), "looking changes nothing");
            h.frame(tl, Vec::new(), Modifiers::NONE);
        }
    }
}

/// The rows under `layer`: `Fill>` a closed group, `Fill/` an open one, `=` the
/// text of an expression.
pub(super) fn listed(h: &H, tl: &mut TimelinePanel, layer: &PrimPath) -> String {
    let session = h.session();
    let layers = tl.layer_list(&h.stage, &h.comp);
    let rows = tl.rows(&h.stage, &layers, &session.lock());
    let text = |kind: &RowKind| match kind {
        RowKind::Group { label, open, .. } if *open => Some(format!("{label}/")),
        RowKind::Group { label, .. } => Some(format!("{label}>")),
        RowKind::Prop { label, .. } => Some(label.clone()),
        RowKind::Expression { .. } => Some("=".to_owned()),
        _ => None,
    };
    let of_layer = rows
        .iter()
        .filter(|r| layers.paths[r.layer_index] == *layer);
    let texts: Vec<String> = of_layer.filter_map(|r| text(&r.kind)).collect();
    texts.join("|")
}

/// Each case from the start: the keys, and what `layers` list then (a `*` is
/// anything).
fn check<const N: usize>(h: &mut H, layers: &[PrimPath; N], cases: &[(&str, [&str; N])]) {
    let mut wrong = Vec::new();
    for (keys, want) in cases {
        {
            let session = h.session();
            let mut s = session.lock();
            s.selected_layers = vec![layers[0].clone()];
            s.reveal.clear();
            s.hidden_rows.clear();
            s.besides.clear();
            s.open_expressions.clear();
            s.twirled = Default::default();
        }
        let mut tl = TimelinePanel::default();
        press_keys(h, &mut tl, layers, keys);
        for (layer, want) in layers.iter().zip(want) {
            let got = listed(h, &mut tl, layer);
            let same = match want.split_once('*') {
                Some((first, last)) => {
                    got.len() > want.len() && got.starts_with(first) && got.ends_with(last)
                }
                None => got == *want,
            };
            if !same {
                wrong.push(format!("{keys}\n  AE:  {want}\n  BAE: {got}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Two masks, keyframes on Position and on one of two effects, expressions on
/// Rotation and on the other effect, another Scale.
pub(super) fn solid() -> (H, PrimPath) {
    let mut h = H::new();
    with_effects(&mut h);
    let layer = h.layer.clone();
    h.animate(&layer, POS);
    h.express(&layer, ROT);
    h.run(
        "attr.set",
        json!({"path": layer, "attr": "transform:scale", "value": vec3(80.0, 80.0)}),
    );
    h.mask(&layer);
    h.mask(&layer);
    let blur = h.effect(&layer, "ADBE Gaussian Blur 2");
    h.animate(&blur, "param:0001");
    let fill = h.effect(&layer, "ADBE Fill");
    h.express(&fill, "param:0002");
    (h, layer)
}

#[test]
fn each_key_lists_what_it_does_in_ae() {
    let (mut h, layer) = solid();
    let cases = [
        ("P", ["Position"]),
        ("S", ["Scale"]),
        ("R", ["Rotation"]),
        ("T", ["Opacity"]),
        ("A", ["Anchor Point"]),
        ("M", [M]),
        ("MM", [MM]),
        ("F", [F]),
        ("FF", [""]),
        ("TT", [TT]),
        ("AA", [""]),
        ("L", [""]),
        ("LL", [""]),
        ("E", [E]),
        ("EE", [EE]),
        ("U", [U]),
        ("UU", [UU]),
        ("SS", [""]),
        ("RR", [""]),
        ("PP", [""]),
    ];
    check(&mut h, &[layer], &cases);
}

#[test]
fn a_key_closes_what_it_has_listed_and_replaces_the_rest() {
    let (mut h, layer) = solid();
    let cases = [
        ("P P", [""]),
        ("M M", [""]),
        ("F F", [""]),
        ("E E", [""]),
        ("U U", [""]),
        ("P S", ["Scale"]),
        ("P M", [M]),
        ("P E", [E]),
        ("P U", [U]),
        ("M P", ["Position"]),
        ("E P", ["Position"]),
        ("E M", [M]),
        ("M F", [F]),
        ("MM M", [""]),
        ("MM P", ["Position"]),
        ("TT T", ["Opacity"]),
        ("TT M", [M]),
        ("T TT", [TT]),
        ("EE P", ["Position"]),
        ("EE E", [E]),
        // The text goes with the list, however it goes.
        ("EE R", [""]),
        ("EE R R", ["Rotation"]),
        ("EE E R", ["Rotation"]),
        ("EE U R", ["Rotation"]),
        // U and UU have it listed: closed, too.
        ("U P", [""]),
        ("U S", ["Scale"]),
        ("U T", ["Opacity"]),
        ("U R", ["Rotation"]),
        ("U E", [E]),
        ("UU U", [""]),
        ("UU P", [""]),
        ("UU S", [""]),
        ("UU M", [""]),
        ("UU E", [E]),
        // Twirled open.
        ("` P", ["Position"]),
        ("` P P", [""]),
        ("` M", [M]),
        ("` E", [E]),
        ("P `", [""]),
        ("P ` `", [OPEN]),
        // Nothing was found, the layer is closed: it opens.
        ("` FF `", [OPEN]),
    ];
    check(&mut h, &[layer], &cases);
}

#[test]
fn shift_adds_to_an_open_layer_and_takes_away() {
    let (mut h, layer) = solid();
    let with_position = |list: &str| format!("{list}|Position");
    let [e, m, f, tt, mm] = [E, M, F, TT, MM].map(with_position);
    let without_paths = MM.replace("Mask Path|", "");
    let uu_opacity = format!("{UU}|Opacity");
    let u_paths = format!("{M}|{U}");
    let cases = [
        // A closed layer stays closed.
        ("Shift+P", [""]),
        ("Shift+E", [""]),
        ("Shift+U", [""]),
        ("Shift+M", [""]),
        ("Shift+P P", ["Position"]),
        ("P Shift+S", ["Position|Scale"]),
        ("P Shift+S Shift+P", ["Scale"]),
        ("P Shift+S Shift+S", ["Position"]),
        ("P Shift+S P", [""]),
        ("P Shift+S T", ["Opacity"]),
        ("P Shift+E", [&e[..]]),
        ("P Shift+E Shift+E", ["Position"]),
        ("P Shift+E E", [""]),
        ("P Shift+M", [&m[..]]),
        ("P Shift+M M", [""]),
        ("P Shift+F", [&f[..]]),
        ("P Shift+F F", [""]),
        ("P Shift+TT", [&tt[..]]),
        ("P Shift+TT Shift+TT", ["Position"]),
        ("P Shift+MM", [&mm[..]]),
        ("P Shift+EE", ["Fill/|Color|=|Position|Rotation|="]),
        ("E Shift+P", [&e[..]]),
        ("E Shift+EE", ["Gaussian Blur>|Fill/|Color|=|Rotation|="]),
        ("M Shift+P", [&m[..]]),
        ("M Shift+M", [""]),
        (
            "M Shift+F",
            ["Mask 1/|Mask Path|Mask Feather|Mask 2/|Mask Path|Mask Feather"],
        ),
        ("M Shift+MM", [""]),
        ("MM Shift+M", [&without_paths[..]]),
        ("MM Shift+MM", [""]),
        ("EE Shift+P", ["Fill/|Color|=|Position|Rotation|="]),
        ("EE Shift+E", ["Gaussian Blur>|Fill/|Color|=|Rotation|="]),
        ("EE Shift+EE", [""]),
        // (Not pressed in AE; the one before needs it.)
        ("EE Shift+E Shift+E", [EE]),
        ("U Shift+T", ["Gaussian Blur/|Blurriness|Position|Opacity"]),
        ("U Shift+M", [&u_paths[..]]),
        ("U Shift+P U", [""]),
        ("U Shift+U", [""]),
        // The effect goes with what is listed in it, and comes back as E has it.
        ("U Shift+E", ["Position"]),
        ("U Shift+E Shift+E", [&e[..]]),
        (
            "U Shift+EE",
            ["Gaussian Blur>|Fill/|Color|=|Position|Rotation|="],
        ),
        ("S Shift+U", ["Gaussian Blur/|Blurriness|Position|Scale"]),
        ("S Shift+U Shift+U", ["Scale"]),
        ("S Shift+UU", [UU]),
        ("UU Shift+T", [&uu_opacity[..]]),
        ("UU Shift+UU", [""]),
        // The last is gone: the layer is open with nothing below it, and takes more.
        ("P Shift+P", [""]),
        ("P Shift+P P", ["Position"]),
        ("P Shift+P Shift+P", ["Position"]),
        ("P Shift+P Shift+S", ["Scale"]),
        ("P Shift+P UU", [UU]),
        ("P Shift+P `", [""]),
        ("E Shift+E Shift+P", ["Position"]),
        // Twirled open, it hides the row and shows it again.
        (
            "` Shift+P",
            ["Masks/|*|Anchor Point|Scale|Rotation|Opacity"],
        ),
        ("` Shift+M", ["Masks/|Mask 1/|Mask Feather|*"]),
        ("` Shift+P Shift+P", [OPEN]),
        ("` Shift+P P", ["Position"]),
        ("Shift+P `", [OPEN]),
    ];
    check(&mut h, &[layer], &cases);
}

/// A group of a list closed and opened again with its arrow lists all that is in it, whatever
/// the key asked for, an effect's Compositing Options, closed, with the rest (AE 26.2.1). That
/// does not count as listed by a key: F after it lists the feathers.
#[test]
fn a_listed_group_opened_with_its_arrow_lists_all_that_is_in_it() {
    let (mut h, layer) = solid();
    const REST: &str = "Mask Feather|Mask Opacity|Mask Expansion";
    const BLUR: &str = "Blur Dimensions|Repeat Edge Pixels|Compositing Options>";
    let opened = format!("Mask 1/|Mask Path|{REST}|Mask 2/|Mask Path");
    let without_path = format!("Mask 1/|{REST}");
    let blur = format!("Gaussian Blur/|Blurriness|{BLUR}|Position");
    let without_keys = format!("Gaussian Blur/|{BLUR}");
    let masks = format!("Masks/|{MM}|Effects/|*");
    let cases = [
        ("M ^Mask_1", ["Mask 1>|Mask 2/|Mask Path"]),
        ("M ^Mask_1 ^Mask_1", [&opened[..]]),
        ("M ^Mask_1 ^Mask_1 F", [F]),
        ("M ^Mask_1 ^Mask_1 Shift+M", [&without_path[..]]),
        ("M ^Mask_1 ^Mask_1 M", [""]),
        ("M ^Mask_1 ^Mask_1 M M", [M]),
        ("U ^Gaussian_Blur", ["Gaussian Blur>|Position"]),
        ("U ^Gaussian_Blur ^Gaussian_Blur", [&blur[..]]),
        ("U ^Gaussian_Blur ^Gaussian_Blur E", [E]),
        (
            "U ^Gaussian_Blur ^Gaussian_Blur Shift+U",
            [&without_keys[..]],
        ),
        ("UU ^Masks ^Masks", [&masks[..]]),
        ("EE ^Fill ^Fill", ["Fill/|Color|=|*|Rotation|="]),
    ];
    check(&mut h, &[layer], &cases);
}

/// The first of what the key asks for decides: listed, it closes or takes away,
/// whatever else is.
#[test]
fn the_first_property_of_a_key_decides() {
    let (mut h, layer) = solid();
    let second = crate::masks::masks_of(&h.stage, &layer).remove(1);
    h.animate(&second, "path");
    let paths = format!("{M}|{U}");
    check(
        &mut h,
        &[layer],
        &[("U M", [M]), ("U Shift+M", [&paths[..]])],
    );
    let mut h = H::new();
    let layer = h.layer.clone();
    h.run(
        "attr.set",
        json!({"path": layer, "attr": "three_d", "value": {"type": "bool", "value": true}}),
    );
    h.animate(&layer, "transform:rotation_y");
    let cases = [
        ("U", ["Y Rotation"]),
        ("U R", [TURNS]),
        ("U Shift+R", [TURNS]),
    ];
    check(&mut h, &[layer], &cases);
}

#[test]
fn the_keys_on_a_3d_layer_a_camera_a_light_and_a_null() {
    let mut h = H::new();
    let solid = h.layer.clone();
    h.run(
        "attr.set",
        json!({"path": solid, "attr": "three_d", "value": {"type": "bool", "value": true}}),
    );
    h.animate(&solid, "transform:orientation");
    let turned = format!("Position|{TURNS}");
    let cases = [
        ("P", ["Position"]),
        ("R", [TURNS]),
        ("R R", [""]),
        ("RR", [""]),
        ("TT", [""]),
        ("AA", ["Material Options/|*|Metal"]),
        ("AA AA", ["Material Options/|*|Metal"]),
        ("AA P", ["Position"]),
        ("AA A", ["Anchor Point"]),
        ("AA Shift+P", ["Position|Material Options/|*|Metal"]),
        ("AA Shift+AA", [""]),
        ("P Shift+AA", ["Position|Material Options/|*|Metal"]),
        ("P Shift+R", [&turned[..]]),
        ("R Shift+P R", [""]),
        ("S Shift+R Shift+R", ["Scale"]),
        ("U", ["Orientation"]),
        ("U R", [""]),
        ("U Shift+R", [""]),
        ("U Shift+R Shift+R", [TURNS]),
        ("R U", [""]),
        ("` AA", ["Material Options/|*|Metal"]),
    ];
    check(&mut h, &[solid], &cases);

    let camera = h.layer("camera");
    let cases = [
        ("P", ["Position"]),
        ("S", [""]),
        ("T", [""]),
        ("M", [""]),
        ("E", [""]),
        ("R", [TURNS]),
        ("A", ["Point of Interest"]),
        ("AA", ["Camera Options/|Zoom|*"]),
        ("AA AA", ["Camera Options/|Zoom|*"]),
        ("TT", [""]),
        ("PP", [""]),
        ("U", [""]),
        ("UU", ["Transform/|Position"]),
    ];
    check(&mut h, &[camera], &cases);

    let light = h.layer("light");
    let cases = [
        ("P", ["Position"]),
        ("S", [""]),
        ("R", [TURNS]),
        ("A", ["Point of Interest"]),
        ("T", ["Light Options/|Intensity"]),
        ("T T", [""]),
        ("TT", [""]),
        ("AA", ["Light Options/|Intensity|Color|*"]),
        ("T AA", ["Light Options/|Intensity|Color|*"]),
        ("P Shift+T", ["Position|Light Options/|Intensity"]),
        ("U", [""]),
        ("UU", ["Transform/|Position"]),
    ];
    check(&mut h, &[light], &cases);

    let null = h.layer("null");
    let all = "Transform/|Anchor Point|Position|Scale|Rotation|Opacity";
    let cases = [
        ("T", ["Opacity"]),
        ("AA", [""]),
        ("UU", [""]),
        ("U Shift+P", [""]),
        ("UU Shift+P", [""]),
        ("`", [all]),
        (
            "` Shift+P",
            ["Transform/|Anchor Point|Scale|Rotation|Opacity"],
        ),
        ("` Shift+P Shift+P", [all]),
        ("` Shift+P P", ["Position"]),
    ];
    check(&mut h, &[null], &cases);
}

#[test]
fn the_keys_on_sound_and_on_separated_dimensions() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, sound) = super::sound::with_sound(dir.path());
    let cases = [
        ("P", [""]),
        ("L", ["Audio Levels|Waveform>"]),
        ("L L", [""]),
        ("LL", ["Waveform/"]),
        ("LL L", ["Audio Levels|Waveform>"]),
        ("L Shift+L", [""]),
        ("L Shift+LL", ["Audio Levels"]),
        ("LL Shift+L", ["Audio Levels|Waveform/"]),
        ("LL Shift+LL", ["Waveform/"]),
        ("Shift+L", [""]),
        ("U", [""]),
        ("UU", [""]),
    ];
    check(&mut h, &[sound], &cases);

    let mut h = H::new();
    let layer = h.layer.clone();
    h.run(
        "transform.separate_dimensions",
        json!({"layers": [layer], "separated": true}),
    );
    h.animate(&layer, "transform:position_x");
    let cases = [
        ("P", ["X Position|Y Position"]),
        ("PP", [""]),
        ("Shift+P", [""]),
        ("P Shift+S", ["X Position|Y Position|Scale"]),
        ("U", ["X Position"]),
    ];
    check(&mut h, &[layer], &cases);
}

/// Several layers: the one that was selected first decides, or the first that has
/// what the key asks for; Shift passes over the closed ones.
#[test]
fn the_keys_on_several_layers() {
    let mut h = H::new();
    with_effects(&mut h);
    let locked = h.layer.clone();
    h.animate(&locked, POS);
    let second = h.layer("solid");
    h.effect(&second, "ADBE Fill");
    let first = h.layer("solid");
    h.animate(&first, POS);
    h.mask(&first);
    h.run(
        "layer.set_attr",
        json!({"layers": [locked], "attr": "locked", "value": {"type": "bool", "value": true}}),
    );
    let cases = [
        ("P", ["Position", "", ""]),
        ("@0+1 P", ["Position", "Position", ""]),
        ("@0+1 M", ["Mask 1/|Mask Path", "", ""]),
        ("@0+1 E", ["", "Fill>", ""]),
        ("@0+1 U", ["Position", "", ""]),
        // None selected: all of them, a locked one as well.
        ("@ P", ["Position", "Position", "Position"]),
        ("@ U", ["Position", "", "Position"]),
        ("@ E", ["", "Fill>", ""]),
        ("@ L", ["", "", ""]),
        ("@ P P", ["", "", ""]),
        ("P @ P", ["", "", ""]),
        ("@ P @0 P", ["", "Position", "Position"]),
        ("P U", ["", "", ""]),
        // The first has it, the second is closed.
        ("P @0+1 P", ["", "", ""]),
        ("P @0+1 T", ["Opacity", "Opacity", ""]),
        ("P @0+1 S S", ["", "", ""]),
        ("P @0+1 Shift+P", ["", "", ""]),
        ("P @0+1 Shift+S", ["Position|Scale", "", ""]),
        // The other way round.
        ("@1 P @0+1 P", ["Position", "Position", ""]),
        ("@1 P @0+1 Shift+P", ["", "", ""]),
        // Each lists something else.
        ("P @1 S @0+1 P", ["", "", ""]),
        ("P @1 S @0+1 Shift+P", ["", "Scale", ""]),
        ("P @1 S @1+0 P", ["Position", "Position", ""]),
        ("P @1 S @1+0 S", ["", "", ""]),
        ("P @1 S @1+0 T", ["Opacity", "Opacity", ""]),
        ("P @1 S @1+0 Shift+P", ["Position", "Position|Scale", ""]),
        // The second has no mask to ask for; it is twirled open.
        ("M @1+0 M", ["", "", ""]),
        ("@0+1 ` @0 P @0+1 P", ["", "", ""]),
    ];
    check(&mut h, &[first, second, locked], &cases);
}

/// SS lists the selected properties, below all the groups they are in; what is
/// selected stays so, also where the key closes the layer.
#[test]
fn the_keys_leave_the_selection() {
    let (mut h, layer) = solid();
    let position = (layer.clone(), POS.to_owned());
    let selected = vec![position, (layer.clone(), "transform:opacity".to_owned())];
    let keys = vec![h.key(POS, 0.0)];
    let cases = [
        ("P", "Position"),
        ("P P", ""),
        ("P S", "Scale"),
        ("P Shift+P", ""),
        ("U", U),
        ("U U", ""),
        ("S", "Scale"),
        ("S S", ""),
        ("RR", ""),
        ("SS", "Transform/|Position|Opacity"),
        ("SS S", "Scale"),
        ("P SS", "Transform/|Position|Opacity"),
        ("P Shift+SS", ""),
        ("SS Shift+SS", ""),
    ];
    for (pressed, want) in cases {
        {
            let session = h.session();
            let mut s = session.lock();
            s.selected_layers = vec![layer.clone()];
            s.reveal.clear();
            s.selected_props = selected.clone();
            s.selected_keys = keys.clone();
        }
        let mut tl = TimelinePanel::default();
        press_keys(&mut h, &mut tl, &[], pressed);
        assert_eq!(listed(&h, &mut tl, &layer), want, "{pressed}");
        let session = h.session();
        let s = session.lock();
        assert_eq!(s.selected_props, selected, "{pressed}");
        assert_eq!(s.selected_keys, keys, "{pressed}");
    }
}

/// The arrow of an effect E lists opens what is in it, and closes it.
#[test]
fn an_effect_e_lists_opens_with_its_arrow() {
    let (mut h, layer) = solid();
    h.session().lock().selected_layers = vec![layer.clone()];
    let mut tl = TimelinePanel::default();
    press_keys(&mut h, &mut tl, &[], "E");
    let click = |h: &mut H, tl: &mut TimelinePanel| {
        h.frame(tl, Vec::new(), Modifiers::NONE);
        let fill = |g: &&(String, Pos2, Pos2)| g.0.to_lowercase().contains("fill");
        let at = tl.last_groups.iter().find(fill).expect("Fill").1;
        h.click(tl, at, Modifiers::NONE);
    };
    click(&mut h, &mut tl);
    let open = listed(&h, &mut tl, &layer);
    assert!(open.starts_with("Gaussian Blur>|Fill/|"), "{open}");
    assert!(open.contains("|Color|"), "{open}");
    click(&mut h, &mut tl);
    assert_eq!(listed(&h, &mut tl, &layer), E);
}

/// Animation ▸ Add Expression (Alt+Shift+=, Alt+click on a stopwatch): AE opens
/// the layer down to the one property; where a key's list is open the property
/// joins it; several properties open nothing, and taking it away closes nothing.
#[test]
fn an_expression_that_is_added_opens_the_way_to_it() {
    let (mut h, layer) = solid();
    let blur = bae_motion::effect::effects_of(&h.stage, &layer).remove(0);
    let mask = crate::masks::masks_of(&h.stage, &layer).remove(0);
    let opacity = (layer.clone(), "transform:opacity".to_owned());
    let position = (layer.clone(), POS.to_owned());
    let open = "Masks>|Effects>|Transform/|Anchor Point|Position|Scale|Rotation|Opacity|=";
    let grouped = format!("{UU}|Opacity|=");
    let feather = (mask, "feather".to_owned());
    let blurriness = (blur, "param:0001".to_owned());
    let cases = [
        ("", vec![&opacity], open),
        ("P", vec![&opacity], "Position|Opacity|="),
        ("P", vec![&position], "Position|="),
        (
            "U",
            vec![&opacity],
            "Gaussian Blur/|Blurriness|Position|Opacity|=",
        ),
        ("UU", vec![&opacity], &grouped[..]),
        (
            "",
            vec![&feather],
            "Masks/|Mask 1/|Mask Path|Mask Feather|=|Mask Opacity|Mask Expansion|Mask 2>|Effects>|Transform>",
        ),
        (
            "",
            vec![&blurriness],
            "Masks>|Effects/|Gaussian Blur/|Blurriness|=|*|Fill>|Transform>",
        ),
        ("", vec![&position, &opacity], ""),
        ("P", vec![&position, &opacity], "Position"),
    ];
    for (keys, chosen, want) in cases {
        let session = h.session();
        {
            let mut s = session.lock();
            s.selected_layers = vec![layer.clone()];
            s.reveal.clear();
            s.open_expressions.clear();
        }
        let mut tl = TimelinePanel::default();
        h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        if !keys.is_empty() {
            press_keys(&mut h, &mut tl, &[], keys);
        }
        session.lock().selected_props = chosen.iter().map(|p| (*p).clone()).collect();
        let mut add = |h: &mut H| {
            let r = h.action(&mut tl, Invocation::new(ids::ADD_EXPRESSION));
            assert_eq!(r.invocations.len(), 1);
            h.apply(&r);
            h.frame(&mut tl, Vec::new(), Modifiers::NONE);
            listed(h, &mut tl, &layer)
        };
        let got = add(&mut h);
        let same = match want.split_once('*') {
            Some((first, last)) => got.starts_with(first) && got.ends_with(last),
            None => got == want,
        };
        assert!(same, "{keys} {chosen:?}\n  AE:  {want}\n  BAE: {got}");
        // The same command again: only its text goes, the last one that is open.
        let (rest, after) = got.rsplit_once("|=").unwrap_or((&got, ""));
        assert_eq!(
            add(&mut h),
            format!("{rest}{after}"),
            "taken away: {keys} {chosen:?}"
        );
    }
}

/// A script that sets an expression changes nothing in the Timeline (AE).
#[test]
fn an_expression_from_a_script_opens_nothing() {
    let (mut h, layer) = solid();
    let mut tl = TimelinePanel::default();
    h.session().lock().selected_layers = vec![layer.clone()];
    h.express(&layer, "transform:opacity");
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    assert_eq!(listed(&h, &mut tl, &layer), "");
    press_keys(&mut h, &mut tl, &[], "P");
    h.express(&layer, "transform:scale");
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    assert_eq!(listed(&h, &mut tl, &layer), "Position");
}

/// The text of the new expression is in view, whatever the rows were scrolled to.
#[test]
fn a_new_expression_is_scrolled_to() {
    let mut h = H::new();
    let last = h.layer.clone();
    for _ in 0..60 {
        h.layer("solid");
    }
    let first = query::comp_layers(&h.stage, &h.comp).remove(0);
    let mut tl = TimelinePanel::default();
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    for layer in [&last, &first] {
        h.session().lock().selected_props = vec![(layer.clone(), "transform:opacity".into())];
        let r = h.action(&mut tl, Invocation::new(ids::ADD_EXPRESSION));
        h.apply(&r);
        for _ in 0..2 {
            h.frame(&mut tl, Vec::new(), Modifiers::NONE);
        }
        assert!(tl.last_expr.iter().any(|e| e.0 == *layer), "{layer}");
        assert!(h.session().lock().focus_expression.is_none(), "{layer}");
    }
}

/// 1000 layers with a keyframe and an effect, none selected: how long a key takes
/// until the rows are there, and a frame of playback with them. Run with
/// `cargo test --release -p bae-ui-motion reveal_keys_cost -- --ignored --nocapture`.
#[test]
#[ignore = "benchmark"]
fn reveal_keys_cost() {
    let mut h = H::new();
    with_effects(&mut h);
    h.tessellate = true;
    let mut layers = vec![h.layer.clone()];
    layers.extend((1..1000).map(|_| h.layer("solid")));
    for layer in &layers {
        h.animate(layer, POS);
        h.effect(layer, "ADBE Gaussian Blur 2");
    }
    h.session().lock().selected_layers.clear();
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    let mut tl = TimelinePanel::default();
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1000.0;
    let press = |h: &mut H, tl: &mut TimelinePanel, label: &str, what: &str| {
        let rounds: Vec<f64> = (0..5)
            .map(|_| {
                let params = json!({"what": what, "add": false});
                // (Long after the one before: a second press closes them.)
                std::thread::sleep(std::time::Duration::from_millis(500));
                let t = std::time::Instant::now();
                h.action(tl, Invocation::with_params(ids::REVEAL, params));
                h.frame(tl, Vec::new(), Modifiers::NONE);
                ms(t)
            })
            .collect();
        eprintln!("PERF {label}, opens and closes in turn: {rounds:.1?} ms");
        let t = std::time::Instant::now();
        for frame in 0..60 {
            h.session()
                .lock()
                .set_time(&info, Time::from_seconds(f64::from(frame) / 30.0));
            h.frame(tl, Vec::new(), Modifiers::NONE);
        }
        eprintln!("PERF {label}, a frame of playback: {:.2} ms", ms(t) / 60.0);
    };
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    press(&mut h, &mut tl, "P", "transform:position");
    press(&mut h, &mut tl, "E", "effects");
    press(&mut h, &mut tl, "U", "animated");
}
