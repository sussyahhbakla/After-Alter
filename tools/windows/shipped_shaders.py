"""Every effect of BAE's drawn twice by one bae.exe: with its shaders as they ship and as the tests compile them (Windows).

    python tools/windows/shipped_shaders.py path/to/bae.exe out_folder [--at 0.5] [--part 1/4] [--only NAME ...]
    python tools/windows/shipped_shaders.py path/to/bae.exe out_folder --scenes scenes.jsx
    python tools/windows/shipped_shaders.py path/to/bae out_folder --own --than path/to/the/last/bae [--scenes scenes.jsx]

Windows' shader compiler (FXC) optimizes what is shipped. Tests, compiled with debug assertions, tell it not
to, so a shader it breaks while optimizing is right in every test and wrong in the package: CC Particle World
drew nothing in 0.2.6 and 0.2.7. WGPU_DEBUG=1 asks a package for the other kind.

Each effect goes onto one small picture with its default settings, without a window. A line for each that is
not the same: how far the furthest channel is off (of 255), the mean, how many pixels, and which of the two is
empty (as the picture without the effect does not count: an effect that draws nothing may be right).
With --scenes the comps a script makes are drawn instead, each under its own name (blending modes, layer
styles, lights). Ends with 1 where somebody would see that one is not the same (`measured`), or one could not be drawn. The pictures of those stay in out_folder.
sheet.png there shows them side by side, with eight times their difference.
With --than another BAE draws the same (the last version, before a new one goes out; on a Mac, too): what is not the
same is listed for somebody to look at, whether it is meant or wrong. Then only what could not be drawn ends with 1.
Needs Pillow. On a Mac tested and shipped shaders are the same.
"""

import argparse
import json
import os
import subprocess
import sys
import threading
import time

from PIL import Image, ImageChops

W, H = 160, 120
KINDS = {"tested": "1", "shipped": "0"}
# How far a channel may be off: the optimizer adds and multiplies in another order.
NEAR = 2
# BAE's settings and plug-ins of its own for this: nothing of the user's is read or changed.
HOME = ""
# What else BAE is started with.
MORE = []


