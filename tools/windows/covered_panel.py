"""A floating panel, a menu or a dialog over an extension panel: only what is under it goes (Windows, #2273).

    python tools/windows/covered_panel.py path/to/bae.exe out_folder [project.aep]

Two extension panels, one green and one blue, are opened as a person does. They float in BAE's window, the
second over the first. What is to be seen of each is counted on the screen, and each counts the clicks it
gets: a click where the other one lies is the other one's, and none reaches a page while a dialog is open.
Pages whose processes end come back.
See bae_window.py: only for a computer nobody uses.
"""

import os
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import HOME_NEW_PROJECT, U, Bae, Results, click, until  # noqa: E402
from extension_pages import RESIZE, make, where  # noqa: E402
from panel_checks import unsigned  # noqa: E402
from press_keys import press  # noqa: E402
from use_mouse import Mouse  # noqa: E402

COLORS = {"green": (0, 255, 0), "blue": (0, 0, 255)}
SIDE = 260
PAGE = """<!doctype html><meta charset="utf-8"><style>html, body {{ margin: 0; height: 100%; background: rgb{color}; }}</style>
<script>var n = 0, file = {file}; cep.fs.writeFile(file, "0");
addEventListener("mousedown", function () {{ cep.fs.writeFile(file, String(++n)); }}); """ + RESIZE + "</script>"


class Screen:
    """What is to be seen of the two pages."""

    def __init__(self):
        from PIL import ImageGrab

        self.picture = ImageGrab.grab().convert("RGB")

    def of(self, name):
        """The box around the page's color (left, top, right, bottom), and how many pixels have it."""
        return where(self.picture, COLORS[name])

    def is_at(self, name, at):
        return self.picture.getpixel((int(at[0]), int(at[1]))) == COLORS[name]


def common(a, b):
    """How many pixels two boxes have in common."""
    return max(0, min(a[2], b[2]) - max(a[0], b[0])) * max(0, min(a[3], b[3]) - max(a[1], b[1]))


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    results, out = Results(), os.path.abspath(sys.argv[2])
    kept = os.path.join(out, "home")
    shutil.rmtree(kept, ignore_errors=True)
    os.makedirs(os.path.join(kept, "config"))
    folder = make(kept, COLORS, PAGE, SIDE)
    before = unsigned("1")
    try:
        bae = Bae(os.path.abspath(sys.argv[1]), out, home=kept)
        until(bae.endpoint, 60, "endpoint")
        bae.prepared()
        bae.front()
        click(*bae.at_points(HOME_NEW_PROJECT))
        time.sleep(6)
        look(bae, results, folder)
    finally:
        unsigned(before)
    results.end(bae)


