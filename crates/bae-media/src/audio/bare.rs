//! Streams of AAC, MP3 and FLAC without a container. Symphonia searches every file it does not
//! know for the beginning of one, and finds one in many (DTS, DV, Matroska, a transport
//! stream): by chance, or with the container's own bytes between the packets. Played, that is
//! noise.

use std::io::Read;
use std::path::Path;

/// How far Symphonia searches for the first frame.
const SEARCH: usize = 1 << 20;
/// How much is looked at from there on.
const LOOK: usize = 128 << 10;

/// Files that are nothing else: these are believed, a damaged one, too.
const NAMES: [&str; 6] = ["mp1", "mp2", "mp3", "aac", "adts", "flac"];

/// Whether the file is such a stream of `kind` (Symphonia's name; `true` for all others, which
/// it knows by their containers): one by its extension, or one by another name that is hardly
/// anything but frames, behind its tags and what else may be in front.
pub(super) fn is_what_it_seems(path: &Path, kind: &str) -> bool {
    let ext = path.extension().unwrap_or_default();
    if !matches!(kind, "aac" | "mp1" | "mp2" | "mp3" | "flac")
        || NAMES.iter().any(|name| ext.eq_ignore_ascii_case(name))
    {
        return true;
    }
    let file = std::fs::File::open(path).and_then(super::PastTags::open);
    let Ok(mut file) = file else {
        return false;
    };
    let mut bytes = Vec::new();
    for size in [LOOK, SEARCH + LOOK] {
        let more = (size - bytes.len()) as u64;
        if file.by_ref().take(more).read_to_end(&mut bytes).is_err() {
            return false;
        }
        if kind == "flac" {
            return bytes.starts_with(b"fLaC");
        }
        let first = (0..bytes.len()).find(|at| linked(&bytes[*at..]).is_some());
        let whole = bytes.len() < size;
        match first {
            Some(first) if whole || size - first >= LOOK / 2 => {
                let end = bytes.len().min(first + LOOK);
                return mostly_frames(&bytes[first..end]);
            }
            None if whole => return false,
            _ => {}
        }
    }
    false
}

/// Whether the system may be asked for the sound: it searches files it does not know, too
/// (Windows gives noise for DTS and DV). One that begins as some container does, or is a stream
/// by its extension.
pub(super) fn is_for_the_system(path: &Path) -> bool {
    let ext = path.extension().unwrap_or_default();
    if NAMES.iter().any(|name| ext.eq_ignore_ascii_case(name)) {
        return true;
    }
    let mut b = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(512).read_to_end(&mut b));
    read.is_ok() && begins_as_a_container(&b)
}

fn begins_as_a_container(b: &[u8]) -> bool {
    const FIRST: [&[u8]; 14] = [
        b"RIFF",
        b"RF64",
        b"RIFX",
        b"riff",
        b"FORM",
        b"caff",
        b"OggS",
        b"FLV",
        b"#!AMR",
        b".snd",
        // Matroska, Windows Media, a program stream of MPEG, AC-3.
        &[0x1a, 0x45, 0xdf, 0xa3],
        &[0x30, 0x26, 0xb2, 0x75],
        &[0, 0, 1],
        &[0x0b, 0x77],
    ];
    // QuickTime and MP4: the name of their first part.
    const PARTS: [&[u8]; 9] = [
        b"ftyp", b"moov", b"mdat", b"wide", b"free", b"skip", b"pnot", b"styp", b"uuid",
    ];
    // A transport stream: 0x47 in every packet, of 188 bytes, or of 192 with a time in front.
    let packets = |at: usize, size: usize| (0..2).all(|i| b.get(at + i * size) == Some(&0x47));
    FIRST.iter().any(|first| b.starts_with(first))
        || PARTS.iter().any(|part| b.get(4..8) == Some(part))
        || packets(0, 188)
        || packets(4, 192)
}

/// Nine bytes of ten are in frames that end where the next one begins, and there are some.
fn mostly_frames(bytes: &[u8]) -> bool {
    let (mut at, mut good, mut frames) = (0, 0, 0);
    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.starts_with(b"TAG") || rest.starts_with(b"APETAGEX") {
            break;
        }
        let n = linked(rest);
        good += n.unwrap_or(0);
        frames += usize::from(n.is_some());
        at += n.unwrap_or(1);
    }
    frames > 2 && good * 10 >= at.min(bytes.len()) * 9
}

/// The length of the frame that `bytes` begin with, if another one of its kind, a tag or the
/// end comes behind it.
fn linked(bytes: &[u8]) -> Option<usize> {
    let (length, kind) = frame(bytes)?;
    let next = bytes.get(length..).unwrap_or_default();
    let tag = next.starts_with(b"TAG") || next.starts_with(b"APETAGEX");
    let same = || frame(next).is_some_and(|(_, next)| next == kind);
    (next.len() < 8 || tag || same()).then_some(length)
}

