"""The plug-in market in the real window without a connection, and then with one (Windows).

    python tools/windows/plugin_market.py path/to/bae.exe out_folder project.aep

The system's firewall keeps curl from the net, as where GitHub cannot be reached. The market shows what BAE
came with (the folder `market` beside bae.exe): all of it, with pictures and a line that says how old it is.
An effect, a set of presets and a script are installed and used, then switched off and removed. When the
firewall lets curl through again, the catalog of the net takes its place without a click. At last a BAE
without that folder installs an effect from the net, on the command line: its log says from where.

The market's window is one of its own, and what is in it is read as the panels are. Takes the keyboard and
the pointer: only for a computer nobody uses. Needs to be run as administrator, for the firewall.
"""

import ctypes as C
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.request
from ctypes import wintypes as W

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import Bae, Results, U, until  # noqa: E402
from presets import ask, has  # noqa: E402
from use_mouse import FIND, RIGHT, VIEWER, Mouse, picked  # noqa: E402

RULE = "BAE test: curl has no net"
HERE = os.path.dirname(os.path.abspath(__file__))
# As the program makes it, from what the repository is called.
with open(os.path.join(HERE, "..", "..", "crates", "bae-platform", "src", "links.rs"), encoding="utf-8") as links:
    REPOSITORY = re.search(r'REPOSITORY: &str = "https://github\.com/([^"]+)"', links.read())[1]
CATALOG = f"https://raw.githubusercontent.com/{REPOSITORY}/market-catalog/catalog.signed"
AWAY = r"^GitHub cannot be reached now\. This is the list of \d{4}-\d\d-\d\d\.$"
STARTS = FIND.split("\n")[0] + """
var s = []; for (var i = 1; i <= c.numLayers; i++) s.push(c.layer(i).name + " " + c.layer(i).startTime.toFixed(2)); s.join();"""


def connection(on):
    """Lets curl to the net, or keeps it away. Whether that is so now."""
    make = f"New-NetFirewallRule -DisplayName '{RULE}' -Direction Outbound -Action Block " \
           "-Program \"$env:SystemRoot\\System32\\curl.exe\" | Out-Null"
    take = f"Remove-NetFirewallRule -DisplayName '{RULE}' -ErrorAction SilentlyContinue"
    said = subprocess.run(["powershell", "-NoProfile", "-Command", take + ("" if on else "; " + make)],
                          capture_output=True, text=True)
    if said.stderr:
        print(said.stderr[:500], flush=True)
    curl = os.path.join(os.environ["SystemRoot"], "System32", "curl.exe")
    there = subprocess.run([curl, "-q", "-s", "-f", "-o", "NUL", "--connect-timeout", "8", CATALOG]).returncode == 0
    return there == on


# What is always in the market, in either language.
ALL, FILE = "^(All Plug-ins|全部插件)$", "^(Install from File|从文件安装)"


class Market(Mouse):
    """The mouse, and the windows of floating panels beside BAE's own."""

    def __init__(self, bae, picture):
        super().__init__(bae, picture)
        once = self.panels.once
        self.panels.once = lambda: once() + [n for w in self.floating() for n in self.inside(w)]

    def floating(self):
        found = []

        def each(window, _):
            pid = W.DWORD()
            U.GetWindowThreadProcessId(window, C.byref(pid))
            r = W.RECT()
            U.GetWindowRect(window, C.byref(r))
            if pid.value == self.bae.process.pid and window != self.bae.window and U.IsWindowVisible(window) and r.right - r.left > 300:
                found.append(window)
            return True

        U.EnumWindows(C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)(each), 0)
        return found

    def open_market(self):
        if not self.rects(ALL):
            self.menu("Window", "Plug-in Market")
        assert until(lambda: self.rects(ALL), 30, None), "no market"

    def close_market(self):
        """With the cross of its window: that is the system's, or BAE draws the window into its own where
        there is no graphics card."""
        for window in self.floating():
            U.PostMessageW(window, 0x0010, 0, 0)
        if self.rects(ALL) and not self.floating():
            left, top, right, bottom = self.rect("^Plug-in Market.*Close$")
            self.hand.click(((left + right) / 2, (top + bottom) / 2))
        gone = until(lambda: not self.rects(ALL), 20, None)
        assert gone, f"the market does not close: {sorted(self.names('.'))[:80]}"
        self.bae.front()

    def names(self, pattern):
        return {n[0] for n in self.panels.read() if re.search(pattern, n[0])}

    def cards(self):
        """The middle of where the cards are, or what is installed: right of the categories, below the field."""
        left = self.rect(ALL)
        right = self.rect(FILE)
        return ((left[2] + right[2]) / 2, right[3] + 260)

    def shown(self, pattern):
        """The first thing named so that can be clicked: of the cards some are above or below what is seen."""
        left, right = self.rect(ALL), self.rect(FILE)
        for box in self.rects(pattern):
            card = box[0] > left[2] and box[1] > right[3]
            # (The market is 720 points high.)
            if not card or box[1] > right[3] + 50 and box[3] < left[1] + 690:
                return box
        return None

    def push(self, pattern):
        """Clicks what is named so, scrolling to it if it is a card farther down."""
        for turn in range(24):
            box = self.shown(pattern)
            if box:
                left, top, right, bottom = box
                self.hand.click(((left + right) / 2, (top + bottom) / 2))
                self.settle()
                return True
            self.hand.wheel(self.cards(), 40 if turn == 0 else -2)
            self.settle(3)
        print("the market names:", sorted(self.names("^(Install|Allow|Remove|Enabled|安装|同意|卸载|启用|停用)")), flush=True)
        self.bae.shot("without " + re.sub(r"\W+", " ", pattern).strip())
        return False


