#!/usr/bin/env python3
"""Checks what an author hands in for the plug-in market (docs/plugins/market.md): what the entry
says, the package it speaks of, and that it installs and draws in a real BAE.

    tools/market/check.py --bae <bae> [--before <folder>] [--out <folder>] [entry.json ...]

Without entries: all of market/entries. --before is `market` as it was, to see what is new.
Nothing of a package is run but its effects, which are the graphics card's; its texts are data.
Ends with 1 when something has to be mended. What a person has to look at is said apart.
"""
import argparse
import base64
import json
import os
import re
import struct
import subprocess
import sys
import tempfile
import urllib.request
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from mcp import Mcp, first, read_json  # noqa: E402

HOSTS = ("https://github.com/", "https://raw.githubusercontent.com/")
OURS = "https://github.com/FELIXDAD/BetterEffects/"
LARGEST = 64 << 20
KEPT = 31
LICENSES = {
    "Apache-2.0", "MIT", "MIT-0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "Unlicense", "CC0-1.0",
    "CC-BY-4.0", "CC-BY-SA-4.0", "MPL-2.0", "LGPL-3.0-only", "LGPL-3.0-or-later", "GPL-3.0-only",
    "GPL-3.0-or-later", "0BSD",
}
# Names people would take for somebody else's.
OTHERS = re.compile(r"adobe|after effects|red giant|trapcode|sapphire|boris|video copilot|deep glow|element 3d", re.I)


class Findings:
    def __init__(self):
        self.wrong, self.look, self.fine = [], [], []


def png(data):
    """Width, height and the rows of an 8-bit PNG without interlacing, as BAE writes them."""
    at, parts, head = 8, [], None
    while at < len(data):
        size, kind = struct.unpack(">I4s", data[at:at + 8])
        body = data[at + 8:at + 8 + size]
        if kind == b"IHDR":
            head = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            parts.append(body)
        at += size + 12
    width, height, depth, color = head[:4]
    channels = {0: 1, 2: 3, 4: 2, 6: 4}[color]
    assert depth == 8 and head[6] == 0
    raw, stride = zlib.decompress(b"".join(parts)), width * channels
    rows, before = [], bytearray(stride)
    for y in range(height):
        kind = raw[y * (stride + 1)]
        row = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            left = row[x - channels] if x >= channels else 0
            up = before[x]
            corner = before[x - channels] if x >= channels else 0
            if kind == 1:
                add = left
            elif kind == 2:
                add = up
            elif kind == 3:
                add = (left + up) // 2
            elif kind == 4:
                p = left + up - corner
                a, b, c = abs(p - left), abs(p - up), abs(p - corner)
                add = left if a <= b and a <= c else up if b <= c else corner
            else:
                add = 0
            row[x] = (row[x] + add) & 255
        rows.append(row)
        before = row
    return width, height, rows


def differs(a, b):
    """How much two pictures of one size differ, 0 to 255, on average."""
    total = sum(abs(x - y) for p, q in zip(a[2], b[2]) for x, y in zip(p[::7], q[::7]))
    return total / max(1, sum(len(p[::7]) for p in a[2]))


def places(file):
    """Every `kind` and `kind/category` there is."""
    kinds = [kind for group in json.loads(file.read_text("utf-8")) for kind in group["kinds"]]
    return {kind["id"] for kind in kinds} | {f"{k['id']}/{c['id']}" for k in kinds for c in k.get("categories", [])}


