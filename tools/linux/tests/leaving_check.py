#!/usr/bin/env python3
"""Ends the program from outside, in each of the ways a desktop, a system or a user does it, and looks what became
of work that was not saved and what the next start says.

  leaving_check.py BAE eyes.aep FOLDER [NAME...]      pictures and what the program said go to FOLDER

One line for each step: "ok ..." or "FAILED ...". NAME: only the parts whose names begin so. Needs Xvfb, openbox,
xdotool, ImageMagick; those about a share need FUSE, too, and are "skipped" where the system refuses it. A log-out itself
(the desktop asks, Cancel stops it) needs a real desktop."""
import ctypes
import glob
import json
import os
import pathlib
import resource
import shutil
import signal
import subprocess
import sys
import threading
import time
import urllib.request

bae, project, out, only = sys.argv[1], pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3]), sys.argv[4:]
shutil.rmtree(out, ignore_errors=True)
out.mkdir(parents=True)
# (Nobody wants the memory of the ones that crash in a file.)
resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
failed = 0


def step(name, good, note=""):
    global failed
    failed += not good
    print(f"{'ok    ' if good else 'FAILED'} {name}" + (f": {note}" if note != "" else ""), flush=True)
    return good


def until(what, seconds=60):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if what():
                return True
        except (OSError, ValueError, LookupError):
            pass
        time.sleep(0.05)
    return False


