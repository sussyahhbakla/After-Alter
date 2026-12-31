#!/usr/bin/env python3
"""Read-only workspace crate layering audit (issue #2712).

Reports direct upward normal workspace dependencies (including target-specific
and optional), unknown packages, and L0-L2 crates reaching `bae-gpu`. Exits 0.
"""

from __future__ import annotations

import json
import subprocess
import sys
from collections import deque
from pathlib import Path

LAYER_GROUPS: dict[int, tuple[str, ...]] = {
    0: ("bae-app", "bae-platform", "bae-i18n", "bae-ipc", "bae-plugin-sdk", "bae-catalog", "bae-delta",
        "bae-wine"),
    1: ("bae-model", "bae-anim", "bae-sync", "bae-update"),
    2: ("bae-prefs", "bae-actions", "bae-vision", "bae-package",
        "bae-interop-psd", "bae-aex-host", "bae-aex-runner", "bae-aex-samples", "bae-agent", "bae-hub"),
    3: ("bae-gpu", "bae-media", "bae-color", "bae-render", "bae-vector", "bae-text",
        "bae-effects", "bae-interop-ae", "bae-interop-ai", "bae-extendscript", "bae-script",
        "bae-plugin", "bae-aex", "bae-cep", "bae-host", "bae-import", "bae-track", "bae-market",
        "bae-motion"),
    4: ("bae-ui", "bae-ui-motion", "bae-ui-collab", "bae-ui-market"),
    5: ("bae", "bae-shell"),
}
LAYERS: dict[str, int] = {pkg: layer for layer, pkgs in LAYER_GROUPS.items() for pkg in pkgs}
EXCLUDED: frozenset[str] = frozenset({"xtask", "bae-dep-probe"})
# Deliberately empty: add a (dependent, dependency) pair here only for a measured exception,
# with the reason written beside it.
ALLOWLIST: frozenset[tuple[str, str]] = frozenset()
GPU_CRATE = "bae-gpu"


def normal_workspace_deps(meta: dict) -> dict[str, set[str]]:
    """Map each workspace package to its direct normal workspace dependencies."""
    ws = {p["name"] for p in meta["packages"]}
    return {
        p["name"]: {d["name"] for d in p.get("dependencies", ()) if d.get("kind") is None and d["name"] in ws}
        for p in meta["packages"]
    }


def shortest_path(
    deps: dict[str, set[str]], start: str, target: str, excluded: frozenset[str] = EXCLUDED
) -> list[str] | None:
    if start == target or start in excluded or target in excluded:
        return None
    seen, queue = {start, *excluded}, deque([[start]])
    while queue:
        path = queue.popleft()
        for nxt in sorted(deps.get(path[-1], ())):
            if nxt == target:
                return [*path, nxt]
            if nxt not in seen:
                seen.add(nxt)
                queue.append([*path, nxt])
    return None


def audit(
    deps: dict[str, set[str]], layers: dict[str, int] = LAYERS,
    allowlist: frozenset[tuple[str, str]] = ALLOWLIST, excluded: frozenset[str] = EXCLUDED,
) -> dict[str, list]:
    """Classify direct upward crossings, unknown packages, and L0-L2 GPU paths."""
    known, new = [], []
    for src in sorted(p for p in deps if p not in excluded and p in layers):
        for dep in sorted(deps[src]):
            if dep not in excluded and dep in layers and layers[dep] > layers[src]:
                (known if (src, dep) in allowlist else new).append((src, dep))
    gpu = [
        path for p in sorted(deps)
        if p not in excluded and layers.get(p, 99) <= 2 and (path := shortest_path(deps, p, GPU_CRATE, excluded))
    ]
    unknown = sorted(p for p in deps if p not in excluded and p not in layers)
    return {"known": known, "new": new, "unknown": unknown, "gpu_paths": gpu}


def format_report(res: dict[str, list], layers: dict[str, int] = LAYERS) -> str:
    """Format an audit result as a compact, human-readable report."""
    def sec(title: str, items: list[str], suffix: str = "") -> list[str]:
        return [f"{title} ({len(items)}){suffix}:", *(items or ["  none"])]

    def edges(es: list[tuple[str, str]]) -> list[str]:
        return [f"  {s} (L{layers[s]}) -> {d} (L{layers[d]})" for s, d in es]

    unk = res["unknown"]
    hint = " - update LAYER_GROUPS in tools/ci/arch_layers.py" if unk else ""
    gpu = [f"  {p[0]} (L{layers[p[0]]}): {' -> '.join(p)}" for p in res["gpu_paths"]]
    return "\n".join([
        *sec("Known allowlisted crossings", edges(res["known"])),
        *sec("New crossings", edges(res["new"])),
        *sec("Unknown workspace packages", [f"  {p}" for p in unk], hint),
        *sec(f"L0-L2 crates reaching {GPU_CRATE} [info only]", gpu),
        f"Summary: known={len(res['known'])} new={len(res['new'])} unknown={len(unk)}",
    ])


def load_metadata(root: Path) -> dict:
    cmd = ["cargo", "metadata", "--no-deps", "--format-version", "1"]
    return json.loads(subprocess.run(cmd, cwd=root, check=True, stdout=subprocess.PIPE, text=True).stdout)


def main(root: Path | None = None) -> int:
    repo_root = root or Path(__file__).resolve().parents[2]
    print(format_report(audit(normal_workspace_deps(load_metadata(repo_root)))))
    return 0


if __name__ == "__main__":
    sys.exit(main())
