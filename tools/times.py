#!/usr/bin/env python3
"""times.py save DIR FILE: writes down when each file and folder of a checkout was changed.
times.py set DIR FILE [CHANGED...]: gives the files of another checkout the same times; those named CHANGED (as git
names them) and their folders get the present time, so that cargo builds them again."""
import json, os, subprocess, sys
what, root, table = sys.argv[1:4]
names = subprocess.run(["git", "-C", root, "ls-files", "-z"], capture_output=True, check=True).stdout.decode("utf-8", "surrogateescape").split("\0")
names = [n for n in names if n]
folders = {""}
for n in names:
    while "/" in n:
        n = n.rsplit("/", 1)[0]
        folders.add(n)
if what == "save":
    times = {n: os.lstat(os.path.join(root, n)).st_mtime_ns for n in names + sorted(folders) if os.path.lexists(os.path.join(root, n))}
    json.dump(times, open(table, "w"))
else:
    times = json.load(open(table))
    changed = set(sys.argv[4:])
    changed |= {c.rsplit("/", 1)[0] if "/" in c else "" for c in changed}
    for n in names + sorted(folders):
        p = os.path.join(root, n)
        if n in changed or n not in times or not os.path.lexists(p):
            continue
        os.utime(p, ns=(times[n], times[n]), follow_symlinks=False)
