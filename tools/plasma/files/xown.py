#!/usr/bin/python3
"""xown.py: an X11 window 'own'. While its button is held it writes what XQueryPointer says, 60 times a second, and moves a second window ('follower') under the pointer. Log ~/xown.log."""
import ctypes, os, time
x = ctypes.CDLL("libX11.so.6"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
for f, r, a in (("XOpenDisplay", P, [ctypes.c_char_p]), ("XDefaultRootWindow", L, [P]), ("XCreateSimpleWindow", L, [P, L, I, I, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, L, L]), ("XSelectInput", I, [P, L, ctypes.c_long]), ("XSetTransientForHint", I, [P, L, L]),
    ("XStoreName", I, [P, L, ctypes.c_char_p]), ("XMapWindow", I, [P, L]), ("XNextEvent", I, [P, P]), ("XPending", I, [P]), ("XMoveWindow", I, [P, L, I, I]), ("XFlush", I, [P]), ("XQueryPointer", I, [P, L] + [P] * 7)): getattr(x, f).restype = r; getattr(x, f).argtypes = a
d = x.XOpenDisplay(None); root = x.XDefaultRootWindow(d); w = x.XCreateSimpleWindow(d, root, 0, 0, 420, 200, 0, 0, 0x553333); x.XStoreName(d, w, b"own"); x.XSelectInput(d, w, 4 | 8 | 64); x.XMapWindow(d, w); x.XFlush(d); time.sleep(1)
g = x.XCreateSimpleWindow(d, root, 0, 0, 160, 90, 0, 0, 0xddaa33); x.XStoreName(d, g, b"follower"); x.XSetTransientForHint(d, g, w); x.XMapWindow(d, g); x.XFlush(d)
out = open(os.path.expanduser("~/xown.log"), "a", buffering=1); e = (ctypes.c_long * 24)(); i = ctypes.cast(e, ctypes.POINTER(I)); held = False; last = None
def pointer():
    a, b, m = L(), L(), ctypes.c_uint(); rx, ry, wx, wy = I(), I(), I(), I(); x.XQueryPointer(d, root, *(ctypes.byref(v) for v in (a, b, rx, ry, wx, wy, m))); return rx.value, ry.value, bool(m.value & 256)
say = lambda t: out.write(time.strftime("%H:%M:%S") + f".{int(time.time()%1*1000):03} {t}\n")
while True:
    while x.XPending(d):
        x.XNextEvent(d, e)
        if i[0] == 4: held = True; say(f"press at {i[16]},{i[17]}")
        if i[0] == 5: held = False; say(f"RELEASE heard at {i[16]},{i[17]}"); last = None
    if held:
        p = pointer()
        if p != last: say(f"asked: {p[0]},{p[1]} button={p[2]}"); x.XMoveWindow(d, g, p[0] + 12, p[1] + 12); x.XFlush(d)
        last = p
    time.sleep(1 / 60)