def look(bae, results, folder):
    mouse, scale = Mouse(bae, ""), bae.scale()
    whole = (SIDE * scale) ** 2

    def clicks(name):
        with open(os.path.join(folder, name + ".txt"), encoding="utf-8") as file:
            return int(file.read() or 0)

    def seen(shot):
        time.sleep(2)
        mouse.settle()
        bae.shot(shot)
        return Screen()

    for name in COLORS:
        mouse.menu("Window", "Extensions", f"Cover {name}")
        assert until(lambda n=name: Screen().of(n)[1] > 1000, 60, None), f"the {name} page is not there"
    screen = seen("the second over the first")
    (green, greens), (blue, blues) = screen.of("green"), screen.of("blue")
    print("green", green, greens, "blue", blue, blues, "of", whole, flush=True)
    results.add(abs(blues - whole) < whole * 0.1, f"the panel on top is whole: {blues} of {whole:.0f} pixels")

    # The one on top by its title bar, so that it has a corner of the other.
    def move(page, dx, dy):
        """By its window's title bar, which is above the row of tabs above the page."""
        title = (page[2] - 40 * scale, page[1] - 41 * scale)
        mouse.hand.drag(title, (title[0] + dx, title[1] + dy))

    move(blue, green[0] + SIDE * scale / 2 - blue[0], green[1] + SIDE * scale / 2 - blue[1])
    screen = seen("over a corner")
    (green, greens), (blue, blues) = screen.of("green"), screen.of("blue")
    side = SIDE * scale
    green = (green[0], green[1], green[0] + side, green[1] + side)
    hidden = whole - greens
    print("green", green, greens, "blue", blue, blues, flush=True)
    results.add(blues > whole * 0.9, f"the panel on top is whole: {blues} of {whole:.0f} pixels")
    # (The title bar and the tab above the blue page are over the green one, too.)
    least = common(green, blue)
    results.add(least > whole * 0.05 and least * 0.95 <= hidden <= least + side * 90 * scale,
                f"the one below misses what is under it, and no more: {hidden:.0f} pixels, {least} under the page")

    free, over = (green[0] + 20 * scale, green[1] + 20 * scale), (green[2] - 20 * scale, green[3] - 20 * scale)
    results.add(screen.is_at("green", free) and screen.is_at("blue", over), "each has its place on the screen")
    click(*over)
    time.sleep(2)
    results.add((clicks("green"), clicks("blue")) == (0, 1), f"a click where both are is the upper one's: green {clicks('green')}, blue {clicks('blue')}")
    click(*free)
    time.sleep(2)
    results.add((clicks("green"), clicks("blue")) == (1, 1), f"a click beside it is the lower one's: green {clicks('green')}, blue {clicks('blue')}")

    # The menu of the upper panel, which lies over its page.
    screen = seen("before the menu")
    top = "blue" if screen.of("blue")[1] > whole * 0.9 else "green"
    full = screen.of(top)[1]
    mouse.hand.click(mouse.middle(f"^Cover {top} · Panel Menu$"))
    screen = seen("a menu over the page")
    left = screen.of(top)[1]
    results.add(full * 0.1 < left < full - 500, f"under a menu: {left} of {full} pixels of the page are left")
    press("Esc")
    results.add(seen("the menu is gone").of(top)[1] == full, "without the menu it is whole again")

    # A dialog in the middle of the window, which has a part of each page.
    screen, middle = Screen(), bae.at((0.5, 0.5))[0]
    for name, side in (("blue", 1), ("green", -1)):
        page = screen.of(name)[0]
        page = (page[0], page[1], page[0] + SIDE * scale, page[1] + SIDE * scale)
        move(page, middle + side * 330 * scale - (page[0] + page[2]) / 2, 0)
        time.sleep(1)
    counted = clicks("green"), clicks("blue")
    press("Ctrl+N")
    assert until(lambda: [n for n in mouse.panels.once() if n[0] == "Composition Settings"], 30, None), "no dialog"
    screen = seen("a dialog")
    there = {n: screen.of(n) for n in COLORS}
    results.add(all(count > 1000 for _, count in there.values()), f"with a dialog open the pages stay in sight: {there}")
    for name, (box, _) in there.items():
        at = next(((x, y) for y in range(box[1] + 5, box[3], 9) for x in range(box[0] + 5, box[2], 9) if screen.is_at(name, (x, y))), None)
        click(*at)
        time.sleep(1)
    results.add((clicks("green"), clicks("blue")) == counted, "a page takes no click under a dialog")
    results.add(bool([n for n in mouse.panels.once() if n[0] == "Composition Settings"]), "the dialog is still open")
    press("Esc")
    time.sleep(2)
    screen = seen("the dialog is gone")
    at = next((x, y) for y in range(green_top(screen), green_top(screen) + 200, 9) for x in range(screen.of("green")[0][0] + 5, screen.of("green")[0][2], 9)
              if screen.is_at("green", (x, y)))
    click(*at)
    time.sleep(2)
    results.add(clicks("green") == counted[0] + 1, "and takes them again without it")

    # The system's processes behind the pages end, as when they crash: a black hole stayed in the window, where
    # the page had been, wherever its panel went. The pages are opened again.
    before = {n: screen.of(n)[1] for n in COLORS}
    os.system("taskkill /F /IM msedgewebview2.exe")
    back = until(lambda: all(Screen().of(n)[1] >= before[n] * 0.95 for n in COLORS), 60, None)
    seen("the pages' processes ended")
    results.add(bool(back), f"the pages are there again after their processes ended: { {n: Screen().of(n)[1] for n in COLORS} } of {before}")


def green_top(screen):
    return screen.of("green")[0][1] + 5


if __name__ == "__main__":
    main()
