#!/usr/bin/python3
"""plainx.py NAME: an X11 window without session protocol. Writes to ~/plainx-NAME.log what ends it: a wish to close,
a signal, or the loss of the X server; it goes on living after each, and a beat every 50 ms shows how long it may."""
import ctypes, os, select, signal, sys, time
name = sys.argv[1]
out = open(os.path.expanduser(f"~/plainx-{name}.log"), "a", buffering=1)
def now(): return time.strftime("%H:%M:%S") + f".{int(time.time()%1*1000):03}"
def say(*a): out.write(now() + " " + " ".join(map(str, a)) + "\n")
def beat():
    with open(os.path.expanduser(f"~/plainx-{name}.beat"), "w") as f: f.write(now() + "\n")
for s in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT): signal.signal(s, lambda n, f: say("signal", signal.Signals(n).name))
x = ctypes.CDLL("libX11.so.6"); P, L = ctypes.c_void_p, ctypes.c_ulong
x.XOpenDisplay.restype = P; x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XDefaultRootWindow.restype = L; x.XDefaultRootWindow.argtypes = [P]
x.XCreateSimpleWindow.restype = L; x.XCreateSimpleWindow.argtypes = [P, L] + [ctypes.c_int]*2 + [ctypes.c_uint]*3 + [L]*2
x.XInternAtom.restype = L; x.XInternAtom.argtypes = [P, ctypes.c_char_p, ctypes.c_int]
x.XSetWMProtocols.argtypes = [P, L, ctypes.POINTER(L), ctypes.c_int]; x.XStoreName.argtypes = [P, L, ctypes.c_char_p]
x.XMapWindow.argtypes = [P, L]; x.XFlush.argtypes = [P]; x.XPending.argtypes = [P]; x.XConnectionNumber.argtypes = [P]; x.XNextEvent.argtypes = [P, P]
lost = []
IO = ctypes.CFUNCTYPE(ctypes.c_int, P)
@IO
def gone(d):
    say("the X server is gone"); end = time.time() + 30
    while time.time() < end: beat(); time.sleep(0.05)
    say("30 s after the X server still alive"); os._exit(0)
x.XSetIOErrorHandler(gone)
d = x.XOpenDisplay(None); w = x.XCreateSimpleWindow(d, x.XDefaultRootWindow(d), 200, 200, 300, 120, 0, 0, 0x3366aa)
wm = L(x.XInternAtom(d, b"WM_DELETE_WINDOW", 0)); x.XSetWMProtocols(d, w, ctypes.byref(wm), 1); x.XStoreName(d, w, b"plain X11 window *")
x.XMapWindow(d, w); x.XFlush(d); say("started, pid", os.getpid())
ev = (ctypes.c_long * 24)()
while True:
    beat()
    if x.XPending(d) == 0:
        try: select.select([x.XConnectionNumber(d)], [], [], 0.05)
        except InterruptedError: pass
        continue
    x.XNextEvent(d, ev)
    if ctypes.cast(ev, ctypes.POINTER(ctypes.c_int))[0] == 33: say("asked to close (WM_DELETE_WINDOW), stays open")
