#!/usr/bin/env python3
"""What BAE takes of the computer while nobody does anything with it, and who has it draw.

    python3 tools/perf/idle_use.py <bae> <out folder> [--seconds 15] [--only front,covered]
        [--project some.aep]

Opens the real window with settings of its own and a small comp, and brings it into one state after
the other: in front, another program in front, minimized, behind another window, right after
playback, with a script's or an extension's panel, while frames are cached. In each it counts for so many seconds the pictures the window
drew (`BAE_LOG=bae_frame=debug`), who asked for them (`bae_why=debug`), and the time BAE and its
helpers had of the processor and of the graphics card. A line for each state, and use.json.

The graphics card: on macOS what the system counts for each program (a virtual machine counts
nothing), on Windows the busiest of its engines, as the Task Manager shows it. The processor: 100 %
is one core.

It takes the keyboard and covers the screen: only for a computer nobody uses just then.
"""

import argparse
import collections
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time

MAC, WINDOWS = sys.platform == "darwin", sys.platform == "win32"
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "windows"))

# Layers that move, with a blur and a glow each: seconds, frames a second, layers.
COMP = """
var c = app.project.items.addComp("Idle", 1920, 1080, 1, %d, %d);
for (var i = 0; i < %d; i++) {
    var l = c.layers.addSolid([(i %% 6) / 6, 0.4, 1 - (i %% 6) / 6], "S" + i, 900, 600, 1);
    l.property("Position").setValueAtTime(0, [300 + (i * 200) %% 1300, 300]);
    l.property("Position").setValueAtTime(10, [1600 - (i * 170) %% 1300, 800]);
    l.property("Effects").addProperty("ADBE Gaussian Blur 2").property(1).setValue(120);
    l.property("Effects").addProperty("ADBE Glo2");
}
c.openInViewer();
"done";
"""
# The second takes longer to cache than a look at it lasts: 900 frames, 7.5 GB.
LIGHT, LONG = (10, 30, 6), (15, 60, 24)
# Something small that changes the picture at every time: all frames are to be cached anew.
CHANGE = 'app.project.item(%d).layer(1).property("Opacity").setValue(%d); "done";'
SAVE = 'app.project.save(new File(%s)); "saved";'
LOOKS = 'app.scheduleTask("app.project.numItems", 500, true); "looks";'
PLUG_IN = """
var l = app.project.item(1).layer(1), e = l.property("Effects").addProperty(%s);
for (var i = 1; i <= app.project.item(1).numLayers; i++) app.project.item(1).layer(i).selected = i == 1;
e.name;
"""
OPEN_FIRST_COMP = """
for (var i = 1; i <= app.project.numItems; i++) {
    if (app.project.item(i) instanceof CompItem) { app.project.item(i).openInViewer(); break; }
}
"done";
"""

# A window over the whole screen, or a small one, that belongs to another program.
MAC_WINDOW = """
ObjC.import("Cocoa");
const app = $.NSApplication.sharedApplication;
app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
const all = $.NSScreen.mainScreen.frame;
const place = %s ? all : $.NSMakeRect(40, 40, 300, 200);
const w = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(place, %s ? 0 : 1, 2, false);
w.backgroundColor = $.NSColor.darkGrayColor;
w.opaque = true;
if (%s) w.level = 25;
w.makeKeyAndOrderFront(null);
app.activateIgnoringOtherApps(true);
app.run;
"""
MAC_FRONT = """
ObjC.import("Cocoa");
$.NSRunningApplication.runningApplicationWithProcessIdentifier(%d).activateWithOptions(3);
"""
MAC_KEY = """
ObjC.import("CoreGraphics");
for (const down of [true, false]) {
    const e = $.CGEventCreateKeyboardEvent(null, %d, down);
    $.CGEventSetFlags(e, %d);
    $.CGEventPostToPid(%d, e);
    delay(0.05);
}
"""
WINDOWS_WINDOW = """
import tkinter
w = tkinter.Tk()
w.configure(bg="#404040")
if %s:
    w.state("zoomed")
else:
    w.geometry("300x200+40+40")
w.attributes("-topmost", True)
w.after(300, w.focus_force)
w.mainloop()
"""


