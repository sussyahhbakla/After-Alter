//! BAE desktop application entry point: **assembly only**.
//!
//! Every feature lives in a crate that contributes an [`bae_app::AppModule`];
//! adding a feature means adding one `add_module` line below (or, better, adding
//! it as a dependency of an existing module). The shell itself (window, GPU,
//! egui, menus) is in [`shell`]; startup (logging, crash reports, command line)
//! in [`startup`]. See `docs/spec/app-shell.md`.

// (The crate `bae-shell`, crates/bae-shell, begins here; the program is apps/bae/main.rs.)

// 0.0.1 acceptance suite (macOS run): see `acceptance/mod.rs`. The harness
// builds everywhere: the AE shortcut sweep runs on both CI platforms.
#[cfg(test)]
mod acceptance;
mod ae_import;
mod agent_feed;
mod agent_host;
mod agent_render;
mod agent_track;
mod autosave;
mod cep;
mod collab;
#[cfg(target_os = "linux")]
mod computer_linux;
mod document;
mod emergency;
mod expr_corpus;
mod file_association;
mod files;
mod folders;
mod graphics_card;
mod headless;
mod i18n;
mod illustrator_link;
mod last_line;
mod mcp_cli;
mod misplaced;
mod model_cli;
mod pack_cli;
mod plugin_failures;
mod plugin_waits;
mod recent;
#[cfg(test)]
mod save_roundtrip;
mod script_commands;
mod session;
#[cfg(test)]
mod sharing_followups;
#[cfg(test)]
mod sharing_read_only;
#[cfg(test)]
mod sharing_safety;
mod shell;
#[cfg(target_os = "linux")]
mod sound_settings;
mod startup;
mod ui;
#[cfg(test)]
mod ui_text;
mod unlike_illustrator;
mod updates;
mod view_state;
mod windowless;

use std::process::ExitCode;

use bae_app::AppBuilder;
use bae_host::file_error;

/// (What is not saved can still be written when a library has crashed, and broken the heap.)
#[cfg(target_os = "linux")]
#[global_allocator]
static HEAP: bae_platform::session_end::heap::Heap = bae_platform::session_end::heap::Heap;

pub fn main() -> ExitCode {
    bae_platform::set_package(env!("BAE_PACKAGE_VERSION"));
    // (It is noted now: an update may take its place at any time.)
    let _ = bae_platform::own_program::own_program();
    #[cfg(windows)]
    if let [flag, directory] = std::env::args_os().skip(1).collect::<Vec<_>>().as_slice()
        && flag == "--bake-fxc"
    {
        return bake_fxc(std::path::Path::new(directory));
    }
    if let [flag, directory] = std::env::args_os().skip(1).collect::<Vec<_>>().as_slice()
        && flag == "--expr-corpus"
    {
        return expr_corpus::run(std::path::Path::new(directory));
    }
    // (For a BAE that is gone: `message::watch`.)
    #[cfg(target_os = "linux")]
    if let [flag, text] = std::env::args_os().skip(1).collect::<Vec<_>>().as_slice()
        && flag == bae_platform::message::SAY
    {
        bae_platform::message::say(bae_platform::APP_NAME, &text.to_string_lossy());
        return ExitCode::SUCCESS;
    }
    // Older versions display the install step's error text verbatim.
    #[cfg(windows)]
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(bae_update::step::ARGUMENT))
    {
        i18n::init_from_env();
    }
    if bae_platform::SELF_UPDATE
        && let Some(done) = bae_update::step_if_asked(&this_product())
    {
        return done;
    }
    if std::env::args_os()
        .skip(1)
        .eq(["plugin", "runner"].map(std::ffi::OsString::from))
    {
        return bae_plugin::native::runner_main();
    }
    let dirs = match bae_platform::AppDirs::resolve() {
        Ok(dirs) => dirs,
        Err(error) => {
            eprintln!("{}: {error}", bae_platform::BINARY_NAME);
            return ExitCode::FAILURE;
        }
    };
    // Where footage is on this computer, which projects do not say.
    bae_model::asset::keep_in(&dirs.state.join("footage-places"));
    #[cfg(target_os = "linux")]
    {
        // And where the disks, shares and home folders of a Windows or a Mac are here.
        use bae_platform::mounts::{is_in_reach, remember_in, seen_from_here};
        bae_model::asset::look_also(seen_from_here);
        bae_model::asset::remember_in(&dirs.state.join("footage-folders.json"), is_in_reach);
        remember_in(&dirs.state.join("shares.json"));
    }
    bae_aex::register_camera_luts();
    let mut builder = AppBuilder::new();
    builder.insert_resource(dirs.clone());
    startup::run(assemble_modules(builder).build(), dirs)
}

