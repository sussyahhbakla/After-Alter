"""The pages of extension panels while something is dragged that changes their size (Windows).

    python tools/windows/drag_edges.py path/to/bae.exe out_folder [--native] [--only word]

Two extension panels are docked, a green page on the left and a blue one on the right. Then, with the mouse held down the
whole time: a corner of BAE's window, a line between two panels, the corner of a floating panel. At each stop of the
mouse, still held, each page is where its panel is: as far from the edges of the window as before, and exactly where it
is once the mouse is let go. (Up to 0.2.11 the pages stayed where they were as long as an edge of the window was held.)
Then the window is maximized and restored, and the workspace changed and changed back. Says how long the pages took of each frame. `--native`: floating panels are
windows of the system's. See bae_window.py: only for a computer nobody uses.
"""

import argparse
import os
import re
import shutil
import statistics
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import covered_panel as cover  # noqa: E402
from bae_window import HOME_NEW_PROJECT, C, U, W, Bae, Results, click, until  # noqa: E402
from docked_panel import COLORS, COMP, dock, own_windows, still, tab  # noqa: E402
from extension_pages import FIELD, RESIZE, make, where  # noqa: E402
from panel_checks import unsigned  # noqa: E402
from use_mouse import Mouse  # noqa: E402


def edges(window):
    r = W.RECT()
    U.GetWindowRect(window, C.byref(r))
    return r.left, r.top, r.right, r.bottom


def pages():
    """The box of each page on the screen; `None` for one that is not seen."""
    from PIL import ImageGrab

    now = ImageGrab.grab()
    found = {name: where(now, COLORS[name]) for name in ("green", "blue")}
    return {name: box if count > 500 else None for name, (box, count) in found.items()}, now


def black(picture, box):
    """The share of `box` that is black: where a page has nothing yet, the panel's colour is to be seen."""
    part = picture.crop(box).convert("L")
    return part.point(lambda v: 255 if v < 3 else 0).histogram()[255] / max(1, part.size[0] * part.size[1])


def close(a, b, most=3):
    return bool(a) and bool(b) and all(abs(x - y) <= most for x, y in zip(a, b))


def full_windows(on=None):
    """Whether Windows shows a window's contents while an edge of it is held (a server draws only a frame), changed to `on`."""
    was = C.c_int()
    U.SystemParametersInfoW(0x26, 0, C.byref(was), 0)
    if on is not None:
        U.SystemParametersInfoW(0x25, int(on), None, 2)
    return bool(was.value)