# A panel of a script, and one of an extension that asks four times a second how things are, as many do.
PANEL = """
var w = this instanceof Panel ? this : new Window("palette", "idle panel");
w.add("statictext", undefined, "Nothing happens here");
w.add("edittext", undefined, "text").characters = 20;
w.add("button", undefined, "Button");
w.layout.layout(true);
"""
MANIFEST = """<?xml version="1.0" encoding="UTF-8"?>
<ExtensionManifest Version="7.0" ExtensionBundleId="idle.page" ExtensionBundleVersion="1.0.0">
  <ExtensionList><Extension Id="idle.page.panel" Version="1.0.0"/></ExtensionList>
  <ExecutionEnvironment>
    <HostList><Host Name="AEFT" Version="[16.0,99.9]"/></HostList>
    <RequiredRuntimeList><RequiredRuntime Name="CSXS" Version="9.0"/></RequiredRuntimeList>
  </ExecutionEnvironment>
  <DispatchInfoList><Extension Id="idle.page.panel"><DispatchInfo>
    <Resources><MainPath>./index.html</MainPath></Resources>
    <Lifecycle><AutoVisible>true</AutoVisible></Lifecycle>
    <UI><Type>Panel</Type><Menu>Idle Page</Menu>
      <Geometry><Size><Height>200</Height><Width>300</Width></Size></Geometry></UI>
  </DispatchInfo></Extension></DispatchInfoList>
</ExtensionManifest>
"""
PAGE = """<!DOCTYPE html><html><body style="background:#333;color:#ccc">asked: <span id="n">0</span><script>
var n = 0;
setInterval(function () {
    window.__adobe_cep__.evalScript("app.project.numItems", function () {});
    n += 1; if (n % 40 == 0) document.getElementById("n").textContent = n;
}, 250);
</script></body></html>
"""


def put(place, *path, text):
    place = os.path.join(place, *path)
    os.makedirs(os.path.dirname(place), exist_ok=True)
    with open(place, "w", encoding="utf-8") as file:
        file.write(text)


def jxa(text):
    return subprocess.run(["osascript", "-l", "JavaScript", "-e", text], capture_output=True, text=True).stdout


