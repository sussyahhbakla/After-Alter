#!/usr/bin/env python3
"""Builds data/schema.json: every layer property After Effects has, with type, default, range, unit and menu.

Usage: python3 tools/catalog/build_schema.py PY_AEP_CHECKOUT OUT.json

The tables come from py-aep (MIT), which generated them from After Effects 2026. The menus are written here by hand,
because project files store only the number of the chosen entry.
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(sys.argv[1]) / "src"))
from py_aep.data.hold_only_streams import HOLD_ONLY_STREAMS  # noqa: E402
from py_aep.data.units import UNITS_TEXT_MAP  # noqa: E402
from py_aep.synthesis import property as sp  # noqa: E402

# py-aep creates these children only when a file has them; After Effects always lists them.
EXTRA_GROUPS = {
    "ADBE Vector Graphic - Stroke": [("ADBE Vector Stroke Dashes", "Dashes"), ("ADBE Vector Stroke Taper", "Taper"),
                                     ("ADBE Vector Stroke Wave", "Wave")],
    "ADBE Vector Group": [("ADBE Vectors Group", "Contents"), ("ADBE Vector Transform Group", "Transform"),
                          ("ADBE Vector Materials Group", "Material Options")],
}
TYPE_FIXES = {"ADBE Vector Shape": "path", "ADBE Vector Grad Colors": "gradient", "outerGlow/gradient": "gradient",
              "innerGlow/gradient": "gradient", "gradientFill/gradient": "gradient"}
TYPES = {6412: "none", 6413: "3ds", 6414: "3d", 6415: "2ds", 6416: "2d", 6417: "1d", 6418: "color", 6419: "custom",
         6420: "marker", 6421: "layer", 6422: "mask", 6423: "path", 6424: "text"}

BLEND = ("Normal|(-|Darken|Multiply|Color Burn|Linear Burn|Darker Color|(-|Lighten|Screen|Color Dodge|Linear Dodge|"
         "Lighter Color|(-|Overlay|Soft Light|Hard Light|Linear Light|Vivid Light|Pin Light|Hard Mix|(-|Difference|"
         "Exclusion|(-|Hue|Saturation|Color|Luminosity").split("|")

# Layer styles use their own numbering: Photoshop's order, with Subtract and Divide added at the end.
STYLE_BLEND = ("Normal|Dissolve|(-|Darken|Multiply|Color Burn|Linear Burn|Darker Color|(-|Lighten|Screen|Color Dodge|"
               "Linear Dodge|Lighter Color|(-|Overlay|Soft Light|Hard Light|Vivid Light|Linear Light|Pin Light|Hard Mix|"
               "(-|Difference|Exclusion|(-|Hue|Saturation|Color|Luminosity|(-|Subtract|Divide").split("|")

MENUS = {
    **{f"{s}/mode2": STYLE_BLEND for s in ("dropShadow", "innerShadow", "outerGlow", "innerGlow", "chromeFX", "solidFill",
                                           "gradientFill", "patternFill", "frameFX")},
    "bevelEmboss/highlightMode": STYLE_BLEND, "bevelEmboss/shadowMode": STYLE_BLEND,
    "outerGlow/AEColorChoice": ["Single Color", "Gradient"], "innerGlow/AEColorChoice": ["Single Color", "Gradient"],
    "outerGlow/glowTechnique": ["Softer", "Precise"], "innerGlow/glowTechnique": ["Softer", "Precise"],
    "innerGlow/innerGlowSource": ["Edge", "Center"],
    "bevelEmboss/bevelStyle": ["Outer Bevel", "Inner Bevel", "Emboss", "Pillow Emboss", "Stroke Emboss"],
    "bevelEmboss/bevelTechnique": ["Smooth", "Chisel Hard", "Chisel Soft"],
    "bevelEmboss/bevelDirection": ["Up", "Down"],
    "gradientFill/type": ["Linear", "Radial", "Angle", "Reflected", "Diamond"],
    "frameFX/style": ["Outside", "Inside", "Center"],
    "ADBE Paint Target Channels": ["RGBA", "RGB", "Alpha"],
    "ADBE Bevel Direction": ["In", "Out"],
    "ADBE Text Character Change Type": ["Left or Top", "Center", "Right or Bottom", "Adjust Kerning"],
    "ADBE Vector Blend Mode": BLEND,
    "ADBE Vector Composite Order": ["Below Previous in Same Group", "Above Previous in Same Group"],
    "ADBE Vector Fill Rule": ["Non-Zero Winding", "Even-Odd"],
    "ADBE Vector Grad Type": ["Linear", "Radial"],
    "ADBE Vector Stroke Line Cap": ["Butt Cap", "Round Cap", "Projecting Cap"],
    "ADBE Vector Stroke Line Join": ["Miter Join", "Round Join", "Bevel Join"],
    "ADBE Vector Star Type": ["Star", "Polygon"],
    "ADBE Vector Repeater Order": ["Below", "Above"],
    "ADBE Vector Merge Type": ["Merge", "Add", "Subtract", "Intersect", "Exclude Intersections"],
    "ADBE Vector Offset Line Join": ["Miter Join", "Round Join", "Bevel Join"],
    "ADBE Vector Trim Type": ["Simultaneously", "Individually"],
    "ADBE Vector Roughen Points": ["Corner", "Smooth"],
    "ADBE Vector Zigzag Points": ["Corner", "Smooth"],
    "ADBE Vector Shape Direction": ["Normal", "(unused)", "Reversed"],
    "ADBE Vector Taper Length Units": ["Percent", "Pixels"],
    "ADBE Vector Taper Wave Units": ["Pixels", "Cycles"],
    "ADBE Casts Shadows": ["Off", "On", "Only"],
    "ADBE Accepts Shadows": ["Off", "On", "Only"],
    "ADBE Bevel Styles": ["None", "Angular", "Concave", "Convex"],
    "ADBE Light Falloff Type": ["None", "Smooth", "Inverse Square Clamped"],
    "ADBE Iris Shape": ["Fast Rectangle", "Rectangle", "Triangle", "Square", "Pentagon", "Hexagon", "Heptagon", "Octagon",
                        "Nonagon", "Decagon"],
    "ADBE Text Range Units": ["Percentage", "Index"],
    "ADBE Text Range Type2": ["Characters", "Characters Excluding Spaces", "Words", "Lines"],
    "ADBE Text Selector Mode": ["Add", "Subtract", "Intersect", "Min", "Max", "Difference"],
    "ADBE Text Range Shape": ["Square", "Ramp Up", "Ramp Down", "Triangle", "Round", "Smooth"],
    "ADBE Text Anchor Point Option": ["Character", "Word", "Line", "All"],
    "ADBE Text Render Order": ["Per Character Palette", "All Fills Over All Strokes", "All Strokes Over All Fills"],
    "ADBE Text Character Blend Mode": BLEND,
    "ADBE Text Character Range": ["Preserve Case & Digits", "Full Unicode"],
    "ADBE Text Track Type": ["Before & After", "Before", "After"],
    "ADBE Mask Mode": None,
    "ADBE Force CPU GPU": ["Follow the project", "Software Only", "GPU"],
}


def number(v):
    if isinstance(v, (list, tuple)):
        return [number(x) for x in v]
    if isinstance(v, float) and v == int(v) and abs(v) < 1e15:
        return int(v)
    return v


def convert(s):
    if isinstance(s, sp.GroupSpec):
        e = {"match": s.match_name, "name": s.auto_name, "group": True}
        if s.enable_flags != 1:
            e["flags"] = s.enable_flags
    else:
        e = {"match": s.match_name, "name": s.auto_name, "type": TYPE_FIXES.get(s.match_name) or TYPES.get(int(s.pvt), "1d")}
        if s.value is not None:
            e["value"] = number(s.value)
        elif s.match_name in sp._TRANSFORM_FIXED_DEFAULTS:
            e["value"] = number(sp._TRANSFORM_FIXED_DEFAULTS[s.match_name])
        if s.default_value is not sp._USE_VALUE and s.default_value != s.value:
            e["default"] = number(s.default_value)
        if s.min_value is not None and abs(s.min_value) < 3e6:
            e["min"] = number(s.min_value)
        if s.max_value is not None and abs(s.max_value) < 3e6:
            e["max"] = number(s.max_value)
        if s.hint_bounds and s.hint_bounds != (0.0, 0.0):
            e["slider"] = number(list(s.hint_bounds))
        if s.integer:
            e["integer"] = True
        if s.can_vary_over_time is False:
            e["fixed"] = True
        if s.match_name in HOLD_ONLY_STREAMS:
            e["hold"] = True
        unit = s.units_text or UNITS_TEXT_MAP.get(s.match_name)
        if unit:
            e["unit"] = unit
        if menu := MENUS.get(s.match_name):
            e["choices"] = menu
        elif unit != "degrees" and s.value in (0, 1) and (s.integer or s.match_name in HOLD_ONLY_STREAMS) and \
                (s.min_value, s.max_value) in ((None, None), (0, 1)):
            e["toggle"] = True
    if s.min_major:
        e["since"] = s.min_major
    return e


def main():
    groups = {k: [convert(s) for s in v] for k, v in sp._GROUP_CHILD_SPECS.items()}
    for k, v in sp._LAYER_STYLE_CHILD_SPECS.items():
        groups[k] = [convert(s) for s in v]
    groups["ADBE Transform Group"] = [convert(s) for s in sp._TRANSFORM_SPECS]
    for k, v in EXTRA_GROUPS.items():
        groups[k] += [{"match": m, "name": n, "group": True} for m, n in v]
    top = {}
    for kind, skip in (("av", sp._SKIP_FOR_REGULAR_AV), ("text", sp._SKIP_FOR_TEXT), ("shape", sp._SKIP_FOR_SHAPE),
                       ("camera", sp._SKIP_FOR_CAMERA), ("light", sp._SKIP_FOR_LIGHT)):
        top[kind] = [convert(s) for s in sp._TOP_LEVEL_SPECS if s.match_name not in skip]
    top["mesh"] = [convert(s) for s in sp._PARAMETRIC_MESH_TOP_LEVEL_SPECS]
    line = lambda k, v: json.dumps(k) + ":[\n  " + ",\n  ".join(json.dumps(e, ensure_ascii=False, separators=(",", ":")) for e in v) + "]"
    pathlib.Path(sys.argv[2]).write_text(
        '{"groups":{\n' + ",\n".join(line(k, v) for k, v in groups.items()) + '},\n"layers":{\n' +
        ",\n".join(line(k, v) for k, v in top.items()) + "}}\n")
    n = 0
    for g, v in groups.items():
        for e in v:
            n += 1
            if "choices" in e and e.get("max") not in (None, len(e["choices"])):
                print("menu length:", e["match"], e.get("min"), e.get("max"), e["choices"])
            if not e.get("group") and e.get("type") == "1d" and "choices" not in e and not e.get("toggle") and \
               (e.get("integer") or e.get("hold") or (e.get("fixed") and e.get("max", 99) < 12)):
                print("no menu:", g, "|", e["match"], "|", e["name"], e.get("min"), e.get("max"), e.get("value"))
    print(len(groups), "groups,", n, "properties")


main()
