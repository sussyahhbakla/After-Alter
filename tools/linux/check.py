#!/usr/bin/env python3
"""Checks the program after a change, on a machine without a graphics card or a screen.

  tools/linux/check.py                 quick: about two minutes after the build
  tools/linux/check.py effects text    one or more areas (see AREAS below, or --list)
  tools/linux/check.py full            all of them, before a version goes out

One line for each part, the logs are in target/check. A test in known-failures.txt may fail; any other failure
fails the check, and a listed test that passes again is named, so that the list gets shorter.
Needs what CLAUDE.md names, and Python with NumPy and Pillow for the comparison of whole projects.
"""
import argparse
import concurrent.futures
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
HERE = ROOT / "tools/linux"
OUT = ROOT / "target/check"
BAE = ROOT / "target/debug/bae"
JOBS = max(1, (os.cpu_count() or 2) // 2)

# A test program of cargo's: (crate, names of the programs, more arguments). "" is the crate's own tests.
QUICK_TESTS = {
    "aep": [("bae-interop-ae", "aep aep_layout format import update_aep versions write_aep")],
    "pictures": [("bae-render", "ae_golden")],
    "text and shapes": [("bae-text", "ae_layouts ae_styles animators cpu faux font_fallback"), ("bae-vector", "cpu graph shape_operators")],
}
AREAS = {
    "projects": ["program", "whole projects", ("the project files", [("bae-interop-ae", "*"), ("bae-import", "*"), ("bae-interop-psd", "*"), ("bae-interop-ai", "*")])],
    "effects": [("effects", [("bae-effects", "*")])],
    "render": [("renderer", [("bae-render", "*")])],
    "text": [("text and shapes", [("bae-text", "*"), ("bae-vector", "*")]), ("the same as on a card", [("bae-text", "cpu gpu"), ("bae-vector", "cpu evaluated gpu")])],
    "media": [("movies, pictures, sound", [("bae-media", "*")])],
    "scripts": [("scripts", [("bae-extendscript", "*"), ("bae-script", "*")])],
    "interface": [("interface", [("bae-ui", "*"), ("bae-ui-motion", "*"), ("bae-catalog", "*"), ("bae-prefs", "*"), ("bae-i18n", "*"), ("bae-actions", "*")])],
    "program": ["program", ("the program's own", [("bae-shell", "*"), ("bae", "*"), ("bae-host", "*"), ("bae-platform", "*"), ("bae-agent", "*"), ("bae-app", "*")]), "window", "leaving"],
    "rest": [("model and tools", [(c, "*") for c in "bae-model bae-motion bae-anim bae-color bae-track bae-package bae-delta bae-ipc bae-gpu xtask".split()]),
             ("plug-ins and sharing", [(c, "*") for c in "bae-sync bae-hub bae-market bae-update bae-plugin bae-plugin-sdk bae-aex bae-aex-host bae-cep bae-ui-collab bae-ui-market bae-vision".split()])],
}
# Longer than this and something hangs, in seconds.
LIMIT = 1500


def environment():
    env = dict(os.environ, BAE_REQUIRE_GPU="1", BAE_GPU_BACKEND="vulkan", BAE_GPU_ADAPTER="software", VK_LOADER_DRIVERS_SELECT="*lvp*",
               BAE_HOME=str(OUT / "home"), TMPDIR=str(OUT / "tmp"), BAE_LANG="en", BAE_LOG="warn", RUST_BACKTRACE="1", CI="1")
    env.pop("WAYLAND_DISPLAY", None)
    for d in (env["BAE_HOME"], env["TMPDIR"]):
        os.makedirs(d, exist_ok=True)
    return env


ENV = environment()
PLAIN = [sys.executable, str(HERE / "tests/offline.py"), "--plain"]


def known_failures():
    known = {}
    for line in (HERE / "known-failures.txt").read_text().splitlines():
        line, _, why = line.partition("#")
        if line.strip():
            known[" ".join(line.split())] = why.strip()
    return known


KNOWN = known_failures()


def said(name):
    return OUT / (re.sub(r"\W+", "-", name) + ".txt")


def run(name, command, env=None, cwd=ROOT, limit=LIMIT):
    """Runs a command with its output in the log `name`; its end code, or what went wrong."""
    with open(said(name), "a") as log:
        log.write("$ " + " ".join(map(str, command)) + "\n")
        log.flush()
        p = subprocess.Popen([str(c) for c in command], cwd=cwd, env=env or ENV, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return p.wait(limit)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, 9)
            p.wait()
            return f"no end within {limit} s"


# What to build. The program is always named too: so cargo gives all crates the features they have in it and
# does not build half of them a second time.
def build(wanted):
    crates = sorted({c for c, _ in wanted})
    command = ["cargo", "test", "--locked", "--no-run", "--message-format=json-render-diagnostics", "-p", "bae"]
    for c in crates:
        command += ["-p", c] if c != "bae" else []
    if all("*" not in names for _, names in wanted):
        for name in sorted({n for _, names in wanted for n in names.split()}):
            command += ["--test", name]
    else:
        command.append("--tests")  # no examples
    with open(said("build"), "a") as log:
        log.write("$ " + " ".join(command) + "\n")
        log.flush()
        env = {k: v for k, v in os.environ.items() if k != "RUSTC_BOOTSTRAP"}
        r = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=log, text=True, env=env)
    programs = {}
    for line in r.stdout.splitlines():
        m = json.loads(line) if line.startswith("{") else {}
        if m.get("executable") and m["profile"]["test"]:
            crate = pathlib.Path(m["manifest_path"]).parent.name
            programs[(crate, m["target"]["name"])] = m["executable"]
    return r.returncode == 0, programs