def installed(bae, plugin):
    return glob.glob(os.path.join(bae.home, "**", plugin, "*", "bae-plugin.toml"), recursive=True)


def viewer(d):
    from PIL import ImageGrab

    return ImageGrab.grab().crop([int(v) for v in d.part(VIEWER)])


def red(d):
    """How many pixels of the composition are the red of the solid."""
    return sum(1 for p in viewer(d).convert("RGB").getdata() if p[0] > 230 and p[1] < 30 and p[2] < 30)


def steps(bae, project, picture, results):
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    d = Market(bae, picture)
    print("comps:", d.open(project))
    bae.front()
    d.scene()
    until(lambda: d.rects("“Blue” · Duration Bar$"), 30, "layer in the Timeline")
    d.ready()

    # What there is without a connection.
    d.open_market()
    line = until(lambda: d.names(AWAY), 60, None)
    d.settle()
    bae.shot("without a connection")
    results.add(bool(line), f"without a connection a line says of when the list is: {line}")
    seen = set()
    d.hand.wheel(d.cards(), 40)
    for _ in range(14):
        d.settle(3)
        seen |= {n[len("Install "):] for n in d.names("^Install (?!from )")}
        d.hand.wheel(d.cards(), -3)
    bae.shot("the end of the list")
    # (Its effects and presets are not to be installed: they are part of it.)
    results.add(len(seen) == 6, f"all of what BAE came with is there: {len(seen)}: {sorted(seen)}")

    # A template and a script.
    for name, plugin in (("Lower Thirds", "org.bae.lower-thirds"), ("Stagger Layers", "org.bae.stagger")):
        d.push(f"^Install {name}$")
        if plugin == "org.bae.stagger":
            asked = until(lambda: d.rects("^Allow and Install$"), 30, None)
            d.settle()
            bae.shot("asked about the script")
            results.add(bool(asked) and not installed(bae, plugin), "what a script could do is asked about before it is installed")
            d.push("^Allow and Install$")
        there = until(lambda: installed(bae, plugin) and not d.rects(f"^(Install|Stop) {name}$"), 60, None)
        results.add(bool(there), f"{name} is installed")
    d.settle()
    bae.shot("installed two")
    d.close_market()

    # They are used.
    d.ready(picked("Red"))
    # (The picture is behind: the market is still to be seen for a while.)
    plain = until(lambda: red(d), 60, None) or 0
    d.menu("Effect", "Stylize", "Halftone")
    until(lambda: "Halftone" in has(d, "Red"), 30, None)
    # (In its own inks there is no red.)
    until(lambda: red(d) < plain / 10, 60, None)
    d.settle()
    bae.shot("halftone")
    results.add("Halftone" in has(d, "Red") and red(d) < plain / 10, f"the effect is in the menu, and it draws: red {plain} to {red(d)}, {has(d, 'Red')}")
    d.ready(picked("Green"))
    empty = has(d, "Green")
    d.find_effect("Rise In")
    d.hand.click(d.middle("^Rise In$", RIGHT), times=2)
    d.settle()
    bae.shot("a preset")
    results.add(has(d, "Green") != empty, f"a preset is found, and a layer has it: {empty} to {has(d, 'Green')}")
    d.ready("; ".join(picked(n) for n in ("Red", "Green", "Blue")))
    before = ask(d, STARTS)
    d.menu("Animation", "Script Tools", "Stagger Down by One Frame")
    moved = until(lambda: ask(d, STARTS) != before, 30, None)
    bae.shot("staggered")
    results.add(bool(moved), f"the script is in the menu, and moves the layers: {before} to {ask(d, STARTS)}")

    # Switched off, and removed.
    d.ready(picked("Red"))
    d.open_market()
    d.push("^Installed$")
    d.push("^Enabled Halftone$")

    def off():
        found = glob.glob(os.path.join(bae.home, "**", "plugins.json"), recursive=True)
        return any("org.bae.halftone" in str(json.load(open(f, encoding="utf-8")).get("data", {}).get("disabled")) for f in found)

    results.add(bool(until(off, 30, None)), "the effect is switched off")
    d.settle()
    bae.shot("switched off")
    for name, plugin in (("Lower Thirds", "org.bae.lower-thirds"), ("Stagger Layers", "org.bae.stagger")):
        d.push(f"^Remove\\.\\.\\. {re.escape(name)}$")
        d.push(f"^Remove {re.escape(name)}$")
        gone = until(lambda: not installed(bae, plugin), 30, None)
        results.add(bool(gone), f"{name} is removed")
    d.close_market()
    until(lambda: red(d) > plain / 2, 60, None)
    bae.shot("without the effect")
    results.add(bool(until(lambda: red(d) > plain / 2, 60, None)), f"the layer is drawn without the effect now: red {red(d)}")
    results.add("Halftone" in has(d, "Red"), "and still has it, for when it is there again")

    # The connection is back. Nobody clicks anything.
    d.open_market()
    d.push("^All Plug-ins$")
    kept = lambda: glob.glob(os.path.join(bae.home, "**", "market", "catalog.signed"), recursive=True)  # noqa: E731
    results.add(not kept(), "nothing came from the net until now")
    results.add(connection(True), "the firewall lets curl through again")
    gone = until(lambda: kept() and not d.names(AWAY), 150, None)
    # (Without a graphics card the picture is seconds behind what the window says of itself.)
    time.sleep(10)
    d.settle()
    bae.shot("with a connection")
    results.add(bool(gone), "by itself the line goes: the catalog of the net is there")
    if kept():
        with urllib.request.urlopen(CATALOG, timeout=30) as answer:
            results.add(answer.read() == open(kept()[0], "rb").read(), "it is the one that is on the net, to the byte")


