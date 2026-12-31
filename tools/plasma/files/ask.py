#!/usr/bin/python3
"""ask.py js CODE | ask.py TOOL [JSON]: asks the BAE that runs in this session (its own MCP endpoint)."""
import glob, json, os, sys, urllib.request
places = [p for base in ("~/.local/state/bae", "~/.local/share/bae", "~/.config/bae", "~/.cache/bae") for p in glob.glob(os.path.expanduser(base) + "/**/mcp-endpoint.json", recursive=True)]
if not places: sys.exit("no endpoint: no BAE runs")
at = json.load(open(max(places, key=os.path.getmtime))); session = None; n = 0
def ask(method, params):
    global session, n
    n += 1; body = {"jsonrpc": "2.0", "method": method, "params": params}
    if not method.startswith("notifications/"): body["id"] = n
    head = {"Authorization": "Bearer " + at["token"], "Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
    if session: head["Mcp-Session-Id"] = session
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(urllib.request.Request(at["url"], json.dumps(body).encode(), head), timeout=40) as r:
        session = r.headers.get("Mcp-Session-Id") or session; d = r.read()
    return json.loads(d) if d.strip() else None
ask("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "check", "version": "1"}}); ask("notifications/initialized", {})
if sys.argv[1] == "tools":
    for t in ask("tools/list", {})["result"]["tools"]: print(t["name"], "-", t.get("description", "")[:110].replace("\n", " "))
    sys.exit()
name, args = ("script_run", {"source": sys.argv[2]}) if sys.argv[1] == "js" else (sys.argv[1], json.loads(sys.argv[2]) if len(sys.argv) > 2 else {})
r = ask("tools/call", {"name": name, "arguments": args}); print("".join(c.get("text", "") for c in (r.get("result") or r).get("content", [])) or json.dumps(r))
