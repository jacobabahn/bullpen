"""Antigravity's (`agy` 1.5.27) questions where several answers may be chosen, from its
`ask_question`: read with which are checked, and answered with `bullpen answer ID 1,3`, by
its pane's screens as they were captured (cli/src/screen/tests/input)."""

import json
import re

from support import ROOT, BullpenTest, setUpModule, tearDownModule  # a temp folder for each module

SCREENS = ROOT / "cli" / "src" / "screen" / "tests" / "input"


def plain(name):
    """The screen as Rex gives it in text."""
    return re.sub(r"\x1b\[[0-9;]*m", "", (SCREENS / name).read_bytes().decode())


SEVERAL, TOGGLED, LAST = plain("agy_ask_several.vt"), plain("agy_ask_toggled.vt"), plain("agy_ask_last.vt")


class AgySeveralAnswersTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.set_commands(worker=["agy", "--dangerously-skip-permissions"])
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        self.bp("_event", self.blk, "blocked", "question", "Which fruits?")
        self.put(SEVERAL)

    def put(self, screen, name="screen"):
        (self.fake / f"{name}_{self.blk}").write_text(screen, newline="")

    def keys(self):
        return [c[c.index("-b") + 2:] for c in self.rex_calls() if c[0] == "send-key" and self.blk in c]

    def prompt(self):
        return json.loads(self.bp("prompt", self.tid, "--json").stdout)

    def test_its_question_says_several_may_be_chosen_and_which_are(self):
        p = self.prompt()
        self.assertEqual((p["question"], p["several"], p["checked"]), ("Which fruits?", True, []))
        self.assertEqual(p["options"], [["1", "Apple"], ["2", "Banana"], ["3", "Cherry"]])
        self.put(TOGGLED)
        toggled = self.prompt()
        self.assertEqual((toggled["checked"], toggled["id"]), (["1", "3"], p["id"]))

    def test_answer_checks_those_given_and_no_others_then_submits(self):
        p = self.prompt()
        out = self.bp("answer", self.tid, "1,3", "--prompt", p["id"], ok=False)
        self.assertIn("doesn't show those options, and no others, as chosen", out.stderr)
        self.assertEqual(self.keys(), [["1"], ["3"]])  # Apple's and Cherry's, and no Enter
        self.put(SEVERAL.replace("1. [ ] Apple", "1. [x] Apple"), "on_1")
        self.put(TOGGLED, "on_3")
        out = self.bp("answer", self.tid, "1,3", "--prompt", p["id"]).stdout
        self.assertEqual(out, f"answered {self.tid}'s worker: 1,3 (Apple, Cherry)\n")
        self.assertEqual(self.keys()[2:], [["1"], ["3"], ["enter"]])

    def test_only_those_that_change_are_pressed(self):
        self.put(TOGGLED)
        p = self.prompt()
        self.put(SEVERAL.replace("1. [ ] Apple", "1. [x] Apple"), "on_3")
        self.bp("answer", self.tid, "1", "--prompt", p["id"])
        self.assertEqual(self.keys(), [["3"], ["enter"]])

    def test_keys_that_arent_its_options_or_several_for_one_send_nothing(self):
        p = self.prompt()
        for keys in ("1,4", "1,1", "write"):
            out = self.bp("answer", self.tid, keys, "--prompt", p["id"], ok=False)
            self.assertIn("isn't one of the prompt's options", out.stderr)
        self.put(LAST)
        last = self.prompt()
        self.assertEqual((last["question"], last["several"], last["checked"]), ("Which color?", False, []))
        out = self.bp("answer", self.tid, "1,2", "--prompt", last["id"], ok=False)
        self.assertIn("only one option is chosen there", out.stderr)
        self.assertEqual(self.keys(), [])
        self.bp("answer", self.tid, "2", "--prompt", last["id"])
        self.assertIn(["send", "-s", "session:1", "-b", self.blk, "--", "2"], self.rex_calls())
