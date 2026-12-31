#!/usr/bin/env python3
"""Writes the photos of `src/linux_heif.rs` into `photos/`. Needs ffmpeg with x265 and libaom.

The coded pictures are ffmpeg's, the files around them are made here: an encoder that makes
tiles, turned photos and pictures beside the main one is not everywhere.

  plain.heic   64x48, four corners of one colour each, a colour profile that is only a name
  alpha.heic   the same, its right half half transparent (straight)
  alpha.avif   the same in AV1
  phone.heic   as phones write them: 2x2 tiles of 64x64 cut to 120x100, to be turned by 90
               degrees to the left, and a small grey picture beside it
  deep.heic    10 bits, BT.2020 with PQ
"""

import pathlib
import struct
import subprocess
import tempfile

OUT = pathlib.Path(__file__).parent / "photos"
RED, GREEN, BLUE, YELLOW = (200, 60, 30), (30, 180, 60), (20, 40, 220), (220, 200, 40)
CORNERS = [RED, GREEN, BLUE, YELLOW]


def box(kind, *body):
    body = b"".join(body)
    return struct.pack(">I", len(body) + 8) + kind + body


def full(kind, version, flags, *body):
    return box(kind, struct.pack(">I", version << 24 | flags), *body)


def children(data):
    at = 0
    while at + 8 <= len(data):
        size, kind = struct.unpack(">I4s", data[at : at + 8])
        yield kind, data[at + 8 : at + size]
        at += size


def child(data, *path):
    for kind in path:
        data = next(body for k, body in children(data) if k == kind)
    return data


def coded(width, height, pixel, layout, av1=False):
    """One picture of `pixel(x, y)`: how it is coded (hvcC, av1C) and its bytes."""
    rgb = bytes(v for y in range(height) for x in range(width) for v in pixel(x, y))
    with tempfile.TemporaryDirectory() as folder:
        movie = pathlib.Path(folder) / "one.mp4"
        matrix = "bt2020nc" if "10" in layout else "smpte170m"
        filters = f"scale=out_color_matrix={'bt2020' if '10' in layout else 'bt601'}"
        filters += ":out_range=pc:flags=accurate_rnd+full_chroma_inp"
        command = ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24"]
        command += ["-s", f"{width}x{height}", "-i", "pipe:0", "-frames:v", "1"]
        command += ["-vf", filters, "-pix_fmt", layout, "-color_range", "pc"]
        command += ["-colorspace", matrix]
        if av1:
            command += ["-c:v", "libaom-av1", "-still-picture", "1", "-crf", "5"]
        else:
            command += ["-c:v", "libx265", "-tag:v", "hvc1", "-crf", "5"]
            command += ["-x265-params", "info=0:log-level=error"]
        subprocess.run([*command, str(movie)], input=rgb, check=True)
        data = movie.read_bytes()
    table = child(data, b"moov", b"trak", b"mdia", b"minf", b"stbl")
    entry = child(table, b"stsd")[8:]
    name = b"av1C" if av1 else b"hvcC"
    kinds = dict(children(entry[86:]))
    size = struct.unpack(">I", child(table, b"stsz")[4:8])[0]
    if size == 0:
        size = struct.unpack(">I", child(table, b"stsz")[12:16])[0]
    offset = struct.unpack(">I", child(table, b"stco")[8:12])[0]
    return box(name, kinds[name]), data[offset : offset + size]


