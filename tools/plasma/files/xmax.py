#!/usr/bin/python3
"""xmax.py before|after|message-first: opens a window 'max-<how>' and asks for 'maximised' as a property before mapping, by message right after mapping, or (as winit does it) by message before mapping."""
import ctypes, sys, time
x = ctypes.CDLL("libX11.so.6"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
for f, r, a in (("XOpenDisplay", P, [ctypes.c_char_p]), ("XDefaultRootWindow", L, [P]), ("XCreateSimpleWindow", L, [P, L, I, I, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, L, L]), ("XInternAtom", L, [P, ctypes.c_char_p, I]), ("XSelectInput", I, [P, L, ctypes.c_long]),
    ("XStoreName", I, [P, L, ctypes.c_char_p]), ("XMapWindow", I, [P, L]), ("XNextEvent", I, [P, P]), ("XSync", I, [P, I]), ("XSendEvent", I, [P, L, I, ctypes.c_long, P]), ("XChangeProperty", I, [P, L, L, L, I, I, P, I])): getattr(x, f).restype = r; getattr(x, f).argtypes = a
d = x.XOpenDisplay(None); root = x.XDefaultRootWindow(d); at = lambda n: x.XInternAtom(d, n, 0); how = sys.argv[1]
w = x.XCreateSimpleWindow(d, root, 0, 0, 640, 360, 0, 0, 0x224422); x.XStoreName(d, w, b"max-" + how.encode()); x.XSelectInput(d, w, 0x20000)
both = (L * 2)(at(b"_NET_WM_STATE_MAXIMIZED_VERT"), at(b"_NET_WM_STATE_MAXIMIZED_HORZ"))
def message():
    e = (ctypes.c_long * 24)(); i = ctypes.cast(e, ctypes.POINTER(I)); i[0] = 33; e[4] = w; e[5] = at(b"_NET_WM_STATE"); i[12] = 32; e[7] = 1; e[8] = both[0]; e[9] = both[1]; e[10] = 1; x.XSendEvent(d, root, 0, 0x180000, e)
if how == "before": x.XChangeProperty(d, w, at(b"_NET_WM_STATE"), 4, 32, 0, both, 2)
if how == "message-first": message(); x.XSync(d, 0); time.sleep(1)
x.XMapWindow(d, w)
if how == "after": message()
x.XSync(d, 0); e = (ctypes.c_long * 24)()
while True: x.XNextEvent(d, e)
