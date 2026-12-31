"""Strokes of a Roto Brush in BAE's real window (Windows): an After Effects project is opened, saved as a .bae with
the system's window, opened again and saved as an .aep: the strokes are in each. And a new effect After Effects has no
form for is asked about, and is all that is left out.

    python tools/windows/roto_strokes.py path/to/bae.exe out_folder roto.aep

`roto.aep` is crates/bae-interop-ae/tests/aep/roto.aep.gz, unpacked: its brush has no strokes, one is put into it here.
Takes the keyboard and the pointer: only for a computer nobody uses.
"""

import json
import os
import re
import sys
import time

from bae_window import Bae, Results, click, until, write
from press_keys import Panels
from use_mouse import press

GROUP = b"ADBE Samurai Strokes Group"
STROKE = b"tdsb\0\0\0\x04\0\0\0\x01tdmn\0\0\0\x10ADBE Paint Atom\0LIST\0\0\0\x04tdgptdmn\0\0\0\x10ADBE Group End\0\0"


def chunk(tag, data):
    return tag + len(data).to_bytes(4, "big") + data + b"\0" * (len(data) & 1)


def with_a_stroke(file):
    """`file` with a stroke in its brush, before the effect's Compositing Options."""

    def inside(data, brush):
        out, at, name, defines = b"", 0, b"", False
        while at + 8 <= len(data):
            tag, size = data[at:at + 4], int.from_bytes(data[at + 4:at + 8], "big")
            body = data[at + 8:at + 8 + size]
            at += 8 + size + (size & 1)
            if tag == b"tdmn":
                name = body.rstrip(b"\0")
                if brush and name == b"ADBE Effect Built In Params":
                    out += chunk(b"tdmn", GROUP.ljust(40, b"\0")) + chunk(b"LIST", b"tdgp" + STROKE)
            elif tag == b"LIST" and body[:4] not in (b"btdk", b"EfdG"):
                body = body[:4] + inside(body[4:], name == b"ADBE Samurai" or (brush and body[:4] == b"tdgp" and not name))
            out += chunk(tag, body)
        return out

    end = 8 + int.from_bytes(file[4:8], "big")
    body = inside(file[12:end], False)
    return file[:4] + (len(body) + 4).to_bytes(4, "big") + file[8:12] + body + file[end:]


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, roto = (os.path.abspath(a) for a in sys.argv[1:4])
    os.makedirs(out, exist_ok=True)
    theirs = os.path.join(out, "strokes.aep")
    with open(roto, "rb") as file:
        data = with_a_stroke(file.read())
    with open(theirs, "wb") as file:
        file.write(data)
    print("a stroke in the file:", data.count(STROKE), flush=True)
    results = Results()
    bae = Bae(exe, out)
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    panels = Panels(bae.window)
    names = lambda: [n[0] for n in panels.read()]

    def kept():
        found = json.loads(bae.tool("prim_find", prim_type="Effect"))["matches"]
        said = [bae.tool("prim_get", path=f["path"]) for f in found]
        return sum("ae:rotoStrokes" in s for s in said)

    def choose(path):
        assert until(bae.dialog, 40, "window of the system"), "no window"
        time.sleep(2)
        write(path)
        time.sleep(1)
        press("Enter")

    def opened(path):
        press("Ctrl+O")
        choose(path)
        until(lambda: os.path.basename(path) in bae.tool("script_run", source="app.project.file ? app.project.file.name : ''"), 60, "project")
        time.sleep(5)
        bae.shot("opened " + os.path.basename(path))
        # What it says of the project is read and closed.
        said = [n for n in names() if "strokes" in n]
        for _ in range(8):
            if not any(n in ("Resolve Fonts", "OK", "Close Window") for n in names()):
                break
            press("Esc")
            time.sleep(2)
        bae.front()
        return said

    def saved_as(path):
        press("Ctrl+Shift+S")
        choose(path)
        time.sleep(3)
        asked = [n for n in names() if re.search("not in the saved|did not read|no place for|Save Anyway", n)]
        bae.shot("saved as " + os.path.basename(path))
        until(lambda: os.path.exists(path), 30, None)
        return asked

    said = opened(theirs)
    results.add(kept() == 1, f"opened: {kept()} brush with its strokes; it says: {said}")
    ours = os.path.join(out, "between.bae")
    asked = saved_as(ours)
    results.add(os.path.exists(ours) and not asked, f"saved as a .bae, nothing is asked: {asked}")
    press("Ctrl+W")
    time.sleep(3)
    opened(ours)
    results.add(kept() == 1, f"the .bae opened: {kept()} brush with its strokes")
    back = os.path.join(out, "back.aep")
    asked = saved_as(back)
    there = open(back, "rb").read().count(STROKE) if os.path.exists(back) else -1
    results.add(there == 1 and not asked, f"saved as an .aep: {there} stroke in it, asked: {asked}")

    # A new effect After Effects' files have no form for: it is asked about, and all else is saved.
    script = 'var c; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i) instanceof CompItem) c = app.project.item(i); '
    said = bae.tool("script_run", source=script + 'c.layer(1).name = "renamed"; c.layer(1).property("ADBE Effect Parade").addProperty("ADBE Numbers2").name')
    print("a new effect:", said[-200:], flush=True)
    time.sleep(2)
    press("Ctrl+S")
    asked = until(lambda: [n for n in names() if "Numbers" in n and "cannot" in n or n == "Save Anyway"], 20, [])
    bae.shot("the question")
    text = " ".join(n for n in names() if "Numbers" in n or "strokes" in n)
    results.add(bool(asked) and "Numbers" in text and "strokes" not in text, f"asked about Numbers alone: {text[:300]}")
    where = [n for n in panels.read() if n[0] == "Save Anyway"]
    if where:
        click((where[-1][1] + where[-1][3]) / 2, (where[-1][2] + where[-1][4]) / 2)
    time.sleep(5)
    bae.shot("answered")
    now = open(back, "rb").read()
    results.add(now.count(STROKE) == 1 and b"renamed" in now, f"saved: {now.count(STROKE)} stroke, the new name is there: {b'renamed' in now}")
    results.add(b"ADBE Numbers2" not in now, "Numbers is not in the file")
    results.end(bae)


if __name__ == "__main__":
    main()
