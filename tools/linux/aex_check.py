#!/usr/bin/env python3
"""Tries every After Effects plug-in (.aex) below a folder in BAE, each in Wine as always, and prints a table.

  tools/linux/aex_check.py FOLDER [--bae target/debug/bae] [--bits 8,16,32] [--frames 3] [--size 480x270]
                           [--sheet OUT.png] [--json OUT.json] [--only TEXT] [--home FOLDER]

BAE without a window (`bae mcp`) reads the plug-ins, puts each effect with its own values on a layer with a picture over
a background, and renders some frames at each depth. The table has for each file whether it was read, its effects, how
many of their frames were rendered, what crashed or failed, the longest time a frame took in the plug-in, how long BAE
took for it with everything around it, and how much of the picture is another one than without the effect: 0 % is
right for an effect that does nothing at first, and worth a look. The sheet has a frame of each effect (needs Pillow).

Needs `tools/linux/build_runner.sh`, and BAE_WINEPREFIX: the folder of Wine these plug-ins, programs of other people, may
run in (it is made if it is not there). They stay where they are and run nowhere else. Run it with a time limit of your
own if a plug-in may ask for something in a window: nobody sees that here.
"""
import argparse
import base64
import json
import os
import pathlib
import re
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
LIMIT = 180  # seconds for one answer of BAE's


def write_png(path, width, height, rgba):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\0" + rgba[y * width * 4:(y + 1) * width * 4] for y in range(height))
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def read_png(data):
    """Width, height and the RGBA bytes of a PNG of 8 bits, as BAE writes them."""
    at, packed, size = 8, b"", None
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + length]
        if kind == b"IHDR":
            width, height, bits, color = struct.unpack(">IIBB", body[:10])
            size = {2: 3, 6: 4}[color]
            assert bits == 8, bits
        elif kind == b"IDAT":
            packed += body
        at += length + 12
    raw, out, before = zlib.decompress(packed), bytearray(), bytes(width * size)
    for y in range(height):
        start = y * (width * size + 1)
        how, line = raw[start], bytearray(raw[start + 1:start + 1 + width * size])
        for i in range(len(line)):
            a, b, c = line[i - size] if i >= size else 0, before[i], before[i - size] if i >= size else 0
            if how == 1:
                line[i] = (line[i] + a) & 255
            elif how == 2:
                line[i] = (line[i] + b) & 255
            elif how == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif how == 4:
                p = a + b - c
                near = min((abs(p - a), 0, a), (abs(p - b), 1, b), (abs(p - c), 2, c))[2]
                line[i] = (line[i] + near) & 255
        before = bytes(line)
        out += before if size == 4 else b"".join(before[i:i + 3] + b"\xff" for i in range(0, len(before), 3))
    return width, height, bytes(out)


def picture(width, height):
    """A layer to work on: colours that change everywhere, edges, and a transparent ring."""
    rgba = bytearray()
    for y in range(height):
        for x in range(width):
            u, v = x / width, y / height
            r = ((x - width / 2) ** 2 + (y - height / 2) ** 2) ** 0.5 / height
            square = (x * 8 // width + y * 5 // height) % 2
            color = (int(255 * u), int(255 * v), 200 if square else 40)
            if 0.18 < r < 0.24:
                color = (255, 255, 255)
            alpha = 0 if 0.40 < r < 0.44 else 255
            rgba += bytes((*color, alpha))
    return bytes(rgba)


class Bae:
    """`bae mcp`, asked one thing after the other."""

    def __init__(self, program, project, env, log):
        self.log = log
        command = [program, "--log", "warn,bae_aex=info,bae_aex::timing=debug,bae_wine=info", "mcp", "--permission", "any-layer", "--create", str(project)]
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(log, "w"), text=True, env=env, encoding="utf-8")
        self.sent = 0
        self.call("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "aex-check", "version": "1"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized", "params": {}})

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def call(self, method, params):
        self.sent += 1
        late = threading.Timer(LIMIT, self.process.kill)
        late.start()
        try:
            self.send({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params})
            for line in self.process.stdout:
                answer = json.loads(line)
                if answer.get("id") == self.sent:
                    return answer.get("result", answer.get("error"))
        finally:
            late.cancel()
        sys.exit(f"BAE ended, or did not answer for {LIMIT} s:\n" + self.log.read_text(errors="replace")[-3000:])

    def tool(self, name, **arguments):
        return self.call("tools/call", {"name": name, "arguments": arguments})

    def script(self, source):
        """What the script gives back, as JSON (ExtendScript has none of its own)."""
        said = self.tool("script_run", source=TO_JSON + source)
        output = (said.get("structuredContent") or {}).get("output")
        if output is None:
            sys.exit(f"a script failed: {json.dumps(said, ensure_ascii=False)[:2000]}")
        text = output if isinstance(output, str) else output.get("result", output) if isinstance(output, dict) else output
        try:
            return json.loads(text)
        except (TypeError, ValueError):
            sys.exit(f"a script failed: {json.dumps(output, ensure_ascii=False)[:2000]}")

    def end(self):
        self.process.stdin.close()
        try:
            self.process.wait(30)
        except subprocess.TimeoutExpired:
            self.process.kill()