def drag(results, mouse, bae, what, start, stops, expected):
    """Holds the mouse at `start` and goes to each of `stops`. `expected(mouse place)`: the pages' boxes there."""
    hand = mouse.hand
    hand.go(start)
    hand.press()
    time.sleep(0.4)
    seen, darkest = None, 0
    for n, stop in enumerate(stops):
        hand.go(stop, 14)
        want = expected(stop)
        seen, picture = pages()
        for name, box in want.items():
            if box and box[2] > box[0] and box[3] > box[1]:
                darkest = max(darkest, black(picture, box))
        still(1.5, 25, 1.0)
        seen, picture = pages()
        picture.save(os.path.join(bae.out, f"{re.sub(r'[^a-z]+', '-', what)}-held-{n}.png"))
        good = all(close(seen[name], box) for name, box in want.items() if box)
        results.add(good, f"{what}, held, stop {n + 1}: the pages are at {seen}, to be at {want}")
    held = edges(bae.window)
    hand.release()
    still(1.5, 25, 1.0)
    after, picture = pages()
    # (Windows moves a window whose title is above the screen down once it is let go.)
    dx, dy = (now - was for now, was in zip(edges(bae.window), held[:2]))
    seen = {n: box and (box[0] + dx, box[1] + dy, box[2] + dx, box[3] + dy) for n, box in seen.items()}
    picture.save(os.path.join(bae.out, f"{re.sub(r'[^a-z]+', '-', what)}-let-go.png"))
    good = all(close(seen[name], after[name], 2) for name in after if after[name])
    results.add(good, f"{what}: let go, the pages stay where they were: {seen}, {after}")
    print(f"NOTE {what}: at most {darkest:.0%} of a page was black right after a move", flush=True)
    return after


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    a = argparse.ArgumentParser()
    a.add_argument("exe")
    a.add_argument("out")
    a.add_argument("--native", action="store_true")
    a.add_argument("--only", default="")
    a = a.parse_args()
    results, out = Results(), os.path.abspath(a.out)
    home = os.path.join(out, "home")
    shutil.rmtree(home, ignore_errors=True)
    os.makedirs(os.path.join(home, "config"))
    cover.COLORS = COLORS
    # (A page that asks for a size each time it is loaded would have it again after another workspace.)
    make(home, {n: COLORS[n] for n in ("green", "blue")}, FIELD.replace(RESIZE, ""), cover.SIDE)
    before, shown = unsigned("1"), full_windows(True)
    if a.native:
        os.environ["BAE_NATIVE_FLOATING"] = "1"
    try:
        bae = Bae(os.path.abspath(a.exe), out, home=home, log="bae_shell::shell=debug,info")
        until(bae.endpoint, 90, "endpoint")
        bae.prepared()
        bae.front()
        U.ShowWindow(bae.window, 9)
        w, h = U.GetSystemMetrics(0), U.GetSystemMetrics(1)
        U.MoveWindow(bae.window, -8, -8, int(w * 0.72), int(h * 0.72), True)
        time.sleep(2)
        click(*bae.at_points(HOME_NEW_PROJECT))
        time.sleep(5)
        mouse = Mouse(bae, "")
        mouse.script(COMP)
        for page, place in (("blue", (0.92, 0.55)), ("green", (0.08, 0.3))):
            mouse.menu("Window", "Extensions", f"Cover {page}")
            assert until(lambda p=page: cover.Screen().of(p)[1] > 1000, 60, None), f"the {page} page is not there"
            dock(mouse, bae, page, place)
        still(3)
        if re.search(a.only, "window"):
            window, first = edges(bae.window), pages()[0]
            corner = (window[2] - 3, window[3] - 3)

            def with_window(at):
                # The blue one is at the right edge; the panels share what there is, so only what
                # touches an edge is known beforehand.
                # (Without a graphics card the window can be seconds behind the mouse.)
                there = (window[2] + at[0] - corner[0], window[3] + at[1] - corner[1])
                until(lambda: close(edges(bae.window)[2:], there, 12), 15, None)
                time.sleep(1.5)
                now = edges(bae.window)
                if not close(now[2:], (window[2] + at[0] - corner[0], window[3] + at[1] - corner[1]), 12):
                    results.add(False, f"the window does not follow the mouse: {window}, {now}")
                blue = first["blue"]
                return {"blue": None if not blue else (pages()[0]["blue"] or blue)[:2] + (now[2] - (window[2] - blue[2]),) + (pages()[0]["blue"] or blue)[3:]}

            stops = [(corner[0] + dx, corner[1] + dy) for dx, dy in ((120, 60), (330, 160), (-140, -60), (260, 120))]
            drag(results, mouse, bae, "the corner of the window", corner, stops, with_window)
        if re.search(a.only, "line"):
            line = next((r for r in mouse.rects("^Resize Panels .*Cover green|^Resize Panels .*Cover blue") if r[3] - r[1] > r[2] - r[0]), None)
            if line:
                at, first = ((line[0] + line[2]) / 2, (line[1] + line[3]) / 2), pages()[0]
                beside = min(("green", "blue"), key=lambda n: min(abs(first[n][0] - at[0]), abs(first[n][2] - at[0])))
                side = 2 if abs(first[beside][2] - at[0]) < abs(first[beside][0] - at[0]) else 0

                def with_line(to):
                    box = list(first[beside])
                    box[side] = round(box[side] + to[0] - at[0])
                    return {beside: tuple(box)}

                away = 1 if side == 2 else -1
                drag(results, mouse, bae, "the line between two panels", at, [(at[0] + away * dx, at[1]) for dx in (40, 90, 20)], with_line)
            else:
                results.skipped("no line beside a page")
        if re.search(a.only, "floating"):
            mouse.hand.click(tab(mouse, "blue"), button="right")
            still()
            mouse.hand.click(mouse.middle("^Undock Panel$"))
            still(3)
            first = pages()[0]["blue"]
            corner = (first[2] + (3 if a.native else 1), first[3] + (3 if a.native else 1))
            for window in own_windows(bae) if a.native else ():
                box = edges(window)
                corner = (box[2] - 3, box[3] - 3)

            def with_panel(to):
                return {"blue": (first[0], first[1], round(first[2] + to[0] - corner[0]), round(first[3] + to[1] - corner[1]))}

            drag(results, mouse, bae, "the corner of a floating panel", corner, [(corner[0] + d, corner[1] + d * 0.6) for d in (80, 170, 40)], with_panel)
        if re.search(a.only, "maximized"):
            U.ShowWindow(bae.window, 3)
            still(3, 25)
            large, _ = pages()
            U.ShowWindow(bae.window, 9)
            still(3, 25)
            results.add(all(large.values()) and all(pages()[0].values()), f"maximized and restored, both pages are there: {large}")
        if re.search(a.only, "workspace"):
            was = pages()[0]
            mouse.menu("Window", "Workspace", "Review")
            still(3, 25)
            other, picture = pages()
            picture.save(os.path.join(bae.out, "another-workspace.png"))
            mouse.menu("Window", "Workspace", "Default")
            still(3, 25)
            back, picture = pages()
            picture.save(os.path.join(bae.out, "workspace-again.png"))
            # (Where there is no tab, there is no page either.)
            tabs = {n: bool(mouse.rects(f"^Cover {n}$")) for n in ("green", "blue")}
            good = all(close(back[n], was[n], 2) if there else not back[n] for n, there in tabs.items())
            results.add(good and any(tabs.values()), f"another workspace and back: {was}, {other}, {back}")
    finally:
        unsigned(before)
        full_windows(shown)
    with open(bae.log.name, encoding="utf-8", errors="replace") as log:
        took = re.findall(r"pages go with the frame.*?pages=(\d+).*?waited=([\d.]+)(µs|ms|s).*?moved=([\d.]+)(µs|ms|s)", log.read())
    unit = {"µs": 0.001, "ms": 1, "s": 1000}
    for name, at in (("waited for the picture", 1), ("moved the pages", 3)):
        ms = sorted(float(t[at]) * unit[t[at + 1]] for t in took)
        if ms:
            print(f"NOTE {name}: {len(ms)} frames, median {statistics.median(ms):.2f} ms, most {ms[-1]:.2f} ms", flush=True)
    results.end(bae)


if __name__ == "__main__":
    main()
