//! The bytes of the text files scripts read and write (`File.encoding`).

use std::collections::HashMap;
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::Path;

use serde_json::{Value, json};

use super::Result;

/// `File.encoding`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Encoding {
    /// A character is one byte (0–255), as AE reads and writes such files.
    Binary,
    Utf8,
    /// Two bytes for each unit; the high one first?
    Utf16 {
        high_first: bool,
    },
    /// One of the system's ([`bae_platform::code_page`]).
    Page(u32),
}

impl Encoding {
    fn named(name: &str) -> Option<Self> {
        let upper = name.to_ascii_uppercase();
        Some(match upper.as_str() {
            "BINARY" => Self::Binary,
            "UTF-8" | "UTF8" => Self::Utf8,
            #[cfg(not(target_os = "macos"))]
            "CP65001" => Self::Utf8,
            "UTF-16" | "UTF16" | "UTF-16LE" | "UCS-2" | "UCS-2LE" | "UCS2" => {
                Self::Utf16 { high_first: false }
            }
            "UTF-16BE" | "UCS-2BE" => Self::Utf16 { high_first: true },
            // (A byte is a character of these, too.)
            #[cfg(target_os = "linux")]
            "ASCII" | "ISO-8859-1" | "LATIN1" => Self::Binary,
            _ => Self::Page(bae_platform::code_page::named(name)?),
        })
    }

    /// The one `args` name; without one, or with one nobody knows, the system's.
    fn of(args: &Value) -> Self {
        let name = args["encoding"].as_str().unwrap_or_default();
        Self::named(name).unwrap_or(Self::SYSTEMS)
    }

    #[cfg(not(windows))]
    const SYSTEMS: Self = Self::Utf8;
    #[cfg(windows)]
    const SYSTEMS: Self = Self::Page(0);
}

/// Whether text is written in an encoding of that name.
pub(super) fn has(name: &str) -> bool {
    Encoding::named(name).is_some()
}

/// Which encoding a file says it has, or looks like, and the bytes that say so.
fn marked(bytes: &[u8]) -> Option<(&'static str, usize)> {
    match bytes {
        [0xEF, 0xBB, 0xBF, ..] => Some(("UTF-8", 3)),
        [0xFF, 0xFE, ..] => Some(("UCS-2LE", 2)),
        [0xFE, 0xFF, ..] => Some(("UCS-2BE", 2)),
        // Text without a mark: every other byte of its letters is 0.
        _ => {
            let sample = &bytes[..bytes.len().min(256) & !1];
            let zeros = |at: usize| sample.iter().skip(at).step_by(2).filter(|b| **b == 0);
            let most = sample.len() / 4;
            match (zeros(0).count(), zeros(1).count()) {
                (0, n) if n > most => Some(("UCS-2LE", 0)),
                (n, 0) if n > most => Some(("UCS-2BE", 0)),
                _ => None,
            }
        }
    }
}

/// Text, and how many bytes each of its UTF-16 units takes in the file (`0` to `4`; of a
/// character of two units each has a part).
#[derive(Default)]
struct Measured {
    text: String,
    bytes: String,
}

impl Measured {
    fn push(&mut self, c: char, bytes: usize) {
        self.text.push(c);
        let (first, second) = match c.len_utf16() {
            1 => (bytes, None),
            _ => (bytes - bytes / 2, Some(bytes / 2)),
        };
        for n in std::iter::once(first).chain(second) {
            self.bytes.push(char::from(b'0' + n.min(9) as u8));
        }
    }

    /// UTF-8 with bytes in it that are none: each such run is one `\u{fffd}`.
    fn utf8(bytes: &[u8]) -> Self {
        let mut all = Self::default();
        for chunk in bytes.utf8_chunks() {
            chunk
                .valid()
                .chars()
                .for_each(|c| all.push(c, c.len_utf8()));
            if !chunk.invalid().is_empty() {
                all.push(char::REPLACEMENT_CHARACTER, chunk.invalid().len());
            }
        }
        all
    }