/// What `bae update` and the window bring up to date.
fn this_product() -> bae_update::Product {
    bae_update::Product::bae(bae_platform::VERSION)
}

/// Packaging runs the same shader generators and FXC path as the desktop app. One
/// that does not compile here does not on any computer, where only its effect or
/// the whole picture would be missing: there is no package then.
#[cfg(windows)]
fn bake_fxc(directory: &std::path::Path) -> ExitCode {
    use bae_gpu::WarmUp;
    let _log = bae_platform::logging::init(&bae_platform::logging::LogOptions {
        filter: Some("warn".into()),
        ..Default::default()
    });
    let build = || -> anyhow::Result<()> {
        bae_gpu::bake_fxc_into(directory.to_owned());
        // The packaging machine draws in software; users' do not.
        let gpu = bae_gpu::GpuContext::new_headless(bae_gpu::GpuContextDescriptor {
            load_edge_texels: Some(false),
            ..Default::default()
        })?;
        bae_render::CompositorWarmUp::Full
            .run(&gpu)
            .map_err(anyhow::Error::msg)?;
        bae_vector::render::VelloRenderer::prepare_distribution(&gpu)?;
        let effects = bae_effects::prepare_distribution(&gpu);
        bae_aex::gpu_frame::FramePasses::get(&gpu);
        bae_ui_motion::prepare_distribution(&gpu);
        effects?;
        let errors = gpu.uncaptured_error_count();
        anyhow::ensure!(errors == 0, "{errors} GPU errors");
        Ok(())
    };
    match build() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Windows shader packaging: {err}");
            ExitCode::FAILURE
        }
    }
}

/// The names in the installed fonts' files, which a text with a font that is not installed waits
/// for: seconds where Windows reads the files for the first time. On a thread of its own, the
/// others do not wait for it.
struct FontNames;

impl bae_gpu::WarmUp for FontNames {
    fn name(&self) -> &str {
        "font names"
    }
    fn priority(&self) -> u8 {
        0
    }
    fn run(&self, _: &std::sync::Arc<bae_gpu::GpuContext>) -> Result<(), String> {
        let read = || {
            let began = std::time::Instant::now();
            let count = bae_text::read_font_names();
            tracing::info!("the names of {count} fonts read in {:.0?}", began.elapsed());
            // Texts that were drawn with other fonts so far are drawn again.
            bae_gpu::warm_up::request_redraw();
        };
        let thread = std::thread::Builder::new().name("font names".into());
        thread.spawn(read).map_err(|e| e.to_string())?;
        bae_text::fonts_may_come_later();
        Ok(())
    }
}

/// The AE scripting prelude's bytecode, otherwise compiled by the first script
/// or plugin run. `bae-script` stays free of GPU types, so the task lives here.
struct ScriptPrelude(bae_script::ScriptWindows);

impl bae_gpu::WarmUp for ScriptPrelude {
    fn name(&self) -> &str {
        "script prelude"
    }

    fn run(&self, _gpu: &std::sync::Arc<bae_gpu::GpuContext>) -> Result<(), String> {
        bae_script::prewarm()?;
        self.0.prewarm_panels();
        Ok(())
    }
}

/// Every module of the app, in order. Tests assemble the same app from it (so they
/// see the same commands, panels and translation tables).
#[cfg(test)]
fn app_builder() -> AppBuilder {
    assemble_modules(AppBuilder::new())
}

