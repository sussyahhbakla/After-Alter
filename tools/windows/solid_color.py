"""Layer ▸ Solid Settings with nothing but another color (Windows): the picture has it at once.

    python tools/windows/solid_color.py path/to/bae.exe out_folder project.aep

Until 0.2.6 the swatch in the Timeline changed and the composition stayed as it was. With the mouse, as a
person does it: the menu, the swatch, a color typed, OK. Then Ctrl+Z, and the color set by an agent beside
the user. The solid is in a comp in the comp that is looked at. See bae_window.py: only for a computer
nobody uses.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import Bae, Results, until, write  # noqa: E402
from press_keys import press  # noqa: E402
from use_mouse import Mouse  # noqa: E402

SCENE = """
var inner = app.project.items.addComp("Inner", 400, 300, 1, 4, 25);
var solid = inner.layers.addSolid([1, 0, 0], "Solid", 400, 300, 1, 4);
var outer = app.project.items.addComp("Outer", 400, 300, 1, 4, 25);
outer.layers.add(inner);
%s.openInViewer(); solid.selected = true; "made";
"""
RED, GREEN, BLUE = (255, 0, 0), (0, 255, 128), (0, 0, 255)


def color():
    """What most of the screen's middle has: the comp in the viewer."""
    from PIL import ImageGrab

    whole = ImageGrab.grab().convert("RGB")
    w, h = whole.size
    middle = whole.crop((w * 7 // 16, h // 4, w * 9 // 16, h * 7 // 16)).resize((40, 40))
    return max(middle.getcolors(1600))[1]


def main():
    exe, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    os.makedirs(out, exist_ok=True)
    settings = {"startup_repair.enable_home_screen": False, "previews.cache_frames_when_idle": False}
    bae, results = Bae(exe, out, settings), Results()
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    d = Mouse(bae, "")

    def comes(wanted, what):
        near = until(lambda: all(abs(a - b) < 40 for a, b in zip(color(), wanted)), 20, None)
        bae.shot(what)
        results.add(bool(near), f"{what}: {color()}")

    print(bae.tool("script_run", source=SCENE % "inner")[:200])
    comes(RED, "red to begin with")
    d.pace()
    d.menu("Layer", "Solid Settings")
    d.hand.click(d.middle("^Solid Color$"))
    d.settle()
    bae.shot("the picker")
    d.hand.click(d.middle("^Hex Color$"))
    press("Ctrl+A")
    write("00ff80")
    press("Tab")
    time.sleep(0.4)
    # The picker's, which is the higher one, then the dialog's.
    for _ in range(2):
        d.hand.click(d.middle("^OK$"))
        d.settle()
    results.add(not d.rects("^OK$"), "both dialogs are closed")
    comes(GREEN, "another color in Solid Settings")
    press("Ctrl+Z")
    comes(RED, "taken back")
    item = 'for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "%s") '
    print(bae.tool("script_run", source=item % "Outer" + 'app.project.item(i).openInViewer(); "open";')[:120])
    comes(RED, "in a comp around it")
    print(bae.tool("script_run", source=item % "Solid" + 'app.project.item(i).mainSource.color = [0, 0, 1]; "set";')[:120])
    comes(BLUE, "set by an agent")
    results.end(bae)


if __name__ == "__main__":
    main()
