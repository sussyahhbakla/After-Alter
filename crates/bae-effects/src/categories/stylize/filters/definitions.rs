use super::*;
use crate::catalog::DefBuilder;

fn cc_kaleida() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Kaleida").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                mode: 0,
                def,
                shader: &CC_KALEIDA,
                read: source_bounds,
                inputs: &[],
                bounds: unchanged,
            }),
            labels,
        ),
        "cc-kaleida",
        "CC Kaleida",
        &["cc-kaleida", "万花筒"],
    );
    effect.info.param_options_zh.push((
        3,
        [
            "Unfold",
            "Wheel",
            "Fish Head",
            "Can Meas",
            "Flip Flop",
            "Flower",
            "Dia Cross",
            "Flipper",
            "Starlish",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn cc_repetile() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC RepeTile").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                mode: 0,
                def,
                shader: &CC_REPETILE,
                read: repeat_input,
                inputs: &[],
                bounds: repeat_bounds,
            }),
            labels,
        ),
        "cc-repetile",
        "CC RepeTile",
        &["cc-repetile", "平铺"],
    );
    effect.info.param_options_zh.push((
        5,
        [
            "Repeat",
            "Checker Flip H",
            "Checker Flip V",
            "Unfold",
            "Checker 180 deg",
            "Checker Flip 45 deg",
            "Checker 90 deg CCW",
            "Checker 90 deg CW",
            "Rosette",
            "Random",
            "None",
            "(-",
            "Turn CW",
            "Turn CCW",
            "Twist",
            "Slide",
            "Brick",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

fn cc_glass() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Glass").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Bumped(
                Sampled {
                    lights: Some(23),
                    mode: 0,
                    def,
                    shader: &CC_GLASS,
                    read: glass_input,
                    inputs: &[(2, true)],
                    bounds: unchanged,
                },
                true,
            )),
            labels,
        ),
        "cc-glass",
        "CC Glass",
        &["cc-glass", "玻璃"],
    );
    effect.info.param_options_zh.push((
        3,
        ["Red", "Green", "Blue", "Alpha", "Luminance", "Lightness"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect.info.param_options_zh.push((
        23,
        ["Effect Light", "AE Lights"].map(str::to_owned).to_vec(),
    ));
    effect.info.param_options_zh.push((
        11,
        ["Distant Light", "Point Light"].map(str::to_owned).to_vec(),
    ));
    effect
}

pub(crate) fn entries() -> Vec<Builtin> {
    vec![cc_kaleida(), cc_repetile(), cc_glass()]
}
