"""BAE's own effects and presets, used without being installed, in its real window and in Chinese (Windows).

    python tools/windows/market_built_in.py path/to/bae.exe out_folder [project]

First a new user: the effects are in the menu and are found, a card of the market says where one is and leads there, puts
it onto a layer; switched off it stays off. Then, with BAE_BEFORE=path/to/older/bae.exe, somebody who comes from that one:
what they had installed is there once, what they switched off stays off, the rest is new, and an old project draws the
same picture. Takes the keyboard and the pointer: only for a computer nobody uses.
"""

import glob
import json
import os
import re
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import Bae, Results, U, until, write  # noqa: E402
from plugin_market import Market, red  # noqa: E402
from presets import ask  # noqa: E402
from use_mouse import RIGHT, press  # noqa: E402

SETTINGS = {"previews.cache_frames_when_idle": False, "startup_repair.enable_home_screen": False}
COMP = 'var c = app.project.items.addComp("C", 640, 360, 1, 4, 25); c.layers.addSolid([1, 0, 0], "Red", 640, 360, 1); c.openInViewer(); c.layer(1).selected = true; 1'
EFFECTS = """var c = null, s = []; for (var i = 1; i <= app.project.numItems; i++) if (app.project.item(i).name == "C") c = app.project.item(i);
var f = c.layer("Red").property("Effects"); for (var i = 1; i <= f.numProperties; i++) s.push(f.property(i).name); s.join()"""
# (With its letter on Windows.)
EFFECT = r"效果(\(T\))?"
OURS = ("动态网格", "半调网点", "双色调", "像素抖动", "显像管屏幕", "棱镜色散", "流动渐变", "漏光", "素描排线", "蜂窝马赛克")


class Chinese(Market):
    def ready_for(self, comp=True):
        until(self.bae.endpoint, 60, "endpoint")
        self.bae.prepared()
        self.bae.front()
        if comp:
            self.script(COMP)
        self.settle()
        return self

    def effects(self):
        """What is on the layer."""
        return ask(self, EFFECTS)

    def field(self):
        """Where Effects & Presets is searched."""
        header = self.rect("^效果和预设$", RIGHT)
        if not self.rects("动画预设|^3D 通道|^风格化|^在插件市场里找更多", RIGHT):
            self.hand.click((header[0] + 60, (header[1] + header[3]) / 2))
            self.settle()
            header = self.rect("^效果和预设$", RIGHT)
        return header[0] + 60, header[3] + 14

    def listed(self):
        """What Effects & Presets lists now."""
        below = self.field()[1] + 8
        return [n[0] for n in self.panels.read() if n[1] >= RIGHT[0] and n[2] > below]

    def finds(self, word, name):
        at = self.field()
        self.hand.click(at)
        press("Ctrl+A")
        press("Delete")
        write(word)
        self.settle()
        found = self.listed()
        return any(re.search(name, n) for n in found), found[:12]

    def open_market(self, word=None):
        if not self.rects("^全部插件$"):
            self.menu("窗口", "插件市场")
            until(lambda: self.rects("^全部插件$"), 30, "market")
            self.settle()
        if word is not None:
            self.hand.click(self.middle("^全部插件$"))
            button = self.rect("^从文件安装")
            self.hand.click((self.rect("^全部插件$")[2] + 120, (button[1] + button[3]) / 2))
            press("Ctrl+A")
            press("Delete")
            write(word)
            self.settle()

    def close_market(self):
        for window in self.floating():
            U.PostMessageW(window, 0x0010, 0, 0)
        if self.rects("^全部插件$") and not self.floating():
            self.hand.click(self.middle("^插件市场.*关闭$|^插件市场.*Close$"))
        until(lambda: not self.rects("^全部插件$"), 20, None)
        self.bae.front()
        self.settle()


def settings(bae):
    found = glob.glob(os.path.join(bae.home, "**", "plugins.json"), recursive=True)
    return json.load(open(found[0], encoding="utf-8")).get("data", {}) if found else {}


def again(bae, exe, out, comp=True):
    """The same user starts BAE once more."""
    bae.process.kill()
    bae.process.wait(30)
    new = Bae(exe, out, SETTINGS, home=bae.home)
    new.shots = bae.shots
    return new, Chinese(new, os.path.join(out, "picture.png")).ready_for(comp)


