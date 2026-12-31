#!/usr/bin/env python3
"""Renders whole After Effects projects and compares each frame with the one After Effects rendered.

  tools/linux/projects_check.py [--bae target/debug/bae] [--sheet OUT.png] [--limit N] [FILTER...]

Prints one line per frame: how many pixels are visibly wrong (more than 12 % off in some channel), the average and the
largest difference, on a 0..255 scale and premultiplied. FILTER is any part of a path, e.g. "shapes/star". The contact
sheet shows After Effects, this program and the difference (x4), side by side. Needs Pillow and NumPy.
"""
import argparse
import os
import pathlib
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[2]
CORPUS = ROOT / "tests/projects/lottiefiles"
FPS = 60


def load(path):
    a = np.asarray(Image.open(path).convert("RGBA")).astype(np.float32)
    a[..., :3] *= a[..., 3:] / 255  # colour under transparent pixels means nothing
    return a


def run(bae, png, out):
    name, frame = png.stem.rsplit("-", 1)
    r = subprocess.run([bae, "render", str(png.with_name(name + ".aep")), "--comp", "Comp 1", "--time", repr(int(frame) / FPS),
                        "--out", str(out)], capture_output=True, text=True, timeout=120)
    if r.returncode or not out.exists():
        return None, (r.stderr or r.stdout or f"exit code {r.returncode}").strip().splitlines()[-1:]
    a, b = load(png), load(out)
    if a.shape != b.shape:
        return None, [f"size {b.shape[1]}x{b.shape[0]}, expected {a.shape[1]}x{a.shape[0]}"]
    d = np.abs(a - b).max(axis=2)
    return (float((d > 30).mean() * 100), float(d.mean()), float(d.max()), a, b, d), None


def main():
    p = argparse.ArgumentParser()
    p.add_argument("filter", nargs="*")
    p.add_argument("--bae", default=str(ROOT / "target/debug/bae"))
    p.add_argument("--sheet")
    p.add_argument("--limit", type=float, default=1.0, help="largest share of visibly wrong pixels that still passes, percent")
    o = p.parse_args()
    if not os.access(o.bae, os.X_OK):
        sys.exit(f"{o.bae} is not there; build it or pass --bae")
    pngs = [f for f in sorted(CORPUS.rglob("*-[0-9][0-9].png")) if f.with_name(f.stem.rsplit("-", 1)[0] + ".aep").exists()]
    if o.filter:
        pngs = [f for f in pngs if any(x in str(f.relative_to(CORPUS)) for x in o.filter)]
    rows, passed = [], 0
    with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor(3) as pool:
        jobs = [(f, pool.submit(run, o.bae, f, pathlib.Path(tmp) / (f.relative_to(CORPUS).as_posix().replace("/", "_")))) for f in pngs]
        for f, j in jobs:
            r, err = j.result()
            name = f.relative_to(CORPUS).with_suffix("").as_posix()
            if err is not None:
                print(f"FAIL  {name:44} {err[0] if err else 'failed'}")
                continue
            ok = r[0] <= o.limit
            passed += ok
            print(f"{'ok  ' if ok else 'DIFF'}  {name:44} wrong {r[0]:6.2f}%  mean {r[1]:6.2f}  max {r[2]:5.0f}")
            rows.append((name, r))
    print(f"{passed} of {len(pngs)} frames match")
    if o.sheet and rows:
        w, h, cols = 3 * 104, 100, 4
        sheet = Image.new("RGB", (cols * w, -(-len(rows) // cols) * h), (60, 60, 60))
        draw = ImageDraw.Draw(sheet)
        for i, (name, r) in enumerate(rows):
            x, y = i % cols * w, i // cols * h
            draw.text((x + 2, y + 1), name, fill=(255, 220, 120))
            for k, a in enumerate((r[3], r[4], None)):
                if a is None:
                    im = Image.fromarray(np.clip(r[5] * 4, 0, 255).astype(np.uint8)).convert("RGB")
                else:
                    im = Image.fromarray(np.clip(a[..., :3] + (255 - a[..., 3:]) * 0.5, 0, 255).astype(np.uint8))
                sheet.paste(im, (x + 2 + k * 103, y + 14))
        sheet.save(o.sheet)
    return 0 if passed == len(pngs) else 1


if __name__ == "__main__":
    sys.exit(main())
