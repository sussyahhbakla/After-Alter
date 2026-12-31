"""Windows, menus and floating panels over docked extension panels, in the real BAE on a Mac.

    python3 tools/mac/docked_panel.py path/to/BAE.app out_folder [--restored]

What tools/windows/docked_panel.py does on Windows, as far as a script gets on a Mac: one extension panel is docked on
the left, one on the right, then the left one in the middle, where dialogs come. While a window is open a page misses
what lies over it and nothing else, and no click reaches it; afterwards it is as it was, takes a click and what is
typed. Needs Pillow. Takes the keyboard and the pointer, and quits BAE: only for a computer nobody uses.
"""

import argparse
import glob
import json
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "windows"))
from extension_pages import FIELD, changed, make, reaches_past  # noqa: E402

SIDE = 260
COLORS = {"green": (0, 255, 0), "blue": (0, 0, 255), "red": (255, 0, 0)}
KEYS = {"a": 0, "q": 12, "v": 9, "w": 13, "n": 45, "o": 31, ",": 43, "esc": 53}
EVENTS = """
ObjC.import("CoreGraphics");
function mouse(kind, x, y, button) { $.CGEventPost(0, $.CGEventCreateMouseEvent(null, kind, {x: x, y: y}, button || 0)); delay(0.05); }
function key(code, flags) { for (const down of [true, false]) { const e = $.CGEventCreateKeyboardEvent(null, code, down); $.CGEventSetFlags(e, flags || 0); $.CGEventPost(0, e); delay(0.05); } }
"""


def until(there, seconds, every=0.4):
    end = time.time() + seconds
    while time.time() < end:
        found = there()
        if found:
            return found
        time.sleep(every)
    return None


def osa(text, language="JavaScript"):
    done = subprocess.run(["osascript", "-l", language, "-e", text], capture_output=True, text=True)
    if done.returncode:
        print("osascript:", done.stderr.strip()[:300], flush=True)
    return done.stdout.strip()


def ours():
    """What is sent goes to whatever is in front: that has to be the BAE of this test, or it ends here."""
    front = osa('ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier')
    assert front == str(ours.pid), f"the program in front is {front}, not BAE ({ours.pid}): nothing was sent"


def click(x, y, right=False):
    ours()
    down, up, button = (3, 4, 1) if right else (1, 2, 0)
    osa(EVENTS + f"mouse(5, {x}, {y}); mouse({down}, {x}, {y}, {button}); mouse({up}, {x}, {y}, {button});")
    time.sleep(0.4)


def key(name, command=False):
    ours()
    osa(EVENTS + f"key({KEYS[name]}, {0x100000 if command else 0});")
    time.sleep(0.4)


def menu(*path):
    """Clicks through the menu bar, which is the system's here: whole names, of the BAE of this test (another may be open),
    and never in the first menu, Apple's, where Log Out and Shut Down are."""
    ours()
    assert path[0] != "Apple", path
    item = f'menu item "{path[-1]}"'
    for name in reversed(path[1:-1]):
        item += f' of menu 1 of menu item "{name}"'
    return osa(f'tell application "System Events" to tell (first process whose unix id is {ours.pid}) to click {item} of menu 1 of menu bar item "{path[0]}" of menu bar 1', "AppleScript")


def leave():
    """Asks the BAE of this test to quit, by its number: no menu is looked through for it."""
    osa(f'ObjC.import("AppKit"); $.NSRunningApplication.runningApplicationWithProcessIdentifier({ours.pid}).terminate')


def frames(node):
    """The panel groups of a layout."""
    if "frame" in node:
        return [node["frame"]]
    return [f for child in node["split"]["children"] for f in frames(child)]


