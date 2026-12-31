#!/usr/bin/python3
"""xid.py TEXT: numbers of the X11 windows whose title holds TEXT; with -p also the properties that matter."""
import re, subprocess, sys
run = lambda *a: subprocess.run(a, capture_output=True, text=True).stdout
want = [a for a in sys.argv[1:] if a != "-p"]
for w in re.findall(r"0x[0-9a-f]+", run("xprop", "-root", "_NET_CLIENT_LIST")):
    name = run("xprop", "-id", w, "_NET_WM_NAME", "WM_NAME")
    if not want or want[0] in name:
        print(w[2:], re.findall(r'"(.*)"', name)[:1])
        if "-p" in sys.argv: print("   " + run("xprop", "-id", w, "WM_CLASS", "WM_TRANSIENT_FOR", "_NET_WM_WINDOW_TYPE", "_NET_WM_STATE", "WM_CLIENT_LEADER", "WM_WINDOW_ROLE", "WM_PROTOCOLS", "SM_CLIENT_ID", "_NET_WM_PID").replace("\n", "\n   "))
