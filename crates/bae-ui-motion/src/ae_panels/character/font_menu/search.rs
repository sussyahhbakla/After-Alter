//! Index the names once on the font thread. Map a hit back to the spelling
//! the user sees only for rows on screen, including hits inside a syllable.
use super::Family;
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Spelling {
    #[default]
    Plain,
    Pinyin,
    Initials,
}

fn append(out: &mut String, c: char, spelling: Spelling) {
    if c.is_whitespace() || matches!(c, '-' | '‐' | '‑') {
        return;
    }
    if spelling != Spelling::Plain && !c.is_alphanumeric() {
        return;
    }
    if spelling != Spelling::Plain
        && let Some(s) = bae_ui::find::syllable(c)
    {
        out.push_str(if spelling == Spelling::Initials {
            &s[..1]
        } else {
            s
        });
    } else {
        out.extend(c.to_lowercase());
    }
}

pub(super) fn fold(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        append(&mut out, c, Spelling::Plain);
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Name {
    #[default]
    English,
    Chinese,
    Face(usize),
}

pub(super) struct Alias {
    name: Name,
    spelling: Spelling,
    key: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Hit {
    name: Name,
    spelling: Spelling,
    start: usize,
}

impl Hit {
    pub fn face(self, family: &Family) -> &str {
        match self.name {
            Name::Face(i) => &family.faces()[i].postscript_name,
            _ => family.default_face(),
        }
    }

    /// Byte range of the match in the original UTF-8 name.
    pub fn highlight(self, family: &Family, len: usize) -> (&str, Range<usize>) {
        let text = match self.name {
            Name::English => &family.name,
            Name::Chinese => family
                .chinese
                .get()
                .and_then(Option::as_ref)
                .unwrap_or(&family.name),
            Name::Face(i) => &family.faces()[i].postscript_name,
        };
        let mut folded = String::new();
        let mut start = None;
        for (byte, c) in text.char_indices() {
            append(&mut folded, c, self.spelling);
            if folded.len() > self.start {
                let from = *start.get_or_insert(byte);
                if folded.len() >= self.start + len {
                    return (text, from..byte + c.len_utf8());
                }
            }
        }
        (text, 0..0)
    }
}

impl Family {
    pub(super) fn index_aliases(&self) {
        let mut aliases = Vec::new();
        let mut add_sounds = |name, text: &str| {
            if let Some((whole, initials)) = bae_ui::find::said(text) {
                for (key, spelling) in [(whole, Spelling::Pinyin), (initials, Spelling::Initials)] {
                    aliases.push(Alias {
                        name,
                        spelling,
                        key,
                    });
                }
            }
        };
        add_sounds(Name::English, &self.name);
        if let Some(Some(chinese)) = self.chinese.get() {
            add_sounds(Name::Chinese, chinese);
            aliases.push(Alias {
                name: Name::Chinese,
                spelling: Spelling::Plain,
                key: fold(chinese),
            });
        }
        for (i, face) in self.faces().iter().enumerate() {
            aliases.push(Alias {
                name: Name::Face(i),
                spelling: Spelling::Plain,
                key: fold(&face.postscript_name),
            });
        }
        let _ = self.aliases.set(aliases);
    }

    /// Exact match, prefix, then substring. Ties keep family order.
    pub(super) fn find(&self, query: &str) -> Option<(usize, Hit)> {
        let mut best = None;
        let mut consider = |name, spelling, key: &str| {
            if let Some(start) = key.find(query) {
                let rank = if key == query {
                    0
                } else if start == 0 {
                    1
                } else {
                    2
                };
                if best.is_none_or(|(priority, _)| rank < priority) {
                    best = Some((
                        rank,
                        Hit {
                            name,
                            spelling,
                            start,
                        },
                    ));
                }
            }
        };
        consider(Name::English, Spelling::Plain, &self.folded);
        if let Some(aliases) = self.aliases.get() {
            for alias in aliases {
                consider(alias.name, alias.spelling, &alias.key);
            }
        }
        best
    }
}
