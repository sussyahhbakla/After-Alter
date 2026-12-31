"""The windows of the system that BAE opens (Save As, Open, Import, Choose Folder …), while a plug-in that stays has a
window over BAE's and asks BAE for something all the time (Windows).

    python tools/windows/system_windows.py path/to/bae.exe out_folder project.aep --plugin path/to/stays.dll [--bare | --stuck] [--only save,open]

Windows puts the keyboard and the mouse of BAE, of that plug-in and of the system's window into one queue: when one of
them does not look at it, nobody gets anything (#3269, #3219). The plug-in is one of BAE's own (`crates/bae-aex-runner/
examples/stays.rs`), `--bare`: without a window. Takes the keyboard: only for a computer nobody uses. Prints a RESULT
line for each window: whether it answers all the time, and is gone after Esc; ends with 1 where one does not.
`--stuck`: the plug-in takes the keyboard and hangs instead, and BAE asks whether to end it.
"""

import argparse
import glob
import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import C, Bae, Results, U, W, until, write  # noqa: E402
from plugin_menus import says_what_it_is  # noqa: E402
from press_keys import press  # noqa: E402
from use_mouse import Mouse  # noqa: E402

U.GetDlgItem.argtypes, U.GetDlgItem.restype = [W.HWND, C.c_int], W.HWND
U.GetForegroundWindow.restype = W.HWND
U.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, C.POINTER(C.c_size_t)]
SCENE = """var c = app.project.items.addComp("Windows", 320, 180, 1, 2, 25); var l = c.layers.addSolid([1, 0, 0], "Red", 100, 80, 1);
c.openInViewer(); l.selected = true; c.name;"""
FIND_IT = """var c; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "Windows") c = app.project.item(i); """


def answers(window):
    """Whether a window looks at its messages now."""
    got = C.c_size_t()
    return bool(U.SendMessageTimeoutW(window, 0, 0, 0, 2, 1000, C.byref(got)))


def stacks(out, name, pids):
    """What the threads of these processes are at, by the system's debugger."""
    for cdb in glob.glob("C:/Program Files (x86)/Windows Kits/10/Debuggers/x64/cdb.exe"):
        for pid in pids:
            with open(os.path.join(out, f"stacks-{name}-{pid}.txt"), "w") as file:
                symbols = "srv*C:\\\\symbols*https://msdl.microsoft.com/download/symbols"
                subprocess.run([cdb, "-p", str(pid), "-pv", "-y", symbols, "-c", "~*k 40; qd"], stdout=file, stderr=file)


def begins(log):
    """Tells the plug-in to begin."""
    with open(os.path.splitext(log)[0] + ".go", "w") as file:
        file.write("go")


def hangs(bae, d, results, log):
    """The plug-in takes the keyboard and hangs: the user is asked, ends it, and BAE has its clicks again."""
    layer = until(lambda: d.layer("Red"), 15, "layer in the Timeline")

    def clicks():
        """Whether a click on the layer selects it."""
        d.script(FIND_IT + 'c.layer("Red").selected = false; "";')
        d.hand.click(layer)
        time.sleep(2)
        return '"result":"true"' in d.script(FIND_IT + 'String(c.layer("Red").selected);')

    results.add(clicks(), "stuck: a click selects a layer")
    begins(log)
    until(lambda: os.path.exists(log) and "window" in open(log, encoding="utf-8").read().split("\n"), 30, "its window")
    time.sleep(2)
    results.add(not clicks(), "stuck: while it hangs a click does nothing")
    began = time.time()
    asked = until(bae.dialog, 60, None)
    results.add(asked, f"stuck: the user is asked, after {time.time() - began:.0f} s")
    if not asked:
        name, pid = C.create_unicode_buffer(64), W.DWORD()
        U.GetClassNameW(W.HWND(U.GetForegroundWindow()), name, 64)
        U.GetWindowThreadProcessId(W.HWND(U.GetForegroundWindow()), C.byref(pid))
        print("    in front:", name.value, pid.value, "BAE is", bae.process.pid)
    bae.shot("asked")
    if asked:
        # (IDYES)
        yes, place = U.GetDlgItem(asked, 6), W.RECT()
        U.GetWindowRect(yes, C.byref(place))
        d.hand.click(((place.left + place.right) / 2, (place.top + place.bottom) / 2))
        results.add(until(lambda: not bae.dialog(), 8, None), "stuck: Yes, it is to end")
        results.add(until(lambda: U.GetForegroundWindow() == bae.window, 10, None), "stuck: BAE is in front")
    results.add(clicks(), "stuck: BAE has its clicks again")
    bae.shot("ended")
    results.end(bae)


