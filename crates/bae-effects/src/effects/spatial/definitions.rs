//! AE 26 match names, disk IDs, parameter order and scripting units.
use super::{Kind, Spatial};
use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use bae_model::{ParamKind, Value};
use std::sync::Arc;

fn param(
    mut b: DefBuilder,
    id: u32,
    en: &str,
    zh: &str,
    kind: ParamKind,
    value: Value,
) -> DefBuilder {
    b.push(id, en, zh, kind, Some(value));
    b
}

fn radial() -> DefBuilder {
    DefBuilder::stored("ADBE Radial Blur")
}

fn unsharp() -> DefBuilder {
    DefBuilder::stored("ADBE Unsharp Mask2")
}

fn shadow() -> DefBuilder {
    DefBuilder::stored("ADBE Drop Shadow")
}

impl DefBuilder {
    pub(crate) fn angle(self, id: u32, en: &str, zh: &str, degrees: f64) -> Self {
        param(self, id, en, zh, ParamKind::Angle, Value::Float(degrees))
    }
}

fn glow() -> DefBuilder {
    DefBuilder::stored("ADBE Glo2")
}

fn make((kind, b, id, zh): (Kind, DefBuilder, &str, &str)) -> Builtin {
    let (mut def, names) = b.build();
    if kind == Kind::RadialWipe {
        // The default centre is a fraction of the layer (its middle).
        def.params[2].flags.relative_default = true;
    }
    if kind == Kind::Radial {
        let control = &mut def.params[0];
        control.flags.hidden = true;
        control.flags.cannot_animate = true;
        control.flags.custom_ui = true;
    }
    rust_builtin((Arc::new(Spatial { kind, def }), names), id, zh, &[id, zh])
}

pub(crate) fn blur_sharpen() -> [Builtin; 3] {
    [
        (
            Kind::Directional,
            DefBuilder::new("ADBE Motion Blur", "Directional Blur", "Blur & Sharpen")
                .angle(1, "Direction", "方向", 90.)
                .slider(
                    2,
                    "Blur Length",
                    "模糊长度",
                    10.,
                    [0., 1000.],
                    [0., 100.],
                    1,
                    "pixels",
                ),
            "directional-blur",
            "定向模糊",
        ),
        (
            Kind::Radial,
            radial().reference_points(),
            "radial-blur",
            "径向模糊",
        ),
        (Kind::Unsharp, unsharp(), "unsharp-mask", "钝化蒙版"),
    ]
    .map(make)
}

pub(crate) fn stylize() -> [Builtin; 2] {
    let mosaic = DefBuilder::new("ADBE Mosaic", "Mosaic", "Stylize")
        .int(1, "Horizontal Blocks", "水平块", 10, [1, 4000])
        .int(2, "Vertical Blocks", "垂直块", 10, [1, 4000])
        .checkbox(3, "Sharp Colors", "锐化颜色", false);
    [
        (Kind::Mosaic, mosaic, "mosaic", "马赛克"),
        (Kind::Glow, glow(), "glow", "发光"),
    ]
    .map(make)
}

pub(crate) fn transition() -> [Builtin; 3] {
    let number = |b: DefBuilder, id, en, zh, value, range| {
        b.slider(id, en, zh, value, range, range, 2, "none")
    };
    let completion = |b| number(b, 1, "Transition Completion", "过渡完成", 0., [0., 100.]);
    let linear = completion(DefBuilder::new(
        "ADBE Linear Wipe",
        "Linear Wipe",
        "Transition",
    ))
    .angle(2, "Wipe Angle", "擦除角度", 90.);
    let linear = number(linear, 3, "Feather", "羽化", 0., [0., 32000.]);
    let blinds = completion(DefBuilder::new(
        "ADBE Venetian Blinds",
        "Venetian Blinds",
        "Transition",
    ))
    .angle(2, "Direction", "方向", 0.);
    let blinds = number(blinds, 3, "Width", "宽度", 20., [1., 32000.]);
    let blinds = number(blinds, 4, "Feather", "羽化", 0., [0., 32000.]);
    let radial = completion(DefBuilder::new(
        "ADBE Radial Wipe",
        "Radial Wipe",
        "Transition",
    ))
    .angle(2, "Start Angle", "起始角度", 0.);
    let radial = param(
        radial,
        3,
        "Wipe Center",
        "擦除中心",
        ParamKind::Point,
        Value::Vec2([0.5, 0.5]),
    )
    .popup(
        4,
        "Wipe",
        "擦除",
        1,
        &["Clockwise", "Counterclockwise", "Both"],
    );
    let radial = number(radial, 5, "Feather", "羽化", 0., [0., 32000.]);
    [
        (Kind::LinearWipe, linear, "linear-wipe", "线性擦除"),
        (Kind::VenetianBlinds, blinds, "venetian-blinds", "百叶窗"),
        (Kind::RadialWipe, radial, "radial-wipe", "径向擦除"),
    ]
    .map(make)
}

pub(crate) fn perspective() -> Builtin {
    make((Kind::Shadow, shadow(), "drop-shadow", "投影"))
}
