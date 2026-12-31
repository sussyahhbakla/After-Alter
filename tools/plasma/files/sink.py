#!/usr/bin/python3
"""sink.py: does KWin put an X11 window into a frame window, and what happens when a program sets its window to the place it reads back
(as winit does it, which takes the place of the content for the place of the frame when there is no frame window)."""
import ctypes, subprocess, time
x = ctypes.CDLL("libX11.so.6"); P, L, I = ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int
x.XOpenDisplay.restype = P; x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XDefaultRootWindow.restype = L; x.XDefaultRootWindow.argtypes = [P]
x.XCreateSimpleWindow.restype = L; x.XCreateSimpleWindow.argtypes = [P, L] + [I]*2 + [ctypes.c_uint]*3 + [L]*2
x.XStoreName.argtypes = [P, L, ctypes.c_char_p]; x.XMapWindow.argtypes = [P, L]; x.XSync.argtypes = [P, I]; x.XMoveWindow.argtypes = [P, L, I, I]
x.XQueryTree.argtypes = [P, L] + [ctypes.POINTER(L)]*2 + [ctypes.POINTER(ctypes.POINTER(L)), ctypes.POINTER(ctypes.c_uint)]
x.XTranslateCoordinates.argtypes = [P, L, L, I, I, ctypes.POINTER(I), ctypes.POINTER(I), ctypes.POINTER(L)]
d = x.XOpenDisplay(None); r = x.XDefaultRootWindow(d); w = x.XCreateSimpleWindow(d, r, 300, 200, 300, 120, 0, 0, 0x3366aa)
x.XStoreName(d, w, b"sinking window"); x.XMapWindow(d, w); x.XSync(d, 0); time.sleep(1.5)
def place():
    a, b, c = I(), I(), L(); x.XTranslateCoordinates(d, w, r, 0, 0, ctypes.byref(a), ctypes.byref(b), ctypes.byref(c)); return a.value, b.value
root, parent, kids, n = L(), L(), ctypes.POINTER(L)(), ctypes.c_uint()
x.XQueryTree(d, w, ctypes.byref(root), ctypes.byref(parent), ctypes.byref(kids), ctypes.byref(n))
print("the window lies directly on the root window:", parent.value == r)
print(subprocess.run(["xprop", "-id", hex(w), "_NET_FRAME_EXTENTS"], capture_output=True, text=True).stdout.strip())
print("place of the content:", place())
for i in range(6):
    a, b = place(); x.XMoveWindow(d, w, a, b); x.XSync(d, 0); time.sleep(.35); print(f"set to {a},{b}: is now at {place()}", flush=True)
print("--- the same with the frame taken off (what winit would do if it believed _NET_FRAME_EXTENTS)")
fr = subprocess.run(["xprop", "-id", hex(w), "_NET_FRAME_EXTENTS"], capture_output=True, text=True).stdout.split("=")[-1]
left, right, top, bottom = (int(v) for v in fr.split(","))
x.XMoveWindow(d, w, 500, 300); x.XSync(d, 0); time.sleep(.35)
for i in range(6):
    a, b = place(); x.XMoveWindow(d, w, a - left, b - top); x.XSync(d, 0); time.sleep(.35); print(f"frame {left},{right},{top},{bottom}; set to {a - left},{b - top}: content is now at {place()}", flush=True)
time.sleep(1)
