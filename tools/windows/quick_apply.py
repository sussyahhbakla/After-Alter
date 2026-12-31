"""Edit > Quick Apply and its console beside the pointer, in BAE's window (Windows).

    python tools/windows/quick_apply.py path/to/bae.exe out_folder project.aep

BAE in Chinese: Ctrl+Enter or Ctrl+Space, some letters, Enter, and what became of the layers; an
effect on a number key, and one from the menu of the right button, which is the system's; frames
kept with the camera, one above the other in the gallery, and one of them copied. How the keys go
(where the focus is, pressed fast, with a Chinese input method): quick_apply_keys.py.
See bae_window.py: only for a computer nobody uses. Prints a RESULT
line for each case and ends with 1 where one is not as it should be. Screenshots go to the folder.
"""

import ctypes
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import CTRL, ENTER, ESC, HOME_NEW_PROJECT, PLACES, Bae, Results, click, key, press, until  # noqa: E402
from press_keys import Panels  # noqa: E402

ALT, DOWN, SPACE, SHIFT = 0x12, 0x28, 0x20, 0x10
NAME = "快速搜索"
SCENE = """
var c = app.project.items.addComp("片头", 1920, 1080, 1, 8, 25);
var bg = c.layers.addSolid([0.05, 0.07, 0.12], "背景", 1920, 1080, 1);
function dot(name, x, y, size, colour) {
  var l = c.layers.addShape(); l.name = name;
  var g = l.property("Contents").addProperty("ADBE Vector Group").property("Contents");
  g.addProperty("ADBE Vector Shape - Ellipse").property("Size").setValue([size, size]);
  g.addProperty("ADBE Vector Graphic - Fill").property("Color").setValue(colour);
  l.property("Transform").property("Position").setValue([x, y]);
}
dot("圆 1", 620, 520, 420, [0.16, 0.45, 0.95]);
dot("圆 2", 1240, 600, 300, [0.98, 0.55, 0.2]);
var t = c.layers.addText("快速应用"); t.name = "标题";
c.openInViewer(); c.time = 1; "made";
"""
FIND = """var c = null; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "片头") c = app.project.item(i);
"""
SELECT = FIND + """for (var i = 1; i <= c.numLayers; i++) c.layer(i).selected = %s; c.selectedLayers.length + "";"""
LOOK = FIND + """var o = [];
for (var i = 1; i <= c.numLayers; i++) { var l = c.layer(i), p = l.property("ADBE Effect Parade"), e = [];
  for (var k = 1; p && k <= p.numProperties; k++) e.push(p.property(k).matchName);
  o.push(l.name + "|" + (l.adjustmentLayer ? 1 : 0) + "|" + e.join(",")); }
"LAYERS[" + o.join(";") + "]";"""
BLUR, GLOW = "ADBE Gaussian Blur 2", "ADBE Glo2"
CIRCLES = "c.layer(i).name.indexOf('圆') == 0"


