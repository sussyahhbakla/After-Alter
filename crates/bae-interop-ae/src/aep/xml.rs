//! After Effects' XML projects (`.aepx`): the chunks of an `.aep` as elements. A `LIST` is
//! an element of its type's name with what is in it inside, any other chunk one with its data
//! in hexadecimal (`bdata`). Only these are more readable than that: a text (`Utf8`) is a
//! `<string>`, a linked file (`alas`) a `<fileReference>` with its fields as attributes, a
//! name that is a chunk in a chunk (`tdsn`) has its `<string>` inside, and two numbers are
//! written out. The XMP packet, after everything else in an `.aep`, is before the items.
//!
//! [`from_aepx`] makes the `.aep` of one and [`to_aepx`] the other way, so nothing else has
//! to know that there are two. Found with projects of AE 12 to 26.5; one that AE 18.4 had
//! saved as both is the same in each, chunk by chunk.

use super::update::{body, finish};
use super::write::Chunks;
use super::{Chunk, DEEPEST, Fields, format_error, nested_utf8, parse_chunks};
use crate::Error;

/// The element everything is in.
const ROOT: &str = "AfterEffectsProject";
/// The one the XMP packet is in.
const PACKET: &str = "ProjectXMPMetadata";
/// The chunks with a text in them as a chunk of its own.
const NAMES: [&[u8; 4]; 5] = [b"tdsn", b"pdnm", b"fnam", b"vfdn", b"RCom"];
/// The fields of a linked file, in the order AE writes them.
const FILE_FIELDS: [&str; 7] = [
    "ascendcount_base",
    "ascendcount_target",
    "fullpath",
    "platform",
    "server_name",
    "server_volume_name",
    "target_is_folder",
];

/// Whether `bytes` are an XML project: its first element is AE's.
pub fn is_aepx(bytes: &[u8]) -> bool {
    let mut at = 0;
    loop {
        match next(bytes, &mut at) {
            Some(Part::Tag { name, .. }) => return name == ROOT.as_bytes(),
            Some(Part::Text(text)) if is_blank(text) => {}
            Some(Part::Aside) => {}
            _ => return false,
        }
    }
}

fn is_blank(text: &[u8]) -> bool {
    let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
    text.trim_ascii().is_empty()
}

/// The `.aep` of the XML project `xml`.
pub fn from_aepx(xml: &[u8]) -> Result<Vec<u8>, Error> {
    if !is_aepx(xml) {
        return Err(format_error("not an After Effects project"));
    }
    let mut packet = Vec::new();
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut at = 0;
    while let Some(part) = next(xml, &mut at) {
        match part {
            Part::Tag {
                name,
                fields,
                whole,
            } => {
                if open.len() > DEEPEST {
                    return Err(format_error("chunks nested too deep"));
                }
                open.push(Open {
                    name,
                    fields,
                    text: Vec::new(),
                    inside: Chunks::default(),
                });
                if whole {
                    close(&mut open, &mut packet)?;
                }
            }
            Part::Text(text) => {
                if let Some(e) = open.last_mut().filter(|e| e.has_text()) {
                    e.text.extend(plain(&lines(text)));
                }
            }
            Part::Data(text) => {
                if let Some(e) = open.last_mut().filter(|e| e.has_text()) {
                    e.text.extend(lines(text));
                }
            }
            Part::End if open.len() == 1 => {
                let mut file = b"RIFX\0\0\0\0Egg!".to_vec();
                file.append(&mut open[0].inside.0);
                finish(&mut file, 4)?;
                file.extend(packet);
                return Ok(file);
            }
            Part::End => close(&mut open, &mut packet)?,
            Part::Aside => {}
        }
    }
    Err(format_error("truncated"))
}

/// An element whose end has not come yet.
struct Open<'a> {
    name: &'a [u8],
    fields: Vec<(&'a [u8], &'a [u8])>,
    text: Vec<u8>,
    inside: Chunks,
}

impl Open<'_> {
    /// Between other elements there is only the layout.
    fn has_text(&self) -> bool {
        self.name == b"string" || self.name == PACKET.as_bytes()
    }
}

