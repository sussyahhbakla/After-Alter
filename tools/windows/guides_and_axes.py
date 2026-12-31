"""Guides, the axes of a variable font, a script's panel and files from the Explorer, in BAE's real window (Windows).

    python tools/windows/guides_and_axes.py path/to/bae.exe out_folder project.aep

A guide is right-clicked: its place and color are set in the dialog, it is dragged, kept as a template (a
name Windows keeps for a device is refused) and put into a comp of another size. Bahnschrift, which comes
with Windows, is made bolder with its slider, and with an axis of a text animator, whose number is typed in
the Timeline, stops where the font does, is taken back, and is in the .aep. A script's panel hears how large it is when it is made wider.
A picture is dragged from the Explorer over a folder of the Project panel, which lights up, and into it.
Takes the keyboard and the pointer: only for a computer nobody uses.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time

from bae_window import Bae, Results, until, write
from press_keys import Panels
from use_mouse import FIND, PROJECT, RIGHT, TIMELINE, VIEWER, Mouse, U, press

PANEL = """(function (host) {
  var w = host instanceof Panel ? host : new Window("palette", "Sizes", undefined, {resizeable: true});
  w.orientation = "column"; w.alignChildren = ["fill", "top"];
  var wide = w.add("button", undefined, "As wide as the panel"), said = w.add("statictext", undefined, "heard nothing"), n = 0;
  w.onResizing = w.onResize = function () { n++; this.layout.resize(); said.text = "size " + n + ": " + this.size; };
  w.layout.layout(true); w.layout.resize();
})(this);"""


def result(d, script):
    answer = d.script(script)
    try:
        return json.loads(answer)["output"]["result"]
    except (ValueError, KeyError, TypeError):
        return answer[:300]


def comp_named(name):
    return f'var g; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "{name}") g = app.project.item(i); '


def guides(d, comp="MOUSE"):
    """Its guides as the script has them, and the colors beside them."""
    said = result(d, comp_named(comp) + 'var o = []; for (var k = 0; k < g.guides.length; k++) o.push((g.guides[k].orientationType == 1 ? "v" : "h") + Math.round(g.guides[k].position * 100) / 100); o.join(" ")')
    kept = d.bae.tool("prim_get", path=f"/comps/{comp}")
    colors = re.search(r'"guide_colors".*?"value":\s*(\[[^\]]*\])', kept, re.S)
    return said, [round(v, 2) for v in json.loads(colors[1])] if colors else []


def color_at(x, y):
    """The strongest color within three pixels: a guide is one pixel wide."""
    from PIL import ImageGrab

    seen = ImageGrab.grab((int(x) - 3, int(y), int(x) + 4, int(y) + 1)).convert("RGB")
    return max(seen.getdata(), key=lambda p: max(p) - min(p))


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, project = (os.path.abspath(a) for a in sys.argv[1:4])
    os.makedirs(os.path.join(out, "drop"), exist_ok=True)
    from PIL import Image

    picture = os.path.join(out, "picture.png")
    Image.new("RGB", (120, 90), (255, 140, 0)).save(picture)
    Image.new("RGB", (64, 64), (0, 200, 200)).save(os.path.join(out, "drop", "dropped.png"))
    panels = os.path.join(os.path.dirname(exe), "Scripts", "ScriptUI Panels")
    os.makedirs(panels, exist_ok=True)
    with open(os.path.join(panels, "Sizes.jsx"), "w", encoding="utf-8") as file:
        file.write(PANEL)
    results = Results()
    bae = Bae(exe, out, {"previews.cache_frames_when_idle": False})
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    d = Mouse(bae, picture)
    print("comps:", d.open(project))
    bae.front()
    d.scene()
    until(lambda: d.rects("“Blue” · Duration Bar$"), 30, "layer in the Timeline")
    d.ready()
    d.pace()
    # Each by itself: one that fails says so, and the next is tried.
    for part in (of_guides, of_templates, of_axes, of_an_animated_axis, of_a_panel, from_the_explorer):
        try:
            part(d, results)
        except (AssertionError, RuntimeError) as error:
            results.add(False, f"{part.__name__} came to its end: {error}")
            print("the window names:", [n[0] for n in d.panels.read()][:150], flush=True)
        bae.shot(part.__name__)
        for _ in range(3):
            press("Esc")
            time.sleep(0.4)
    os.remove(os.path.join(panels, "Sizes.jsx"))
    results.end(bae)


def beside(d, near, pattern):
    """The middle of what is called so, the nearest to what is called `near`: one dialog lies over the other, both have an OK."""
    left, top, right, bottom = d.rects(near)[-1]
    found = d.rects(pattern)
    assert found, f"no {pattern} beside {near}"
    print("beside", near, (left, top, right, bottom), pattern, found, flush=True)
    a, b, c, e = min(found, key=lambda r: abs(r[0] + r[2] - left - right) + abs(r[1] + r[3] - top - bottom))
    return (a + c) / 2, (b + e) / 2


def menu_of_guide(d, x, y):
    d.hand.click(d.comp(x, y), "right")
    found = until(lambda: d.rects(r"^Edit Position\.\.\."), 8, None)
    assert found, "no menu of the guide"
    return next(n[0] for n in d.panels.read() if n[0].startswith("Edit Position..."))


def edit(d, x, y):
    menu_of_guide(d, x, y)
    d.hand.click(d.middle(r"^Edit Position\.\.\."))
    assert until(lambda: d.rects("^Edit Guide$"), 8, None), "no dialog"
    d.settle()


def of_guides(d, results):
    d.script(comp_named("MOUSE") + "g.addGuide(1, 100); g.addGuide(0, 200); 1")
    d.settle()
    named = menu_of_guide(d, 100, 270)
    results.add("(100.00)" in named and bool(d.rects("^Remove Guide$")), f"a guide's right-click menu: {named}, Remove Guide")
    d.bae.shot("menu of a guide")
    press("Esc")
    d.settle()
    edit(d, 100, 270)
    d.bae.shot("dialog of a guide")
    press("Ctrl+A")
    write("150")
    press("Enter")
    d.settle()
    if d.rects("^Edit Guide$"):
        d.hand.click(d.middle("^OK$"))
        d.settle()
    results.add(guides(d)[0].split() == ["v150", "h200"], f"150 typed, there it is: {guides(d)}")
    edit(d, 150, 270)
    d.hand.click(d.middle("^Guide Color$"))
    d.settle()
    d.hand.click(beside(d, "^Hex Color$", "^Hex Color$"))
    time.sleep(0.4)
    press("Ctrl+A")
    write("FF4000")
    press("Enter")
    d.settle()
    d.bae.shot("color of a guide")
    if d.rects("^Hex Color$"):
        d.hand.click(beside(d, "^Hex Color$", "^OK$"))
        d.settle()
    if d.rects("^Edit Guide$"):
        d.hand.click(beside(d, "^Edit Guide$", "^OK$"))
        d.settle()
    places, colors = guides(d)
    results.add(colors == [1, 150, 1, 0.25, 0], f"the color is kept: {colors}")
    d.hand.put(960, 60)
    d.settle()
    x, y = d.comp(150, 270)
    # (Without a graphics card a picture takes seconds.)
    orange = lambda seen: seen[0] > 200 and 30 < seen[1] < 110 and seen[2] < 60
    until(lambda: orange(color_at(x, y)), 20, None)
    seen = color_at(x, y)
    results.add(orange(seen), f"and seen: {seen}")
    d.hand.drag(d.comp(150, 270), d.comp(220, 270))
    d.settle()
    places, colors = guides(d)
    moved = float(places.split()[0][1:])
    results.add(abs(moved - 220) < 3 and colors[2:] == [1, 0.25, 0], f"dragged, with its color: {places} {colors}")
    press("Ctrl+Z")
    d.settle()
    results.add(guides(d)[0].split() == ["v150", "h200"], f"one Ctrl+Z takes it back: {guides(d)}")


def submenu(d, x, y):
    menu_of_guide(d, x, y)
    d.hand.go(d.middle("^Guide Templates"))
    assert until(lambda: d.rects("^Save Guides as Template"), 8, None), "no templates in the menu"
    d.settle()


def of_templates(d, results):
    folder = os.path.join(d.bae.home, "config", "guide-templates")
    submenu(d, 150, 270)
    d.hand.click(d.middle("^Save Guides as Template"))
    d.settle()
    press("Ctrl+A")
    write("nul")
    press("Enter")
    d.settle()
    results.add(not os.path.isdir(folder) and bool(d.rects("^Name")), "“nul” is no name for a template: it still asks")
    d.bae.shot("a name that is refused")
    d.hand.click(d.middle("^Name"))
    time.sleep(0.4)
    press("Ctrl+A")
    write("片头 thirds")
    press("Enter")
    d.settle()
    kept = os.listdir(folder) if os.path.isdir(folder) else []
    results.add(kept == ["片头 thirds.guides"], f"kept as a file: {kept}")
    d.script('app.project.items.addComp("LARGE", 800, 600, 1, 4, 25).openInViewer(); 1')
    d.settle()
    d.hand.click(d.middle("^Choose grid and guide options$", VIEWER))
    d.settle()
    d.hand.go(d.middle("^Guide Templates"))
    until(lambda: d.rects("^片头 thirds$"), 8, "the template in the menu")
    d.bae.shot("templates in the bar")
    d.hand.click(d.middle("^片头 thirds$"))
    d.settle()
    results.add(guides(d, "LARGE")[0].split() == ["v300", "h400"], f"in a comp twice as large at the same place: {guides(d, 'LARGE')}")
    d.ready()


def of_axes(d, results):
    font = FIND.split("\n")[0] + ' var t = c.layer("Words").property("ADBE Text Properties").property("ADBE Text Document");'
    said = result(d, font + ' var v = t.value; v.font = "Bahnschrift"; v.fontSize = 48; t.setValue(v); t.value.font')
    results.add("Bahnschrift" in said, f"the font is {said}")
    d.ready('c.layer("Words").selected = true')
    d.hand.click(d.middle("^Variable Font$", RIGHT))
    assert until(lambda: d.rects("^Weight$"), 8, None), "no axes"
    d.settle()
    d.bae.shot("axes")
    before = result(d, font + " t.value.font")
    # (The line of the slider is the lowest of what is called so.)
    left, top, right, bottom = max(d.rects("^Weight$"), key=lambda r: r[2] - r[0])
    middle = (top + bottom) / 2
    d.hand.drag((left + (right - left) * 0.25, middle), (left + (right - left) * 0.9, middle))
    d.settle()
    after = result(d, font + " t.value.font")
    weight = re.search(r"_([\d.]+)wght", after)
    results.add(bool(weight) and float(weight[1]) > 500, f"the slider dragged: {before} is {after}")
    results.add(bool(d.rects("^Weight$")), "the axes stay open")
    d.bae.shot("axes dragged")
    press("Ctrl+Z")
    d.settle()
    results.add(result(d, font + " t.value.font") == before, "one Ctrl+Z takes it back")


def of_an_animated_axis(d, results):
    """Animate Text > Variable Font Axes > Weight: the number is the axis' own, as in After Effects 26."""
    of = FIND.split("\n")[0] + (
        ' var T = c.layer("Words").property("ADBE Text Properties"), A = T.property("ADBE Text Animators"),'
        ' P = A.numProperties ? A.property(A.numProperties).property("ADBE Text Animator Properties").property("ADBE Text VF Axis 1") : null;'
    )
    d.ready('c.layer("Words").selected = true')
    d.menu("Animation", "Animate Text", "Variable Font Axes", "Weight")
    said = result(d, of + ' P ? [P.value, P.minValue, P.maxValue].join(" ") : "no axis"')
    results.add(said == "400 300 700", f"added from the menu: {said}")
    row = "Font Axis Weight$"
    # (The layer stays closed: the search of the Timeline opens it as far as what it finds.)
    d.hand.click(d.middle("^Search$", TIMELINE))
    d.settle()
    write("Font Axis")
    found = until(lambda: d.rects(row, TIMELINE), 8, None)
    if not found:
        print("the Timeline names:", [n[0] for n in d.panels.read() if TIMELINE[1] <= n[2]][:80], flush=True)
    assert found, "no row of the axis in the Timeline"
    d.bae.shot("axis in the timeline")

    def number():
        left, top, right, bottom = d.rects(row, TIMELINE)[0]
        y, high = (top + bottom) / 2, 24 * d.bae.scale()
        first, _, last, _ = d.part((262, 735, 540, 1035))
        beside = [n for n in d.panels.read() if n[2] <= y <= n[4] and n[4] - n[2] < high and first <= n[1] < last]
        print("beside the axis:", beside, flush=True)
        assert beside, "no number of the axis"
        return (beside[-1][1] + beside[-1][3]) / 2, y

    for typed, is_now in (("650", "650"), ("1200", "700"), ("10", "300")):
        d.hand.click(number())
        d.settle()
        press("Ctrl+A")
        write(typed)
        press("Enter")
        d.settle()
        said = result(d, of + " P.value")
        results.add(str(said) == is_now, f"typed {typed}: {said}")
    d.bae.shot("axis typed")
    press("Ctrl+Z")
    d.settle()
    results.add(str(result(d, of + " P.value")) == "700", "one Ctrl+Z takes the last number back")
    file = os.path.join(d.bae.out, "axis.aep").replace("\\", "/")
    d.script(f'app.project.save(new File("{file}")); 1')
    said = until(lambda: os.path.exists(file) and open(file, "rb").read().count(b"ADBE Text VF Axis 1"), 10, 0)
    results.add(bool(said), f"in the .aep {said} times")
    d.hand.click(d.middle("^Search$", TIMELINE))
    press("Ctrl+A")
    press("Delete")


