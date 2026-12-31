#!/usr/bin/env python3
"""newer.py DB BASE LAYER LIST: which packages of an image's pacman data (DB) are another version in the folder BASE?

Writes the names of their files into LIST, for tar, and hides in the overlay folder LAYER what only the old
versions had (a device 0:0 is a deleted file to an overlay). Used by make-root.sh."""
import os
import sys

db, base, layer, out = sys.argv[1:]
LOCAL = "var/lib/pacman/local"


def packages(root):
    """name: (folder, its files)"""
    found = {}
    for folder in os.listdir(os.path.join(root, LOCAL)):
        path = os.path.join(root, LOCAL, folder)
        if not os.path.isdir(path):
            continue
        files, on = [], False
        with open(os.path.join(path, "files"), encoding="utf-8", errors="replace") as f:
            for line in f.read().split("\n"):
                if line.startswith("%"):
                    on = line == "%FILES%"
                elif line and on:
                    files.append(line)
        found[folder.rsplit("-", 2)[0]] = (folder, files)
    return found


new, old = packages(db), packages(base)
owned_new = {f for _, files in new.values() for f in files}
take, hide, changed = set(), set(), []
for name in sorted(new):
    if name in old and old[name][0] != new[name][0]:
        changed.append(f"{old[name][0]} -> {new[name][0]}")
        take.update(new[name][1])
        take.update(f"{LOCAL}/{new[name][0]}{f}" for f in ("/", "/desc", "/files", "/install", "/mtree"))
        hide.update(f for f in old[name][1] if not f.endswith("/") and f not in owned_new)
        hide.add(f"{LOCAL}/{old[name][0]}")
    elif name not in old:
        print("only in the newer image:", new[name][0])
for name in sorted(set(old) - set(new)):
    print("only in the base:", old[name][0])
with open(out, "w") as f:
    f.write("\n".join(sorted(take)) + "\n")
for name in sorted(hide):
    path = os.path.join(layer, name)
    if os.path.lexists(os.path.join(base, name)):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        os.mknod(path, 0o000 | 0o020000, os.makedev(0, 0))
print(len(changed), "packages are taken from the newer image:", ", ".join(changed))
print(len(hide), "old files hidden")
