#!/usr/bin/python3
"""xsmp.py NAME ANSWER [SECONDS]: takes part in the X session protocol like an X11 program with unsaved work.
ANSWER: ok = goes on after SECONDS, cancel = cancels the log-out after SECONDS. Writes what happens to ~/xsmp-NAME.log."""
import ctypes, os, select, signal, sys, time
name, answer, wait = sys.argv[1], sys.argv[2], float(sys.argv[3]) if len(sys.argv) > 3 else 4
out = open(os.path.expanduser(f"~/xsmp-{name}.log"), "a", buffering=1)
def say(*a): out.write(time.strftime("%H:%M:%S") + f".{int(time.time()%1*1000):03} " + " ".join(map(str, a)) + "\n")
for s in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
    signal.signal(s, lambda n, f: (say("signal", signal.Signals(n).name), sys.exit(0)))
sm, ice = ctypes.CDLL("libSM.so.6"), ctypes.CDLL("libICE.so.6")
P, I = ctypes.c_void_p, ctypes.c_int
SAVE = ctypes.CFUNCTYPE(None, P, P, I, I, I, I); PLAIN = ctypes.CFUNCTYPE(None, P, P)
class CB(ctypes.Structure): _fields_ = [("save", SAVE), ("d1", P), ("die", PLAIN), ("d2", P), ("complete", PLAIN), ("d3", P), ("cancelled", PLAIN), ("d4", P)]
sm.SmcOpenConnection.restype = P
sm.SmcOpenConnection.argtypes = [ctypes.c_char_p, P, I, I, ctypes.c_ulong, ctypes.POINTER(CB), ctypes.c_char_p, ctypes.POINTER(ctypes.c_char_p), I, ctypes.c_char_p]
for f in ("SmcInteractRequest", "SmcInteractDone", "SmcSaveYourselfDone", "SmcGetIceConnection", "SmcCloseConnection", "SmcVendor"): getattr(sm, f).argtypes = None
sm.SmcInteractRequest.argtypes = [P, I, PLAIN, P]; sm.SmcInteractDone.argtypes = [P, I]; sm.SmcSaveYourselfDone.argtypes = [P, I]
sm.SmcGetIceConnection.argtypes = [P]; sm.SmcGetIceConnection.restype = P; sm.SmcVendor.argtypes = [P]; sm.SmcVendor.restype = ctypes.c_char_p
ice.IceConnectionNumber.argtypes = [P]; ice.IceProcessMessages.argtypes = [P, P, P]
later = []
@PLAIN
def interact(conn, _):
    say("may ask the user now (interact)"); later.append((time.time() + wait, conn))
@SAVE
def save(conn, _, kind, shutdown, style, fast):
    say(f"SaveYourself: kind={kind} shutdown={shutdown} interact={style} (2 = anything) fast={fast}")
    if shutdown and style == 2: say("asks for the right to ask the user:", sm.SmcInteractRequest(conn, 1, interact, None))
    else: sm.SmcSaveYourselfDone(conn, 1)
@PLAIN
def die(conn, _): say("Die"); sys.exit(0)
@PLAIN
def complete(conn, _): say("SaveComplete")
@PLAIN
def cancelled(conn, _): say("ShutdownCancelled")
cb = CB(save, None, die, None, complete, None, cancelled, None)
ident, err = ctypes.c_char_p(), ctypes.create_string_buffer(256)
conn = sm.SmcOpenConnection(None, None, 1, 0, 15, ctypes.byref(cb), None, ctypes.byref(ident), 256, err)
if not conn: say("no connection:", err.value.decode()); sys.exit(1)
say("connected to", sm.SmcVendor(conn).decode(), "as", ident.value.decode(), "pid", os.getpid())
fd = ice.IceConnectionNumber(sm.SmcGetIceConnection(conn))
while True:
    r = select.select([fd], [], [], 0.2)[0]
    if r and ice.IceProcessMessages(sm.SmcGetIceConnection(conn), None, None): say("the session manager is gone"); break
    for t in later[:]:
        if time.time() >= t[0]:
            later.remove(t); stop = answer == "cancel"; say("the user", "cancels the log-out" if stop else "answered, go on")
            sm.SmcInteractDone(t[1], int(stop)); sm.SmcSaveYourselfDone(t[1], 1)
