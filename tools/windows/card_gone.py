"""The graphics card is gone and does not come back: nothing is lost, and BAE says so (Windows).

    python tools/windows/card_gone.py path/to/bae.exe out_folder [untitled saved aep team no_card]

The device is removed as the system removes it (BAE_DEBUG_LOSE_CARD), and no other is found. With 0.2.7 BAE
was gone at once, without a word, and with it what was not saved. It has to say what happened in a message of
the system, end, and offer the project at the next start: one that was never saved, one with a file, an .aep,
and one that two people have open. Then a computer where BAE finds no card at all: it says that. About six
minutes. See bae_window.py: only for a computer nobody uses.
"""

import glob
import gzip
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from auto_save import Session, holds  # noqa: E402
from bae_window import ENTER, OPEN_FIRST_COMP, Bae, Results, open_project, press, until  # noqa: E402
from press_keys import Panels  # noqa: E402

SWITCH = "BAE_DEBUG_LOSE_CARD"
COMP = 'var c = app.project.items.addComp("%s", 640, 360, 1, 5, 25); c.layers.addSolid([1, 0, 0], "red", 90, 90, 1); c.openInViewer(); c.name;'
SAMPLE = os.path.join(HERE, "..", "..", "crates", "bae-interop-ae", "tests", "aep", "ae18.aep.gz")


def words(window):
    """What a message of the system says."""
    return " ".join(name for name, *_ in Panels(window).read())


class Message:
    """Finds the system's message of a process that may have no window of its own any more."""

    def __init__(self, process):
        self.process = process

    find = Bae.dialog

    def wait(self, seconds):
        return until(self.find, seconds, None)


def made_file(exe, path):
    """A project with a file, made without a window."""
    ask = ('{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},'
           '"clientInfo":{"name":"card-gone","version":"1"}}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n'
           '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"script_run","arguments":{"source":'
           '"app.project.items.addComp(\\"FIRST\\", 640, 360, 1, 5, 25).name"}}}\n')
    subprocess.run([exe, "--safe-mode", "mcp", path, "--create", "--permission", "any-layer"], input=ask.encode(), stdout=subprocess.DEVNULL, timeout=120, check=False)


def case(kind, exe, out, r):
    out = os.path.join(out, kind)
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    switch, project = os.path.join(out, "switch.txt"), os.path.join(out, "Film.bae")
    Session.home, Session.count = None, 0
    os.environ[SWITCH] = switch
    first = Session(exe, out)
    del os.environ[SWITCH]
    if kind == "untitled":
        first.new_project()
    elif kind == "aep":
        project = os.path.join(out, "Film.aep")
        with gzip.open(SAMPLE) as packed, open(project, "wb") as file:
            shutil.copyfileobj(packed, file)
        open_project(first.bae, project)
    else:
        made_file(exe, project)
        open_project(first.bae, project)
    want, second = ["UNSAVED"], None
    if kind == "team":
        home, Session.home = Session.home, None
        second = Session(exe, out)
        open_project(second.bae, project)
        print("the other one:", second.bae.tool("script_run", source=COMP % "OTHER")[:120], flush=True)
        Session.home = home
        r.add(bool(until(lambda: any("OTHER" in c for c in first.bae.comps()), 90, None)), "team: what the other one makes is there")
        want.append("OTHER")
        first.bae.front()
    print(first.bae.tool("script_run", source=COMP % "UNSAVED")[:120], flush=True)
    time.sleep(3)
    with open(switch, "w", encoding="utf-8") as file:
        file.write("gone")
    began, message = time.time(), Message(first.bae.process)
    try:
        # (Something to draw: the device is taken away after a frame.)
        first.bae.tool("script_run", source=OPEN_FIRST_COMP)
    except OSError as gone:
        print("no answer:", gone)
    window = message.wait(60)
    first.bae.shot("message")
    said = words(window) if window else ""
    r.add(bool(window), f"{kind}: it says why it ends, after {time.time() - began:.0f} s: {said[:260]!r}")
    r.add("not saved is kept" in said or "留了一份" in said, f"{kind}: and that a copy is kept")
    if window:
        press(ENTER)
    r.add(until(lambda: first.bae.process.poll() is not None, 40, None) is not None, f"{kind}: then it ends, with {first.bae.process.poll()}")
    copies = [f for f in glob.glob(os.path.join(out, "**", "*crash recovery*.bae"), recursive=True)]
    if kind != "untitled":
        r.add(os.path.isfile(project) and os.path.abspath(project) not in map(os.path.abspath, copies), f"{kind}: beside the project, not in its place")
    r.add(len(copies) == 1 and all(holds(exe, copies[0], name) for name in want), f"{kind}: the copy has {want}: {[os.path.relpath(c, out) for c in copies]}")
    if second:
        r.add(second.bae.process.poll() is None and any("UNSAVED" in c for c in second.bae.comps()), "team: the other one goes on, with all of it")
        second.kill()
    if first.bae.process.poll() is None:
        first.kill()

    again = Session(exe, out)
    asked = until(lambda: [n[0] for n in again.panels.read() if "last session" in n[0] or "上次打开" in n[0]], 30, None)
    again.bae.shot("next_start")
    r.add(bool(asked) and any("graphics driver" in a or "显卡" in a for a in asked), f"{kind}: the next start says it was the card: {asked}")
    r.add(again.button("Open Project|打开项目"), f"{kind}: and offers the project")
    r.add(bool(until(lambda: any("UNSAVED" in c for c in again.bae.comps()), 90, None)), f"{kind}: it opens with what was not saved: {again.bae.comps()}")
    time.sleep(3)
    again.bae.shot("recovered")
    again.kill()


def no_card(exe, out, r):
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "no_card.txt"), "wb") as log:
        env = {**os.environ, "BAE_HOME": os.path.join(out, "no card"), "BAE_GPU_BACKEND": "metal"}
        process = subprocess.Popen([exe], stdout=log, stderr=log, env=env)
        window = Message(process).wait(60)
        said = words(window) if window else ""
        r.add("no graphics card" in said or "能用的显卡" in said, f"no card: it says so: {said[:260]!r}")
        if window:
            press(ENTER)
        r.add(until(lambda: process.poll() is not None, 30, None) is not None, f"no card: then it ends, with {process.poll()}")
        if process.poll() is None:
            process.kill()


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, r = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), Results()
    # (run_all.py gives a project, too.)
    kinds = [kind for kind in sys.argv[3:] if not kind.endswith(".aep")]
    for kind in kinds or ["untitled", "saved", "aep", "team", "no_card"]:
        print("==", kind, flush=True)
        try:
            if kind == "no_card":
                no_card(exe, out, r)
            else:
                case(kind, exe, out, r)
        except Exception as error:  # noqa: BLE001 (the other kinds are still tried)
            r.add(False, f"{kind}: {error!r}")
    print("RESULT failed:", r.failed, flush=True)
    sys.exit(1 if r.failed else 0)


if __name__ == "__main__":
    main()
