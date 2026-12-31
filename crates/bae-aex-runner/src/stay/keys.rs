//! The combinations of keys BAE acts on itself ([`Keys`]). A plug-in that looks at the keyboard
//! sees them as well and would act on them, too: while one is held, its key is up for the
//! plug-in. All other keys are what they are.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use bae_aex_host::stay::{Keys, keys::number};

/// One of them: Ctrl, Shift, Alt and Cmd (the Windows key), and the system's number of the key.
struct Kept {
    with: [bool; 4],
    key: i32,
}

static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);

/// BAE takes these and no others from here on.
pub(super) fn keep(keys: &[Keys]) {
    let kept = |keys: &Keys| {
        let key = number(&keys.key);
        if key.is_none() {
            eprintln!("bae-aex-runner: no key is called {:?}", keys.key);
        }
        let with = [keys.ctrl, keys.shift, keys.alt, keys.command];
        Some(Kept { with, key: key? })
    };
    let kept: Vec<Kept> = keys.iter().filter_map(kept).collect();
    ANY.store(!kept.is_empty(), Ordering::Relaxed);
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = kept;
}

/// Whether `key` is part of one that BAE takes, with what is `down` now.
pub(super) fn are_kept(key: i32, down: impl Fn(i32) -> bool) -> bool {
    // (Asked for every key thirty times a second.)
    if !ANY.load(Ordering::Relaxed) {
        return false;
    }
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let mut of_key = kept.iter().filter(|kept| kept.key == key).peekable();
    if of_key.peek().is_none() {
        return false;
    }
    let with = MODIFIERS.map(|either| either.iter().any(|key| down(*key)));
    of_key.any(|kept| kept.with == with)
}

/// The numbers of Ctrl, Shift, Alt and Cmd (the Windows key).
#[cfg(windows)]
const MODIFIERS: [&[i32]; 4] = [&[0x11], &[0x10], &[0x12], &[0x5b, 0x5c]];
#[cfg(not(windows))]
const MODIFIERS: [&[i32]; 4] = [&[59, 62], &[56, 60], &[58, 61], &[55, 54]];

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the key of what is kept, only with just its modifiers, and only as long as it is
    /// kept.
    #[test]
    fn the_key_of_what_bae_takes_is_up() {
        let (space, enter) = (number("Space").unwrap(), number("Enter").unwrap());
        let [ctrl, shift, _, command] = MODIFIERS.map(|either| *either.last().unwrap());
        let kept = |held: &[i32], key| are_kept(key, |k| held.contains(&k));
        assert!(!kept(&[ctrl, space], space));
        let with_ctrl = |key: &str| Keys {
            ctrl: true,
            key: key.into(),
            ..Keys::default()
        };
        keep(&[with_ctrl("Space"), with_ctrl("Enter"), with_ctrl("No Key")]);
        assert!(kept(&[ctrl, space], space) && kept(&[ctrl, enter], enter));
        assert!(!kept(&[ctrl, space], ctrl), "Ctrl is down all the same");
        assert!(!kept(&[space], space) && !kept(&[shift, space], space));
        assert!(!kept(&[ctrl, shift, space], space) && !kept(&[command, space], space));
        keep(&[]);
        assert!(!kept(&[ctrl, space], space));
    }
}
