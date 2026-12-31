#!/usr/bin/env python3
"""Draws a picture without and with an effect that is installed in BAE. No window is opened.

    python3 look.py <bae> <plug-in ID>/<effect ID> <folder> [frame]

Writes before.png and after.png, 640 x 360, into the folder. Look at both. after.png can be the
cover, if it shows well what the effect does. Needs Python 3 and a graphics card, nothing else.
"""
import base64
import json
import os
import subprocess
import sys

SCENE = """
var c = app.project.items.addComp("Look", 640, 360, 1, 4, 25);
function box(color, w, h, x, y) {
  var s = c.layers.addSolid(color, "Box", w, h, 1);
  s.property("Position").setValue([x, y]);
  return s;
}
var sky = box([0.2, 0.3, 0.5], 640, 360, 320, 180);
box([0.95, 0.35, 0.3], 150, 150, 130, 150);
box([0.98, 0.75, 0.25], 110, 110, 510, 130);
box([0.15, 0.6, 0.5], 640, 70, 320, 325);
var t = c.layers.addText("BAE"), p = t.property("Source Text"), d = p.value;
d.fontSize = 120; d.fillColor = [1, 1, 1]; p.setValue(d);
t.property("Position").setValue([205, 230]);
var all = box([1, 1, 1], 640, 360, 320, 180);
all.adjustmentLayer = true;
[c, sky, all]
"""


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    bae, effect, folder = sys.argv[1:4]
    frame = int(sys.argv[4]) if len(sys.argv) > 4 else 10
    os.makedirs(folder, exist_ok=True)
    process = subprocess.Popen([bae, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
    number = 0

    def send(message):
        process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        process.stdin.flush()

    def call(method, params):
        nonlocal number
        number += 1
        send({"id": number, "method": method, "params": params})
        for line in process.stdout:
            answer = json.loads(line)
            if answer.get("id") == number:
                if "error" in answer:
                    sys.exit(f"BAE says: {answer['error']}")
                return answer["result"]
        sys.exit("BAE ended")

    def tool(name, **arguments):
        answer = call("tools/call", {"name": name, "arguments": arguments})
        text = " ".join(part.get("text", "") for part in answer["content"])
        if answer.get("isError"):
            sys.exit(f"BAE says: {text}")
        return answer, text

    def draw(comp, name):
        answer, _ = tool("render_frame", comp=comp, frame=frame, scale=1)
        picture = next(part["data"] for part in answer["content"] if part["type"] == "image")
        picture = base64.b64decode(picture)
        with open(os.path.join(folder, name), "wb") as file:
            file.write(picture)
        return picture

    call("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                        "clientInfo": {"name": "look", "version": "1"}})
    send({"method": "notifications/initialized"})
    _, text = tool("script_run", source=SCENE)
    comp, sky, everything = json.loads(text[text.index("{"):])["output"]["result"]
    comp = comp["item"]
    tool("effect_apply", layers=[sky["layer"]], match_name="ADBE Ramp")
    before = draw(comp, "before.png")
    tool("effect_apply", layers=[everything["layer"]], match_name=effect)
    after = draw(comp, "after.png")
    process.kill()
    print("The two pictures are the same: with its default values the effect changes nothing."
          if before == after else f"Look at {os.path.join(folder, 'before.png')} and after.png.")


if __name__ == "__main__":
    main()