def says(entry, name, others, before, f):
    """What the entry itself says."""
    if entry.get("id") != name:
        f.wrong.append(f"the file has to be called {entry.get('id')}.json")
    for key in ("name", "summary", "author", "license", "category", "cover", "versions"):
        if not entry.get(key):
            f.wrong.append(f"`{key}` is missing")
    if f.wrong:
        return
    titles = [t for t in entry["name"].values() if t]
    for other in others:
        same = {t.lower() for t in titles} & {t.lower() for t in other["name"].values() if t}
        if same:
            f.wrong.append(f"{other['id']} is called “{same.pop()}”, too")
    # (An .aep file keeps 31 bytes of “plug-in/effect”. Of two plug-ins these are only the same where the ids are.)
    for other in others:
        if len(name) >= KEPT and other["id"][:KEPT] == name[:KEPT]:
            f.wrong.append(f"the first {KEPT} bytes of its id are those of {other['id']}: an .aep file keeps no more")
    if name.startswith("org.bae.") and not (entry.get("repository") or "").startswith(OURS):
        f.wrong.append("ids that begin with org.bae. are BAE's own")
    if any(OTHERS.search(t) for t in titles):
        f.wrong.append("the name is, or contains, that of somebody else's product")
    if "zh-CN" not in entry["name"] or "zh-CN" not in entry["summary"]:
        f.look.append("no Chinese name or description (locales/zh-CN.toml): most users read Chinese")
    there = places(ROOT / "market/kinds.json")
    if len(entry.get("shelves", [])) > 4:
        f.wrong.append("`shelves`: four places at most")
    for shelf in entry.get("shelves", []):
        if shelf not in there:
            f.wrong.append(f"`shelves`: there is no place {shelf} (docs/plugins/market-kinds.md)")
    if entry["license"] not in LICENSES:
        f.look.append(f"licence {entry['license']}: may it be given away?")
    if not (entry.get("repository") or "").startswith("https://"):
        f.wrong.append("`repository`: where its source is, for everybody to read")
    old = {v["version"]: v for v in (before or {}).get("versions", [])}
    for version in entry["versions"]:
        was = old.get(version["version"])
        if was and was["package"]["sha256"] != version["package"]["sha256"]:
            f.wrong.append(f"{version['version']} is published and cannot become another file: make a new version")
        if version.get("review") != (was or {}).get("review"):
            f.wrong.append(f"{version['version']}: `review` is written by whoever reviews it")
    follow = entry.get("follow")
    releases = f"https://github.com/{follow}/releases/download/".lower()
    if follow and not entry["versions"][0]["package"]["url"].lower().startswith(releases):
        f.wrong.append(f"`follow` is {follow}, and the newest package is not in a release of it")
    if before and before.get("follow") not in (None, follow):
        f.look.append(f"new versions were taken from {before['follow']}, now from {follow}")
    if before and before.get("repository") != entry.get("repository"):
        f.look.append(f"another repository than before: {before.get('repository')}")
    if before and before["author"] != entry["author"]:
        f.look.append(f"another author than before: {before['author']['name']}")


def fetch(remote, market, to):
    url = remote["url"]
    if not url.startswith("https://"):
        data = (market / url).read_bytes()
    elif not url.startswith(HOSTS):
        raise ValueError(f"{url}: packages are kept in a release on GitHub")
    else:
        request = urllib.request.Request(url, headers={"User-Agent": "BAE-market-check"})
        with urllib.request.urlopen(request, timeout=60) as answer:
            data = answer.read(LARGEST + 1)
    if len(data) > LARGEST:
        raise ValueError(f"{url}: larger than {LARGEST >> 20} MB")
    to.write_bytes(data)
    return data


def run(bae, home, *args):
    env = dict(os.environ, BAE_HOME=str(home), BAE_LANG="en")
    done = subprocess.run([bae, "plugin", *args, "--json"], env=env, capture_output=True, text=True,
                          encoding="utf-8", timeout=300)
    text = done.stdout
    if "{" not in text:
        raise ValueError(done.stderr.strip()[-600:])
    return done.returncode, json.loads(text[text.index("{"):])


def draw(bae, home, entry, info, out, f):
    """Every effect on a picture, every preset on a word, every template."""
    mcp = Mcp(bae, home)
    try:
        def comp(name, make):
            source = f"var c=app.project.items.addComp('{name}',640,360,1,4,25); var l={make}; [c,l]"
            result = first(read_json(mcp.text("script_run", source=source)), "result")
            return result[0]["item"], result[1]["layer"]

        def picture(comp, frame, name):
            answer = mcp.tool("render_frame", comp=comp, frame=frame, scale=1)
            data = next(base64.b64decode(c["data"]) for c in answer["content"] if c["type"] == "image")
            said = " ".join(c.get("text", "") for c in answer["content"])
            if "fail" in said.lower():
                f.wrong.append(f"{name}: {said[:300]}")
            (out / f"{entry['id']}-{name}.png").write_bytes(data)
            return png(data)

        ramp = "ADBE Ramp"
        for effect in info.get("effect_ids", []):
            name = effect.split("/")[-1]
            c, layer = comp(name, "c.layers.addSolid([0.8,0.4,0.2],'s',640,360,1)")
            mcp.tool("effect_apply", layers=[layer], match_name=ramp)
            before = picture(c, 10, f"{name}-before")
            mcp.tool("effect_apply", layers=[layer], match_name=effect)
            after = picture(c, 10, name)
            if differs(before, after) < 0.5:
                f.look.append(f"{name}: with its first values it changes nothing one could see")
            else:
                f.fine.append(f"{name} draws")
        folder = home / "plugins" / entry["id"] / info["version"]
        moved = 0
        for number, preset in enumerate(info.get("preset_files", [])):
            if preset.endswith(".baepreset"):
                c, layer = comp(f"preset {number}", "c.layers.addText('Preset')")
                held = json.loads((folder / preset).read_text("utf-8"))
                parts = ("effects", "properties", "styles", "contents")
                held = {k: held[k] for k in parts if k in held}
                mcp.tool("effect_apply_preset", layers=[layer], **held)
                moved += 1
        if moved:
            f.fine.append(f"{moved} presets go onto a layer")
    finally:
        mcp.close()
    for template in info.get("template_files", []):
        env = dict(os.environ, BAE_HOME=str(home))
        done = subprocess.run([bae, "--headless", str(folder / template)], env=env, capture_output=True, text=True,
                              encoding="utf-8", timeout=120)
        if done.returncode:
            f.wrong.append(f"{template} does not open: {done.stderr.strip()[-300:]}")
        else:
            f.fine.append(f"{Path(template).name} opens")


