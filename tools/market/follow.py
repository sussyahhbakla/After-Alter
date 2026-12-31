#!/usr/bin/env python3
"""New versions of plug-ins whose authors listed their repository once (docs/spec/plugin-market.md, 10).

    follow.py look  --market <market of dev> --served <branch market-catalog> --out new.json
    follow.py check --market ... --served ... --new new.json --bae <bae> --out <results>
    follow.py write --market ... --served ... --new new.json --results <folder> --results <folder>

`look` asks every repository for its newest release and writes down what is new. `check` does with
each what is done with what an author hands in (check.py); on every system, and in a process of its
own, so that one that hangs holds up nobody. `write` puts what passed everywhere into the folder of
the branch, to be looked at again and signed on another computer (`cargo xtask market --publish`):
nothing written here counts before that. It takes the results as data and opens no package.
"""
import argparse
import base64
import json
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check as checks  # noqa: E402

GITHUB = "https://github.com"
FIXED = ("id", "kind", "license", "name", "category")
WORDS = ("summary", "about", "tags", "cover", "screenshots")
ID = re.compile(r"[a-z0-9][a-z0-9_-]*(\.[a-z0-9_-]+)+")
PICTURE = re.compile(r"pictures/([a-z0-9._-]+\.(?:png|jpe?g|webp))", re.I)
TRIES = 3
LOOKING = 20 * 60
ONE = 10 * 60


def read(path, other):
    return json.loads(path.read_text("utf-8")) if path.is_file() else other


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2, sort_keys=True) + "\n", "utf-8")


def entries(folder):
    found = (read(p, {}) for p in sorted((folder / "entries").glob("*.json")))
    return {e["id"]: e for e in found if e.get("id")}


def curl(url, *more):
    done = subprocess.run(["curl", "-q", "--silent", "--show-error", "--fail", "--location", "--proto", "=https",
                           "--proto-redir", "=https", "--max-time", "60", *more, url],
                          capture_output=True, text=True, encoding="utf-8")
    if done.returncode == 22:
        return None
    if done.returncode:
        raise OSError(done.stderr.strip() or f"curl {done.returncode}")
    return done.stdout


def newest(follow):
    """The tag of the newest release. ValueError: why there is none to take."""
    end = curl(f"{GITHUB}/{follow}/releases/latest", "--head", "--output", "/dev/null", "--write-out",
               "%{url_effective}")
    if end is None:
        raise ValueError("仓库不在了，或者不公开了")
    found = re.fullmatch(rf"{GITHUB}/([^/]+)/([^/]+)/releases/tag/(.+)", end.strip())
    if not found:
        raise ValueError("还没有发布过 Release")
    if found[1].lower() != follow.split("/")[0].lower():
        raise ValueError(f"仓库到了别人名下：{found[1]}/{found[2]}")
    return found[3]


def wrong(was, tag, why):
    """Once more for the same release, or the first time for another."""
    failed = was.get("failed", 0) if was.get("tag") == tag else 0
    was.update(tag=tag, failed=min(TRIES, failed + 1), why=why[:600])


def look(options):
    ours, served = entries(options.market), entries(options.served)
    state = read(options.served / "state.json", {})
    new, until = [], time.monotonic() + LOOKING
    followed = [e for e in ours.values() if e.get("follow")]
    # (Whoever waited longest is first: with many of them the time may not do for all.)
    followed.sort(key=lambda e: state.get(e["id"], {}).get("looked", ""))
    for entry in followed:
        if time.monotonic() > until:
            break
        name, follow = entry["id"], entry["follow"]
        was = state.setdefault(name, {})
        # (Only the day: an hour in which nothing is new changes nothing and is no commit.)
        was["looked"] = time.strftime("%Y-%m-%d", time.gmtime())
        tag = None  # (What goes wrong before there is one is the repository's.)
        try:
            tag = newest(follow)
            if was.get("done") == tag:
                was.update(tag=tag, failed=0, why=None)
                continue
            if was.get("tag") == tag and was.get("failed", 0) >= TRIES:
                continue
            note = curl(f"{GITHUB}/{follow}/releases/download/{tag}/bae-plugin.json", "--max-filesize", "65536")
            if note is None:
                raise ValueError("这个 Release 里没有 bae-plugin.json")
            note = json.loads(note)
            if note.get("id") != name:
                raise ValueError(f"插件 ID 变成了 {note.get('id')}")
            there = [v["version"] for e in (entry, served.get(name, {})) for v in e.get("versions", [])]
            if note["version"] in there:
                was.update(done=tag, tag=tag, failed=0, why=None)
                continue
            file = note["package"]["url"]
            if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._+-]*\.baeplugin", file):
                raise ValueError("安装包的文件名不对")
            # (The address its author listed: a new name of the repository is for the next time they list it.)
            url = f"{GITHUB}/{follow}/releases/download/{tag}/{file}"
            new.append({"id": name, "tag": tag, "version": note["version"], "url": url})
        except (ValueError, KeyError, TypeError) as error:
            wrong(was, tag, str(error))
        except OSError as error:
            # (Nobody's fault: the next hour.)
            print(f"{name}: {error}")
    write_json(options.out, {"new": new, "state": state})
    print(f"{len(followed)} followed, {len(new)} new")


def check(options):
    if options.only is not None:
        return check_one(options, json.loads(options.only))
    for one in read(options.new, {})["new"]:
        command = [sys.executable, __file__, "check", "--market", options.market, "--served", options.served, "--bae",
                   options.bae, "--out", options.out, "--only", json.dumps(one)]
        try:
            subprocess.run([str(c) for c in command], timeout=ONE)
        except subprocess.TimeoutExpired:
            result(options.out, one, wrong=["检查超过十分钟还没有做完"])