/// Puts the innermost element into the one it is in, as the chunk it is.
fn close(open: &mut Vec<Open<'_>>, packet: &mut Vec<u8>) -> Result<(), Error> {
    let (Some(e), Some(above)) = (open.pop(), open.last_mut()) else {
        return Ok(());
    };
    let out = &mut above.inside;
    match e.name {
        b"string" => {
            out.leaf(b"Utf8", &e.text);
            return Ok(());
        }
        b"fileReference" => {
            out.leaf(b"alas", linked_file(&e.fields).as_bytes());
            return Ok(());
        }
        name if name == PACKET.as_bytes() => {
            *packet = e.text;
            return Ok(());
        }
        // An element's name has no spaces: `FEE ` is `FEE`.
        name if name.len() > 4 => {
            let name = String::from_utf8_lossy(name);
            return Err(format_error(format!("unknown element {name}")));
        }
        _ => {}
    }
    let mut id = *b"    ";
    id[..e.name.len()].copy_from_slice(e.name);
    if let Some((_, hex)) = e.fields.iter().find(|(name, _)| *name == b"bdata") {
        let data = bytes_of(hex).ok_or_else(|| {
            let id = super::show_id(&id);
            format_error(format!("the data of {id} is damaged"))
        })?;
        match &id {
            b"btdk" => out.list(b"btdk", Chunks(data)),
            _ => out.leaf(&id, &data),
        }
        return Ok(());
    }
    // The number in the text inside.
    let number = || nested_utf8(&e.inside.0).unwrap_or_default();
    match &id {
        b"numS" => {
            let n: u32 = number().trim().parse().unwrap_or_default();
            out.leaf(&id, &n.to_be_bytes());
        }
        b"ppSn" => {
            let n: f64 = number().trim().parse().unwrap_or_default();
            out.leaf(&id, &n.to_be_bytes());
        }
        _ if NAMES.contains(&&id) => out.leaf(&id, &e.inside.0),
        _ => out.list(&id, e.inside),
    }
    Ok(())
}

/// What an `.aep` has of a linked file.
fn linked_file(fields: &[(&[u8], &[u8])]) -> String {
    let fields = fields.iter().map(|(name, value)| {
        let name = String::from_utf8_lossy(name);
        let value = String::from_utf8_lossy(&plain(value)).into_owned();
        let value = match (&*name, &*value) {
            ("platform", "Win") => "1".into(),
            ("platform", "Mac" | "MacPOSIX") => "2".into(),
            ("target_is_folder", v) => (v == "1" || v == "true").to_string(),
            ("platform" | "ascendcount_base" | "ascendcount_target", v) => {
                v.parse::<i64>().unwrap_or_default().to_string()
            }
            (_, v) => serde_json::Value::from(v).to_string(),
        };
        format!("{}:{value}", serde_json::Value::from(&*name))
    });
    format!("{{{}}}", fields.collect::<Vec<_>>().join(","))
}

fn bytes_of(hex: &[u8]) -> Option<Vec<u8>> {
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    let (pairs, []) = hex.as_chunks::<2>() else {
        return None;
    };
    (pairs.iter())
        .map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?))
        .collect()
}

/// `text` with the line ends XML has, whichever the file has.
fn lines(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for (at, b) in text.iter().enumerate() {
        match b {
            b'\r' if text.get(at + 1) == Some(&b'\n') => {}
            b'\r' => out.push(b'\n'),
            b => out.push(*b),
        }
    }
    out
}

/// `text` with the characters its references (`&amp;`) stand for.
fn plain(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.iter().position(|b| *b == b'&') {
        out.extend(&rest[..at]);
        rest = &rest[at..];
        let end = rest.iter().take(12).position(|b| *b == b';');
        let name = end.and_then(|end| std::str::from_utf8(&rest[1..end]).ok());
        let stands_for = name.and_then(|name| match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                let number = name.strip_prefix('#')?;
                let n = match number.strip_prefix('x') {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => number.parse(),
                };
                char::from_u32(n.ok()?)
            }
        });
        match (stands_for, end) {
            (Some(c), Some(end)) => {
                out.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
                rest = &rest[end + 1..];
            }
            // (Just an `&`.)
            _ => {
                out.push(b'&');
                rest = &rest[1..];
            }
        }
    }
    out.extend(rest);
    out
}