class Program:
    """BAE, started with settings of its own, asked over its agent endpoint."""

    def __init__(self, exe, out, settings):
        self.exe, self.session, self.n = exe, None, 0
        self.home = os.path.join(out, "home")
        shutil.rmtree(self.home, ignore_errors=True)
        os.makedirs(os.path.join(self.home, "config"))
        with open(os.path.join(self.home, "config", "preferences.json"), "w") as file:
            json.dump({"kind": "bae-preferences", "version": 1, "data": settings}, file)
        put(self.home, "data", "Scripts", "ScriptUI Panels", "idle panel.jsx", text=PANEL)
        put(self.home, "data", "CEP", "extensions", "idle.page", "CSXS", "manifest.xml", text=MANIFEST)
        put(self.home, "data", "CEP", "extensions", "idle.page", "index.html", text=PAGE)
        self.said = os.path.join(out, "bae.txt")
        log = "info,bae_frame=debug,bae_why=debug,bae_ui_motion::viewer=debug"
        self.process = subprocess.Popen([exe, "--log", log], stdout=open(self.said, "wb"),
                                        stderr=subprocess.STDOUT, env={**os.environ, "BAE_HOME": self.home})
        self.pid = self.process.pid
        self.over, self.plays, self.small = None, False, False
        if WINDOWS:
            import bae_window
            self.w = bae_window
            self.bae = bae_window.Bae.__new__(bae_window.Bae)
            self.bae.process, self.bae.out, self.bae.shots = self.process, out, 0
            self.bae.home, self.bae.session, self.bae.n = self.home, None, 0
            self.window = None
            self.until(self.find, 120)
            self.bae.window = self.window

    def find(self):
        self.window = self.bae.find()
        return self.window

    def until(self, there, seconds):
        end = time.time() + seconds
        while time.time() < end and self.process.poll() is None:
            found = there()
            if found:
                return found
            time.sleep(0.3)
        return None

    def endpoint(self):
        for folder, _, files in os.walk(self.home):
            if "mcp-endpoint.json" in files:
                with open(os.path.join(folder, "mcp-endpoint.json"), encoding="utf-8") as file:
                    there = json.load(file)
                if there["pid"] == self.pid:
                    return there
        return None

    def ask(self, method, params):
        import urllib.request
        at = self.until(self.endpoint, 60)
        self.n += 1
        body = {"jsonrpc": "2.0", "method": method, "params": params}
        if not method.startswith("notifications/"):
            body["id"] = self.n
        head = {"Authorization": "Bearer " + at["token"], "Content-Type": "application/json",
                "Accept": "application/json, text/event-stream"}
        if self.session:
            head["Mcp-Session-Id"] = self.session
        request = urllib.request.Request(at["url"], json.dumps(body).encode(), head)
        with urllib.request.urlopen(request, timeout=60) as answer:
            self.session = answer.headers.get("Mcp-Session-Id") or self.session
            data = answer.read()
        return json.loads(data) if data.strip() else None

    def script(self, source):
        if not self.session:
            self.ask("initialize", {"protocolVersion": "2025-03-26", "capabilities": {},
                                    "clientInfo": {"name": "idle-use", "version": "1"}})
            self.ask("notifications/initialized", {})
        got = self.ask("tools/call", {"name": "script_run", "arguments": {"source": source}})
        return json.dumps(got.get("result", got))

    def prepared(self):
        """What it prepares after its start (shaders, fonts, plug-ins) is over."""
        def done():
            with open(self.said, encoding="utf-8", errors="replace") as log:
                return "warm-up done" in log.read()

        if not self.until(done, 240):
            print("still preparing", flush=True)
        # (The helpers that read which effects the AE plug-ins have.)
        if not self.until(lambda: len(self.tree()) == 1, 60):
            print("still reading plug-ins", flush=True)

    # The states of the window.

    def uncover(self):
        if self.over:
            self.over.kill()
            self.over.wait()
            self.over = None

    def front(self):
        self.uncover()
        if MAC:
            if self.small:
                # Started once more it has the one that is open come forward.
                subprocess.run([self.exe], env={**os.environ, "BAE_HOME": self.home}, capture_output=True, timeout=30)
                self.small = False
                time.sleep(1)
            jxa(MAC_FRONT % self.pid)
        else:
            self.w.U.ShowWindow(self.window, 9)
            self.bae.front()
        time.sleep(1)

    def cover(self, whole):
        self.uncover()
        whole = {True: "true", False: "false"}[whole] if MAC else whole
        if MAC:
            self.over = subprocess.Popen(["osascript", "-l", "JavaScript", "-e", MAC_WINDOW % (whole, whole, whole)])
        else:
            self.over = subprocess.Popen([sys.executable, "-c", WINDOWS_WINDOW % whole])
        time.sleep(3)
        if WINDOWS:
            # In front is the program somebody clicks in; one that is only started is not.
            self.w.click(200, 150)
            time.sleep(0.5)

    def minimize(self):
        self.uncover()
        self.small = True
        if MAC:
            self.key(46, command=True)
        else:
            self.w.U.ShowWindow(self.window, 6)
        time.sleep(2)

    def key(self, code, command=False):
        if MAC:
            jxa(MAC_KEY % (code, 0x100000 if command else 0, self.pid))
        else:
            self.w.press(code)

    def space(self):
        self.key(49 if MAC else 0x20)

    def quiet(self, seconds):
        """All frames are cached: none was drawn for a while."""
        end = time.time() + seconds
        while time.time() < end:
            before = os.path.getsize(self.said)
            time.sleep(3)
            if os.path.getsize(self.said) - before < 2000:
                return
        print("still caching", flush=True)

    def panel(self, *path):
        """Clicks through the Window menu (Windows)."""
        from use_mouse import Mouse
        self.front()
        Mouse(self.bae, "").menu("Window", *path)
        time.sleep(5)
        self.bae.shot(path[-1])

    def tree(self):
        """BAE and the helpers it started (AE plug-ins)."""
        parent = parents()
        found = [self.pid]
        for one in found:
            found += [p for p, of in parent.items() if of == one and p not in found]
        return found


def parents():
    """Every process and the one that started it."""
    if not WINDOWS:
        text = subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout
        return {int(a): int(b) for a, b in (line.split() for line in text.splitlines() if line.strip())}
    import ctypes as C
    from ctypes import wintypes as W

    class Entry(C.Structure):
        _fields_ = [("size", W.DWORD), ("usage", W.DWORD), ("pid", W.DWORD), ("heap", C.c_size_t), ("module", W.DWORD),
                    ("threads", W.DWORD), ("parent", W.DWORD), ("priority", W.LONG), ("flags", W.DWORD),
                    ("exe", W.WCHAR * 260)]

    kernel = C.WinDLL("kernel32")
    kernel.CreateToolhelp32Snapshot.restype = W.HANDLE
    all_, one, found = W.HANDLE(kernel.CreateToolhelp32Snapshot(2, 0)), Entry(C.sizeof(Entry)), {}
    more = kernel.Process32FirstW(all_, C.byref(one))
    while more:
        found[one.pid] = one.parent
        more = kernel.Process32NextW(all_, C.byref(one))
    kernel.CloseHandle(all_)
    return found


