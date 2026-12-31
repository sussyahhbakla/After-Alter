#!/usr/bin/python3
"""tellscale.py WINDOW: sends the window the news 'RESOURCE_MANAGER changed', which winit waits for and never asks the X server for."""
import ctypes, sys
x = ctypes.CDLL("libX11.so.6"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
x.XOpenDisplay.restype = P; x.XOpenDisplay.argtypes = [ctypes.c_char_p]; x.XDefaultRootWindow.argtypes = [P]; x.XDefaultRootWindow.restype = L
x.XInternAtom.argtypes = [P, ctypes.c_char_p, I]; x.XInternAtom.restype = L; x.XSendEvent.argtypes = [P, L, I, ctypes.c_long, P]; x.XSync.argtypes = [P, I]
d = x.XOpenDisplay(None); e = (ctypes.c_long * 24)(); i = ctypes.cast(e, ctypes.POINTER(I))
i[0] = 28; e[4] = x.XDefaultRootWindow(d); e[5] = x.XInternAtom(d, b"RESOURCE_MANAGER", 0)
print("sent" if x.XSendEvent(d, int(sys.argv[1], 16), 0, 0, e) else "not sent"); x.XSync(d, 0)
