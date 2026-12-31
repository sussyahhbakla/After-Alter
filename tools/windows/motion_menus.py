"""Motion menus, mask editing and Home in a real window. Only on an idle Windows runner.

    python tools/windows/motion_menus.py path/to/bae.exe output

The project stays open and unsaved during a visit to Home. The other checks read
the native menu, the names of the icons and the project's actual mask points.
"""

import json
import os
import sys

from PIL import Image

from bae_window import Bae, Results, until, write
from guides_and_axes import result
from market_typing import field
from use_mouse import FIND, RIGHT, TIMELINE, Mouse, press


def home(d):
    d.tool("Home Screen")
    d.bae.shot("home")
    assert d.rects("^Open project$"), "the start page did not open"
    press("Esc")
    d.settle()
    assert not d.rects("^Open project$") and d.bar("Blue"), "the project did not return"


def settings(d):
    d.ready('c.layer("Blue").selected = true')
    d.hand.click(d.layer("Blue"))
    d.settle()
    d.hand.click(d.middle("^Layer$", (0, 20, 700, 50)))
    d.settle()
    d.bae.shot("layer-menu")
    names = [n[0] for menu in d.menus() for n in d.inside(menu)]
    assert any(n.startswith("Solid Settings") for n in names), names


def mask(d):
    d.ready('c.layer("Green").selected = true')
    count = FIND.splitlines()[0] + ' c.layer("Green").property("Masks").property(1).property("ADBE Mask Shape").value.vertices.length;'
    assert int(result(d, count)) == 4, "expected the rectangle"
    d.hand.click(d.comp(275, 215))
    d.settle()
    d.bae.shot("point-selected")
    press("Alt+Delete")
    d.settle()
    d.bae.shot("point-removed")
    assert int(result(d, count)) == 3, "the selected vertex was not removed"
    press("Ctrl+Z")
    d.settle()
    assert int(result(d, count)) == 4, "one undo did not restore the point"


def precomp(d):
    d.ready('for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "Picture") c.layers.add(app.project.item(i))')
    before = len(d.bae.comps())
    d.hand.click(d.row("Picture"), button="right")
    d.settle()
    d.bae.shot("project-menu")
    d.hand.click(d.middle("^Replace with Precomp$"))
    d.settle()
    assert len(d.bae.comps()) == before + 1, "the wrapper is missing"
    d.bae.shot("precomp")
    press("Ctrl+Z")
    d.settle()
    assert len(d.bae.comps()) == before, "one undo did not remove the wrapper"


def icons(d):
    for query, label in [("Gaussian Blur", "GPU Accelerated"), ("Faded Silver", "Animation Preset")]:
        d.hand.click(field(d))
        press("Ctrl+A")
        write(query)
        d.settle()
        d.bae.shot(query)
        assert d.rects(f"^{label}$", RIGHT), f"missing {label} for {query}"


def visible_keys(d):
    # Same label on two visible keys and a third on a closed row.
    d.ready('var l = c.layer("Red"); l.selected = true; var t = l.property("Transform");'
            ' var p = t.property("Position"); p.setLabelAtKey(1, 3); p.setLabelAtKey(2, 3);'
            ' var r = t.property("Rotation"); r.setValueAtTime(1, 30); r.setLabelAtKey(1, 3)')
    keys = d.show("Red", "P", "Position · Keyframe")
    assert len(keys) == 2, keys
    left, top, right, bottom = keys[0]
    for scope in ("Selected Layers", "All Layers"):
        d.hand.click(((left + right) / 2, (top + bottom) / 2))
        d.settle()
        d.menu("Edit", "Select Keyframe Label Group", "Visible Keyframes on " + scope)
        selected = json.loads(d.selection())["keyframes"]
        d.bae.shot("visible-" + scope)
        assert len(selected) == 2, selected


def animator(d):
    d.ready('var l = c.layer("Words"); l.selected = true;'
            ' var t = l.property("ADBE Text Properties").property("ADBE Text Document");'
            ' var v = t.value; v.font = "Bahnschrift"; t.setValue(v)')
    d.menu("Animation", "Animate Text", "Position")
    d.hand.click(d.middle("^Search$", TIMELINE))
    d.settle()
    write("Range Selector")
    d.settle()
    props = FIND.splitlines()[0] + (
        ' var a = c.layer("Words").property("ADBE Text Properties").property("ADBE Text Animators").property(1);'
        ' var p = a.property("ADBE Text Animator Properties");'
    )
    count = int(result(d, props + "p.numProperties"))
    for name, match in (("Blur", "ADBE Text Blur"), ("Weight", "ADBE Text VF Axis 1")):
        add = d.middle("“Words” · Add:$", TIMELINE)
        d.hand.click(add)
        d.settle()
        # The submenu button can include its arrow in its accessible name.
        # Hover through the open row; a second click can close the submenu.
        prop = d.rects("Property")
        x, y = add
        row = 22 * d.bae.scale()
        if prop:
            print("property buttons", prop, flush=True)
            left, top, right, bottom = min(prop, key=lambda r: abs(r[0]-x) + abs(r[1]-y))
            x, y = (left + right) / 2, (top + bottom) / 2
        else:
            y += row
        d.hand.go((x, y))
        d.settle()
        d.bae.shot("properties-" + name)
        left, top, right, bottom = d.rect("^Blur$")
        d.hand.go(((left + right) / 2, y))
        if name == "Weight":
            axes = d.rects("Variable Font Axes")
            if axes:
                left, top, right, bottom = axes[-1]
            else:
                top, bottom = bottom, bottom + row
            y = (top + bottom) / 2
            d.hand.go(((left + right) / 2, y))
            d.settle()
            d.bae.shot("axes")
            target = d.middle("^Weight$")
            d.hand.go((target[0], y))
        else:
            target = ((left + right) / 2, (top + bottom) / 2)
        d.bae.shot("add-" + name)
        d.hand.click(target)
        d.settle()
        assert result(d, props + f'p.property("{match}").matchName') == match, name
        press("Ctrl+Z")
        d.settle()
        assert int(result(d, props + "p.numProperties")) == count, name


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
    until(lambda: d.rects("“Blue” · Duration Bar$"), 30, "the project in the Timeline")
    d.pace()
    checks = [home, settings, mask, precomp, icons, visible_keys, animator]
    for check in ([animator] if "--animator" in sys.argv else checks):
        try:
            check(d)
            results.add(True, check.__name__)
        except (AssertionError, RuntimeError, TypeError, ValueError) as error:
            results.add(False, f"{check.__name__}: {error}")
            print([n[0] for n in d.panels.read()][:120], flush=True)
            bae.shot("failed-" + check.__name__)
        press("Esc")
        d.settle()
    results.end(bae)


if __name__ == "__main__":
    main()