    /// One of the system's encodings. `character`: what so many bytes are, if they are one.
    /// A byte that begins none is a `\u{fffd}`, and the next one is looked at again.
    fn by_character(bytes: &[u8], character: impl Fn(&[u8]) -> Option<String>) -> Self {
        // (A text has few different ones: each is asked for once.)
        let mut known: HashMap<&[u8], Option<String>> = HashMap::new();
        let (mut all, mut at) = (Self::default(), 0);
        while at < bytes.len() {
            let found = (1..=4.min(bytes.len() - at)).find_map(|n| {
                let part = &bytes[at..at + n];
                let is = known.entry(part).or_insert_with(|| character(part));
                is.clone().filter(|c| !c.is_empty()).map(|c| (n, c))
            });
            let (n, c) = found.unwrap_or_else(|| (1, char::REPLACEMENT_CHARACTER.into()));
            // (Two at most, of one pair of bytes.)
            let mut left = n;
            let count = c.chars().count();
            for (i, c) in c.chars().enumerate() {
                let own = if i + 1 == count { left } else { left.min(1) };
                all.push(c, own);
                left -= own;
            }
            at += n;
        }
        all
    }
}

/// `{text, encoding, bom, bytes}`: the text as it is, line ends included, the encoding it is
/// read in and the bytes at its start that are not text. `bytes`: how many each unit of the text
/// takes, where the encoding's own rule does not say it (project_services.js).
pub(super) fn read(bytes: &[u8], args: &Value) -> Value {
    let name = args["encoding"].as_str().unwrap_or_default();
    let mark = marked(bytes);
    let mut encoding = Encoding::of(args);
    let (mut said, mut bom) = (if name.is_empty() { "UTF-8" } else { name }, 0);
    // What a file says of itself goes before the system's encoding, and gives
    // the order of the two bytes.
    let systems = name.is_empty() || cfg!(windows) && encoding == ansi();
    if let Some((found, n)) = mark
        && let Some(is) = Encoding::named(found)
    {
        let wide = |one| matches!(one, Encoding::Utf16 { .. });
        if systems || is == encoding || n > 0 && wide(is) && wide(encoding) {
            (encoding, bom) = (is, n);
            if systems {
                said = found;
            }
        }
    }
    // Windows: ExtendScript looks at the first 2 KiB. A character of several
    // bytes can straddle the end of that.
    if systems && mark.is_none() && cfg!(windows) {
        let sample = &bytes[..bytes.len().min(2048)];
        let no = |e: std::str::Utf8Error| e.error_len().is_some() || bytes.len() == sample.len();
        if !sample.is_ascii() && !std::str::from_utf8(sample).is_err_and(no) {
            (encoding, said) = (Encoding::Utf8, "UTF-8");
        }
    }
    let old = (systems && mark.is_none()).then(|| old_page(bytes));
    let old = old.flatten().map(|page| (page, format!("CP{page}")));
    if let Some((page, name)) = &old {
        (encoding, said) = (Encoding::Page(*page), name);
    }
    let rest = &bytes[bom..];
    let mut measured = Measured::default();
    let text = match encoding {
        Encoding::Binary => rest.iter().map(|b| char::from(*b)).collect(),
        Encoding::Utf8 => match std::str::from_utf8(rest) {
            Ok(text) => text.to_owned(),
            Err(_) => {
                measured = Measured::utf8(rest);
                measured.text
            }
        },
        Encoding::Utf16 { high_first } => {
            let unit = if high_first {
                u16::from_be_bytes
            } else {
                u16::from_le_bytes
            };
            let units = rest.as_chunks::<2>().0.iter().map(|b| unit(*b));
            String::from_utf16_lossy(&units.collect::<Vec<_>>())
        }
        Encoding::Page(page) if rest.is_ascii() => bae_platform::code_page::decode(page, rest)
            .unwrap_or_else(|_| String::from_utf8_lossy(rest).into_owned()),
        Encoding::Page(page) => {
            let character = |part: &[u8]| bae_platform::code_page::character(page, part);
            measured = Measured::by_character(rest, character);
            measured.text
        }
    };
    let mut read = json!({"text": text, "encoding": said, "bom": bom});
    if !measured.bytes.is_empty() {
        read["bytes"] = measured.bytes.into();
    }
    read
}