/// One piece of an XML file.
enum Part<'a> {
    /// `<name field="value">`, or with a `/` at its end: there is nothing in it.
    Tag {
        name: &'a [u8],
        fields: Vec<(&'a [u8], &'a [u8])>,
        whole: bool,
    },
    End,
    Text(&'a [u8]),
    /// `<![CDATA[`…`]]>`: a text without references.
    Data(&'a [u8]),
    /// A comment, a declaration.
    Aside,
}

/// The part of `xml` that begins at `at`, which is then its end. `None`: there is none, or
/// it has no end.
fn next<'a>(xml: &'a [u8], at: &mut usize) -> Option<Part<'a>> {
    let rest = xml.get(*at..).filter(|rest| !rest.is_empty())?;
    let until = |from: usize, mark: &[u8]| {
        let found = rest.get(from..)?.windows(mark.len());
        Some(from + found.into_iter().position(|w| w == mark)?)
    };
    let (part, len) = if rest[0] != b'<' {
        let end = rest.iter().position(|b| *b == b'<').unwrap_or(rest.len());
        (Part::Text(&rest[..end]), end)
    } else if rest.starts_with(b"<![CDATA[") {
        let end = until(9, b"]]>")?;
        (Part::Data(&rest[9..end]), end + 3)
    } else if rest.starts_with(b"<!--") {
        (Part::Aside, until(4, b"-->")? + 3)
    } else if rest.starts_with(b"<?") {
        (Part::Aside, until(2, b"?>")? + 2)
    } else if rest.starts_with(b"<!") {
        (Part::Aside, until(2, b">")? + 1)
    } else if rest.starts_with(b"</") {
        (Part::End, until(2, b">")? + 1)
    } else {
        tag(rest)?
    };
    *at += len;
    Some(part)
}

/// The tag `rest` begins with, and how long it is.
fn tag(rest: &[u8]) -> Option<(Part<'_>, usize)> {
    let word = |from: usize| {
        let ends = |b: &u8| b.is_ascii_whitespace() || matches!(b, b'=' | b'/' | b'>');
        Some(from + rest.get(from..)?.iter().position(ends)?)
    };
    let after_space = |from: usize| {
        let space = |b: &u8| !b.is_ascii_whitespace();
        Some(from + rest.get(from..)?.iter().position(space)?)
    };
    let end = word(1)?;
    let name = &rest[1..end];
    let mut fields = Vec::new();
    let mut at = end;
    loop {
        at = after_space(at)?;
        match rest[at] {
            b'>' => {
                let part = Part::Tag {
                    name,
                    fields,
                    whole: false,
                };
                return Some((part, at + 1));
            }
            b'/' if rest.get(at + 1) == Some(&b'>') => {
                let part = Part::Tag {
                    name,
                    fields,
                    whole: true,
                };
                return Some((part, at + 2));
            }
            _ => {}
        }
        let end = word(at)?;
        let field = &rest[at..end];
        let equals = after_space(end)?;
        let quote = after_space(equals + 1)?;
        if field.is_empty() || rest[equals] != b'=' || !matches!(rest[quote], b'"' | b'\'') {
            return None;
        }
        let long = (rest[quote + 1..].iter()).position(|b| *b == rest[quote])?;
        fields.push((field, &rest[quote + 1..][..long]));
        at = quote + 1 + long + 1;
    }
}

/// The XML project of the `.aep` in `file`.
pub fn to_aepx(file: &[u8]) -> Result<Vec<u8>, Error> {
    let inside = body(file)?;
    let chunks = parse_chunks(inside, 0)?;
    let packet = String::from_utf8_lossy(&file[12 + inside.len()..]);
    let packet = packet.trim_end_matches('\0');
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out += "<AfterEffectsProject xmlns=\"http://www.adobe.com/products/aftereffects\" majorVersion=\"1\" minorVersion=\"0\">\n";
    let before = |c: &Chunk<'_>| c.is_list(b"ExEn") || c.is_list(b"Fold");
    let at = chunks.iter().position(before).unwrap_or(chunks.len());
    for c in &chunks[..at] {
        element(c, 1, &mut out)?;
    }
    out += &format!("\t<{PACKET}>");
    if !packet.is_empty() {
        // The end of such a text cannot be in it.
        let text = packet.replace("]]>", "]]]]><![CDATA[>");
        out += &format!("<![CDATA[{text}]]>");
    }
    out += &format!("</{PACKET}>\n");
    for c in &chunks[at..] {
        element(c, 1, &mut out)?;
    }
    out += &format!("</{ROOT}>\n");
    Ok(out.into_bytes())
}

