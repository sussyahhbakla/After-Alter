#!/usr/bin/python3
"""hang.py: an X11 window that says it answers KWin's "are you alive" (_NET_WM_PING) and does not, as BAE with a file
dialog open. Writes to ~/hang.log which signals come when somebody chooses "Terminate", and lives on after each."""
import ctypes, os, select, signal, time
out = open(os.path.expanduser("~/hang.log"), "a", buffering=1)
def say(*a): out.write(time.strftime("%H:%M:%S") + f".{int(time.time()%1*1000):03} " + " ".join(map(str, a)) + "\n")
for s in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT, signal.SIGABRT, signal.SIGQUIT): signal.signal(s, lambda n, f: say("signal", signal.Signals(n).name))
x = ctypes.CDLL("libX11.so.6"); P, L = ctypes.c_void_p, ctypes.c_ulong
x.XOpenDisplay.restype = P; x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XDefaultRootWindow.restype = L; x.XDefaultRootWindow.argtypes = [P]
x.XCreateSimpleWindow.restype = L; x.XCreateSimpleWindow.argtypes = [P, L] + [ctypes.c_int]*2 + [ctypes.c_uint]*3 + [L]*2
x.XInternAtom.restype = L; x.XInternAtom.argtypes = [P, ctypes.c_char_p, ctypes.c_int]
x.XSetWMProtocols.argtypes = [P, L, ctypes.POINTER(L), ctypes.c_int]; x.XStoreName.argtypes = [P, L, ctypes.c_char_p]
x.XChangeProperty.argtypes = [P, L, L, L, ctypes.c_int, ctypes.c_int, P, ctypes.c_int]
x.XMapWindow.argtypes = [P, L]; x.XFlush.argtypes = [P]
d = x.XOpenDisplay(None); w = x.XCreateSimpleWindow(d, x.XDefaultRootWindow(d), 200, 200, 400, 200, 0, 0, 0x3366aa)
a = lambda n: x.XInternAtom(d, n, 0)
two = (L * 2)(a(b"WM_DELETE_WINDOW"), a(b"_NET_WM_PING")); x.XSetWMProtocols(d, w, two, 2); x.XStoreName(d, w, b"hanging window")
pid = L(os.getpid()); x.XChangeProperty(d, w, a(b"_NET_WM_PID"), 6, 32, 0, ctypes.byref(pid), 1)
host = os.uname().nodename.encode(); x.XChangeProperty(d, w, a(b"WM_CLIENT_MACHINE"), 31, 8, 0, host, len(host))
x.XChangeProperty(d, w, a(b"WM_CLASS"), 31, 8, 0, b"hang\0hang\0", 10)
x.XMapWindow(d, w); x.XFlush(d); say("started, pid", os.getpid())
end = time.time() + 120
while time.time() < end: time.sleep(0.1)
say("120 s over")
