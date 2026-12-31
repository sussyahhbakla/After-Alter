"""How the keys go that open the console beside the pointer, in BAE's window (Windows).

    python tools/windows/quick_apply_keys.py path/to/bae.exe out_folder project.aep [part ...]

BAE in Chinese: Ctrl+Space with the focus in each of the panels and in a text field, with no layer
selected, pressed again (which closes it), held down, and typed on at once; the arrows; and all the same with
Microsoft's Pinyin, where Ctrl+Space is also the input method's: who gets it, and whether Chinese is
still on afterwards. What the console does with what is typed: quick_apply.py.
See bae_window.py: only for a computer nobody uses. Prints a RESULT line for each case and ends with 1
where one is not as it should be. Screenshots go to the folder.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bae_window import CTRL, ENTER, ESC, U, click, has_pinyin, ime_state, key, press, until, use_chinese  # noqa: E402
from quick_apply import CIRCLES, DOWN, NAME, SHIFT, SPACE, Quick, both, letters  # noqa: E402

UP, A, BACK = 0x26, ord("A"), 0x08
KEYS = (CTRL, SPACE)
NO_LAYER = "没有选中图层。"
BLURS = {"双向模糊": "ADBE Bilateral", "通道模糊": "ADBE Channel Blur", "复合模糊": "ADBE Compound Blur", "定向模糊": "ADBE Motion Blur"}


class Keys(Quick):
    def tab(self, panel):
        """The place of `panel`'s name in its tab: a click there gives it the keys and changes nothing else."""
        def there():
            for name, left, top, _, bottom in self.panels.read():
                if panel in name and name.endswith("面板菜单"):
                    return left - 12, (top + bottom) / 2
            return None

        found = there()
        if not found and panel == "效果和预设":
            # (It is not in the workspace that comes first.)
            press(CTRL, ord("5"))
        found = found or until(there, 20, None)
        if not found:
            print("panels:", [n for n in self.shown() if n.endswith("面板菜单")])
        return found

    def field(self):
        """The search of the panel "效果和预设"."""
        x, y = self.tab("效果和预设") or (0, 0)
        fields = [n for n in self.panels.read() if n[0].startswith("搜索") and n[2] > y]
        print("fields:", fields)
        near = min(fields, key=lambda n: abs((n[1] + n[3]) / 2 - x) + n[2] - y, default=None)
        return near and ((near[1] + near[3]) / 2, (near[2] + near[4]) / 2)

    def rows(self):
        """What the console lists, from the top."""
        seen = self.panels.read()
        box = next((n for n in seen if n[0] == NAME), None)
        if not box:
            return []
        # (The rows begin at the edge of the console, 54 points before the field.)
        edge = box[1] - 54 * self.bae.scale()
        inside = [n for n in seen if n[2] >= box[4] and abs(n[1] - edge) < 4]
        # (" · " is in what the tabs of the panels behind it are called.)
        return [n[0] for n in sorted(inside, key=lambda n: n[2]) if " · " not in n[0]]

    def switch(self):
        """Preferences > Previews > Built-in Replacements > Built-in Quick Search: clicks it, and OK."""
        # (A menu's items have names, too, and no place while it is closed.)
        exactly = lambda name: [n for n in self.panels.read() if n[0] == name and n[1] > 0 and n[3] - n[1] > 20]
        self.focus()
        press(CTRL, 0x12, 0xBA)  # Ctrl+Alt+;
        first = until(lambda: exactly("确定") and exactly("启动和修复"), 40, None)
        # The list of pages: those that begin where the first does.
        page = first and [n for n in exactly("预览") if abs(n[1] - first[0][1]) < 4]
        if not page:
            self.bae.shot("no_preferences")
            press(ESC)
            return False
        _, left, top, right, bottom = page[0]
        click((left + right) / 2, (top + bottom) / 2)
        time.sleep(1)
        ok = exactly("确定")[0]
        for _ in range(20):
            there = exactly("内置快速搜索")
            # (It is the last group of a long page.)
            if there and there[0][4] < ok[2]:
                break
            U.SetCursorPos(int(right + 200), int(top))
            U.mouse_event(0x0800, 0, 0, -360 & 0xFFFFFFFF, 0)
            time.sleep(1)
        self.bae.shot("replacements")
        if not there:
            print("shown:", self.shown()[:200])
            press(ESC)
            return False
        click(there[0][1] + 8, (there[0][2] + there[0][4]) / 2)
        time.sleep(1)
        self.bae.shot("switched")
        click((ok[1] + ok[3]) / 2, (ok[2] + ok[4]) / 2)
        return bool(until(lambda: not exactly("内置快速搜索"), 20, None))

    def on_number(self, n, name):
        """Puts what `name` finds on the number key `n`, in the console's settings."""
        self.select(CIRCLES)
        self.open(*KEYS)
        self.click_on("设置")
        time.sleep(2)
        self.click_on(f"数字键 {n}")
        letters(name)
        time.sleep(2)
        # (The first is the input method's where it is on.)
        for _ in range(3):
            press(ENTER)
            time.sleep(1.5)
        press(ESC)
        self.closed()

    def nothing_left(self, before, what):
        """The console is gone and the layers are as `before`."""
        gone, now = self.closed(), self.layers()
        self.results.add(gone and now == before, f"{what} | closed: {gone} | the layers are as before: {now == before}")