def of_a_panel(d, results):
    d.menu("Window", "Sizes.jsx")
    until(lambda: d.rects("^As wide as the panel$"), 20, "the script's panel")
    d.settle()

    def seen():
        left, _, right, _ = d.rect("^As wide as the panel$")
        return right - left, next((n[0] for n in d.panels.read() if n[0].startswith(("size ", "heard "))), None)

    first = seen()
    results.add(str(first[1]).startswith("size "), f"it was told its size: {first}")
    left, top, right, bottom = d.rect("^As wide as the panel$")
    edges = [r for r in d.rects("^Resize") if r[3] - r[1] > 100 and r[2] <= left + 12]
    assert edges, "no edge beside the panel"
    edge = max(edges, key=lambda r: r[2])
    x, y = (edge[0] + edge[2]) / 2, (edge[1] + edge[3]) / 2
    d.hand.drag((x, y), (x - 200, y))
    d.settle()
    now = seen()
    results.add(150 < now[0] - first[0] < 230 and now[1] != first[1], f"200 wider, so is its button: {now}")


def from_the_explorer(d, results):
    from PIL import ImageGrab

    d.ready()
    subprocess.Popen(["explorer.exe", os.path.join(d.folder, "drop")])
    explorer = until(lambda: U.FindWindowW("CabinetWClass", None), 30, "window of the Explorer")
    U.MoveWindow(explorer, 1100, 100, 780, 420, True)
    U.SetWindowPos(explorer, -1, 0, 0, 0, 0, 3)
    time.sleep(2)
    file = until(lambda: [r for r in Panels(explorer).read() if r[0].startswith("dropped")], 20, "file in the Explorer")[-1]
    row = d.rect("^Folder$", PROJECT)
    part = [int(v) for v in d.part(PROJECT)]

    def lit():
        """What shines in the panel: the colors of what is only there while a file is over it."""
        return ImageGrab.grab(tuple(part)).convert("RGB")

    try:
        d.hand.go(((file[1] + file[3]) / 2, (file[2] + file[4]) / 2))
        before = lit()
        d.hand.press()
        time.sleep(0.4)
        d.hand.go((900, 560), 12)
        d.hand.go((part[0] + 120, part[3] - 60), 12)
        until(lambda: blue(lit(), before), 25, None)
        d.bae.shot("over the empty part")
        empty = blue(lit(), before)
        d.hand.go((row[0] + 40, (row[1] + row[3]) / 2), 12)
        until(lambda: (lambda b: b and b[3] - b[1] < 60)(blue(lit(), before)), 25, None)
        d.bae.shot("over the folder")
        folder = blue(lit(), before)
        d.hand.release()
        time.sleep(2)
    finally:
        d.hand.release()
        U.PostMessageW(explorer, 0x10, 0, 0)
        time.sleep(1)
    high = row[3] - row[1]
    results.add(empty and empty[3] - empty[1] > 5 * high, f"over the empty part the whole panel is framed: {empty}")
    results.add(folder and folder[3] - folder[1] < 2 * high, f"over the folder its row alone: {folder}, the row is {[round(v - part[k % 2]) for k, v in enumerate(row)]}")
    said = until(lambda: re.search(r"item dropped\S* in \w+", d.project()), 20, None)
    results.add(bool(said) and said[0].endswith("in Folder"), f"let go there: {said and said[0]}")


def blue(now, before):
    """Where the frame of a drop is: what is blue now and was not."""
    w, a, b = now.size[0], now.tobytes(), before.tobytes()
    there = [i for i in range(0, len(a), 3) if a[i:i + 3] != b[i:i + 3] and a[i + 2] > 180 and a[i] < 110]
    if not there:
        return None
    xs, ys = [i // 3 % w for i in there], [i // 3 // w for i in there]
    return min(xs), min(ys), max(xs) + 1, max(ys) + 1


if __name__ == "__main__":
    main()
