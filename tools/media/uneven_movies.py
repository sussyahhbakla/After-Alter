"""Exports a movie whose pictures are not evenly spaced, and looks whether picture and sound of what comes out are together:

    python tools/media/uneven_movies.py <bae> <out folder> [--mkv | --h265]

The movie is made here (FFmpeg: the one of the PATH, or `pip install imageio-ffmpeg`): each picture says which one it is, and with
some of them there is a click in the sound. It has a hole of two seconds, one near the end, too, pictures that are left
out and a slow part, as recordings of a screen and movies of telephones have it. No window is opened: `bae mcp` makes the project,
`bae render` exports it. `--mkv`: the same in a file that only the decoder component reads; it has to be installed. `--h265`: as
telephones record; Windows without Microsoft's extension needs the component for it, too.
`--movflags=frag_keyframe+empty_moov`: an MP4 in fragments, as recorders write it.
"""
import json, os, random, re, shutil, struct, subprocess, sys

SECOND, FIELDS, WIDTH, HEIGHT, SOUND = 90000, 10, 320, 180, 48000


def ffmpeg():
    found = shutil.which("ffmpeg")
    if not found:
        import imageio_ffmpeg

        found = imageio_ffmpeg.get_ffmpeg_exe()
    return found


def pace():
    """When the pictures come, and which of them click: the first one after something happens, and every twentieth."""
    turn, at, times, clicks = random.Random(3), 0, [], {0}

    def part(until, step, missing=0.0):
        nonlocal at
        while at < until * SECOND:
            if turn.random() >= missing:
                times.append(at)
            at += step(turn)

    phone = lambda turn: turn.choice((3000, 3003, 2960, 3040))
    part(3, phone)
    at = 5 * SECOND
    for until, step, missing in ((8, phone, 0.08), (11, lambda turn: turn.randrange(9000, 14000), 0), (14, phone, 0)):
        clicks.add(len(times)); part(until, step, missing)
    clicks |= {len(times) - 1, len(times)} | set(range(0, len(times), 20))
    times.extend(16 * SECOND + i * 3000 for i in range(6))
    return times, sorted(clicks)


