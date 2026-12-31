"""A general plug-in in BAE's real window (Windows): its command in the menu and what it shows, a panel of
its own, what it changes in the project by a key and by itself, and Ctrl+Z after each.

    python tools/windows/plugin_menus.py path/to/bae.exe out_folder project.aep --plugin path/to/stays.dll

The plug-in is one of BAE's own (`crates/bae-aex-runner/examples/stays.rs`): `cargo build -p bae-aex-runner
--examples` makes `target/debug/examples/stays.dll`. Takes the keyboard and the pointer: only for a computer
nobody uses. Prints a RESULT line for each thing; ends with 1 where one is not as it should be.
"""

import argparse
import ctypes as C
import json
import os
import shutil
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import K, Bae, Results, U, W, until, write  # noqa: E402
from press_keys import VK, press, send  # noqa: E402
from use_mouse import FIND, Mouse, picked  # noqa: E402

U.GetMenu.restype = U.GetSubMenu.restype = W.HMENU
U.GetMenu.argtypes = [W.HWND]
U.GetSubMenu.argtypes = [W.HMENU, C.c_int]
U.GetMenuItemCount.argtypes = [W.HMENU]
U.GetMenuStringW.argtypes = [W.HMENU, W.UINT, W.LPWSTR, C.c_int, W.UINT]
U.GetMenuState.argtypes = [W.HMENU, W.UINT, W.UINT]
K.BeginUpdateResourceW.restype = C.c_void_p
K.BeginUpdateResourceW.argtypes = [W.LPCWSTR, W.BOOL]
K.UpdateResourceW.argtypes = [C.c_void_p, W.LPCWSTR, C.c_void_p, W.WORD, C.c_char_p, W.DWORD]
K.EndUpdateResourceW.argtypes = [C.c_void_p, W.BOOL]
COMMAND, PANEL = "BAE Stays", "Another name"
# (Without a hand on what is selected.)
LAYERS = """var o = [], c; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "MOUSE") c = app.project.item(i);
for (var i = 1; i <= c.numLayers; i++) o.push(c.layer(i).name + " " + (c.layer(i).property("Effects") ? c.layer(i).property("Effects").numProperties : 0) + " label " + c.layer(i).label); o.join(", ");"""

# (BAE's own Quick Search has the same key as the plug-in's window, and keeps it to itself.)
SETTINGS = {"previews.cache_frames_when_idle": False, "previews.quick_search_by_bae": False}


def says_what_it_is(file):
    """Gives the library the resource by which AE knows a general plug-in and where it begins."""
    text = lambda s: bytes([len(s)]) + s.encode()  # noqa: E731
    parts = [(b"kind", b"xgEA"), (b"name", text(COMMAND)), (b"catg", text("General Plugin")), (b"8664", b"GeneralMain\0")]
    told = b"\1\0" + bytes(4) + len(parts).to_bytes(4, "little")
    for key, data in parts:
        told += b"MIB8" + key[::-1] + bytes(4) + len(data).to_bytes(4, "little") + data + bytes(-len(data) % 4)
    update = K.BeginUpdateResourceW(file, False)
    assert update, C.get_last_error()
    assert K.UpdateResourceW(update, "PIPL", 16000, 1033, told, len(told)), C.get_last_error()
    assert K.EndUpdateResourceW(update, False), C.get_last_error()


def in_the_menus(window):
    """Where the command is in the menu bar, and whether it has its mark and can be chosen; None: nowhere."""

    def named(menu, i):
        name = C.create_unicode_buffer(200)
        U.GetMenuStringW(menu, i, name, 200, 0x400)
        return name.value.partition("\t")[0]

    def look(menu, path):
        for i in range(max(0, U.GetMenuItemCount(menu))):
            below, name = U.GetSubMenu(menu, i), named(menu, i)
            if below:
                found = look(below, [*path, name.replace("&", "")])
                if found:
                    return found
            elif name == COMMAND:
                state = U.GetMenuState(menu, i, 0x400)
                return " > ".join(path), bool(state & 8), not state & 3
        return None

    return look(U.GetMenu(window), [])


def windows_called(title):
    """The windows that can be seen and are called so."""
    found = []

    def each(window, _):
        name = C.create_unicode_buffer(200)
        U.GetWindowTextW(window, name, 200)
        if U.IsWindowVisible(window) and name.value == title:
            found.append(window)
        return True

    U.EnumWindows(C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)(each), 0)
    return found


