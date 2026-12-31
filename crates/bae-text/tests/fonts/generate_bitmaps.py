"""Generates bitmaps.ttf, outlines.ttf and colors.ttf: tiny original glyphs for the tests of fonts that
carry bitmaps (`python3 generate_bitmaps.py`, needs fontTools).

bitmaps.ttf has black and white bitmaps at 12 and 16 pixels, as fonts for Chinese, Japanese and Korean
have them for small text: byte-aligned at 12, bit-aligned at 16. "A" and "B" have outlines as well, "C"
has bitmaps only, "D" an outline only. outlines.ttf is the same without the bitmaps. In colors.ttf "A" is
a picture in two colours (COLR), "B" an outline."""
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import E_B_D_T_, E_B_L_C_
from fontTools.ttLib.tables.BitmapGlyphMetrics import SmallGlyphMetrics

SHAPES = {
    "A": [[(60, 0), (340, 780), (640, 0), (460, 0), (340, 360), (220, 0)]],
    "B": [[(80, 0), (80, 760), (620, 760), (620, 0)], [(220, 140), (480, 140), (480, 620), (220, 620)]],
    "C": [],
    "D": [[(80, 0), (350, 700), (620, 0)]],
}


def font(name, only=None):
    builder = FontBuilder(1000, isTTF=True)
    glyphs = [".notdef", "space", *SHAPES]
    builder.setupGlyphOrder(glyphs)
    builder.setupCharacterMap({32: "space", **{ord(c): c for c in SHAPES}})
    drawn = {}
    for glyph in glyphs:
        pen = TTGlyphPen(None)
        for contour in SHAPES.get(glyph, []):
            pen.moveTo(contour[0])
            for point in contour[1:]:
                pen.lineTo(point)
            pen.closePath()
        drawn[glyph] = pen.glyph()
    builder.setupGlyf(drawn)
    builder.setupHorizontalMetrics({g: (700, 0) for g in glyphs})
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    builder.setupNameTable(dict(familyName=name, styleName="Regular", psName=name, fullName=name,
                                uniqueFontIdentifier=name))
    builder.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
    builder.setupPost()
    builder.font["head"].created = builder.font["head"].modified = 3840000000
    builder.font.recalcTimestamp = False
    return builder


def bitmaps(font, sizes):
    """Black squares with a white middle, one for each of the letters A, B and C."""
    data, index = newTable("EBDT"), newTable("EBLC")
    data.version = index.version = 2.0
    data.strikeData, index.strikes = [], []
    letters = ["A", "B", "C"]
    for ppem, image_format in sizes:
        side = ppem * 2 // 3
        rows = [[int(x in (0, side - 1) or y in (0, side - 1)) for x in range(side)] for y in range(side)]
        glyphs = {}
        for letter in letters:
            glyph = E_B_D_T_.ebdt_bitmap_classes[image_format](b"", font)
            del glyph.data
            glyph.metrics = SmallGlyphMetrics()
            glyph.metrics.height = glyph.metrics.width = side
            glyph.metrics.BearingX, glyph.metrics.BearingY, glyph.metrics.Advance = 1, side, ppem
            if image_format == 1:
                lines = [row + [0] * (-side % 8) for row in rows]
            else:
                lines = rows
            bits = [bit for line in lines for bit in line]
            bits += [0] * (-len(bits) % 8)
            glyph.imageData = bytes(sum(bit << (7 - i) for i, bit in enumerate(bits[at:at + 8]))
                                    for at in range(0, len(bits), 8))
            glyphs[letter] = glyph
        data.strikeData.append(glyphs)
        strike = E_B_L_C_.Strike()
        table = strike.bitmapSizeTable
        table.colorRef = 0
        table.ppemX = table.ppemY = ppem
        table.bitDepth, table.flags = 1, 1
        table.hori, table.vert = E_B_L_C_.SbitLineMetrics(), E_B_L_C_.SbitLineMetrics()
        for line in (table.hori, table.vert):
            line.ascender, line.descender, line.widthMax = side, 0, ppem
            line.caretSlopeNumerator, line.caretSlopeDenominator, line.caretOffset = 1, 0, 0
            line.minOriginSB = line.minAdvanceSB = line.maxBeforeBL = line.minAfterBL = 0
            line.pad1 = line.pad2 = 0
        part = E_B_L_C_.eblc_sub_table_classes[1](b"", font)
        del part.data
        part.names, part.imageFormat, part.indexFormat = letters, image_format, 1
        part.firstGlyphIndex, part.lastGlyphIndex = font.getGlyphID("A"), font.getGlyphID("C")
        strike.indexSubTables = [part]
        index.strikes.append(strike)
    font["EBDT"], font["EBLC"] = data, index


if __name__ == "__main__":
    here = Path(__file__)
    builder = font("BAEFixtureBitmaps")
    bitmaps(builder.font, [(12, 1), (16, 2)])
    builder.save(here.with_name("bitmaps.ttf"))
    font("BAEFixtureOutlines").save(here.with_name("outlines.ttf"))
    builder = font("BAEFixtureColors")
    builder.setupCPAL([[(1.0, 0.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0)]])
    builder.setupCOLR({"A": [("B", 0), ("D", 1)]})
    builder.save(here.with_name("colors.ttf"))