class Desk:
    """A screen, a home and the programs on it."""

    def __init__(self, name):
        self.folder = out / name
        self.home = self.folder / "home"
        self.home.mkdir(parents=True)
        self.film = self.folder / "work.aep"
        shutil.copy(project, self.film)
        # Its boxes are only written down.
        tools = self.folder / "bin"
        tools.mkdir()
        for box in ("kdialog", "zenity", "notify-send"):
            (tools / box).write_text(f'#!/bin/sh\nprintf "%s\\n" "$0" "$@" >>"{self.folder}/boxes.txt"\nsleep 0.5\n')
            (tools / box).chmod(0o755)
        number, write = os.pipe()
        self.screen = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "1600x1000x24", "-dpi", "96"], pass_fds=[write], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(write)
        with os.fdopen(number) as says:  # (All of the line: a screen that cannot write the rest of it ends.)
            display = ":" + says.readline().strip()
        self.env = dict(os.environ, DISPLAY=display, BAE_HOME=str(self.home), BAE_LANG="en", RUST_BACKTRACE="1", PATH=f"{tools}:{os.environ['PATH']}")
        self.env.setdefault("VK_LOADER_DRIVERS_SELECT", "*lvp*")
        self.env.pop("WAYLAND_DISPLAY", None)
        # (No session of the machine this runs on.)
        self.env.pop("SESSION_MANAGER", None)
        self.manager = subprocess.Popen(["openbox"], env=self.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.programs = []

    def __enter__(self):
        return self

    def __exit__(self, *_):
        for p in self.programs:
            if p.poll() is None:
                p.kill()
        # (One that is killed leaves its files in /tmp.)
        self.manager.terminate()
        self.screen.terminate()
        for p in (*self.programs, self.manager, self.screen):
            p.wait()

    def run(self, *files, **more):
        said = open(self.folder / f"said-{len(self.programs) + 1}.txt", "w")
        self.programs.append(subprocess.Popen([bae, *map(str, files)], env=dict(self.env, **more), stdout=said, stderr=subprocess.STDOUT))
        return self.programs[-1]

    def start(self, *files):
        """Until its window is there and answers, with the project open."""
        for old in glob.glob(f"{self.home}/**/mcp-endpoint.json", recursive=True):
            os.remove(old)
        program = self.run(*files)
        self.session = None
        if not until(lambda: program.poll() is not None or ("Eyes 1" in self.comps() if files else self.comps()), 120):
            step("the program starts", False)
        return program

    def ask(self, name, **arguments):
        """The program's own MCP endpoint."""
        at = json.load(open(glob.glob(f"{self.home}/**/mcp-endpoint.json", recursive=True)[0]))

        def send(method, params, number=None):
            body = {"jsonrpc": "2.0", "method": method, "params": params, **({"id": number} if number else {})}
            head = {"Authorization": "Bearer " + at["token"], "Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
            if self.session:
                head["Mcp-Session-Id"] = self.session
            opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
            with opener.open(urllib.request.Request(at["url"], json.dumps(body).encode(), head), timeout=60) as r:
                self.session = r.headers.get("Mcp-Session-Id") or self.session
                said = r.read()
            return json.loads(said) if said.strip() else None

        if not self.session:
            send("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}}, 1)
            send("notifications/initialized", {})
        result = send("tools/call", {"name": name, "arguments": arguments}, 2).get("result", {})
        return json.loads("".join(c.get("text", "") for c in result.get("content", [])))

    def script(self, source):
        return self.ask("script_run", source=source)

    def sleeps(self):
        """The window answers nobody for as long as that takes."""
        try:
            self.script("$.sleep(30000)")
        except (OSError, ValueError, LookupError):
            pass  # (The program ended meanwhile.)

    def works(self, name):
        """A change that is not saved."""
        self.script(f'app.project.items.addComp("{name}", 400, 300, 1, 2, 25)')
        time.sleep(0.5)

    def comps(self):
        return json.dumps(self.ask("prim_find", prim_type="Comp", limit=50))

    def key(self, *names):
        for name in names:
            subprocess.run(["xdotool", "key", "--clearmodifiers", name], env=self.env, capture_output=True)
            time.sleep(0.3)

    def shot(self, name):
        subprocess.run(["import", "-window", "root", str(self.folder / f"{name}.png")], env=self.env)

    def copies(self, folder=None):
        return sorted(glob.glob(f"{folder or self.folder}/**/*crash recovery*.bae", recursive=True))

    def boxes(self):
        said = self.folder / "boxes.txt"
        return said.read_text() if said.exists() else ""

    def left(self):
        """What the last end left for the next start to look at."""
        names = ("session-running", "last-crash.txt")
        return [n for n in names if glob.glob(f"{self.home}/**/{n}", recursive=True)]


class Refused(Exception):
    pass


def own_mounts():
    """From here on nobody but this program and what it starts sees what it mounts. A user who is not root is root of
    that much."""
    user, group = os.getuid(), os.getgid()
    try:
        os.unshare(os.CLONE_NEWNS | (os.CLONE_NEWUSER if user else 0))
        if user:
            for name, text in (("setgroups", "deny"), ("uid_map", f"0 {user} 1"), ("gid_map", f"0 {group} 1")):
                pathlib.Path("/proc/self", name).write_text(text)
        subprocess.run(["mount", "--make-rprivate", "/"], check=True)
    except (OSError, AttributeError, subprocess.CalledProcessError) as error:
        raise Refused(f"no mounts of its own: {error}") from None


class Share:
    """The desk's project is on a share."""

    are_own = False

    def __init__(self, desk):
        if not Share.are_own:
            own_mounts()
            Share.are_own = True
        self.desk, self.files, self.folder = desk, desk.folder / "server", desk.folder / "share"
        self.files.mkdir()
        self.folder.mkdir()
        self.mount()
        desk.film = pathlib.Path(shutil.copy(desk.film, self.folder))

    def mount(self):
        said = open(self.desk.folder / "share.txt", "a")
        self.server = subprocess.Popen([sys.executable, "-I", pathlib.Path(__file__).with_name("share.py"), self.files, self.folder], stderr=said)
        self.desk.programs.append(self.server)
        if not until(lambda: self.server.poll() is not None or os.path.ismount(self.folder), 5) or self.server.poll():
            raise Refused((self.desk.folder / "share.txt").read_text().strip())

    def unmount(self):
        """Its folder stays, and is empty."""
        subprocess.run(["umount", "-l", self.folder], check=True)
        self.server.wait(5)

    def stands_still(self):
        self.server.send_signal(signal.SIGSTOP)
        time.sleep(0.2)


def ends(what, program, codes, within):
    """How the program ended after what was done to it just now."""
    began = time.time()
    try:
        ended = program.wait(within + 20)
    except subprocess.TimeoutExpired:
        ended = "it did not"
    took = time.time() - began
    step(f"{what}: it ends within {within} s", ended in codes and took < within, f"code {ended} after {took:.1f} s")


def nothing_unsaved(desk):
    program = desk.start(desk.film)
    program.terminate()
    ends("SIGTERM with nothing unsaved", program, [0], 8)
    step("there is no copy, and nothing for the next start", not desk.copies() and not desk.left(), desk.copies() + desk.left())
    program = desk.start()
    time.sleep(2)
    desk.shot("next")
    step("the next start asks nothing", "left a report" not in (desk.folder / "said-2.txt").read_text())
    program.send_signal(signal.SIGINT)
    ends("SIGINT", program, [0], 8)


def unsaved(desk):
    program = desk.start(desk.film)
    desk.works("Not Saved")
    program.terminate()
    ends("SIGTERM with unsaved work", program, [0], 8)
    step("there is one copy, beside the project", len(desk.copies()) == 1 and "BAE Auto-Save" in desk.copies()[0], desk.copies())
    step("the session is one that ended", "session-running" not in desk.left(), desk.left())
    program = desk.start()
    time.sleep(2)
    desk.shot("next")
    desk.key("Return")
    step("the next start offers the copy, Enter opens it", until(lambda: "Not Saved" in desk.comps(), 30))
    desk.shot("opened")


def no_screen(desk):
    program = desk.start(desk.film)
    desk.works("Not Saved")
    desk.screen.terminate()
    ends("the X server goes", program, [1], 8)
    step("there is a copy", len(desk.copies()) == 1, desk.copies())
    said = (desk.folder / "said-1.txt").read_text()
    step("it is no crash", "panicked" not in said and "BAE crashed" not in said)


def hangs(desk):
    # (KDE's "Terminate" is SIGABRT, and four seconds later SIGKILL.)
    for name, within in (("SIGTERM", 5), ("SIGABRT", 3)):
        program = desk.start(desk.film)
        desk.key("Escape")
        desk.works(f"Before {name}")
        copies = len(desk.copies())
        threading.Thread(target=desk.sleeps, daemon=True).start()
        time.sleep(1.5)
        program.send_signal(getattr(signal, name))
        ends(f"{name} while a script runs", program, [1], within)
        step("there is a copy", len(desk.copies()) == copies + 1, len(desk.copies()))


def dialog(desk):
    # (A stand-in for the one of KDE's, which is there for BAE's windows of X11 on its desktop.)
    desk.env.update(WAYLAND_DISPLAY="none", XDG_CURRENT_DESKTOP="KDE")
    number = desk.folder / "dialog.txt"
    (desk.folder / "bin/kdialog").write_text(f'#!/bin/sh\necho $$ >"{number}"\nexec sleep 60\n')
    program = desk.start(desk.film)
    desk.works("Not Saved")

    def opens():
        # (A message about fonts may come first.)
        desk.key("Escape", "ctrl+i")
        return until(lambda: number.read_text().strip(), 4)

    step("a dialog for files opens", any(opens() for _ in range(5)))
    program.terminate()
    ends("SIGTERM meanwhile", program, [0], 5)
    step("there is a copy", len(desk.copies()) == 1, desk.copies())
    step("the dialog is gone, too", not pathlib.Path("/proc", number.read_text().strip()).exists())


def early(desk):
    for after in (0.05, 0.3, 0.6, 1, 2):
        program = desk.run(desk.film)
        time.sleep(after)
        program.terminate()
        ends(f"SIGTERM {after} s after the start", program, [0, 1, -signal.SIGTERM], 5)
    step("there is no copy, and nothing to tell", not desk.copies() and "last-crash.txt" not in desk.left(), desk.copies() + desk.left())
    time.sleep(1)
    step("nobody is told that it did not start", not desk.boxes(), desk.boxes())
    desk.start()


def stopped(desk):
    program = desk.start()
    program.send_signal(signal.SIGSTOP)
    second = desk.run(desk.film)
    ends("a second start while the first stands still", second, [1], 12)
    step("a box says why", f"process {program.pid}" in desk.boxes(), desk.boxes().strip().splitlines()[-1:])
    program.send_signal(signal.SIGCONT)
    step("the first one has the file once it goes on", until(lambda: "Eyes 1" in desk.comps(), 60))


def twice(desk):
    both = [desk.run(), desk.run(desk.film)]
    step("of two starts one stays", until(lambda: any(p.poll() is not None for p in both), 60))
    ended = [p.poll() for p in both]
    step("the other one ends well, without a box", sorted(ended, key=str) == [0, None] and not desk.boxes(), f"{ended} {desk.boxes()}")
    desk.session = None
    step("the file is open in the one that stays", until(lambda: "Eyes 1" in desk.comps(), 90))


def crash(desk):
    # (A debug build unwinds, a release build aborts.)
    ends("a crash", desk.run(desk.film, BAE_DEBUG_PANIC="ui"), [101, -signal.SIGABRT], 90)
    step("it is told as one", "last-crash.txt" in desk.left(), desk.left())


def threads(program, name):
    listed = subprocess.run(["ps", "-L", "-o", "lwp=,comm=", "-p", str(program.pid)], capture_output=True, text=True)
    return [int(line.split()[0]) for line in listed.stdout.splitlines() if line.split()[1].startswith(name)]


def library(desk):
    # (What a graphics driver does that touches memory it must not. None of the program's code runs then.)
    program = desk.start(desk.film)
    desk.works("Not Saved")
    program.send_signal(signal.SIGSEGV)
    ends("a crash in a library", program, [-signal.SIGSEGV], 10)
    step("there is a copy", len(desk.copies()) == 1, desk.copies())
    step("it is told as a crash", "last-crash.txt" in desk.left(), desk.left())
    # (A box stays until somebody closes it, and the start goes on meanwhile. Here it is closed when that has come to
    # the graphics driver: that has a watch over it, which tells of a crash when BAE is gone.)
    closed = desk.folder / "closed"
    for box in (desk.folder / "bin").iterdir():
        box.write_text(box.read_text().replace("sleep 0.5", f'until [ -e "{closed}" ]; do sleep 0.02; done'))
    program = desk.run(desk.film)
    # (As early as BAE hears of a crash, in the thread that reads the fonts.)
    until(lambda: threads(program, "bae-faults"))
    ctypes.CDLL(None).tgkill(program.pid, threads(program, "bae-text-prev")[0], int(signal.SIGSEGV))
    watches = ["pgrep", "-fP", str(program.pid), "--", "--say"]
    until(lambda: subprocess.run(watches, stdout=subprocess.DEVNULL).returncode == 0, 2)
    closed.touch()
    ends("one while it starts", program, [-signal.SIGSEGV], 10)
    time.sleep(1.5)
    step("one box says so", desk.boxes().count("BAE stopped while") == 1 and "SIGSEGV" in desk.boxes(), desk.boxes())


def share_stands_still(desk):
    share = Share(desk)
    program = desk.start(desk.film)
    desk.works("Not Saved")
    share.stands_still()
    # As KDE's "Terminate" does it: SIGABRT, and four seconds later SIGKILL.
    began = time.time()
    program.send_signal(signal.SIGABRT)
    step("three seconds after SIGABRT there is a copy on this computer", until(lambda: desk.copies(desk.home), 3), desk.copies(desk.home))
    time.sleep(max(0, began + 4 - time.time()))
    program.kill()
    program.wait()
    desk.start()
    time.sleep(2)
    desk.shot("next")
    desk.key("Return")
    step("the next start offers it, still without the share; Enter opens it", until(lambda: "Not Saved" in desk.comps(), 30))


def share_is_unmounted(desk):
    share = Share(desk)
    program = desk.start(desk.film)
    desk.works("Not Saved")
    share.unmount()
    program.terminate()
    ends("SIGTERM after the share was unmounted", program, [0], 8)
    left = list(share.folder.iterdir())
    step("there is a copy on this computer, and none in the empty folder", len(desk.copies()) == 1 and not left, [desk.copies(), left])


def share_comes_later(desk):
    share = Share(desk)
    program = desk.start(desk.film)
    desk.works("Not Saved")
    program.terminate()
    ends("SIGTERM with the share there", program, [0], 8)
    step("the copy is on the share, beside the project", len(desk.copies(share.files)) == 1 and not desk.copies(desk.home), desk.copies())
    share.unmount()
    desk.start()
    time.sleep(2)
    desk.shot("next")
    share.mount()
    desk.run(desk.film)
    step("the share comes after the next start, and the project is opened", until(lambda: "Eyes 1" in desk.comps(), 60))
    time.sleep(2)
    desk.shot("asks")
    # (The start said that the folder is not there. That message would take the key if it still stood.)
    desk.key("Return")
    step("it offers the copy, Enter opens it", until(lambda: "Not Saved" in desk.comps(), 30))


for part in (nothing_unsaved, unsaved, no_screen, hangs, dialog, early, stopped, twice, crash, library, share_stands_still, share_is_unmounted, share_comes_later):
    if only and not any(part.__name__.startswith(name) for name in only):
        continue
    print(f"-- {part.__name__}", flush=True)
    with Desk(part.__name__) as desk:
        try:
            part(desk)
        except Refused as why:
            print(f"skipped {part.__name__}: {why}", flush=True)
        except Exception as error:
            step(f"{part.__name__} goes on to its end", False, repr(error))
sys.exit(1 if failed else 0)
