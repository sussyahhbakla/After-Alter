"""Generates bitmaps.ttf, outlines.ttf, colors.ttf, gradients.ttf and emoji.ttf: tiny original glyphs for
the tests of fonts that carry bitmaps or colours (`python3 generate_bitmaps.py`, needs fontTools).

bitmaps.ttf has black and white bitmaps at 12 and 16 pixels, as fonts for Chinese, Japanese and Korean
have them for small text: byte-aligned at 12, bit-aligned at 16. "A" and "B" have outlines as well, "C"
has bitmaps only, "D" an outline only. outlines.ttf is the same without the bitmaps. In colors.ttf "A" is
a picture in two colours (COLR), "B" an outline.

gradients.ttf has pictures as newer fonts of emoji (COLR version 1), each on a square from 100 to 900 to
the right and 0 to 800 up: "A" is red on the left and blue on the right, by a gradient; "B" goes around its
middle, from the upper right quarter against the clock: red, green, blue, yellow; "C" is red inside of a
circle and blue outside; "D" is red, less its left half, and 100 higher; "E" is red with half transparent
green over it, in a box of its own; "F" has the colour of the text, half transparent.

emoji.ttf has pictures and no outlines at all, as the emoji font of a Linux (CBDT): 20 by 16 pixels for
an em of 16, from 1 pixel right of the origin and 14 above the line to 2 below it. The smiley is red, yellow,
blue and green, from its left upper quarter to its right lower one, with two transparent pixels around;
the heart is half transparent; a digit 1 in a keycap is grey. The digit alone is empty."""
import struct
import zlib
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable
from fontTools.ttLib.tables import C_B_D_T_, E_B_D_T_, E_B_L_C_
from fontTools.ttLib.tables.BitmapGlyphMetrics import SmallGlyphMetrics
from fontTools.ttLib.tables.otTables import PaintFormat as Paint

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


def strike_of(ppem, depth, ascender, width):
    """Bitmaps for one size, without the glyphs."""
    strike = E_B_L_C_.Strike()
    table = strike.bitmapSizeTable
    table.colorRef = 0
    table.ppemX = table.ppemY = ppem
    table.bitDepth, table.flags = depth, 1
    table.hori, table.vert = E_B_L_C_.SbitLineMetrics(), E_B_L_C_.SbitLineMetrics()
    for line in (table.hori, table.vert):
        line.ascender, line.descender, line.widthMax = ascender, 0, width
        line.caretSlopeNumerator, line.caretSlopeDenominator, line.caretOffset = 1, 0, 0
        line.minOriginSB = line.minAdvanceSB = line.maxBeforeBL = line.minAfterBL = 0
        line.pad1 = line.pad2 = 0
    return strike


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
        strike = strike_of(ppem, 1, side, ppem)
        part = E_B_L_C_.eblc_sub_table_classes[1](b"", font)
        del part.data
        part.names, part.imageFormat, part.indexFormat = letters, image_format, 1
        part.firstGlyphIndex, part.lastGlyphIndex = font.getGlyphID("A"), font.getGlyphID("C")
        strike.indexSubTables = [part]
        index.strikes.append(strike)
    font["EBDT"], font["EBLC"] = data, index


def png(width, height, kind, rows, *parts):
    """A PNG of 8 bits, whose colours are of that kind; `parts`: what goes before the pixels."""
    def part(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))
    pixels = zlib.compress(b"".join(b"\0" + bytes(row) for row in rows), 9)
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, kind, 0, 0, 0)) + b"".join(
        part(name, bytes(data)) for name, data in parts) + part(b"IDAT", pixels) + part(b"IEND", b"")