def test(name, tests, programs, env=None):
    """Runs test programs; returns (good, text)."""
    want = []
    for crate, names in tests:
        for (c, n), exe in programs.items():
            if c == crate and ("*" in names or n in names.split()):
                want.append((c, n, exe))
    if not want:
        return False, "nothing was built for it"
    said(name).unlink(missing_ok=True)
    passed, new, old, cured, ran = 0, [], [], [], set()

    def one(job):
        crate, program, exe = job
        log = f"{name} {crate} {program}"
        said(log).unlink(missing_ok=True)
        end = run(log, [*PLAIN, exe, f"--test-threads={JOBS}"], env=dict(env or ENV, CARGO_MANIFEST_DIR=str(ROOT / "crates" / crate)), cwd=folder(crate))
        return crate, program, end, said(log).read_text(errors="replace")

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for crate, program, end, text in pool.map(one, want):
            passed += sum(int(n) for n in re.findall(r"^test result: \w+\. (\d+) passed", text, re.M))
            bad = set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED$", text, re.M)) | set(re.findall(r"^    (\S+)$", text.rpartition("\nfailures:\n")[2], re.M) if "\nfailures:\n" in text else [])
            ok = set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. ok$", text, re.M))
            for t in sorted(bad):
                (old if f"{crate} {program} {t}" in KNOWN else new).append(f"{crate} {program} {t}")
            if end != 0 and not bad:
                stopped = f"{crate} {program} ended with {end}"
                (old if f"{crate} {program} *" in KNOWN else new).append(stopped)
            cured += [f"{crate} {program} {t}" for t in sorted(ok) if f"{crate} {program} {t}" in KNOWN]
    text = f"{passed} passed" + (f", {len(old)} known failures" if old else "")
    if cured:
        text += "\n      passes again, take it off the list: " + "; ".join(cured)
    if new:
        text += "\n      FAILED: " + "\n      FAILED: ".join(new)
    return not new, text


def folder(crate):
    for parent in ("crates", "apps", "services", "."):
        if (ROOT / parent / crate / "Cargo.toml").exists():
            return ROOT / parent / crate
    return ROOT


def program(_):
    said("program").unlink(missing_ok=True)
    sample = unpacked("eyes")
    for command in (["--version"], ["--headless", "--smoke-test", "3", sample], ["render", sample, "-c", "Eyes 1", "--frame", "3", "-o", OUT / "frame.png", "--json"]):
        end = run("program", [*PLAIN, BAE, *command], limit=180)
        if end != 0:
            return False, f"bae {command[0]} ended with {end}"
    return True, subprocess.run([str(BAE), "--version"], capture_output=True, text=True, env=ENV).stdout.strip()


def projects(_):
    said("whole projects").unlink(missing_ok=True)
    end = run("whole projects", [*PLAIN, sys.executable, HERE / "projects_check.py", "--bae", BAE])
    text = said("whole projects").read_text(errors="replace")
    last = text.strip().splitlines()[-1] if text.strip() else ""
    bad = [l for l in text.splitlines() if l.startswith(("FAIL", "DIFF"))]
    return end == 0, last + "".join("\n      " + l for l in bad[:20])


