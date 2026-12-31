//! Text encodings by name, used by ExtendScript's File API on Linux: those of the C library
//! (`iconv`), by the numbers Windows gives them.

use std::ffi::{CString, c_char};
use std::io;

/// The encoding of old texts in the user's language: what a Windows in that language uses for
/// texts that do not say what they are in.
pub fn ansi() -> u32 {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].into_iter().find_map(set);
    ansi_for(&locale.unwrap_or_default())
}

fn ansi_for(locale: &str) -> u32 {
    let locale = locale.to_ascii_lowercase();
    let language = locale.split(['_', '-', '.', '@']).next();
    match language.unwrap_or_default() {
        "zh" if ["tw", "hk", "mo", "hant"]
            .iter()
            .any(|t| locale[2..].contains(t)) =>
        {
            950
        }
        "zh" => 936,
        "ja" => 932,
        "ko" => 949,
        "sr" if locale.contains("latin") => 1250,
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "mn" | "tt" | "tg" => 1251,
        "cs" | "sk" | "pl" | "hu" | "sl" | "hr" | "bs" | "ro" | "sq" => 1250,
        "el" => 1253,
        "tr" | "az" => 1254,
        "he" | "iw" | "yi" => 1255,
        "ar" | "fa" | "ur" => 1256,
        "et" | "lv" | "lt" => 1257,
        "vi" => 1258,
        "th" => 874,
        _ => 1252,
    }
}

/// The encoding of that name (`GBK`, `windows-1252`, `MACINTOSH`, `CP932` …).
pub fn named(name: &str) -> Option<u32> {
    let name = name.to_ascii_uppercase();
    let number = ["CP", "WINDOWS-", "IBM"].iter();
    let number = number.filter_map(|start| name.strip_prefix(start)).next();
    let page = match name.as_str() {
        "GBK" | "GB2312" | "GB-2312-80" | "ISO-IR-58" | "CHINESE" | "EUC-CN" => 936,
        "GB18030" => 54936,
        "BIG5" => 950,
        "SHIFT_JIS" | "SHIFT-JIS" | "SJIS" | "X-SJIS" | "MS_KANJI" => 932,
        "EUC-JP" => 51932,
        "EUC-KR" => 949,
        "MACINTOSH" | "X-MAC-ROMAN" => 10000,
        "ASCII" | "US-ASCII" => 20127,
        "MS-ANSI" => 1252,
        "LATIN1" => 28591,
        "KOI8-R" => 20866,
        "KOI8-U" => 21866,
        name => match name.strip_prefix("ISO-8859-") {
            Some(part) => 28590 + part.parse::<u32>().ok().filter(|n| (1..=16).contains(n))?,
            None => number?.parse().ok()?,
        },
    };
    Conversion::open("UTF-8", &charset(page)).map(|_| page)
}

/// What the C library calls the code page.
fn charset(page: u32) -> String {
    match page {
        10000 => "MACINTOSH".into(),
        20127 => "ASCII".into(),
        20866 => "KOI8-R".into(),
        21866 => "KOI8-U".into(),
        28591..=28606 => format!("ISO-8859-{}", page - 28590),
        51932 => "EUC-JP".into(),
        54936 => "GB18030".into(),
        _ => format!("CP{page}"),
    }
}

/// A conversion of the C library's, closed with this.
struct Conversion(libc::iconv_t);

impl Conversion {
    fn open(to: &str, from: &str) -> Option<Self> {
        let (to, from) = (CString::new(to).ok()?, CString::new(from).ok()?);
        // SAFETY: two texts that end with 0 and outlive the call.
        let open = unsafe { libc::iconv_open(to.as_ptr(), from.as_ptr()) };
        // (It is -1 where there is none.)
        (open as isize != -1).then_some(Conversion(open))
    }

    /// What `bytes` become, and how many of them did: all, or those before the first that are
    /// no character of the one encoding or have none in the other.
    fn run(&self, bytes: &[u8]) -> (Vec<u8>, usize) {
        let mut out = Vec::new();
        let mut part = [0_u8; 1024];
        let mut done = 0;
        loop {
            let rest = &bytes[done..];
            let (mut from, mut left) = (rest.as_ptr().cast_mut().cast::<c_char>(), rest.len());
            let (mut to, mut room) = (part.as_mut_ptr().cast::<c_char>(), part.len());
            // SAFETY: an open conversion; `from` has `left` bytes, which are only read, and
            // `to` has room for `room`.
            let said = unsafe {
                libc::iconv(
                    self.0,
                    &raw mut from,
                    &raw mut left,
                    &raw mut to,
                    &raw mut room,
                )
            };
            let error = io::Error::last_os_error().raw_os_error();
            out.extend_from_slice(&part[..part.len() - room]);
            done = bytes.len() - left;
            // (There was no room for more.)
            if said != usize::MAX || error != Some(libc::E2BIG) {
                return (out, done);
            }
        }
    }
}

