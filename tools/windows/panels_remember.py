"""What a panel remembers while it moves about, and a workspace of an older BAE, in BAE's real window and in English (Windows).

    python tools/windows/panels_remember.py path/to/bae.exe out_folder [project]

An open category of Effects & Presets and how far its list is scrolled are the same in a window of its own, over all other
panels and docked again, and whoever types there keeps the keyboard. With BAE_BEFORE=path/to/older/bae.exe first a
workspace somebody changed in that one (a panel in its own window, another wider, one closed): every panel is where it was.
Takes the keyboard and the pointer: only for a computer nobody uses.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import Bae, Results, until, write  # noqa: E402
from plugin_market import Market  # noqa: E402
from use_mouse import press  # noqa: E402

SETTINGS = {"previews.cache_frames_when_idle": False, "startup_repair.enable_home_screen": False}
COMP = 'var c = app.project.items.addComp("C", 640, 360, 1, 4, 25); c.layers.addSolid([1, 0, 0], "Red", 640, 360, 1); c.openInViewer(); 1'
QUIT = "app.project.close(CloseOptions.DO_NOT_SAVE_CHANGES); app.quit(); 1"
HERE = "^Effects & Presets$"
OPEN, BELOW = "Blur & Sharpen", ("Channel", "Color Correction", "Distort", "Generate", "Keying")
PANELS = ("Project", "Effect Controls", "Composition", "Info", "Audio", "Preview", "Effects & Presets", "Align", "Libraries",
          "Character", "Paragraph", "Properties", "Tracker", "Timeline", "Render Queue")


def ready(exe, out, home=None, comp=True):
    bae = Bae(exe, out, SETTINGS, home=home)
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    d = Market(bae, os.path.join(out, "picture.png"))
    if comp:
        d.script(COMP)
    d.settle()
    return bae, d


def head(d):
    """The panel's name on its tab. (A window of its own is called like it, too, and so is its title, above.)"""
    d.rect(HERE)
    return max((r for r in d.rects(HERE) if r[3] - r[1] < 40 * d.bae.scale()), key=lambda r: r[1])


def middle(box):
    return (box[0] + box[2]) / 2, (box[1] + box[3]) / 2


def places(d):
    """Where the panels' names are (the first of each, from the top)."""
    return {name: [round(v) for v in found[0]] for name in PANELS if (found := d.rects(f"^{name}$"))}


def list_there(d):
    """Effects & Presets shows its list."""
    if not d.rects(f"^{OPEN}$|^{BELOW[0]}$|Animation Presets|^Find More in the Plug-in Market"):
        d.hand.click(middle(head(d)))
        d.settle()


def is_open(d):
    row = d.rects(f"^{OPEN}$")
    return bool(row) and any(abs(r[1] + r[3] - row[0][1] - row[0][3]) < 8 for r in d.rects("^Collapse$"))


def remembered(d):
    """Whether the category is open, and how far below the panel's name (in points) its list is."""
    bottom, scale = head(d)[3], d.bae.scale()
    found = {name: d.rects(f"^{name}$") for name in (OPEN, *BELOW)}
    # (Of the effects of a category one is called like the next category.)
    return is_open(d), {name: round((rects[-1][1] - bottom) / scale) for name, rects in found.items() if rects}


def alike(a, b):
    both = set(a[1]) & set(b[1])
    # (A tab of a window is a little higher or lower than the name in a stack.)
    return a[0] == b[0] and bool(both) and all(abs(a[1][n] - b[1][n]) <= 14 for n in both)


def panel_menu(d, item):
    d.hand.click(middle(head(d)), button="right")
    d.settle()
    d.hand.click(d.middle(f"^{item}$"))
    d.settle()


def types(d, results, where):
    """Types a word slowly into the search field, then takes it out again."""
    left, _, _, bottom = head(d)
    d.hand.click((left + 60, bottom + 10 * d.bae.scale()))
    for letter in "tint":
        write(letter)
        d.settle(2)
    found = until(lambda: d.rects("^Tint$"), 12, None)
    d.bae.shot(f"typed {where}")
    results.add(bool(found) and not d.rects("^Distort$"), f"typed {where}, letter by letter: it is found")
    press("Ctrl+A")
    press("Delete")
    press("Esc")
    d.settle()