def drawn(exe, home, project, to):
    """What `bae render` makes of the project's composition."""
    done = subprocess.run([exe, "render", project, "--comp", "C", "-o", to], env={**os.environ, "BAE_HOME": home}, capture_output=True, text=True,
                          encoding="utf-8", errors="replace")
    assert done.returncode == 0, done.stderr[-600:]
    with open(to, "rb") as file:
        return file.read()


def new_user(exe, out, results):
    bae = Bae(exe, out, SETTINGS)
    d = Chinese(bae, os.path.join(out, "picture.png")).ready_for()
    try:
        for name in OURS:
            good, found = d.finds(name, f"^{name}$")
            results.add(good, f"nothing was installed, and {name} is found: {found}")
        for word, name in (("半调", "^半调网点$"), ("halftone", "^半调网点$"), ("升起", "升起"), ("rise in", "^升起进入$"), ("入场和出场", "^入场和出场$")):
            good, found = d.finds(word, name)
            results.add(good, f"“{word}” finds it: {found}")
        bae.shot("found")
        files = glob.glob(os.path.join(bae.home, "**", "org.bae.*"), recursive=True)
        results.add(not files, f"nothing was written for the user: {files[:3]}")

        plain = until(lambda: red(d), 60, None) or 0
        d.menu(EFFECT, "风格化", "半调网点")
        until(lambda: red(d) < plain / 10, 60, None)
        d.settle()
        bae.shot("from the menu")
        results.add(bool(re.search("半调网点|Halftone", d.effects())) and red(d) < plain / 10, f"it is in the menu, and draws: red {plain} to {red(d)}, {d.effects()}")

        d.finds("no such thing", "x")
        d.hand.click(d.middle("^在插件市场里找更多", RIGHT))
        until(lambda: d.rects("^全部插件$"), 30, "market")
        d.settle()
        bae.shot("the word came along")
        results.add(not d.rects("^安装 "), "the market looks for the same word")
        d.open_market("")
        bae.shot("market")
        offered = {n for n in d.names("^安装 (?!.*GitHub)")}
        results.add(len(offered) == 6, f"only scripts and the template are to be installed: {sorted(offered)}")
        d.open_market("半调")
        bae.shot("card")
        results.add(bool(d.rects("^效果 > 风格化$")) and not d.rects("^安装 半调网点$"), "the card says where it is")
        before = d.effects()
        d.push("^加到图层 半调网点$")
        added = until(lambda: d.effects() != before, 30, None)
        results.add(bool(added), f"its button puts it onto the selected layer: {before} to {d.effects()}")
        d.push("^效果 > 风格化$")
        d.settle()
        bae.shot("it leads there")
        results.add(any(n == "半调网点" for n in d.listed()), f"the line leads to it: {d.listed()[:8]}")

        d.hand.click(d.middle("^已安装$"))
        d.settle()
        bae.shot("installed")
        d.push("^启用 半调网点$")
        off = until(lambda: "org.bae.halftone" in settings(bae).get("disabled", []), 30, None)
        results.add(bool(off) and not d.names("^卸载.* 半调网点$"), "it can be switched off, and not removed")
        d.close_market()
        good, found = d.finds("半调网点", "^半调网点$")
        results.add(not good, f"it is gone from the list: {found}")
        bae, d = again(bae, exe, out)
        good, found = d.finds("半调网点", "^半调网点$")
        results.add(not good, f"started again it stays off: {found}")
        d.open_market("半调")
        bae.shot("switched off")
        d.push("^启用 半调网点$")
        until(lambda: "org.bae.halftone" not in settings(bae).get("disabled", []), 30, None)
        d.close_market()
        good, found = d.finds("半调网点", "^半调网点$")
        results.add(good, f"and is there again when it is wanted: {found}")

        # A script tool: it is found among the effects, and whoever types goes on typing.
        d.open_market("错开图层")
        d.push("^安装 错开图层$")
        until(lambda: d.rects("^同意并安装$"), 30, "question")
        d.push("^同意并安装$")
        until(lambda: glob.glob(os.path.join(bae.home, "**", "org.bae.stagger", "*", "bae-plugin.toml"), recursive=True), 60, "错开图层")
        d.close_market()
        for first, more in (("错开", "一二三"), ("Sta", "ying"), ("R", "ise In")):
            good, found = d.finds(first, "^脚本，在 动画 > 脚本工具")
            bae.shot(f"typed {first}")
            if first != "R":
                # (That finds so much that the script is below what is to be seen.)
                results.add(good, f"“{first}” finds the script, and says where it is: {found}")
            write(more)
            d.settle()
            time.sleep(4)
            listed = d.listed()
            still = len(listed) > 14 or any(n.startswith("脚本，在") for n in listed)
            bae.shot(f"typed {first}{more}")
            results.add(not still, f"“{more}” typed after it goes into the field, too: {len(listed)}: {listed[:8]}")
        return bae
    except BaseException:
        bae.shot("stopped")
        bae.process.kill()
        raise