def panels(quick):
    """From each panel; and in a text field, whose keys they are."""
    for panel in ("合成", "时间轴", "项目", "效果和预设"):
        at = quick.tab(panel)
        if not at:
            quick.results.add(False, f"focus in {panel} | no such panel")
            continue
        quick.used(f"focus in {panel}", CIRCLES, lambda: letters("gsmh"), (ENTER,), both, "高斯模糊", KEYS, lambda: click(*at))
    field = quick.field()
    if not field:
        return quick.results.add(False, "text field | none is there")
    before = quick.layers()
    click(*field)
    letters("blur")
    time.sleep(1)
    press(*KEYS)
    time.sleep(5)
    opened = NAME in quick.shown()
    quick.bae.shot("text_field")
    quick.results.add(not opened, f"text field | it keeps Ctrl+Space, the console opens: {opened}")
    if opened:
        press(ESC)
        quick.closed()
        click(*field)
    # (While it has the keys: elsewhere these take all layers away.)
    press(CTRL, A)
    press(BACK)
    time.sleep(1)
    quick.focus()
    # (A click there takes the layers out of the selection.)
    quick.select(CIRCLES)
    quick.results.add(quick.open(*KEYS), "text field | from the timeline it opens again")
    press(ESC)
    quick.nothing_left(before, "text field")


def no_layer(quick):
    quick.select("false")
    before = quick.layers()
    press(*KEYS)
    said = until(lambda: NO_LAYER in quick.shown(), 40, None)
    # (What is on the first number does not go on a new layer, either.)
    press(ord("1"))
    letters("gsmh")
    press(ENTER)
    time.sleep(3)
    stays = NO_LAYER in quick.shown()
    quick.bae.shot("no_layer")
    press(ESC)
    gone = until(lambda: NO_LAYER not in quick.shown(), 40, None)
    same = quick.layers() == before
    quick.results.add(bool(said and stays and gone and same),
                      f"no layer | it says so: {bool(said)} | stays with letters and Enter: {stays} | Esc closes it: {bool(gone)} | the layers are as before: {same}")


def arrows(quick):
    quick.select(CIRCLES)
    before = quick.layers()
    quick.open(*KEYS)
    letters("mohu")
    rows = until(lambda: len(quick.rows()) > 3 and quick.rows(), 40, None) or []
    for step in (DOWN, DOWN, DOWN, UP):
        press(step)
    time.sleep(2)
    quick.bae.shot("arrows")
    press(ENTER)
    after = quick.became(lambda now: now != before)
    got = next(effects for name, _, effects in after if name == "圆 1")
    want = [BLURS.get(rows[2])] if len(rows) > 2 else None
    back = quick.closed() and quick.undone(before)
    quick.results.add(got == want and back, f"arrows | three down, one up of {rows[:5]}: {got} | one undo takes it back: {back}")


def fast(quick):
    """No waiting between the keys: a frame can come after several of them."""
    # Once more closes it, and again opens it, with nothing of the keys in the field.
    quick.select(CIRCLES)
    before = quick.layers()
    first = quick.open(*KEYS)
    press(*KEYS)
    second = quick.closed()
    third = quick.open(*KEYS)
    letters("gsmh")
    time.sleep(2)
    found = "高斯模糊" in quick.rows()
    quick.bae.shot("again")
    press(ESC)
    quick.results.add(first and second and third and found, f"again and again | opens: {first} | closes: {second} | opens: {third} | nothing of it is in the field: {found}")
    quick.nothing_left(before, "again and again")
    for _ in range(6):
        press(*KEYS)
    time.sleep(2)
    press(ESC)
    quick.nothing_left(before, "six times without a pause")
    # Held down, as Windows repeats it.
    key(CTRL)
    for _ in range(20):
        key(SPACE)
        time.sleep(0.03)
    key(SPACE, True)
    key(CTRL, True)
    there = until(lambda: NAME in quick.shown(), 40, None)
    press(ESC)
    quick.results.add(bool(there), f"held down | open: {bool(there)}")
    quick.nothing_left(before, "held down")
    # Opened and closed.
    for _ in range(10):
        press(*KEYS)
        time.sleep(0.1)
        press(ESC)
        time.sleep(0.1)
    time.sleep(2)
    quick.nothing_left(before, "ten times open and closed")
    # Typed on at once, as somebody does who knows what comes.
    for pause in (0.3, 0.1, 0.0):
        press(*KEYS)
        time.sleep(pause)
        letters("gsmh")
        press(ENTER)
        after = quick.became(both, 20)
        gone = quick.closed()
        quick.bae.shot(f"at_once_{pause:.1f}")
        if not gone:
            press(ESC)
            quick.closed()
        back = after == before or quick.undone(before)
        quick.results.add(both(after) and gone and back, f"typed on after {pause} s | layers: {after} | one undo takes it back: {back}")


