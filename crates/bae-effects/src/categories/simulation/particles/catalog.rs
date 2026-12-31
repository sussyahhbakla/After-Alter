use super::{Kind, Simulation};
use crate::{Builtin, catalog::DefBuilder, rust_builtin};
use bae_model::{ParamKind, Value};
use std::sync::Arc;

pub(super) fn builtin(kind: Kind) -> Builtin {
    let (id, name, zh) = match kind {
        Kind::Classic => (
            "CC PS Classic",
            "CC PS Classic (obsolete)",
            "CC PS Classic (obsolete)",
        ),
        Kind::Glue => unreachable!("generate/cc.rs has its controls"),
        Kind::ClassicLe => (
            "CC PS LE Classic",
            "CC PS LE Classic (obsolete)",
            "CC PS LE Classic (obsolete)",
        ),
        Kind::World => (
            "CC Particle World",
            "CC Particle World",
            "CC Particle World",
        ),
        Kind::Systems => (
            "CC Particle Systems II",
            "CC Particle Systems II",
            "CC Particle Systems II",
        ),

        Kind::Playground => ("ADBE Playgnd", "Particle Playground", "粒子运动场"),
        Kind::Ball => ("CC Ball Action", "CC Ball Action", "CC Ball Action"),
        Kind::Mercury => ("CC Mr. Mercury", "CC Mr. Mercury", "CC Mr. Mercury"),
        Kind::Hair => ("CC Hair", "CC Hair", "CC Hair"),
        Kind::Wave => ("APC Wave World", "Wave World", "波形环境"),
        Kind::Caustics => ("APC Caustics", "Caustics", "焦散"),
        Kind::Foam => ("APC Foam", "Foam", "泡沫"),
        Kind::Rain => ("CSRainfall", "CC Rainfall", "CC Rainfall"),
        Kind::Snow => ("CSSnowfall", "CC Snowfall", "CC Snowfall"),
        Kind::Bubbles => ("CC Bubbles", "CC Bubbles", "CC Bubbles"),
        Kind::Drizzle => ("CC Drizzle", "CC Drizzle", "CC Drizzle"),
        Kind::Stars => ("CC Star Burst", "CC Star Burst", "CC Star Burst"),
        Kind::Scatter => ("CC Scatterize", "CC Scatterize", "CC Scatterize"),
        Kind::Polly => ("CC Pixel Polly", "CC Pixel Polly", "CC Pixel Polly"),
        Kind::Shatter => ("APC Shatter", "Shatter", "碎片"),
        Kind::Cards => ("APC CardDanceCam", "Card Dance", "卡片动画"),
    };
    let category = if matches!(kind, Kind::Classic | Kind::ClassicLe) {
        "Obsolete"
    } else {
        "Simulation"
    };
    let mut builder = DefBuilder::new(id, name, category);
    let mut localized = Vec::new();
    for line in crate::packed::text(id).lines() {
        let (row, options) = line.rsplit_once('\t').unwrap();
        builder.push_row(row);
        let param = builder.last();
        let param_id = param.id;
        if matches!(param.kind, ParamKind::Popup { .. }) {
            localized.push((param_id, options.split('|').map(str::to_owned).collect()));
        }
        if matches!(param.kind, ParamKind::Layer)
            && matches!(
                id,
                "ADBE Playgnd" | "CC Hair" | "APC Foam" | "APC Wave World" | "APC Caustics"
            )
        {
            builder = builder.layer_stage(param_id);
        }
    }
    let (mut def, names) = builder.reference_points().build();
    if kind == Kind::Caustics
        && let Some(stage) = def
            .params
            .iter_mut()
            .find(|p| p.id == crate::catalog::layer_stage_id(10))
    {
        stage.default = Some(Value::Int(3));
    }
    let slug = name
        .trim_end_matches(" (obsolete)")
        .to_ascii_lowercase()
        .replace('.', "")
        .replace(' ', "-");
    let mut result = rust_builtin(
        (Arc::new(Simulation { def, kind }), names),
        &slug,
        zh,
        &["simulation", "模拟", "粒子"],
    );
    result.info.param_options_zh = localized;
    result
}