def from_the_net(exe, out, results):
    """`bae plugin install` of a BAE that brought no plug-ins."""
    alone = os.path.join(out, "alone")
    shutil.rmtree(alone, ignore_errors=True)
    shutil.copytree(os.path.dirname(exe), alone, ignore=shutil.ignore_patterns("market"))
    home = os.path.join(out, "alone home")
    shutil.rmtree(home, ignore_errors=True)
    said = subprocess.run([os.path.join(alone, "bae.exe"), "--log", "info", "plugin", "install", "org.bae.halftone", "--json"],
                          capture_output=True, text=True, encoding="utf-8", errors="replace", env={**os.environ, "BAE_HOME": home}, timeout=180)
    log = said.stderr + "".join(open(f, encoding="utf-8", errors="replace").read() for f in glob.glob(os.path.join(home, "**", "*.log"), recursive=True))
    print(said.stdout[:600], "\n".join(line for line in log.splitlines() if "market" in line)[:1500], flush=True)
    results.add('"installed"' in said.stdout, "a BAE that brought no plug-ins installs one from the net")
    package = CATALOG.rsplit("/", 1)[0] + "/packages/org.bae.halftone-"
    results.add(package in log, f"it comes from {package}…")
    shutil.rmtree(alone, ignore_errors=True)


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, project = (os.path.abspath(a) for a in sys.argv[1:4])
    from PIL import Image

    picture = os.path.join(out, "picture.png")
    Image.new("RGB", (120, 90), (255, 140, 0)).save(picture)
    results = Results()
    if not os.path.isfile(os.path.join(os.path.dirname(exe), "market", "catalog.signed")):
        sys.exit("RESULT BAD this BAE did not come with a market")
    bae = None
    try:
        if not connection(False):
            sys.exit("RESULT BAD the firewall does not keep curl from the net: nothing was tried")
        bae = Bae(exe, out, {"previews.cache_frames_when_idle": False})
        steps(bae, project, picture, results)
        from_the_net(exe, out, results)
    except BaseException:
        if bae:
            bae.shot("stopped")
            bae.process.kill()
        raise
    finally:
        connection(True)
    results.end(bae)


if __name__ == "__main__":
    main()
