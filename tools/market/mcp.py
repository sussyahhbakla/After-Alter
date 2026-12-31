"""A small client of `bae mcp`: what BAE offers agents, asked from Python."""
import json
import os
import subprocess


class Mcp:
    def __init__(self, bae, home, *options):
        env = dict(os.environ, BAE_HOME=str(home))
        self.process = subprocess.Popen(
            [bae, "mcp", *options], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, env=env, text=True, encoding="utf-8")
        self.number = 0
        self.call("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                 "clientInfo": {"name": "market", "version": "1"}})
        self._send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def _send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def call(self, method, params):
        self.number += 1
        self._send({"jsonrpc": "2.0", "id": self.number, "method": method, "params": params})
        while line := self.process.stdout.readline():
            answer = json.loads(line)
            if answer.get("id") == self.number:
                if "error" in answer:
                    raise RuntimeError(answer["error"])
                return answer["result"]
        raise RuntimeError("BAE ended")

    def tool(self, name, **arguments):
        answer = self.call("tools/call", {"name": name, "arguments": arguments})
        if answer.get("isError"):
            raise RuntimeError(f"{name}: {' '.join(c.get('text', '') for c in answer['content'])[:800]}")
        return answer

    def text(self, name, **arguments):
        parts = self.tool(name, **arguments)["content"]
        return "\n".join(c["text"] for c in parts if c["type"] == "text")

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(30)
        except subprocess.TimeoutExpired:
            self.process.kill()


def first(value, *keys):
    """The first value with one of these keys, however deep."""
    if isinstance(value, dict):
        for key in keys:
            if key in value:
                return value[key]
        value = list(value.values())
    if isinstance(value, list):
        for part in value:
            found = first(part, *keys)
            if found is not None:
                return found
    return None


def read_json(text):
    return json.loads(text[text.index("{"):]) if "{" in text else {}