def moves(exe, out, results):
    bae, d = ready(exe, out)
    try:
        list_there(d)
        row = d.rect(f"^{OPEN}$")
        d.hand.click((row[0] - 11 * bae.scale(), (row[1] + row[3]) / 2))
        d.settle()
        results.add(is_open(d), f"{OPEN} is opened")
        # (Scrolled while something is found below and above what is seen.)
        d.hand.wheel((row[0] + 60, row[3] + 60), -3)
        d.settle()
        before = remembered(d)
        bae.shot("docked")
        print("docked:", before, places(d), flush=True)
        for where, move in (
            ("in its own window", lambda: panel_menu(d, "Undock Panel")),
            # (Its stack has another panel open.)
            ("docked again", lambda: (d.menu("Window", "Workspace", "Reset “Default” to Saved Layout"), d.settle(), list_there(d))),
            ("over all others", lambda: (d.hand.go(middle(head(d))), press("`"), d.settle())),
            ("and back", lambda: (press("`"), d.settle())),
        ):
            move()
            now = remembered(d)
            bae.shot(where)
            results.add(alike(before, now), f"{where} it is as it was left: {before} {now}")
            print("windows beside the main one:", len(d.floating()), places(d), flush=True)
            if where == "in its own window":
                types(d, results, where)
                results.add(alike(before, remembered(d)) or remembered(d)[0], f"after that {OPEN} is still open")
                # (What was found was at the top: scrolled as before.)
                row = d.rect(f"^{OPEN}$")
                d.hand.wheel((row[0] + 60, row[3] + 60), 30)
                d.hand.wheel((row[0] + 60, row[3] + 60), -3)
                d.settle()
                before = remembered(d)
        types(d, results, "docked")
    except BaseException:
        bae.shot("stopped")
        bae.process.kill()
        raise
    return bae


def quits(bae, d):
    d.script(QUIT)
    try:
        bae.process.wait(40)
        return True
    except Exception:  # noqa: BLE001 (it asks something: see the picture)
        bae.shot("does not quit")
        bae.process.kill()
        bae.process.wait(30)
        return False


def from_before(old, exe, out, results):
    """A workspace of the older BAE, opened in this one, and there and back again."""
    bae, d = ready(old, out)
    try:
        list_there(d)
        # The Project panel wider, a panel closed, another in its own window.
        inside = (321, 80, 1600, 730)
        edge = d.rect("^Composition$", inside)
        x, y = edge[0] - 2 * bae.scale(), edge[1] + 300
        d.hand.drag((x, y), (x + 80, y))
        d.settle()
        moved = d.rect("^Composition$", inside)
        results.add(moved[0] - edge[0] > 60, f"the Project panel is wider: {edge[0]} to {moved[0]}")
        d.hand.click(d.middle("^Align$|^Audio$"), button="right")
        d.settle()
        d.hand.click(d.middle("^Close Panel$"))
        d.settle()
        panel_menu(d, "Undock Panel")
        was = places(d)
        bae.shot("the older one")
        print("older:", was, "windows:", len(d.floating()), flush=True)
        results.add(quits(bae, d), "the older one quits by itself")
        for which, program in (("this one", exe), ("the older one again", old)):
            home, shots = bae.home, bae.shots
            bae, d = ready(program, out, home)
            bae.shots = shots
            now = places(d)
            bae.shot(which)
            other = {n: (was.get(n), now.get(n)) for n in {*was, *now} if n not in was or n not in now or max(abs(a - b) for a, b in zip(was[n], now[n])) > 4}
            results.add(not other, f"{which}: {len(now)} panels are where they were; others: {other}")
            if program == exe:
                types(d, results, "in the window from before")
            results.add(quits(bae, d), f"{which} quits by itself")
    except BaseException:
        bae.shot("stopped")
        bae.process.kill()
        raise


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, old = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), os.environ.get("BAE_BEFORE")
    os.environ["BAE_LANG"] = "en"
    results = Results()
    if old:
        older = os.path.join(out, "older")
        os.makedirs(older, exist_ok=True)
        from_before(os.path.abspath(old), exe, older, results)
    else:
        results.skipped("no older BAE to come from (BAE_BEFORE)")
    results.end(moves(exe, out, results))


if __name__ == "__main__":
    main()
