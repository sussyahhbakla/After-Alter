//! Edit > Clear, Backspace and Delete all invoke motion.delete.
use super::*;
use crate::actions::ids;
use bae_model::{effect::param_attr, layer_styles};

fn clear(h: &mut H, tl: &mut TimelinePanel, layer: &PrimPath) -> bool {
    let r = h.action(tl, Invocation::new(ids::DELETE));
    assert!(r.invocations.iter().all(|i| i.id != "layer.delete"));
    h.apply(&r);
    assert!(h.stage.has_prim(layer));
    !r.invocations.is_empty()
}

fn group(h: &mut H, layer: &PrimPath, parents: &[&str], id: &str) -> bool {
    let mut tl = TimelinePanel::default();
    tl.expanded.insert(layer.to_string());
    for parent in parents {
        tl.expanded.insert(format!("{layer}#{parent}"));
    }
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let name = tl.last_groups.iter().find(|r| r.0 == id).unwrap().2;
    h.click(&mut tl, name, Modifiers::NONE);
    assert!(h.session().lock().selected_groups.iter().any(|g| g == id));
    clear(h, &mut tl, layer)
}

fn styled() -> (H, PrimPath, PrimPath) {
    let mut h = H::new();
    let layer = h.layer.clone();
    for style in ["dropShadow", "outerGlow"] {
        h.run(
            "layer.styles",
            json!({"layers": [layer], "operation": "add", "style": style}),
        );
    }
    let path = layer.child(layer_styles::PRIM).unwrap();
    (h, layer, path)
}

#[test]
fn outer_glow_only_and_undo() {
    let (mut h, layer, path) = styled();
    let opacity = param_attr(302);
    h.run(
        "attr.set_expression",
        json!({"path": path, "attr": opacity, "source": "value"}),
    );
    let before = query::attr_spec(&h.stage, &path, &opacity).unwrap().clone();
    group(
        &mut h,
        &layer,
        &["styles"],
        &format!("{layer}#styles#outerGlow"),
    );
    assert!(query::attr_spec(&h.stage, &path, &param_attr(100)).is_some());
    assert!(query::attr_spec(&h.stage, &path, &param_attr(300)).is_none());
    assert!(query::attr_spec(&h.stage, &path, &opacity).is_none());
    h.undo();
    assert_eq!(query::attr_spec(&h.stage, &path, &opacity), Some(&before));
}

#[test]
fn layer_styles() {
    let (mut h, layer, path) = styled();
    group(&mut h, &layer, &[], &format!("{layer}#styles"));
    assert!(!h.stage.has_prim(&path));
    h.undo();
    assert!(h.stage.has_prim(&path));
}

#[test]
fn blending_options() {
    let (mut h, layer, _) = styled();
    let id = format!("{layer}#styles#blendingOptions");
    assert!(!group(&mut h, &layer, &["styles"], &id));
}

#[test]
fn transform() {
    let mut h = H::new();
    let layer = h.layer.clone();
    assert!(!group(&mut h, &layer, &[], &format!("{layer}#transform")));
}

#[test]
fn unknown_or_stale_row() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let mut tl = h.bars();
    h.session().lock().selected_groups = vec![format!("{layer}#future")];
    assert!(!clear(&mut h, &mut tl, &layer));
}

fn mask(h: &mut H) -> PrimPath {
    path(
        &h.run(
            "mask.create",
            json!({"layer": h.layer, "kind": "rect", "position": [10, 10], "size": [20, 20]}),
        )["mask"],
    )
}

#[test]
fn masks_group() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let pair = [mask(&mut h), mask(&mut h)];
    group(&mut h, &layer, &[], &format!("{layer}#masks"));
    assert!(pair.iter().all(|m| !h.stage.has_prim(m)));
    h.undo();
    assert!(pair.iter().all(|m| h.stage.has_prim(m)));
}

#[test]
fn a_mask_and_its_group_are_cleared_once() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let item = mask(&mut h);
    let mut tl = h.bars();
    h.session().lock().selected_groups = vec![format!("{layer}#masks"), format!("{layer}#{item}")];
    let r = h.action(&mut tl, Invocation::new(ids::DELETE));
    assert_eq!(r.invocations[0].params["prims"], json!([item]));
    h.apply(&r);
    assert!(h.stage.has_prim(&layer) && !h.stage.has_prim(&item));
    h.undo();
    assert!(h.stage.has_prim(&item));
}

#[test]
fn single_mask() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let m = mask(&mut h);
    let other = mask(&mut h);
    group(&mut h, &layer, &["masks"], &format!("{layer}#{m}"));
    assert!(!h.stage.has_prim(&m) && h.stage.has_prim(&other));
}