/// The length of a frame of MPEG audio or of AAC (ADTS), and what is the same in all of a stream.
fn frame(b: &[u8]) -> Option<(usize, [u8; 2])> {
    let b = b.first_chunk::<8>()?;
    if b[0] != 0xff || b[1] & 0xe0 != 0xe0 {
        return None;
    }
    let layer = b[1] >> 1 & 3;
    if layer == 0 {
        let length = usize::from(b[3] & 3) << 11 | usize::from(b[4]) << 3 | usize::from(b[5]) >> 5;
        let known = b[1] & 0xf0 == 0xf0 && b[2] >> 2 & 15 < 13 && length > 7;
        return known.then_some((length, [b[1] & 0xfe, b[2] & 0xfc]));
    }
    let (version, rate) = (b[1] >> 3 & 3, b[2] >> 2 & 3);
    // Kilobits a second, in steps of 8, by the number in the header (0: any).
    let steps: [u8; 15] = match (version, layer) {
        (3, 3) => [0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56],
        (3, 2) => [0, 4, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48],
        (3, _) => [0, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40],
        (_, 3) => [0, 4, 6, 7, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32],
        _ => [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 18, 20],
    };
    let bits = 8000 * usize::from(*steps.get(usize::from(b[2] >> 4))?);
    if version == 1 || rate == 3 || bits == 0 {
        return None;
    }
    let hertz = [44_100, 48_000, 32_000][usize::from(rate)] >> [2, 0, 1, 0][usize::from(version)];
    let padding = usize::from(b[2] >> 1 & 1);
    let length = match (layer, version) {
        (3, _) => (12 * bits / hertz + padding) * 4,
        (1, 0 | 2) => 72 * bits / hertz + padding,
        _ => 144 * bits / hertz + padding,
    };
    Some((length, [b[1] & 0xfe, b[2] & 0x0c]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mp3() -> Vec<u8> {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        std::fs::read(fixtures.join("no-length.mp3")).unwrap()
    }

    /// 200 frames of AAC with nothing in them.
    fn aac() -> Vec<u8> {
        let length = |i: usize| 100 + i % 37;
        let one = |i| {
            let n = length(i);
            let head = [
                0xff,
                0xf1,
                0x4c,
                0x80,
                (n >> 3) as u8,
                (n as u8) << 5 | 0x1f,
                0xfc,
            ];
            [&head[..], &vec![i as u8; n - 7]].concat()
        };
        (0..200).flat_map(one).collect()
    }

    /// The frames of `stream`, each behind `head`.
    fn packed(stream: &[u8], head: &[u8]) -> Vec<u8> {
        let (mut out, mut at) = (Vec::new(), 0);
        while let Some((length, _)) = frame(&stream[at..]) {
            out.extend(head);
            out.extend(stream[at..].iter().take(length));
            at = (at + length).min(stream.len());
        }
        out
    }

    #[test]
    fn a_stream_is_known_by_its_frames() {
        let dir = tempfile::tempdir().unwrap();
        let seems = |bytes: &[u8], kind| {
            let path = dir.path().join("sound.bin");
            std::fs::write(&path, bytes).unwrap();
            is_what_it_seems(&path, kind)
        };
        for (kind, stream) in [("mp3", mp3()), ("aac", aac())] {
            assert!(seems(&stream, kind), "{kind}");
            assert!(
                seems(&stream[..stream.len() / 2], kind),
                "{kind}, the first half"
            );
            // Zeros or other junk in front, a tag behind.
            for junk in [100, 5000, 300_000] {
                let front = [vec![0; junk], stream.clone(), b"TAGname".to_vec()].concat();
                assert!(seems(&front, kind), "{kind} behind {junk}");
            }
            // In a container with a few bytes before each packet, and with pictures between.
            assert!(!seems(
                &packed(&stream, &[0xa3, 1, 2, 0x81, 0, 0, 0x80]),
                kind
            ));
            let part = stream.len() / 8;
            let pictures = stream
                .chunks(part)
                .flat_map(|c| [c, &vec![9; part]].concat());
            assert!(!seems(&pictures.collect::<Vec<_>>(), kind));
        }
        assert!(!seems(&[0x7f, 0xfe, 0x80, 0x01].repeat(5000), "mp3"));
        assert!(!seems(b"", "mp3") && !seems(b"OggS and fLaC", "flac"));
        assert!(seems(b"fLaC", "flac") && seems(b"RIFF", "wave"));
        // A cover of 3 MB in the tag is skipped, not searched.
        let size = 3_u32 << 20;
        let sevens = [21, 14, 7, 0].map(|at| (size >> at) as u8 & 127);
        let tag = [&b"ID3\x03\0\0"[..], &sevens, &vec![0xff; size as usize]].concat();
        assert!(seems(&[tag, mp3()].concat(), "mp3"));
        // The system is not asked for what nobody knows.
        assert!(!begins_as_a_container(&[
            0x7f, 0xfe, 0x80, 0x01, 0xfc, 0x3c, 0x75, 0xb0
        ]));
        assert!(!begins_as_a_container(&[0x1f, 7, 0, 0xbf]) && !begins_as_a_container(b""));
        assert!(begins_as_a_container(b"\0\0\0\x20ftypM4A "));
        assert!(begins_as_a_container(
            &[&[0x47; 1][..], &[0; 187], &[0x47; 9]].concat()
        ));
        // What is called a sound is believed.
        let damaged = dir.path().join("sound.MP3");
        std::fs::write(&damaged, packed(&mp3(), &[1, 2, 3])).unwrap();
        assert!(is_what_it_seems(&damaged, "mp3"));
    }
}
