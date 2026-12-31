//! A graphics card that has no room for a frame: the computer's memory helps out, and the
//! picture is the same. (A program of its own: from the second frame on it has such a card.)
#![cfg(all(any(windows, target_os = "linux"), feature = "media"))]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use bae_gpu::{GpuContext, GpuContextDescriptor, wgpu};
use bae_model::{EffectDef, PrimPath};
use bae_render::{
    Effect, EffectParams, EncodeContext, GpuImage, IRect, LayerContent, RenderComp, RenderEffect,
    RenderError, RenderLayer, RenderRequest, Renderer, RendererConfig, testing,
};
use glam::{DAffine2, DVec2};

const SIDE: u32 = 2048;
const MIB: u64 = 1 << 20;

/// The most there was in the computer's memory while an effect was drawn.
static BORROWED: AtomicU64 = AtomicU64::new(0);

/// Fills an image of its own.
struct Fill(EffectDef);

impl Effect for Fill {
    fn def(&self) -> &EffectDef {
        &self.0
    }

    fn render(
        &self,
        ctx: &mut EncodeContext<'_>,
        _: &EffectParams<'_>,
        input: &GpuImage,
        roi: IRect,
    ) -> Result<GpuImage, RenderError> {
        let out = ctx.allocate(roi, input.pixel_scale)?;
        BORROWED.fetch_max(bae_gpu::in_computers_memory(), Ordering::Relaxed);
        let color = wgpu::Color {
            r: 0.4,
            g: 0.2,
            b: 0.1,
            a: 0.5,
        };
        ctx.encoder()
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("test.fill"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &out.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(color),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        Ok(out)
    }
}

/// Eight layers as large as the comp, each with an image of its own (32 MiB), turned.
fn comp() -> RenderComp {
    let path = PrimPath::new("/comps/large").unwrap();
    let mut comp = RenderComp::new(path, SIDE, SIDE);
    let layers = comp.path.child("layers").unwrap();
    for i in 0..8 {
        let content = LayerContent::Solid {
            color: [1.0; 4],
            width: SIDE,
            height: SIDE,
        };
        let path = layers.child(&format!("l{i}")).unwrap();
        let mut layer = RenderLayer::new(path.clone(), content);
        let middle = DVec2::splat(f64::from(SIDE) / 2.0);
        layer.transform = DAffine2::from_translation(middle)
            * DAffine2::from_angle(0.2 + 0.3 * f64::from(i))
            * DAffine2::from_translation(-middle);
        layer.effects = vec![RenderEffect {
            path: path.child("e").unwrap(),
            effect: "test.fill".into(),
            enabled: true,
            params: Vec::new(),
        }];
        comp.layers.push(layer);
    }
    comp
}

/// The frame, drawn by a renderer that has nothing from before.
fn draw(gpu: &Arc<GpuContext>, comp: &RenderComp) -> Result<Vec<[f32; 4]>, RenderError> {
    let config = RendererConfig {
        frame_cache_bytes: 0,
        ..RendererConfig::default()
    };
    let mut renderer = Renderer::with_config(gpu.clone(), config);
    renderer.effects_mut().register(Arc::new(Fill(EffectDef {
        match_name: "test.fill".into(),
        name: "Fill".into(),
        category: String::new(),
        plugin: None,
        params: Vec::new(),
        thread_safe: true,
        gpu: true,
    })));
    let frame = renderer.render_frame(comp, &RenderRequest::full())?;
    let pixels = testing::read_pixels(gpu, &frame.image)?;
    drop((frame, renderer));
    gpu.wait_idle()?;
    Ok(pixels)
}

/// How `other` differs from `picture`, where it does.
fn difference(picture: &[[f32; 4]], other: &[[f32; 4]]) -> Option<String> {
    if picture.len() != other.len() {
        return Some(format!("{} and {} pixels", picture.len(), other.len()));
    }
    let away = |i: usize| {
        let channels = picture[i].iter().zip(&other[i]);
        channels.map(|(a, b)| (a - b).abs()).fold(0.0, f32::max)
    };
    // (Bits: what is no number is not equal to itself.)
    let bits = |p: [f32; 4]| p.map(f32::to_bits);
    let differ: Vec<usize> = (0..picture.len())
        .filter(|&i| bits(picture[i]) != bits(other[i]))
        .collect();
    let worst = (differ.iter().copied()).max_by(|&a, &b| away(a).total_cmp(&away(b)))?;
    let side = SIDE as usize;
    Some(format!(
        "{} of {} pixels, by {} at most, at {}, {}: {:?} and {:?}",
        differ.len(),
        picture.len(),
        away(worst),
        worst % side,
        worst / side,
        picture[worst],
        other[worst]
    ))
}

#[test]
fn a_small_card_draws_what_a_large_one_does_and_stops_where_nothing_is_lent() {
    // (What is made of a texture there was no memory for is an error of wgpu's, too.)
    let gpu = GpuContext::new_headless(GpuContextDescriptor {
        panic_on_uncaptured_error: false,
        ..GpuContextDescriptor::default().with_env()
    })
    .expect("a graphics card or the system's software one");
    let comp = comp();
    let large = draw(&gpu, &comp).expect("the frame");
    assert!(large.iter().any(|p| *p != large[0]));
    assert_eq!(BORROWED.load(Ordering::Relaxed), 0, "only on a small card");
    assert_eq!(
        difference(&large, &draw(&gpu, &comp).unwrap()),
        None,
        "twice"
    );
    let parts = testing::with_frame_budget(120 * MIB, || draw(&gpu, &comp)).unwrap();
    assert_eq!(difference(&large, &parts), None, "in parts");

    let used = bae_media::memory::gpu_memory().map_or(0, |memory| memory.used);
    bae_gpu::pretend_small_card(used + 120 * MIB, 1024 * MIB);
    let small = draw(&gpu, &comp).expect("the frame");
    let borrowed = BORROWED.swap(0, Ordering::Relaxed);
    assert!(borrowed >= 32 * MIB, "{} MiB", borrowed / MIB);
    assert_eq!(difference(&large, &small), None, "with borrowed memory");

    // The computer has none left either: an error, soon.
    bae_gpu::pretend_small_card(used + 120 * MIB, 0);
    let began = Instant::now();
    let error = draw(&gpu, &comp).expect_err("no room anywhere");
    assert!(matches!(error, RenderError::NoMemory(_)), "{error}");
    assert!(began.elapsed() < Duration::from_secs(60));
    assert_eq!(BORROWED.load(Ordering::Relaxed), 0);
}
