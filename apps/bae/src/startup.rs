//! Process startup: command line, directories, logging, crash reports, then the
//! GUI, headless runner or a subcommand.

use std::process::ExitCode;

use bae_app::App;
use bae_platform::cli::{self, CliSubcommand, Invocation};
use bae_platform::crash::{self, CrashConfig};
use bae_platform::logging::{self, LogOptions};
use bae_platform::{AppDirs, console};

/// Runs the assembled application and returns the process exit code.
pub fn run(mut app: App, dirs: AppDirs) -> ExitCode {
    // Windows GUI-subsystem binary started from a terminal: reconnect stdio.
    console::attach_parent_console();

    let registry = app.registry::<CliSubcommand>();
    let invocation = match cli::parse(std::env::args_os(), &registry) {
        Ok(invocation) => invocation,
        Err(error) => {
            // `--help` / `--version` are "errors" that print to stdout and exit 0.
            let _ = error.print();
            return if error.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    if let Invocation::Subcommand { name, matches, .. } = &invocation
        && name == "plugin"
        && matches.subcommand_name() == Some("runner")
    {
        return bae_plugin::native::runner_main();
    }
    let global = invocation.global().clone();
    let is_subcommand = matches!(invocation, Invocation::Subcommand { .. });

    let dirs_ok = dirs.create_all();

    // Subcommands print results on stdout; keep stderr quiet unless asked, and do
    // not litter the log directory with one file per `bae gpu-info`.
    let quiet_default = is_subcommand
        && std::env::var_os(logging::LOG_ENV).is_none()
        && std::env::var_os("RUST_LOG").is_none();
    let log_options = LogOptions {
        filter: global
            .log
            .clone()
            .or_else(|| quiet_default.then(|| "warn".to_owned())),
        file_dir: (!is_subcommand && dirs_ok.is_ok()).then(|| dirs.logs.clone()),
        ..LogOptions::default()
    };
    let _log_guard = match logging::init(&log_options) {
        Ok(guard) => Some(guard),
        Err(error) => {
            eprintln!("{}: logging disabled: {error}", bae_platform::BINARY_NAME);
            None
        }
    };
    if let Err(error) = dirs_ok {
        tracing::warn!("cannot create application directories: {error}");
    }
    tracing::info!("{}", bae_platform::version_line());
    #[cfg(target_os = "linux")]
    if let Some(files) = bae_platform::system::allow_open_files() {
        tracing::info!("up to {files} files may be open");
    }

    crash::install(CrashConfig {
        build: env!("BAE_BUILD_SHA").to_owned(),
        ..CrashConfig::new(dirs.crash_reports.clone())
    });
    if !is_subcommand {
        crate::session::begin(&dirs);
        dirs.delete_old_caches();
    }
    if !is_subcommand && let Some(report) = crash::take_previous_crash(&dirs.crash_reports) {
        tracing::warn!("the previous session crashed; report: {}", report.display());
        app.insert_resource(crate::emergency::PreviousCrash {
            copy: crate::emergency::recovery_copy(&report),
            card: crate::emergency::card_was_gone(&report),
        });
    }
    if !is_subcommand {
        let plugged = plugged_presets(&app);
        bae_ui_motion::register_preset_index(
            &mut app,
            dirs.data.join("Presets"),
            Box::new(|| {
                let folders = bae_aex::preset_folders(&bae_aex::added_folders());
                folders.into_iter().map(|(_, folder)| folder).collect()
            }),
            plugged,
        );
        let tools = plugged_tools(&app);
        app.insert_resource(tools);
        bae_ui_motion::register_preset_writer(
            &mut app,
            std::sync::Arc::new(bae_host::aep::write_preset),
        );
        app.insert_resource(bae_ui_motion::import::RecentFootage::load(
            dirs.state_file("recent-footage.json"),
            crate::recent::KEPT,
        ));
        bae_ui_motion::register_recent_presets(&mut app, dirs.state_file("recent-presets.json"));
        bae_ui_motion::register_quick_apply(&mut app, dirs.state_file("quick-apply.json"));
        bae_ui_motion::register_frame_gallery(&app, dirs.state_file("frames"));
    }
    let prefs = std::sync::Arc::new(if global.smoke_test.is_some() {
        bae_prefs::PrefsStore::default()
    } else {
        bae_host::prefs::open(&dirs)
    });
    // Scripts run from the menus, `bae --headless` and MCP all write files
    // only with "Allow Scripts to Write Files and Access Network".
    if let Some(desktop) = app.resource::<bae_ui_motion::script_services::Desktop>() {
        desktop.use_preferences(&prefs);
    }
    bae_host::prefs::apply(&prefs);
    if global.smoke_test.is_none() {
        crate::graphics_card::choose(&mut app, &dirs, &prefs, !is_subcommand);
    }

    // Installed plugins (user, system, bundled, BAE_PLUGIN_PATH) and the AE
    // plug-ins installed for After Effects (in the background); problems are
    // logged. Not for subcommands that do not use them (`gpu-info`): a plugin
    // that hangs when read must not hold them up.
    let added = crate::folders::added(&prefs.current());
    let menus = app.resource::<bae_ui_motion::scripts::ScriptMenus>();
    let menus = menus.filter(|_| !is_subcommand).cloned();
    crate::folders::begin(menus, dirs.clone(), added);
    if !global.safe_mode && cli::loads_plugins(&invocation, &registry) {
        bae_plugin::load_installed(&app);
        let reading = match cli::asks_for_plugins(&invocation, &registry) {
            true => bae_aex::Reading::AsAsked,
            false if is_subcommand => bae_aex::Reading::First,
            false => bae_aex::Reading::InBackground,
        };
        bae_aex::load_installed(&mut app, reading);
    }
    if !is_subcommand {
        let runtime = app.resource::<bae_plugin::PluginRuntime>().cloned();
        let runtime = runtime.filter(|_| !global.safe_mode);
        let presets = bae_ui_motion::presets_changed(app.resources());
        let market =
            bae_ui_market::Service::start(&dirs, bae_market::Source::bae(), runtime, move |what| {
                if what == bae_ui_market::Changed::PlugIns {
                    presets();
                }
                bae_gpu::warm_up::request_redraw();
            });
        app.insert_resource(market);
    }
    let packages = app
        .resource::<bae_plugin::PluginRuntime>()
        .map(|runtime| {
            runtime.with_host(|host| {
                host.plugins()
                    .filter_map(|plugin| {
                        Some((plugin.id().to_owned(), plugin.package.root.clone()?))
                    })
                    .collect()
            })
        })
        .unwrap_or_default();
    bae_ui_motion::effects::manager::configure(&mut app, packages);

    // Messages of subcommands (e.g. why `bae export-json` cannot open a file)
    // follow the UI language too.
    crate::i18n::init_from_env();
    match invocation {
        Invocation::Subcommand {
            name,
            matches,
            global,
        } => cli::dispatch(&mut app, &name, &matches, &global),
        Invocation::Headless(global) => crate::headless::run(&mut app, &global),
        Invocation::Gui(global) => crate::shell::run(app, &global, prefs),
    }
}

/// The scripts and project templates of the loaded plug-ins: who looks for one among the effects is
/// told where it is.
fn plugged_tools(app: &App) -> bae_ui_motion::effects::PluggedTools {
    use bae_ui::{Invocation, tr};
    use bae_ui_motion::effects::PluggedTool;
    let runtime = app.resource::<bae_plugin::PluginRuntime>().cloned();
    let at = |what: &str, menu: &str| {
        let way: Vec<&str> = menu.split('/').map(tr).collect();
        tr(what).replace("{place}", &way.join(" > "))
    };
    let find = move || {
        let Some(runtime) = &runtime else {
            return Vec::new();
        };
        let scripts = runtime.scripts().into_iter().map(|script| {
            let title = script.info.title.to_string();
            let zh = script.name_zh.unwrap_or_default();
            let chinese = bae_ui::i18n::lang() == bae_ui::i18n::Lang::Zh && !zh.is_empty();
            PluggedTool {
                find: format!("{title}\n{zh}"),
                name: if chinese { zh } else { title },
                place: at("Script: {place}", bae_plugin::scripts::MENU),
                button: tr("Run").to_owned(),
                does: Invocation::new(script.info.id.to_string()),
            }
        });
        let templates = runtime.templates().into_iter().map(|template| {
            let name = tr(&template.name).to_owned();
            PluggedTool {
                find: format!("{}\n{name}", template.name),
                name,
                place: at("Project template: {place}", "File/New/From Template"),
                button: tr("New Project from It").to_owned(),
                does: Invocation::with_params(
                    bae_ui::action::ids::NEW_PROJECT,
                    serde_json::json!({ "template": template.path }),
                ),
            }
        });
        let off = runtime.with_host(|host| host.switched_off().to_vec());
        let off = off.into_iter().map(|effect| {
            let zh = effect.name_zh.unwrap_or_default();
            let chinese = bae_ui::i18n::lang() == bae_ui::i18n::Lang::Zh && !zh.is_empty();
            let mut market = Invocation::plugin_market();
            market.params["search"] = effect.name.as_str().into();
            PluggedTool {
                find: format!("{}\n{zh}", effect.name),
                name: if chinese { zh } else { effect.name },
                place: tr("Too slow for this graphics card, switched off").to_owned(),
                button: tr("Plug-in Market...").to_owned(),
                does: market,
            }
        });
        scripts.chain(templates).chain(off).collect()
    };
    bae_ui_motion::effects::PluggedTools(Box::new(find))
}

/// The animation presets of the loaded plug-ins, by the names the user knows them by.
fn plugged_presets(app: &App) -> bae_ui_motion::FindPlugged {
    let runtime = app.resource::<bae_plugin::PluginRuntime>().cloned();
    let tr = |s: &str| bae_ui::tr(s).to_owned();
    Box::new(move || {
        let files = runtime.iter().flat_map(|r| r.presets());
        let presets = files.map(|f| bae_ui_motion::PluggedPreset {
            plugin: tr(&f.plugin_name),
            name: tr(&f.name),
            // (In English there is nothing else to find it by: who has BAE so types so.)
            also: format!("{}\n{}", f.name, f.plugin_name),
            path: f.path,
        });
        presets.collect()
    })
}
