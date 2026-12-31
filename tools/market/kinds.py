#!/usr/bin/env python3
"""The kinds and categories of the plug-in market, from the page that authors read.

    tools/market/kinds.py            writes market/kinds.json, which is published in the catalog
    tools/market/kinds.py --check    ends with 1 if the file is not what the page says

The page (docs/plugins/market-kinds.md) is what counts: BAE shows its left side by this file, in this order.
It has the names in Chinese and English. Those in other languages are only in the file, and stay there:
`"name": {"en": "Font", "zh-CN": "字体", "ja": "フォント"}`. Where one is missing, BAE shows the English.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PAGE = ROOT / "docs/plugins/market-kinds.md"
FILE = ROOT / "market/kinds.json"
# The ids of the groups: the page has only their names.
GROUPS = {"Picture": "picture", "Animation": "animation", "Text and graphics": "text-graphics", "Templates": "templates",
          "Footage": "footage", "For After Effects": "after-effects", "BAE extensions": "bae-extensions",
          "Interface": "interface", "Tools and connections": "tools"}


def cells(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def names(text):
    """`id` 中文 / English · `id` …"""
    for part in text.split(" · "):
        found = re.fullmatch(r"`([a-z0-9-]+)` (.+?) / (.+)", part.strip())
        if found:
            yield {"id": found[1], "name": {"en": found[3], "zh-CN": found[2]}}


def read(page):
    text = page.read_text("utf-8")
    kinds, rest = text.split("## 2 ", 1)
    rest = rest.split("## 3 ", 1)[0]
    effects = next(line for line in rest.splitlines() if line.startswith("`3d-channel`"))
    categories = {"effect": list(names(effects))}
    for line in rest.splitlines():
        if line.startswith("| `") and len(cells(line)) == 2:
            of, given = cells(line)
            for kind in re.findall(r"`([a-z0-9-]+)`", of):
                categories[kind] = list(names(given))
    if "ae-plugin" in categories:  # (Written as “all of `effect`”, and two more.)
        categories["ae-plugin"] = categories["effect"] + categories["ae-plugin"]
    groups = []
    for line in kinds.split("## 1 ", 1)[1].splitlines():
        row = cells(line)
        if len(row) != 7 or not row[1].startswith("`"):
            continue
        if row[0]:
            chinese, english = re.fullmatch(r"(.*?[\u4e00-\u9fff]) (.+)", row[0]).groups()
            groups.append({"id": GROUPS[english], "name": {"en": english, "zh-CN": chinese}, "kinds": []})
        kind = {"id": row[1].strip("`"), "name": {"en": plain(row[3]), "zh-CN": plain(row[2])}}
        if categories.get(kind["id"]):
            kind["categories"] = categories[kind["id"]]
        groups[-1]["kinds"].append(kind)
    return groups


def plain(name):
    """Without what explains it: “AE 插件（`.aex`、`.plugin`）”."""
    return re.sub(r"[（(].*[)）]$", "", name.replace("`", "")).strip()


def with_others(new, old):
    """`new` with the names that only `old` has: in the languages the page does not have."""
    old = {one["id"]: one for one in old}
    for one in new:
        before = old.get(one["id"], {})
        one["name"] = {**before.get("name", {}), **one["name"]}
        for inside in ("kinds", "categories"):
            if inside in one:
                with_others(one[inside], before.get(inside, []))
    return new


def main():
    now = json.loads(FILE.read_text("utf-8")) if FILE.is_file() else []
    text = json.dumps(with_others(read(PAGE), now), ensure_ascii=False, indent=1) + "\n"
    if "--check" in sys.argv:
        same = FILE.is_file() and FILE.read_text("utf-8") == text
        print("market/kinds.json is as the page" if same else "market/kinds.json is not what the page says: run tools/market/kinds.py")
        return 0 if same else 1
    FILE.write_text(text, "utf-8")
    print(FILE.relative_to(ROOT), len(text.encode()), "bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
