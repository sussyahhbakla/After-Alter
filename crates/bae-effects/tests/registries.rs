//! An app with the effects' module, and no interface, reads and writes the effects of AE
//! projects and evaluates expressions that name an effect's parameters. Its own test binary:
//! the effects are published process-wide.

use bae_anim::evaluate_attribute;
use bae_effects::{EffectsModule, registries};
use bae_model::{
    AttrSpec, AuthorId, Expression, Op, PrimPath, PrimType, Stage, Time, Transaction, Value,
};

const BLUR: &str = "ADBE Gaussian Blur 2";
const LAYER: &str = "/comps/main/layers/a";

fn p(s: &str) -> PrimPath {
    PrimPath::new(s).unwrap()
}

fn prim(tx: &mut Transaction<'_>, path: &str, prim_type: PrimType) {
    tx.apply(Op::CreatePrim {
        path: p(path),
        specifier: Default::default(),
        prim_type: Some(prim_type),
        index: None,
    })
    .unwrap();
}

fn set(tx: &mut Transaction<'_>, path: &str, attr: &str, spec: AttrSpec) {
    tx.apply(Op::SetAttr {
        path: p(path),
        attr: attr.into(),
        spec: Some(spec),
    })
    .unwrap();
}

fn text(s: &str) -> AttrSpec {
    AttrSpec::with_value(Value::String(s.into()))
}

#[test]
fn effects_are_found_by_name_without_an_interface() {
    let mut app = bae_app::AppBuilder::new();
    app.add_module(EffectsModule);
    app.build();

    // As the readers and writers of `.aep` ask, without the app at hand.
    let lookup = registries::ae_effect_lookup(&bae_app::Resources::default());
    let blur = lookup(BLUR).expect("Gaussian Blur");
    assert_eq!(blur.params[0].name, "Blurriness");
    assert!(lookup("Nobody's Effect").is_none());

    // What an AE project has left of a plug-in's long name, for its parameters' names too.
    let name = "com.example.lights-and-glows/lamp";
    let def = bae_model::EffectDef {
        match_name: name.into(),
        name: "Lamp".into(),
        params: blur.params.clone(),
        plugin: None,
        ..blur.clone()
    };
    let all = registries::global().unwrap();
    let owner = bae_app::Owner::plugin("test");
    all.defs.register(owner, name, def).unwrap();
    let short = bae_model::effect::ae_name(name);
    assert_eq!(lookup(short).expect("Lamp").match_name, name);
    let names = registries::ParamNames(all);
    assert_eq!(
        bae_anim::EffectParams::id(&names, short, "Blurriness"),
        Some(1)
    );

    let mut stage = Stage::new();
    let author = AuthorId::new("user:test").unwrap();
    stage.transact::<_, bae_model::ModelError>(&author, "scene", |tx| {
    prim(tx, "/comps", PrimType::FOLDER);
    prim(tx, "/comps/main", PrimType::COMP);
    prim(tx, "/comps/main/layers", PrimType::FOLDER);
    prim(tx, LAYER, PrimType::LAYER);
    set(
        tx,
        LAYER,
        "kind",
        AttrSpec::with_value(Value::Enum("null".into())),
    );
    prim(tx, &format!("{LAYER}/effects"), PrimType::FOLDER);
    let effect = format!("{LAYER}/effects/blur");
    prim(tx, &effect, PrimType::EFFECT);
    set(tx, &effect, "match_name", text(BLUR));
    set(tx, &effect, "name", text("Soft"));
    set(
        tx,
        &effect,
        "param:0001",
        AttrSpec::with_value(Value::Float(12.0)),
    );
    // By its English name, its Chinese one and its place.
    let source =
        r#"effect("Soft")("Blurriness") + effect("Soft")("模糊度") * 10 + effect("Soft")(1) * 100"#;
    let spec = AttrSpec {
        value: Some(Value::Float(0.0)),
        expression: Some(Expression::new(source)),
        ..Default::default()
    };
    set(tx, LAYER, "transform:rotation", spec);
        Ok(())
    }).unwrap();
    let turned = evaluate_attribute(&stage, &p(LAYER), "transform:rotation", Time::ZERO);
    assert_eq!(turned.unwrap(), Value::Float(12.0 * 111.0));
}
