//! What the AE plug-ins installed here put into the menus: they are started as BAE starts
//! them, without a window.
//!
//! `cargo test -p bae-shell --lib commands_of_installed -- --ignored --nocapture`

use super::*;
use std::time::{Duration, Instant};

#[test]
#[ignore = "starts the plug-ins installed here"]
fn commands_of_installed_plug_ins_are_in_the_menus() {
    let mut gui = Gui::new();
    gui.app
        .insert_resource(bae_platform::AppDirs::resolve().unwrap());
    // (As the window does: a command-line render starts none of them.)
    bae_aex::load_installed(&mut gui.app, bae_aex::Reading::InBackground);
    let menu = gui.app.registry::<bae_ui::MenuItemSpec>();
    let owner = bae_app::Owner::plugin("bae-aex");
    let began = Instant::now();
    let mut changed = (0, began);
    // (Until the last of them said nothing new for a while; reading them all comes first.)
    let over = |(number, since): (u64, Instant)| number > 0 && since.elapsed().as_secs() >= 8;
    while began.elapsed() < Duration::from_secs(100) && !over(changed) {
        bae_aex::stay::tell(0, true, None, 1, || 0);
        let number = bae_aex::stay::menus_number();
        if changed.0 != number {
            changed = (number, Instant::now());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    bae_ui_motion::plugin_menus::refresh(&menu, &owner);
    let tree = bae_ui::menu::build_menus_localized(&menu.snapshot(), "motion", &str::to_owned);
    let mut before = String::new();
    for (_, spec) in tree.items() {
        if let Some(plugin) = spec.params.get("plugin").and_then(|p| p.as_str()) {
            let path = std::path::Path::new(plugin);
            let id = spec.params["id"].as_i64().unwrap_or(0) as i32;
            let (enabled, checked) = bae_aex::stay::state(path, id);
            println!(
                "{} > {} (below {before}): {}, enabled {enabled}, checked {checked}",
                spec.path.join(" > "),
                spec.title,
                path.file_stem().unwrap_or_default().to_string_lossy(),
            );
        }
        before.clone_from(&spec.title);
    }
    println!("they stay: {} processes", bae_aex::stay::processes().len());
}
