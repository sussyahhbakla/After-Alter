"""Projects of one version of BAE in another: opened, drawn, changed, saved, and compared.

    python tools/versions/versions.py check NEW OLD [OLD ...] [--out FOLDER]
    python tools/versions/versions.py keep PROGRAM

`check` is for before a release. NEW and OLD are programs (bae or bae.exe) as they were packed: the
new one and at least the last one that was released (from 0.2.0 on). Each makes a project, and each opens those of
the others, draws a frame, changes something and saves; NEW then reads what is left. Nothing of what
the maker put in may be gone. Says one line for each and ends with 1 where something is wrong.

`keep` is for after a release: puts a project of PROGRAM, which was just released, into
crates/bae-model/tests/versions, with what the program itself says is in it. The test
every_released_version.rs opens all of them with every change of the code.

Uses no window, no mouse and no settings of the user: every program gets a folder of its own.
"""

import argparse
import base64
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
KEPT = os.path.join(ROOT, "crates", "bae-model", "tests", "versions")
SECONDS = 120
EDIT = """(function () { for (var i = 1; i <= app.project.numItems; i++) { var c = app.project.item(i);
if (c.name == "MAIN") { c.layer("box").property("ADBE Transform Group").property("ADBE Rotate Z").setValue(15); return "edited"; } }
return "no comp"; })()"""


def read(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as file:
        return file.read()


class Program:
    """A version of BAE, with a home of its own."""

    def __init__(self, path, homes):
        self.path = os.path.abspath(path)
        self.home = tempfile.mkdtemp(dir=homes)
        self.env = {**os.environ, "HOME": self.home, "BAE_HOME": self.home, "BAE_LANG": "en", "BAE_LOG": "error",
                    "BAE_CLIPBOARD": "org.bae.versions"}
        said = self.run("--version").stdout.split()
        self.version = said[1] if len(said) > 1 else "?"

    def run(self, *arguments):
        return subprocess.run([self.path, *arguments], stdin=subprocess.DEVNULL, capture_output=True, encoding="utf-8",
                              errors="replace", env=self.env, timeout=SECONDS)

    def says(self, project):
        """All that is in `project`, as this version reads it."""
        done = self.run("export-json", project)
        try:
            return json.loads(done.stdout)
        except ValueError:
            raise RuntimeError(done.stderr.strip()[-300:]) from None


class Session:
    """`bae mcp` with a project: what an agent has, without a window."""

    def __init__(self, program, *arguments, permission="any-layer"):
        self.errors = tempfile.TemporaryFile()
        self.process = subprocess.Popen([program.path, "mcp", "--permission", permission, *arguments],
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.errors, env=program.env)
        self.timer = threading.Timer(SECONDS, self.process.kill)
        self.timer.daemon = True
        self.timer.start()
        self.count = 0
        hello = {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "versions", "version": "1"}}
        self.open = self.ask("initialize", hello) is not None
        if self.open:
            self.send({"method": "notifications/initialized", "params": {}})

    def send(self, message):
        self.process.stdin.write((json.dumps({"jsonrpc": "2.0", **message}) + "\n").encode())
        self.process.stdin.flush()

    def ask(self, method, params):
        self.count += 1
        try:
            self.send({"id": self.count, "method": method, "params": params})
        except OSError:
            return None
        for line in self.process.stdout:
            try:
                message = json.loads(line)
            except ValueError:
                continue
            if message.get("id") == self.count:
                return message.get("result", message)
        return None

    def tool(self, name, **arguments):
        return self.ask("tools/call", {"name": name, "arguments": arguments}) or {}

    def call(self, name, **arguments):
        """The answer of a tool. Raises where it says no."""
        answer = self.tool(name, **arguments)
        text = "".join(c.get("text", "") for c in answer.get("content", []))
        if answer.get("isError") or not text:
            raise RuntimeError(f"{name}: {text[:300] or 'no answer: ' + self.said()}")
        return json.loads(text)

    def script(self, source):
        answer = self.call("script_run", source=source)
        answer = answer.get("output", answer)
        if answer.get("error"):
            raise RuntimeError(str(answer["error"])[:300])
        return answer.get("result")

    def picture(self, file, comp="/comps/MAIN", frame=25):
        for part in self.tool("render_frame", comp=comp, frame=frame).get("content", []):
            if part.get("type") == "image":
                with open(file, "wb") as out:
                    out.write(base64.b64decode(part["data"]))
                return
        raise RuntimeError("no picture")

    def said(self):
        self.errors.seek(0)
        return self.errors.read().decode(errors="replace").strip()[-300:]

    def end(self):
        """Its exit code: 0 where it ended as it should."""
        self.process.stdin.close()
        code = self.process.wait()
        self.timer.cancel()
        return code