def package(bae, entry, version, market, out, f):
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        file, home = folder / "a.baeplugin", folder / "home"
        fetch(version["package"], market, file)
        code, info = run(bae, home, "info", str(file))
        if code:
            f.wrong.append(info.get("message", "the package is not one"))
            f.wrong.extend(info.get("problems", [])[1:])
            return
        listed = {"id": entry["id"], "version": version["version"], "fingerprint": version["fingerprint"],
                  "level": version["level"], "license": entry["license"]}
        for key, value in listed.items():
            if info[key] != value:
                f.wrong.append(f"{key}: the entry says {value}, the package {info[key]}")
        asks = [a["key"] for a in info.get("asks", [])]
        if asks != version.get("permissions", []):
            f.wrong.append(f"permissions: the entry says {version.get('permissions')}, the package {asks}")
        if version["level"] != "content":
            f.look.append("it carries code: read all of it before this is merged. It could: "
                          + "; ".join(a["text"] for a in info["asks"]))
        approve = ["--approve", info["approval"]] if "approval" in info else []
        code, done = run(bae, home, "install", str(file), *approve)
        if code:
            f.wrong.append(done.get("message", "it cannot be installed"))
            return
        f.fine.append("installs")
        draw(bae, home, entry, info, out, f)
        code, done = run(bae, home, "remove", entry["id"])
        if code:
            f.wrong.append(done.get("message", "it cannot be removed"))


def main():
    # (Windows has another encoding for what is printed into a file or a pipe.)
    sys.stdout.reconfigure(encoding="utf-8")
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--bae", required=True)
    options.add_argument("--market", type=Path, default=ROOT / "market")
    options.add_argument("--before", type=Path)
    options.add_argument("--out", type=Path, default=Path("market-check"))
    options.add_argument("entries", nargs="*", type=Path)
    options = options.parse_args()
    folder = options.market / "entries"
    files = options.entries or sorted(folder.glob("*.json"))
    all_entries = [json.loads(p.read_text("utf-8")) for p in sorted(folder.glob("*.json"))]
    options.out.mkdir(parents=True, exist_ok=True)
    report, bad = [], False
    for file in files:
        f = Findings()
        try:
            entry = json.loads(file.read_text("utf-8"))
            before = options.before and options.before / "entries" / file.name
            before = json.loads(before.read_text("utf-8")) if before and before.is_file() else None
            others = [e for e in all_entries if e.get("id") != entry.get("id")]
            says(entry, file.stem, others, before, f)
            if not f.wrong:
                old = {v["version"] for v in (before or {}).get("versions", [])}
                for version in entry["versions"]:
                    if version["version"] not in old:
                        package(options.bae, entry, version, options.market, options.out, f)
        except Exception as error:  # (Whatever an author hands in: said, and the next one looked at.)
            f.wrong.append(f"{type(error).__name__}: {str(error)[:600]}")
        bad |= bool(f.wrong)
        report.append(f"### {'❌' if f.wrong else '✅'} {file.stem}")
        report += [f"- **要改**：{w}" for w in f.wrong]
        report += [f"- 要人看：{w}" for w in f.look]
        report += [f"- {w}" for w in f.fine]
    text = "\n".join(report) + "\n"
    print(text)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as to:
            to.write(text)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