def picture(k):
    side = WIDTH // FIELDS
    top = b"".join((b"\xeb" if k >> (FIELDS - 1 - bit) & 1 else b"\x10") * side for bit in range(FIELDS))
    return top * (HEIGHT // 2) + bytes(0xFB - v for v in top) * (HEIGHT // 2)


def number(gray):
    """Which picture a frame is; `None`: none of ours (colour bars)."""
    side, k = WIDTH // FIELDS, 0
    for bit in range(FIELDS):
        x = side * bit + side // 2
        top, bottom = gray[HEIGHT // 4 * WIDTH + x], gray[HEIGHT * 3 // 4 * WIDTH + x]
        if abs(top - bottom) < 120:
            return None
        k = k * 2 + (top > bottom)
    return k


def make(movie, times, clicks, length):
    sound = bytearray(2 * (SOUND * length // SECOND))
    for k in clicks:
        start = times[k] * SOUND // SECOND
        for i in range(SOUND // 50):
            struct.pack_into("<h", sound, 2 * (start + i), 24000 if i // 24 % 2 else -24000)
    wav = movie + ".wav"
    with open(wav, "wb") as file:
        file.write(b"RIFF" + struct.pack("<I", 36 + len(sound)) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 1, 1, SOUND, SOUND * 2, 2, 16) + b"data" + struct.pack("<I", len(sound)) + sound)
    # (In pairs of pairs: FFmpeg takes no sum of hundreds one after the other.)
    def add(terms):
        half = len(terms) // 2
        return terms[0] if len(terms) == 1 else f"({add(terms[:half])}+{add(terms[half:])})"

    when = add([f"eq(N,{k})*{t}" for k, t in enumerate(times)])
    command = [ffmpeg(), "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "gray", "-s", f"{WIDTH}x{HEIGHT}", "-r", "30", "-i", "-", "-i", wav,
               "-vf", f"settb=1/{SECOND},setpts='{when}',format=yuv420p", "-fps_mode", "passthrough", "-enc_time_base:v", f"1/{SECOND}", *(["-c:v", "libx265", "-x265-params", "log-level=error", "-tag:v", "hvc1"] if "--h265" in sys.argv else ["-c:v", "libx264"]), "-crf", "14", "-bf", "2", "-g", "60",
               "-c:a", "aac", "-b:a", "128k"]
    if movie.endswith(".mp4"):
        command += ["-video_track_timescale", str(SECOND)]
        command += next((["-movflags", word[11:]] for word in sys.argv if word.startswith("--movflags=")), [])
    subprocess.run([*command, movie], input=b"".join(picture(k) for k in range(len(times))), check=True)


def project(bae, path, movie, env):
    """A comp of the movie, as if it was dragged to New Composition."""
    source = """var f = app.project.importFile(new ImportOptions(new File(%s))); var c = app.project.items.addComp("Main", f.width, f.height, 1, f.duration, 30);
c.layers.add(f); app.project.save(new File(%s)); [f.duration, f.frameRate, f.hasAudio, f.footageMissing].join(" ");""" % (json.dumps(movie.replace("\\", "/")), json.dumps(path.replace("\\", "/")))
    ask = [{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "uneven", "version": "1"}}},
           {"jsonrpc": "2.0", "method": "notifications/initialized"},
           {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "script_run", "arguments": {"source": source}}}]
    agent = subprocess.Popen([bae, "mcp", path, "--create", "--permission", "any-layer"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env)
    said = None
    for one in ask:
        agent.stdin.write(json.dumps(one).encode() + b"\n"); agent.stdin.flush()
        while one.get("id") and (line := agent.stdout.readline()):
            answer = json.loads(line)
            if answer.get("id") == one["id"]:
                said = answer
                break
    agent.stdin.close(); agent.wait(60)
    text = json.dumps(said)
    print("made:", text[:700], flush=True)
    return re.search(r'([\d.]+) ([\d.]+) (true|false) (true|false)', text)


def look(export, times, clicks, length, rate):
    raw = subprocess.run([ffmpeg(), "-v", "error", "-i", export, "-f", "rawvideo", "-pix_fmt", "gray", "-"], check=True, capture_output=True).stdout
    size = WIDTH * HEIGHT
    shown = [number(raw[i:i + size]) for i in range(0, len(raw), size)]
    sound = subprocess.run([ffmpeg(), "-v", "error", "-i", export, "-vn", "-ac", "1", "-ar", str(SOUND), "-f", "s16le", "-"], check=True, capture_output=True).stdout
    samples = struct.unpack(f"<{len(sound) // 2}h", sound)
    due = lambda time: max(0, sum(t <= time + 90 for t in times) - 1)
    # BAE counts the movie's frames at its rate, and a picture belongs to the one it is nearest to.
    frame = SECOND / rate
    wrong = [(i, k, due(i * 3000)) for i, k in enumerate(shown) if k is None or not due(i * 3000 - frame) <= k <= due(i * 3000 + frame / 2)]
    bars = [i for i, k in enumerate(shown) if k is None]
    print(f"{len(shown)} frames for {length / 3000:.0f}, {len(samples) / SOUND:.2f} s of sound for {length / SECOND:.2f}")
    if wrong:
        i, k, right = wrong[0]
        print(f"wrong from frame {i} ({i / 30:.2f} s) on: picture {k} for {right}; {len(wrong)} are")
        late = [(i, k, right) for i, k, right in wrong if k is not None]
        if late:
            i, k, right = max(late, key=lambda one: abs(times[one[1]] - times[one[2]]) if one[1] < len(times) else 0)
            print(f"farthest off at {i / 30:.2f} s: picture {k} for {right}, that is {(times[k] - times[right]) / SECOND:+.2f} s")
    print(f"colour bars: {len(bars)} frames" + (f", from {bars[0] / 30:.2f} s on" if bars else ""))
    # Each click against the first frame with the picture it belongs to.
    off = []
    for k in clicks:
        start = times[k] * SOUND // SECOND
        near = range(max(0, start - SOUND // 8), min(len(samples), start + SOUND // 8))
        heard = next((i for i in near if abs(samples[i]) > 8000), None)
        seen = next((i for i, n in enumerate(shown) if n is not None and n >= k), None)
        apart = None if heard is None or seen is None else seen / 30 - heard / SOUND
        off.append(apart)
        print(f"  picture {k} of {times[k] / SECOND:.2f} s: seen at {'never' if seen is None else f'{seen / 30:.2f}'}, heard at {'never' if heard is None else f'{heard / SOUND:.2f}'}")
    together = all(apart is not None and -0.5 / rate - 0.03 <= apart <= 1 / rate + 0.06 for apart in off)
    print(f"RESULT {'ok ' if not wrong else 'BAD'} each frame has its picture")
    print(f"RESULT {'ok ' if together else 'BAD'} picture and sound are together")
    print(f"RESULT {'ok ' if abs(len(shown) - length / 3000) <= 1 else 'BAD'} it is as long as the movie")
    return not wrong and together


def main():
    bae, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    os.makedirs(out, exist_ok=True)
    env = {**os.environ, "BAE_HOME": os.environ.get("BAE_HOME") or os.path.join(out, "home")}
    times, clicks = pace()
    length = times[-1] + 3000
    movie = os.path.join(out, "uneven.mkv" if "--mkv" in sys.argv else "uneven.mp4")
    make(movie, times, clicks, length)
    path = os.path.join(out, "Uneven.bae")
    shutil.rmtree(path, ignore_errors=True)
    told = project(bae, path, movie, env)
    print(f"{len(times)} pictures in {length / SECOND:.2f} s; BAE says {told and told.group(0)} (length, rate, sound, missing)", flush=True)
    export = os.path.join(out, "exported.mp4")
    done = subprocess.run([bae, "render", path, "--comp", "Main", "--frames", "all", "-o", export, "--json"], capture_output=True, text=True, env=env)
    print("exported:", done.returncode, (done.stdout + done.stderr)[-600:], flush=True)
    good = done.returncode == 0 and look(export, times, clicks, length, float(told.group(2)))
    sys.exit(not good)


main()
