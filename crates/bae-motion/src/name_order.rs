//! The order AE 26.2.1 puts names in: the items of the Project panel and what a script counts in
//! (`app.project.item(3)`), docs/reference/ae/interaction/project-panel-order.md.

use std::cmp::Ordering;

/// AE's order of names: numbers in them by what they are ("Shot 2", "Shot 10"), the rest by the
/// characters' codes, small and capital letters of ASCII the same. What is between two numbers is
/// compared as a whole: "a10" comes before "a 1".
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let ((x, more), (y, still)) = (part(a), part(b));
        let order = match (x.starts_with(is_digit), y.starts_with(is_digit)) {
            (true, true) => by_number(x, y),
            _ => x.chars().map(code).cmp(y.chars().map(code)),
        };
        if order.is_ne() || x.is_empty() {
            return order;
        }
        (a, b) = (more, still);
    }
}

/// (Those as wide as a Chinese character, too.)
fn is_digit(c: char) -> bool {
    matches!(c, '0'..='9' | '０'..='９')
}

/// The digits or the other characters `name` begins with, and what follows.
fn part(name: &str) -> (&str, &str) {
    let digits = name.starts_with(is_digit);
    let end = name.find(|c| is_digit(c) != digits);
    name.split_at(end.unwrap_or(name.len()))
}

fn by_number(a: &str, b: &str) -> Ordering {
    let (a, b) = (digits(a), digits(b));
    (a.clone().count().cmp(&b.clone().count())).then_with(|| a.cmp(b))
}

fn digits(number: &str) -> impl Iterator<Item = u32> + Clone {
    let number = number.trim_start_matches(['0', '０']);
    number.chars().map(code)
}

/// The order of the characters: that of their UTF-16, digits among ASCII's.
fn code(c: char) -> u32 {
    match c.to_ascii_lowercase() as u32 {
        wide @ 0xff10..=0xff19 => wide - 0xff10 + '0' as u32,
        wide @ 0x1_0000.. => 0xd800 + wide,
        high @ 0xe000.. => 0x20_0000 + high,
        code => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 101 names as AE 26.2.1 has them (`app.project.item`), made in the other order: what is the
    /// same stays as it was made.
    #[test]
    fn names_are_in_the_order_of_ae() {
        let ae = [
            " b",
            "!b",
            "#b",
            "$b",
            "(b",
            "-1",
            "-2",
            "-10",
            "-b",
            "00",
            "0",
            "01",
            "1",
            "1.2",
            "1.5",
            "1.10",
            "2",
            "10",
            "[b",
            "_b",
            "A",
            "a",
            "a001",
            "a01",
            "a1",
            "a1 b",
            "a1-2",
            "a1.png",
            "a1_2",
            "a1a",
            "a1b",
            "A2",
            "a02",
            "a2",
            "a10",
            "a 1",
            "a(1)",
            "a+1",
            "a-1",
            "a.1",
            "a[",
            "a^",
            "a_1",
            "ab",
            "ab1",
            "ae",
            "af",
            "aZ",
            "az",
            "a{",
            "a~",
            "a\u{a0}1",
            "aé",
            "b",
            "B",
            "e",
            "f",
            "I",
            "i",
            "SHOT 1",
            "shot 1",
            "Shot 1",
            "shot_9_v3",
            "shot_010_v2",
            "shot_010_v10",
            "shot_100_v1",
            "ss",
            "x02y1",
            "x2y9",
            "x2y10",
            "x10y1",
            "Z",
            "z",
            "{b",
            "~b",
            "²",
            "½",
            "Ä",
            "É",
            "ß",
            "ä",
            "è",
            "é",
            "İ",
            "ı",
            "Ω",
            "ω",
            "Я",
            "я",
            "あ",
            "ア",
            "中",
            "素材1",
            "素材2",
            "素材10",
            "素材 2",
            "阿",
            "가",
            "😀",
            "Ａ",
            "ａ",
        ];
        for (i, a) in ae.iter().enumerate() {
            for b in &ae[i..] {
                assert!(by_name(a, b).is_le(), "{a:?}, {b:?}");
                assert_eq!(by_name(a, b), by_name(b, a).reverse(), "{a:?}, {b:?}");
            }
        }
        for same in [["a1", "A01"], ["x", "X"], ["0", "00"], ["素材１", "素材1"]] {
            assert!(by_name(same[0], same[1]).is_eq(), "{same:?}");
        }
        // Numbers of any length, and wide digits.
        for [a, b] in [
            ["9", "99999999999999999999999"],
            ["99999999999999999999998", "99999999999999999999999"],
            ["素材２", "素材１０"],
        ] {
            assert!(by_name(a, b).is_lt(), "{a}, {b}");
        }
    }
}