def emoji():
    width, height, ppem = 20, 16, 16
    smile = [[0 if min(x, width - 1 - x, y, height - 1 - y) < 2 else 1 + (x >= width // 2) + 2 * (y >= height // 2)
              for x in range(width)] for y in range(height)]
    colors = [0, 0, 0, 255, 0, 0, 255, 255, 0, 0, 0, 255, 0, 255, 0]
    images = {
        "smile": png(width, height, 3, smile, (b"PLTE", colors), (b"tRNS", [0])),
        "heart": png(width, height, 6, [[200, 0, 100, 128] * width] * height),
        "keycap": png(width, height, 0, [[128] * width] * height),
    }
    builder = FontBuilder(1000, isTTF=True)
    glyphs = [".notdef", "one", "uni20E3", *images]
    builder.setupGlyphOrder(glyphs)
    builder.setupCharacterMap({ord("1"): "one", 0x20E3: "uni20E3", 0x1F600: "smile", 0x2764: "heart"})
    builder.setupGlyf({glyph: TTGlyphPen(None).glyph() for glyph in glyphs})
    builder.setupHorizontalMetrics({g: (1250, 0) for g in glyphs})
    builder.setupHorizontalHeader(ascent=950, descent=-250)
    name = "BAEFixtureEmoji"
    builder.setupNameTable(dict(familyName=name, styleName="Regular", psName=name, fullName=name,
                                uniqueFontIdentifier=name))
    builder.setupOS2(sTypoAscender=950, sTypoDescender=-250, usWinAscent=950, usWinDescent=250)
    builder.setupPost()
    builder.addOpenTypeFeatures("feature ccmp { sub one uni20E3 by keycap; } ccmp;")
    font = builder.font
    font["head"].created = font["head"].modified = 3840000000
    font.recalcTimestamp = False
    data, index = newTable("CBDT"), newTable("CBLC")
    data.version = index.version = 3.0
    pictures = {}
    for glyph, image in images.items():
        picture = C_B_D_T_.cbdt_bitmap_format_17(b"", font)
        del picture.data
        picture.metrics = SmallGlyphMetrics()
        picture.metrics.height, picture.metrics.width = height, width
        picture.metrics.BearingX, picture.metrics.BearingY, picture.metrics.Advance = 1, 14, width
        picture.imageData = image
        pictures[glyph] = picture
    data.strikeData = [pictures]
    strike = strike_of(ppem, 32, height, width)
    part = E_B_L_C_.eblc_sub_table_classes[1](b"", font)
    del part.data
    part.names, part.imageFormat, part.indexFormat = list(images), 17, 1
    part.firstGlyphIndex, part.lastGlyphIndex = font.getGlyphID("smile"), font.getGlyphID("keycap")
    strike.indexSubTables = [part]
    index.strikes = [strike]
    font["CBDT"], font["CBLC"] = data, index
    for outlines in ("glyf", "loca"):
        del font[outlines]
    return builder


def gradients():
    square, half = [(100, 0), (100, 800), (900, 800), (900, 0)], [(100, 0), (100, 800), (500, 800), (500, 0)]
    letters = "ABCDEF"
    shapes = {**dict.fromkeys(letters, square), "square": square, "half": half}
    builder = FontBuilder(1000, isTTF=True)
    glyphs = [".notdef", *shapes]
    builder.setupGlyphOrder(glyphs)
    builder.setupCharacterMap({ord(c): c for c in letters})
    drawn = {".notdef": TTGlyphPen(None).glyph()}
    for glyph, corners in shapes.items():
        pen = TTGlyphPen(None)
        pen.moveTo(corners[0])
        for corner in corners[1:]:
            pen.lineTo(corner)
        pen.closePath()
        drawn[glyph] = pen.glyph()
    builder.setupGlyf(drawn)
    builder.setupHorizontalMetrics({g: (1000, 0) for g in glyphs})
    builder.setupHorizontalHeader(ascent=900, descent=-100)
    name = "BAEFixtureGradients"
    builder.setupNameTable(dict(familyName=name, styleName="Regular", psName=name, fullName=name,
                                uniqueFontIdentifier=name))
    builder.setupOS2(sTypoAscender=900, sTypoDescender=-100, usWinAscent=900, usWinDescent=100)
    builder.setupPost()
    builder.font["head"].created = builder.font["head"].modified = 3840000000
    builder.font.recalcTimestamp = False
    red, green, blue, yellow, of_the_text = 0, 1, 2, 3, 0xFFFF

    def line(*colors):
        """Each color as long as the others, and no way between them."""
        ends = [(at / len(colors), color) for i, color in enumerate(colors) for at in (i, i + 1)]
        return {"Extend": "pad", "ColorStop": [{"StopOffset": at, "Alpha": 1.0, "PaletteIndex": color}
                                               for at, color in ends]}

    def solid(color, alpha=1.0):
        return {"Format": Paint.PaintSolid, "PaletteIndex": color, "Alpha": alpha}

    def on(glyph, paint):
        return {"Format": Paint.PaintGlyph, "Glyph": glyph, "Paint": paint}

    def both(source, mode, backdrop):
        return {"Format": Paint.PaintComposite, "SourcePaint": source, "CompositeMode": mode,
                "BackdropPaint": backdrop}
    builder.setupCPAL([[(1.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.0, 1.0), (0.0, 0.0, 1.0, 1.0), (1.0, 1.0, 0.0, 1.0)]])
    builder.setupCOLR({
        "A": on("square", {"Format": Paint.PaintLinearGradient, "ColorLine": line(red, blue), "x0": 100, "y0": 0,
                           "x1": 900, "y1": 0, "x2": 100, "y2": 800}),
        "B": on("square", {"Format": Paint.PaintSweepGradient, "ColorLine": line(red, green, blue, yellow),
                           "centerX": 500, "centerY": 400, "startAngle": 0, "endAngle": 360}),
        "C": on("square", {"Format": Paint.PaintRadialGradient, "ColorLine": line(red, blue), "x0": 500,
                           "y0": 400, "r0": 0, "x1": 500, "y1": 400, "r1": 400}),
        "D": {"Format": Paint.PaintTranslate, "dx": 0, "dy": 100,
              "Paint": both(on("half", solid(blue)), "dest_out", on("square", solid(red)))},
        "E": on("square", both(solid(green, 0.5), "src_over", solid(red))),
        "F": on("square", solid(of_the_text, 0.5)),
    }, version=1, clipBoxes={"D": (100, 100, 900, 900), "E": (100, 0, 900, 800)})
    return builder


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
    gradients().save(here.with_name("gradients.ttf"))
    emoji().save(here.with_name("emoji.ttf"))
