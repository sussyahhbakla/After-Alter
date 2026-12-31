#!/usr/bin/python3
# What Plasma tells X11 programs: Xft.dpi in RESOURCE_MANAGER, and XSETTINGS if somebody serves them.
import ctypes, ctypes.util, struct, subprocess, re
x = ctypes.CDLL("libX11.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p; x.XOpenDisplay.argtypes = [ctypes.c_char_p]
x.XInternAtom.restype = ctypes.c_ulong; x.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
x.XGetSelectionOwner.restype = ctypes.c_ulong; x.XGetSelectionOwner.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
d = x.XOpenDisplay(None)
own = x.XGetSelectionOwner(d, x.XInternAtom(d, b"_XSETTINGS_S0", 0))
rm = subprocess.run(["xprop", "-root", "RESOURCE_MANAGER"], capture_output=True, text=True).stdout
print("Xft.dpi:", re.findall(r"Xft\.dpi:\\t(\d+)", rm), "| XSETTINGS owner:", hex(own))
if own:
    x.XGetWindowProperty.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_long, ctypes.c_long, ctypes.c_int, ctypes.c_ulong] + [ctypes.c_void_p]*5
    t, f, n, a, p = ctypes.c_ulong(), ctypes.c_int(), ctypes.c_ulong(), ctypes.c_ulong(), ctypes.POINTER(ctypes.c_ubyte)()
    x.XGetWindowProperty(d, own, x.XInternAtom(d, b"_XSETTINGS_SETTINGS", 0), 0, 100000, 0, 0, *(ctypes.byref(v) for v in (t, f, n, a, p)))
    b = bytes(p[:n.value]); num = struct.unpack_from("<I", b, 8)[0]; o = 12
    for _ in range(num):
        kind, _, ln = struct.unpack_from("<BBH", b, o); o += 4
        nm = b[o:o+ln].decode(); o += (ln + 3) & ~3; o += 4
        if kind == 0: v = struct.unpack_from("<i", b, o)[0]; o += 4
        elif kind == 1:
            l = struct.unpack_from("<I", b, o)[0]; o += 4; v = b[o:o+l].decode(); o += (l + 3) & ~3
        else: v = struct.unpack_from("<4H", b, o); o += 8
        if re.search(r"dpi|scal|Theme|Cursor|Double|Drag", nm, re.I): print("   ", nm, "=", v, f"({v/1024:g} dpi)" if nm == "Xft/DPI" else "")