class Test:
    def __init__(self, app, out, restored):
        from PIL import Image

        self.image, self.out, self.shots, self.failed, self.table = Image, out, 0, 0, []
        self.pages, self.plain = {}, None
        home = os.path.join(out, "home")
        shutil.rmtree(home, ignore_errors=True)
        os.makedirs(os.path.join(home, "config"))
        self.folder = make(home, COLORS, FIELD, SIDE)
        with open(os.path.join(home, "config", "preferences.json"), "w") as file:
            json.dump({"kind": "bae-preferences", "version": 1, "data": {"startup_repair.enable_home_screen": False}}, file)
        subprocess.run(["defaults", "write", "com.adobe.CSXS.12", "PlayerDebugMode", "1"], check=True)
        self.app, self.home, self.restored = app, home, restored
        self.start()

    def start(self):
        log = open(os.path.join(self.out, "bae.txt"), "ab")
        program = os.path.join(self.app, "Contents", "MacOS", "bae")
        # A home of its own: the system asks nobody about the user's folders.
        own = os.path.join(self.home, "user")
        os.makedirs(os.path.join(own, "Documents"), exist_ok=True)
        self.bae = subprocess.Popen([program, "--log", "info"], stdout=log, stderr=log, env={**os.environ, "HOME": own, "BAE_HOME": self.home})
        ours.pid = self.bae.pid
        self.width, self.height = [int(v) for v in osa('ObjC.import("AppKit"); const f = $.NSScreen.mainScreen.frame.size; f.width + " " + f.height').split()]
        time.sleep(25)
        size = (int(self.width * 0.9), int(self.height * 0.8)) if self.restored else (self.width, self.height - 30)
        osa(f'tell application "System Events" to tell (first process whose unix id is {ours.pid})\nset frontmost to true\nset position of window 1 to {{0, 30}}\nset size of window 1 to {{{size[0]}, {size[1]}}}\nend tell', "AppleScript")
        self.size = size
        time.sleep(4)

    def grab(self):
        """The screen in points: a pixel for each."""
        path = os.path.join(self.out, "now.png")
        subprocess.run(["screencapture", "-x", path], check=True)
        picture = self.image.open(path).convert("RGB")
        return picture if picture.width == self.width else picture.resize((self.width, self.height), self.image.NEAREST)

    def shot(self, name):
        self.shots += 1
        self.grab().save(os.path.join(self.out, f"{self.shots:02}_{name}.png"))

    def page(self, name):
        """Where the page is, and how many pixels are near its colour (the system changes colours for the display).
        A button of the window or an icon in the Dock can be as green: only what is as long as the page counts."""
        from PIL import ImageChops

        picture = self.grab()
        r, g, b = [c.point(lambda v, w=w: 255 if abs(v - w) < 90 else 0) for c, w in zip(picture.split(), COLORS[name])]
        both = ImageChops.multiply(ImageChops.multiply(r, g), b)

        def ends(line):
            line = list(line.getdata())
            there = [i for i, v in enumerate(line) if v > max(line) * 0.3]
            return there[0], there[-1] + 1

        count = both.histogram()[255]
        if not count:
            return None, 0
        left, right = ends(both.resize((both.width, 1), self.image.BOX))
        top, bottom = ends(both.crop((left, 0, right, both.height)).resize((1, both.height), self.image.BOX))
        return (left, top, right, bottom), count

    def said(self, name):
        with open(os.path.join(self.folder, name + ".txt"), encoding="utf-8") as file:
            count, _, typed = file.read().partition("|")
        return int(count or 0), typed

    def add(self, good, text):
        self.failed += not good
        print("RESULT", "ok " if good else "BAD", text, flush=True)

    def open_page(self, name):
        menu("Window", "Extensions", f"Cover {name}")
        assert until(lambda: self.page(name)[1] > 1000, 60), f"the {name} page is not there"

    def layout(self):
        """The file with the workspaces, what is in it, and the layout on screen."""
        for file in glob.glob(os.path.join(self.home, "**", "workspaces.json"), recursive=True):
            with open(file, encoding="utf-8") as text:
                saved = json.load(text)
            state = saved.get("data", saved)
            return file, saved, state["current"].get(state.get("active"), {})
        return None, None, {}

    def dock(self, side):
        """BAE again, with the pages docked: the layout it saved, changed. (Dragging a floating window by its tab
        moves the system's window here, whatever is under the pointer.)"""
        # (It saves the layout when it quits.)
        leave()
        try:
            self.bae.wait(40)
        except subprocess.TimeoutExpired:
            self.shot("does not quit")
            raise AssertionError("BAE does not quit") from None
        file, saved, layout = self.layout()
        if not self.pages:
            # As they were opened: the blue one, then the green one.
            floating = layout.get("floating", [])
            assert len(floating) == 2, f"both pages are not in the layout: {json.dumps(layout)[:400]}"
            self.pages = {n: f["root"]["frame"]["tabs"][0] for n, f in zip(("blue", "green"), floating)}
            self.plain = layout["root"]
        frame = lambda n, i: {"frame": {"id": i, "tabs": [self.pages[n]], "active": 0}}  # noqa: E731
        root = json.loads(json.dumps(self.plain))
        beside = [root, frame("blue", 9002)]
        if side == "at the side":
            beside.insert(0, frame("green", 9001))
        else:
            viewer = max(frames(root), key=lambda f: ("comp" in " ".join(f["tabs"]).lower(), len(f["tabs"])))
            viewer["tabs"].append(self.pages["green"])
            viewer["active"] = len(viewer["tabs"]) - 1
        sizes = [900 if part is root else 260 for part in beside]
        layout["root"], layout["floating"] = {"split": {"axis": "Row", "children": beside, "sizes": sizes}}, []
        with open(file, "w", encoding="utf-8") as text:
            json.dump(saved, text)
        self.start()
        for name in self.pages:
            assert until(lambda n=name: self.page(n)[1] > 1000, 90), f"the {name} page is not there again"
        time.sleep(3)

    def one(self, side, name, opens, closes, at):
        click(at["green"][0] + 60, at["green"][1] + 32)
        before, row = self.grab(), {"side": side, "window": name}
        opens()
        time.sleep(3)
        now = self.grab()
        self.shot(f"{side} {name}")
        everything = (0, 30, self.width, self.height)
        spots = []
        if changed(before, now, everything)[1] < 2000:
            self.add(False, f"{side}, {name}: it did not open")
            return
        good = True
        for page, box in at.items():
            hole, count, whole = changed(before, now, box)
            of = (hole[2] - hole[0]) * (hole[3] - hole[1]) if hole else 0
            if hole:
                # On the window that is over the page, and on what is left of the page beside it.
                left, top, right, bottom = (n + box[i % 2] + 2 for i, n in enumerate(hole))
                spots.append((left + 30, top + 12))
                corners = [(x, y) for x in (box[0] + 8, box[2] - 8) for y in (box[1] + 60, box[3] - 8)]
                spots += [(x, y) for x, y in corners if not (left <= x < right and top <= y < bottom)][:1]
            fine = count == 0 or count >= of * 0.85 and (
                # (The system's window darkens all of BAE's.)
                count < whole * 0.98 or "system" in name or reaches_past(before, now, box, (0, 30, *self.size[:1], 30 + self.size[1])))
            row[page] = "untouched" if not count else f"{100 * count / whole:.0f} % covered" + ("" if fine else ", MORE than what is over it")
            good &= fine
        if name == "Composition Settings" and spots:
            # (The others close or do something where they are clicked.)
            pressed = {page: self.said(page)[0] for page in at}
            for spot in spots:
                click(*spot)
            row["clicks"] = "its own" if pressed == {page: self.said(page)[0] for page in at} else "THE PAGE'S, too"
            good &= row["clicks"] == "its own"
        closes()
        back = until(lambda: all(changed(before, self.grab(), b)[1] == 0 for b in at.values()), 12)
        row["back"] = "yes" if back else "NO"
        good &= bool(back)
        typed = len(self.said("green")[1])
        key("q")
        time.sleep(0.6)
        row["keys"] = "the page" if len(self.said("green")[1]) > typed else "BAE"
        if row["keys"] == "BAE":
            key("v")
        for page, box in at.items():
            was = self.said(page)
            click(box[0] + 60, box[1] + 32)
            key("a")
            answered = until(lambda p=page, w=was: self.said(p)[0] == w[0] + 1 and len(self.said(p)[1]) == len(w[1]) + 1, 6)
            row[page + " takes"] = "yes" if answered else f"NO: {was} then {self.said(page)}"
            good &= bool(answered)
        self.table.append(row)
        self.add(good, f"{side}, {name}: " + ", ".join(f"{k} {v}" for k, v in row.items() if k not in ("side", "window")))