TO_JSON = r"""
function j(v) {
    if (v === null || v === undefined) return "null";
    if (typeof v === "number" || typeof v === "boolean") return String(v);
    if (v instanceof Array) { var a = []; for (var i = 0; i < v.length; i += 1) a.push(j(v[i])); return "[" + a.join(",") + "]"; }
    return '"' + String(v).replace(/[\\"]/g, "\\$&").replace(/[\x00-\x1f]/g, " ") + '"';
}
"""

SCENE = """
(function () {
    var MATCH = %(match)s, made = [];
    var picture = app.project.importFile(new ImportOptions(new File(%(picture)s)));
    function comp(name, match) {
        var c = app.project.items.addComp(name, %(width)d, %(height)d, 1, 2, 25);
        c.layers.addSolid([0.5, 0.5, 0.5], "back", %(width)d, %(height)d, 1);
        var layer = c.layers.add(picture), why = "";
        if (match) {
            try { layer.property("ADBE Effect Parade").addProperty(match); } catch (e) { why = e.message; }
        }
        return why;
    }
    comp("plain", null);
    for (var i = 0; i < MATCH.length; i += 1) made.push(comp("e" + i, MATCH[i]));
    return j(made);
})()
"""


def effects_of(cache, folder):
    """What BAE's cache has of each file: its effects, or why there are none."""
    files = {}
    for path, file in cache.get("files", {}).items():
        files[path] = [("Ok" in e, e.get("Ok") or e.get("Err")) for e in file["effects"]]
    for path, crashes in cache.get("crashes", {}).items():
        files[path] = [(False, f"crashed the runner {crashes['times']} times")]
    for path in cache.get("silent", {}):
        files[path] = [(False, "did not answer")]
    return files


