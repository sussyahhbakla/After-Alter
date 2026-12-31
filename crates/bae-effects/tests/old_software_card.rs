//! Without a graphics card and with an old software one of Windows (`bae_gpu::software_card`):
//! layer styles it draws wrong are left out, the frame says so, and the rest is as ever. (A test
//! program of its own: that is so for the whole process.)

mod common;

use bae_model::effect::param_attr;
use bae_model::layer_styles::RENDER_ID;
use bae_model::{FrameRate, PrimPath, Time, Value};
use bae_render::fixture::SceneBuilder;
use bae_render::{
    AnimEvaluator, CompEvaluator as _, OutputAlpha, RenderRequest, Renderer, STYLES_NEED_A_CARD,
};
use common::context;

/// The pixels of a square with these styles over grey, and what the frame says; drawn twice, so
/// that the second comes from the cache.
fn drawn(renderer: &mut Renderer, styles: &[(u32, Value)]) -> (Vec<u8>, Vec<(String, String)>) {
    let mut b = SceneBuilder::new();
    let comp = (b.comp("main", 64, 64, FrameRate::FPS_30, Time::ONE_SECOND)).unwrap();
    let square = (b.solid_layer(&comp, "square", [1., 0.4, 0., 1.], [24, 24], [20., 20.])).unwrap();
    // (The first is on top.)
    let grey = [0.5, 0.5, 0.5, 1.];
    b.solid_layer(&comp, "back", grey, [64, 64], [0., 0.])
        .unwrap();
    if !styles.is_empty() {
        let at = (b.prim(&format!("{square}/layer_styles"), "Effect")).unwrap();
        b.set(&at, "match_name", Value::String(RENDER_ID.into()))
            .unwrap();
        for (id, value) in styles {
            b.set(&at, &param_attr(*id), value.clone()).unwrap();
        }
    }
    let stage = b.into_stage();
    let mut once = || {
        let scene = (AnimEvaluator::new(None).evaluate(&stage, &comp, Time::ZERO)).unwrap();
        let frame = (renderer.render_frame(&scene, &RenderRequest::full())).unwrap();
        let says = frame.effect_failures.iter();
        let says: Vec<_> = says
            .map(|f| (f.effect.clone(), f.message.clone()))
            .collect();
        let picture = renderer.read_rgba8(&frame, OutputAlpha::Straight).unwrap();
        (picture.data, says)
    };
    let first = once();
    assert!(first == once(), "from the cache it is another one");
    for (layer, _) in &first.1 {
        assert_eq!(PrimPath::new(layer).unwrap(), square);
    }
    first
}

#[test]
fn styles_the_old_software_card_draws_wrong_are_left_out_and_said() {
    let Some(gpu) = context() else { return };
    let mut r = Renderer::new(gpu);
    bae_effects::register(&mut bae_model::EffectRegistry::new(), r.effects_mut());
    let on = |id| (id, Value::Bool(true));
    let shadow = [on(100), (106, Value::Float(6.)), (103, Value::Float(100.))];
    let with = |more: &[(u32, Value)]| [&shadow[..], more].concat();
    // (What a graphics card draws.)
    let plain = drawn(&mut r, &[]);
    let shaded = drawn(&mut r, &with(&[]));
    let covered = drawn(&mut r, &with(&[on(700), on(900)]));
    let glows = drawn(&mut r, &with(&[on(400)]));
    assert!(plain.0 != shaded.0 && shaded.0 != covered.0 && shaded.0 != glows.0);
    assert!(glows.1.is_empty() && !bae_render::effect::styles_lacked());

    bae_gpu::software_card::pretend_old();
    let mut r = Renderer::new(context().unwrap());
    bae_effects::register(&mut bae_model::EffectRegistry::new(), r.effects_mut());
    assert_eq!(drawn(&mut r, &[]), plain);
    assert_eq!(drawn(&mut r, &with(&[])), shaded);
    assert_eq!(drawn(&mut r, &with(&[on(700), on(900)])), covered);
    assert!(!bae_render::effect::styles_lacked());
    // The shadow stays, the glow does not come.
    let less = drawn(&mut r, &with(&[on(400)]));
    assert_eq!(less.0, shaded.0);
    let [(_, why)] = &less.1[..] else {
        panic!("{:?}", less.1)
    };
    assert_eq!(why, STYLES_NEED_A_CARD);
    assert!(bae_render::effect::styles_lacked() && !bae_render::effect::styles_lacked());
    let none = drawn(&mut r, &[on(500)]);
    assert_eq!((none.0, none.1.len()), (plain.0, 1));
}
