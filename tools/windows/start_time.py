"""How long BAE takes to start, against an older one, on the same computer in turns (Windows and Mac).

    python tools/windows/start_time.py path/to/bae path/to/older/bae out_folder [times]

From the start of the program to its window, each with a folder of its own that it has started in once before; and from its
first line in the log to the plug-ins being loaded. The middle one of `times` (3).
"""

import datetime
import os
import re
import statistics
import subprocess
import sys
import time


def window(pid):
    """Whether the program has a window that can be seen."""
    if os.name == "nt":
        import ctypes as C
        from ctypes import wintypes as W

        found = []

        def each(handle, _):
            of, r = W.DWORD(), W.RECT()
            C.windll.user32.GetWindowThreadProcessId(handle, C.byref(of))
            if of.value == pid and C.windll.user32.IsWindowVisible(handle):
                C.windll.user32.GetWindowRect(handle, C.byref(r))
                found.append(r.right - r.left > 500)
            return True

        C.windll.user32.EnumWindows(C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)(each), 0)
        return any(found)
    # (MT: a small tool that lists the windows of a program, as JSON.)
    return b'"at"' in subprocess.run([os.environ["MT"], "windows", str(pid)], capture_output=True).stdout


def start(exe, home, log):
    env = {**os.environ, "BAE_HOME": home, "NO_COLOR": "1"}
    if os.name != "nt":
        # (It looks for After Effects' presets in the user's documents: macOS would ask the user about that.)
        env["HOME"] = os.path.join(home, "user")
        os.makedirs(os.path.join(env["HOME"], "Documents"), exist_ok=True)
    with open(log, "wb") as said:
        begun = time.perf_counter()
        process = subprocess.Popen([exe, "--log", "info"], stdout=said, stderr=subprocess.STDOUT, env=env)
        while not window(process.pid):
            assert process.poll() is None and time.perf_counter() - begun < 120, "no window"
            time.sleep(0.01)
        shown = time.perf_counter() - begun
    time.sleep(4)
    process.kill()
    process.wait(30)
    text = re.sub(r"\x1b\[[0-9;]*m", "", open(log, encoding="utf-8", errors="replace").read())
    at = lambda what: next((datetime.datetime.fromisoformat(m[1]) for m in re.finditer(r"(?m)^(\S+?)Z\s+\w+ (.*)$", text) if re.search(what, m[2])), None)  # noqa: E731
    begun, loaded = at("bae_shell::startup: BAE"), at("plugins loaded")
    names = re.search(r"plugins loaded: (.*)", text)
    return shown, (loaded - begun).total_seconds() if begun and loaded else 0.0, len(names[1].split(",")) if names else 0


def main():
    new, old, out = (os.path.abspath(a) for a in sys.argv[1:4])
    times = int(sys.argv[4]) if len(sys.argv) > 4 else 3
    os.makedirs(out, exist_ok=True)
    took = {"older": [], "this": []}
    for turn in range(times + 1):
        for name, exe in (("older", old), ("this", new)):
            home = os.path.join(out, name)
            os.makedirs(home, exist_ok=True)
            one = start(exe, home, os.path.join(out, f"{name} {turn}.txt"))
            # (The first one makes its caches.)
            if turn:
                took[name].append(one)
    for name, all_of_it in took.items():
        shown, loaded = (statistics.median(o[i] for o in all_of_it) for i in (0, 1))
        print(f"RESULT --   {name}: window after {shown:.3f} s ({', '.join(f'{o[0]:.3f}' for o in all_of_it)}), {all_of_it[0][2]} plug-ins loaded in {loaded * 1000:.1f} ms", flush=True)
    more = statistics.median(o[0] for o in took["this"]) - statistics.median(o[0] for o in took["older"])
    print("RESULT", "ok " if more < 0.1 else "BAD", f"this one takes {more * 1000:+.0f} ms", flush=True)


if __name__ == "__main__":
    main()
