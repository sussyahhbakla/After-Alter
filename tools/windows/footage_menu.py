"""Source usage, recent footage and Pan Behind. Unattended Windows runners only.

    python tools/windows/footage_menu.py path/to/bae.exe output
"""

import os
import sys
import traceback

from PIL import Image

from bae_window import Bae, Results, until
from guides_and_axes import result
from use_mouse import FIND, Mouse, press

COMP = FIND.splitlines()[0]


def reveal(d):
    d.ready('for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "Picture") {'
            ' var l = c.layers.add(app.project.item(i)); l.name = "Plate"; l.inPoint = 2; }')
    d.hand.click(d.layer("Blue"))
    d.hand.click(d.row("Picture"), button="right")
    d.settle()
    d.hand.go(d.middle("^Reveal in Composition"))
    until(lambda: d.rects("^MOUSE, Plate$"), 15, "layer using Picture")
    d.bae.shot("reveal")
    d.hand.click(d.middle("^MOUSE, Plate$"))
    d.settle()
    answer = result(d, COMP + ' c.selectedLayers[0].name + " " + c.time.toFixed(2)')
    assert answer == "Plate 2.00", answer
    d.bae.shot("selected-layer")


def recent(d):
    # The scene itself came from a script. Import another file through the UI.
    d.hand.click(d.row("Picture"))
    press("Ctrl+I")
    until(d.bae.dialog, 30, "Open dialog")
    from bae_window import write

    write(d.picture)
    press("Enter")
    until(lambda: not d.bae.dialog(), 30, "file chosen")
    d.settle()
    d.hand.click(d.row("Picture"), button="right")
    d.settle()
    d.hand.go(d.middle("^Import Recent Footage"))
    until(lambda: d.rects("picture[.]png$"), 12, "recent file")
    d.bae.shot("recent")
    press("Esc")
    press("Esc")
    d.settle()
    d.hand.click(d.middle("^File$", (0, 20, 700, 50)))
    d.settle()
    d.hand.go(d.middle("^Import Recent Footage"))
    d.settle()
    rows = [r for w in d.menus() for name, *r in d.inside(w) if name.endswith("picture.png")]
    assert rows, "File and Project do not share their history"
    d.bae.shot("file-menu")
    left, top, right, bottom = rows[0]
    d.hand.click(((left + right) / 2, (top + bottom) / 2))
    d.settle()
    count = "String(app.project.numItems)"
    after = int(result(d, count))
    press("Ctrl+Z")
    d.settle()
    assert int(result(d, count)) == after - 1, "one undo should remove one import"


def slip(d):
    d.ready('var inner = app.project.items.addComp("Slip", 100, 100, 1, 4, 25);'
            'var l = c.layers.add(inner); l.inPoint = 1; l.outPoint = 3; c.openInViewer()')
    d.hand.click(d.layer("Slip"))
    d.settle()
    left, top, right, bottom = d.bar("Slip")
    press("Y")
    d.settle()
    x, y = (left + right) / 2, (top + bottom) / 2
    d.hand.drag((x, y), (x + (right - left) / 4, y))
    d.settle()
    d.bae.shot("pan-behind")
    timing = COMP + ' var l = c.layer("Slip"); [l.inPoint, l.outPoint, l.startTime].join(" ")'
    values = list(map(float, result(d, timing).split()))
    assert values[:2] == [1, 3] and 0.4 < values[2] < 0.6, values
    press("Ctrl+Z")
    d.settle()
    assert result(d, timing) == "1 3 0", "undo should restore the source offset"


def main():
    exe, out = map(os.path.abspath, sys.argv[1:3])
    os.makedirs(out, exist_ok=True)
    os.environ["BAE_LANG"] = "en"
    picture = os.path.join(out, "picture.png")
    Image.new("RGB", (120, 90), (255, 140, 0)).save(picture)
    bae = Bae(exe, out, {"startup_repair.enable_home_screen": False, "previews.cache_frames_when_idle": False})
    results = Results()
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    d = Mouse(bae, picture)
    d.scene()
    until(lambda: d.rects("“Blue” · Duration Bar$"), 30, "Timeline")
    d.pace()
    for check in [reveal, slip, recent]:
        try:
            check(d)
            results.add(True, check.__name__)
        except Exception as error:
            traceback.print_exc()
            bae.shot(check.__name__ + "-failed")
            results.add(False, f"{check.__name__} {error}")
        press("Esc")
        press("V")
        d.settle()
    results.end(bae)


if __name__ == "__main__":
    main()
