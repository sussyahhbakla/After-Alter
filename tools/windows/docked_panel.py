"""Windows, menus and floating panels over docked extension panels, one after the other (Windows).

    python tools/windows/docked_panel.py path/to/bae.exe out_folder [project.aep] [--scale 150] [--restored] [--from CEP folder] [--only word]

Two extension panels are docked, one on the left and one on the right, then the left one in the middle, where dialogs
come. Each window of BAE's (and the system's for choosing a file) is opened as a person does and closed again: while it
is there a panel's page misses exactly what lies over it, and nothing where nothing does; afterwards it is as it was,
takes a click and takes what is typed. (Up to 0.2.6 a page was gone for as long as any dialog was open.) Ends with a
table. See bae_window.py: only for a computer nobody uses. `--scale` changes the display's scale and puts it back.
"""

import argparse
import os
import re
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import covered_panel as cover  # noqa: E402
from bae_window import HOME_NEW_PROJECT, C, U, W, Bae, Results, click, until  # noqa: E402
from change_scale import scale  # noqa: E402
from extension_pages import FIELD, changed, make, reaches_past  # noqa: E402
from panel_checks import unsigned  # noqa: E402
from press_keys import press  # noqa: E402
from use_mouse import Mouse  # noqa: E402

COLORS = {"green": (0, 255, 0), "blue": (0, 0, 255), "red": (255, 0, 0)}
COMP = """var c = app.project.items.addComp("New", 640, 360, 1, 5, 30); c.layers.addSolid([0.3, 0.3, 0.3], "Solid", 300, 200, 1); c.openInViewer(); c.name;"""


class Pages:
    """The docked pages: where they are, and what each has heard."""

    def __init__(self, folder, scale):
        self.folder, self.scale, self.at = folder, scale, {}

    def find(self, name):
        box, count = cover.Screen().of(name)
        assert box and count > 1000, f"the {name} page is not there"
        self.at[name] = box

    def said(self, name):
        with open(os.path.join(self.folder, name + ".txt"), encoding="utf-8") as file:
            count, _, typed = file.read().partition("|")
        return int(count or 0), typed

    def inside(self, name, x, y):
        left, top, _, _ = self.at[name]
        return left + x * self.scale, top + y * self.scale


def grab():
    from PIL import ImageGrab

    return ImageGrab.grab().convert("RGB")


def still(least=1.5, seconds=12, apart=0.8):
    """Waits until the screen has stopped changing. (BAE cannot be asked while a window of the system's is open.)
    Without a graphics card its picture is seconds behind the pages, which the system moves at once."""
    time.sleep(least)
    before, end = grab(), time.time() + seconds
    while time.time() < end:
        time.sleep(apart)
        now = grab()
        if not changed(before, now, (0, 0, now.size[0], now.size[1] - 60))[1]:
            return now
        before = now
    return before


def gone(before, there, now):
    """Whether what came from `before` to `there` is not on the screen any more: half of its pixels are others again. (Not
    whether all is as it was: a click leaves its traces, such as the outline of the active panel.)"""
    from PIL import ImageChops

    def other(a, b):
        return ImageChops.difference(a, b).convert("L").point(lambda v: 255 if v else 0)

    came = other(before, there)
    left = ImageChops.multiply(came, other(there, now))
    return left.histogram()[255] >= 0.5 * came.histogram()[255]


def keyboard_window():
    """The actual keyboard target of the foreground thread, including WebView2 children."""
    class ThreadInfo(C.Structure):
        _fields_ = [("size", W.DWORD), ("flags", W.DWORD)] + [
            (key, W.HWND) for key in ("active", "focus", "capture", "menu", "move", "caret")
        ] + [("bounds", W.RECT)]

    info = ThreadInfo()
    info.size = C.sizeof(info)
    if not U.GetGUIThreadInfo(0, C.byref(info)):
        raise C.WinError()
    return info.focus


def own_windows(bae):
    """The windows of BAE's besides its main one."""
    found = []

    def each(window, _):
        pid, r = W.DWORD(), W.RECT()
        U.GetWindowThreadProcessId(window, C.byref(pid))
        U.GetWindowRect(window, C.byref(r))
        if pid.value == bae.process.pid and window != bae.window and U.IsWindowVisible(window) and r.right - r.left > 300:
            found.append(window)
        return True

    U.EnumWindows(C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)(each), 0)
    return found


