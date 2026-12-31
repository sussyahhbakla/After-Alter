//! Text encodings by name, used by ExtendScript's File API on a Mac.

use std::ffi::c_void;
use std::io;

type Ref = *const c_void;

#[repr(C)]
struct Range {
    location: isize,
    length: isize,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: Ref);
    fn CFStringCreateWithBytes(
        allocator: Ref,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: u8,
    ) -> Ref;
    fn CFStringConvertIANACharSetNameToEncoding(name: Ref) -> u32;
    fn CFStringGetLength(string: Ref) -> isize;
    fn CFStringGetCharacters(string: Ref, range: Range, buffer: *mut u16);
    fn CFStringGetBytes(
        string: Ref,
        range: Range,
        encoding: u32,
        loss: u8,
        external: u8,
        buffer: *mut u8,
        most: isize,
        used: *mut isize,
    ) -> isize;
}

const UTF_8: u32 = 0x0800_0100;
const NONE: u32 = u32::MAX;

/// A string of the system's, released with this.
struct Text(Ref);

impl Text {
    fn new(bytes: &[u8], encoding: u32) -> Option<Self> {
        let length = isize::try_from(bytes.len()).ok()?;
        // SAFETY: `bytes` has `length` bytes.
        let text = unsafe {
            CFStringCreateWithBytes(std::ptr::null(), bytes.as_ptr(), length, encoding, 0)
        };
        (!text.is_null()).then(|| Text(text))
    }

    fn all(&self) -> Range {
        // SAFETY: a string that was made and not released.
        let length = unsafe { CFStringGetLength(self.0) };
        Range {
            location: 0,
            length,
        }
    }
}

impl Drop for Text {
    fn drop(&mut self) {
        // SAFETY: made by `Text::new` and released once.
        unsafe { CFRelease(self.0) }
    }
}

/// The encoding of that name (`GBK`, `windows-1252`, `MACINTOSH`, `CP932` …).
pub fn named(name: &str) -> Option<u32> {
    let known = |name: &str| {
        let name = Text::new(name.as_bytes(), UTF_8)?;
        // SAFETY: a string that was made and not released.
        let encoding = unsafe { CFStringConvertIANACharSetNameToEncoding(name.0) };
        (encoding != NONE).then_some(encoding)
    };
    let upper = name.to_ascii_uppercase();
    let number = upper.strip_prefix("CP");
    known(name).or_else(|| known(&format!("windows-{}", number?)))
}

/// What `bytes` are if they are exactly one character (or what the system has for it).
pub fn character(page: u32, bytes: &[u8]) -> Option<String> {
    decode(page, bytes).ok()
}

pub fn decode(page: u32, bytes: &[u8]) -> io::Result<String> {
    let text = Text::new(bytes, page).ok_or(io::ErrorKind::InvalidData)?;
    let all = text.all();
    let mut units = vec![0; all.length as usize];
    // SAFETY: `units` has room for all of the string.
    unsafe { CFStringGetCharacters(text.0, all, units.as_mut_ptr()) };
    Ok(String::from_utf16_lossy(&units))
}

/// What the encoding does not have becomes `?`.
pub fn encode(page: u32, text: &str) -> io::Result<Vec<u8>> {
    let text = Text::new(text.as_bytes(), UTF_8).ok_or(io::ErrorKind::InvalidData)?;
    let convert = |buffer: *mut u8, most: isize| {
        let mut used = 0;
        // SAFETY: `buffer` has `most` bytes; null asks how many are needed.
        unsafe {
            CFStringGetBytes(
                text.0,
                text.all(),
                page,
                b'?',
                0,
                buffer,
                most,
                &raw mut used,
            )
        };
        used
    };
    let mut bytes = vec![0; convert(std::ptr::null_mut(), 0) as usize];
    convert(bytes.as_mut_ptr(), bytes.len() as isize);
    Ok(bytes)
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
        assert_eq!(decode(page("MACINTOSH"), b"\x9f").unwrap(), "ü");
        assert_eq!(decode(page("Shift_JIS"), b"\x82\xa0").unwrap(), "あ");
        assert_eq!(named("nonsense"), None);
        // Half a character, and bytes that are none.
        for part in [&b"\xd6"[..], b"\xd6 ", b"\xff"] {
            assert_eq!(character(page("GBK"), part), None, "{part:x?}");
        }
        assert_eq!(character(page("GBK"), b"\xa1\xc2").as_deref(), Some("÷"));
        assert_eq!(decode(page("GBK"), b"").unwrap(), "");
    }
}
