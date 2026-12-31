#!/usr/bin/env python3
"""Opens the program in a virtual screen, works it with keys and mouse like a user, and asks the program itself
(its MCP endpoint) what came of it.

  window_check.py BAE eyes.aep FOLDER      pictures of the steps and what the program said go to FOLDER

One line for each step: "ok ..." or "FAILED ...". Needs Xvfb, openbox, xdotool, ImageMagick. Runs well inside
offline.py, so that it meets no other copy of the program."""
import glob
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time
import urllib.request

bae, project, out = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
shutil.rmtree(out, ignore_errors=True)
home = out / "home"
home.mkdir(parents=True)
work = out / "work.aep"  # the check saves it
shutil.copy(project, work)

number, write = os.pipe()
screen = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "1600x1000x24", "-dpi", "96"], pass_fds=[write], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
os.close(write)
env = dict(os.environ, DISPLAY=":" + os.read(number, 20).decode().strip(), BAE_HOME=str(home), BAE_LANG="en", RUST_BACKTRACE="1")
env.setdefault("VK_LOADER_DRIVERS_SELECT", "*lvp*")
env.pop("WAYLAND_DISPLAY", None)
manager = subprocess.Popen(["openbox"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
started = time.time()
program = subprocess.Popen([bae, str(work)], env=env, stdout=open(out / "said.txt", "w"), stderr=subprocess.STDOUT)
failed = 0


def step(name, good, note=""):
    global failed
    failed += not good
    print(f"{'ok    ' if good else 'FAILED'} {name}" + (f": {note}" if note != "" else ""), flush=True)
    return good


def until(what, seconds=15):
    """Waits for a state, not for a time: a slow machine is no fault."""
    end = time.time() + seconds
    while time.time() < end:
        try:
            if what():
                return True
        except (OSError, ValueError, KeyError):
            pass
        time.sleep(0.05)
    return False


def do(*a):
    return subprocess.run(["xdotool", *map(str, a)], env=env, capture_output=True, text=True).stdout.strip()


def key(*names):
    for n in names:
        do("key", "--clearmodifiers", n)


def drag(*points, hold=None):
    """Takes what is at the first point over the others; the key `hold` goes up right after the button."""
    (x, y), *rest = points
    do("mousemove", x, y, "sleep", 0.1, *(["keydown", hold] if hold else []), "mousedown", 1, "sleep", 0.1)
    for a, b in rest:
        for n in range(1, 9):
            do("mousemove", round(x + (a - x) * n / 8), round(y + (b - y) * n / 8), "sleep", 0.04)
        x, y = a, b
    do("sleep", 0.2, "mouseup", 1, *(["keyup", hold] if hold else []))


def shot(name):
    subprocess.run(["import", "-window", "root", str(out / f"{name}.png")], env=env)


def differ(one, other, part):
    """How much two pictures differ in a part of the screen (1600x20+0+600)."""
    a, b = (str(out / f"{name}.png") for name in (one, other))
    command = ["convert", a, b, "-crop", part, "+repage", "-compose", "difference", "-composite", "-format", "%[fx:mean]", "info:-"]
    return float(subprocess.run(command, capture_output=True, text=True).stdout or 0)


def windows():
    """All windows of the program that are to be seen: its own number for each."""
    return do("search", "--onlyvisible", "--pid", program.pid).split()


def place(of):
    """The left and upper edge of a window's content."""
    said = dict(line.split("=") for line in do("getwindowgeometry", "--shell", of).splitlines() if "=" in line)
    return int(said["X"]), int(said["Y"])


class Asked:
    """The program's own MCP endpoint."""
    session, n = None, 0

    def place(self):
        for f in glob.glob(f"{home}/**/mcp-endpoint.json", recursive=True):
            return json.load(open(f))

    def ask(self, method, params):
        at, self.n = self.place(), self.n + 1
        body = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"):
            body["id"] = self.n
        head = {"Authorization": "Bearer " + at["token"], "Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if self.session:
            head["Mcp-Session-Id"] = self.session
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(urllib.request.Request(at["url"], json.dumps(body).encode(), head), timeout=60) as r:
            self.session = r.headers.get("Mcp-Session-Id") or self.session
            d = r.read()
        return json.loads(d) if d.strip() else None

    def tool(self, name, **a):
        if not self.session:
            self.ask("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}})
            self.ask("notifications/initialized", {})
        r = self.ask("tools/call", {"name": name, "arguments": a}).get("result", {})
        return json.loads("".join(c.get("text", "") for c in r.get("content", [])))


asked = Asked()


def layers():
    return [l["path"].split("/")[-1] for l in asked.tool("prim_find", prim_type="Layer", limit=50)["matches"]]


def now():
    return asked.tool("selection_get")


try:
    window = ""

    def there():
        global window
        window = (do("search", "--onlyvisible", "--pid", program.pid) or "").split("\n")[0]
        return window or program.poll() is not None

    until(there, 90)
    if not step("a window opens", bool(window), f"after {time.time() - started:.1f} s"):
        raise SystemExit
    do("windowsize", window, 1600, 1000, "windowmove", window, 0, 0, "windowfocus", window)
    step("the project is open", until(lambda: len(layers()) == 4, 60), layers() if asked.place() else "no endpoint")
    step("it is named in the title", until(lambda: "work.aep" in do("getwindowname", window)), do("getwindowname", window))
    time.sleep(2)
    shot("1-open")
    key("Return")  # a notice about the conversion, if there is one
    time.sleep(0.5)

    do("mousemove", 200, 813, "click", 1)
    step("a click selects a layer", until(lambda: len(now().get("layers") or []) == 1), now().get("layers"))
    before = layers()
    key("ctrl+d")
    step("Ctrl+D makes another layer", until(lambda: len(layers()) == len(before) + 1), len(layers()))
    key("ctrl+z")
    step("Ctrl+Z takes it back", until(lambda: layers() == before), len(layers()))
    for keys, frame in (("Page_Down", 1), ("shift+Page_Down", 11), ("Page_Up", 10), ("Home", 0), ("End", 23), ("Home", 0)):
        key(keys)
        step(f"{keys} goes to frame {frame}", until(lambda: now().get("frame") == frame, 5), now().get("frame"))
    key("t")
    time.sleep(0.6)
    shot("2-opacity")
    step("T shows the layer's opacity", differ("1-open", "2-opacity", "700x180+0+800") > 0.001)
    key("space")
    step("Space plays", until(lambda: (now().get("frame") or 0) > 0, 20), now().get("frame"))
    key("space")
    time.sleep(0.5)
    key("Home")

    # Effect Controls, out of the main window and back. To the left at the end: the new window opens under the pointer.
    do("mousemove", 200, 813, "click", 1)
    drag((155, 99), (1100, 460), (1000, 400), hold="ctrl")
    if step("a panel is pulled out into its own window with Ctrl", until(lambda: len(windows()) == 2), len(windows())):
        panel = next(w for w in windows() if w != window)
        time.sleep(1)
        shot("3-out")
        drag((324, 600), (424, 600))
        time.sleep(1)
        shot("4-wider")
        step("the next drag moves a divider", differ("3-out", "4-wider", "300x20+200+600") > 0.001)
        do("mousemove", place(panel)[0] + 100, place(panel)[1] + 300, "click", 1)
        do("click", 3)
        step("its menu, larger than itself, has a window", until(lambda: len(windows()) == 3), len(windows()))
        time.sleep(0.5)
        shot("5-menu")
        key("Escape")
        step("Escape closes the menu", until(lambda: len(windows()) == 2), len(windows()))
        count = len(layers())
        key("ctrl+x")
        step("Ctrl+X in the panel cuts the layer", until(lambda: len(layers()) == count - 1), len(layers()))
        key("ctrl+z")
        step("Ctrl+Z in the panel brings it back", until(lambda: len(layers()) == count), len(layers()))
        x, y = place(panel)
        drag((x + 60, y + 12), (x - 40, y + 92), hold="ctrl")
        drag((x - 40, y + 92), (x + 160, y + 52), hold="ctrl")
        time.sleep(1)
        moved = [now - before for now, before in zip(place(panel), (x, y))]
        step("a panel can be taken again before the mouse moves", moved == [100, 40], moved)
        x, y = place(panel)
        drag((x + 60, y + 12), (300, 450), (200, 400))
        step("the panel docks again", until(lambda: len(windows()) == 1), len(windows()))
        time.sleep(1)
        shot("6-docked")

    saved = work.stat().st_mtime
    key("ctrl+s")
    step("Ctrl+S saves", until(lambda: work.stat().st_mtime > saved, 20))
    time.sleep(1)
    shot("7-saved")
    key("ctrl+q")
    try:
        end = program.wait(20)
        step("Ctrl+Q ends it", end == 0, end)
    except subprocess.TimeoutExpired:
        shot("8-still-open")
        step("Ctrl+Q ends it", False, "it is still open")
finally:
    if program.poll() is None:
        program.kill()
        program.wait()
    for p in (manager, screen):
        p.terminate()
        p.wait()
    crashes = glob.glob(f"{home}/**/crashes/crash-*", recursive=True)
    step("no crash was reported", not crashes, " ".join(os.path.basename(c) for c in crashes))
    left = glob.glob(f"{home}/**/session-running", recursive=True)
    step("nothing is left of the session", not left)
sys.exit(1 if failed else 0)