def first_of(window, menu):
    """The name of the first item of a menu of the menu bar."""
    bar = U.GetMenu(window)
    for i in range(max(0, U.GetMenuItemCount(bar))):
        name = C.create_unicode_buffer(200)
        U.GetMenuStringW(bar, i, name, 200, 0x400)
        if name.value.replace("&", "") == menu:
            U.GetMenuStringW(U.GetSubMenu(bar, i), 0, name, 200, 0x400)
            return name.value.partition("\t")[0]
    return None


def only_a_command(exe, out, project, picture, log, results):
    """The plug-in with nothing but a command at the top of the Window menu that opens its own window: it is
    started for it, and only then. A new BAE, which knows of the command from the first time it read the plug-in."""
    os.environ["BAE_TEST_STAYS_COMMAND"] = "1"
    home, add = None, results.add
    for time_ in ("the first start", "the next start"):
        if os.path.exists(log):
            os.remove(log)
        bae = Bae(exe, out, SETTINGS if home is None else None, "info", home)
        home = bae.home
        until(bae.endpoint, 60, "endpoint")
        bae.prepared()
        there = until(lambda: in_the_menus(bae.window), 90, None)
        add(there == ("Window", False, True), f"only a command, {time_}: it is in the menu: {there}")
        add(first_of(bae.window, "Window") == COMMAND, f"only a command, {time_}: at the top: {first_of(bae.window, 'Window')!r}")
        started = said_in(log).count("program")
        add(started == (time_ == "the first start"), f"only a command, {time_}: the plug-in was started {started} times to know that")
        if time_ == "the first start":
            bae.process.kill()
            bae.process.wait()
            time.sleep(1)
    bae.front()
    d = Mouse(bae, picture)
    print("comps:", d.open(project))
    bae.front()
    d.scene()
    until(lambda: d.rects("“Blue” · Duration Bar$"), 30, "layer in the Timeline")
    d.ready(picked("Blue"))
    was = d.script(LAYERS)
    d.menu("Window", COMMAND)
    window = until(lambda: windows_called("BaeTestStays"), 40, None)
    bae.shot("own window")
    add(window, f"only a command: chosen, the plug-in starts and opens its window: {said_in(log)}")
    if window:
        add(until(lambda: U.GetForegroundWindow() == window[0], 10, None), "only a command: its window has the keys")
        write("fill\r")
        until(lambda: d.script(LAYERS) != was, 30, None)
        add("Blue 1" in d.script(LAYERS), f"only a command: what is typed there puts an effect on: {said_in(log)[-3:]}")
        d.settle()
        bae.front()
        d.menu("Window", COMMAND)
        add(until(lambda: said_in(log).count("window") == 2, 20, None), "only a command: chosen again, it opens again")
        add(said_in(log).count("program") == 1, "only a command: in the same process")
    return bae


