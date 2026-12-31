"""Runs the tests of BAE's real window one after the other (Windows).

    python tools/windows/run_all.py path/to/bae.exe out_folder [name ...]

Only for a computer nobody uses: they take the keyboard, the pointer and the clipboard. Each has a
folder of its own in `out_folder`, with what it printed (`out.txt`), BAE's log and screenshots. Ends
with 1 where one of them found something. A new test is a line in TESTS (README.md).

Those of PICTURES open no window and leave the keyboard alone: they draw with the package's shaders,
which no test does that is compiled (Windows' compiler optimizes only what is shipped).
"""

import gzip
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SAMPLES = os.path.join(HERE, "..", "..", "crates", "bae-interop-ae", "tests", "aep")
# Its name, the sample project it opens, how many minutes it may take, further arguments.
TESTS = [
    ("paste_keys", "eyes", 15, []),
    ("press_keys", "eyes", 15, ["--often"]),
    ("reveal_keys", "eyes", 10, []),
    ("use_mouse", "eyes", 15, ["--often"]),
    ("change_scale", "eyes", 5, []),
    ("fetch_ahead", "eyes", 5, []),
    ("presets", "eyes", 20, []),
    ("quick_apply", "eyes", 15, []),
    ("quick_apply_keys", "eyes", 20, []),
    ("quiet_scripts", "eyes", 10, []),
    ("own_folders", "eyes", 15, []),
    ("import_from_ae", "eyes", 15, []),
    ("found_not_used", "eyes", 15, []),
    ("auto_save", "eyes", 25, []),
    ("card_gone", "eyes", 20, []),
    ("no_card_styles", "eyes", 10, []),
    ("h265", "eyes", 25, []),
    ("panel_checks", "eyes", 5, []),
    ("covered_panel", "eyes", 10, []),
    ("drag_edges", None, 10, []),
    ("docked_panel", "eyes", 30, []),
    ("close_one_panel", "eyes", 10, []),
    ("fill_expressions", "eyes", 10, []),
    ("solid_color", "eyes", 8, []),
    ("behind_others", "eyes", 8, []),
    ("plugin_market", "eyes", 15, []),
    ("market_built_in", "eyes", 25, []),
    ("market_typing", "eyes", 15, []),
    ("panels_remember", "eyes", 30, []),
]
# Without a graphics card one picture of these takes longer than a script may run: look at them on a computer with one.
TOO_SLOW = ["CC Drizzle", "CC Particle Systems II"]
# Its name, the script with its arguments, how many minutes it may take.
PICTURES = [
    ("shaders", ["shipped_shaders.py"], 15),
    *((f"shader_scenes_{part}", ["shipped_shaders.py", "--scenes", os.path.join(HERE, "shipped_scenes.jsx"), "--part", f"{part}/4"], 15) for part in range(1, 5)),
    *((f"shader_variants_{part}", ["effect_variants.py", "--part", f"{part}/4", "--minutes", "30", "--skip", *TOO_SLOW], 40) for part in range(1, 5)),
]


def main():
    # (A console of Windows has no word for a menu's arrow.)
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    wanted = sys.argv[3:]
    unknown = set(wanted) - {name for name, *_ in TESTS + PICTURES}
    if unknown:
        sys.exit(f"no such test: {', '.join(sorted(unknown))}")
    found = []
    jobs = [(name, minutes, [f"{name}.py"], sample, more) for name, sample, minutes, more in TESTS]
    jobs += [(name, minutes, script, None, []) for name, script, minutes in PICTURES]
    for name, minutes, (script, *first), sample, more in jobs:
        if wanted and name not in wanted:
            continue
        folder = os.path.join(out, name)
        os.makedirs(folder, exist_ok=True)
        projects = []
        if sample:
            projects = [os.path.join(folder, f"{sample}.aep")]
            with gzip.open(os.path.join(SAMPLES, f"{sample}.aep.gz")) as packed, open(projects[0], "wb") as unpacked:
                unpacked.write(packed.read())
        log = os.path.join(folder, "out.txt")
        with open(log, "wb") as said:
            command = [sys.executable, os.path.join(HERE, script), exe, folder, *projects, *first, *more]
            run = subprocess.Popen(command, stdout=said, stderr=subprocess.STDOUT,
                                   env={**os.environ, "PYTHONIOENCODING": "utf-8"})
            try:
                code = run.wait(minutes * 60)
            except subprocess.TimeoutExpired:
                # (With the BAE it started.)
                subprocess.run(["taskkill", "/F", "/T", "/PID", str(run.pid)], capture_output=True)
                code = f"not done in {minutes} minutes"
        print(f"== {name}: {'as it should be' if code == 0 else code}", flush=True)
        with open(log, encoding="utf-8", errors="replace") as said:
            text = said.read()
        results = [line for line in text.splitlines() if line.startswith("RESULT")]
        print("\n".join(results if results else text.splitlines()[-30:]), flush=True)
        # A test that says nothing measured nothing.
        if code != 0 or not results:
            found.append(name)
            print("\n".join(text.splitlines()[-15:]), flush=True)
    if found:
        sys.exit(f"not as it should be: {', '.join(found)}")


if __name__ == "__main__":
    main()
