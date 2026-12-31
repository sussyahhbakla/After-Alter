#!/usr/bin/python3
"""raise.py WINDOW SOURCE [TIME]: sends _NET_ACTIVE_WINDOW like winit (source 1, time 0) or a tool (source 2)."""
import ctypes, sys
x = ctypes.CDLL("libX11.so.6"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
x.XOpenDisplay.restype = P; x.XOpenDisplay.argtypes = [ctypes.c_char_p]; x.XDefaultRootWindow.argtypes = [P]; x.XDefaultRootWindow.restype = L
x.XInternAtom.argtypes = [P, ctypes.c_char_p, I]; x.XInternAtom.restype = L; x.XSendEvent.argtypes = [P, L, I, ctypes.c_long, P]; x.XSync.argtypes = [P, I]
d = x.XOpenDisplay(None); r = x.XDefaultRootWindow(d); e = (ctypes.c_long * 24)(); i = ctypes.cast(e, ctypes.POINTER(I))
i[0] = 33; e[4] = int(sys.argv[1], 16); e[5] = x.XInternAtom(d, b"_NET_ACTIVE_WINDOW", 0); i[12] = 32; e[7] = int(sys.argv[2]); e[8] = int(sys.argv[3]) if len(sys.argv) > 3 else 0
x.XSendEvent(d, r, 0, 0x180000, e); x.XSync(d, 0)