class Photo:
    """The items of a file, and what is said of them."""

    def __init__(self, brand):
        self.brand, self.items, self.properties, self.links = brand, [], [], []

    def item(self, kind, data, *properties, hidden=False):
        places = []
        for data_of_it, essential in properties:
            if data_of_it not in self.properties:
                self.properties.append(data_of_it)
            places.append(self.properties.index(data_of_it) + 1 | essential << 7)
        self.items.append((kind, data, places, hidden))
        return len(self.items)

    def picture(self, size, picture, bits, *more, **kinds):
        """A coded picture; `bits` of each of its channels."""
        (config, data), (width, height) = picture, size
        kind = b"av01" if self.brand == b"avif" else b"hvc1"
        shape = full(b"ispe", 0, 0, struct.pack(">II", width, height))
        depth = full(b"pixi", 0, 0, bytes([len(bits), *bits]))
        return self.item(kind, data, (config, 1), (shape, 0), (depth, 0), *more, **kinds)

    def link(self, kind, of, to):
        self.links.append(
            box(kind, struct.pack(f">HH{len(to)}H", of, len(to), *to))
        )

    def write(self, name, main):
        infos, uses, places = b"", b"", b""
        for number, (kind, _, properties, hidden) in enumerate(self.items, 1):
            infos += full(b"infe", 2, int(hidden), struct.pack(">HH", number, 0), kind, b"\0")
            uses += struct.pack(">HB", number, len(properties)) + bytes(properties)
        count = struct.pack(">H", len(self.items))

        def meta(start):
            places = b""
            for number, (_, data, _, _) in enumerate(self.items, 1):
                places += struct.pack(">HHHII", number, 0, 1, start, len(data))
                start += len(data)
            handler = struct.pack(">I4s12x", 0, b"pict") + b"\0"
            return full(
                b"meta",
                0,
                0,
                full(b"hdlr", 0, 0, handler),
                full(b"pitm", 0, 0, struct.pack(">H", main)),
                full(b"iloc", 0, 0, b"\x44\x00", count, places),
                full(b"iinf", 0, 0, count, infos),
                full(b"iref", 0, 0, *self.links) if self.links else b"",
                box(
                    b"iprp",
                    box(b"ipco", *self.properties),
                    full(b"ipma", 0, 0, struct.pack(">I", len(self.items)), uses),
                ),
            )

        head = box(b"ftyp", self.brand, b"\0\0\0\0", b"mif1", self.brand)
        start = len(head) + len(meta(0)) + 8
        data = b"".join(data for _, data, _, _ in self.items)
        (OUT / name).write_bytes(head + meta(start) + box(b"mdat", data))


def corners(width, height, colours=CORNERS):
    return lambda x, y: colours[(x >= width // 2) + 2 * (y >= height // 2)]


def nclx(primaries, transfer, matrix):
    codes = struct.pack(">HHHB", primaries, transfer, matrix, 0x80)
    return box(b"colr", b"nclx", codes), 0


def with_alpha(brand, name):
    photo, av1 = Photo(brand), brand == b"avif"
    size = (64, 48)
    main = photo.picture(size, coded(*size, corners(*size), "yuv444p", av1), [8] * 3, nclx(1, 13, 6))
    kind = "urn:mpeg:mpegB:cicp:systems:auxiliary:alpha" if av1 else "urn:mpeg:hevc:2015:auxid:1"
    kind = full(b"auxC", 0, 0, kind.encode() + b"\0"), 1
    half = coded(*size, lambda x, y: (128 if x >= 32 else 255,) * 3, "gray", av1)
    alpha = photo.picture(size, half, [8], kind, hidden=True)
    photo.link(b"auxl", alpha, [main])
    photo.write(name, main)


OUT.mkdir(exist_ok=True)

photo = Photo(b"heic")
profile = box(b"colr", b"prof", b"the profile of plain.heic"), 0
picture = coded(64, 48, corners(64, 48), "yuv444p")
photo.write("plain.heic", photo.picture((64, 48), picture, [8] * 3, profile, nclx(1, 13, 6)))

with_alpha(b"heic", "alpha.heic")
with_alpha(b"avif", "alpha.avif")

photo = Photo(b"heic")
tiles = [
    photo.picture((64, 64), coded(64, 64, lambda x, y, c=c: c, "yuv420p"), [8] * 3, nclx(12, 13, 6), hidden=True)
    for c in CORNERS
]
shape = full(b"ispe", 0, 0, struct.pack(">II", 120, 100)), 0
depth = full(b"pixi", 0, 0, bytes([3, 8, 8, 8])), 0
turned = box(b"irot", b"\x01"), 1
grid = struct.pack(">BBBBHH", 0, 0, 1, 1, 120, 100)
main = photo.item(b"grid", grid, shape, depth, nclx(12, 13, 6), turned)
photo.link(b"dimg", main, tiles)
grey = coded(30, 25, lambda x, y: (120, 120, 120), "yuv444p")
beside = photo.picture((30, 25), grey, [8] * 3, turned, hidden=True)
photo.link(b"thmb", beside, [main])
photo.write("phone.heic", main)

photo = Photo(b"heix")
picture = coded(64, 48, corners(64, 48), "yuv444p10le")
photo.write("deep.heic", photo.picture((64, 48), picture, [10] * 3, nclx(9, 16, 9)))
