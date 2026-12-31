//! Matrix RGB profiles shared by output modules and the plug-in host.

/// A number of a profile: 16 bits after the point.
fn fixed(v: f64) -> [u8; 4] {
    ((v * 65536.0).round() as i32).to_be_bytes()
}

/// ICC v2.1 display profile with D50-adapted RGB columns and a shared
/// response curve. Zero samples mean linear, one means an 8.8 fixed gamma.
pub fn rgb_profile(description: &str, colorants: [[f64; 3]; 3], points: &[u16]) -> Vec<u8> {
    let xyz = |v: [f64; 3]| {
        let mut tag = b"XYZ \0\0\0\0".to_vec();
        tag.extend(v.into_iter().flat_map(fixed));
        tag
    };
    let ascii: String = description
        .chars()
        .map(|c| if c.is_ascii() { c } else { '?' })
        .collect();
    let mut name = b"desc\0\0\0\0".to_vec();
    name.extend((ascii.len() as u32 + 1).to_be_bytes());
    name.extend(ascii.as_bytes());
    // (The same in Unicode and in a Macintosh's: none.)
    name.extend([0; 1 + 4 + 4 + 2 + 1 + 67]);
    let mut curve = b"curv\0\0\0\0".to_vec();
    curve.extend((points.len() as u32).to_be_bytes());
    curve.extend(points.iter().flat_map(|p| p.to_be_bytes()));
    let [red, green, blue] = colorants;
    let tags: [(&[u8; 4], Vec<u8>); 7] = [
        (b"desc", name),
        (b"cprt", b"text\0\0\0\0No copyright\0".to_vec()),
        (b"wtpt", xyz(D50)),
        (b"rXYZ", xyz(red)),
        (b"gXYZ", xyz(green)),
        (b"bXYZ", xyz(blue)),
        (b"rTRC", curve),
    ];
    // The three curves are one.
    let count = tags.len() + 2;
    let mut table = (count as u32).to_be_bytes().to_vec();
    let mut data = Vec::new();
    let start = 128 + 4 + 12 * count;
    let mut entry = |tag: &[u8; 4], at: usize, size: usize| {
        table.extend(tag);
        table.extend((at as u32).to_be_bytes());
        table.extend((size as u32).to_be_bytes());
    };
    for (tag, bytes) in &tags {
        let at = start + data.len();
        entry(tag, at, bytes.len());
        if *tag == b"rTRC" {
            entry(b"gTRC", at, bytes.len());
            entry(b"bTRC", at, bytes.len());
        }
        data.extend(bytes);
        data.resize(data.len().next_multiple_of(4), 0);
    }
    let mut all = vec![0; 128];
    all[..4].copy_from_slice(&((start + data.len()) as u32).to_be_bytes());
    all[8..12].copy_from_slice(&[2, 0x10, 0, 0]);
    all[12..24].copy_from_slice(b"mntrRGB XYZ ");
    // (A date: 1 January 2000.)
    all[24..36].copy_from_slice(&[7, 0xd0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]);
    all[36..40].copy_from_slice(b"acsp");
    for (i, v) in D50.into_iter().enumerate() {
        all[68 + 4 * i..72 + 4 * i].copy_from_slice(&fixed(v));
    }
    all.extend(table);
    all.extend(data);
    all
}

const D50: [f64; 3] = [0.9642, 1.0, 0.8249];
