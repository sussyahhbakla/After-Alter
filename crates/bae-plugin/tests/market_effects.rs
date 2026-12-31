//! The effects we put into the market ourselves are taken by the driver of this system. (Naga takes
//! more than FXC does: what draws on a Mac may be refused on Windows.)

use bae_gpu::wgpu::TextureFormat;
use bae_plugin::{DeclarativeEffect, DirSource, Package};

#[test]
fn our_own_effects_are_compiled_here() {
    let Some(gpu) = bae_gpu::testing::shared_context() else {
        return;
    };
    let market = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/market");
    let mut wrong = Vec::new();
    let mut compiled = 0;
    for entry in std::fs::read_dir(market).unwrap() {
        let path = entry.unwrap().path();
        if !path.join("bae-plugin.toml").is_file() {
            continue;
        }
        let package = Package::load(&DirSource::new(&path)).unwrap_or_else(|d| panic!("{d:#?}"));
        for effect in DeclarativeEffect::from_package(&package) {
            match effect.prewarm(&gpu, TextureFormat::Rgba16Float) {
                Ok(()) => compiled += 1,
                Err(error) => wrong.push(format!("{}: {error}", path.display())),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    assert!(compiled >= 10, "{compiled}");
}
