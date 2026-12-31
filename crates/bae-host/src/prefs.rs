//! The user's preferences when a program starts, with or without a window: reading them,
//! and putting into effect those that are the whole process's (how much memory and GPU
//! memory it takes, whose effects BAE draws itself, hardware decoding).

use std::sync::Arc;

use bae_gpu::level::{self, Chosen, Custom, Level, Limits};
use bae_platform::AppDirs;
use bae_platform::settings::LoadStatus;
use bae_prefs::{Preferences, PrefsStore, keys};

/// The preferences in the user's folder.
pub fn open(dirs: &AppDirs) -> PrefsStore {
    let (store, status) = PrefsStore::open(dirs.config_file(bae_prefs::FILE_NAME));
    // First launch: the scripting preferences come from After Effects.
    if status == LoadStatus::Missing {
        crate::ae_prefs::import_scripting(&store);
    }
    store
}

/// Puts `prefs` into effect, and each change of them from now on.
pub fn apply(prefs: &Arc<PrefsStore>) {
    // Preferences ▸ Memory & CPU ▸ Performance Level.
    let choose = |p: &Preferences| level::choose(chosen_level(p));
    choose(&prefs.current());
    prefs.subscribe(choose);
    // RAM Reserved for Other Applications: a Mac's GPU takes its memory from the same.
    if let Some(installed) = bae_platform::memory::total_bytes() {
        prefs.update_capacity(Some(installed), None);
        let ram = move |p: &Preferences| {
            let reserved = p.int(keys::RAM_RESERVED_GB).max(0) as u64;
            installed.saturating_sub(reserved << 30)
        };
        bae_media::memory::set_ram_for_bae(ram(&prefs.current()));
        prefs.subscribe(move |p| bae_media::memory::set_ram_for_bae(ram(p)));
    }
    // Preferences ▸ Previews ▸ Built-in Replacements: what it does in the place of plug-ins.
    let draw = |p: &Preferences| {
        bae_aex::stay::use_quick_search(p.bool(keys::QUICK_SEARCH_BY_BAE));
        for replacement in bae_aex::catalog::REPLACEMENTS {
            bae_aex::catalog::draw(replacement, p.bool(replacement.setting));
        }
    };
    draw(&prefs.current());
    prefs.subscribe(draw);
    // (At the start only.)
    #[cfg(windows)]
    bae_media::media_foundation::set_hardware_decoding(
        prefs
            .current()
            .bool("import.enable_hardware_accelerated_decoding"),
    );
}

/// Widths and heights of [`keys::PLAY_SIZE`].
const PLAY_SIZES: [(&str, u64); 3] = [("full", 0), ("hd", 1920 * 1080), ("half_hd", 960 * 540)];

/// The performance level of `prefs`, or the user's own numbers.
pub fn chosen_level(prefs: &Preferences) -> Chosen {
    let key = prefs.str(keys::PERFORMANCE_LEVEL);
    if key != "custom" {
        return Level::from_key(key).map_or(Chosen::Auto, Chosen::Level);
    }
    let number = |key| usize::try_from(prefs.int(key)).unwrap_or(1);
    let size = prefs.str(keys::PLAY_SIZE);
    let size = PLAY_SIZES.iter().find(|(key, _)| *key == size);
    Chosen::Custom(Custom {
        percent: number(keys::MAX_GPU_MEMORY_PERCENT) as u32,
        drawn_least: (number(keys::PREVIEW_CACHE_MIB) as u64) << 20,
        decoders: number(keys::MOVIE_DECODERS),
        frames: number(keys::FRAMES_AT_ONCE),
        plug_in_processes: number(keys::PLUG_IN_PROCESSES),
        play_pixels: size.map_or(0, |(_, pixels)| *pixels),
    })
}

/// What the level `key` (`auto` or one of [`Level::key`]) decides on this computer, as
/// Preferences have it.
pub fn level_details(key: &str) -> Vec<(&'static str, serde_json::Value)> {
    let limits = level::limits(Level::from_key(key));
    details(&limits)
}

fn details(limits: &Limits) -> Vec<(&'static str, serde_json::Value)> {
    let size = PLAY_SIZES.iter().find(|(_, n)| *n == limits.play_pixels);
    vec![
        (keys::MAX_GPU_MEMORY_PERCENT, limits.percent.into()),
        (keys::PREVIEW_CACHE_MIB, (limits.drawn_least >> 20).into()),
        (keys::PLAY_SIZE, size.map_or("full", |size| size.0).into()),
        (keys::FRAMES_AT_ONCE, limits.frames.into()),
        (keys::PLUG_IN_PROCESSES, limits.plug_in_processes.into()),
        (keys::MOVIE_DECODERS, limits.decoders.into()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every level goes to Preferences and comes back as the same numbers, once one of them
    /// is changed there.
    #[test]
    fn a_level_becomes_custom_with_its_own_numbers() {
        let mut prefs = Preferences::default();
        assert_eq!(chosen_level(&prefs), Chosen::Auto);
        for level in Level::ALL {
            assert!(prefs.set(keys::PERFORMANCE_LEVEL, level.key()));
            assert_eq!(chosen_level(&prefs), Chosen::Level(level));
            prefs.show_level(&level_details(level.key()));
            assert_eq!(chosen_level(&prefs), Chosen::Level(level));
            let limits = level::limits(Some(level));
            let changed = (limits.percent + 3).min(95);
            prefs.set(keys::MAX_GPU_MEMORY_PERCENT, changed);
            let Chosen::Custom(custom) = chosen_level(&prefs) else {
                panic!("{level:?} is not custom");
            };
            let expected = Custom {
                percent: changed,
                drawn_least: limits.drawn_least,
                decoders: limits.decoders,
                frames: limits.frames,
                plug_in_processes: limits.plug_in_processes,
                play_pixels: limits.play_pixels,
            };
            assert_eq!(custom, expected, "{level:?}");
        }
    }

    /// Settings of 0.2.6, which had two of these and no level.
    #[test]
    fn who_changed_the_memory_settings_before_keeps_them() {
        let old = |data: serde_json::Value| {
            let (prefs, _) = Preferences::from_json(data.as_object().unwrap());
            chosen_level(&prefs)
        };
        let percent = keys::MAX_GPU_MEMORY_PERCENT;
        let cache = keys::PREVIEW_CACHE_MIB;
        assert_eq!(
            old(serde_json::json!({ percent: 80, cache: 512 })),
            Chosen::Auto
        );
        let Chosen::Custom(custom) = old(serde_json::json!({ percent: 95, cache: 512 })) else {
            panic!("95 % is lost");
        };
        assert_eq!((custom.percent, custom.frames), (95, 3));
        assert!(matches!(
            old(serde_json::json!({ cache: 128 })),
            Chosen::Custom(_)
        ));
    }

    /// What BAE draws for plug-ins can be given back to them: each has its setting, which
    /// is on.
    #[test]
    fn every_replacement_has_its_setting() {
        let prefs = bae_prefs::Preferences::default();
        for replacement in bae_aex::catalog::REPLACEMENTS {
            assert!(prefs.bool(replacement.setting), "{}", replacement.name);
        }
    }
}
