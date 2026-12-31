use super::*;
use crate::catalog::DefBuilder;

fn cc_sphere() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Sphere").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                mode: 0,
                def,
                shader: &CC_SPHERE,
                read: source_bounds,
                inputs: &[(22, true)],
                bounds: sphere_bounds,
            }),
            labels,
        ),
        "cc-sphere",
        "CC Sphere",
        &["cc-sphere", "球体"],
    );
    effect.info.param_options_zh.push((
        26,
        ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect
        .info
        .param_options_zh
        .push((8, ["Full", "Outside", "Inside"].map(str::to_owned).to_vec()));
    effect
}

fn cc_cylinder() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Cylinder").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Viewed(Sampled {
                lights: None,
                mode: 0,
                def,
                shader: &CC_CYLINDER,
                read: source_bounds,
                inputs: &[],
                bounds: unchanged,
            })),
            labels,
        ),
        "cc-cylinder",
        "CC Cylinder",
        &["cc-cylinder", "圆柱体"],
    );
    effect.info.param_options_zh.push((
        27,
        ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"]
            .map(str::to_owned)
            .to_vec(),
    ));
    effect.info.param_options_zh.push((
        13,
        ["Full", "Outside", "Inside"].map(str::to_owned).to_vec(),
    ));
    effect
}

fn cc_spotlight() -> Builtin {
    let (def, labels) = DefBuilder::stored("CC Spotlight").build();
    let mut effect = rust_builtin(
        (
            Arc::new(Sampled {
                lights: None,
                mode: 0,
                def,
                shader: &CC_SPOTLIGHT,
                read: unchanged,
                inputs: &[(9, true)],
                bounds: unchanged,
            }),
            labels,
        ),
        "cc-spotlight",
        "CC Spotlight",
        &["cc-spotlight", "聚光灯"],
    );
    effect.info.param_options_zh.push((
        8,
        [
            "Light Only",
            "Light Add",
            "Light Add+",
            "Light Shadow",
            "(-",
            "Gel Only",
            "Gel Add",
            "Gel Add+",
            "Gel Shadow",
        ]
        .map(str::to_owned)
        .to_vec(),
    ));
    effect
}

pub(crate) fn entries() -> Vec<Builtin> {
    vec![cc_sphere(), cc_cylinder(), cc_spotlight()]
}