def media(folder):
    """Pictures of kinds that came with a version."""
    os.makedirs(folder, exist_ok=True)
    width, height = 40, 24
    pixels = b"".join(bytes((200, x * 6, y * 10)) for y in range(height) for x in range(width))
    with open(os.path.join(folder, "a.tga"), "wb") as file:
        file.write(struct.pack("<BBBHHBHHHHBB", 0, 0, 2, 0, 0, 0, 0, 0, width, height, 24, 0) + pixels)
    with open(os.path.join(folder, "b.bmp"), "wb") as file:
        file.write(b"BM" + struct.pack("<IHHI", 54 + len(pixels), 0, 0, 54))
        file.write(struct.pack("<IiiHHIIiiII", 40, width, height, 1, 24, 0, len(pixels), 2835, 2835, 0, 0) + pixels)
    return folder.replace("\\", "/")


def value(kind, x):
    return {"type": kind, "value": x}


def add_what_is_new(program, project, folder):
    """What this version can keep and the one before it does not know. Add to it with every release."""
    market = os.path.join(ROOT, "plugins", "market", "halftone")
    installed = program.run("plugin", "install", market).returncode == 0
    session = Session(program, project)
    said = session.script("var MEDIA = " + json.dumps(media(os.path.join(folder, "media"))) + ";\n" + read("newest.jsx"))
    comp = "/comps/MAIN"
    # 0.2.7: the default camera, how much of its layer a layer parameter reads, OCIO, an effect from the market.
    for name, kind, x in (("zoom", "float", 520.0), ("position", "vec3", [380.0, 120.0, -600.0]), ("rotation", "float", 4.0)):
        session.call("attr_set", path=comp, attr="default_camera:" + name, value=value(kind, x))
    found = session.call("prim_find", under=comp, limit=200)["matches"]
    for path in (m["path"] for m in found):
        if "/effects/Set_Matte" in path:
            session.call("attr_set", path=path, attr=f"param:{0x10000 + 1:04}", value=value("int", 3))
    # 0.2.9: the chain of Mask Feather, off.
    mask = next(m["path"] for m in found if "/layers/box/masks/" in m["path"])
    session.call("attr_set", path=mask, attr="feather_unlinked", value=value("bool", True))
    # 0.2.12: an axis of a variable font in a text animator, as After Effects 26 has it.
    font = {"darwin": "Skia-Regular", "win32": "Bahnschrift"}.get(sys.platform)
    if font:
        text = next(m["path"] for m in found if m["path"].rsplit("/", 1)[1].startswith("AVATAR"))
        session.script("""for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "MAIN") {
var t = app.project.item(i).layer("optical").property("ADBE Text Properties").property("ADBE Text Document"), v = t.value; v.font = "%s"; t.setValue(v); } "ok";""" % font)
        session.call("text_animate", layers=[text], property="font_axes", axes=["wght"])
    solid = next(m["path"] for m in found if m["path"].rsplit("/", 1)[1].startswith("threed"))
    if installed:
        session.call("effect_apply", layers=[solid], match_name="org.bae.halftone/halftone")
    session.call("project_set_settings", color_engine="ocio", ocio_configuration="ACES 1.3 CG v1.0")
    session.end()
    # And an agent's proposal.
    session = Session(program, project, permission="own-layer")
    session.script("""for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "MAIN") {
var l = app.project.item(i).layer("box").property("ADBE Transform Group"); l.property("ADBE Opacity").setValue(70);
l.property("ADBE Position").expression = "value + [5, 5]"; } "ok";""")
    session.end()
    return said + ("" if installed else ", without the effect from the market")


def make(program, folder, new):
    """A project of `program`, with what is new in it (`new`), and its picture."""
    name = program.version + (" with what is new" if new else "")
    project = os.path.join(folder, name.replace(" ", "_") + ".bae")
    session = Session(program, "--create", project)
    said = session.script(read("project.jsx"))
    session.end()
    if new:
        said = add_what_is_new(program, project, folder)
    session = Session(program, project)
    session.picture(project + ".png")
    session.end()
    print(f"made by {name}: {said}", flush=True)
    return name, project