def openers(mouse, bae):
    """What opens each window, by the mouse, and what closes it."""
    esc = lambda: press("Esc")  # noqa: E731
    scale_ = bae.scale()

    def menu(*path):
        """(One that did not come up is asked for once more.)"""
        try:
            mouse.menu(*path)
        except AssertionError:
            press("Esc Esc Esc")
            still()
            mouse.menu(*path)

    def right_click():
        mouse.hand.click(bae.at((0.25, 0.94)), button="right")

    def tab_menu():
        mouse.hand.click(tab(mouse, "green"), button="right")

    def preferences():
        try:
            menu("Edit", "Preferences", "Appearance")
        except AssertionError:
            # (By its key: of a menu in a menu the check loses its way at 150 %.)
            press("Esc Esc Esc")
            click(*bae.at((0.25, 0.94)))
            press("Ctrl+Alt+;")

    def panel_menu():
        mouse.hand.click(mouse.middle(r"^Cover green · Panel Menu$"))

    def dropdown():
        mouse.hand.click(mouse.middle("^Default · |^Workspace Menu"))

    def floats():
        menu("Window", "Extensions", "Cover red")
        until(lambda: cover.Screen().of("red")[1] > 1000, 40, None)

    def unfloats():
        left, top, right, _ = cover.Screen().of("red")[0]
        mouse.hand.click((right - 14 * scale_, top - 41 * scale_))

    def market_closes():
        # A window of its own, but where there is no graphics card BAE draws it into its main one.
        for window in own_windows(bae):
            U.PostMessageW(window, 0x0010, 0, 0)
        close = mouse.rects("^Plug-in Market.*Close$")
        if close:
            mouse.hand.click(((close[0][0] + close[0][2]) / 2, (close[0][1] + close[0][3]) / 2))

    return [
        ("Preferences", preferences, esc),
        ("About", lambda: menu("Help", "About BAE"), esc),
        ("Composition Settings", lambda: menu("Composition", "New Composition"), esc),
        ("Plug-in Market", lambda: menu("Window", "Plug-in Market"), market_closes),
        ("Context menu elsewhere", right_click, esc),
        ("Context menu of its tab", tab_menu, esc),
        ("Panel menu", panel_menu, esc),
        ("Workspace menu", dropdown, esc),
        ("Floating panel", floats, unfloats),
        ("Open file (system)", lambda: menu("File", "Open Project"), esc),
    ]


def one(results, mouse, bae, pages, side, window, table):
    name, opens, closes = window
    docked = [n for n in ("green", "blue") if n in pages.at]
    if any(cover.Screen().of(n)[0] is None for n in docked):
        bae.shot(f"{side} {name} no page")
        results.add(False, f"{side}, {name}: a page is not there before it")
        return
    # What is typed is the page's to begin with.
    click(*pages.inside("green", 60, 32))
    # (Without a graphics card BAE's picture still shows for seconds which panel was the active one before that click.)
    before = still(0.5)
    row = {"side": side, "window": name}
    try:
        opens()
    except (AssertionError, ValueError) as error:
        results.add(False, f"{side}, {name}: it did not open: {error}")
        press("Esc Esc Esc")
        still()
        return
    now = still()
    bae.shot(f"{side} {name}")
    seen = until(lambda: changed(before, grab(), (0, 0, *before.size))[1] > 2000, 10, None)
    if not seen:
        results.add(False, f"{side}, {name}: it did not open")
        return
    # (The page makes room at once, and without a graphics card the menu itself can be a picture later.)
    now = still(0)
    good = True
    for page in docked:
        at, count, whole = changed(before, now, pages.at[page])
        hole = (at[2] - at[0]) * (at[3] - at[1]) if at else 0
        # A window is a rectangle: the page misses all of one, or nothing. All of the page is missing only
        # under a window that reaches past it on every side.
        is_whole = count == 0 or count >= hole * 0.9 and (count < whole * 0.98 or reaches_past(before, now, pages.at[page]))
        good &= is_whole
        row[page] = "untouched" if count == 0 else f"{100 * count / whole:.0f} % covered" + ("" if is_whole else ", MORE than what is over it")
    # A drawn dialog or menu needs the main window to take Esc, even if the
    # last click before opening it was in a page docked from a native float.
    if name not in ("Plug-in Market", "Floating panel", "Open file (system)"):
        focus = keyboard_window()
        row["focus"] = "main" if focus == bae.window else f"{focus}, expected {bae.window}"
        good &= focus == bae.window
    closes()
    still()
    # (The keys may still be the page's, which was clicked last: then nothing closes it. Without a graphics card
    # BAE's picture can be behind: it gets ten seconds.)
    if not until(lambda: gone(before, now, grab()), 10, None):
        row["closes"], good = "NOT by the keyboard", False
        bae.shot(f"{side} {name} not closed")
        # (What it was judged by.)
        last = grab()
        for what, picture in (("before it", before), ("with it", now), ("at last", last)):
            picture.save(os.path.join(bae.out, f"{side} {name}, {what}.png"))
        print("not closed:", changed(before, now, (0, 0, *before.size)), "came,", changed(now, last, (0, 0, *before.size)), "went since; judged now:", gone(before, now, last), flush=True)
        button = mouse.rects("^Cancel$") or mouse.rects("^Close Window$")
        if button:
            mouse.hand.click(((button[0][0] + button[0][2]) / 2, (button[0][1] + button[0][3]) / 2))
        still()
    back = until(lambda: all(changed(before, grab(), pages.at[p])[1] == 0 for p in docked), 12, None)
    if not back:
        bae.shot(f"{side} {name} closed")
    row["back"] = "yes" if back else "NO"
    good &= bool(back)
    # Without a click: whose are the keys now?
    typed = pages.said("green")[1]
    press("Q")
    time.sleep(1)
    row["keys"] = "the page" if len(pages.said("green")[1]) > len(typed) else "BAE"
    if row["keys"] == "BAE":
        press("V")  # (Q is a tool.)
    for page in docked:
        was = pages.said(page)
        click(*pages.inside(page, 60, 32))
        time.sleep(0.5)
        press("A")
        answered = until(lambda p=page, w=was: pages.said(p)[0] == w[0] + 1 and len(pages.said(p)[1]) == len(w[1]) + 1, 8, None)
        row[page + " takes"] = "yes" if answered else f"NO: {was} then {pages.said(page)}"
        good &= bool(answered)
    table.append(row)
    results.add(good, f"{side}, {name}: " + ", ".join(f"{k} {v}" for k, v in row.items() if k not in ("side", "window")))