def main():
    a = argparse.ArgumentParser()
    a.add_argument("app")
    a.add_argument("out")
    a.add_argument("--restored", action="store_true")
    a = a.parse_args()
    out = os.path.abspath(a.out)
    os.makedirs(out, exist_ok=True)
    test = Test(os.path.abspath(a.app), out, a.restored)
    try:
        test.shot("started")
        test.open_page("blue")
        test.open_page("green")
        esc = lambda: key("esc")  # noqa: E731
        for side in ("at the side", "in the middle"):
            test.dock(side)
            at = {page: test.page(page)[0] for page in ("green", "blue")}
            print(side, at, flush=True)
            test.shot(side)
            green = at["green"]
            # Its tab: in the middle another one is before it.
            tab = 40 if side == "at the side" else 210
            for name, opens, closes in (
                ("Preferences", lambda: menu("BAE", "Settings", "Startup & Repair..."), esc),
                ("About", lambda: menu("BAE", "About BAE..."), esc),
                ("Composition Settings", lambda: key("n", True), esc),
                ("Plug-in Market", lambda: menu("Window", "Plug-in Market..."), lambda: key("w", True)),
                ("Panel menu", lambda: click(green[0] + tab + 46, green[1] - 14), esc),
                ("Context menu", lambda: click(green[0] + tab, green[1] - 14, True), esc),
                ("Open file (system)", lambda: key("o", True), esc),
            ):
                test.one(side, name, opens, closes, at)
    except AssertionError as error:
        test.add(False, str(error))
        test.shot("where it ended")
    finally:
        test.bae.kill()
    for row in test.table:
        print("TABLE", "Mac", "restored" if a.restored else "whole screen", *(row.get(k, "") for k in ("side", "window", "green", "blue", "clicks", "back", "keys", "green takes", "blue takes")), sep=" | ")
    print("RESULT failed:", test.failed)
    sys.exit(1 if test.failed else 0)


if __name__ == "__main__":
    main()
