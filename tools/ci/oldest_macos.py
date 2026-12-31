#!/usr/bin/env python3
"""Whether a Mac app starts on the oldest macOS it says it is for.

    oldest_macos.py <BAE.app>

A program that names a function or a constant which that macOS does not have yet is ended by the
system before it runs a line (#2849: a name of macOS 15 kept BAE from starting on 12 to 14).
Compares what the programs need when they start (`dyld_info`) with what Apple's headers say since
when there is what, and the system each program was compiled for with the one in Info.plist. Runs
on a Mac with the developer tools; ends with 1 where something is too new, and with 2 where it
could not look. What the headers do not date is taken as old. What is only needed once it is
called is listed, too: the program starts without it, and the code has to ask before it calls."""
import os, plistlib, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

BIND = re.compile(r"\b(lazy-)?bind\s+([^/\s]+)/_(\S+)(.*)$")
# The first system in `API_AVAILABLE(macos(15.0), …)` and its older spellings.
SINCE = re.compile(r"\bmac(?:os|osx)\s*\(\s*(\d+)(?:[._](\d+))?", re.I)
CLASS = re.compile(r"@interface\s+(\w+)\s*(?:<[^>]*>\s*)?:")
# What a name is followed by where it is declared: a remark, its arguments, then since when.
DECLARED = r"\b%s\b\s*(?:/\*.*?\*/\s*)?(?:\((?:[^()]|\([^()]*\))*\)\s*)?(?:\w+\s+)*\w*(?:AVAILABLE|DEPRECATED)\w*\s*\("


def needed(said):
    """What `dyld_info -fixups` says of the frameworks: name (`@name`: a class) to whether at the start."""
    found = {}
    for line in said.splitlines():
        match = BIND.search(line)
        if not match or match[2].startswith("lib") or "weak" in match[4]: continue
        name = re.sub(r"^OBJC_(?:META)?CLASS_\$_", "@", match[3])
        found[name] = found.get(name, False) or not match[1]
    return found


def built_for(said):
    """The oldest system in `otool -l`: the program is not started on an earlier one either."""
    match = re.search(r"LC_BUILD_VERSION.*?\bminos (\d+)\.(\d+)", said, re.S)
    return (int(match[1]), int(match[2])) if match else None


def since(header, names):
    """Of `names`, those that this header declares, with the macOS they came with."""
    found = {}
    if "macos" not in header.lower(): return found
    for part in re.split(r";|\{|\n\s*\n", header):
        version = SINCE.search(part)
        if not version: continue
        version = int(version[1]), int(version[2] or 0)
        a_class = CLASS.search(part)
        for name in {"@" + a_class[1]} & names if a_class else set(re.findall(r"\w+", part)) & names:
            if a_class or re.search(DECLARED % re.escape(name), part, re.S): found[name] = version
    return found


def main():
    app = sys.argv[1]
    with open(os.path.join(app, "Contents/Info.plist"), "rb") as file:
        oldest = tuple(int(n) for n in plistlib.load(file)["LSMinimumSystemVersion"].split("."))[:2]
    folder, need, bad = os.path.join(app, "Contents/MacOS"), {}, False
    said = lambda *command: subprocess.run(command, capture_output=True, text=True).stdout
    for program in sorted(os.listdir(folder)):
        path = os.path.join(folder, program)
        for name, start in needed(said("dyld_info", "-fixups", path)).items(): need.setdefault(name, {})[program] = start
        system = built_for(said("otool", "-l", path))
        if not system or system > oldest:
            bad = True
            print(f"{program}: compiled for macOS {'?' if not system else '%d.%d' % system}, Info.plist says {'%d.%d' % oldest}")
    sdk = said("xcrun", "--show-sdk-path").strip()
    headers = [os.path.join(at, name) for at, _, names in os.walk(sdk + "/System/Library/Frameworks") for name in names if name.endswith(".h")]
    if len(need) < 50 or len(headers) < 1000:
        print(f"could not look: {len(need)} names needed, {len(headers)} headers in {sdk or 'no SDK'}")
        return 2

    def read(path):
        with open(path, errors="replace") as file: return since(file.read(), names)

    names, came = set(need), {}
    with ThreadPoolExecutor(8) as readers:
        for found in readers.map(read, set(headers)): came.update(found)
    late = {name: version for name, version in came.items() if version > oldest}
    print(f"{len(need)} names of the frameworks, since when is known of {len(came)}; for macOS {'.'.join(map(str, oldest))}")
    for name, version in sorted(late.items()):
        for program, start in need[name].items():
            bad |= start
            print(f"{program}: {name.lstrip('@')} came with macOS {version[0]}.{version[1]}: " + ("IT DOES NOT START WITHOUT IT" if start else "needed when it is called"))
    return int(bad)


if __name__ == "__main__":
    sys.exit(main())
