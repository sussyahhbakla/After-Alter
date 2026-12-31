//! The shared shortcut and a complete before/after render of a short composition.
use super::*;

fn scene() -> (Harness, PrimPath, PrimPath) {
    let mut h = Harness::new();
    let path = |out: serde_json::Value| PrimPath::new(out["path"].as_str().unwrap()).unwrap();
    let duration = Time::FLICKS_PER_SECOND / 3;
    let comp = |name| json!({"width":160,"height":96,"name":name,"fps":30,"duration":duration});
    let parent = path(h.run("comp.create", comp("Film")));
    let source = path(h.run("comp.create", comp("Source")));
    h.run("layer.create",json!({"comp":source,"kind":"solid","name":"Red","color":[1.,0.,0.,1.],"size":[52,34],"position":[50.,40.]}));
    h.run("layer.create",json!({"comp":source,"kind":"solid","name":"Green","color":[0.,1.,0.,1.],"size":[38,26],"position":[73.,52.]}));
    let instance = path(h.run(
        "layer.create",
        json!({"comp":parent,"kind":"pre_comp","source":source}),
    ));
    let attr = "transform:position";
    h.run(
        "attr.set_animated",
        json!({"path":instance,"attr":attr,"animated":true,"time":0}),
    );
    h.run(
        "attr.set_at",
        json!({"path":instance,"attr":attr,"time":duration,"value":Value::Vec3([100.,48.,0.])}),
    );
    h.session().lock().open_comp(&parent);
    h.session().lock().selected_layers = vec![instance.clone()];
    (h, parent, instance)
}

#[test]
fn unprecompose_shortcut_is_for_precomp_instances() {
    let (mut h, parent, instance) = scene();
    let id = PanelId::new("timeline");
    let mut requests = PanelRequests::default();
    assert!(crate::unprecompose::enabled(&h.stage, &h.resources));
    let mut cx = PanelContext::new(
        &id,
        "timeline",
        &h.stage,
        &h.author,
        &h.resources,
        &mut requests,
    );
    assert!(crate::path_menu::handle(crate::path_menu::UNGROUP, &mut cx));
    let source = query::precomp_source(&h.stage, &instance).unwrap();
    h.apply(requests);
    assert!(!h.stage.has_prim(&source));
    h.session().lock().sync(&h.stage);
    let layers = query::comp_layers(&h.stage, &parent);
    assert_eq!(h.session().lock().selected_layers, layers);
    assert!(!h.stage.has_prim(&instance));
    assert_eq!(layers.len(), 3);
    h.stage.undo(&h.author).unwrap();
    assert_eq!(query::comp_layers(&h.stage, &parent), [instance]);
    assert!(h.stage.has_prim(&source));
}

fn render_film(
    comp: &PrimPath,
) -> Option<impl FnMut(&Harness) -> Vec<bae_gpu::transfer::ImageData> + '_> {
    if bae_gpu::wgpu::Instance::enabled_backend_features().is_empty()
        && std::env::var_os(bae_gpu::testing::REQUIRE_GPU_ENV).is_none()
    {
        eprintln!("skipping render comparison without a compiled GPU backend");
        return None;
    }
    let gpu = bae_gpu::testing::shared_context()?;
    let mut renderer = bae_render::Renderer::new(gpu);
    Some(move |h: &Harness| {
        let mut anim = bae_render::AnimEvaluator::new(None);
        (0..10)
            .map(|i| {
                let time = Time(i * Time::FLICKS_PER_SECOND / 30);
                let evaluated = bae_anim::evaluate_comp(&h.stage, comp, time).unwrap();
                let rc = anim.convert(&h.stage, &evaluated, 0).unwrap();
                let frame = renderer
                    .render_frame(&rc, &bae_render::RenderRequest::full())
                    .unwrap();
                renderer
                    .read_rgba8(&frame, bae_render::OutputAlpha::Straight)
                    .unwrap()
            })
            .collect::<Vec<_>>()
    })
}

#[test]
fn unprecompose_all_frames_match_and_export_as_ordinary_layers() {
    let (mut h, comp, instance) = scene();
    let dest = std::env::var_os("BAE_EXPANDED_FIXTURE").map(std::path::PathBuf::from);
    let Some(mut render) = render_film(&comp) else {
        assert!(dest.is_none(), "fixture requested but there is no GPU");
        return;
    };
    let before = render(&h);
    assert_ne!(before[0].data, before[9].data, "the fixture must move");
    h.run("layer.unprecompose", json!({"layers":[instance]}));
    let after = render(&h);
    for (i, (a, b)) in before.iter().zip(&after).enumerate() {
        let different = a.data.iter().zip(&b.data).filter(|(a, b)| a != b).count();
        assert_eq!(different, 0, "frame {i}");
    }
    let doc = bae_interop_ae::export::export(&h.stage, &Default::default());
    let bytes = bae_interop_ae::aep::encode(&doc, &|_: &str| None).unwrap();
    assert!(!bytes.is_empty());
    if let Some(dir) = dest {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("expanded.aep"), bytes).unwrap();
        for i in [0, 4, 9] {
            bae_render::png_out::write_rgba8(&dir.join(format!("Film-{i}.png")), &after[i])
                .unwrap();
        }
    }
}

