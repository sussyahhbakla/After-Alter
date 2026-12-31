#!/usr/bin/python3
"""xwatch.py: an X11 window that writes to ~/xwatch.log what it hears: RESOURCE_MANAGER, RandR, its own size and place, XDND
messages with their coordinates, and beside each XDND place what XQueryPointer says at that moment. Title 'watcher'.
xwatch.py owner: also opens a second window tied to the first (transient, utility, no task bar)."""
import ctypes, os, re, select, subprocess, sys, time
out = open(os.path.expanduser("~/xwatch.log"), "a", buffering=1)
def say(*a): out.write(time.strftime("%H:%M:%S") + f".{int(time.time()%1*1000):03} " + " ".join(map(str, a)) + "\n")
x = ctypes.CDLL("libX11.so.6"); rr = ctypes.CDLL("libXrandr.so.2"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
for f, r, a in (("XOpenDisplay", P, [ctypes.c_char_p]), ("XDefaultRootWindow", L, [P]), ("XCreateSimpleWindow", L, [P, L, I, I, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, L, L]),
    ("XInternAtom", L, [P, ctypes.c_char_p, I]), ("XSelectInput", I, [P, L, ctypes.c_long]), ("XStoreName", I, [P, L, ctypes.c_char_p]), ("XMapWindow", I, [P, L]), ("XFlush", I, [P]), ("XPending", I, [P]),
    ("XConnectionNumber", I, [P]), ("XNextEvent", I, [P, P]), ("XGetAtomName", ctypes.c_char_p, [P, L]), ("XSendEvent", I, [P, L, I, ctypes.c_long, P]), ("XSetTransientForHint", I, [P, L, L]),
    ("XChangeProperty", I, [P, L, L, L, I, I, P, I]), ("XQueryPointer", I, [P, L] + [P] * 7), ("XSetErrorHandler", P, [P]), ("XConvertSelection", I, [P, L, L, L, L, L])):
    getattr(x, f).restype = r; getattr(x, f).argtypes = a
quiet = ctypes.CFUNCTYPE(I, P, P)(lambda d, e: 0); x.XSetErrorHandler(ctypes.cast(quiet, P))
d = x.XOpenDisplay(None); root = x.XDefaultRootWindow(d); at = lambda n: x.XInternAtom(d, n.encode(), 0)
def window(w, h, color, title):
    n = x.XCreateSimpleWindow(d, root, 300, 200, w, h, 0, 0, color); x.XStoreName(d, n, title); x.XSelectInput(d, n, 0x420000 | 0x4 | 0x8 | 0x40); return n
def prop(w, name, kind, values):
    b = (L * len(values))(*values); x.XChangeProperty(d, w, at(name), kind, 32, 0, b, len(values))
main = window(700, 420, 0x224466, b"watcher"); prop(main, "XdndAware", 4, [5]); x.XSelectInput(d, root, 0x400000); rr.XRRSelectInput.argtypes = [P, L, I]; rr.XRRSelectInput(d, root, 1 | 2)
rr.XRRQueryExtension.argtypes = [P, P, P]; base, err = I(), I(); rr.XRRQueryExtension(d, ctypes.byref(base), ctypes.byref(err))
x.XMapWindow(d, main); x.XFlush(d); say("main window", hex(main))
if "owner" in sys.argv:
    time.sleep(1); tool = window(260, 160, 0xcc7722, b"tool panel")
    x.XSetTransientForHint(d, tool, main); prop(tool, "_NET_WM_WINDOW_TYPE", 4, [at("_NET_WM_WINDOW_TYPE_UTILITY")]); prop(tool, "_NET_WM_STATE", 4, [at("_NET_WM_STATE_SKIP_TASKBAR")])
    x.XMapWindow(d, tool); x.XFlush(d); say("tool window", hex(tool))
def dpi(): return re.findall(r"Xft\.dpi:\\t(\d+)", subprocess.run(["xprop", "-root", "RESOURCE_MANAGER"], capture_output=True, text=True).stdout)
def pointer():
    a, b, m = L(), L(), ctypes.c_uint(); rx, ry, wx, wy = I(), I(), I(), I(); x.XQueryPointer(d, root, *(ctypes.byref(v) for v in (a, b, rx, ry, wx, wy, m))); return rx.value, ry.value, bool(m.value & 256)
ev = (ctypes.c_long * 24)(); i32 = ctypes.cast(ev, ctypes.POINTER(I)); last = None
while True:
    if not x.XPending(d): select.select([x.XConnectionNumber(d)], [], [], 1); continue
    x.XNextEvent(d, ev); kind = i32[0]
    if kind == 28: # PropertyNotify
        n = x.XGetAtomName(d, ev[5]).decode()
        if ev[4] == root and n in ("RESOURCE_MANAGER", "_XSETTINGS_SETTINGS"): say("root property", n, "deleted" if i32[14] else "set", "Xft.dpi now", dpi())
        elif ev[4] != root and n in ("_NET_WM_STATE", "WM_STATE"): say("window", hex(ev[4]), n, subprocess.run(["xprop", "-id", hex(ev[4]), n], capture_output=True, text=True).stdout.strip().replace("\n", " ").replace("\t", " "))
    elif kind == 22: say("window", hex(ev[5]), f"ConfigureNotify place {i32[12]},{i32[13]} size {i32[14]}x{i32[15]} {'(from the window manager)' if i32[4] else ''}")
    elif kind == base.value: say(f"RandR screen change: {i32[24]}x{i32[25]} mm {i32[26]}x{i32[27]}", "Xft.dpi now", dpi())
    elif kind == base.value + 1: say("RandR notify, subtype", i32[10])
    elif kind == 33:
        name = x.XGetAtomName(d, ev[5]).decode(); l = [ev[7 + i] for i in range(5)]
        if name == "XdndPosition":
            p = ((l[2] >> 16) & 0xffff, l[2] & 0xffff); q = pointer(); now = (p, q)
            if now != last: say(f"XdndPosition says {p[0]},{p[1]}   XQueryPointer says {q[0]},{q[1]} button1={q[2]}")
            last = now; r = (ctypes.c_long * 24)(); ri = ctypes.cast(r, ctypes.POINTER(I)); ri[0] = 33; r[4] = l[0]; r[5] = at("XdndStatus"); ri[12] = 32; r[7] = main; r[8] = 1; r[11] = at("XdndActionCopy"); x.XSendEvent(d, l[0], 0, 0, r); x.XFlush(d); source = l[0]
        elif name in ("XdndEnter", "XdndLeave", "XdndDrop"):
            q = pointer(); say(name, f"  XQueryPointer says {q[0]},{q[1]} button1={q[2]}")
            if name == "XdndDrop": x.XConvertSelection(d, at("XdndSelection"), at("text/uri-list"), at("GOT"), main, 0); x.XFlush(d); dropped = l[0]
    elif kind == 31:
        say("the list of files is there:", subprocess.run(["xprop", "-id", hex(main), "GOT"], capture_output=True, text=True).stdout.strip()[:400])
        r = (ctypes.c_long * 24)(); ri = ctypes.cast(r, ctypes.POINTER(I)); ri[0] = 33; r[4] = dropped; r[5] = at("XdndFinished"); ri[12] = 32; r[7] = main; r[8] = 1; r[9] = at("XdndActionCopy"); x.XSendEvent(d, dropped, 0, 0, r); x.XFlush(d)