/// Writes `c` as the element it is, `depth` elements deep.
fn element(c: &Chunk<'_>, depth: usize, out: &mut String) -> Result<(), Error> {
    let tabs = "\t".repeat(depth);
    let id = super::show_id(c.list.as_ref().unwrap_or(&c.id));
    let one = |inside: &str| format!("{tabs}<{id}>\n{tabs}\t{inside}\n{tabs}</{id}>\n");
    if c.list.is_some() && !c.is_list(b"btdk") {
        *out += &format!("{tabs}<{id}>\n");
        // (The render queue is not read with the rest.)
        let left = match c.children.is_empty() {
            true => parse_chunks(c.data, depth)?,
            false => Vec::new(),
        };
        for c in c.children.iter().chain(&left) {
            element(c, depth + 1, out)?;
        }
        *out += &format!("{tabs}</{id}>\n");
        return Ok(());
    }
    let readable = match &c.id {
        b"Utf8" => string(c.data).map(|text| format!("{tabs}{text}\n")),
        b"alas" => file_fields(c.data).map(|f| format!("{tabs}<fileReference{f}/>\n")),
        b"numS" if c.data.len() == 4 => {
            (Fields(c.data).u32(0)).map(|n| one(&format!("<string>{n}</string>")))
        }
        b"ppSn" if c.data.len() == 8 => {
            (Fields(c.data).f64(0)).map(|n| one(&format!("<string>{n:.9}</string>")))
        }
        id if NAMES.contains(&id) => only_text(c.data).and_then(string).map(|text| one(&text)),
        _ => None,
    };
    if let Some(element) = readable {
        *out += &element;
        return Ok(());
    }
    *out += &format!("{tabs}<{id} bdata=\"");
    let halves = c.data.iter().flat_map(|b| [b >> 4, b & 15]);
    out.extend(halves.filter_map(|half| char::from_digit(half.into(), 16)));
    *out += "\"/>\n";
    Ok(())
}

/// What is in the text that `data` is one chunk of, with nothing after it.
fn only_text(data: &[u8]) -> Option<&[u8]> {
    let chunks = parse_chunks(data, 0).ok()?;
    let [only] = &chunks[..] else {
        return None;
    };
    let mut same = Chunks::default();
    same.leaf(b"Utf8", only.data);
    (same.0 == data).then_some(only.data)
}

fn string(data: &[u8]) -> Option<String> {
    Some(match text(data)? {
        text if text.is_empty() => "<string/>".into(),
        text => format!("<string>{text}</string>"),
    })
}

/// `data` as the text of an element; `None` where XML has no place for a character of it.
fn text(data: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(data).ok()?;
    let not_there = |c: char| {
        c < ' ' && !matches!(c, '\t' | '\n' | '\r') || matches!(c, '\u{fffe}' | '\u{ffff}')
    };
    if text.contains(not_there) {
        return None;
    }
    // (A `\r` as it is would be read as a `\n`.)
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    Some(text.replace('>', "&gt;").replace('\r', "&#xD;"))
}

/// The attributes of the linked file in `data`, if it is one as AE writes them.
fn file_fields(data: &[u8]) -> Option<String> {
    let json: serde_json::Map<String, serde_json::Value> = bae_model::read_json(data).ok()?;
    if json.len() != FILE_FIELDS.len() {
        return None;
    }
    let mut out = String::new();
    for name in FILE_FIELDS {
        let value = json.get(name)?;
        let value = match name {
            "target_is_folder" => u8::from(value.as_bool()?).to_string(),
            "platform" => match value.as_i64()? {
                1 => "Win".into(),
                2 => "MacPOSIX".into(),
                n => n.to_string(),
            },
            "ascendcount_base" | "ascendcount_target" => value.as_i64()?.to_string(),
            _ => text(value.as_str()?.as_bytes())?
                .replace('"', "&quot;")
                .replace('\t', "&#x9;")
                .replace('\n', "&#xA;"),
        };
        out += &format!(" {name}=\"{value}\"");
    }
    Some(out)
}
