//! Keys that something else hears of before they are BAE's: a control an AE plug-in draws
//! itself, which the user clicked. It says whether a key was for it; that takes a moment (the
//! plug-in is a program of its own), and a key that was not then does what it always does.

use egui::{Context, Id, Key, Modifiers};

use crate::action::Invocation;

/// A key held back.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldKey {
    /// The key.
    pub key: Key,
    /// What was held with it.
    pub modifiers: Modifiers,
    /// What it does in BAE, where whoever hears of it first does not want it.
    pub then: Option<Invocation>,
}

#[derive(Clone, Default)]
struct State {
    /// Who, and in which frame it said so last.
    who: Option<(Id, u64)>,
    keys: Vec<HeldKey>,
}

fn state<R>(ctx: &Context, f: impl FnOnce(&mut State, u64) -> R) -> R {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| f(d.get_temp_mut_or_default(Id::new("bae-key-first")), now))
}

/// `who` wants to hear of the keys first, for as long as it says so in every frame. The ones
/// pressed since the last frame.
pub fn claim(ctx: &Context, who: Id) -> Vec<HeldKey> {
    state(ctx, |s, now| {
        let mine = s.who.is_some_and(|(id, _)| id == who);
        s.who = Some((who, now));
        let keys = std::mem::take(&mut s.keys);
        if mine { keys } else { Vec::new() }
    })
}

/// Whether anybody does.
pub(crate) fn is_claimed(ctx: &Context) -> bool {
    state(ctx, |s, now| s.who.is_some_and(|(_, at)| at + 1 >= now))
}

pub(crate) fn hold(ctx: &Context, keys: Vec<HeldKey>) {
    if !keys.is_empty() {
        state(ctx, |s, _| s.keys.extend(keys));
    }
}

/// The number AE has for a key (`PF_KeyCode`): what it types, in capitals, or which control
/// key it is. `None`: AE has none.
pub fn ae_code(key: Key) -> Option<u32> {
    const TYPES: u32 = 1 << 31;
    let pad = crate::keymap::NUMPAD.iter().find(|(_, k, _)| *k == key);
    if let Some((name, ..)) = pad {
        return Some(match *name {
            "PadClear" => 41,
            "PadEnter" => 5,
            "PadMultiply" => TYPES | u32::from(b'*'),
            "PadSlash" => TYPES | u32::from(b'/'),
            "PadPlus" => TYPES | u32::from(b'+'),
            "PadMinus" => TYPES | u32::from(b'-'),
            "PadDecimal" => TYPES | u32::from(b'.'),
            digit => TYPES | u32::from(*digit.as_bytes().last()?),
        });
    }
    let function = |first: Key| (key as u32).wrapping_sub(first as u32);
    Some(match key {
        Key::Space => 1,
        Key::Backspace => 2,
        Key::Tab => 3,
        Key::Enter => 4,
        Key::Escape => 6,
        Key::Insert => 34,
        Key::Delete => 35,
        Key::Home => 36,
        Key::End => 37,
        Key::PageUp => 38,
        Key::PageDown => 39,
        Key::ArrowLeft => 42,
        Key::ArrowRight => 43,
        Key::ArrowUp => 44,
        Key::ArrowDown => 45,
        _ if function(Key::F1) < 20 => 7 + function(Key::F1),
        _ => {
            let mut typed = match key {
                Key::Comma => ",",
                Key::Period => ".",
                Key::Minus => "-",
                Key::Plus => "+",
                Key::Equals => "=",
                Key::Semicolon => ";",
                Key::Colon => ":",
                Key::Backslash => "\\",
                Key::Slash => "/",
                Key::OpenBracket => "[",
                Key::CloseBracket => "]",
                Key::Backtick => "`",
                Key::Quote => "'",
                other => other.name(),
            }
            .bytes();
            match (typed.next(), typed.next()) {
                (Some(one), None) => TYPES | u32::from(one.to_ascii_uppercase()),
                _ => return None,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What After Effects 26.2.1 sent for these keys.
    #[test]
    fn keys_have_the_numbers_of_ae() {
        for (key, code) in [
            (Key::A, 0x8000_0041),
            (Key::Z, 0x8000_005a),
            (Key::ArrowLeft, 0x2a),
            (Key::Space, 1),
            (Key::Enter, 4),
            (Key::F5, 0xb),
            (Key::Num7, 0x8000_0037),
            (Key::F33, 0x8000_0037),
            (Key::OpenBracket, 0x8000_005b),
        ] {
            assert_eq!(ae_code(key), Some(code), "{key:?}");
        }
    }

    #[test]
    fn the_keys_go_to_who_asked_for_them() {
        let ctx = Context::default();
        let (one, two) = (Id::new(1), Id::new(2));
        let held = |key| HeldKey {
            key,
            modifiers: Modifiers::NONE,
            then: None,
        };
        let frame = |look: &mut dyn FnMut(&mut egui::Ui)| {
            ctx.run_ui(Default::default(), look).textures_delta.clear();
        };
        frame(&mut |ui| {
            assert!(!is_claimed(ui.ctx()));
            assert!(claim(ui.ctx(), one).is_empty());
            assert!(is_claimed(ui.ctx()));
            hold(ui.ctx(), vec![held(Key::A)]);
            assert_eq!(claim(ui.ctx(), one), [held(Key::A)]);
            // Those pressed for somebody else are nobody's.
            hold(ui.ctx(), vec![held(Key::B)]);
            assert!(claim(ui.ctx(), two).is_empty());
        });
        // Nobody says so any more.
        for _ in 0..2 {
            frame(&mut |_| {});
        }
        frame(&mut |ui| assert!(!is_claimed(ui.ctx())));
    }
}
