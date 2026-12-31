//! Windows text encodings used by ExtendScript's File API.

use std::io;
use windows_sys::Win32::Globalization::{
    GetACP, IsValidCodePage, MB_ERR_INVALID_CHARS, MultiByteToWideChar, WideCharToMultiByte,
};

/// The system ANSI code page, also used by After Effects for unmarked text.
pub fn ansi() -> u32 {
    // SAFETY: GetACP takes no arguments.
    unsafe { GetACP() }
}

/// The code page of that name (`GBK`, `windows-1252`, `MACINTOSH`, `CP932` …).
pub fn named(name: &str) -> Option<u32> {
    let name = name.to_ascii_uppercase();
    let number = name.strip_prefix("CP").or(name.strip_prefix("WINDOWS-"));
    let page = match name.as_str() {
        "GBK" | "GB2312" | "GB-2312-80" | "ISO-IR-58" | "CHINESE" => 936,
        "BIG5" => 950,
        "SHIFT_JIS" | "SHIFT-JIS" | "SJIS" => 932,
        "EUC-KR" => 949,
        "MACINTOSH" => 10000,
        "ASCII" | "US-ASCII" => 20127,
        "ISO-8859-1" | "LATIN1" => 28591,
        "KOI8-R" => 20866,
        _ => number?.parse().ok()?,
    };
    // SAFETY: only asks about a number.
    (unsafe { IsValidCodePage(page) } != 0).then_some(page)
}

/// What `bytes` are if they are exactly one character (or what the system has for it).
pub fn character(page: u32, bytes: &[u8]) -> Option<String> {
    let mut wide = [0_u16; 8];
    let (len, room) = (i32::try_from(bytes.len()).ok()?, wide.len() as i32);
    // SAFETY: both slices have the lengths given.
    let n = unsafe {
        MultiByteToWideChar(
            page,
            MB_ERR_INVALID_CHARS,
            bytes.as_ptr(),
            len,
            wide.as_mut_ptr(),
            room,
        )
    };
    String::from_utf16(wide.get(..usize::try_from(n).ok()?)?).ok()
}

pub fn decode(page: u32, bytes: &[u8]) -> io::Result<String> {
    if bytes.is_empty() {
        return Ok(String::new());
    }
    let len = i32::try_from(bytes.len()).map_err(io::Error::other)?;
    // An ANSI or UTF-8 input byte produces at most one UTF-16 code unit.
    let mut wide = vec![0u16; bytes.len()];
    // SAFETY: the input and output slices both have len elements.
    let n = unsafe { MultiByteToWideChar(page, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    if n == 0 {
        return Err(io::Error::last_os_error());
    }
    String::from_utf16(&wide[..n as usize]).map_err(io::Error::other)
}

pub fn encode(page: u32, text: &str) -> io::Result<Vec<u8>> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let wide: Vec<_> = text.encode_utf16().collect();
    let len = i32::try_from(wide.len()).map_err(io::Error::other)?;
    let convert = |out: &mut [u8]| {
        // SAFETY: wide has len units. Zero capacity queries the required
        // byte count. Otherwise the output slice has exactly this capacity.
        let n = unsafe {
            WideCharToMultiByte(
                page,
                0,
                wide.as_ptr(),
                len,
                out.as_mut_ptr(),
                out.len() as i32,
                std::ptr::null(),
                std::ptr::null_mut(),
            )
        };
        if n == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(n as usize)
    };
    let mut bytes = vec![0; convert(&mut [])?];
    convert(&mut bytes)?;
    Ok(bytes)
}
