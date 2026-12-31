"""A plug-in that needs Microsoft's runtime on a Windows without it, in the real window.

    python tools/windows/without_runtime.py path/to/bae.exe out_folder project.aep

A new Windows does not have the libraries that programs made with Visual C++ share. BAE has its own inside,
a plug-in may not. Here they are taken away from Windows and a plug-in that needs them is put into BAE's
folder: BAE starts, the line in the corner and the page Plug-in & Script Folders say which plug-in it is,
what is missing and what to install. Then they are put back, as their installer does, and Search Again
takes the plug-in. The page is looked at in English and in Chinese.

Needs rustc for the plug-in (test_plug_in.rs) and the rights to change Windows' folder. Only for a
computer that is thrown away afterwards: see bae_window.py.
"""

import os
import shutil
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import ESC, HOME_NEW_PROJECT, Results, click, press, until  # noqa: E402
from own_folders import CATEGORY, SCENE, Person, painted, plug_in  # noqa: E402

SYSTEM = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32")
# What its installer brings (what BAE looks for is a plug-in's to say).
RUNTIME = ("vcruntime140", "msvcp140", "concrt140", "vccorlib140", "vcomp140", "vcamp140", "mfc140", "msvcr120", "msvcp120")
NEEDED = "VCRUNTIME140.dll"
COLOR = (20, 200, 120)


def takes_away():
    """Takes the runtime away from Windows; what was taken."""
    # (A program that has one of them loaded goes on with it under its new name.)
    found = [os.path.join(SYSTEM, n) for n in os.listdir(SYSTEM) if n.lower().startswith(RUNTIME) and n.lower().endswith(".dll")]
    for path in found:
        subprocess.run(["takeown", "/F", path], capture_output=True, check=True)
        subprocess.run(["icacls", path, "/grant", "*S-1-5-32-544:F"], capture_output=True, check=True)
        os.rename(path, path + ".away")
    return found


def puts_back(found):
    for path in found:
        if os.path.exists(path + ".away"):
            os.rename(path + ".away", path)


def taken_from_the_list(me, row, before, seconds=60):
    """Whether the plug-in goes from the page: what a screen reader hears, and the picture where its `row` was.
    (Without a graphics card the picture is seconds behind what is heard.) What changes is written down with
    its time."""
    from PIL import ImageChops, ImageGrab

    began, last, seen = time.time(), None, 0
    while time.time() - began < seconds:
        names = [n[0] for n in me.mouse.panels.read()]
        page = any(n.startswith("BAE looks for plug-ins") for n in names)
        listed = "Found, but not used:" in names or "made in C++.aex" in names
        drawn = ImageChops.difference(ImageGrab.grab(tuple(map(int, row))), before).getbbox() is not None
        with open(me.bae.log.name, encoding="utf-8", errors="replace") as log:
            searched = "searched the folders again" in log.read()
        now = {"page read": page, "listed": listed, "picture changed": drawn, "search over": searched,
               "notice": [n for n in names if n.startswith("Effects: ")]}
        if now != last:
            print(f"  {time.time() - began:5.1f} s, {len(names)} names: {now}", flush=True)
            last = now
        seen = seen + 1 if page and not listed and drawn else 0
        if seen == 3:
            return True
        time.sleep(0.4)
    return False


def main():
    from PIL import ImageGrab  # (loaded while the runtime is there)

    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out, results = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2]), Results()
    program = os.path.join(out, "BAE of its own")
    shutil.rmtree(program, ignore_errors=True)
    shutil.copytree(os.path.dirname(exe), program)
    plugin = os.path.join(program, "Plug-ins", "made in C++.aex")
    plug_in("BAE Runtime", COLOR, plugin)
    with open(plugin, "rb") as file:
        results.add(NEEDED.encode() in file.read(), f"the test's plug-in needs {NEEDED}")
    # Other programs' folders have copies of it, where Windows would look.
    path = os.environ["PATH"]
    os.environ["PATH"] = os.pathsep.join([SYSTEM, os.path.dirname(SYSTEM)])
    away = takes_away()
    print("taken away:", [os.path.basename(p) for p in away], flush=True)
    try:
        results.add(any(p.lower().endswith("\\vcruntime140.dll") for p in away), "Windows had the runtime, and has it no more")
        for language, menu, title, says in (
            ("zh-CN", ("编辑\\(E\\)", "首选项(F)", "插件和脚本文件夹..."), "^找到了，但没用上：$", f"微软运行库：{NEEDED}"),
            ("en", ("Edit", "Preferences", "Plug-in & Script Folders..."), "^Found, but not used:$", f"Microsoft's libraries it needs: {NEEDED}"),
        ):
            me = Person(os.path.join(program, "bae.exe"), os.path.join(out, language), {"appearance.language": language})
            results.add(me.bae.process.poll() is None, f"BAE starts without the runtime ({language})")
            click(*me.bae.at_points(HOME_NEW_PROJECT))
            me.bae.prepared()
            me.mouse.settle()
            me.mouse.menu(*menu)
            listed = until(lambda: me.mouse.rects(title) and me.mouse.rects("^made in C\\+\\+\\.aex$") and me.mouse.rects(says), 60, None)
            me.mouse.settle()
            me.bae.shot("the page")
            told = [n[0] for n in me.mouse.panels.read() if NEEDED in n[0]]
            results.add(bool(listed), f"the page says what is missing ({language}): {told}")
            results.add(any("Visual C++ Redistributable" in t and "x64" in t for t in told), f"and what to install ({language})")
            if language != "en":
                me.end()
        puts_back(away)
        row = me.mouse.rects("^made in C\\+\\+\\.aex$")[0]
        before = ImageGrab.grab(tuple(map(int, row)))
        me.mouse.hand.click(me.mouse.middle("^Search Again$"))
        results.add(taken_from_the_list(me, row, before), "with the runtime there and Search Again it is not in the list any more, read and seen")
        me.mouse.settle()
        me.bae.shot("searched again")
        press(ESC)
        print("scene:", me.bae.tool("script_run", source=SCENE)[:200], flush=True)
        me.mouse.settle()
        seen = me.effects(["BAE Runtime"])
        results.add(seen == ["BAE Runtime"], f"Effect > {CATEGORY} has it: {seen}")
        if seen:
            me.mouse.menu("Effect", CATEGORY, "BAE Runtime")
            until(lambda: painted(COLOR) > 0.2, 60, None)
            me.bae.shot("painted")
            results.add(painted(COLOR) > 0.2, f"its effect paints the layer: {painted(COLOR):.0%} of the middle")
        me.end()
    finally:
        puts_back(away)
        os.environ["PATH"] = path
    print("RESULT failed:", results.failed, flush=True)
    sys.exit(1 if results.failed else 0)


if __name__ == "__main__":
    main()