def leaves(json_value, at="", out=None):
    """Every value by where it is; what has a name goes by it, not by its place among others."""
    out = {} if out is None else out
    if isinstance(json_value, dict) and json_value:
        for key, inner in json_value.items():
            leaves(inner, f"{at}/{key}", out)
    elif isinstance(json_value, list) and json_value:
        for i, inner in enumerate(json_value):
            leaves(inner, f"{at}/{inner['name'] if isinstance(inner, dict) and 'name' in inner else i}", out)
    else:
        out[at] = json_value
    return out


def gone(before, after):
    def same(a, b):
        numbers = all(isinstance(x, (int, float)) for x in (a, b))
        return a == b or numbers and abs(a - b) <= 1e-9 * max(1.0, abs(a))

    after = leaves(after)
    return [at for at, x in leaves(before).items() if at not in after or not same(x, after[at])]


def pictures_differ(one, other):
    """In words; empty where they are the same or this Python cannot read them."""
    try:
        from PIL import Image, ImageChops, ImageStat
    except ImportError:
        return ""
    a, b = (Image.open(p).convert("RGBA") for p in (one, other))
    if a.size != b.size:
        return f", pictures of {a.size} and {b.size}"
    mean = ImageStat.Stat(ImageChops.difference(a, b)).mean
    return f", the picture differs by {sum(mean) / 4:.2f}" if max(mean) > 0.05 else ""


def through(program, reader, name, project, folder):
    """`project` in `program`. What is wrong, and what is worth a look."""
    copy = os.path.join(folder, os.path.basename(project)[:-4] + "_in_" + program.version + ".bae")
    shutil.copy(project, copy)
    session = Session(program, copy)
    if not session.open:
        return "does not open: " + session.said(), ""
    try:
        session.picture(copy + ".png")
        if session.script(EDIT) != "edited":
            return "is not edited", ""
    except (RuntimeError, OSError) as error:
        return str(error), ""
    if session.end() != 0:
        return "ends with an error: " + session.said(), ""
    lost = gone(reader.says(project), reader.says(copy))
    note = pictures_differ(project + ".png", copy + ".png")
    return (f"{len(lost)} values are gone or changed: " + ", ".join(lost[:5]) if lost else ""), note


def check(new, old, folder):
    programs = [Program(p, folder) for p in [new, *old]]
    reader = programs[0]
    print("versions:", ", ".join(p.version for p in programs), flush=True)
    made = [make(p, folder, False) for p in programs] + [make(reader, folder, True)]
    wrong = 0
    for name, project in made:
        for program in programs:
            bad, note = through(program, reader, name, project, folder)
            wrong += bool(bad)
            print(f"RESULT {'BAD' if bad else 'ok '} {name} in {program.version}{': ' + bad if bad else ''}{note}", flush=True)
    print(f"{wrong} wrong" if wrong else "every one opens every other's, and nothing is lost")
    return 1 if wrong else 0


def keep(path, folder):
    program = Program(path, folder)
    _, project = make(program, folder, True)
    says = json.dumps(program.says(project), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    for private in (os.path.expanduser("~"), os.path.basename(os.path.expanduser("~"))):
        assert private not in says, f"{private} is in the project"
    to = os.path.join(KEPT, program.version)
    shutil.copy(project, to + ".bae")
    with open(to + ".json", "w", encoding="utf-8", newline="\n") as file:
        file.write(says + "\n")
    print(f"{to}.bae and .json: add both to the repository")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=["check", "keep"])
    parser.add_argument("program", nargs="+")
    parser.add_argument("--out", help="keeps the projects and pictures there")
    options = parser.parse_args()
    # (BAE looks for a file whose path is not whole beside its program.)
    if getattr(options, "out", None):
        options.out = os.path.abspath(options.out)
    folder = options.out or tempfile.mkdtemp(prefix="bae-versions-")
    os.makedirs(folder, exist_ok=True)
    try:
        if options.what == "keep":
            return keep(options.program[0], folder)
        return check(options.program[0], options.program[1:], folder)
    finally:
        if not options.out:
            shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
