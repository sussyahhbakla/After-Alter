"""BAE behind another program's window, or minimized (Windows): it is not drawn, and is as it is now
the moment it is seen again.

    python tools/windows/behind_others.py path/to/bae.exe out_folder project.aep

Another layer is on while nobody sees the window, and has to be seen right after. A window that
leaves a part of BAE to be seen changes nothing. Playback goes on behind others. See bae_window.py: only
for a computer nobody uses.
"""

import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import U, Bae, Results, click, press, until  # noqa: E402

COMP = """
var c = app.project.items.addComp("Behind", 800, 600, 1, 20, 30);
for (var i = 2; i >= 0; i--) {
    var l = c.layers.addSolid([i == 0 ? 1 : 0, i == 1 ? 1 : 0, i == 2 ? 1 : 0], "Color " + i, 800, 600, 1);
    l.property("Rotation").setValueAtTime(0, 0); l.property("Rotation").setValueAtTime(20, 90);
    l.property("Scale").setValue([300, 300]);
    l.enabled = i == 0;
}
c.openInViewer();
"made";
"""
COLOR = 'for (var i = 1; i <= 3; i++) app.project.item(1).layer(i).enabled = i == %d; "set";'
RED, GREEN, BLUE = (255, 0, 0), (0, 255, 0), (0, 0, 255)
# A window of another program: over everything, or over a part.
WINDOW = """
import tkinter
w = tkinter.Tk()
w.configure(bg="#404040")
w.%s
w.attributes("-topmost", True)
w.after(300, w.focus_force)
w.mainloop()
"""
WHOLE, PART = 'state("zoomed")', 'geometry("500x300+0+300")'


class Other:
    def __init__(self, place):
        self.process = subprocess.Popen([sys.executable, "-c", WINDOW % place])
        time.sleep(3)
        # In front is what somebody clicks in; a window that only opens is over BAE and not in front.
        click(200, 450)
        time.sleep(0.5)

    def close(self):
        self.process.kill()
        self.process.wait()


class Look:
    def __init__(self, bae):
        self.bae = bae

    def said(self, since=0):
        with open(self.bae.log.name, encoding="utf-8", errors="replace") as log:
            log.seek(since)
            return re.sub(r"\x1b\[[0-9;]*m", "", log.read())

    def drawn(self, during):
        """How many pictures the window drew while `during` ran."""
        start = os.path.getsize(self.bae.log.name)
        during()
        return self.said(start).count(" bae_frame: ")

    def color(self):
        """What most of the screen's middle has: the comp's solid."""
        from PIL import ImageGrab

        whole = ImageGrab.grab().convert("RGB")
        w, h = whole.size
        middle = whole.crop((w * 3 // 8, h // 4, w * 5 // 8, h // 2)).resize((40, 40))
        return max(middle.getcolors(1600))[1]


def near(a, b):
    return all(abs(x - y) < 40 for x, y in zip(a, b))


def main():
    exe, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    os.makedirs(out, exist_ok=True)
    results = Results()
    settings = {"startup_repair.enable_home_screen": False, "previews.cache_frames_when_idle": False}
    bae = Bae(exe, out, settings, "info,bae_frame=debug,bae_why=debug,bae_ui_motion::viewer=debug")
    until(bae.endpoint, 60, "endpoint")
    time.sleep(5)
    bae.front()
    print(bae.tool("script_run", source=COMP)[:200])
    bae.prepared()
    look = Look(bae)
    shown = until(lambda: near(look.color(), RED), 60, None)
    bae.shot("red")
    results.add(bool(shown), f"the solid is red to begin with: {look.color()}")

    def paint(color):
        bae.tool("script_run", source=COLOR % ([RED, GREEN, BLUE].index(color) + 1))
        time.sleep(3)

    other = Other(WHOLE)
    drew = look.drawn(lambda: paint(GREEN))
    results.add(drew == 0, f"behind another window nothing is drawn: {drew} pictures")
    other.close()
    # A machine without a graphics card takes its time for a picture.
    seen = until(lambda: near(look.color(), GREEN), 10, None)
    bae.shot("green")
    results.add(bool(seen), f"seen again it has the color it got meanwhile: {look.color()}")

    other = Other(PART)
    drew = look.drawn(lambda: paint(BLUE))
    seen = until(lambda: near(look.color(), BLUE), 10, None)
    bae.shot("blue")
    results.add(drew > 0 and bool(seen), f"partly covered it is drawn: {drew} pictures, {look.color()}")
    other.close()

    U.ShowWindow(bae.window, 6)
    time.sleep(2)
    drew = look.drawn(lambda: paint(RED))
    results.add(drew == 0, f"minimized nothing is drawn: {drew} pictures")
    bae.front()
    seen = until(lambda: near(look.color(), RED), 10, None)
    bae.shot("red_again")
    results.add(bool(seen), f"back again it has the color it got meanwhile: {look.color()}")

    press(0x20)
    time.sleep(4)
    other = Other(WHOLE)
    start = os.path.getsize(bae.log.name)
    time.sleep(6)
    times = [float(t) for t in re.findall(r"asked ([\d.]+) s", look.said(start))]
    results.add(len(times) > 1 and times[-1] - times[0] > 2, f"playback goes on behind it: {times[:1]} to {times[-1:]} s")
    other.close()
    time.sleep(3)
    start = os.path.getsize(bae.log.name)
    time.sleep(4)
    drew = look.said(start).count(" bae_frame: ")
    results.add(drew > 1, f"and is drawn again once it is seen: {drew} pictures")
    bae.shot("plays")
    results.end(bae)


if __name__ == "__main__":
    main()
