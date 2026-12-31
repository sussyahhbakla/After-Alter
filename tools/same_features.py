#!/usr/bin/env python3
"""Rewrites "cargo test -p CRATE ..." so that cargo gives the libraries the same options as in the whole program and
does not build them again (118 parts -> 13 for bae-motion): the program is named too (-p bae), with exactly the tests
of the crates that were asked for. Prints the arguments, separated by NUL; unchanged where it does not fit."""
import json
import subprocess
import sys

args = sys.argv[2:]


def out(a):
    sys.stdout.write("\0".join(a))
    sys.exit()


cut = args.index("--") if "--" in args else len(args)
own, rest = args[:cut], args[cut:]
if not own or own[0] not in ("test", "t") or any(a.split("=")[0] in ("--workspace", "--all", "--doc", "--manifest-path", "--exclude", "--target") for a in own):
    out(args)
packages, keep, filters, wide, i = [], [], False, False, 1
while i < len(own):
    a = own[i]
    if a in ("-p", "--package") and i + 1 < len(own):
        packages.append(own[i + 1]); i += 2; continue
    if a.startswith("--package="):
        packages.append(a.split("=", 1)[1]); i += 1; continue
    if a.startswith("-p") and len(a) > 2 and not a.startswith("--"):
        packages.append(a[2:]); i += 1; continue
    if a in ("--tests", "--all-targets"):
        wide = True; i += 1; continue
    if a.split("=")[0] in ("--lib", "--bin", "--test", "--example", "--bench", "--bins", "--examples", "--benches"):
        filters = True
    keep.append(a); i += 1
if not packages or "bae" in packages or any(c in p for p in packages for c in "*?[@:/"):
    out(args)
if any(a in ("--bins", "--examples", "--benches") for a in keep):
    out(args)
more = []
if not filters or wide:
    r = subprocess.run([sys.argv[1], "metadata", "--no-deps", "--offline", "--format-version", "1"], capture_output=True, text=True)
    if r.returncode:
        out(args)
    known = {p["name"]: p for p in json.loads(r.stdout)["packages"]}
    if any(p not in known for p in packages):
        out(args)
    names = set()
    for p in packages:
        for t in known[p]["targets"]:
            if not t.get("test", True):
                continue
            if "test" in t["kind"]:
                names.add(("--test", t["name"]))
            elif "bin" in t["kind"]:
                names.add(("--bin", t["name"]))
            elif any("lib" in k or k == "proc-macro" for k in t["kind"]):
                names.add(("--lib", ""))
    if not names or ("--bin", "bae") in names:
        out(args)
    for kind, name in sorted(names):
        more += [kind] + ([name] if name else [])
new = [own[0], "-p", "bae"]
for p in packages:
    new += ["-p", p]
out(new + more + keep + rest)
