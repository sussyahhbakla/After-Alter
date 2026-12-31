//! AE 26 disk parameter IDs, order and scripting units.
use super::{Kind, Stylize};
use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use bae_model::{ParamKind, Value};
use std::sync::Arc;

pub(in crate::effects::spatial) fn options_zh(
    match_name: &str,
    id: u32,
) -> Option<&'static [&'static str]> {
    Some(match (match_name, id) {
        ("ADBE Cartoonify", 1) => &["填充", "边缘", "填充及边缘"],
        ("ADBE Roughen Edges", 1) => &[
            "粗糙化",
            "颜色粗糙化",
            "剪切",
            "刺状",
            "生锈",
            "生锈颜色",
            "影印",
            "影印颜色",
        ],
        ("ADBE Radial Shadow", 6) => &["常规", "玻璃边缘"],
        _ => return None,
    })
}

fn param(
    mut def: DefBuilder,
    id: u32,
    en: &str,
    zh: &str,
    kind: ParamKind,
    value: Value,
) -> DefBuilder {
    def.push(id, en, zh, kind, Some(value));
    def
}

fn emboss(match_name: &str, name: &str) -> DefBuilder {
    param(
        DefBuilder::new(match_name, name, "Stylize"),
        1,
        "Direction",
        "方向",
        ParamKind::Angle,
        Value::Float(45.),
    )
    .slider(2, "Relief", "起伏", 1., [0., 1000.], [0., 10.], 2, "pixels")
    .slider(
        3,
        "Contrast",
        "对比度",
        100.,
        [0., 32767.],
        [0., 500.],
        1,
        "none",
    )
    .slider(
        4,
        "Blend With Original",
        "与原始图像混合",
        0.,
        [0., 100.],
        [0., 100.],
        1,
        "percent",
    )
}

fn cartoon() -> DefBuilder {
    DefBuilder::stored("ADBE Cartoonify")
}

fn roughen() -> DefBuilder {
    DefBuilder::stored("ADBE Roughen Edges")
}

fn tile() -> DefBuilder {
    DefBuilder::stored("ADBE Tile")
}

fn radial_shadow() -> DefBuilder {
    DefBuilder::stored("ADBE Radial Shadow")
}

pub(crate) fn stylize_builtins() -> [Builtin; 5] {
    [
        (
            Kind::Emboss,
            emboss("ADBE Emboss", "Emboss"),
            "emboss",
            "浮雕",
        ),
        (
            Kind::ColorEmboss,
            emboss("ADBE Color Emboss", "Color Emboss"),
            "color-emboss",
            "彩色浮雕",
        ),
        (Kind::Cartoon, cartoon(), "cartoon", "卡通"),
        (Kind::Roughen, roughen(), "roughen-edges", "毛边"),
        (
            Kind::Tile,
            tile().reference_points(),
            "motion-tile",
            "动态拼贴",
        ),
    ]
    .map(|(kind, def, id, zh)| builtin(kind, def, id, zh))
}

pub(crate) fn radial_shadow_builtin() -> Builtin {
    builtin(
        Kind::RadialShadow,
        radial_shadow().reference_points(),
        "radial-shadow",
        "径向阴影",
    )
}

fn builtin(kind: Kind, def: DefBuilder, id: &str, zh: &str) -> Builtin {
    let (def, names) = def.build();
    rust_builtin((Arc::new(Stylize { def, kind }), names), id, zh, &[id, zh])
}