def tab(mouse, page):
    """The middle of a panel's tab: the smallest thing that has its name."""
    found = mouse.rects(f"^Cover {page}$")
    assert found, f"the {page} panel has no tab"
    left, top, right, bottom = min(found, key=lambda r: (r[2] - r[0]) * (r[3] - r[1]))
    return (left + right) / 2, (top + bottom) / 2


def dock(mouse, bae, page, where):
    """Drags the panel by its tab into the middle of another one."""
    was = cover.Screen().of(page)[0]
    mouse.hand.drag(tab(mouse, page), bae.at(where), hold=1.0)
    still(6, 30, 1.5)
    bae.shot(f"{page} docked")
    now = cover.Screen().of(page)[0]
    assert now and now != was, f"the {page} panel did not move: {was}, {now}"


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    a = argparse.ArgumentParser()
    a.add_argument("exe")
    a.add_argument("out")
    a.add_argument("project", nargs="?")
    a.add_argument("--scale", type=int)
    a.add_argument("--restored", action="store_true")
    a.add_argument("--only", default="")
    a.add_argument("--times", type=int, default=1)
    a = a.parse_args()
    results, out = Results(), os.path.abspath(a.out)
    kept = os.path.join(out, "home")
    shutil.rmtree(kept, ignore_errors=True)
    os.makedirs(os.path.join(kept, "config"))
    cover.COLORS = COLORS
    folder, before = make(kept, COLORS, FIELD, cover.SIDE), unsigned("1")
    was, table = scale(), []
    try:
        if a.scale:
            U.SetProcessDpiAwarenessContext(-4)
            scale(a.scale)
            time.sleep(3)
        bae = Bae(os.path.abspath(a.exe), out, home=kept)
        until(bae.endpoint, 60, "endpoint")
        bae.prepared()
        bae.front()
        if a.restored:
            U.ShowWindow(bae.window, 9)
            w, h = U.GetSystemMetrics(0), U.GetSystemMetrics(1)
            # (Its corner is where a maximized one's is: the menus are looked for there.)
            U.MoveWindow(bae.window, -8, -8, int(w * 0.88), int(h * 0.86), True)
            time.sleep(2)
        click(*bae.at_points(HOME_NEW_PROJECT))
        time.sleep(5)
        mouse = Mouse(bae, "")
        mouse.script(COMP)
        pages = Pages(folder, bae.scale())
        for page, where in (("blue", (0.92, 0.55)), ("green", (0.08, 0.3))):
            mouse.menu("Window", "Extensions", f"Cover {page}")
            assert until(lambda p=page: cover.Screen().of(p)[1] > 1000, 60, None), f"the {page} page is not there"
            dock(mouse, bae, page, where)
        for side in ("at the side", "in the middle"):
            if side == "in the middle":
                dock(mouse, bae, "green", (0.5, 0.4))
            for page in ("green", "blue"):
                pages.find(page)
            print(side, pages.at, flush=True)
            bae.shot(side)
            for window in openers(mouse, bae) * a.times:
                if re.search(a.only, window[0]):
                    one(results, mouse, bae, pages, side, window, table)
    finally:
        unsigned(before)
        if a.scale:
            scale(was)
    for row in table:
        print("TABLE", f"{a.scale or was} %", "restored" if a.restored else "maximized", *(row.get(k, "") for k in ("side", "window", "green", "blue", "back", "closes", "keys", "green takes", "blue takes")), sep=" | ", flush=True)
    results.end(bae)


if __name__ == "__main__":
    main()