#[test]
fn unprecompose_reparents_without_a_prompt() {
    let (mut h, parent, instance) = scene();
    let child = h.run(
        "layer.create",
        json!({"comp":parent,"kind":"shape","name":"Follower"}),
    )["path"]
        .clone();
    h.run(
        "attr.set",
        json!({"path":child,"attr":"parent","value":Value::PrimRef(instance.clone())}),
    );
    let id = PanelId::new("timeline");
    let mut requests = PanelRequests::default();
    let mut cx = PanelContext::new(
        &id,
        "timeline",
        &h.stage,
        &h.author,
        &h.resources,
        &mut requests,
    );
    crate::unprecompose::run(&mut cx, &h.session());
    let cmd = requests.invocations.pop().unwrap();
    let output = h.run(&cmd.id, cmd.params);
    assert!(!h.stage.has_prim(&instance));
    let text = crate::unprecompose_notice(&output);
    assert!(text.contains("expanded: 1 · Layers restored: 2"));
    assert!(text.contains("removed: 1"));
}

#[test]
fn unprecompose_shortcut_yields_to_selected_shape_groups() {
    let (mut h, parent, instance) = scene();
    let made = h.run(
        "shape.add",
        json!({"comp":parent,"kind":"rect","position":[0.,0.],"size":[30.,20.]}),
    );
    let layer = made["layer"].as_str().unwrap();
    let group = made["group"].as_str().unwrap();
    let session = h.session();
    session.lock().selected_layers = vec![instance.clone()];
    session.lock().selected_groups = vec![format!("{layer}#{group}")];
    assert!(crate::unprecompose::enabled(&h.stage, &h.resources));
    let id = PanelId::new("timeline");
    let mut requests = PanelRequests::default();
    let mut cx = PanelContext::new(
        &id,
        "timeline",
        &h.stage,
        &h.author,
        &h.resources,
        &mut requests,
    );
    assert!(crate::path_menu::handle(crate::path_menu::UNGROUP, &mut cx));
    assert_eq!(requests.invocations.len(), 1);
    assert_eq!(requests.invocations[0].id, "shape.ungroup");
    h.apply(requests);
    assert!(h.stage.has_prim(&instance));
}

#[test]
fn expand_change_opacity_differs_and_undo_restores_the_original() {
    let (mut h, comp, instance) = scene();
    h.run(
        "attr.set",
        json!({"path":instance,"attr":"transform:opacity","value":Value::Float(50.)}),
    );
    let Some(mut render) = render_film(&comp) else {
        return;
    };
    let before = render(&h);
    h.run(
        "layer.unprecompose",
        json!({"layers":[instance],"allow_changes":true}),
    );
    let after = render(&h);
    let alpha = (40 * 160 + 50) * 4 + 3;
    h.stage.undo(&h.author).unwrap();
    let restored = render(&h);
    for i in 0..10 {
        assert!((127..=128).contains(&before[i].data[alpha]), "frame {i}");
        assert_eq!(after[i].data[alpha], 255, "frame {i}");
        assert!(restored[i].data == before[i].data, "undo frame {i}");
    }
}

#[test]
fn expand_change_enter_and_escape_cancel_visual_changes() {
    for k in [egui::Key::Enter, egui::Key::Escape] {
        let (mut h, _, instance) = scene();
        h.run(
            "attr.set",
            json!({"path":instance,"attr":"transform:opacity","value":Value::Float(50.)}),
        );
        let id = PanelId::new("timeline");
        let mut requests = PanelRequests::default();
        let mut cx = PanelContext::new(
            &id,
            "timeline",
            &h.stage,
            &h.author,
            &h.resources,
            &mut requests,
        );
        crate::unprecompose::run(&mut cx, &h.session());
        assert!(requests.invocations.is_empty());
        assert!(matches!(
            h.dialogs().lock().open,
            Some(crate::dialogs::Dialog::Unprecompose(_))
        ));
        let answer = h.answer_dialog(k);
        assert!(answer.invocations.is_empty());
        assert!(!h.dialogs().is_open());
        assert!(h.stage.has_prim(&instance));
    }
}

#[test]
fn unprecompose_shutter_follows_the_carrier_and_warns_only_for_new_motion() {
    let (mut h, comp, instance) = scene();
    let source = query::precomp_source(&h.stage, &instance).unwrap();
    let cards = query::comp_layers(&h.stage, &source);
    h.run("layer.delete", json!({"layers":[cards[0]]}));
    let Some(mut render) = render_film(&comp) else {
        return;
    };
    let sharp = render(&h);
    for path in [&comp, &instance] {
        h.run(
            "attr.set",
            json!({"path":path,"attr":"motion_blur","value":Value::Bool(true)}),
        );
    }
    let before = render(&h);
    assert!(
        sharp[4].data != before[4].data,
        "the shutter must actually blur"
    );
    h.run("layer.unprecompose", json!({"layers":[instance]}));
    for (i, (a, b)) in before.iter().zip(render(&h)).enumerate() {
        let changed = a.data.iter().zip(&b.data).filter(|(x, y)| x != y).count();
        assert_eq!(changed, 0, "frame {i}");
    }
    h.stage.undo(&h.author).unwrap();
    let path = &cards[1];
    let attr = "transform:position";
    h.run(
        "attr.set_animated",
        json!({"path":path,"attr":attr,"animated":true,"time":0}),
    );
    h.run("attr.set_at",json!({"path":path,"attr":attr,"time":Time::FLICKS_PER_SECOND/3,"value":Value::Vec3([70.,40.,0.])}));
    let issues = bae_motion::unprecompose::problems(&h.stage, &[instance]);
    assert!(
        issues
            .iter()
            .any(|p| &p.layer == path && !p.blocking && p.reason.contains("motion blur"))
    );
}
