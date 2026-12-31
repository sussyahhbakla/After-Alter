//! Preferences ▸ Memory & CPU ▸ Graphics Card: the one BAE draws with, and the way back from
//! one it cannot start with. While BAE starts with a chosen card a file says so; it goes when
//! the window shows its first picture. One that is still there at the next start means that
//! this did not end well.

use std::path::PathBuf;
use std::sync::Mutex;

use bae_app::App;
use bae_gpu::wgpu::{AdapterInfo, DeviceType};
use bae_gpu::{ADAPTER_ENV, AdapterSelection, GpuContextDescriptor};
use bae_platform::AppDirs;
use bae_prefs::{PrefsStore, keys};
use bae_ui::i18n::tr;

/// The card was lost, and another one draws. (Where it is the same again:
/// `shell::GPU_LOST_NOTICE`.)
pub(crate) const OTHER_CARD: &str = "The graphics card stopped responding and did not come back. BAE goes on with “{card}”; your project is unchanged and cached frames were dropped.";
/// The card was lost, and there is no other one.
pub(crate) const NO_OTHER_CARD: &str = "The graphics card stopped responding and did not come back. The processor draws now, which is much slower. Your project is unchanged: save it and start BAE again, or the computer if that does not help.";

/// The card being tried is in it, while it is.
static TRYING: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The one BAE did not start with, until the user is told.
static FAILED: Mutex<Option<String>> = Mutex::new(None);

/// The card of `prefs` is the one the app's GPU context is made with. `window`: BAE starts
/// with its window, not to run a command.
pub(crate) fn choose(app: &mut App, dirs: &AppDirs, prefs: &PrefsStore, window: bool) {
    let card = prefs.current().str(keys::GRAPHICS_CARD).to_owned();
    if card.is_empty() || std::env::var_os(ADAPTER_ENV).is_some() {
        return;
    }
    if window {
        let file = dirs.state_file("graphics-card-trying");
        if std::fs::read_to_string(&file).is_ok_and(|tried| tried == card) {
            let _ = std::fs::remove_file(&file);
            gave_up(prefs, card);
            return;
        }
        match std::fs::write(&file, &card) {
            Ok(()) => *TRYING.lock().unwrap() = Some(file),
            // Without it a card BAE cannot start with would keep it from starting for good.
            Err(error) => {
                tracing::warn!("the graphics card {card} is not tried: {error}");
                return;
            }
        }
    }
    let mut desc = (app.resource::<GpuContextDescriptor>().cloned()).unwrap_or_default();
    desc.adapter = AdapterSelection::Named(card);
    app.insert_resource(desc);
}

/// BAE does not start with `card`: from now on it chooses itself.
pub(crate) fn gave_up(prefs: &PrefsStore, card: String) {
    tracing::warn!("BAE did not start with the graphics card {card}: it chooses one itself");
    let mut changed = (*prefs.current()).clone();
    changed.set(keys::GRAPHICS_CARD, "");
    if let Err(error) = prefs.set(changed) {
        tracing::warn!("the graphics card stays in the preferences: {error}");
    }
    *FAILED.lock().unwrap() = Some(card);
}

/// The window shows a picture. The card that BAE did not start with, once.
pub(crate) fn started() -> Option<String> {
    not_to_blame();
    FAILED.lock().unwrap().take()
}

/// BAE ends, and if it was still starting, it was not the card that kept it from it.
pub(crate) fn not_to_blame() {
    if let Some(file) = TRYING.lock().unwrap().take() {
        let _ = std::fs::remove_file(file);
    }
}

/// What the user is told when BAE draws with `now` after `lost`, one of `all`, was lost; none
/// where it is the same card.
pub(crate) fn went_over(
    lost: &AdapterInfo,
    now: &AdapterInfo,
    all: &[AdapterInfo],
) -> Option<String> {
    let card = bae_gpu::card_name(now, all);
    if card == bae_gpu::card_name(lost, all) {
        return None;
    }
    Some(match now.device_type {
        DeviceType::Cpu => tr(NO_OTHER_CARD).to_owned(),
        _ => tr(OTHER_CARD).replace("{card}", &card),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_bae_does_not_start_with_is_given_up() {
        let folder = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under_root(folder.path());
        dirs.create_all().unwrap();
        let prefs = PrefsStore::default();
        let mut chosen = (*prefs.current()).clone();
        chosen.set(keys::GRAPHICS_CARD, "Some Graphics 620");
        prefs.set(chosen).unwrap();
        let start = || {
            let mut app = bae_app::AppBuilder::new().build();
            choose(&mut app, &dirs, &prefs, true);
            let desc = app.resource::<GpuContextDescriptor>().cloned();
            desc.map(|desc| desc.adapter)
        };
        let card = AdapterSelection::Named("Some Graphics 620".into());
        // It shows its window, twice.
        for _ in 0..2 {
            assert_eq!(start(), Some(card.clone()));
            assert_eq!(started(), None);
        }
        // The user logs out before.
        assert_eq!(start(), Some(card.clone()));
        not_to_blame();
        // It does not.
        assert_eq!(start(), Some(card));
        TRYING.lock().unwrap().take();
        assert_eq!(start(), None);
        assert_eq!(started().as_deref(), Some("Some Graphics 620"));
        assert_eq!(started(), None);
        assert_eq!(prefs.current().str(keys::GRAPHICS_CARD), "");
        assert_eq!(start(), None);
    }

    #[test]
    fn another_card_after_a_lost_one_is_named() {
        let card = |name: &str, address: &str, device_type| AdapterInfo {
            name: name.into(),
            vendor: 0,
            device: 0,
            device_type,
            device_pci_bus_id: address.into(),
            driver: String::new(),
            driver_info: String::new(),
            backend: bae_gpu::wgpu::Backend::Vulkan,
            subgroup_min_size: 0,
            subgroup_max_size: 0,
            transient_saves_memory: None,
            limit_bucket: None,
        };
        let first = card("Some RTX 3090", "0000:01:00.0", DeviceType::DiscreteGpu);
        let twin = card("Some RTX 3090", "0000:41:00.0", DeviceType::DiscreteGpu);
        let inside = card(
            "Some Graphics 770",
            "0000:00:02.0",
            DeviceType::IntegratedGpu,
        );
        let software = card("llvmpipe", "", DeviceType::Cpu);
        let all = [
            first.clone(),
            twin.clone(),
            inside.clone(),
            software.clone(),
        ];
        assert_eq!(went_over(&first, &first, &all), None);
        let said = |now: &AdapterInfo, all: &[AdapterInfo]| went_over(&first, now, all).unwrap();
        assert!(said(&inside, &all).contains("“Some Graphics 770”"));
        assert!(said(&twin, &all).contains("“Some RTX 3090 (0000:41:00.0)”"));
        // The driver does not list the lost one any more.
        assert!(said(&twin, &all[1..]).contains("“Some RTX 3090”"));
        assert!(said(&software, &all[2..]).contains("The processor draws"));
    }
}
