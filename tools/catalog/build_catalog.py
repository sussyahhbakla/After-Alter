#!/usr/bin/env python3
"""Builds data/effects/adobe.json from py-aep's effect templates.

Usage: python3 -I tools/catalog/build_catalog.py PY_AEP_CHECKOUT SCRIPTING_GUIDE_CHECKOUT OUT.json

py-aep (MIT) ships one `sspc` chunk per built-in effect, captured from After Effects with every parameter at its
default. This reads the parameter definitions out of them. Categories come from the community scripting guide's
match name tables. Effects without a template are described by hand in the other files next to adobe.json.
"""
import json
import math
import pathlib
import re
import struct
import sys

CATEGORY_FIXES = {
    "ADBE Apply Color LUT": "Utility", "ADBE Apply Color LUT2": "Utility",
    "ADBE Aud Compressor": "Audio", "ADBE Aud Distortion": "Audio", "ADBE Aud Gate": "Audio",
    "ADBE Noise2": "Noise & Grain", "ADBE PS Median": "Noise & Grain", "ADBE Unmult": "Channel",
    "ADBE DigitalVideoLimiter": "Color Correction",
}


def chunks(b, i=0, end=None):
    out, end = [], len(b) if end is None else end
    while i + 8 <= end:
        cid, n = b[i:i + 4], struct.unpack_from(">I", b, i + 4)[0]
        s, e = i + 8, min(i + 8 + n, end)
        if cid == b"LIST":
            out.append((b[s:s + 4].decode(), chunks(b, s + 4, e)))
        else:
            out.append((cid.decode("latin1"), b[s:e]))
        i = s + n + (n & 1)
    return out


def text(d):
    """A Utf8 sub-chunk, or a NUL-terminated string."""
    if d[:4] == b"Utf8":
        n = struct.unpack_from(">I", d, 4)[0]
        d = d[8:8 + n]
    return d.split(b"\0")[0].decode("utf-8", "replace")


def num(v):
    if not math.isfinite(v) or abs(v) > 1e30:
        return None
    r = float("%.9g" % v)
    return int(r) if r == int(r) and abs(r) < 1e15 else r


def fixed(d, at):
    return struct.unpack_from(">i", d, at)[0] / 65536


def param(match, d, names, blob):
    t = d[15]
    p = {"match": match, "name": d[16:48].split(b"\0")[0].decode("utf-8", "replace"), "type": t}
    ui, flags = struct.unpack_from(">I", d, 4)[0], struct.unpack_from(">I", d, 48)[0]
    body = 56
    if t == 0:
        p["def"] = [struct.unpack_from(">i", d, body + 72)[0]]
    elif t == 1:
        lo, hi, slo, shi, de = struct.unpack_from(">5i", d, body + 68)
        p.update(min=lo, max=hi, smin=slo, smax=shi)
        p["def"] = [de]
    elif t == 2:
        lo, hi, slo, shi, de = (num(fixed(d, body + 68 + 4 * i)) for i in range(5))
        p.update(min=lo, max=hi, smin=slo, smax=shi)
        p["def"] = [de]
        p["prec"], disp = struct.unpack_from(">HH", d, body + 88)
        if disp & 1:
            p["percent"] = True
    elif t == 3:
        p["def"] = [num(fixed(d, body + 4))]
    elif t == 4:
        p["def"] = [d[body + 4]]
    elif t == 5:
        a, r, g, b = d[body + 4:body + 8]
        p["def"] = [num(r / 255), num(g / 255), num(b / 255), num(a / 255)]
    elif t == 6:
        p["def"] = [num(fixed(d, body + 12) / 100), num(fixed(d, body + 16) / 100)]
    elif t == 7:
        p["def"] = [struct.unpack_from(">h", d, body + 6)[0]]
    elif t == 10:
        lo, hi, slo, shi, de = struct.unpack_from(">5f", d, body + 48)
        p.update(min=num(lo), max=num(hi), smin=num(slo), smax=num(shi))
        p["def"] = [num(de) or 0]
        p["prec"], disp = struct.unpack_from(">HH", d, body + 68)
        if disp & 1:
            p["percent"] = True
    elif t == 18:
        p["def"] = [num(v / 100) for v in struct.unpack_from(">3d", d, body + 24)]
    if names is not None:
        if t == 7:
            p["choices"] = names.split("|")
        elif names:
            p["label"] = names
    if blob:
        p["blob"] = blob.hex()
    if flags:
        p["flags"] = flags
    if ui:
        p["ui"] = ui
    return p


def parameters(defs, units):
    """The parameters described by the chunks of a `parT` list."""
    params, i = [], 0
    while i < len(defs):
        if defs[i][0] != "tdmn":
            i += 1
            continue
        mn, group = text(defs[i][1]), {}
        i += 1
        while i < len(defs) and defs[i][0] != "tdmn":
            group.setdefault(defs[i][0], defs[i][1])
            i += 1
        if mn.endswith("-0000") or mn == "ADBE Effect Built In Params" or "pard" not in group:
            continue
        p = param(mn, group["pard"], text(group["pdnm"]) if "pdnm" in group else None, group.get("aRbp"))
        if units.get(mn):
            p["unit"] = units[mn]
        params.append(p)
    return params


def main():
    aep, guide, out = map(pathlib.Path, sys.argv[1:4])
    src = aep / "src/py_aep/data"
    names = dict(re.findall(r'^\s+"([^"]+)": "([^"]+)",$', (src / "builtin_effects.py").read_text(), re.M))
    units = dict(re.findall(r'^\s+"([^"]+)": "([^"]+)",$', (src / "units.py").read_text(), re.M))
    cats, cat = {}, ""
    for line in (guide / "docs/matchnames/effects/firstparty.md").read_text().splitlines():
        if line.startswith("## "):
            cat = line[3:].strip()
        elif m := re.match(r"\|\s*`([^`]+)`\s*\|", line):
            cats.setdefault(m[1], cat)
    effects = []
    for match, name in names.items():
        root = chunks((src / "effects" / (match.replace("/", "_") + ".sspc")).read_bytes())[0][1]
        params = parameters(next(k[1] for k in root if k[0] == "parT"), units)
        # Effects left without a category are controller rigs used by presets; they never appear in the menu.
        category = CATEGORY_FIXES.get(match) or cats.get(match, "").lstrip("\\_")
        if match.startswith("ADBE OCIO "):
            category = "Utility"
        elif match.startswith("Mettle SkyBox "):
            category = "Immersive Video"
        effects.append({"match": match, "name": name, "category": category,
                        "params": params})
    lines = [json.dumps(e, ensure_ascii=False, separators=(",", ":")) for e in effects]
    out.write_text('{"effects":[\n' + ",\n".join(lines) + "\n]}\n")
    missing = [e["match"] for e in effects if not e["category"]]
    print(len(effects), "effects,", sum(len(e["params"]) for e in effects), "parameters; without a category:", len(missing))
    print("  " + ", ".join(m for m in missing if not m.startswith(("ADBE CM ", "ADBE DE "))))


if __name__ == "__main__":
    main()
