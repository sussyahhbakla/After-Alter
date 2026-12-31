"""Tests for arch_layers.py: `python3 -m unittest discover -s tools/ci -p test_arch_layers.py`."""

import contextlib
import io
import json
import subprocess
import unittest
from pathlib import Path
from unittest import mock

from arch_layers import (
    ALLOWLIST,
    EXCLUDED,
    GPU_CRATE,
    LAYER_GROUPS,
    LAYERS,
    audit,
    format_report,
    main,
    normal_workspace_deps,
)


def dep(name: str, kind: str | None = None, optional: bool = False, target: str | None = None) -> dict:
    return {"name": name, "kind": kind, "optional": optional, "target": target}


def metadata(packages: dict[str, list[dict]]) -> dict:
    return {"packages": [{"name": name, "dependencies": deps} for name, deps in packages.items()]}


class LayerTable(unittest.TestCase):
    def test_table_has_45_unique_packages_across_layers_0_to_5(self):
        self.assertEqual(set(LAYER_GROUPS), {0, 1, 2, 3, 4, 5})
        self.assertEqual({k: len(v) for k, v in LAYER_GROUPS.items()}, {0: 7, 1: 4, 2: 9, 3: 19, 4: 4, 5: 2})
        raw_count = sum(len(v) for v in LAYER_GROUPS.values())
        self.assertEqual(raw_count, 45)
        self.assertEqual(len(LAYERS), 45)
        self.assertEqual(EXCLUDED, {"xtask", "bae-dep-probe"})
        self.assertTrue(EXCLUDED.isdisjoint(LAYERS))

    def test_recent_crates_and_empty_allowlist(self):
        expected = {
            "bae-catalog": 0, "bae-delta": 0, "bae-update": 1,
            "bae-motion": 3,
            "bae-host": 3, "bae-import": 3, "bae-track": 3, "bae-market": 3,
            "bae-ui-market": 4, "bae-shell": 5,
        }
        for name, layer in expected.items():
            self.assertEqual(LAYERS[name], layer, name)
        self.assertEqual(ALLOWLIST, frozenset())


class NormalDeps(unittest.TestCase):
    def test_keeps_normal_optional_and_target_normal_workspace_deps_only(self):
        meta = metadata({
            "bae-model": [
                dep("bae-app"),
                dep("bae-delta", optional=True),
                dep("bae-ipc", target="cfg(windows)"),
                dep("bae-ipc", target="cfg(macos)"),
                dep("bae-ui", kind="dev"),
                dep("bae-gpu", kind="build"),
                dep("serde"),
            ],
            "bae-app": [],
            "bae-delta": [],
            "bae-ipc": [],
            "bae-ui": [],
            "bae-gpu": [],
        })
        self.assertEqual(
            normal_workspace_deps(meta)["bae-model"],
            {"bae-app", "bae-delta", "bae-ipc"},
        )


class Crossings(unittest.TestCase):
    def test_downward_and_same_layer_are_allowed(self):
        deps = {
            "bae-app": {"bae-platform"},
            "bae-model": {"bae-app", "bae-anim"},
            "bae-anim": set(),
            "bae-platform": set(),
            "bae-ui": {"bae-render", "bae-model", "bae-ui-motion"},
            "bae-ui-motion": set(),
            "bae-render": {"bae-gpu"},
            "bae-gpu": set(),
            "bae": {"bae-ui", "bae-shell"},
            "bae-shell": set(),
        }
        res = audit(deps, allowlist=frozenset())
        self.assertEqual(res["known"], [])
        self.assertEqual(res["new"], [])

    def test_upward_crossings_with_empty_default_allowlist(self):
        deps = {
            "bae-app": {"bae-model"},
            "bae-model": {"bae-render"},
            "bae-motion": {"bae-color", "bae-interop-ae", "bae-interop-ai", "bae-text", "bae-vector", "bae-gpu"},
            "bae-prefs": {"bae-render"},
            "bae-color": set(),
            "bae-interop-ae": set(),
            "bae-interop-ai": set(),
            "bae-text": set(),
            "bae-vector": set(),
            "bae-gpu": set(),
            "bae-render": set(),
        }
        res = audit(deps)
        self.assertEqual(res["known"], [])
        self.assertEqual(
            res["new"],
            [
                ("bae-app", "bae-model"),
                ("bae-model", "bae-render"),
                ("bae-prefs", "bae-render"),
            ],
        )