def processor(pids):
    """Seconds of the processor these programs have had."""
    if WINDOWS:
        import ctypes as C
        from ctypes import wintypes as W
        kernel = C.WinDLL("kernel32")
        kernel.OpenProcess.restype = W.HANDLE
        total = 0
        for pid in pids:
            handle = kernel.OpenProcess(0x1000, False, pid)
            if handle:
                times = [W.FILETIME() for _ in range(4)]
                if kernel.GetProcessTimes(W.HANDLE(handle), *map(C.byref, times)):
                    total += sum((t.dwHighDateTime << 32 | t.dwLowDateTime) / 1e7 for t in times[2:])
                kernel.CloseHandle(W.HANDLE(handle))
        return total
    total = 0
    said = subprocess.run(["ps", "-o", "time=", "-p", ",".join(map(str, pids))], capture_output=True, text=True)
    for line in said.stdout.split():
        days, _, clock = line.rpartition("-")
        seconds = 0
        for part in clock.split(":"):
            seconds = seconds * 60 + float(part)
        total += seconds + 86400 * int(days or 0)
    return total


def card(pids):
    """macOS: seconds of the graphics card these programs have had."""
    said = subprocess.run(["/usr/sbin/ioreg", "-r", "-c", "AGXDeviceUserClient", "-l"], capture_output=True, text=True)
    used, total = None, 0
    for line in said.stdout.splitlines():
        if "AppUsage" in line:
            used = sum(int(n) for n in re.findall(r'"accumulatedGPUTime"=(\d+)', line))
        elif "IOUserClientCreator" in line and used is not None:
            if int(re.search(r'"pid (\d+)', line).group(1)) in pids:
                total += used / 1e9
            used = None
    return total


def memory(pids):
    """Windows: the GB all programs together can still ask for, and what these have asked for."""
    import ctypes as C
    from ctypes import wintypes as W

    class Status(C.Structure):
        _fields_ = [("size", W.DWORD), ("load", W.DWORD)] + [(n, C.c_uint64) for n in (
            "phys", "phys_free", "commit", "commit_free", "virtual", "virtual_free", "more")]

    class Counters(C.Structure):
        _fields_ = [("size", W.DWORD), ("faults", W.DWORD)] + [(n, C.c_size_t) for n in (
            "peak_set", "set", "a", "b", "c", "d", "pagefile", "peak_pagefile")]

    kernel = C.WinDLL("kernel32")
    kernel.OpenProcess.restype = W.HANDLE
    status, own = Status(C.sizeof(Status)), 0
    kernel.GlobalMemoryStatusEx(C.byref(status))
    for pid in pids:
        handle = kernel.OpenProcess(0x1000, False, pid)
        if handle:
            found = Counters(C.sizeof(Counters))
            if kernel.K32GetProcessMemoryInfo(W.HANDLE(handle), C.byref(found), found.size):
                own += found.pagefile
            kernel.CloseHandle(W.HANDLE(handle))
    return status.commit_free / 2**30, own / 2**30


class Guard(threading.Thread):
    """Ends BAE and the measurement where the computer is needed: too little memory is left, BAE takes
    too much, or it is time."""

    def __init__(self, a):
        super().__init__(daemon=True)
        self.a, self.program = a, None
        if a.until:
            now = time.localtime()
            hours, minutes = map(int, a.until.split(":"))
            left = (hours * 60 + minutes - now.tm_hour * 60 - now.tm_min) % 1440
            self.end = time.time() + left * 60 - now.tm_sec
        else:
            self.end = None
        if WINDOWS and a.begin and memory([])[0] < a.begin:
            sys.exit(f"not begun: {memory([])[0]:.1f} GB free, {a.begin} wanted")
        self.start()

    def why(self, program):
        if self.end and time.time() >= self.end:
            return f"it is {self.a.until}"
        if WINDOWS and (self.a.least or self.a.most):
            free, own = memory(program.tree())
            if self.a.least and free < self.a.least:
                return f"only {free:.1f} GB free"
            if self.a.most and own > self.a.most:
                return f"BAE has {own:.1f} GB"
        return None

    def run(self):
        while True:
            time.sleep(0.3)
            program = self.program
            why = program and self.why(program)
            if why:
                if WINDOWS:
                    subprocess.run(["taskkill", "/F", "/T", "/PID", str(program.pid)], capture_output=True)
                else:
                    program.process.kill()
                if program.over:
                    program.over.kill()
                print(f"STOPPED: {why}; the state it was in does not count", flush=True)
                os._exit(3)


