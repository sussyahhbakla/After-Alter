//! The keyboard shortcuts the user changed in After Effects as changes of BAE's keymap.

use bae_prefs::ae::Shortcut;
use bae_ui::keymap::{Binding, Keymap, KeymapOverrides};
use bae_ui::{Chord, Invocation};

use super::*;

/// A shortcut of AE's that BAE cannot have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotMoved {
    /// AE's name of the command (`ToggleTransmit`).
    pub command: String,
    /// BAE's command for it and its parameters, when that is not what is missing.
    pub action: Option<(&'static str, serde_json::Value)>,
    /// In AE's notation; empty: the command has none now.
    pub keys: String,
}

/// `changed` as changes of `keymap`, BAE's before the user's own changes: how many
/// commands that are, and what is left out. `live`: whether a command runs in BAE.
pub fn changes(
    changed: &[Shortcut],
    keymap: &Keymap,
    live: &dyn Fn(&Key) -> bool,
) -> (KeymapOverrides, usize, Vec<NotMoved>) {
    let mac = cfg!(target_os = "macos");
    let (mut add, mut left, mut moved) = (Vec::new(), Vec::new(), 0);
    let mut out = KeymapOverrides::default();
    for change in changed {
        let key = key_of(change);
        let runs = |k: &&Key| k.flags & NATIVE == 0 && !k.action.is_empty() && live(k);
        let Some(key) = key.filter(runs) else {
            left.push(NotMoved {
                command: change.command.clone(),
                action: None,
                keys: change.keys.join(", "),
            });
            continue;
        };
        let runs = Invocation::with_params(key.action, params(key));
        let same = |b: &&Binding| b.invocation() == runs;
        let mut there: Vec<&Binding> = keymap.bindings.iter().filter(same).collect();
        // One of BAE's commands can be several of AE's, each for its panel.
        if there.iter().any(|b| b.when.as_deref() == key.scope()) {
            there.retain(|b| b.when.as_deref() == key.scope());
        }
        let when = match there.first() {
            Some(first) => first.when.clone(),
            None => key.scope().map(str::to_owned),
        };
        let parsed = |chord: String| Chord::parse(&chord).ok();
        let mut now = Vec::new();
        for raw in &change.keys {
            match in_bae(raw, mac).and_then(parsed) {
                Some(chord) => now.push(chord),
                None => left.push(NotMoved {
                    command: change.command.clone(),
                    action: Some((key.action, params(key))),
                    keys: raw.clone(),
                }),
            }
        }
        // (A shortcut only BAE has stays.)
        let of_ae: Vec<_> = key.chords(mac).into_iter().filter_map(parsed).collect();
        for b in &there {
            if of_ae.contains(&b.chord) && !now.contains(&b.chord) {
                out.unbind(b.chord, b.when.clone());
            }
        }
        for chord in now {
            if !there.iter().any(|b| b.chord == chord) {
                let binding = Binding {
                    chord,
                    action: runs.id.clone(),
                    params: runs.params.clone(),
                    when: when.clone(),
                };
                add.push(binding);
            }
        }
        moved += 1;
    }
    // After all that were taken away: a shortcut can go from one command to another.
    for binding in add {
        out.bind(binding);
    }
    (out, moved, left)
}

/// A shortcut in AE's notation as `Chord::parse` reads it.
fn in_bae(keys: &str, mac: bool) -> Option<String> {
    let mut chord = match mac {
        true => bae_catalog::mac_chords(keys),
        false => bae_catalog::chords(keys, false),
    };
    let chord = chord.pop()?;
    Some(if mac {
        bae_catalog::mac_system_key(chord)
    } else {
        chord
    })
}

/// AE's command in BAE.
pub fn key_of(change: &Shortcut) -> Option<&'static Key> {
    let is = |k: &&Key| k.context == change.context && k.command == change.command;
    keys().iter().find(is)
}

/// The shortcuts of `change` as BAE shows them; those it cannot have in AE's words.
pub fn shown(change: &Shortcut) -> Vec<String> {
    let chord = |keys: &String| {
        let chord = in_bae(keys, cfg!(target_os = "macos"));
        let chord = chord.and_then(|c| Chord::parse(&c).ok());
        chord.map_or_else(|| keys.clone(), |c| c.display())
    };
    change.keys.iter().map(chord).collect()
}

/// The parameters of BAE's command for `key`.
pub fn params(key: &Key) -> serde_json::Value {
    match key.params {
        "" => serde_json::Value::Null,
        params => serde_json::from_str(params).expect("catalog params are JSON"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(command: &str, keys: &[&str]) -> Shortcut {
        let key = super::super::keys().iter().find(|k| k.command == command);
        Shortcut {
            context: key.map_or("CSwitchboard", |k| k.context).into(),
            command: command.into(),
            keys: keys.iter().map(|k| (*k).to_owned()).collect(),
        }
    }

    #[test]
    fn shortcuts_changed_in_ae_are_changed_in_bae() {
        let cmd = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        let live = |k: &Key| k.status.works();
        let keymap = Keymap::new("AE", ae_bindings(keys(), &live));
        let action = |km: &Keymap, chord: &str, panel: Option<&str>| {
            let chord = Chord::parse(chord).unwrap();
            km.lookup(&chord, panel).map(|b| b.action.clone())
        };
        let settings = action(&keymap, "Cmd+K", None).unwrap();
        let split = action(&keymap, "Cmd+Shift+D", None).unwrap();
        // Composition Settings goes to F5, and Split Layer to where it was.
        let edits = [
            changed("CompSettings", &["F5"]),
            changed("SplitLayer", &[&format!("{cmd}+K")]),
            changed("ToggleTransmit", &["F6"]),
            changed("NoSuchCommand", &[]),
            changed("AddMarker", &["PadMultiply", "Umlaut_A"]),
        ];
        let (overrides, moved, left) = changes(&edits, &keymap, &live);
        let now = keymap.with_overrides(&overrides);
        assert_eq!(action(&now, "F5", None), Some(settings));
        assert_eq!(action(&now, "Cmd+K", None), Some(split));
        assert_eq!(action(&now, "Cmd+Shift+D", None), None);
        assert_eq!(moved, 3);
        let left: Vec<_> = left.iter().map(|l| (&*l.command, &*l.keys)).collect();
        assert_eq!(
            left,
            [
                ("ToggleTransmit", "F6"),
                ("NoSuchCommand", ""),
                ("AddMarker", "Umlaut_A")
            ]
        );
        // Without a change nothing is different.
        assert!(changes(&[], &keymap, &live).0.is_empty());
        let key = keys().iter().find(|k| k.command == "CompSettings").unwrap();
        let same = changed("CompSettings", &[&format!("{cmd}+K")]);
        assert_eq!(key.keys, "Ctrl+K");
        assert!(changes(&[same], &keymap, &live).0.is_empty());
    }
}