def from_before(old, exe, out, results):
    out = os.path.join(out, "from before")
    os.makedirs(out, exist_ok=True)
    bae = Bae(old, out, SETTINGS)
    d = Chinese(bae, os.path.join(out, "picture.png")).ready_for()
    try:
        for name, plugin in (("半调网点", "org.bae.halftone"), ("显像管屏幕", "org.bae.crt-screen")):
            d.open_market(name)
            d.hand.click(d.middle(f"^安装 {name}$"))
            there = until(lambda p=plugin: glob.glob(os.path.join(bae.home, "**", p, "*", "bae-plugin.toml"), recursive=True), 60, None)
            results.add(bool(there), f"before: {name} is installed")
        # One is removed again: 0.2.7 writes down nothing of that.
        d.open_market("像素抖动")
        d.hand.click(d.middle("^安装 像素抖动$"))
        there = lambda: glob.glob(os.path.join(bae.home, "**", "org.bae.pixel-dither", "*", "bae-plugin.toml"), recursive=True)  # noqa: E731
        until(there, 60, "像素抖动")
        d.hand.click(d.middle("^已安装$"))
        d.settle()
        d.push("^卸载\\.\\.\\. 像素抖动$")
        d.push("^卸载 像素抖动$")
        results.add(bool(until(lambda: not there(), 30, None)), "before: 像素抖动 is removed again")
        d.push("^启用 显像管屏幕$")
        until(lambda: "org.bae.crt-screen" in settings(bae).get("disabled", []), 30, None)
        d.close_market()
        d.menu(EFFECT, "风格化", "半调网点")
        results.add(bool(until(lambda: re.search("半调网点|Halftone", d.effects()), 30, None)), "before: 半调网点 is on the layer")
        film = os.path.join(out, "before.bae").replace("\\", "/")
        d.script(f'app.project.save(new File("{film}")); 1')
        until(lambda: os.path.isfile(film), 30, "project")
        bae.shot("before")

        # (Without a composition: the old project is opened, and there is nothing to save.)
        bae, d = again(bae, exe, out, comp=False)
        good, found = d.finds("半调网点", "^半调网点$")
        results.add(good and found.count("半调网点") == 1, f"what was installed is there, once: {found}")
        good, found = d.finds("显像管屏幕", "^显像管屏幕$")
        results.add(not good, f"what was switched off stays off: {found}")
        good, found = d.finds("蜂窝马赛克", "^蜂窝马赛克$")
        results.add(good, f"what was never installed is there now: {found}")
        good, found = d.finds("像素抖动", "^像素抖动$")
        results.add(good and found.count("像素抖动") == 1, f"what was removed is there again, once: {found}")
        bae.shot("found after the update")
        bae.process.kill()
        before, after = (drawn(e, bae.home, film, os.path.join(out, n)) for e, n in ((old, "before.png"), (exe, "after.png")))
        results.add(before == after, "the old project draws the same picture in both, to the byte")
    except BaseException:
        bae.shot("stopped")
        bae.process.kill()
        raise


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    exe, out = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
    os.environ["BAE_LANG"] = "zh"
    results = Results()
    old = os.environ.get("BAE_BEFORE")
    if old:
        from_before(old, exe, out, results)
    else:
        results.skipped("BAE_BEFORE names no older BAE to come from")
    results.end(new_user(exe, out, results))


if __name__ == "__main__":
    main()
