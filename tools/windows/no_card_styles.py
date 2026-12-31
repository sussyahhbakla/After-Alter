"""Layer styles on a computer without a graphics card, whose Windows has an old software one (Windows).

    python tools/windows/no_card_styles.py path/to/bae.exe out_folder

Such a software card takes minutes for most layer styles and draws them wrong: BAE leaves them out and says so
(`bae_gpu::software_card`). In the real window: a project with a glow opens at once, says it, plays, and asks
before it renders; Cancel renders nothing, Render Anyway makes the file, and the queue says what is missing in it.
The command line says it too and ends with 2, and with 0 where only a shadow is there. BAE answers all the while.
Needs a computer without a graphics card, as GitHub's are; about four minutes. See bae_window.py: only for a
computer nobody uses.
"""

import glob
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from auto_save import Session  # noqa: E402
from bae_window import HOME_OPEN_PROJECT, Results, click, until, write  # noqa: E402
from press_keys import press  # noqa: E402

SAID = "No graphics card: some layer styles|没有显卡：部分图层样式"
ASKED = "will be missing in the file|导出的文件里会没有"
MISSING = "No graphics card: some styles of layer|没有显卡：图层“"
MAKE = """function on(l, s) { l.property("ADBE Layer Styles").property(s + "/enabled").enabled = true; }
function make(name) { var c = app.project.items.addComp(name, 640, 360, 1, 1, 25); c.layers.addSolid([0.2, 0.3, 0.4], "back", 640, 360, 1);
var l = c.layers.addSolid([1, 0.4, 0], "square", 160, 160, 1); on(l, "dropShadow"); if (name === "glow") { on(l, "outerGlow"); on(l, "bevelEmboss"); }
l.position.setValueAtTime(0, [120, 180]); l.position.setValueAtTime(1, [520, 180]); }
app.newProject(); make("glow"); make("shadow"); app.project.save(new File(%s)); "saved";"""
OPEN = """var c; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name === "glow") c = app.project.item(i); c.time = 0; c.openInViewer(); "open";"""


