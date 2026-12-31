//! Fonts made for a test, under any name: every character of ASCII is a box, and all are as wide unless
//! it is said otherwise.

/// What a font says of itself.
#[derive(Clone, Copy, Default)]
pub struct Made<'a> {
    pub family: &'a str,
    pub postscript_name: &'a str,
    pub weight: u16,
    pub italic: bool,
    /// The advance of its characters and the height of all but the blank, in 1/1000 em.
    pub size: [u16; 2],
    /// Other characters it has: the same boxes.
    pub signs: &'a str,
    /// Characters of ASCII that are half as wide.
    pub narrow: &'a str,
    /// How much of a column each character takes, in 1/1000 em.
    pub advance_down: Option<u16>,
    /// It has no outlines, as a font of bitmaps for terminals.
    pub empty: bool,
}

impl Made<'_> {
    /// The bytes of the file.
    pub fn file(&self) -> Vec<u8> {
        const FIRST: u16 = b' ' as u16;
        const LAST: u16 = b'~' as u16;
        // (.notdef first, then the characters.)
        let mut signs: Vec<char> = self.signs.chars().collect();
        signs.sort();
        let glyphs = LAST - FIRST + 2 + signs.len() as u16;
        let [advance, height] = self.size;
        let bold = self.weight >= 600;

        // The corners in turn: (0, 0), (0, h), (w, h), (w, 0).
        let mut outline = Table::default();
        outline.words(&[1, 0, 0, advance, height, 3, 0]);
        outline.bytes(&[1; 4]);
        outline.words(&[0, 0, advance, 0]);
        outline.words(&[0, height, 0, 0u16.wrapping_sub(height)]);
        let mut glyf = Table::default();
        let mut loca = Table::default();
        for glyph in 0..=glyphs {
            loca.words(&[(glyf.0.len() / 2) as u16]);
            if glyph >= 2 && glyph < glyphs && !self.empty {
                glyf.bytes(&outline.0);
            }
        }

        let mut head = Table::default();
        head.words(&[1, 0, 1, 0, 0, 0, 0x5F0F, 0x3CF5, 3, 1000]);
        head.bytes(&[0; 16]).words(&[0, 0, advance, height]);
        head.words(&[u16::from(bold) | u16::from(self.italic) << 1, 8, 2, 0, 0]);
        let mut hhea = Table::default();
        hhea.words(&[
            1,
            0,
            800,
            0u16.wrapping_sub(200),
            0,
            advance,
            0,
            0,
            advance,
            1,
        ]);
        hhea.words(&[0; 7]).words(&[glyphs]);
        let mut hmtx = Table::default();
        for glyph in 0..glyphs {
            let ch = u8::try_from(glyph + FIRST - 1).unwrap_or(0);
            let narrow = glyph > 0 && self.narrow.contains(char::from(ch));
            hmtx.words(&[if narrow { advance / 2 } else { advance }, 0]);
        }
        let mut maxp = Table::default();
        maxp.words(&[1, 0, glyphs, 4, 1, 0, 0, 2]).words(&[0; 8]);

        let mut os2 = Table::default();
        os2.words(&[4, advance, self.weight, 5]).words(&[0; 12]);
        os2.bytes(&[0; 10])
            .words(&[0, 1, 0, 0, 0, 0, 0, 0])
            .bytes(b"NONE");
        let selection = match (bold, self.italic) {
            (false, false) => 1 << 6,
            (bold, italic) => u16::from(bold) << 5 | u16::from(italic),
        };
        os2.words(&[
            selection,
            FIRST,
            LAST,
            800,
            0u16.wrapping_sub(200),
            0,
            800,
            200,
        ]);
        os2.words(&[0, 1, 0, 0, height, height, 0, FIRST, 1]);

        let mut cmap = Table::default();
        let groups = 1 + signs.len() as u32;
        cmap.words(&[0, 1, 3, 10, 0, 12, 12, 0]);
        cmap.longs(&[16 + 12 * groups, 0, groups]);
        cmap.longs(&[FIRST.into(), LAST.into(), 1]);
        for (sign, glyph) in signs.iter().zip(u32::from(LAST - FIRST + 2)..) {
            cmap.longs(&[u32::from(*sign), u32::from(*sign), glyph]);
        }
        let mut post = Table::default();
        post.words(&[3, 0]).bytes(&[0; 28]);

        let style = match (bold, self.italic) {
            (false, false) => "Regular",
            (true, false) => "Bold",
            (false, true) => "Italic",
            (true, true) => "Bold Italic",
        };
        let names = [
            (1, self.family.to_owned()),
            (2, style.to_owned()),
            (3, self.postscript_name.to_owned()),
            (4, format!("{} {style}", self.family)),
            (6, self.postscript_name.to_owned()),
        ];
        let mut name = Table::default();
        let mut strings = Table::default();
        name.words(&[0, names.len() as u16, 6 + 12 * names.len() as u16]);
        for (id, text) in &names {
            let at = strings.0.len();
            strings.words(&text.encode_utf16().collect::<Vec<_>>());
            let length = strings.0.len() - at;
            name.words(&[3, 1, 0x409, *id, length as u16, at as u16]);
        }
        name.bytes(&strings.0);

        let mut tables = vec![
            (b"OS/2", os2),
            (b"cmap", cmap),
            (b"glyf", glyf),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"loca", loca),
            (b"maxp", maxp),
            (b"name", name),
            (b"post", post),
        ];
        if let Some(down) = self.advance_down {
            let mut vhea = Table::default();
            vhea.words(&[1, 0, 500, 0u16.wrapping_sub(500), 0, down, 0, 0, height, 0]);
            vhea.words(&[0; 7]).words(&[1]);
            let mut vmtx = Table::default();
            vmtx.words(&[down]).words(&vec![0; usize::from(glyphs)]);
            tables.extend([(b"vhea", vhea), (b"vmtx", vmtx)]);
        }
        let mut file = Table::default();
        file.words(&[1, 0, tables.len() as u16, 128, 3, 32]);
        let mut at = 12 + 16 * tables.len();
        for (tag, table) in &tables {
            file.bytes(*tag).bytes(&[0; 4]);
            file.longs(&[at as u32, table.0.len() as u32]);
            at += table.0.len().next_multiple_of(4);
        }
        for (_, table) in &tables {
            file.bytes(&table.0);
            file.0.resize(file.0.len().next_multiple_of(4), 0);
        }
        file.0
    }
}

#[derive(Default)]
struct Table(Vec<u8>);

impl Table {
    fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.0.extend(bytes);
        self
    }

    fn longs(&mut self, longs: &[u32]) -> &mut Self {
        self.0.extend(longs.iter().flat_map(|n| n.to_be_bytes()));
        self
    }

    fn words(&mut self, words: &[u16]) -> &mut Self {
        self.0.extend(words.iter().flat_map(|w| w.to_be_bytes()));
        self
    }
}