def really(bae, d, results, project, out, choose):
    """Save, Save As and Choose Folder, each to its end: the files are there, and the folder is taken."""

    def answered(keys, text, what, enters=1):
        bae.front()
        keys()
        if not results_of(until(bae.dialog, 25, None), what + ": the system's window opens"):
            return
        time.sleep(2)
        write(text)
        time.sleep(1)
        bae.shot("answer " + what)
        for _ in range(enters):
            press("Enter")
            time.sleep(2)
        results_of(until(lambda: not bae.dialog(), 15, None), what + ": Enter closes it")

    def results_of(good, text):
        results.add(good, text)
        return good

    def written(path, since=0):
        return until(lambda: os.path.exists(path) and os.path.getsize(path) > 0 and os.path.getmtime(path) > since,
                     40, None)

    second, third, folder = (os.path.join(out, name) for name in ("saved as.aep", "saved.bae", "a folder"))
    os.makedirs(folder, exist_ok=True)
    before = time.time()
    bae.front()
    press("Ctrl+S")
    results.add(written(project, before - 2), "save: the project that was opened is written again, without a question")
    bae.shot("saved")
    d.script('app.project.activeItem.layer(1).name = "Changed"; "";')
    answered(lambda: press("Ctrl+Shift+S"), second, "save as")
    results.add(written(second), "save as: the file is there")
    # A new project has no file yet.
    bae.front()
    press("Ctrl+Alt+N")
    until(lambda: "Windows" not in d.script("var o = []; for (var i = 1; i <= app.project.numItems; i++) o.push(app.project.item(i).name); o.join();"), 30, None)
    d.script(SCENE)
    answered(lambda: press("Ctrl+S"), third, "save a new one")
    results.add(written(third), "save a new one: the file is there")
    d.settle()
    bae.shot("saved as")
    # (The first Enter goes into the folder, the second one takes it.)
    answered(choose, folder, "choose folder", 2)
    results.add(until(lambda: d.rects(r"\\a folder\\BAE Preview Frames$"), 15, None), "choose folder: Preferences have it")
    bae.shot("chosen")
    press("Esc")


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser()
    p.add_argument("exe")
    p.add_argument("out")
    p.add_argument("project")
    p.add_argument("--plugin", required=True)
    p.add_argument("--bare", action="store_true")
    p.add_argument("--only", default="")
    p.add_argument("--stuck", action="store_true")
    a = p.parse_args()
    out = os.path.abspath(a.out)
    plugins, log = os.path.join(out, "Plug-ins"), os.path.join(out, "plugin.txt")
    shutil.rmtree(plugins, ignore_errors=True)
    os.makedirs(plugins)
    installed = os.path.join(plugins, "stays.aex")
    shutil.copy(a.plugin, installed)
    says_what_it_is(installed)
    os.environ.update(BAE_AEX_PLUGIN_PATH=plugins, BAE_AEX_ONLY_PLUGIN_PATH="1", BAE_TEST_STAYS=log,
                      BAE_TEST_STAYS_ASKS="stuck" if a.stuck else "bare" if a.bare else "window")
    results = Results()
    bae = Bae(os.path.abspath(a.exe), out, {"previews.cache_frames_when_idle": False,
                                            "appearance.use_system_color_picker": True}, "info")
    until(bae.endpoint, 60, "endpoint")

    def asked():
        return open(log, encoding="utf-8").read().count("script 0") if os.path.exists(log) else 0

    bae.front()
    d = Mouse(bae, "")
    print("comps:", d.open(os.path.abspath(a.project)))
    print("scene:", d.script(SCENE)[:200])
    d.pace()
    if a.stuck:
        hangs(bae, d, results, log)
    begins(log)
    results.add(until(lambda: asked() > 20, 90, None), f"the plug-in stays and asks: {asked()} times")

    def click(name):
        found = until(lambda: d.rects(name), 15, None)
        if found:
            left, top, right, bottom = found[0]
            d.hand.click(((left + right) / 2, (top + bottom) / 2))
        else:
            print("no", name, "in", sorted({n for n, *_ in d.panels.read()})[:150])

    def preferences(page, button):
        def opens():
            d.menu("Edit", "Preferences", page)
            click(button)
        return opens

    def color():
        d.menu("Layer", "Layer Settings")
        click("^Solid Color$")

    def closes():
        """BAE's own dialog behind the system's window."""
        for _ in range(3):
            if d.rects("^Cancel$"):
                press("Esc")
                d.settle()

    places = (
        ("save as", lambda: press("Ctrl+Shift+S")),
        ("open", lambda: press("Ctrl+O")),
        ("import", lambda: press("Ctrl+I")),
        ("disk cache", preferences("Disk...", "^Choose Folder...$")),
        ("skin in", preferences("Appearance...", "^Import Skin...$")),
        ("skin out", preferences("Appearance...", "^Export Skin...$")),
        ("folders", preferences("Plug-in & Script Folders...", "^Add Folder...$")),
        ("color", color),
    )
    for name, opens in places:
        if a.only and name not in a.only.split(","):
            continue
        bae.front()
        time.sleep(1)
        before = asked()
        try:
            opens()
        except AssertionError as e:
            print("   ", name, repr(e)[:200])
        window = until(bae.dialog, 25, None)
        results.add(window, f"{name}: the system's window opens")
        if not window:
            bae.shot("no " + name)
            if not answers(bae.window):
                stacks(out, name, [bae.process.pid])
                break
            closes()
            continue
        quick = 0
        for _ in range(12):
            began = time.time()
            quick += answers(window) and time.time() - began < 0.4
            time.sleep(0.4)
        bae.shot(name)
        results.add(quick >= 11, f"{name}: it answers: {quick} times of 12; the plug-in got {asked() - before} answers meanwhile")
        if quick < 11:
            found = subprocess.run(["powershell", "-c", "(Get-Process bae-aex-runner).Id"], capture_output=True, text=True)
            stacks(out, name, [bae.process.pid, *found.stdout.split()])
        press("Esc")
        gone = until(lambda: not bae.dialog(), 8, None)
        results.add(gone, f"{name}: Esc closes it")
        if not gone:
            break
        now = asked()
        results.add(until(lambda: asked() > now + 5, 15, None), f"{name}: the plug-in gets its answers again")
        results.add(answers(bae.window), f"{name}: BAE goes on")
        closes()
    if not a.only or "really" in a.only:
        really(bae, d, results, os.path.abspath(a.project), out, preferences("Disk...", "^Choose Folder...$"))
    results.end(bae)


if __name__ == "__main__":
    main()
