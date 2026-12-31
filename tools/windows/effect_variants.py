"""Every effect of BAE's in many ways, drawn twice by one bae.exe: as it ships and as the tests compile it (Windows).

    python tools/windows/effect_variants.py path/to/bae.exe out_folder [--part 1/4] [--most 60] [--minutes 20] [--only NAME ...] [--skip NAME ...]

shipped_shaders.py draws each effect with its default settings. Here each is drawn as it comes, with all its
values moved, and once with each entry of each of its menus and switches (effect_variants.jsx), as another entry is
often another way through the shader. Then what a script cannot set, through BAE's own tools: curves, Liquify's
mesh, strokes of paint, puppet pins.

A line for each effect that is not the same: how many of its pictures, and the worst of them. sheet.png in
out_folder shows the worst of each (as tested, as shipped, eight times their difference). Ends with 1 when an
effect is more than hardly visibly off, is empty in one of the two, or could not be drawn.
Not covered: what needs data of its own (depth, tracks, files, a warp mesh). Needs Pillow.
"""

import argparse
import json
import math
import os
import sys
import threading
import time

from PIL import Image, ImageChops, ImageDraw

import shipped_shaders
from shipped_shaders import KINDS, NEAR, H, W, Bae, measured

HERE = os.path.dirname(os.path.abspath(__file__))
# These draw nothing: sound, controls, and what only holds values for expressions.
SILENT = ("ADBE CM ", "ADBE Aud ", "ADBE Aud_", "ADBE Param EQ")