/// The encoding of a text without a mark that a Windows in the user's language wrote: the other
/// systems read such texts in their own encoding, which on Linux is UTF-8 for everybody.
#[cfg(target_os = "linux")]
fn old_page(bytes: &[u8]) -> Option<u32> {
    use bae_ui::i18n::Lang;
    let page = bae_platform::code_page::ansi();
    is_old(bytes).then(|| match (bae_ui::i18n::lang(), page) {
        // (What the user reads says more than how the system counts.)
        (Lang::Zh, 950) => 950,
        (Lang::Zh, _) => 936,
        _ => page,
    })
}
#[cfg(not(target_os = "linux"))]
fn old_page(_: &[u8]) -> Option<u32> {
    None
}

/// Whether a text is no UTF-8 at all. One with some characters and something broken in it still
/// is, and what has a 0 in it is no text.
#[cfg(target_os = "linux")]
fn is_old(bytes: &[u8]) -> bool {
    let (mut characters, mut broken) = (0_usize, 0_usize);
    for chunk in bytes.utf8_chunks() {
        characters += (chunk.valid().chars()).filter(|c| !c.is_ascii()).count();
        broken += usize::from(!chunk.invalid().is_empty());
    }
    broken > characters && !bytes.contains(&0)
}

#[cfg(windows)]
fn ansi() -> Encoding {
    match bae_platform::code_page::ansi() {
        65001 => Encoding::Utf8,
        page => Encoding::Page(page),
    }
}
#[cfg(not(windows))]
fn ansi() -> Encoding {
    Encoding::SYSTEMS
}

pub(super) fn bytes(text: &str, args: &Value) -> Result<Vec<u8>> {
    let units = || text.encode_utf16();
    Ok(match Encoding::of(args) {
        Encoding::Binary => units().map(|c| c as u8).collect(),
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf16 { high_first: true } => units().flat_map(u16::to_be_bytes).collect(),
        Encoding::Utf16 { high_first: false } => units().flat_map(u16::to_le_bytes).collect(),
        Encoding::Page(page) => {
            bae_platform::code_page::encode(page, text).map_err(|e| e.to_string())?
        }
    })
}

