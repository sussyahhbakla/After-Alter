"""Generate the movies of tests/uneven_movies.rs and tests/edited_movies.rs; of the first, whose pictures are not evenly spaced (FFmpeg CLI).

Picture k shows k in binary: eight fields side by side, the first one is the highest bit, light for a
one; below the middle the other way round. `times.txt` has what ffprobe says of each file: when each
picture comes, in 90000ths of a second from the first one (of those cut without encoding: from the
first one that is shown; what comes before 0 is cut away: still in the file, or not even that).
"""

from pathlib import Path
import random
import struct
import subprocess

OUT = Path(__file__).parent / "uneven"
SECOND = 90000
WIDTH, HEIGHT = 192, 128


def even(count, step, start=0):
    return [start + i * step for i in range(count)]


def phone(count):
    """30 and 29.97 by turns, and now and then a picture is not there."""
    turn, at, times = random.Random(7), 0, []
    for i in range(count):
        times.append(at)
        at += (3000 if i // 10 % 2 else 3003) + turn.choice([-40, 0, 0, 40]) + 3000 * (turn.random() < 0.06)
    return times


def shaky():
    """29.97, each picture up to 5 ms early or late, and half a second without any."""
    turn = random.Random(5)
    return [3003 * (i if i < 60 else i + 15) + (turn.randint(-450, 450) if i else 0) for i in range(120)]


def fast():
    """120, each picture up to 0.3 ms early or late: still one for each frame (#2831)."""
    turn = random.Random(5)
    return [750 * i + (turn.randint(-27, 27) if i else 0) for i in range(240)]


def screen():
    """What moves is recorded 60 times a second, and nothing while all rests."""
    times = even(30, 1500)
    times += even(4, 30000, times[-1] + 45000)
    times += even(40, 1500, times[-1] + 120000)
    return times + even(3, 9000, times[-1] + 9000)


# The times, how long the last picture stays, the options of the encoder.
MOVIES = {
    "gap": (even(20, 3000) + even(20, 3000, 150000), 3000, ["-bf", "0", "-g", "12"]),
    "gap-b": (even(20, 3000) + even(20, 3000, 150000), 3000, ["-bf", "3", "-g", "24"]),
    "end": (even(30, 3000), 180000, ["-bf", "2", "-g", "15"]),
    "twice": (sorted(even(20, 6000) + even(20, 6000, 1)), 6000, ["-bf", "0", "-g", "10"]),
    # Without edits: the first picture comes as late as the later ones are reordered (Windows' own writer).
    "plain": (even(40, 3000), None, ["-bf", "2", "-g", "20", "-use_editlist", "0"]),
    "rest": (even(100, 3000), 60 * 3000, ["-bf", "2", "-g", "50"]),
    "shaky": (shaky(), 3003, ["-bf", "2", "-g", "30"]),
    # A film with pulldown: two and three fields by turns, so its header has twice and a half the rate.
    "pulldown": ([round(i * 5 // 2 * 1501.5) for i in range(48)], 4505, ["-bf", "2", "-g", "24"]),
    "fast": (fast(), 750, ["-bf", "2", "-g", "60"]),
    # In fragments: the first one in the header, whose length is not the movie's; and without edits, so
    # that the first picture comes as late as the later ones are reordered.
    "parts": (even(100, 3000), None, ["-bf", "0", "-g", "10", "-movflags", "frag_keyframe"]),
    "parts-b": (even(100, 3000), None, ["-bf", "2", "-g", "10", "-movflags", "frag_keyframe+empty_moov"]),
    "phone": (phone(120), 3000, ["-bf", "2", "-g", "30"]),
    "screen": (screen(), 9000, ["-bf", "3", "-g", "250"]),
}


def picture(k):
    top = b"".join((b"\xeb" if k >> (7 - bit) & 1 else b"\x10") * (WIDTH // 8) for bit in range(8))
    bottom = bytes(0xFB - v for v in top)
    return top * (HEIGHT // 2) + bottom * (HEIGHT // 2)


def boxes(data, start, end):
    while start + 8 <= end:
        size, kind = struct.unpack_from(">I4s", data, start)
        yield kind, start + 8, start + size
        start += size


def find(data, *path):
    start, end = 0, len(data)
    for want in path:
        start, end = next((a, b) for kind, a, b in boxes(data, start, end) if kind == want)
    return start


def change(path, last, together):
    """The time the last picture stays, and pictures that come one 90000th after another at its time."""
    data = bytearray(path.read_bytes())
    way = [b"moov", b"trak", b"mdia", b"minf", b"stbl", b"stts"]
    table = find(data, *way)
    count = struct.unpack_from(">I", data, table + 4)[0]
    entries = [list(struct.unpack_from(">II", data, table + 8 + 8 * i)) for i in range(count)]
    before = sum(count * delta for count, delta in entries)
    if together:
        entries = [[count, 0 if delta == 1 else delta] for count, delta in entries]
    entries[-1][0] -= 1
    entries = [entry for entry in entries if entry[0]] + [[1, last]]
    more = sum(count * delta for count, delta in entries) - before
    # The lengths of the media (its own clock), the track and the movie (the movie's clock).
    media = find(data, b"moov", b"trak", b"mdia", b"mdhd")
    struct.pack_into(">I", data, media + 16, struct.unpack_from(">I", data, media + 16)[0] + more)
    header = find(data, b"moov", b"mvhd")
    scale = struct.unpack_from(">I", data, header + 12)[0]
    track = find(data, b"moov", b"trak", b"tkhd")
    edits = find(data, b"moov", b"trak", b"edts", b"elst")
    for at in (header + 16, track + 20, edits + 8 + 12 * (struct.unpack_from(">I", data, edits + 4)[0] - 1)):
        struct.pack_into(">I", data, at, struct.unpack_from(">I", data, at)[0] + round(more * scale / SECOND))
    # The table has another length: so have the boxes it is in. (They come after the pictures.)
    new = struct.pack(">II", 0, len(entries)) + b"".join(struct.pack(">II", *entry) for entry in entries)
    for i in range(1, len(way) + 1):
        at = find(data, *way[:i]) - 8
        struct.pack_into(">I", data, at, struct.unpack_from(">I", data, at)[0] + len(new) - 8 - 8 * count)
    data[table : table + 8 + 8 * count] = new
    path.write_bytes(data)


def add(terms):
    """In pairs of pairs: FFmpeg takes no sum of hundreds one after the other."""
    half = len(terms) // 2
    return terms[0] if len(terms) == 1 else f"({add(terms[:half])}+{add(terms[half:])})"


def make(name, times, last, options):
    path = OUT / f"{name}.mp4"
    when = add([f"eq(N,{k})*{t}" for k, t in enumerate(times)])
    command = ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "gray", "-s", f"{WIDTH}x{HEIGHT}", "-r", "30", "-i", "-",
               "-vf", f"settb=1/{SECOND},setpts='{when}',format=yuv420p", "-fps_mode", "passthrough", "-enc_time_base", f"1/{SECOND}",
               "-video_track_timescale", str(SECOND), "-c:v", "libx264", "-crf", "14", "-x264-params", "scenecut=0", "-threads", "1",
               "-fflags", "+bitexact", "-flags:v", "+bitexact", *options, str(path)]
    subprocess.run(command, input=b"".join(picture(k) for k in range(len(times))), check=True)
    if last:
        change(path, last, name == "twice")
    return path


def told(path, cut=False):
    """The times of the pictures as ffprobe has them, from the first one on; if `cut` from the first one shown."""
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "packet=pts", "-of", "csv=p=0", str(path)],
                         check=True, capture_output=True, text=True).stdout
    times = sorted(int(line.strip(",")) for line in out.split())
    return " ".join([path.name, *(str(time - (0 if cut else times[0])) for time in times)])


def cut(name, source, count, at):
    """`source`, of `count` pictures, from the picture `at` on, as it is encoded: from the keyframe before that on, and an edit hides the start."""
    path = OUT / f"{name}.mp4"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(at / 30), "-i", str(source), "-an", "-c", "copy", "-video_track_timescale", str(SECOND),
                    "-fflags", "+bitexact", str(path)], check=True)
    name, *times = told(path, True).split()
    gone = [str(int(times[0]) - 3000 * i) for i in range(count - len(times), 0, -1)]
    return " ".join([name, *gone, *times])


def hide(name, source, count, at):
    """`source`, whose `count` pictures come as they are encoded, from the picture `at` on: all of it is still there, only the edit
    is changed (as QuickTime trims)."""
    data = bytearray(source.read_bytes())
    left = (count - at) * 1000 // 30
    edit = data.index(b"elst") + 12
    assert struct.unpack_from(">II", data, edit)[1] == 0
    struct.pack_into(">II", data, edit, left, at * 3000)
    struct.pack_into(">I", data, data.index(b"tkhd") + 24, left)
    struct.pack_into(">I", data, data.index(b"mvhd") + 20, left)
    path = OUT / f"{name}.mp4"
    path.write_bytes(data)
    return " ".join([path.name, *(str(3000 * (i - at)) for i in range(count))])


def clicks():
    """tests/edited_movies.rs: 100 pictures, 25 a second, and with every tenth a click; whole, and cut at the picture 25."""
    sound = bytearray(2 * 48000 * 4)
    for k in range(0, 100, 10):
        for i in range(480):
            struct.pack_into("<h", sound, 2 * (k * 1920 + i), 24000 if i // 24 % 2 else -24000)
    whole, part = OUT.parent / "clicks.mp4", OUT.parent / "clicks-cut.mp4"
    raw = OUT.parent / "clicks.raw"
    raw.write_bytes(sound)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "gray", "-s", f"{WIDTH}x{HEIGHT}", "-r", "25", "-i", "-", "-f", "s16le", "-ar", "48000", "-ac", "1", "-i", str(raw),
                    "-pix_fmt", "yuv420p", "-c:v", "libx264", "-crf", "14", "-bf", "2", "-g", "10", "-x264-params", "scenecut=0", "-threads", "1", "-c:a", "aac", "-b:a", "64k",
                    "-fflags", "+bitexact", "-flags:v", "+bitexact", "-flags:a", "+bitexact", str(whole)], input=b"".join(picture(k) for k in range(100)), check=True)
    raw.unlink()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", "1", "-i", str(whole), "-c", "copy", "-fflags", "+bitexact", str(part)], check=True)


def main():
    OUT.mkdir(exist_ok=True)
    lines = []
    for name, (times, last, options) in MOVIES.items():
        lines.append(told(make(name, times, last, options)))
    # The picture begins half a second after the sound.
    late = OUT / "late.mp4"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-itsoffset", "0.5", "-i", str(OUT / "gap-b.mp4"), "-f", "lavfi", "-t", "2.8", "-i", "anullsrc=r=48000:cl=mono",
                    "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "16k", "-video_track_timescale", str(SECOND), "-fflags", "+bitexact", str(late)], check=True)
    lines.append(told(late))
    # Cut without encoding: a little behind a keyframe, and by the edit alone.
    lines.append(cut("cut", OUT / "plain.mp4", 40, 25))
    long = make("long", even(60, 3000), None, ["-bf", "0", "-g", "10"])
    lines.append(hide("cut-plain", long, 60, 27))
    long.unlink()
    (OUT / "times.txt").write_text("\n".join(lines) + "\n")
    clicks()


main()
