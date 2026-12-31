"""python3 -m unittest tools/market/test_follow.py: what follow.py does with what GitHub and the checks say."""
import base64
import json
import sys
import tempfile
import unittest
from argparse import Namespace
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check as checks  # noqa: E402
import follow  # noqa: E402
import kinds  # noqa: E402


def version(number, **more):
    return {"version": number, "level": "content", "package": {"url": number}, **more}


def entry(name, *versions, **more):
    return {"id": name, "follow": "someone/glow", "kind": "effect", "license": "MIT", "name": {"en": name},
            "category": "color", "summary": {"en": "words"}, "versions": list(versions), **more}


class Follow(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        self.addCleanup(self.folder.cleanup)
        self.options = Namespace(market=self.root / "market", served=self.root / "served", out=self.root / "new.json",
                                 new=self.root / "new.json", issue=self.root / "issue.md",
                                 results=[self.root / "mac", self.root / "win"])
        self.list("com.a.glow")

    def list(self, name):
        for folder in (self.options.market, self.options.served):
            follow.write_json(folder / "entries" / f"{name}.json", entry(name, version("1.0.0")))

    def look(self, end, note=None):
        """GitHub leads to `end`, and the release has `note` (None: nothing)."""
        def curl(url, *more):
            return end if url.endswith("/latest") else note and json.dumps(note)
        with mock.patch.object(follow, "curl", curl):
            follow.look(self.options)
        found = follow.read(self.options.out, {})
        follow.write_json(self.options.served / "state.json", found["state"])
        return found["new"], found["state"]["com.a.glow"]

    def test_a_new_release_is_found_once(self):
        end = "https://github.com/someone/glow/releases/tag/v1.1.0"
        note = {"id": "com.a.glow", "version": "1.1.0", "package": {"url": "com.a.glow-1.1.0.baeplugin"}}
        new, _ = self.look(end, note)
        self.assertEqual(new[0]["url"],
                         "https://github.com/someone/glow/releases/download/v1.1.0/com.a.glow-1.1.0.baeplugin")
        new, state = self.look(end, {**note, "version": "1.0.0"})
        self.assertEqual((new, state["done"]), ([], "v1.1.0"))

    def test_what_is_wrong_is_tried_three_times(self):
        for end, note, why in (
            (None, None, "不公开"),
            ("https://github.com/someone/glow/releases", None, "Release"),
            ("https://github.com/other/glow/releases/tag/v2", None, "other/glow"),
            ("https://github.com/someone/glow/releases/tag/v3", None, "bae-plugin.json"),
            ("https://github.com/someone/glow/releases/tag/v4", {"id": "com.b"}, "com.b"),
        ):
            new, state = self.look(end, note)
            self.assertEqual(new, [])
            self.assertIn(why, state["why"])
        end = "https://github.com/someone/glow/releases/tag/v5"
        for _ in range(5):
            _, state = self.look(end)
        self.assertEqual(state["failed"], 3)
        follow.write_json(self.options.new, {"new": [], "state": {"com.a.glow": state}})
        follow.write(self.options)
        self.assertIn("`v5`", self.options.issue.read_text("utf-8"))
        # The repository was away and is back: nothing else is wrong with it.
        for _ in range(4):
            _, state = self.look(None)
        self.assertEqual((state["failed"], state["tag"]), (3, None))
        # The next one is another chance.
        _, state = self.look("https://github.com/someone/glow/releases/tag/v6")
        self.assertEqual(state["failed"], 1)

    def results(self, *results):
        one = {"id": "com.a.glow", "tag": "v1.1.0", "version": "1.1.0", "url": "u"}
        follow.write_json(self.options.new, {"new": [one], "state": {"com.a.glow": {"tag": "v1.1.0"}}})
        for folder, more in zip(self.options.results, results):
            if more is not None:
                follow.write_json(folder / "com.a.glow.json", {"id": "com.a.glow", "version": "1.1.0", **more})
        follow.write(self.options)
        served = self.options.served
        return (follow.entries(served)["com.a.glow"], follow.read(served / "waiting.json", None),
                follow.read(served / "state.json", {})["com.a.glow"])

    def test_what_passes_everywhere_is_put_there(self):
        new = entry("com.a.glow", version("1.1.0", review="machine"), version("1.0.0"), summary={"en": "new words"})
        old = self.options.served / "entries/com.a.glow.json"
        follow.write_json(old, {**follow.read(old, {}), "about": {"en": "not said any more"}})
        good = {"wrong": [], "entry": new, "code": False,
                "pictures": {"pictures/com.a.glow-12345678.png": base64.b64encode(b"a picture").decode()}}
        there, waiting, state = self.results(good, good)
        self.assertEqual([v["version"] for v in there["versions"]], ["1.1.0", "1.0.0"])
        self.assertEqual((there["summary"]["en"], waiting, state["done"]), ("new words", {}, "v1.1.0"))
        self.assertNotIn("about", there)
        self.assertTrue((self.options.served / "pictures/com.a.glow-12345678.png").is_file())
        bad = {**good, "pictures": {"pictures/../../x.png": ""}}
        with self.assertRaises(ValueError):
            self.results(bad, bad)

    def test_one_system_is_not_enough(self):
        good = {"wrong": [], "entry": entry("com.a.glow", version("1.1.0")), "pictures": {}}
        for other in (None, {"wrong": ["it hangs"]}):
            there, _, state = self.results(good, other)
            self.assertEqual((len(there["versions"]), state["failed"]), (1, 1))

    def test_what_carries_code_or_is_called_otherwise_waits_for_a_person(self):
        for more in ({"code": True}, {"changed": ["license"]}):
            new = {"wrong": [], "entry": entry("com.a.glow", version("1.1.0")), "pictures": {}, **more}
            there, waiting, _ = self.results(new, new)
            self.assertEqual((len(there["versions"]), waiting["com.a.glow"]["version"]), (1, "1.1.0"))
        # Somebody read it and merged it.
        follow.write_json(self.options.market / "entries/com.a.glow.json", entry("com.a.glow", version("1.1.0")))
        follow.write_json(self.options.new, {"new": [], "state": {}})
        follow.write(self.options)
        self.assertEqual(follow.read(self.options.served / "waiting.json", None), {})

    def test_an_id_is_its_own_in_an_aep_file(self):
        def wrong(name, others, **more):
            f, cover = checks.Findings(), {"url": "pictures/a.jpg"}
            one = {**entry(name, version("1.0.0"), author={"name": "A"}, cover=cover), "follow": None, **more}
            checks.says(one, name, [entry(o, version("1.0.0")) for o in others], None, f)
            return [w for w in f.wrong if "31" in w or "org.bae" in w]
        first = "io.github.somebody-long.plug-in"
        self.assertEqual(len(first), 31)
        self.assertEqual(len(wrong(first + "-one", [first + "-two"])), 1)
        self.assertEqual(wrong(first[:-1], [first + "-two"]), [])
        self.assertEqual(len(wrong("org.bae.mine", [], repository="https://github.com/a/b")), 1)
        ours = "https://github.com/FELIXDAD/BetterEffects/tree/dev/plugins/market/dots"
        self.assertEqual(wrong("org.bae.dots", [], repository=ours), [])

    def test_the_places_are_those_of_the_page_authors_read(self):
        file = json.loads(kinds.FILE.read_text("utf-8"))
        self.assertEqual(file, kinds.with_others(kinds.read(kinds.PAGE), file))
        # (A language more is written into the file only, and outlives a change of the page.)
        was = [{"id": "a", "name": {"en": "Old", "ja": "あ"}, "kinds": [{"id": "b", "name": {"en": "B", "de": "b"}}]}]
        page = [{"id": "a", "name": {"en": "New"}, "kinds": [{"id": "b", "name": {"en": "B"}}, {"id": "c", "name": {"en": "C"}}]}]
        self.assertEqual(kinds.with_others(page, was), [
            {"id": "a", "name": {"en": "New", "ja": "あ"},
             "kinds": [{"id": "b", "name": {"en": "B", "de": "b"}}, {"id": "c", "name": {"en": "C"}}]}])
        there = checks.places(kinds.FILE)
        self.assertLessEqual({"effect/stylize", "ae-plugin/tool", "font", "tool/mask-path"}, there)

    def test_the_issue_calls_nobody(self):
        state = {"com.a.glow": {"tag": "v1", "failed": 3, "why": "`@somebody` broke\nit"}}
        text = follow.issue({"com.a.glow": {}}, state)
        self.assertNotIn("@", text)
        self.assertIn("`'＠somebody' broke it`", text)


if __name__ == "__main__":
    unittest.main()