def window(name):
    """tests/<name>_check.py: works the program on a virtual screen, and says "ok" or "FAILED" of each step."""
    said(name).unlink(missing_ok=True)
    missing = [p for p in ("Xvfb", "xdotool", "openbox", "import") if not shutil.which(p)]
    if missing:
        return False, "not installed: " + " ".join(missing)
    # CHECK_WINDOW_WITH: a command to start it with, e.g. one that waits for its turn when several are at work.
    before = os.environ.get("CHECK_WINDOW_WITH", "").split()
    end = run(name, [*before, *PLAIN, sys.executable, HERE / f"tests/{name}_check.py", BAE, unpacked("eyes"), OUT / name], limit=600)
    lines = said(name).read_text(errors="replace").splitlines()
    bad = [l for l in lines if l.startswith("FAILED")]
    good = len([l for l in lines if l.startswith("ok")])
    return end == 0 and not bad and good > 0, f"{good} steps right" + "".join("\n      " + l for l in bad)


def unpacked(name):
    """A project of the tests, unpacked."""
    import gzip
    to = OUT / f"{name}.aep"
    to.write_bytes(gzip.decompress((ROOT / f"crates/bae-interop-ae/tests/aep/{name}.aep.gz").read_bytes()))
    return to


def as_on_a_card():
    """The environment in which the software card says that it is a real one."""
    to = OUT / "pretend_card/libvulkan.so.1"
    source = HERE / "tests/pretend_card.c"
    if not to.exists() or to.stat().st_mtime < source.stat().st_mtime:
        to.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["cc", "-shared", "-fPIC", "-o", str(to), str(source), "-ldl"], check=True)
    return dict(ENV, LD_LIBRARY_PATH=str(to.parent), BAE_GPU_ADAPTER="")


PARTS = {"program": program, "whole projects": projects, "window": window, "leaving": window}


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("what", nargs="*", default=["quick"])
    p.add_argument("--list", action="store_true")
    o = p.parse_args()
    if o.list:
        print("quick full", *AREAS)
        return 0
    if o.what == ["quick"]:
        parts = ["program", "whole projects", *QUICK_TESTS.items(),
                 ("the same as on a card", [("bae-text", "cpu gpu"), ("bae-vector", "cpu evaluated gpu")]), "window"]
    else:
        names = list(AREAS) if "full" in o.what else o.what
        unknown = [n for n in names if n not in AREAS]
        if unknown:
            sys.exit(f"no such area: {' '.join(unknown)} (there are: quick full {' '.join(AREAS)})")
        parts = []
        for n in names:
            parts += [x for x in AREAS[n] if x not in parts]
    free = shutil.disk_usage(ROOT).free / 1e9
    if free < (30 if "full" in o.what else 6):
        print(f"only {free:.0f} GB of disk are free: the test programs may not fit")

    started, good = time.time(), True
    OUT.mkdir(parents=True, exist_ok=True)
    said("build").unlink(missing_ok=True)

    def line(name, ok, seconds, text):
        print(f"{'ok    ' if ok else 'FAILED'} {name:26} {seconds:6.0f} s  {text}", flush=True)

    t = time.time()
    end = run("build", ["cargo", "build", "--locked", "-p", "bae"], env=dict(os.environ))
    ok, programs = end == 0, {}
    tests = [x for x in parts if not isinstance(x, str)]
    if ok and tests:
        ok, programs = build([w for _, wanted in tests for w in wanted])
    line("build", ok, time.time() - t, "" if ok else "see " + str(said("build").relative_to(ROOT)))
    if not ok:
        print("\n".join(l for l in said("build").read_text(errors="replace").splitlines() if l.startswith("error"))[:3000])
        return 1
    for part in parts:
        t = time.time()
        if isinstance(part, str):
            ok, text = PARTS[part](part)
            name = part
        else:
            name, wanted = part
            ok, text = test(name, wanted, programs, as_on_a_card() if name == "the same as on a card" else None)
        good &= ok
        line(name, ok, time.time() - t, text)
    print(f"{'all is well' if good else 'NOT all is well'}, {time.time() - started:.0f} s; logs in {OUT.relative_to(ROOT)}")
    return 0 if good else 1


if __name__ == "__main__":
    sys.exit(main())