class Quick:
    def __init__(self, exe, out, **settings):
        self.results = Results()
        settings = {"appearance.language": "zh-CN", **settings}
        self.bae = Bae(os.path.abspath(exe), out, settings, "info,bae_ui_motion=debug")
        until(self.bae.endpoint, 60, "endpoint")
        time.sleep(6)
        self.bae.front()
        click(*self.bae.at_points(HOME_NEW_PROJECT))
        time.sleep(6)
        print(self.bae.tool("script_run", source=SCENE)[:200])
        until(self.bae.comps, 60, "comp in the project")
        self.bae.prepared()
        self.panels = Panels(self.bae.window)
        self.focus()

    def focus(self):
        click(*self.bae.at(PLACES["the timeline"]))

    def script(self, source):
        return self.bae.tool("script_run", source=source)

    def select(self, which):
        got = self.script(SELECT % which)
        time.sleep(1)
        return got

    def layers(self):
        """`[name, whether it is an adjustment layer, its effects]` of each layer, from the top."""
        said = self.script(LOOK)
        rows = said.partition("LAYERS[")[2].partition("]")[0]
        if not rows:
            return [[said, 0, []]]
        rows = [row.split("|") for row in rows.split(";")]
        return [[name, int(adjustment), [e for e in effects.split(",") if e]] for name, adjustment, effects in rows]

    def shown(self):
        return [n[0] for n in self.panels.read()]

    def open(self, *keys):
        press(*(keys or (CTRL, ENTER)))
        return bool(until(lambda: NAME in self.shown(), 40, None))

    def click_on(self, name, shift=False, right=False):
        """Clicks on what is called `name`, or begins so; whether it is there."""
        there = lambda: next((n for n in self.panels.read() if n[0].startswith(name)), None)
        found = until(there, 40, None)
        if found:
            _, left, top, end, bottom = found
            if shift:
                key(SHIFT)
            click((left + end) / 2, (top + bottom) / 2, right=right)
            if shift:
                key(SHIFT, True)
            time.sleep(1)
        return bool(found)

    def closed(self):
        return bool(until(lambda: NAME not in self.shown(), 40, None))

    def became(self, good, seconds=40):
        """The layers once they are as they should be, or after `seconds`."""
        until(lambda: good(self.layers()), seconds, None)
        return self.layers()

    def used(self, name, selected, type_it, keys, good, tell=None, by=(CTRL, ENTER), focus=None):
        """Opens it with `selected` layers (after `focus`), types, presses `keys`: the layers have to
        become `good`, and one Ctrl+Z has to take that back."""
        self.select(selected)
        if focus:
            focus()
        before = self.layers()
        if not self.open(*by):
            self.bae.shot(name + "_not_open")
            return self.results.add(False, f"{name} | the keys opened nothing")
        type_it()
        time.sleep(2)
        seen = self.shown()
        self.bae.shot(name)
        press(*keys)
        after = self.became(good)
        gone = self.closed()
        self.bae.shot(name + "_after")
        back = self.undone(before)
        fine = good(after) and gone and back and (tell is None or tell in seen)
        self.results.add(fine, f"{name} | layers: {after} | closed: {gone} | one undo takes it back: {back}")

    def undone(self, before):
        """One Ctrl+Z: whether the layers are as they were `before` (they are, for what comes next)."""
        press(CTRL, ord("Z"))
        back = self.became(lambda now: now == before) == before
        if not back:
            self.script("app.executeCommand(16);")
        return back


def letters(text):
    for c in text:
        press(ord(c.upper()))
        time.sleep(0.05)


def both(layers):
    """The blur is on the two circles, and nothing else has happened."""
    has = {name: effects for name, _, effects in layers}
    return len(layers) == 4 and all(has.get(n) == [BLUR] for n in ("圆 1", "圆 2"))


