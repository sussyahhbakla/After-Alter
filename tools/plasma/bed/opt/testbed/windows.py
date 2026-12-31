#!/usr/bin/python3
"""windows.py [--all] [--json] [--scale] [--wait-desktop SECONDS]: the windows KWin knows, the front one first.

--scale prints only the screen's scale. Loads windows.js into KWin, which sends its answer back over the session bus."""
import json
import os
import sys
import time

import gi
from gi.repository import Gio, GLib

XML = '<node><interface name="org.testbed.Windows"><method name="take"><arg type="s" direction="in"/></method></interface></node>'
HERE = os.path.dirname(os.path.abspath(__file__))


def ask(bus):
    """What windows.js says: the scale and the windows, from the lowest to the highest. No windows: KWin did not answer."""
    loop, got = GLib.MainLoop(), []

    def call(_bus, _sender, _path, _interface, _method, args, answer):
        got.append(args.unpack()[0])
        answer.return_value(None)
        loop.quit()

    def kwin(path, interface, method, args=None):
        return bus.call_sync("org.kde.KWin", path, interface, method, args, None, Gio.DBusCallFlags.NO_AUTO_START, 5000, None).unpack()

    name = f"testbed-windows-{os.getpid()}"
    obj = bus.register_object("/", Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], call, None, None)
    own = Gio.bus_own_name_on_connection(bus, "org.testbed.Windows", Gio.BusNameOwnerFlags.NONE, None, None)
    try:
        number = kwin("/Scripting", "org.kde.kwin.Scripting", "loadScript", GLib.Variant("(ss)", (HERE + "/windows.js", name)))[0]
        kwin(f"/Scripting/Script{number}", "org.kde.kwin.Script", "run")
        GLib.timeout_add_seconds(8, loop.quit)
        if not got:
            loop.run()
        kwin("/Scripting", "org.kde.kwin.Scripting", "unloadScript", GLib.Variant("(s)", (name,)))
    finally:
        bus.unregister_object(obj)
        Gio.bus_unown_name(own)
    answer = json.loads(got[0]) if got else {"scale": 0, "windows": []}
    return answer["scale"], answer["windows"]


def table(windows, everything):
    titles = {w["id"]: w["caption"] for w in windows}
    print("order  kind     place on the picture   state          pid    class / title")
    n = 0
    for w in reversed(windows):
        if not everything and (w["dock"] or w["desktopWindow"] or w["splash"] or w["tooltip"] or w["hidden"] and not w["minimized"]):
            continue
        n += 1
        kind = "x11" if w["object"] == "X11Window" else "kwin" if w["object"] == "InternalWindow" else "wayland"
        x, y, width, height = (round(v * w["scale"]) for v in w["frame"])
        state = [word for word, on in (
            ("minimized", w["minimized"]), ("full", w["fullScreen"]), ("max", w["maximizeMode"] == 3),
            ("half", w["maximizeMode"] in (1, 2)), ("above", w["keepAbove"]), ("below", w["keepBelow"]),
            ("modal", w["modal"]), ("no-frame", w["noBorder"] and not w["dock"]), ("no-taskbar", w["skipTaskbar"]),
            ("no-alt-tab", w["skipSwitcher"]), ("hangs", w["unresponsive"]), ("wants-you", w["demandsAttention"])) if on]
        of = f'   [of "{titles.get(w["of"], "?")}"]' if w["of"] else ""
        names = w["resourceClass"] + (f' ({w["desktopFileName"]})' if w["desktopFileName"] not in ("", w["resourceClass"]) else "")
        print(f'{n:3}{"*" if w["active"] else " "}   {kind:8} {f"{width}x{height}+{x}+{y}":22} {",".join(state) or "-":14} {w["pid"]:<6} {names} / {w["caption"] or "-"}{of}')
    scales = {w["scale"] for w in windows}
    print("* active. Places are pixels as in shot and click" + (f"; KWin itself counts them divided by {', '.join(map(str, scales))}." if scales - {1} else "."))


def main():
    args = sys.argv[1:]
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    if "--wait-desktop" in args:
        # until the task bar and the desktop are there and the start picture has gone
        end = time.time() + float(args[args.index("--wait-desktop") + 1])
        while time.time() < end:
            try:
                _, windows = ask(bus)
            except GLib.Error:
                windows = []
            mine = [w for w in windows if w["resourceClass"] == "plasmashell"]
            if any(w["dock"] for w in mine) and any(w["desktopWindow"] for w in mine) and not any("ksplash" in w["resourceClass"] for w in windows):
                return 0
            time.sleep(0.5)
        return 1
    scale, windows = ask(bus)
    if not scale:
        print("KWin does not answer", file=sys.stderr)
        return 1
    if "--scale" in args:
        print(f"{scale:g}")
    elif "--json" in args:
        print(json.dumps(windows, indent=1, ensure_ascii=False))
    else:
        table(windows, "--all" in args)
    return 0


try:
    sys.exit(main())
except GLib.Error as wrong:
    sys.exit("nobody is logged in: plasma.sh login" if "NameHasNoOwner" in str(wrong) else f"KWin: {wrong}")