fn assemble_modules(mut builder: AppBuilder) -> AppBuilder {
    builder
        .add_module(bae_platform::PlatformModule)
        .add_module(bae_gpu::GpuModule)
        .add_module(model_cli::ModelCliModule)
        .add_module(mcp_cli::McpCliModule)
        // `bae pack`: one self-contained .baez (bae-package).
        .add_module(pack_cli::PackCliModule);
    if bae_platform::SELF_UPDATE {
        builder.add_module(bae_update::UpdateCliModule(this_product));
    }
    #[cfg(target_os = "linux")]
    builder.add_module(computer_linux::ReportCliModule);
    builder
        .add_module(bae_render::RenderModule)
        // Built-in effects (07) in the effect registries renderers and the UI read.
        .add_module(bae_effects::EffectsModule)
        // Motion commands (comp.create, layer.create, key.ease …) for menus and agents.
        .add_module(bae_motion::MotionModule)
        // `script.run`: AE-style scripts (File > Scripts, `bae --headless`, MCP).
        // Plugin host: `bae plugin check|list`; plugin effects in the app registries.
        .add_module(bae_plugin::PluginModule)
        // `bae plugin install|remove|enable|disable|info|pack`.
        .add_module(bae_market::MarketModule)
        .add_module(shell::ShellModule)
        // Motion workspace panels (project, composition, timeline …).
        .add_module(bae_ui_motion::MotionUiModule)
        // Window ▸ Version History, File ▸ Save Version….
        .add_module(bae_ui_collab::CollabUiModule)
        // Window ▸ Plug-in Market….
        .add_module(bae_ui_market::MarketUiModule);
    // Layer sources drawn by other workstreams (05: shape and text layers), used by the
    // renderer and `bae render`.
    if let Err(error) = builder.register_arc::<dyn bae_render::SourceProvider>(
        bae_vector::SHAPE_PROVIDER,
        std::sync::Arc::new(bae_vector::render::ShapeProvider::new()),
    ) {
        tracing::warn!("shape layer source not registered: {error}");
    }
    if let Err(error) = builder.register_arc::<dyn bae_render::SourceProvider>(
        bae_render::VECTOR_FOOTAGE_PROVIDER,
        std::sync::Arc::new(bae_interop_ai::render::VectorFootageProvider::new()),
    ) {
        tracing::warn!("vector footage source not registered: {error}");
    }
    let text = bae_text::render::TextProvider::shared();
    // Expressions' `sourceRectAtTime` measures text and shapes with it.
    text.measure_expressions();
    if let Err(error) = builder
        .register_arc::<dyn bae_render::SourceProvider>(bae_text::TEXT_PROVIDER, text.clone())
    {
        tracing::warn!("text layer source not registered: {error}");
    }
    // AE's colour bars, with the item's name, for footage that cannot be shown.
    if let Err(error) = builder.register_arc::<dyn bae_render::SourceProvider>(
        bae_render::PLACEHOLDER_PROVIDER,
        bae_text::render::PlaceholderProvider::shared(),
    ) {
        tracing::warn!("missing footage source not registered: {error}");
    }
    // First-use work done in the background at startup (shell `warm_up`).
    for (id, task) in [
        (
            "bae.vector.renderer",
            std::sync::Arc::new(bae_vector::render::VectorWarmUp)
                as std::sync::Arc<dyn bae_gpu::WarmUp>,
        ),
        (
            "bae.text.vertical",
            std::sync::Arc::new(bae_text::render::VerticalGlyphWarmUp(text.clone())),
        ),
        ("bae.text.fonts", text),
        ("bae.text.font-names", std::sync::Arc::new(FontNames)),
        (
            "bae.anim.expressions",
            std::sync::Arc::new(ExpressionWarmUp),
        ),
        (
            "bae.script.prelude",
            std::sync::Arc::new(ScriptPrelude(
                builder
                    .resource::<bae_script::ScriptWindows>()
                    .expect("script windows")
                    .clone(),
            )),
        ),
    ] {
        if let Err(error) = builder.register_arc::<dyn bae_gpu::WarmUp>(id, task) {
            tracing::warn!("warm-up task {id} not registered: {error}");
        }
    }
    // Feature modules from other workstreams are added here.
    builder
}

/// Builds an expression engine (runtime, context, prelude) on the warm-up
/// thread, so the first expression evaluated does not build one while the
/// user waits.
struct ExpressionWarmUp;

impl bae_gpu::WarmUp for ExpressionWarmUp {
    fn name(&self) -> &str {
        "expressions"
    }

    fn priority(&self) -> u8 {
        20
    }

    fn run(&self, _gpu: &std::sync::Arc<bae_gpu::GpuContext>) -> Result<(), String> {
        bae_anim::prewarm_expressions();
        Ok(())
    }
}