def make(exe, home, project):
    """The project, made without a window: a glow and a bevel on a square in one comp, a shadow in the other."""
    bae = subprocess.Popen([exe, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={**os.environ, "BAE_HOME": home})
    said = None
    for n, (method, params) in enumerate((
            ("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "no-card-styles", "version": "1"}}),
            ("tools/call", {"name": "script_run", "arguments": {"source": MAKE % json.dumps(project.replace("\\", "/"))}}))):
        bae.stdin.write((json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n").encode())
        bae.stdin.flush()
        said = json.loads(bae.stdout.readline())
    bae.stdin.close()
    bae.wait(60)
    return said["result"]["structuredContent"]["output"]


class Window(Session):
    def script(self, source):
        text = self.bae.tool("script_run", source=source)
        try:
            return json.loads(text)["output"]["result"]
        except (ValueError, KeyError):
            return text

    def rendering_buttons(self):
        """The queue's Render is the last: above its name's other places (a column, a check box)."""
        found = [n for n in self.panels.read() if re.fullmatch("Render|渲染", n[0]) and n[3] > n[1]]
        return sorted(found, key=lambda n: (-n[2], n[1]))

    def render(self):
        found = self.rendering_buttons()
        print("Render is at", [tuple(map(int, n[1:])) for n in found], flush=True)
        if found:
            _, left, top, right, bottom = found[-1]
            click((left + right) / 2, (top + bottom) / 2)
        return bool(found)

    def says(self, text, seconds=20):
        """The first thing in the window that has `text` in it."""
        def look():
            try:
                return next((n[0] for n in self.panels.read() if re.search(text, n[0])), None)
            except Exception:  # noqa: BLE001 (busy drawing)
                return None
        return until(look, seconds, None)


class Knocks(threading.Thread):
    """Asks BAE's window something every half second; the longest it let one wait."""

    def __init__(self, bae):
        super().__init__(daemon=True)
        self.bae, self.longest, self.over = bae, 0, False

    def run(self):
        while not self.over:
            began = time.time()
            try:
                self.bae.tool("selection_get")
            except Exception:  # noqa: BLE001 (it is counted by its time)
                pass
            self.longest = max(self.longest, time.time() - began)
            time.sleep(0.5)

    def since(self, what, r):
        """The longest since this was asked last. (Without a graphics card some seconds are as ever.)"""
        time.sleep(1)
        longest, self.longest = self.longest, 0
        r.add(longest < 15, f"{what}: BAE let nobody wait longer than {longest:.1f} s")


def render(exe, home, project, comp, to):
    done = subprocess.run([exe, "render", project, "--comp", comp, "--frame", "10", "-o", to, "--json"], capture_output=True, text=True,
                          encoding="utf-8", env={**os.environ, "BAE_HOME": home}, timeout=240)
    try:
        return done.returncode, json.loads(done.stdout)
    except ValueError:
        return done.returncode, {"error": (done.stdout + done.stderr)[-600:]}


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, r = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), Results()
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out, exist_ok=True)
    project = os.path.join(out, "styles.bae")
    print("made:", make(exe, os.path.join(out, "maker"), project), flush=True)
    window = Window(exe, out)
    with open(window.bae.log.name, encoding="utf-8", errors="replace") as log:
        if "Microsoft Basic Render Driver" not in log.read():
            window.kill()
            return r.skipped("this computer has a graphics card")
    knocks = Knocks(window.bae)
    knocks.start()
    # In the system's window, from the welcome page. What it says goes after some seconds.
    for ask in (lambda: press("Ctrl+O"), lambda: click(*window.bae.at_points(HOME_OPEN_PROJECT))):
        ask()
        if until(window.bae.dialog, 15, None):
            break
    else:
        window.bae.shot("no_window")
        r.add(False, "a window to open a project")
    time.sleep(2)
    write(project)
    time.sleep(1)
    knocks.since("on the welcome page", r)
    press("Enter")
    said = window.says(SAID, 60)
    window.bae.shot("said")
    print("in the viewer:", window.script(OPEN), flush=True)
    time.sleep(3)
    knocks.since("opening it", r)
    r.add(bool(said), f"a glow and a bevel: it says {said!r}")

    now = lambda: json.loads(window.bae.tool("selection_get"))["time_seconds"]
    was = now()
    press("Space")
    time.sleep(8)
    press("Space")
    time.sleep(2)
    window.bae.shot("played")
    r.add(now() != was, f"it plays: from {was} to {now()} s")
    knocks.since("playing", r)

    movies = lambda: [f for f in glob.glob(os.path.join(out, "**", "*.*"), recursive=True) if f.lower().endswith((".mp4", ".mov", ".avi"))]
    window.script('var c = app.project.activeItem; var q = app.project.renderQueue.items.add(c); q.outputModule(1).file = new File(%s); "queued";'
                  % json.dumps(os.path.join(out, "glow.mov").replace("\\", "/")))
    time.sleep(3)
    if not window.rendering_buttons():
        press("Ctrl+Alt+0")
        time.sleep(3)
    r.add(window.render(), "the queue has Render")
    asked = window.says(ASKED)
    window.bae.shot("asked")
    r.add(bool(asked), f"it asks: {asked!r}")
    r.add(window.button("Cancel|取消"), "Cancel")
    time.sleep(4)
    r.add(not window.says(ASKED, 1) and not movies(), f"nothing is rendered: {movies()}")
    r.add(window.render() and bool(window.says(ASKED)), "Render asks again")
    r.add(window.button("Render Anyway|仍然渲染"), "Render Anyway")
    there = until(lambda: movies() and window.says(MISSING, 1), 120, None)
    window.bae.shot("rendered")
    r.add(bool(movies()), f"the file is there: {[(os.path.basename(f), os.path.getsize(f)) for f in movies()]}")
    r.add(bool(there), f"the queue says what is missing: {there!r}")
    knocks.since("rendering", r)
    knocks.over = True
    home = Session.home
    window.kill()

    for comp, code in (("glow", 2), ("shadow", 0)):
        began = time.time()
        got, said = render(exe, home, project, comp, os.path.join(out, comp + ".png"))
        took = time.time() - began
        r.add(got == code and took < 60, f"the command line, {comp}: exit code {got} after {took:.0f} s, {json.dumps(said.get('failed_effects', said))[:300]}")
    print("RESULT failed:", r.failed, flush=True)
    sys.exit(1 if r.failed else 0)


if __name__ == "__main__":
    main()