/// Writes `new` over what the file has from the byte `at` on, and nothing else: it has been made
/// before the file is opened, so what cannot be written leaves the file as it is. How many
/// bytes it is.
pub(super) fn write_over(file: &Path, at: u64, new: Result<Vec<u8>>) -> Result<usize> {
    let new = new?;
    let io = |e: std::io::Error| e.to_string();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(file)
        .map_err(io)?;
    if at > file.metadata().map_err(io)?.len() {
        return Err("the place is after the end of the file".into());
    }
    file.seek(SeekFrom::Start(at)).map_err(io)?;
    file.write_all(&new).map_err(io)?;
    Ok(new.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_written_leaves_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, b"one\xfftwo").unwrap();
        let over = |at, new| write_over(&file, at, new);
        assert_eq!(
            over(0, Err("no such text".into())).unwrap_err(),
            "no such text"
        );
        assert!(over(99, Ok(b"x".to_vec())).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"one\xfftwo");
        assert_eq!(over(4, Ok(b"TW".to_vec())), Ok(2));
        assert_eq!(std::fs::read(&file).unwrap(), b"one\xffTWo");
        assert_eq!(over(6, Ok(b"!!!".to_vec())), Ok(3));
        assert_eq!(std::fs::read(&file).unwrap(), b"one\xffTW!!!");
        assert!(write_over(&dir.path().join("none"), 0, Ok(Vec::new())).is_err());
    }

    /// Where each character of a file is, also with bytes in it that are none.
    #[test]
    fn a_files_places_are_known() {
        let read = |bytes: &[u8], encoding: &str| {
            let v = read(bytes, &json!({"encoding": encoding}));
            let part = |key: &str| v[key].as_str().map(str::to_owned);
            (part("text").unwrap(), part("bytes"))
        };
        let is = |text: &str, bytes: Option<&str>| (text.to_owned(), bytes.map(str::to_owned));
        assert_eq!(read("aü你😀".as_bytes(), "UTF-8"), is("aü你😀", None));
        assert_eq!(
            read(b"a\xff\xe4\xbdz\xc3\xbc", "UTF-8"),
            is("a\u{fffd}\u{fffd}zü", Some("11212"))
        );
        // (`÷` has two bytes in GBK, though its number is small.)
        assert_eq!(
            read(b"a\xd6\xd0\xd6 \xa1\xc2\xb9\xfa", "GBK"),
            is("a中\u{fffd} ÷国", Some("121122"))
        );
        assert_eq!(read(b"\x80a\xfc", "windows-1252"), is("€aü", Some("111")));
        assert_eq!(read(b"plain", "GBK").1, None);
    }

    /// Scripts and lists saved on a Windows: `读取` in GBK is no UTF-8.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_old_text_is_told_from_a_broken_one() {
        let gbk = bytes("// 读取设置\r\nvar a = 1;", &json!({"encoding": "GBK"})).unwrap();
        for old in [&gbk[..], b"\xa9 2009", b"Gr\xfc\xdfe", b"\xc1\xaa\xcd\xa8"] {
            assert!(is_old(old), "{old:?}");
        }
        let cut = &"设置".as_bytes()[..5];
        let own = [
            "// 读取设置".as_bytes(),
            b"plain",
            b"",
            cut,
            b"PNG\r\n\x1a\n\0\0\xff\xfe",
        ];
        for own in own {
            assert!(!is_old(own), "{own:?}");
            assert_eq!(read(own, &json!({}))["encoding"], "UTF-8", "{own:?}");
        }
        // A script that says what it wants gets that, and a file with a mark is what it says.
        let said = |bytes: &[u8], encoding: &str| {
            read(bytes, &json!({"encoding": encoding}))["encoding"].clone()
        };
        assert_eq!(said(&gbk, "UTF-8"), "UTF-8");
        assert_eq!(said(&gbk, "BINARY"), "BINARY");
        assert_eq!(said(b"\xef\xbb\xbf\xa9", ""), "UTF-8");
        let name = said(&gbk, "");
        let name = name.as_str().unwrap();
        assert!(name.starts_with("CP") && has(name), "{name}");
    }

    #[test]
    fn a_files_text_says_what_it_is() {
        let read = |bytes: &[u8], encoding: &str| {
            let v = read(bytes, &json!({"encoding": encoding}));
            let part = |key: &str| v[key].as_str().unwrap().to_owned();
            (part("text"), part("encoding"), v["bom"].as_u64().unwrap())
        };
        let is = |text: &str, encoding: &str, bom: u64| (text.to_owned(), encoding.to_owned(), bom);
        assert_eq!(read(b"g\xc3\xbc\r\n", "UTF-8"), is("gü\r\n", "UTF-8", 0));
        assert_eq!(read(b"\xef\xbb\xbfg", "UTF-8"), is("g", "UTF-8", 3));
        assert_eq!(read(b"g\xc3\xbc\r", "BINARY"), is("gÃ¼\r", "BINARY", 0));
        assert_eq!(read(b"\xff\xfea\0", "UTF-16"), is("a", "UTF-16", 2));
        assert_eq!(read(b"\xfe\xff\0a", "UTF-16"), is("a", "UTF-16", 2));
        // Without a name the file's own mark, or what it looks like.
        assert_eq!(read(b"\xff\xfea\0\xfc\0", ""), is("aü", "UCS-2LE", 2));
        assert_eq!(read(b"a\0\xfc\0\x0d\0", ""), is("aü\r", "UCS-2LE", 0));
        assert_eq!(read(b"\xef\xbb\xbfg", ""), is("g", "UTF-8", 3));
        assert_eq!(read(b"", ""), is("", "UTF-8", 0));
        assert_eq!(read(b"\xd6\xd0a", "GBK"), is("中a", "GBK", 0));
        assert_eq!(read(b"\xfc", "windows-1252"), is("ü", "windows-1252", 0));
        assert_eq!(
            bytes("中a", &json!({"encoding": "GBK"})).unwrap(),
            b"\xd6\xd0a"
        );
        let wide = json!({"encoding": "UTF-16"});
        assert_eq!(bytes("\u{feff}a", &wide).unwrap(), b"\xff\xfea\0");
        assert!(has("utf-8") && has("UTF-16") && has("LATIN1") && !has("nonsense"));
    }
}
