#!/usr/bin/python3
"""portal.py PARENT open|save|folder [seconds]: asks xdg-desktop-portal for a file dialog, PARENT as 'x11:c00001' or ''. Writes the answer to ~/portal.log."""
import ctypes, os, sys, time
D = ctypes.CDLL("libdbus-1.so.3"); P, I = ctypes.c_void_p, ctypes.c_int
for n in ("dbus_bus_get", "dbus_message_new_method_call", "dbus_connection_send_with_reply_and_block", "dbus_connection_pop_message"): getattr(D, n).restype = P
D.dbus_message_get_member.restype = ctypes.c_char_p; D.dbus_message_get_interface.restype = ctypes.c_char_p; D.dbus_message_iter_get_signature.restype = ctypes.c_char_p
log = open(os.path.expanduser("~/portal.log"), "a", buffering=1); say = lambda *a: log.write(time.strftime("%H:%M:%S ") + " ".join(map(str, a)) + "\n")
class Err(ctypes.Structure): _fields_ = [("name", ctypes.c_char_p), ("message", ctypes.c_char_p), ("bits", ctypes.c_uint), ("pad", P)]
e = Err(); D.dbus_error_init(ctypes.byref(e)); c = P(D.dbus_bus_get(0, ctypes.byref(e)))
D.dbus_bus_add_match(c, b"type='signal',interface='org.freedesktop.portal.Request'", None)
what = {"open": b"OpenFile", "folder": b"OpenFile", "save": b"SaveFile"}[sys.argv[2]]
m = P(D.dbus_message_new_method_call(b"org.freedesktop.portal.Desktop", b"/org/freedesktop/portal/desktop", b"org.freedesktop.portal.FileChooser", what))
It = ctypes.c_char * 128; it, arr = It(), It(); D.dbus_message_iter_init_append(m, it)
for t in (sys.argv[1].encode(), b"Test dialog"): s = ctypes.c_char_p(t); D.dbus_message_iter_append_basic(it, ord("s"), ctypes.byref(s))
D.dbus_message_iter_open_container(it, ord("a"), b"{sv}", arr); D.dbus_message_iter_close_container(it, arr)
r = D.dbus_connection_send_with_reply_and_block(c, m, 20000, ctypes.byref(e)); say("asked with parent", repr(sys.argv[1]), "ok" if r else (e.name, e.message))
end = time.time() + float(sys.argv[3] if len(sys.argv) > 3 else 60)
while time.time() < end:
    D.dbus_connection_read_write(c, 300); q = D.dbus_connection_pop_message(c)
    while q:
        q = P(q)
        if D.dbus_message_get_member(q) == b"Response": say("the dialog answered"); sys.exit()
        q = D.dbus_connection_pop_message(c)
say("time is over")