#[test]
fn effects_group() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let effect = layers::slider(&mut h);
    group(&mut h, &layer, &[], &format!("{layer}#effects"));
    assert!(!h.stage.has_prim(&effect));
}

#[test]
fn single_effect() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let effect = layers::slider(&mut h);
    group(&mut h, &layer, &["effects"], &format!("{layer}#{effect}"));
    assert!(!h.stage.has_prim(&effect));
}

#[test]
fn contents_group_item() {
    let mut h = H::new();
    let item = h.run(
        "shape.add",
        json!({"comp": h.comp, "kind": "rect", "position": [0, 0], "size": [100, 50]}),
    );
    let (layer, shape) = (path(&item["layer"]), path(&item["group"]));
    group(&mut h, &layer, &["contents"], &format!("{layer}#{shape}"));
    assert!(!h.stage.has_prim(&shape));
}

#[test]
fn all_shape_contents() {
    let mut h = H::new();
    let item = h.run(
        "shape.add",
        json!({"comp": h.comp, "kind": "rect",
        "position": [0, 0], "size": [100, 50]}),
    );
    let (layer, shape) = (path(&item["layer"]), path(&item["group"]));
    group(&mut h, &layer, &[], &format!("{layer}#contents"));
    assert!(!h.stage.has_prim(&shape));
    h.undo();
    assert!(h.stage.has_prim(&shape));
}

fn text() -> (H, PrimPath, PrimPath) {
    let mut h = H::new();
    let layer = path(
        &h.run(
            "text.create",
            json!({"comp": h.comp, "text": "Hi", "position": [10, 50]}),
        )["path"],
    );
    h.run(
        "text.animate",
        json!({"layers": [layer], "property": "opacity"}),
    );
    let animator = bae_motion::text_animators::animators_of(&h.stage, &layer).remove(0);
    (h, layer, animator)
}

#[test]
fn text_animator() {
    let (mut h, layer, animator) = text();
    group(&mut h, &layer, &["text"], &format!("{animator}#animator"));
    assert!(!h.stage.has_prim(&animator));
}

#[test]
fn text_selector() {
    let (mut h, layer, animator) = text();
    let sel = bae_motion::text_animators::selectors_of(&h.stage, &animator).remove(0);
    let mut tl = TimelinePanel::default();
    tl.expanded.extend([
        layer.to_string(),
        format!("{layer}#text"),
        format!("{animator}#animator"),
    ]);
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let id = format!("{sel}#selector");
    let name = tl.last_groups.iter().find(|r| r.0 == id).unwrap().2;
    h.click(&mut tl, name, Modifiers::NONE);
    clear(&mut h, &mut tl, &layer);
    assert!(!h.stage.has_prim(&sel) && h.stage.has_prim(&animator));
}

fn remap() -> (H, TimelinePanel, PrimPath) {
    let mut h = H::new();
    let inner = h.run("comp.create", json!({"width": 64, "height": 36, "fps": 30}));
    let layer = path(
        &h.run(
            "layer.create",
            json!({"comp": h.comp, "kind": "pre_comp", "source": inner["path"]}),
        )["path"],
    );
    let mut tl = TimelinePanel::default();
    h.session().lock().selected_layers = vec![layer.clone()];
    h.apply(&h.action(&mut tl, Invocation::new(ids::TIME_REMAP)));
    (h, tl, layer)
}

#[test]
fn clearing_time_remap_and_another_key_undoes_in_one_step() {
    let (mut h, mut tl, layer) = remap();
    h.layer = layer.clone();
    h.keys(ROT, &[(0., float(0.)), (1., float(90.))]);
    let mut keys = vec![h.key(ROT, 0.)];
    keys.extend(
        h.spec("time_remap")
            .keyframes
            .keys()
            .map(|t| KeyRef::new(layer.clone(), "time_remap", *t)),
    );
    h.session().lock().selected_keys = keys;
    clear(&mut h, &mut tl, &layer);
    assert!(!query::is_remapped(&h.stage, &layer));
    assert_eq!(h.spec(ROT).keyframes.len(), 1);
    h.undo();
    assert!(query::is_remapped(&h.stage, &layer));
    assert_eq!(h.spec("time_remap").keyframes.len(), 2);
    assert_eq!(h.spec(ROT).keyframes.len(), 2);
}