class Drawer(threading.Thread):
    """One of the two kinds: all the effects, one after another. `said[name]` is a list of (what, file or None, error)."""

    def __init__(self, args, names, kind):
        super().__init__()
        self.args, self.names, self.kind, self.said, self.starts = args, names, kind, {}, 0
        self.folder = os.path.join(args.out, kind)
        self.source = open(os.path.join(HERE, "effect_variants.jsx"), encoding="utf-8").read().replace("MOST = 60", f"MOST = {args.most}")

    def start_bae(self):
        self.starts += 1
        self.bae = Bae(self.args.exe, os.path.join(self.args.out, f"{self.kind}-{self.starts}.txt"), KINDS[self.kind])

    def run(self):
        end = time.time() + self.args.minutes * 60
        self.start_bae()
        for name in self.names:
            if time.time() > end:
                self.said[name] = [("all", None, "no time left")]
                continue
            folder = os.path.join(self.folder, str(self.names.index(name)))
            os.makedirs(folder, exist_ok=True)
            self.said[name] = self.effect(name, folder)
        if not self.args.only:
            for name, *way in BY_TOOLS:
                self.said[name] = [self.by_tools(name, *way)]
        self.bae.close()

    def effect(self, name, folder):
        """A script may run for 30 seconds only, so a few pictures at a time."""
        lines, first, many = [], 0, 12
        step = self.step(name, folder)
        while True:
            values = {"NAME": name, "OUT": folder.replace("\\", "/"), "AT": 0.5, "STEP": step, "FROM": first, "MANY": many}
            try:
                said = str(self.bae.script("".join(f"var {k} = {json.dumps(v)};\n" for k, v in values.items()) + self.source))
            except (SystemExit, OSError) as ended:
                self.start_bae()
                return lines + [(f"from picture {first}", None, str(ended))]
            if "stopped after" in said and many > 1:
                many = max(1, many // 4)
                continue
            if said.startswith("error"):
                return lines + [(f"from picture {first}", None, said)]
            got = [line.split("\t") for line in said.split("\n") if line]
            more = got and got[-1] == ["MORE"]
            for file, what, *error in got[:-1] if more else got:
                lines.append((what, None if error else os.path.join(folder, file), error[0] if error else ""))
            if not more:
                return lines
            first += many

    def step(self, name, folder):
        """How far values can be moved with something left to see: an empty picture is the same everywhere."""
        for step in (1, 0.3, 0.1, 0.03):
            values = {"NAME": name, "OUT": folder.replace("\\", "/"), "AT": 0.5, "STEP": step, "FROM": 1, "MANY": 1}
            try:
                said = str(self.bae.script("".join(f"var {k} = {json.dumps(v)};\n" for k, v in values.items()) + self.source))
                if said.startswith("1.png") and len(shown(os.path.join(folder, "1.png")).getcolors(W * H)) > 2:
                    return step
            except (SystemExit, OSError):
                self.start_bae()
        return 1

    def by_tools(self, name, effect, *calls):
        def call(tool, arguments):
            answer = self.bae.call("tools/call", {"name": tool, "arguments": arguments})
            text = answer["content"][0]["text"]
            if answer.get("isError"):
                raise ValueError(text[:200])
            return json.loads(text)

        comp, path = "t" + "".join(c for c in name if c.isalpha()), os.path.join(self.folder, name.replace(" ", "_") + ".png")
        materials = self.source[:self.source.index("function draw(")]
        try:
            call("script_run", {"source": materials + "1"})
            made = call("script_run", {"source": materials + f"""var c = app.project.items.addComp("{comp}", W, H, 1, 2, 25), l = c.layers.add(picture);
{f"l.property('ADBE Effect Parade').addProperty({json.dumps(effect)});" if effect else ""} 1"""})["changed"]
            places = {"EFFECT": next((p for p in made if "/effects/" in p), None), "LAYER": next(p for p in made if p.count("/") == 4 and "/layers/" in p)}
            for tool, arguments in calls:
                call(tool, {k: places.get(v, v) if isinstance(v, str) else v for k, v in arguments.items()})
            said = self.bae.script(f"""var c; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name === "{comp}") c = app.project.item(i);
c.saveFrameToPng(0.5, new File({json.dumps(path)})); 1""")
            return ("as set", None, said) if str(said).startswith("error") else ("as set", path, "")
        except (ValueError, KeyError, StopIteration) as error:
            return "as set", None, repr(error)


def numbers(attribute, values):
    return "attr_set", {"path": "EFFECT", "attr": attribute, "value": {"type": "float_list", "value": [float(v) for v in values]}}


def curve(channel, *points):
    return [v for x, y in points for v in (channel, x, y)]


def stroke(**more):
    wave = [[20 + i * 6, 60 + 30 * math.sin(i * 0.5)] for i in range(21)]
    return "paint_add_stroke", {"layer": "LAYER", "points": wave, "time": 0, "color": [1.0, 0.4, 0.1, 1.0], "diameter": 18.0, **more}


def pin(rest, at, **more):
    return "puppet_add_pin", {"layer": "LAYER", "rest": rest, "at": at, **more}


MESH = [22, 17, 8, 0, 0] + [v for y in range(17) for x in range(22) for v in (9 * math.sin(y * 0.7), 7 * math.cos(x * 0.5))]
CURVES, LIQUIFY = "ADBE CurvesCustom", "ADBE LIQUIFY"
BY_TOOLS = [
    ("curves RGB", CURVES, numbers("param:0001", curve(0, (0, 0.1), (0.3, 0.15), (0.7, 0.9), (1, 1)))),
    ("curves of each channel", CURVES, numbers("param:0001", curve(1, (0, 0), (0.4, 0.7), (1, 1)) + curve(2, (0, 0.3), (1, 0.6)) + curve(3, (0, 1), (0.5, 0.2), (1, 0)))),
    ("curves alpha", CURVES, numbers("param:0001", curve(4, (0, 0), (1, 0.4)))),
    ("curves with sixteen points", CURVES, numbers("param:0001", curve(0, *((i / 15, 0.5 + 0.5 * math.sin(i * 1.7)) for i in range(16))))),
    ("curves by pencil", CURVES, numbers("param:0001", [v for c in range(5) for i in range(256) for v in (5 + c, i / 255, (i / 255) ** (0.5 + c * 0.4 if c < 4 else 1))])),
    ("liquify", LIQUIFY, numbers("param:0014", MESH)),
    ("paint brush", None, stroke()),
    ("paint soft brush", None, stroke(hardness=20.0, opacity=60.0)),
    ("paint flat brush", None, stroke(roundness=30.0, angle=40.0, spacing=80.0)),
    ("paint eraser", None, stroke(tool="eraser", erase="layer_and_paint")),
    ("paint clone", None, stroke(tool="clone", clone_offset=[30.0, 20.0])),
    ("puppet", None, pin([25.0, 60.0], [25.0, 60.0]), pin([80.0, 60.0], [80.0, 35.0]), pin([135.0, 60.0], [130.0, 85.0])),
    ("puppet with starch and overlap", None, pin([25.0, 60.0], [25.0, 60.0]), pin([135.0, 60.0], [60.0, 40.0]),
     pin([80.0, 60.0], [80.0, 60.0], pin_type="starch"), pin([110.0, 60.0], [110.0, 60.0], pin_type="overlap")),
]


def shown(path):
    """The picture as it is seen: what is see-through has no colour."""
    with Image.open(path) as image:
        image = image.convert("RGBA")
    alpha, seen = image.getchannel("A"), Image.new("RGBA", image.size)
    seen.paste(image, (0, 0), alpha)
    seen.putalpha(alpha)
    return seen


def compare(tested, shipped):
    """Per effect: (name, pictures that differ, pictures, worst mean, worst peak, what, the two pictures, empty in, whether somebody sees it); and what was not drawn."""
    off, failed, pictures = [], [], 0
    for name, ways in tested.items():
        # By the number of the picture: two menus of an effect may have the same name.
        def key(what, file):
            return os.path.basename(file) if file else what

        others, worst, worst_seen, count, empty, seen = {key(what, file): (file, error) for what, file, error in shipped.get(name, [])}, None, False, 0, set(), False
        for what, file, error in ways:
            other, other_error = others.get(key(what, file), (None, "not there"))
            if not file or not other:
                failed.append(f"{name}, {what}: tested: {error or 'drawn'} | shipped: {other_error or 'drawn'}")
                continue
            pictures += 1
            pair = shown(file), shown(other)
            difference = ImageChops.difference(*pair)
            peak, mean, _, visible = measured(difference)
            if peak <= NEAR:
                continue
            count += 1
            nothing = [kind for kind, image in zip(KINDS, pair) if not image.getchannel("A").getbbox()]
            if len(nothing) == 1:
                empty.add(nothing[0])
            seen = seen or visible or len(nothing) == 1
            # (One that somebody sees before one that is only further off on the average.)
            if not worst or (visible, mean) > (worst_seen, worst[0]):
                worst_seen = visible
                worst = mean, peak, what, pair
        if worst:
            off.append((name, count, len(ways), *worst, sorted(empty), seen))
    return sorted(off, key=lambda o: (-o[-1], -o[3])), failed, pictures


def sheet(off, path):
    wide, high = 3 * 163 + 11, 136
    image = Image.new("RGB", (3 * wide, (len(off) + 2) // 3 * high), (70, 70, 70))
    words = ImageDraw.Draw(image)
    for i, (name, _, _, mean, _, what, pair, *_) in enumerate(off):
        x, y = i % 3 * wide, i // 3 * high
        for k, one in enumerate(pair):
            image.paste(one, (x + k * 163, y), one)
        image.paste(ImageChops.difference(*pair).convert("RGB").point(lambda v: min(255, v * 8)), (x + 326, y))
        words.text((x + 2, y + 122), f"{name}{': ' + what[:40] if what else ''}  mean {mean:.2f}", fill=(255, 255, 255))
    image.save(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("exe")
    parser.add_argument("out")
    parser.add_argument("--part", default="1/1", help="2/4: the second of four parts, to share the work")
    parser.add_argument("--most", type=int, default=60, help="how many pictures of one effect at most")
    parser.add_argument("--minutes", type=float, default=20, help="no further effect is begun after this")
    parser.add_argument("--only", nargs="*", help="effects by the names scripts use")
    parser.add_argument("--skip", nargs="*", default=[], help="effects not to draw, such as those a computer without a graphics card is too slow for")
    args = parser.parse_args()
    args.exe, args.out = os.path.abspath(args.exe), os.path.abspath(args.out)
    os.makedirs(args.out, exist_ok=True)
    shipped_shaders.HOME, shipped_shaders.MORE = os.path.join(args.out, "home"), ["--safe-mode"]
    names, began = args.only, time.time()
    if not names:
        bae = Bae(args.exe, os.path.join(args.out, "names.txt"), "0")
        names = bae.script('var o = []; for (var i = 0; i < app.effects.length; i++) o.push(app.effects[i].matchName); o.join("\\n");').split("\n")
        bae.close()
        names = [n for n in names if not n.startswith(SILENT) and not n.endswith(" Control")]
        for name in args.skip:
            print("not looked at:", name if name in names else f"{name} (there is no such effect)")
        names = [n for n in names if n not in args.skip]
    nth, of = map(int, args.part.split("/"))
    drawers = [Drawer(args, sorted(set(names))[nth - 1::of], kind) for kind in KINDS]
    for drawer in drawers:
        drawer.start()
    for drawer in drawers:
        drawer.join()
    off, failed, pictures = compare(*(drawer.said for drawer in drawers))
    seen = [o for o in off if o[-1]]
    print(f"{len(drawers[0].said)} effects, {pictures} pictures in {time.time() - began:.0f} s: {len(seen)} not the same, {len(off) - len(seen)} hardly, {len(failed)} not drawn")
    for name, count, of, mean, peak, what, _, empty, visible in off:
        print(f"  {name}: {count} of {of} pictures, worst '{what}': up to {peak}, mean {mean:.2f}" + (f", EMPTY: {', '.join(empty)}" if empty else "") + ("" if visible else " (nobody sees that)"))
    for line in failed:
        print("  not drawn:", line)
    if off:
        sheet(off[:90], os.path.join(args.out, "sheet.png"))
    print("RESULT", "NOT ok" if seen or failed else "ok")
    return 1 if seen or failed else 0


if __name__ == "__main__":
    sys.exit(main())
