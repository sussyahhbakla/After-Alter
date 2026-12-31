"""Puts wheels and HSL keys into build_lumetri_keys.jsx's keyframes, as they are set with the pointer: what no script can
set.

    build_lumetri_keys.py <the script's project> <out.aep>
"""
import struct
import sys

from build_keys_between import keys
from build_lumetri import effects, opened, save


def doubles(*v):
    return struct.pack(f"<{len(v)}d", *v)


def wheels(count, hue, light, amount):
    """Each a little further than the one before."""
    return doubles(*(v for i in range(count) for v in ((hue + 37 * i) % 360, light + 0.02 * i, amount + 0.05 * i)))


def still(count):
    return doubles(*[0, 0.5, 0] * count)


def key(picked, *ranges):
    """Of hue, saturation and lightness: the middle, half the width, and that with the falloff."""
    return bytes([picked]) + b"".join(struct.pack("<3f", *r) + b"\1" for r in ranges)


def main():
    data, top = opened(sys.argv[1])
    pairs = [
        {
            32: (doubles(30, 0.4, 200, 0.2), doubles(330, 0.8, 250, 0.6)),
            47: (wheels(4, 20, 0.4, 0.1), wheels(4, 340, 0.7, 0.6)),
            73: (
                key(1, (0.05, 0.02, 0.05), (0.5, 0.1, 0.2), (0.4, 0.1, 0.15)),
                key(1, (0.95, 0.1, 0.2), (0.8, 0.3, 0.35), (0.6, 0.2, 0.5)),
            ),
            85: (wheels(8, 20, 0.4, 0.1), wheels(8, 340, 0.7, 0.6)),
        },
        {
            32: (doubles(10, 0, 0, 0), doubles(120, 0.5, 350, 0.7)),
            47: (still(4), wheels(4, 200, 0.6, 0.5)),
            73: (key(0, *[(0.5, 0, 0)] * 3), key(1, (0.3, 0.1, 0.2), (0.8, 0.3, 0.4), (0.6, 0.2, 0.3))),
            85: (still(8), wheels(8, 100, 0.6, 0.5)),
        },
    ]
    # (The layers are in the file from the last one made to the first.)
    for effect, pair in zip(effects(top)[-2:][::-1], pairs):
        for number, new in pair.items():
            for old, value in zip(keys(effect, b"ADBE Lumetri-%04d" % number), new):
                assert len(old.data) == len(value)
                old.data = value
    save(sys.argv[2], data, top)


if __name__ == "__main__":
    main()
