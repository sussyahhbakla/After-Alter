//! Preferences ▸ Memory & CPU ▸ Graphics Card: the one BAE draws with, and the way back from
//! one it cannot start with. While BAE starts with a chosen card a file says so; it goes when
//! the window shows its first picture. One that is still there at the next start means that
//! this did not end well.

use std::path::PathBuf;
use std::sync::Mutex;

use bae_app::App;
use bae_gpu::{ADAPTER_ENV, AdapterSelection, GpuContextDescriptor};
use bae_platform::AppDirs;
use bae_prefs::{PrefsStore, keys};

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
    if let Some(file) = TRYING.lock().unwrap().take() {
        let _ = std::fs::remove_file(file);
    }
    FAILED.lock().unwrap().take()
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
        // It does not.
        assert_eq!(start(), Some(card));
        TRYING.lock().unwrap().take();
        assert_eq!(start(), None);
        assert_eq!(started().as_deref(), Some("Some Graphics 620"));
        assert_eq!(started(), None);
        assert_eq!(prefs.current().str(keys::GRAPHICS_CARD), "");
        assert_eq!(start(), None);
    }
}