def said_in(log):
    text = open(log, encoding="utf-8").read() if os.path.exists(log) else ""
    return [line.split(" ")[0] if line.startswith("program ") else line for line in text.splitlines()]


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser()
    p.add_argument("exe")
    p.add_argument("out")
    p.add_argument("project")
    p.add_argument("--plugin", required=True)
    a = p.parse_args()
    from PIL import Image

    out = os.path.abspath(a.out)
    plugins, log = os.path.join(out, "Plug-ins"), os.path.join(out, "plugin.txt")
    shutil.rmtree(plugins, ignore_errors=True)
    os.makedirs(plugins)
    installed = os.path.join(plugins, "stays.aex")
    shutil.copy(a.plugin, installed)
    says_what_it_is(installed)
    picture = os.path.join(out, "picture.png")
    Image.new("RGB", (120, 90), (255, 140, 0)).save(picture)
    os.environ.update(BAE_AEX_PLUGIN_PATH=plugins, BAE_AEX_ONLY_PLUGIN_PATH="1", BAE_TEST_STAYS=log)
    if os.path.exists(log):
        os.remove(log)
    results = Results()
    add = results.add
    bae = Bae(os.path.abspath(a.exe), out, SETTINGS, "info")
    until(bae.endpoint, 60, "endpoint")
    bae.prepared()
    bae.front()
    d = Mouse(bae, picture)

    def said():
        text = open(log, encoding="utf-8").read() if os.path.exists(log) else ""
        return [line for line in text.splitlines() if line != "idle"]

    def hears(line, seconds=30):
        return bool(until(lambda: line in said(), seconds, None))

    def ours():
        return U.GetForegroundWindow() == bae.window

    def layers():
        return d.script(LAYERS).partition('"result":"')[2].partition('"')[0]

    def undone(what, was):
        """One Ctrl+Z, in BAE's window."""
        add(until(ours, 15, None), f"{what}: BAE has the keys again")
        changed = layers()
        press("Ctrl+Z")
        back = until(lambda: layers() == was, 20, None)
        d.settle()
        bae.shot(what + " undone")
        add(back, f"{what}: one Ctrl+Z takes it back: {changed!r} to {layers()!r}")

    print("comps:", d.open(os.path.abspath(a.project)))
    bae.front()
    d.scene()
    until(lambda: d.rects("“Blue” · Duration Bar$"), 30, "layer in the Timeline")
    d.ready()

    # Its command.
    there = until(lambda: in_the_menus(bae.window), 90, None)
    add(there == ("Window", False, True), f"menu: the command is there, by its name, without a mark: {there}")
    d.menu("Window", COMMAND)
    add(hears("panel 7 true"), f"panel: the plug-in fills it: {said()[-3:]}")
    add(hears("command 0 true"), "menu: the plug-in is told that its command was chosen")
    panel = until(lambda: windows_called(PANEL), 20, None)
    bae.shot("panel")
    add(panel, "panel: it is there and has the name the plug-in gave it")
    marked = until(lambda: (in_the_menus(bae.window) or (0, 0))[1], 20, None)
    add(marked, "menu: the command has its mark while the panel is there")
    # The window behind it goes on.
    bae.front()
    d.ready(picked("Red"))
    add(json.loads(d.selection())["layers"], "panel: BAE goes on behind it")
    d.menu("Window", COMMAND)
    add(hears("command 0 false"), f"menu: chosen again, it closes the panel: {said()[-3:]}")
    add(until(lambda: not windows_called(PANEL), 20, None), "panel: it is gone")
    add(until(lambda: (in_the_menus(bae.window) or (0, 1))[1] is False, 20, None), "menu: and so is the mark")

    # What it changes by a key of its own, as FX Console does.
    bae.front()
    d.ready(picked("Blue"))
    was = layers()
    # (Held as long as a hand does: the plug-in looks at the keys some thirty times a second.)
    for up in (False, True):
        for key in (("Ctrl", "Space"), ("Space", "Ctrl"))[up]:
            send(VK[key], up)
            time.sleep(0.05)
        time.sleep(0.1)
    add(hears("window"), "key: Ctrl+Space opens the plug-in's window")
    time.sleep(1)
    write("fill\r")
    put = until(lambda: [s for s in said() if s.startswith("applied")], 30, None)
    add(put and put[0].endswith(" 0"), f"key: it puts an effect on: {said()[-3:]}")
    until(lambda: layers() != was, 20, None)
    d.settle()
    bae.shot("effect")
    add("Blue 1" in layers(), f"key: the layer has it: {layers()!r}")
    undone("key", was)

    # What it changes by itself, in its idle time.
    was = layers()
    source = FIND.replace("\n", " ") + ' app.beginUndoGroup("Renamed"); c.layer("Blue").name = "Named By It"; c.layer("Named By It").label = 3; app.endUndoGroup(); "done"'
    with open(log + ".new", "w", encoding="utf-8") as file:
        file.write("script " + source)
    os.replace(log + ".new", os.path.splitext(log)[0] + ".do")
    add(hears("script 0 done"), f"idle: its script runs: {said()[-1:]}")
    until(lambda: layers() != was, 20, None)
    d.settle()
    bae.shot("script")
    add("Named By It" in layers(), f"idle: the project has the change: {layers()!r}")
    undone("idle", was)

    add(bae.process.poll() is None, "BAE is there")
    # Closed as a person closes it; what it asks about the project is answered.
    U.PostMessageW(bae.window, 0x10, 0, None)
    if not until(lambda: bae.process.poll() is not None, 6, None):
        bae.shot("asks")
        save = d.rects("^Don.t Save$")
        if save:
            left, top, right, bottom = save[0]
            d.hand.click(((left + right) / 2, (top + bottom) / 2))
    add(until(lambda: bae.process.poll() is not None, 30, None), "BAE ends")
    add(hears("over", 10), "the plug-in is told that BAE ends")
    own = os.path.join(out, "command")
    os.makedirs(own, exist_ok=True)
    results.end(only_a_command(os.path.abspath(a.exe), own, os.path.abspath(a.project), picture, log, results))


if __name__ == "__main__":
    main()
