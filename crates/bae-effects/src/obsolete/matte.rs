//! Refine Matte's first controls drive the second's.
use super::*;
use crate::catalog::DefBuilder;

pub(super) fn register(target: &Builtin, out: &mut Vec<Builtin>) {
    let fx = match target.info.match_name.as_str() {
        "ADBE RefineMatte2" => refine(target),
        _ => return,
    };
    out.push(fx);
}

fn refine(target: &Builtin) -> Builtin {
    let mut alias = Definition::inherit(
        target,
        "ADBE RefineMatte",
        "refine-key-legacy",
        "Refine Matte",
        "调整遮罩",
    );
    (alias.def, alias.info.param_names_zh) = DefBuilder::stored("ADBE RefineMatte").build();
    alias.info.param_options_zh.clear();

    alias.finish(target, Some(map_refine))
}

fn map_refine(p: Params<'_>) -> Translation<'_> {
    // Both generations share the decontamination and shutter controls.
    Translation::patch(
        p,
        [
            (24, Some(Value::Bool(false))),
            (27, Some(Value::Float(p.f(5)))),
            (36, Some(Value::Float(p.f(6)))),
            (33, Some(Value::Float(-p.f(15)))),
            (35, Some(Value::Int(if p.f(16) > 0. { 3 } else { 1 }))),
            (29, Some(Value::Float(p.f(16)))),
            (8, Some(Value::Bool(p.b(8)))),
        ],
    )
}