#[test]
fn time_remap_without_selected_keys() {
    let (mut h, mut tl, layer) = remap();
    h.session().lock().selected_props = vec![(layer.clone(), "time_remap".into())];
    clear(&mut h, &mut tl, &layer);
    assert!(!query::is_remapped(&h.stage, &layer));
    h.undo();
    let spec = query::attr_spec(&h.stage, &layer, "time_remap").unwrap();
    let keys: Vec<_> = spec
        .keyframes
        .keys()
        .map(|t| KeyRef::new(layer.clone(), "time_remap", *t))
        .collect();
    assert_eq!(keys.len(), 2);
    h.session().lock().selected_keys = vec![keys[0].clone()];
    clear(&mut h, &mut tl, &layer);
    assert!(query::is_remapped(&h.stage, &layer));
    h.undo();
    h.session().lock().selected_props = vec![(layer.clone(), "time_remap".into())];
    h.session().lock().selected_keys = keys;
    clear(&mut h, &mut tl, &layer);
    assert!(!query::is_remapped(&h.stage, &layer));
}

#[test]
fn property_without_keys() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let mut tl = h.bars();
    h.session().lock().selected_props = vec![(layer.clone(), POS.into())];
    assert!(!clear(&mut h, &mut tl, &layer));
}

#[test]
fn expression_label() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let mut tl = h.bars();
    h.session().lock().selected_props = vec![(layer.clone(), POS.into())];
    h.apply(&h.action(&mut tl, Invocation::new(ids::ADD_EXPRESSION)));
    h.session().lock().selected_props.clear();
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let eq = tl.last_expr.iter().find(|e| e.1 == POS).unwrap().2;
    h.click(&mut tl, eq - vec2(50., 0.), Modifiers::NONE);
    clear(&mut h, &mut tl, &layer);
}

#[test]
fn layer_marker() {
    let mut h = H::new();
    let layer = h.layer.clone();
    let info = query::comp_info(&h.stage, &h.comp).unwrap();
    h.session().lock().set_time(&info, Time::ONE_SECOND);
    let mut tl = h.bars();
    h.apply(&h.action(&mut tl, Invocation::new(ids::ADD_MARKER)));
    let other = path(&h.run("layer.create", json!({"comp": h.comp, "kind": "solid"}))["path"]);
    let selected = vec![layer.clone(), other];
    h.session().lock().selected_layers = selected.clone();
    h.frame(&mut tl, Vec::new(), Modifiers::NONE);
    let marker = markers(&h, &layer).remove(0).0;
    let pos = marker_pos(&tl, &marker);
    h.click(&mut tl, pos, Modifiers::NONE);
    assert_eq!(h.session().lock().selected_layers, selected);
    clear(&mut h, &mut tl, &layer);
    assert_eq!(h.session().lock().selected_layers, selected);
}

#[test]
fn psd_style_is_removed_from_one_instance_and_undo_restores_inheritance() {
    use bae_interop_psd::{format::PsdFile, import::describe};
    use bae_model::psd::{LayerImage, LayerKey};
    let mut h = H::new();
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../bae-interop-psd/tests/fixtures/art.psd");
    let parsed = PsdFile::from_bytes(&std::fs::read(&file).unwrap()).unwrap();
    let mut doc = describe(&parsed).unwrap();
    let key = LayerKey::Id(2);
    let base = doc
        .layers
        .iter_mut()
        .filter_map(|l| l.children.as_mut())
        .flatten()
        .find(|l| l.key == key)
        .unwrap();
    base.styles.insert(300, Value::Bool(true));
    let selection = LayerImage {
        key,
        canvas: true,
        mask: Default::default(),
    };
    let item = h.run(
        "item.import_photoshop",
        json!({
            "file": file, "document": doc, "kind": "footage", "selection": selection,
            "editable": false, "ignore_styles": false, "fps": 30.0
        }),
    );
    let params = json!({"comp": h.comp, "kind": "footage", "source": item});
    let layer = path(&h.run("layer.create", params.clone())["path"]);
    let other = path(&h.run("layer.create", params)["path"]);
    let source = layer_styles::source_styles(&h.stage, &layer).unwrap();
    let local = layer.child(layer_styles::PRIM).unwrap();
    assert!(!h.stage.has_prim(&local));
    group(
        &mut h,
        &layer,
        &["styles"],
        &format!("{layer}#styles#outerGlow"),
    );
    assert_eq!(
        layer_styles::effective_styles(&h.stage, &layer).as_ref(),
        Some(&local)
    );
    assert!(query::attr_spec(&h.stage, &local, &param_attr(300)).is_none());
    assert!(query::attr_spec(&h.stage, &local, &param_attr(106)).is_some());
    assert_eq!(
        layer_styles::effective_styles(&h.stage, &other).as_ref(),
        Some(&source)
    );
    assert!(query::attr_spec(&h.stage, &source, &param_attr(300)).is_some());
    h.undo();
    assert!(!h.stage.has_prim(&local));
    assert_eq!(
        layer_styles::effective_styles(&h.stage, &layer),
        Some(source)
    );
}
