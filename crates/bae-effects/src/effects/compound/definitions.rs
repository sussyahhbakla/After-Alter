use std::sync::Arc;

use super::{Compound, Mode};
use crate::{Builtin, catalog::DefBuilder, rust_builtin};

fn builtin(mode: Mode, b: DefBuilder, id: &str, zh: &str) -> Builtin {
    let (def, names) = b.build();
    rust_builtin((Arc::new(Compound { def, mode }), names), id, zh, &[id, zh])
}

pub(crate) fn gradient() -> Builtin {
    builtin(
        Mode::Gradient,
        DefBuilder::stored("ADBE Gradient Wipe"),
        "gradient-wipe",
        "渐变擦除",
    )
}

pub(crate) fn displacement() -> Builtin {
    builtin(
        Mode::Displacement,
        DefBuilder::stored("ADBE Displacement Map"),
        "displacement-map",
        "置换图",
    )
}

pub(crate) fn compound_blur() -> Builtin {
    builtin(
        Mode::Blur,
        DefBuilder::stored("ADBE Compound Blur"),
        "compound-blur",
        "复合模糊",
    )
}

pub(crate) fn texturize() -> Builtin {
    let b = DefBuilder::stored("ADBE Texturize");
    builtin(Mode::Texturize, b, "texturize", "纹理化")
}

pub(crate) fn fill() -> Builtin {
    let b = DefBuilder::stored("ADBE Fill");
    builtin(Mode::Fill, b, "fill", "填充")
}