def result(out, one, **more):
    write_json(out / f"{one['id']}.json", {"id": one["id"], "version": one["version"], **more})


def check_one(options, one):
    f = checks.Findings()
    ours = entries(options.market)[one["id"]]
    before = entries(options.served).get(one["id"], ours)
    more = {}
    try:
        with tempfile.TemporaryDirectory() as folder:
            market, file = Path(folder) / "market", Path(folder) / "package.baeplugin"
            write_json(market / "entries" / f"{one['id']}.json", before)
            checks.fetch({"url": one["url"]}, market, file)
            code, said = checks.run(options.bae, Path(folder) / "home", "release-entry", str(file), "--url",
                                    one["url"], "--market", str(market))
            if code:
                raise ValueError(said.get("message", "the package is not one"))
            entry = said["entry"]
            version = next(v for v in entry["versions"] if v["version"] == one["version"])
            others = [e for e in entries(options.market).values() if e["id"] != one["id"]]
            checks.says(entry, one["id"], others, before, f)
            for key in FIXED:
                if entry.get(key) != ours.get(key):
                    more.setdefault("changed", []).append(key)
            pictures = options.out / "pictures"
            pictures.mkdir(parents=True, exist_ok=True)
            if not f.wrong:
                checks.package(options.bae, entry, version, market, pictures, f)
            version["review"] = "machine"
            shown = [entry.get("cover"), *entry.get("screenshots", [])]
            files = {p["url"]: base64.b64encode((market / p["url"]).read_bytes()).decode() for p in shown if p}
            more.update(entry=entry, pictures=files,
                        code=version["level"] != "content" or bool(version.get("permissions")))
    except Exception as error:  # (Whatever an author releases: said, and the next one looked at.)
        f.wrong.append(f"{type(error).__name__}: {str(error)[:600]}")
    result(options.out, one, wrong=f.wrong, look=f.look, fine=f.fine, **more)
    print(one["id"], one["version"], f.wrong or "passed")


def write(options):
    found = read(options.new, {})
    state, served = found["state"], options.served
    ours = entries(options.market)
    waiting = read(served / "waiting.json", {})
    for one in found["new"]:
        name, was = one["id"], state[one["id"]]
        if not ID.fullmatch(name) or name not in ours:
            continue
        results = [read(folder / f"{name}.json", {"wrong": ["检查没有做完"]}) for folder in options.results]
        said = [w for r in results for w in r.get("wrong", [])]
        if said:
            wrong(was, one["tag"], "；".join(dict.fromkeys(said)))
            continue
        entry = results[0]["entry"]
        version = next(v for v in entry["versions"] if v["version"] == one["version"])
        was.update(done=one["tag"], tag=one["tag"], failed=0, why=None)
        if any(r.get("code") or r.get("changed") for r in results):
            waiting[name] = version
            continue
        before = entries(served).get(name, ours[name])
        # (What the new version does not say any more is not said any more.)
        merged = {k: v for k, v in before.items() if k not in WORDS}
        merged.update({k: entry[k] for k in WORDS if k in entry})
        rest = [v for v in before["versions"] if v["version"] != version["version"]]
        merged["versions"] = [version, *rest]
        for url, data in results[0]["pictures"].items():
            data = base64.b64decode(data)
            if not PICTURE.fullmatch(url) or len(data) > 400_000:
                raise ValueError(f"{name}: a picture named {url[:80]!r}")
            (served / "pictures").mkdir(exist_ok=True)
            (served / url).write_bytes(data)
        write_json(served / "entries" / f"{name}.json", merged)
        waiting.pop(name, None)
    listed = {name: {v["version"] for v in entry["versions"]} for name, entry in ours.items()}
    waiting = {n: v for n, v in waiting.items() if n in listed and v["version"] not in listed[n]}
    write_json(served / "waiting.json", waiting)
    write_json(served / "state.json", {n: s for n, s in state.items() if n in ours})
    if options.issue:
        options.issue.write_text(issue(ours, state), "utf-8")


def issue(ours, state):
    """What has gone wrong three times. Nothing in it calls anybody or is anything but text."""
    bad = {n: s for n, s in state.items() if n in ours and s.get("failed", 0) >= TRIES and s.get("why")}
    if not bad:
        return ""
    plain = str.maketrans({"`": "'", "@": "＠", "\n": " ", "\r": " "})
    lines = [f"- `{name}` 的 `{(s.get('tag') or '仓库').translate(plain)}`：`{s['why'].translate(plain)}`"
             for name, s in sorted(bad.items())]
    return ("这些插件的新版连着三次没有收下，作者发下一版以前不再试。用户装的还是原来那一版。都好了，这个 issue 自己关。\n\n"
            + "\n".join(lines) + "\n")


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("what", choices=["look", "check", "write"])
    options.add_argument("--market", type=Path, required=True)
    options.add_argument("--served", type=Path, required=True)
    options.add_argument("--new", type=Path)
    options.add_argument("--out", type=Path)
    options.add_argument("--bae")
    options.add_argument("--results", type=Path, action="append", default=[])
    options.add_argument("--issue", type=Path)
    options.add_argument("--only", help=argparse.SUPPRESS)
    options = options.parse_args()
    {"look": look, "check": check, "write": write}[options.what](options)


if __name__ == "__main__":
    main()
