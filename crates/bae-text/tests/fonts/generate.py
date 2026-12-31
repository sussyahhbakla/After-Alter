"""Generates mixed.ttc, lacking.ttc and axes.ttf: tiny original outlines for the tests of font fallback
and of variable fonts (`python3 generate.py`, needs fontTools)."""
from pathlib import Path

from fontTools import varLib
from fontTools.designspaceLib import AxisDescriptor, DesignSpaceDocument, InstanceDescriptor, SourceDescriptor
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTCollection


def variable(family, chars):
    """A variable font: Weight 400 to 700 makes a character wider, from 700 to 1000 of its 1000 units, and
    has the instances Regular and Bold; seven other axes, one of them without a name of OpenType's, change nothing."""
    axes = [("wght", "Weight", 400, 400, 700), ("wdth", "Width", 75, 100, 100), ("slnt", "Slant", -10, 0, 0),
            ("ital", "Italic", 0, 0, 1), ("opsz", "Optical Size", 8, 12, 72), ("GRAD", "Grade", -200, 0, 150),
            ("XOPQ", "Thick Stroke", 27, 96, 175), ("YTUC", "Uppercase Height", 500, 700, 800),
            ("YOPQ", "Thin Stroke", 25, 79, 135)]
    space = DesignSpaceDocument()
    for tag, name, least, default, most in axes:
        space.addAxis(AxisDescriptor(tag=tag, name=name, minimum=least, default=default, maximum=most))
    usual = {name: default for _, name, _, default, _ in axes}
    for weight, bold in ((400, False), (700, True)):
        source = SourceDescriptor(font=face(family, chars, wide=1000 if bold else 700))
        source.name, source.location = f"w{weight}", {**usual, "Weight": weight}
        source.familyName = family
        space.addSource(source)
        style = "Bold" if bold else "Regular"
        space.addInstance(InstanceDescriptor(familyName=family, styleName=style, postScriptFontName=f"{family}-{style}",
                                             designLocation={**usual, "Weight": weight}))
    font, _, _ = varLib.build(space)
    font.recalcTimestamp = False
    return font


def face(family, chars, triangle=False, bold=False, wide=700):
    builder = FontBuilder(1000, isTTF=True)
    glyphs = {ord(c): f"uni{ord(c):04X}" for c in chars}
    names = [".notdef", *glyphs.values()]
    builder.setupGlyphOrder(names)
    builder.setupCharacterMap(glyphs)
    shapes = {}
    for name in names:
        pen = TTGlyphPen(None)
        if name != ".notdef":
            pen.moveTo((40, 0))
            pen.lineTo((340, 780))
            pen.lineTo((wide - 40, 0))
            if not triangle:
                pen.lineTo((410, 0))
                pen.lineTo((340, 320))
                pen.lineTo((270, 0))
            pen.closePath()
        shapes[name] = pen.glyph()
    builder.setupGlyf(shapes)
    builder.setupHorizontalMetrics({name: (wide, 40) for name in names})
    builder.setupHorizontalHeader(ascent=800, descent=-200)
    style = "Bold" if bold else "Regular"
    ps = f"{family}-{style}"
    builder.setupNameTable(dict(familyName=family, styleName=style, psName=ps,
                                fullName=f"{family} {style}", uniqueFontIdentifier=ps))
    builder.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800,
                     usWinDescent=200, usWeightClass=700 if bold else 400,
                     fsSelection=32 if bold else 64)
    builder.setupPost()
    builder.font["head"].macStyle = 1 if bold else 0
    builder.font["head"].created = builder.font["head"].modified = 3840000000
    builder.font.recalcTimestamp = False
    return builder.font


if __name__ == "__main__":
    # mixed.ttc: "A" in its first face, "中，" in its second.
    collection = TTCollection()
    collection.fonts = [face("BAEFixtureLatin", "A"), face("BAEFixtureHan", "中，")]
    collection.save(Path(__file__).with_name("mixed.ttc"))
    # lacking.ttc: a Latin font, and two for Chinese, of which the first lacks "边".
    collection = TTCollection()
    collection.fonts = [face("BAEFixtureLetters", "AB"), face("BAEFixtureJapanese", "山那"),
                        face("BAEFixtureChinese", "山边")]
    collection.save(Path(__file__).with_name("lacking.ttc"))
    # axes.ttf: a variable font.
    variable("BAEFixtureAxes", "HA").save(Path(__file__).with_name("axes.ttf"))
