"""Typing into the search field of Effects & Presets with a script tool installed, slowly and fast, in BAE's real window, in
English (Windows).

    python tools/windows/market_typing.py path/to/bae.exe out_folder [project]

A line that says where a script is once was wider than the panel, and the field lost the keyboard after a letter. Takes the
keyboard and the pointer: only for a computer nobody uses.
"""

import glob
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import Bae, Results, until, write  # noqa: E402
from plugin_market import Market  # noqa: E402
from use_mouse import RIGHT, press  # noqa: E402

COMP = 'app.project.items.addComp("C", 640, 360, 1, 4, 25).openInViewer(); 1'


def field(d):
    header = d.rect("^Effects & Presets$", RIGHT)
    if not d.rects("^. Animation Presets|^3D Channel|^Find More in the Plug-in Market", RIGHT):
        d.hand.click((header[0] + 60, (header[1] + header[3]) / 2))
        d.settle()
        header = d.rect("^Effects & Presets$", RIGHT)
    return header[0] + 60, header[3] + 14


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    os.environ["BAE_LANG"] = "en"
    results = Results()
    bae = Bae(exe, out, {"previews.cache_frames_when_idle": False, "startup_repair.enable_home_screen": False})
    try:
        until(bae.endpoint, 60, "endpoint")
        bae.prepared()
        bae.front()
        d = Market(bae, os.path.join(out, "picture.png"))
        d.script(COMP)
        d.settle()
        d.open_market()
        d.push("^Install Stagger Layers$")
        until(lambda: d.rects("^Allow and Install$"), 30, "question")
        d.push("^Allow and Install$")
        there = until(lambda: glob.glob(os.path.join(bae.home, "**", "org.bae.stagger", "*", "bae-plugin.toml"), recursive=True), 60, None)
        results.add(bool(there), "a script tool is installed")
        d.close_market()
        for word, first in (("Rise In", "R"), ("Glow", "G"), ("Stagger", "Sta")):
            for how in ("slowly", "fast"):
                d.hand.click(field(d))
                press("Ctrl+A")
                press("Delete")
                d.settle()
                for part in word if how == "slowly" else [word]:
                    write(part)
                    time.sleep(1.2 if how == "slowly" else 0)
                d.settle()
                pattern = "^Script: Animation > Script Tools" if word == "Stagger" else f"^{word}$"
                found = until(lambda p=pattern: d.rects(p, RIGHT), 12, None)
                bae.shot(f"{word} {how}")
                below = field(d)[1] + 8
                listed = [n[0] for n in d.panels.read() if n[1] >= RIGHT[0] and n[2] > below and n[0] != "Collapse"]
                # (All that only its first letter finds would be a long list.)
                results.add(bool(found) and len(listed) < 60, f"“{word}” typed {how} finds it: {len(listed)}: {listed[:7]}")
                print("  (its first letters:", first + ")", flush=True)
    except BaseException:
        bae.shot("stopped")
        bae.process.kill()
        raise
    results.end(bae)


if __name__ == "__main__":
    main()