def short(why):
    return " ".join(why.split())[:110]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("folder", type=pathlib.Path)
    p.add_argument("--bae", default=str(ROOT / "target/debug/bae"))
    p.add_argument("--runner", help="the bae-aex-runner.exe to use instead of the one beside BAE")
    p.add_argument("--bits", default="8,16,32")
    p.add_argument("--frames", type=int, default=3)
    p.add_argument("--size", default="480x270")
    p.add_argument("--sheet", type=pathlib.Path)
    p.add_argument("--json", type=pathlib.Path)
    p.add_argument("--only", action="append", help="only the files with this in their path")
    p.add_argument("--home", type=pathlib.Path, help="keep BAE's folders and the log here")
    o = p.parse_args()
    folder = o.folder.resolve()
    if not os.environ.get("BAE_WINEPREFIX"):
        sys.exit("say in which folder of Wine the plug-ins may run: BAE_WINEPREFIX=FOLDER")
    if not os.access(o.bae, os.X_OK):
        sys.exit(f"{o.bae} is not there: cargo build -p bae, or pass --bae")
    runner = pathlib.Path(o.runner) if o.runner else pathlib.Path(o.bae).resolve().with_name("bae-aex-runner.exe")
    if not runner.exists():
        sys.exit(f"{runner} is not there: tools/linux/build_runner.sh")
    files = sorted(str(f) for f in folder.rglob("*") if f.suffix.lower() == ".aex" and f.exists())
    if o.only:
        files = [f for f in files if any(text in f for text in o.only)]
    if not files:
        sys.exit(f"there is no .aex below {folder}")
    width, height = (int(n) for n in o.size.split("x"))
    temporary = tempfile.TemporaryDirectory(prefix="aex-check-")
    home = (o.home or pathlib.Path(temporary.name)).resolve()
    home.mkdir(parents=True, exist_ok=True)

    env = dict(os.environ, BAE_HOME=str(home / "bae"), BAE_AEX_ONLY_PLUGIN_PATH="1", BAE_AEX_RUNNER=str(runner), BAE_LANG="en",
               BAE_AEX_PLUGIN_PATH=str(folder))
    env.setdefault("RUST_LOG_STYLE", "never")
    env.setdefault("BAE_WARM_EFFECTS", "0")  # its own effects are compiled when one is used
    log = home / "bae.log"
    project = home / "check.bae"
    project.unlink(missing_ok=True)
    began = time.monotonic()
    bae = Bae(o.bae, project, env, log)
    there = bae.script("var all = [], i; for (i = 0; i < app.effects.length; i += 1) all.push([app.effects[i].matchName, app.effects[i].displayName]); j(all)")
    there = {match: name for match, name in there}
    print(f"BAE has read the plug-ins after {time.monotonic() - began:.1f} s", flush=True)
    cache = next(home.rglob("aex-plugins.json"), None)
    known = effects_of(json.loads(cache.read_text()) if cache else {}, folder)

    rows, match = [], []
    for file in files:
        row = {"file": os.path.relpath(file, folder), "effects": [], "why": []}
        for good, what in known.get(file, []):
            if not good:
                row["why"].append(short(what))
            elif what["match_name"] in there:
                row["effects"].append({"match": what["match_name"], "name": what["name"], "params": len(what["params"]), "number": len(match)})
                match.append(what["match_name"])
            else:
                row["why"].append(f"{what['name']} is not in BAE's list")
        off = [part for part in pathlib.Path(row["file"]).parts[:-1] if part.startswith("~") or (part.startswith("(") and part.endswith(")"))]
        if off:
            row["why"].append(f"switched off by the name of its folder, {off[0]}")
        elif not known.get(file):
            row["why"].append("BAE says nothing of it")
        rows.append(row)

    source = home / "picture.png"
    write_png(source, width, height, picture(width, height))
    added = bae.script(SCENE % {"match": json.dumps(match), "picture": json.dumps(str(source)), "width": width, "height": height})

    def frame(comp, number):
        """A frame, how long BAE took, and what the log has of it."""
        at = log.stat().st_size
        start = time.monotonic()
        said = bae.tool("render_frame", comp=f"/comps/{comp}", frame=number, scale=1)
        took = (time.monotonic() - start) * 1000
        with open(log, "rb") as f:
            f.seek(at)
            lines = f.read().decode(errors="replace").splitlines()
        images = [c["data"] for c in said.get("content", []) if c.get("type") == "image"]
        return (base64.b64decode(images[0]) if images else None), took, lines, said

    sheet = []
    for bits in (int(b) for b in o.bits.split(",")):
        bae.script(f"app.project.bitsPerChannel = {bits}; j(true)")
        plain = [frame("plain", n) for n in range(o.frames)]
        if not all(data for data, *_ in plain):
            sys.exit(f"BAE renders nothing at {bits} bits: {json.dumps(plain[0][3])[:2000]}")
        without = [read_png(data)[2] for data, *_ in plain]
        for row in rows:
            for effect in row["effects"]:
                why = added[effect["number"]]
                if why:
                    effect["failed"] = f"cannot be added: {short(why)}"
                    continue
                result = effect.setdefault("bits", {}).setdefault(bits, {"rendered": 0, "plugin_ms": [], "all_ms": [], "changed": 0.0})
                for n in range(o.frames):
                    data, took, lines, said = frame(f"e{effect['number']}", n)
                    told = [m.groups() for line in lines for m in [re.search(r"(INFO|WARN|ERROR) (bae_aex\w*)\S*: (.*?)(?: pid=\d+)?$", line)] if m]
                    # (What a runner alone warns of is what a plug-in asks for and does without: no fault of the frame's.)
                    notes = [text for how, who, text in told if who == "bae_aex_runner" and how != "INFO"]
                    effect.setdefault("notes", []).extend(note for note in notes if note not in effect.get("notes", []))
                    # A failure BAE makes good by itself: the frame comes, and is worth a word.
                    again = [text for how, who, text in told if how == "INFO" and "once more" in text]
                    if again:
                        effect.setdefault("failed", f"{bits} bits: {short(again[0])}")
                    fine = r"renders the frame once more|cannot use plug-in frame memory"
                    trouble = [text for how, who, text in told if how != "INFO" and who != "bae_aex_runner" and not re.search(fine, text)]
                    times = [float(m.group(1)) for line in lines for m in [re.search(r"plug-in in its runner ([\d.]+) ms", line)] if m]
                    if trouble or not data:
                        why = trouble[0] if trouble else json.dumps(said)
                        effect.setdefault("failed", f"{bits} bits: {short(why)}")
                        break
                    result["rendered"] += 1
                    result["all_ms"].append(took)
                    result["plugin_ms"] += times
                    result["changed"] = max(result["changed"], other(read_png(data)[2], without[n]))
                    if n == 0 and bits == int(o.bits.split(",")[0]):
                        sheet.append((effect["name"], data))
    bae.end()

    print(table(rows, o))
    if o.json:
        o.json.write_text(json.dumps(rows, indent=1, ensure_ascii=False))
    if o.sheet:
        contact_sheet(o.sheet, sheet)
    return 0


