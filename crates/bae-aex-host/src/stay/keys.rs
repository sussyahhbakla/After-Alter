//! The keys by the names BAE's shortcuts have for them and by the system's numbers.

/// The system's number of the key BAE's shortcuts call `name`.
pub fn number(name: &str) -> Option<i32> {
    let named = NAMED.iter().find(|(n, _)| *n == name);
    named.map(|(_, number)| *number).or_else(|| other(name))
}

#[cfg(windows)]
const NAMED: &[(&str, i32)] = &[
    ("Space", 0x20),
    ("Enter", 0x0d),
    ("Tab", 0x09),
    ("Escape", 0x1b),
    ("Backspace", 0x08),
    ("Insert", 0x2d),
    ("Delete", 0x2e),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
];

/// Letters and digits have their own number, the function keys follow one another.
#[cfg(windows)]
fn other(name: &str) -> Option<i32> {
    match name.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => Some(i32::from(c.to_ascii_uppercase())),
        [b'F', number @ ..] => {
            let number: i32 = std::str::from_utf8(number).ok()?.parse().ok()?;
            (1..=24).contains(&number).then_some(0x6f + number)
        }
        _ => None,
    }
}

#[cfg(not(windows))]
const NAMED: &[(&str, i32)] = &[
    ("Space", 49),
    ("Enter", 36),
    ("Tab", 48),
    ("Escape", 53),
    ("Backspace", 51),
    ("Delete", 117),
    ("Home", 115),
    ("End", 119),
    ("PageUp", 116),
    ("PageDown", 121),
    ("Left", 123),
    ("Right", 124),
    ("Down", 125),
    ("Up", 126),
];

/// A key has a number for its place: letters and digits as they are on an American keyboard.
#[cfg(not(windows))]
fn other(name: &str) -> Option<i32> {
    const PLACES: &str = "ASDFHGZXCV-BQWERYT123465-97-80-OU-IP-LJ-K----NM";
    const FUNCTIONS: [i32; 20] = [
        122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90,
    ];
    match name.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => {
            let place = PLACES.find(char::from(c.to_ascii_uppercase()))?;
            Some(place as i32)
        }
        [b'F', number @ ..] => {
            let number: usize = std::str::from_utf8(number).ok()?.parse().ok()?;
            FUNCTIONS.get(number.checked_sub(1)?).copied()
        }
        _ => None,
    }
}

/// The name of the key with that number.
pub fn name(key: i32) -> Option<String> {
    let named = NAMED.iter().map(|(name, _)| (*name).to_owned());
    let signs = ('A'..='Z').chain('0'..='9').map(String::from);
    let functions = (1..=24).map(|n| format!("F{n}"));
    let mut all = named.chain(signs).chain(functions);
    all.find(|name| number(name) == Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_the_systems_numbers() {
        let numbers = |names: &[&str]| -> Vec<_> { names.iter().map(|n| number(n)).collect() };
        let names = ["A", "E", "M", "5", "0", "F1", "F12", "F99", "Ctrl", "É"];
        #[cfg(windows)]
        let is = [0x41, 0x45, 0x4d, 0x35, 0x30, 0x70, 0x7b];
        #[cfg(not(windows))]
        let is = [0, 14, 46, 23, 29, 122, 111];
        let is = is.map(Some).into_iter().chain([None; 3]);
        assert_eq!(numbers(&names), is.collect::<Vec<_>>());
    }

    #[test]
    fn a_number_gives_the_name_again() {
        for key in ["Space", "Tab", "S", "7", "F9", "Left"] {
            assert_eq!(name(number(key).unwrap()).as_deref(), Some(key));
        }
        assert_eq!(name(-1), None);
        assert_eq!(name(0xffff), None);
    }
}