class Bae:
    """BAE without a window, asked by scripts."""

    def __init__(self, exe, log, debug, home=None):
        env = {**os.environ, "BAE_HOME": home or HOME, "WGPU_DEBUG": debug}
        self.process = subprocess.Popen([exe, *MORE, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=open(log, "wb"),
                                        text=True, encoding="utf-8", env=env)
        self.count = 0
        self.call("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                 "clientInfo": {"name": "shipped-shaders", "version": "1"}})
        self.send({"method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def call(self, method, params):
        self.count += 1
        self.send({"id": self.count, "method": method, "params": params})
        for line in self.process.stdout:
            answer = json.loads(line)
            if answer.get("id") == self.count:
                return answer.get("result") or answer
        raise SystemExit(f"BAE ended with {self.process.wait()}")

    def script(self, source):
        text = self.call("tools/call", {"name": "script_run", "arguments": {"source": source}})["content"][0]["text"]
        try:
            said = json.loads(text)["output"]
        except (ValueError, KeyError):
            return "error: " + text[:200]
        return "error: " + said["error"] if said.get("error") else said.get("result")

    def close(self):
        self.process.stdin.close()
        self.process.wait(60)


def market(exe, home):
    """Installs the effects of the market that come with the package."""
    def plugin(*words):
        ran = subprocess.run([exe, "plugin", *words, "--json"], capture_output=True, text=True, encoding="utf-8", env={**os.environ, "BAE_HOME": home})
        return json.loads(ran.stdout or "null"), ran.stderr
    found, said = plugin("search")
    found = found if isinstance(found, list) else (found or {}).get("plugins", [])
    ids = [p["id"] for p in found if p.get("kind") == "effect" or p.get("category") == "effect"]
    for one in ids:
        got, said = plugin("install", one)
        if got is None:
            print(f"{one} of the market is not installed: {said.strip()[-200:]}")
    print(len(ids), "effects of the market")


def picture(path):
    """All the colours, a pattern with edges, and nothing at the sides."""
    image = Image.new("RGBA", (W, H))
    inside = lambda x, y: 12 <= x < W - 12 and 12 <= y < H - 12
    image.putdata([(x * 255 // (W - 1), y * 255 // (H - 1), (x // 20 + y // 20) % 2 * 200, 255 * inside(x, y))
                   for y in range(H) for x in range(W)])
    image.save(path)


def measured(difference):
    """How far a difference of two pictures goes, in the channel that is furthest off: the peak, the mean, the share of
    pixels that are off, and whether somebody would see it. Single points at the edge of a fractal nobody sees, and the
    optimizer moves them; a broken shader is off by a whole thing: on the average, or far off in many places."""
    furthest = None
    for channel in difference.split():
        furthest = ImageChops.lighter(furthest, channel) if furthest else channel
    counts, pixels = furthest.histogram(), difference.width * difference.height
    mean = sum(value * count for value, count in enumerate(counts)) / pixels
    far = sum(counts[32:]) / pixels
    return furthest.getextrema()[1], mean, sum(counts[NEAR + 1:]) / pixels, mean > 1 or far > 0.005


def drawn(path, seconds=60):
    """The picture at `path` once all of it is there."""
    end = time.time() + seconds
    while time.time() < end:
        try:
            with Image.open(path) as image:
                return image.convert("RGBA")
        except OSError:
            time.sleep(0.05)
    return None


EFFECTS = "var o = []; for (var i = 0; i < app.effects.length; i++) o.push(app.effects[i].matchName); o.join(String.fromCharCode(10));"
SCENES = "\n;var o = [], p = app.project; for (var i = 1; i <= p.numItems; i++) if (p.item(i) instanceof CompItem) o.push(p.item(i).name); o.join(String.fromCharCode(10));"


def names_of(exe, home, log, scenes):
    """The effects it has, or the comps the script makes in it."""
    bae = Bae(exe, log, "0", home)
    said = bae.script(scenes + SCENES if scenes else EFFECTS)
    bae.close()
    if said.startswith("error"):
        raise SystemExit(said)
    return set(said.splitlines())


def draw(exe, home, debug, out, kind, source, names, at, scenes, said):
    folder = os.path.join(out, kind)
    os.makedirs(folder, exist_ok=True)
    bae = Bae(exe, os.path.join(out, kind + ".txt"), debug, home)
    if scenes:
        made = bae.script(scenes + "\n;1")
    else:
        made = bae.script(f"app.project.importFile(new ImportOptions(new File({json.dumps(source)}))).name = 'picture'; 1")
    if str(made).startswith("error"):
        print(kind, made)
    for i, name in enumerate(names):
        path = os.path.join(folder, f"{i}.png")
        if os.path.exists(path):
            os.remove(path)
        to = f"c.saveFrameToPng({at}, new File({json.dumps(path)}));"
        if scenes:
            said[kind, name] = bae.script(f"""var c; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i) instanceof CompItem && app.project.item(i).name == {json.dumps(name)}) c = app.project.item(i);
{to} "drawn";""")
        else:
            said[kind, name] = bae.script(f"""var it; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "picture") it = app.project.item(i);
var c = app.project.items.addComp("effect", {W}, {H}, 1, 2, 25), l = c.layers.add(it);
l.property("ADBE Effect Parade").addProperty({json.dumps(name)}); {to} c.remove(); "drawn";""")
        if said[kind, name] == "drawn":
            said[kind, name] = drawn(path) or "error: no picture"
    bae.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("exe")
    parser.add_argument("out")
    parser.add_argument("--at", type=float, default=0.5, help="the time in the comp, in seconds")
    parser.add_argument("--part", default="1/1", help="2/4: the second of four parts, to share the work")
    parser.add_argument("--scenes", help="a script that makes the comps to draw, instead of the effects")
    parser.add_argument("--own", action="store_true", help="only what is in bae.exe, where After Effects has plug-ins too")
    parser.add_argument("--in-turn", action="store_true", help="one BAE at a time, on a computer others use")
    parser.add_argument("--only", nargs="*", help="effects by the names scripts use")
    parser.add_argument("--than", help="another BAE, the last version: the two are compared, not the two kinds of shaders")
    args = parser.parse_args()
    exe, out = os.path.abspath(args.exe), os.path.abspath(args.out)
    os.makedirs(out, exist_ok=True)
    global HOME
    if args.own:
        MORE.append("--safe-mode")
    HOME = os.path.join(out, "home")
    os.makedirs(HOME, exist_ok=True)
    source, began = os.path.join(out, "picture.png"), time.time()
    picture(source)
    names, scenes = args.only, args.scenes and open(args.scenes, encoding="utf-8").read()
    # What is drawn, and by whom: the program, its folder for settings, WGPU_DEBUG.
    if args.than:
        both = {"before": (os.path.abspath(args.than), os.path.join(out, "home of the last"), "0"), "now": (exe, HOME, "0")}
    else:
        both = {kind: (exe, HOME, debug) for kind, debug in KINDS.items()}
    for program, home in sorted({(program, home) for program, home, _ in both.values()}):
        os.makedirs(home, exist_ok=True)
        if not scenes and not args.own:
            market(program, home)
    if not names:
        has = {kind: names_of(program, home, os.path.join(out, "names.txt"), scenes) for kind, (program, home, _) in both.items() if args.than or kind == "shipped"}
        names = set.intersection(*has.values())
        for kind, more in has.items():
            if more - names:
                print(f"only {kind}:", ", ".join(sorted(more - names)))
    nth, of = map(int, args.part.split("/"))
    names = sorted(set(names))[nth - 1::of]
    said = {}
    threads = [threading.Thread(target=draw, args=(*who, out, kind, source, names, args.at, scenes, said)) for kind, who in both.items()]
    for thread in threads:
        thread.start()
        if args.in_turn:
            thread.join()
    for thread in threads:
        thread.join()
    off, failed, what, (one, other) = [], [], "comps" if scenes else "effects", both
    for i, name in enumerate(names):
        pair = [said.get((kind, name), "error: BAE had ended") for kind in both]
        if any(isinstance(picture, str) for picture in pair):
            failed.append((name, *(p if isinstance(p, str) else "drawn" for p in pair)))
            continue
        most, mean, share, visible = measured(ImageChops.difference(*pair))
        if most > NEAR:
            empty = [kind for kind, image in zip(both, pair) if not image.getchannel("A").getbbox() or not image.convert("RGB").getbbox()]
            off.append((name, most, mean, share, empty, pair, visible or bool(empty)))
            for kind, image in zip(both, pair):
                image.save(os.path.join(out, f"{i}-{kind}.png"))
    off.sort(key=lambda o: (-o[-1], -o[2]))
    seen = sum(o[-1] for o in off)
    print(f"{len(names)} {what} at {args.at} s in {time.time() - began:.0f} s: {seen} not the same, {len(off) - seen} hardly, {len(failed)} not drawn")
    for name, most, mean, share, empty, _, visible in off:
        print(f"  {name}: up to {most}, mean {mean:.2f}, {share:.2%} of the pixels" + (f", EMPTY: {', '.join(empty)}" if empty else "") + ("" if visible else " (nobody sees that)"))
    for name, *how in failed:
        print(f"  {name}: {one}: {how[0]} | {other}: {how[1]}")
    if off:
        from effect_variants import sheet
        sheet([(name, 1, 1, mean, most, "", pair) for name, most, mean, _, _, pair, _ in off[:120]], os.path.join(out, "sheet.png"))
    if args.than:
        print("RESULT", "NOT ok: not drawn" if failed else f"look at {seen}: meant, or wrong?" if seen else "ok, the same")
        return 1 if failed else 0
    print("RESULT", "NOT ok" if seen or failed else "ok")
    return 1 if seen or failed else 0


if __name__ == "__main__":
    sys.exit(main())
