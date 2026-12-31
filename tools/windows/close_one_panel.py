"""A floating panel is closed as a window of its own is: BAE stays (Windows).

    python tools/windows/close_one_panel.py path/to/bae.exe out_folder [project.aep, not used]

With one screen floating panels are drawn in BAE's window. Programs for mouse gestures close "the window under the
pointer": they send it WM_CLOSE or SC_CLOSE, or press Alt+F4. An extension's panel is floated, and each of these is done
to it, with the pointer over its page, over its title, and after a click in the page (Alt+F4 also with the pointer gone
from there: the keyboard is what counts): only the panel goes. Then the same with nothing floating, and by the frame's
own button with a panel floating: BAE asks whether to save, as before.
See bae_window.py: only for a computer nobody uses.
"""

import os
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import covered_panel as cover  # noqa: E402
from bae_window import C, U, W, Bae, Results, until  # noqa: E402
from extension_pages import FIELD, make  # noqa: E402
from panel_checks import unsigned  # noqa: E402
from press_keys import press  # noqa: E402
from use_mouse import Mouse  # noqa: E402

WM_CLOSE, WM_SYSCOMMAND, SC_CLOSE = 0x10, 0x112, 0xF060
COLORS = {"green": (0, 255, 0)}
COMP = """var c = app.project.items.addComp("Kept", 640, 360, 1, 5, 30); c.openInViewer(); c.name;"""


def post(bae, message, word=0):
    U.PostMessageW(W.HWND(bae.window), message, word, None)


WAYS = {
    "WM_CLOSE": lambda bae: post(bae, WM_CLOSE),
    "SC_CLOSE": lambda bae: post(bae, WM_SYSCOMMAND, SC_CLOSE),
    "Alt+F4": lambda bae: press("Alt+F4"),
}


class Case:
    def __init__(self, bae, results):
        self.bae, self.results, self.mouse = bae, results, Mouse(bae, "")

    def page(self):
        box, count = cover.Screen().of("green")
        return box if box and count > 1000 else None

    def float(self):
        """The extension's panel: it opens floating."""
        self.mouse.menu("Window", "Extensions", "Cover green")
        assert until(self.page, 60, None), "the page is not there"
        self.mouse.settle()
        return self.page()

    def asks(self):
        return [n for n in self.mouse.panels.read() if n[0] in ("Don't Save", "Don’t Save")]

    def closes(self, name, at, clicked=False, away=None):
        """One way to close with the pointer `at` of the page, or `away` after a click there: only the panel goes."""
        box = self.page() or self.float()
        x, y = at(box)
        if clicked:
            self.mouse.hand.click((x, y))
        self.mouse.hand.go(away or (x, y))
        time.sleep(0.5)
        WAYS[name](self.bae)
        gone = until(lambda: not self.page(), 15, None)
        alive, asked = self.bae.process.poll() is None, bool(self.asks()) if self.bae.process.poll() is None else None
        after = "after a click in the page" + (", the pointer elsewhere" if away else "")
        where = after if clicked else "over its title" if y < box[1] else "over the page"
        good = bool(gone) and alive and not asked
        self.results.add(good, f"{name}, {where}: the panel is {'gone' if gone else 'still there'}, BAE {'runs' if alive else 'HAS ENDED'}{', and asks to save' if asked else ''}")
        self.bae.shot(f"{name} {where}")
        assert alive, "BAE has ended"
        if asked:
            press("Esc")
            self.mouse.settle()

    def quits(self, name, do):
        """BAE itself is meant: it asks to save. Cancelled."""
        do()
        asked = until(self.asks, 20, None)
        self.results.add(bool(asked), f"{name}: BAE {'asks to save' if asked else 'does not ask'}")
        self.bae.shot(name)
        press("Esc")
        self.mouse.settle()


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    results, out = Results(), os.path.abspath(sys.argv[2])
    kept = os.path.join(out, "home")
    shutil.rmtree(kept, ignore_errors=True)
    os.makedirs(os.path.join(kept, "config"))
    cover.COLORS = COLORS
    make(kept, COLORS, FIELD, cover.SIDE)
    before = unsigned("1")
    try:
        with open(os.path.join(kept, "config", "preferences.json"), "w", encoding="utf-8") as file:
            file.write('{"kind": "bae-preferences", "version": 1, "data": {"appearance.language": "en", "startup_repair.enable_home_screen": false}}')
        bae = Bae(os.path.abspath(sys.argv[1]), out, home=kept)
        until(bae.endpoint, 60, "endpoint")
        bae.prepared()
        bae.front()
        case = Case(bae, results)
        case.mouse.script(COMP)
        case.mouse.settle()
        page, title = lambda b: ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2), lambda b: ((b[0] + b[2]) / 2, b[1] - 34 * bae.scale())
        for name in WAYS:
            case.closes(name, page)
            case.closes(name, page, clicked=True)
        case.closes("Alt+F4", page, clicked=True, away=bae.at((0.2, 0.45)))
        case.closes("WM_CLOSE", title)
        # BAE itself: nothing floats, by its frame's button, from outside.
        case.mouse.hand.go(bae.at((0.45, 0.35)))
        case.quits("WM_CLOSE with nothing floating", lambda: post(bae, WM_CLOSE))
        case.float()
        r = W.RECT()
        U.GetWindowRect(W.HWND(bae.window), C.byref(r))
        corner = (min(r.right, U.GetSystemMetrics(0)) - 20, max(r.top, 0) + 12)
        case.quits("the frame's own button with a panel floating", lambda: case.mouse.hand.click(corner))
        results.add(bool(case.page()), "the panel is still there after that")
    finally:
        unsigned(before)
    results.end(bae)


if __name__ == "__main__":
    main()
