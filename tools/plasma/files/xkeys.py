#!/usr/bin/python3
"""xkeys.py: an X11 window 'keys' that writes every key press it hears to ~/xkeys.log."""
import ctypes, os, time
x = ctypes.CDLL("libX11.so.6"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
for f, r, a in (("XOpenDisplay", P, [ctypes.c_char_p]), ("XDefaultRootWindow", L, [P]), ("XCreateSimpleWindow", L, [P, L, I, I, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, L, L]), ("XSelectInput", I, [P, L, ctypes.c_long]),
    ("XStoreName", I, [P, L, ctypes.c_char_p]), ("XMapWindow", I, [P, L]), ("XNextEvent", I, [P, P]), ("XLookupKeysym", L, [P, I]), ("XKeysymToString", ctypes.c_char_p, [L])): getattr(x, f).restype = r; getattr(x, f).argtypes = a
d = x.XOpenDisplay(None); w = x.XCreateSimpleWindow(d, x.XDefaultRootWindow(d), 0, 0, 420, 200, 0, 0, 0x335533); x.XStoreName(d, w, b"keys"); x.XSelectInput(d, w, 1); x.XMapWindow(d, w)
out = open(os.path.expanduser("~/xkeys.log"), "a", buffering=1); e = (ctypes.c_long * 24)(); i = ctypes.cast(e, ctypes.POINTER(I))
while True:
    x.XNextEvent(d, e)
    if i[0] == 2:
        s = ctypes.cast(ctypes.byref(e, 80), ctypes.POINTER(ctypes.c_uint))[0]; k = (x.XKeysymToString(x.XLookupKeysym(e, 0)) or b"?").decode()
        out.write("+".join([n for b, n in ((4, "ctrl"), (8, "alt"), (1, "shift"), (64, "meta")) if s & b] + [k]) + "\n")