def main():
    exe, out = sys.argv[1:3]
    quick = Quick(exe, os.path.abspath(out))
    bae, results, used = quick.bae, quick.results, quick.used
    bae.shot("project")

    used("initials", CIRCLES, lambda: letters("gsmh"), (ENTER,), both, "高斯模糊")
    used("english", CIRCLES, lambda: letters("gaussian"), (ENTER,), both, "高斯模糊")
    used("ctrl_space", CIRCLES, lambda: letters("gsmh"), (ENTER,), both, "高斯模糊", (CTRL, SPACE))
    used("mistyped", CIRCLES, lambda: letters("gaosimehu"), (ENTER,), both, "高斯模糊")
    top = lambda name, adjustment, effect, count: lambda layers: (
        len(layers) == count and any(n == name and a == adjustment and e == [effect] for n, a, e in layers))
    used("nothing_selected", "false", lambda: letters("fg"), (ENTER,), top("发光", 0, GLOW, 5), "发光")
    used("new_solid", CIRCLES, lambda: letters("gsmh"), (CTRL, ENTER), top("高斯模糊", 0, BLUR, 5))
    used("adjustment", CIRCLES, lambda: letters("gsmh"), (CTRL, ALT, ENTER), top("高斯模糊 调整", 1, BLUR, 5))

    # The keys go down the list, Esc changes nothing.
    quick.select(CIRCLES)
    before = quick.layers()
    results.add(quick.open(CTRL, SPACE), "Ctrl+Space opens the console")
    bae.shot("empty")
    letters("mh")
    time.sleep(2)
    for _ in range(3):
        press(DOWN)
    time.sleep(2)
    bae.shot("down")
    press(ESC)
    results.add(quick.closed() and quick.layers() == before, "Esc closes it and nothing changed")
    # A command: a dialog of BAE's comes.
    quick.open()
    letters("xjcs")
    time.sleep(2)
    bae.shot("command")
    press(ENTER)
    there = until(lambda: "纯色设置" in quick.shown(), 40, None)
    bae.shot("command_after")
    results.add(bool(there), "xjcs and Enter open the settings of a new solid")
    press(ESC)
    time.sleep(2)

    # A number key: the settings behind the gear, the first number, what goes on it.
    quick.select(CIRCLES)
    before = quick.layers()
    quick.open(CTRL, SPACE)
    fine = quick.click_on("设置")
    time.sleep(2)
    bae.shot("settings")
    fine = fine and quick.click_on("数字键 1")
    letters("gsmh")
    time.sleep(2)
    bae.shot("settings_number")
    press(ENTER)
    time.sleep(1)
    bae.shot("settings_after")
    press(ENTER)
    time.sleep(1)
    fine = fine and quick.open(CTRL, SPACE)
    bae.shot("numbers")
    press(ord("1"))
    after = quick.became(both)
    press(CTRL, ord("Z"))
    back = quick.became(lambda now: now == before)
    results.add(fine and both(after) and back == before, f"number | layers: {after} | one undo takes it back: {back == before}")

    # The menu of what was found is the system's. (Whether its title can be chosen with the arrows
    # is for the system to say: the line after it, or the one after that.)
    def kept():
        try:
            with open(os.path.join(bae.home, "state", "quick-apply.json"), encoding="utf-8") as file:
                settings = json.load(file).get("settings", {})
        except (OSError, ValueError):
            return [], 0
        names = [f["item"]["name"] for f in settings.get("favorites", [])]
        return names, sum(s is not None for s in settings.get("shortcuts", []))

    quick.select(CIRCLES)
    quick.open(CTRL, SPACE)
    letters("faguang")
    time.sleep(2)
    before = kept()
    fine = quick.click_on("发光", right=True)
    menu = until(lambda: ctypes.windll.user32.FindWindowW("#32768", None), 20, None)
    time.sleep(1)
    bae.shot("menu")
    for keys in ((DOWN,), (DOWN,), (ENTER,)):
        press(*keys)
        time.sleep(0.5)
    until(lambda: kept() != before, 20, None)
    bae.shot("menu_after")
    results.add(fine and bool(menu) and kept() != before, f"menu | the system's: {bool(menu)} | favorites and numbers {before} -> {kept()}")
    press(ESC)
    results.add(quick.closed(), "menu | Esc closes the console after it")

    # Two frames kept with the camera; the gallery shows the last one, and with Shift both.
    for at in (1, 3):
        quick.script(FIND + f"c.time = {at}; 'at';")
        quick.open(CTRL, SPACE)
        results.add(quick.click_on("截图到图库"), f"camera | at {at} s")
        time.sleep(4)
        press(ESC)
        quick.closed()
    quick.open(CTRL, SPACE)
    quick.click_on("截图图库")
    # (In the list and, the chosen ones, large beside it.)
    pictures = lambda: [n for n in quick.panels.read() if "片头_20" in n[0]]
    kept = until(pictures, 90, None) or []
    time.sleep(3)
    bae.shot("gallery")
    names = {n[0] for n in kept}
    results.add(len(names) == 2 and len(kept) == 3, f"gallery | {len(names)} frames are there, {len(kept) - len(names)} large")
    if len(names) == 2:
        lower = min(kept, key=lambda n: (n[1], -n[2]))[0]
        quick.click_on(lower, shift=True)
        large = until(lambda: len(pictures()) == 4, 20, None)
        bae.shot("gallery_both")
        results.add(bool(large), "gallery | with Shift both are large")
        quick.click_on(lower)
    press(CTRL, ord("C"))
    time.sleep(2)
    user = ctypes.windll.user32
    kinds = [user.RegisterClipboardFormatW("PNG"), 8]
    results.add(all(user.IsClipboardFormatAvailable(k) for k in kinds), "gallery | Ctrl+C copies the picture")
    press(ESC)
    time.sleep(1)
    quick.focus()

    results.end(bae)


if __name__ == "__main__":
    main()