def other(pixels, before, step=28):
    """How much of a picture is another one, in percent, from every seventh pixel."""
    places = range(0, len(pixels), step)
    changed = sum(any(abs(pixels[i + c] - before[i + c]) > 2 for c in range(4)) for i in places)
    return 100 * changed / len(places)


def table(rows, o):
    wanted = len(o.bits.split(",")) * o.frames
    out = [f"{'file':44} {'read':>4} {'effects':>7} {'rendered':>9} {'plug-in ms':>10} {'all ms':>7} {'changed':>8}  what went wrong"]
    totals = dict(files=len(rows), read=0, effects=0, whole=0, frames=0, failed=0)
    for row in rows:
        effects = row["effects"]
        frames = sum(b["rendered"] for e in effects for b in e.get("bits", {}).values())
        plugin = [t for e in effects for b in e.get("bits", {}).values() for t in b["plugin_ms"]]
        every = [t for e in effects for b in e.get("bits", {}).values() for t in b["all_ms"]]
        changed = [b["changed"] for e in effects for b in e.get("bits", {}).values()]
        why = row["why"] + [e["failed"] for e in effects if e.get("failed")]
        totals["read"] += bool(effects)
        totals["effects"] += len(effects)
        totals["frames"] += frames
        totals["whole"] += sum(not e.get("failed") for e in effects)
        totals["failed"] += len(why)
        out.append(f"{row['file'][-44:]:44} {'yes' if effects else 'no':>4} {len(effects):7} {frames:4}/{wanted * len(effects):<4} "
                   f"{max(plugin, default=0):10.1f} {sorted(every)[len(every) // 2] if every else 0:7.0f} {max(changed, default=0):7.1f}%  {'; '.join(why)}")
    out.append("")
    out.append("{files} files, {read} read, {effects} effects, {whole} rendered every frame ({frames} frames), {failed} things went wrong".format(**totals))
    return "\n".join(out)


def contact_sheet(path, frames, across=8, width=240):
    import io
    from PIL import Image, ImageDraw
    pictures = [(name, Image.open(io.BytesIO(data)).convert("RGBA")) for name, data in frames]
    if not pictures:
        return
    height = pictures[0][1].height * width // pictures[0][1].width
    rows = -(-len(pictures) // across)
    sheet = Image.new("RGB", (across * (width + 4), rows * (height + 18)), (40, 40, 40))
    draw = ImageDraw.Draw(sheet)
    for i, (name, image) in enumerate(pictures):
        x, y = i % across * (width + 4), i // across * (height + 18)
        small = image.resize((width, height))
        sheet.paste(small, (x, y + 14), small)
        draw.text((x + 2, y + 1), name[:38], fill=(230, 230, 230))
    sheet.save(path)


if __name__ == "__main__":
    sys.exit(main())