def switch(quick):
    """Off it leaves its keys to others at once, without a new start, and has them again when it is on."""
    quick.select(CIRCLES)
    before = quick.layers()
    done = quick.switch()
    quick.focus()
    quick.select(CIRCLES)
    press(*KEYS)
    time.sleep(5)
    opened = NAME in quick.shown()
    press(ESC)
    quick.results.add(done and not opened, f"switched off: {done} | Ctrl+Space opens it: {opened}")
    quick.results.add(quick.open() and True, "switched off | Ctrl+Enter still opens After Effects' own Quick Apply")
    press(ESC)
    quick.closed()
    done = quick.switch()
    quick.focus()
    quick.select(CIRCLES)
    opened = quick.open(*KEYS)
    press(ESC)
    quick.results.add(done and opened, f"switched on again: {done} | Ctrl+Space opens it: {opened}")
    quick.nothing_left(before, "switched")


def pinyin(quick):
    """Ctrl+Space turns the Chinese input method off and on where something is typed. In the panels it
    opens the console all the same, and what is typed there is Chinese or letters as it was."""
    window, results = quick.bae.window, quick.results
    if not has_pinyin() or not use_chinese(window):
        return results.skipped("Chinese input method | not on this computer")
    states = {}
    for turn in ("as it is", "after Shift"):
        states[turn] = []
        for panel in ("时间轴", "效果和预设", "项目"):
            quick.select(CIRCLES)
            click(*(quick.tab(panel) or (0, 0)))
            before = ime_state(window)
            opened = quick.open(*KEYS)
            time.sleep(1)
            states[turn].append(ime_state(window))
            press(ESC)
            closed = quick.closed()
            after = ime_state(window)
            fine = opened and closed and before == after
            results.add(fine, f"pinyin, {turn}, focus in {panel} | opens: {opened} | (open, Chinese) {before} > {states[turn][-1]} > {after}")
        same = len(set(states[turn])) == 1
        results.add(same, f"pinyin, {turn} | the field is as it was each time: {states[turn]}")
        # (Shift changes between Chinese and letters in a field.)
        quick.open(*KEYS)
        press(SHIFT)
        time.sleep(1)
        press(ESC)
        quick.closed()
    results.add(states["as it is"] != states["after Shift"], "pinyin | Shift in the field changed it, and it stayed so")

    # In the field it is the input method's, as in any field.
    quick.open(*KEYS)
    first = ime_state(window)
    press(*KEYS)
    time.sleep(1)
    second = ime_state(window)
    press(*KEYS)
    time.sleep(1)
    third = ime_state(window)
    still = NAME in quick.shown()
    press(ESC)
    quick.closed()
    results.add(still, f"pinyin | pressed again while it is open: {first} > {second} > {third} | still open: {still}")

    # A number comes from the input method as well.
    quick.on_number(1, "gsmh")
    quick.used("pinyin_number", CIRCLES, lambda: None, (ord("1"),), both, None, KEYS)

    # Composing: the letters are looked for as they come; the first Enter is the input method's.
    def composed():
        letters("gsmh")
        time.sleep(2)
        quick.bae.shot("pinyin_composing")
        press(ENTER)

    def characters():
        letters("gaosimohu")
        time.sleep(1)
        press(SPACE)

    quick.used("pinyin_letters", CIRCLES, composed, (ENTER,), both, "高斯模糊", KEYS)
    # (The older of the two is first with the whole name, as in FX Console.)
    old = lambda layers: all(e == ["ADBE Gaussian Blur"] for n, _, e in layers if n.startswith("圆"))
    quick.used("pinyin_characters", CIRCLES, characters, (ENTER,), old, "高斯模糊", KEYS)


def main():
    quick = Keys(sys.argv[1], os.path.abspath(sys.argv[2]))
    wanted = sys.argv[4:]
    for part in (panels, no_layer, arrows, fast, switch, pinyin):
        if wanted and part.__name__ not in wanted:
            continue
        print("--", part.__name__, flush=True)
        try:
            part(quick)
        except Exception as error:  # noqa: BLE001 (what comes after it is looked at all the same)
            quick.bae.shot(part.__name__ + "_error")
            quick.results.add(False, f"{part.__name__} | {error!r}")
            press(ESC)
    quick.results.end(quick.bae)


if __name__ == "__main__":
    main()
