#!/usr/bin/python3
# Prints every global shortcut of the running session: component, action, active keys, default keys, name.
import json, gi
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
def call(method, args=None):
    return bus.call_sync("org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel", method, args, None, 0, 10000, None).unpack()
SPECIAL = {0x01000000:"Esc",0x01000001:"Tab",0x01000002:"Backtab",0x01000003:"Backspace",0x01000004:"Return",0x01000005:"Enter",0x01000006:"Ins",0x01000007:"Del",0x01000008:"Pause",0x01000009:"Print",
 0x01000010:"Home",0x01000011:"End",0x01000012:"Left",0x01000013:"Up",0x01000014:"Right",0x01000015:"Down",0x01000016:"PgUp",0x01000017:"PgDown",0x01000020:"Shift",0x01000021:"Ctrl",0x01000022:"Meta",0x01000023:"Alt",0x20:"Space"}
for i in range(35): SPECIAL[0x01000030+i] = f"F{i+1}"
def name(code):
    if not code: return ""
    mods = [n for b, n in ((0x10000000,"Meta"),(0x04000000,"Ctrl"),(0x08000000,"Alt"),(0x02000000,"Shift"),(0x20000000,"Num")) if code & b]
    key = code & 0x01ffffff
    text = SPECIAL.get(key) or (chr(key) if 0x20 < key < 0x110000 and key < 0x01000000 else hex(key))
    return "+".join(mods + [text])
def keys(value):
    return [", ".join(name(k) for k in seq[0] if k) if isinstance(seq, tuple) else name(seq) for seq in value]
rows = []
for comp in call("allMainComponents")[0]:
    for action in call("allActionsForComponent", GLib.Variant("(as)", (comp,)))[0]:
        now = [k for k in keys(call("shortcutKeys", GLib.Variant("(as)", (action,)))[0]) if k]
        std = [k for k in keys(call("defaultShortcutKeys", GLib.Variant("(as)", (action,)))[0]) if k]
        rows.append({"component": action[0], "action": action[1], "of": action[2], "name": action[3], "keys": now, "default": std})
print(json.dumps(rows, indent=0, ensure_ascii=False))
