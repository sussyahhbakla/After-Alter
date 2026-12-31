#!/usr/bin/env python3
"""Writes the section [items] of layer_tree.tsv, what users add to shape layers and texts, and
the English names of groups, from what After Effects answered the examiner
(`tools/aex-examiner/run.py ae`: USER_CHANGED_PARAM 26, the comp "all kinds"; the names from
USER_CHANGED_PARAM 23, too).

    gen/layer_tree.py <answers.tsv>
"""
import pathlib
import re
import sys

table = pathlib.Path(__file__).with_name("layer_tree.tsv")
TREE, STREAM = "AEGP Dynamic Stream Suite", "AEGP Stream Suite"
INDEXED = "2"
nodes, leaves, values, english = [], {}, {}, {}
for line in open(sys.argv[1], encoding="utf-8"):
    whose, about, when, _, said = line.rstrip("\n").split("\t")
    if when not in ("USER_CHANGED_PARAM 23", "USER_CHANGED_PARAM 26"):
        continue
    if whose == TREE and (m := re.match(r"depth (\d+) group (\d) flags (\S+) .*modified (\d) .*called \"([^\"]*)\"", said)):
        around, name = about.rsplit(": ", 1)
        if m[5]:
            english[name] = m[5]
        if when.endswith("26"):
            nodes.append((around, name, int(m[1]), m[2], m[3], m[4] == "1", m[5]))
    elif whose == STREAM and when.endswith("26"):
        if m := re.match(r"type (\d+) units \"([^\"]*)\" varies (\d) kinds (\S+) .*flags (\S+) from (\S+) to (\S+) ", said):
            leaves[about] = m.groups()
        elif about.endswith(" at 0 s"):
            values[about.removesuffix(" at 0 s")] = said


def number(text):
    return text.rstrip("0").rstrip(".") if "." in text else text


def line(node, depth):
    around, name, _, group, flags, modified, called = node
    if group != "0":
        return "\t".join([str(depth), name, called, group, "-", flags, "", "-", "-"])
    about = f"{around}: {name}"
    kind, units, varies, kinds, limits, least, most = leaves[about]
    limits = int(limits, 16)
    ends = f"{limits:#x} {number(least) if limits & 1 else 0} {number(most) if limits & 2 else 0}" if limits else ""
    said = values.get(about, "")
    given = [number(v) for v in said.split()] if re.fullmatch(r"[-0-9. ]+", said) else []
    parts = [str(depth), name, called, group, kind, flags, units, varies, kinds, "", ends, " ".join(given)]
    if modified:
        parts.append("changed")
    return "\t".join(parts).rstrip("\t")


# An item is a member of an indexed group: all in it but the members of indexed groups, which
# are items of their own.
items = []
open_items = []
groups = {}
for node in nodes:
    around, name, depth, group, *_ = node
    if around.split(" ")[0] not in ("shapes", "words"):
        continue
    open_items = [i for i in open_items if i[1] < depth]
    if groups.get(depth - 1) == INDEXED:
        item = [name, depth, []]
        open_items.append(item)
        if re.search(r"ADBE (Root Vectors Group|Vectors Group|Text Animators|Text Selectors)\[\d+\]$", around) and all(i[0] != name for i in items):
            items.append(item)
    if open_items:
        open_items[-1][2].append(line(node, depth - open_items[-1][1]))
    groups[depth] = group

# (After Effects has these in its own language only.)
english |= {"ADBE Data Group": "Data", "ADBE Layer Sets": "Sets"}
text = table.read_text(encoding="utf-8")
text = text.split("[items]\n")[0]
lines = []
for l in text.splitlines():
    parts = l.split("\t")
    if len(parts) > 3 and parts[3] != "0" and not parts[2] and parts[1] in english:
        parts[2] = english[parts[1]]
    lines.append("\t".join(parts))
lines.append("[items]")
for _, _, members in sorted(items):
    lines += members
table.write_text("\n".join(lines) + "\n", encoding="utf-8")
print(len(items), "items:", ", ".join(i[0] for i in sorted(items)))