class Engines(threading.Thread):
    """Windows: how busy the programs keep the engines of the graphics card."""

    def __init__(self, pids, seconds):
        super().__init__(daemon=True)
        self.pids, self.seconds, self.busy = pids, seconds, None
        self.start()

    def run(self):
        # Those of these programs alone: all of a computer with many take seconds to read, or fail.
        names = ",".join(f"'\\GPU Engine(pid_{pid}_*)\\Utilization Percentage'" for pid in self.pids)
        ask = (f"Get-Counter {names} -SampleInterval 2 -MaxSamples {max(1, self.seconds // 2)} -ErrorAction SilentlyContinue"
               " | % { $_.CounterSamples | % { \"$($_.InstanceName) $($_.CookedValue)\" }; '--' }")
        said = subprocess.run(["powershell", "-NoProfile", "-Command", ask], capture_output=True, text=True).stdout
        rounds, engines = said.count("--"), collections.Counter()
        for line in said.splitlines():
            found = re.match(r"pid_\d+_.*_phys_(\d+)_eng_(\d+)_engtype_(.*) ([\d.,]+)", line)
            if found:
                engines[f"{found[3]} {found[1]}.{found[2]}"] += float(found[4].replace(",", "."))
        # (Nothing said is not nothing used.)
        if rounds and engines:
            self.busy = {name: value / rounds for name, value in engines.items()}


