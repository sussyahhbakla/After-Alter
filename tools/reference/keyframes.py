#!/usr/bin/env python3
"""Writes tests/data/keyframes.json: keyframe maths evaluated by py-aep, which was measured against After Effects.

Usage: python3 tools/reference/keyframes.py PY_AEP_CHECKOUT OUT.json
"""
import json
import pathlib
import random
import sys
from types import SimpleNamespace

sys.path.insert(0, str(pathlib.Path(sys.argv[1]) / "src"))
from py_aep.resolvers import interpolation as ip  # noqa: E402

r = random.Random(7)


def side(limit=300):
    return None if r.random() < 0.25 else (round(r.uniform(-limit, limit), 3), round(r.uniform(0.001, 1), 4))


def vec(n=3, k=500):
    return tuple(round(r.uniform(-k, k), 2) for _ in range(n))


out = {"eased": [], "split": [], "arc": [], "slerp": [], "progress": []}
for _ in range(120):
    v0, v1, dt = r.uniform(-200, 200), r.uniform(-200, 200), r.uniform(0.05, 6)
    a, b, x = side(), side(), r.uniform(0.02, 0.98) * dt
    out["eased"].append([v0, v1, a, b, dt, x, ip._eased_value(v0, v1, a, b, dt, x)])
    out["split"].append([v0, v1, a, b, dt, x, ip.split_temporal_segment(v0, v1, a, b, dt, x)])
for i in range(60):
    p0, p3 = vec(), vec()
    straight = i % 4 == 0
    t = (0, 0, 0) if straight else vec(3, 200)
    u = (0, 0, 0) if straight else vec(3, 200)
    curve = (p0, tuple(a + b for a, b in zip(p0, t)), tuple(a + b for a, b in zip(p3, u)), p3)
    accuracy = 1e-4 if i % 3 else ip.NORMALIZED_ARC_ACCURACY
    if i % 3 == 0:
        curve = tuple(tuple(c / 1080 for c in p) for p in curve)
    s = ip._arc_spline(curve, accuracy)
    out["arc"].append([curve, accuracy, s.length, [[f, s.parameter_at(f * s.length)] for f in (0.05, 0.2, 0.43, 0.5, 0.71, 0.97)]])
for _ in range(60):
    a, b, t = vec(3, 360), vec(3, 360), r.random()
    out["slerp"].append([a, b, t, ip.slerp_orientation(list(a), list(b), t)])
for _ in range(80):
    a = SimpleNamespace(speed=r.uniform(-1, 6), influence=r.uniform(0.1, 100))
    b = SimpleNamespace(speed=r.uniform(-1, 6), influence=r.uniform(0.1, 100))
    ol, il, x = r.random() < 0.25, r.random() < 0.25, r.random()
    e = ip._progress_easing(a, b, out_linear=ol, in_linear=il)
    out["progress"].append([[a.speed, a.influence / 100, ol], [b.speed, b.influence / 100, il], x, e.get(x)])
pathlib.Path(sys.argv[2]).write_text("{" + ",\n".join(f'"{k}":[\n' + ",\n".join(json.dumps(e) for e in v) + "]" for k, v in out.items()) + "}\n")
