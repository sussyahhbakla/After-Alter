"""Puts curves and meshes into build_keys_between.jsx's keyframes, as they are drawn with the pointer: what no script
can set.

    build_keys_between.py <the script's project> <out.aep>
"""
import struct
import sys

from build_lumetri import effects, opened, save

STRAIGHT = [(0, 0), (255, 255)]


def levels(p):
    """The curve through the points `p`, as After Effects computes it (`bae_model::effect::curves::through`)."""
    n = len(p)
    second, rhs = [0.0] * n, [0.0] * n
    for i in range(1, n - 1):
        (x0, y0), (x, y), (x1, y1) = p[i - 1 : i + 2]
        t = (x - x0) / (x1 - x0)
        den = t * second[i - 1] + 2
        second[i] = (t - 1) / den
        rhs[i] = (6 * ((y1 - y) / (x1 - x) - (y - y0) / (x - x0)) / (x1 - x0) - t * rhs[i - 1]) / den
    for i in range(n - 2, -1, -1):
        second[i] = second[i] * second[i + 1] + rhs[i]
    out = []
    for x in range(256):
        if x <= p[0][0] or x >= p[-1][0]:
            y = p[0][1] if x <= p[0][0] else p[-1][1]
        else:
            k = next(i for i in range(n - 1) if p[i][0] <= x <= p[i + 1][0])
            dx = p[k + 1][0] - p[k][0]
            b = (x - p[k][0]) / dx
            a = 1 - b
            y = a * p[k][1] + b * p[k + 1][1] + ((a**3 - a) * second[k] + (b**3 - b) * second[k + 1]) * dx * dx / 6
        out.append(max(0, min(255, int(y + 0.5))))
    return out


def curves(points, drawn=None):
    """Curves' data: `points` by channel (RGB, red, green, blue, alpha), or RGB's levels `drawn` with the pencil."""
    points = [points.get(ch, STRAIGHT) for ch in range(5)]
    out = bytes([0, 1, 0, 0 if drawn else 1])
    for ch, p in enumerate(points):
        out += bytes(drawn if drawn and ch == 0 else levels(p))
    for p in points:
        out += b"".join(struct.pack(">2H", *at) for at in p).ljust(64, b"\0") + struct.pack(">Ii", len(p), -1)
    return out


def bent(mesh):
    """Mesh Warp's data with each vertex moved, and its handles each in its own way."""
    columns, rows = struct.unpack(">2I", mesh[:8])
    values = list(struct.unpack(f">{columns * rows * 10}f", mesh[20:]))
    for i in range(len(values)):
        vertex = i // 10
        values[i] += 0.01 * (i % 10) + 0.02 * ((vertex // columns + vertex % columns) % 3)
    return mesh[:20] + struct.pack(f">{len(values)}f", *values)


def keys(effect, name):
    """The data of the keyframes of parameter `name`."""
    on = False
    for kid in next(k for k in effect.kids if k.kind == b"tdgp").kids:
        if kid.tag == b"tdmn":
            on = kid.data.split(b"\0")[0] == name
        elif on and kid.kind == b"aRbs":
            return [d for d in kid.kids if d.tag == b"aRbp"]
    raise SystemExit("no keyframes")


FIVE = [(0, 20), (60, 120), (120, 60), (200, 220), (255, 200)]
PAIRS = [
    (curves({}), curves({0: FIVE})),
    (curves({0: [(0, 0), (64, 128), (255, 255)]}), curves({0: [(0, 40), (200, 100), (255, 215)]})),
    (curves({0: [(0, 0), (128, 60), (255, 255)]}), curves({0: [(0, 0), (60, 200), (180, 20), (255, 255)]})),
    (curves({1: [(0, 0), (100, 200), (255, 255)]}), curves({2: [(0, 255), (255, 0)]})),
    (curves({}, [i * 3 % 256 for i in range(256)]), curves({0: [(0, 0), (128, 200), (255, 255)]})),
    (curves({0: [(0, 0), (40, 10), (80, 120), (160, 130), (255, 255)]}), curves({0: [(0, 255), (255, 0)]})),
    (curves({}), curves({0: FIVE})),
]


def main():
    source, out = sys.argv[1:]
    data, top = opened(source)
    # (The layers are in the file from the last one made to the first.)
    for effect, pair in zip(effects(top, b"ADBE CurvesCustom")[-len(PAIRS) :][::-1], PAIRS):
        for key, new in zip(keys(effect, b"ADBE CurvesCustom-0001"), pair):
            key.data = new
    for effect in effects(top, b"ADBE MESH WARP")[-2:]:
        key = keys(effect, b"ADBE MESH WARP-0004")[1]
        key.data = bent(key.data)
    save(out, data, top)


if __name__ == "__main__":
    main()