def look(program, seconds):
    """What is used for so long, and the pictures drawn."""
    pids = program.tree()
    start = os.path.getsize(program.said)
    engines = Engines(pids, seconds) if WINDOWS else None
    began, cpu, gpu = time.time(), processor(pids), card(pids) if MAC else 0
    time.sleep(seconds)
    took = time.time() - began
    cpu, gpu = processor(pids) - cpu, card(pids) - gpu if MAC else 0
    with open(program.said, "rb") as file:
        file.seek(start)
        text = re.sub(r"\x1b\[[0-9;]*m", "", file.read(os.path.getsize(program.said) - start).decode("utf-8", "replace"))
    why, frames, shown, unseen = collections.Counter(), 0, 0, 0
    for line in text.splitlines():
        if "bae_frame" in line:
            frames += 1
        if "bae_why" in line and (found := re.search(r'why="?([^"]*)"?', line)):
            for one in found[1].split(" + "):
                why[one.strip()] += 1
            unseen += "unseen" in line
        shown += " rendered " in line and "bae_ui_motion::viewer" in line
    if engines:
        engines.join()
    busy = 100 * gpu / took
    if engines:
        busy = max(engines.busy.values()) if engines.busy else None
    return {
        "seconds": round(took, 1), "pictures": frames, "a_second": round(frames / took, 2),
        "cpu": round(100 * cpu / took, 1), "gpu": None if busy is None else round(busy, 1),
        "engines": {k: round(v, 1) for k, v in sorted(engines.busy.items()) if v >= 0.1} if engines and engines.busy else None,
        "comp_frames": shown, "unseen": unseen, "helpers": len(pids) - 1, "why": why.most_common(8),
    }


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("bae")
    p.add_argument("out")
    p.add_argument("--seconds", type=int, default=15, help="for each state; what BAE does by the clock it does every 4 s")
    p.add_argument("--only", help="these states, with commas between them")
    p.add_argument("--project", help="opened with BAE's own command instead of the comp made here")
    p.add_argument("--note", default="", help="said with the results")
    p.add_argument("--effect", help="an AE plug-in's match name: its panel is open in one more state")
    p.add_argument("--reserve", type=int, help="GB of memory the preview cache leaves to others")
    p.add_argument("--begin", type=float, help="Windows: not begun with fewer GB of memory free")
    p.add_argument("--least", type=float, help="Windows: ended where fewer GB are free")
    p.add_argument("--most", type=float, help="Windows: ended where BAE has more GB")
    p.add_argument("--until", help="ended at this time, 06:15")
    a = p.parse_args()
    os.makedirs(a.out, exist_ok=True)
    guard = Guard(a)
    done = {}
    only = a.only.split(",") if a.only else None
    b = None

    def state(name, make):
        if only and name not in only:
            return
        if b.process.poll() is not None:
            sys.exit(f"BAE ended with {b.process.returncode}")
        make()
        done[name] = found = look(b, a.seconds)
        print(f"{name:22} {found['a_second']:7.2f} pictures/s  cpu {found['cpu']:6.1f} %  gpu {'?' if found['gpu'] is None else found['gpu']:>5} %"
              f"  comp frames {found['comp_frames']}  helpers {found['helpers']}", flush=True)
        for who, times in found["why"]:
            print(f"      {times:6} {who}", flush=True)
        with open(os.path.join(a.out, "use.json"), "w") as file:
            json.dump({"note": a.note, "states": done}, file, indent=1)

    def start(settings, comp):
        """BAE with the project, once what it prepares after its start is over."""
        nonlocal b
        if a.reserve:
            settings = {**settings, "memory_cpu.ram_reserved_for_other_apps_gb": a.reserve}
        b = guard.program = Program(os.path.abspath(a.bae), a.out, settings)
        assert b.until(b.endpoint, 120), "no endpoint"
        time.sleep(5)
        b.front()
        if comp and a.project:
            subprocess.run([b.exe, a.project], env={**os.environ, "BAE_HOME": b.home}, timeout=60)
            time.sleep(20)
            print(b.script(OPEN_FIRST_COMP)[:200], flush=True)
        elif comp:
            print(b.script(COMP % comp)[:200], flush=True)
        b.prepared()

    def play(on):
        b.front()
        if b.plays != on:
            b.space()
            b.plays = on
            time.sleep(5 if on else 1)

    def shown(play_on, then=lambda: None):
        play(play_on)
        then()

    def played():
        play(True)
        play(False)

    def saved():
        place = os.path.abspath(os.path.join(a.out, "idle.bae")).replace("\\", "/")
        print(b.script(SAVE % json.dumps(place))[:200], flush=True)
        time.sleep(3)

    changed = [40]

    def edited(then=lambda: None):
        b.front()
        then()
        changed[0] += 7
        b.script(CHANGE % (1, changed[0]))
        time.sleep(3)

    def effect():
        print(b.script(PLUG_IN % json.dumps(a.effect))[:200], flush=True)
        b.front()
        b.key(99 if MAC else 0x72)  # F3: Effect Controls
        time.sleep(5)

    # Caching while idle begins after 8 s by itself, and is a state of its own here.
    quiet = {"previews.cache_frames_when_idle": False, "startup_repair.enable_home_screen": False}
    caches = {**quiet, "previews.cache_frames_when_idle": True, "previews.idle_delay_before_caching": 2}
    runs = [
        ({}, None, [("start_page", lambda: b.front())]),
        (quiet, LIGHT, [
            ("front", lambda: b.front()),
            ("other_in_front", lambda: b.cover(False)),
            ("covered", lambda: b.cover(True)),
            ("minimized", lambda: shown(False, b.minimize)),
            ("after_playback", played),
            ("saved_and_shared", saved),
            ("playing", lambda: play(True)),
            ("playing_covered", lambda: shown(True, lambda: b.cover(True))),
            ("playing_minimized", lambda: shown(True, b.minimize)),
            # As the panels of many scripts do: something is looked at twice a second.
            ("script_that_looks", lambda: shown(False, lambda: b.script(LOOKS))),
        ]),
        # (The page is one of an unsigned extension: PlayerDebugMode has to be on for it.)
        (quiet, LIGHT, [
            ("script_panel", lambda: b.panel("idle panel.jsx")),
            ("page_that_asks", lambda: b.panel("Extensions", "Idle Page")),
        ] if WINDOWS else []),
        (quiet, LIGHT, [("plug_in_panel", effect)] if a.effect else []),
        (caches, LONG, [
            ("caching_front", edited),
            ("caching_covered", lambda: edited(lambda: b.cover(True))),
            ("caching_minimized", lambda: edited(b.minimize)),
            ("cached", lambda: (b.front(), b.quiet(60))),
        ]),
    ]
    for settings, comp, states in runs:
        if not states or only and not any(name in only for name, _ in states):
            continue
        try:
            start(settings, comp)
            for name, make in states:
                state(name, make)
        finally:
            guard.program = None
            if b:
                b.uncover()
                b.process.kill()


if __name__ == "__main__":
    main()