class UnknownAndExcluded(unittest.TestCase):
    def test_unknown_and_excluded_tools_and_absent_allowlist_edge(self):
        layers = {"l0": 0, "l2": 2, "l3": 3, "removed": 1}
        allowlist = frozenset({("l2", "l3"), ("l2", "removed")})
        deps = {
            "l0": {"mystery"},
            "l2": {"l3"},
            "l3": set(),
            "mystery": {"l3"},
            "xtask": {"l3", "mystery"},
            "bae-dep-probe": {"l3"},
        }
        res = audit(deps, layers=layers, allowlist=allowlist)
        self.assertEqual(res["known"], [("l2", "l3")])
        self.assertEqual(res["new"], [])
        self.assertEqual(res["unknown"], ["mystery"])

        report = format_report(res, layers=layers)
        self.assertIn("Unknown workspace packages (1) - update LAYER_GROUPS", report)
        self.assertIn("  mystery", report)
        self.assertNotIn("xtask", report)
        self.assertNotIn("bae-dep-probe", report)
        self.assertIn("Summary: known=1 new=0 unknown=1", report)


class IndirectGpu(unittest.TestCase):
    def test_synthetic_graph_finds_shortest_path_only_for_l0_to_l2(self):
        layers = {"low": 2, "mid": 3, "other": 3, "top": 4, GPU_CRATE: 3}
        deps = {
            "low": {"mid", "other"},
            "mid": {GPU_CRATE},
            "other": {"mid"},
            "top": {GPU_CRATE},
            GPU_CRATE: set(),
        }
        res = audit(deps, layers=layers, allowlist=frozenset({("low", "mid"), ("low", "other")}))
        self.assertEqual(res["new"], [])
        self.assertEqual(res["gpu_paths"], [["low", "mid", GPU_CRATE]])

    def test_gpu_bfs_skips_excluded_tool_crates(self):
        layers = {"low": 1, GPU_CRATE: 3}
        deps = {
            "low": {"xtask", "bae-dep-probe"},
            "xtask": {GPU_CRATE},
            "bae-dep-probe": {GPU_CRATE},
            GPU_CRATE: set(),
        }
        res = audit(deps, layers=layers, allowlist=frozenset())
        self.assertEqual(res["new"], [])
        self.assertEqual(res["gpu_paths"], [])

    def test_allowlisted_edge_still_traverses_for_gpu_info(self):
        allowlisted = frozenset({("bae-prefs", "bae-render")})
        deps = {
            "bae-prefs": {"bae-render"},
            "bae-render": {"bae-gpu"},
            "bae-gpu": set(),
        }
        res = audit(deps, allowlist=allowlisted)
        self.assertEqual(res["known"], [("bae-prefs", "bae-render")])
        self.assertEqual(res["new"], [])
        self.assertEqual(res["gpu_paths"], [["bae-prefs", "bae-render", "bae-gpu"]])
        report = format_report(res)
        self.assertIn(
            "bae-prefs (L2): bae-prefs -> bae-render -> bae-gpu",
            report,
        )


class MainEntrypoint(unittest.TestCase):
    def test_main_returns_zero_even_with_new_crossings_and_unknowns(self):
        meta = metadata({
            "bae-app": [dep("bae-model")],
            "bae-model": [],
            "bae-new-crate": [dep("bae-app")],
        })
        buf = io.StringIO()
        with mock.patch("arch_layers.load_metadata", return_value=meta) as load_mock:
            with contextlib.redirect_stdout(buf):
                rc = main(root=Path("fake-root"))
        self.assertEqual(rc, 0)
        load_mock.assert_called_once_with(Path("fake-root"))
        out = buf.getvalue()
        self.assertIn("bae-app (L0) -> bae-model (L1)", out)
        self.assertIn("bae-new-crate", out)
        self.assertIn("Summary: known=0 new=1 unknown=1", out)

    def test_main_uses_repo_root_by_default(self):
        meta = metadata({name: [] for name in LAYERS})
        buf = io.StringIO()
        with mock.patch("arch_layers.load_metadata", return_value=meta) as load_mock:
            with contextlib.redirect_stdout(buf):
                rc = main()
        self.assertEqual(rc, 0)
        load_mock.assert_called_once_with(Path(__file__).resolve().parents[2])
        out = buf.getvalue()
        self.assertIn("New crossings (0):\n  none", out)
        self.assertIn("Unknown workspace packages (0):\n  none", out)
        self.assertIn("Summary: known=0 new=0 unknown=0", out)

    def test_main_propagates_cargo_and_json_errors(self):
        err = subprocess.CalledProcessError(101, ["cargo", "metadata"])
        with mock.patch("arch_layers.subprocess.run", side_effect=err):
            with self.assertRaises(subprocess.CalledProcessError):
                main(root=Path("fake-root"))
        bad = mock.Mock(stdout="{not json")
        with mock.patch("arch_layers.subprocess.run", return_value=bad):
            with self.assertRaises(json.JSONDecodeError):
                main(root=Path("fake-root"))


if __name__ == "__main__":
    unittest.main()