impl Drop for Conversion {
    fn drop(&mut self) {
        // SAFETY: opened by `Conversion::open` and closed once.
        unsafe { libc::iconv_close(self.0) };
    }
}

fn open(to: &str, from: &str) -> io::Result<Conversion> {
    Conversion::open(to, from).ok_or_else(|| io::ErrorKind::Unsupported.into())
}

/// What `bytes` are if they are exactly one character (or what the system has for it).
pub fn character(page: u32, bytes: &[u8]) -> Option<String> {
    decode(page, bytes).ok()
}

pub fn decode(page: u32, bytes: &[u8]) -> io::Result<String> {
    let (text, read) = open("UTF-8", &charset(page))?.run(bytes);
    match String::from_utf8(text) {
        Ok(text) if read == bytes.len() => Ok(text),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// What the encoding does not have becomes `?`.
pub fn encode(page: u32, text: &str) -> io::Result<Vec<u8>> {
    let conversion = open(&charset(page), "UTF-8")?;
    let (mut out, mut rest) = (Vec::new(), text);
    loop {
        let (bytes, read) = conversion.run(rest.as_bytes());
        out.extend(bytes);
        let mut left = rest.get(read..).unwrap_or_default().chars();
        if left.next().is_none() {
            return Ok(out);
        }
        out.push(b'?');
        rest = left.as_str();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodings_by_name() {
        let page = |name: &str| named(name).unwrap_or_else(|| panic!("{name}"));
        for name in ["GBK", "CP936", "gb2312"] {
            assert_eq!(encode(page(name), "中a").unwrap(), b"\xd6\xd0a", "{name}");
            assert_eq!(decode(page(name), b"\xd6\xd0a").unwrap(), "中a", "{name}");
        }
        assert_eq!(decode(page("windows-1252"), b"\x80\xfc").unwrap(), "€ü");
        assert_eq!(decode(page("CP1252"), b"\x80\xfc").unwrap(), "€ü");
        assert_eq!(encode(page("windows-1252"), "ü你").unwrap(), b"\xfc?");
        assert_eq!(encode(page("windows-1252"), "你ü好").unwrap(), b"?\xfc?");
        assert_eq!(decode(page("MACINTOSH"), b"\x9f").unwrap(), "ü");
        // (A backslash stays one, though it looks like a yen sign there.)
        assert_eq!(decode(page("Shift_JIS"), b"\x82\xa0\\").unwrap(), "あ\\");
        assert_eq!(decode(page("SHIFT-JIS"), b"\xb1").unwrap(), "ｱ");
        assert_eq!(decode(page("LATIN1"), b"a\xfc").unwrap(), "aü");
        assert_eq!(decode(page("ISO-8859-2"), b"\xb1").unwrap(), "ą");
        assert_eq!(named("nonsense"), None);
        assert_eq!(named("CP99999"), None);
        assert_eq!(named("ISO-8859-99"), None);
        // Half a character, and bytes that are none.
        for part in [&b"\xd6"[..], b"\xd6 ", b"\xff"] {
            assert_eq!(character(page("GBK"), part), None, "{part:x?}");
        }
        assert_eq!(character(page("GBK"), b"\xa1\xc2").as_deref(), Some("÷"));
        assert_eq!(decode(page("GBK"), b"").unwrap(), "");
        // More than fits into one round.
        let long = "你a".repeat(3000);
        let bytes = encode(page("GBK"), &long).unwrap();
        assert_eq!((bytes.len(), decode(936, &bytes).unwrap()), (9000, long));
    }

    #[test]
    fn every_language_has_an_encoding_of_old_texts() {
        for (locale, page) in [
            ("zh_CN.UTF-8", 936),
            ("zh_TW.UTF-8", 950),
            ("zh-Hant", 950),
            ("ja_JP.UTF-8", 932),
            ("ru_RU", 1251),
            ("sr_RS@latin", 1250),
            ("de_DE.UTF-8", 1252),
            ("C", 1252),
            ("", 1252),
        ] {
            assert_eq!(ansi_for(locale), page, "{locale}");
            assert!(Conversion::open("UTF-8", &charset(page)).is_some());
        }
    }
}
