"""A coordinator's T3 thread across a handoff (docs/acp.md, A coordinator's handoff), with a
Claude Code transcript and the fake t3."""

import json

from support import setUpModule, tearDownModule  # noqa: F401
from test_acp import AcpTest, turn


class HandoffTest(AcpTest):
    """A coordinator handed to another agent and back keeps its one thread (docs/acp.md, A
    coordinator's handoff): a run says so, with the outgoing agent's turns T3 hadn't shown, and
    the conversation it comes back to goes on from where the thread left it."""

    def say(self, *records):
        folder = self.tmp / "claude" / "projects" / "-proj"
        folder.mkdir(parents=True, exist_ok=True)
        with (folder / f"{self.chat}.jsonl").open("a") as f:
            f.writelines(json.dumps(r) + "\n" for r in records)

    def test_the_thread_shows_a_handoff_and_a_swap_back_and_no_turn_twice(self):
        self.env["BULLPEN_HANDOFF_WAIT"] = "1"
        self.bp("config", "--t3-view", "on")
        self.bp("up", "--no-board")
        self.chat = self.coordinators()[0]["chat"]
        self.say(*turn(1, "Look at the login"))
        self.run_prompt(self.attach("c1"))
        self.say(*turn(2, "And the logout"))
        thread = self.t3_json()["c1"]["thread"]
        before = len(self.sends())
        self.bp("handoff", "--agent", "agy", "--cold")
        self.assertEqual(self.sends()[before:], ["[bullpen handoff c1: claude to agy]"])
        self.assertEqual(self.t3_calls()[-1][2], thread)
        said = self.run_prompt("[bullpen handoff c1: claude to agy]")
        self.assertEqual(said[0], "_Before the handoff, Claude Code (1 turn):_")
        self.assertNotIn("Turn 1 done.", said)
        self.assertIn("Turn 2 done.", said)
        self.assertEqual(said[-1], "**c1 handed off** from Claude Code to Antigravity, cold: asked for with --cold. "
                                   "Antigravity takes it from here in a new conversation, starting from handoff.md.")
        self.assertNotIn("handoffs", self.t3_json()["c1"])
        self.bp("_mirror", "c1")
        self.assertEqual(len(self.sends()), before + 1, "shown: not sent again")
        self.bp("handoff", "--back", "--cold")
        self.assertEqual(self.sends()[before + 1:], ["[bullpen handoff c1: agy to claude]"])
        said = self.run_prompt("[bullpen handoff c1: agy to claude]")
        self.assertEqual(said, ["**c1 handed off** from Antigravity to Claude Code, cold: asked for with --cold. Claude "
                                "Code goes on in its own conversation of c1, told what changed while it was away."])
        self.say(*turn(3, "bullpen · While you were away: you are c1 again"))
        self.bp("_mirror", "c1")
        self.assertRegex(self.sends()[-1], r"^\[bullpen catch-up c1: 1 turn")
        said = self.run_prompt(self.sends()[-1])
        self.assertIn("Turn 3 done.", said)
        self.assertFalse({"Turn 1 done.", "Turn 2 done."} & set(said), "the resumed conversation goes on from its cursor")
        starts = [c for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual(len(starts), 1, "one thread throughout")

    def test_a_handoff_while_t3_is_away_is_sent_when_its_back_before_the_new_agents_turns(self):
        self.env["BULLPEN_HANDOFF_WAIT"] = "1"
        self.bp("config", "--t3-view", "on")
        self.bp("up", "--no-board")
        self.chat = self.coordinators()[0]["chat"]
        self.say(*turn(1, "Look at the login"))
        self.run_prompt(self.attach("c1"))
        (self.fake / "t3_away").write_text("")
        self.bp("handoff", "--agent", "agy", "--cold")
        self.bp("handoff", "--back", "--cold")
        self.say(*turn(2, "bullpen · While you were away: you are c1 again"))
        before = len(self.sends())
        (self.fake / "t3_away").unlink()
        self.bp("_mirror", "--all")
        sent = self.sends()[before:]
        self.assertEqual(sent[0], "[bullpen handoff c1: claude to agy to claude]", "both in one run, first")
        self.assertRegex(sent[1], r"^\[bullpen catch-up c1: 1 turn")
        said = self.run_prompt(sent[0])
        self.assertEqual([s for s in said if s.startswith("**c1 handed off**")], [
            "**c1 handed off** from Claude Code to Antigravity, cold: asked for with --cold. Antigravity takes it "
            "from here in a new conversation, starting from handoff.md.",
            "**c1 handed off** from Antigravity to Claude Code, cold: asked for with --cold. Claude Code goes on in "
            "its own conversation of c1, told what changed while it was away."])
        self.assertNotIn("Turn 2 done.", said, "a turn after the handoff isn't the handoff's")

    def test_after_a_handoff_to_codex_the_thread_shows_codex_turns_once_it_registers(self):
        """L139: Codex's thread is bound by the claim in its first message, whatever its
        shell's REX_BLOCK says, and T3 goes on with Codex's turns, not Claude Code's."""
        from test_codex import codex_turn, new_thread, rollout
        self.env["BULLPEN_HANDOFF_WAIT"] = "1"
        self.bp("config", "--t3-view", "on")
        self.bp("up", "--no-board")
        self.chat = self.coordinators()[0]["chat"]
        self.say(*turn(1, "Look at the login"))
        self.run_prompt(self.attach("c1"))
        self.bp("handoff", "--agent", "codex", "--cold")
        self.run_prompt("[bullpen handoff c1: claude to codex]")
        self.say(*turn(2, "A late Claude turn"))
        before = len(self.sends())
        self.bp("_mirror", "c1")
        self.assertEqual(self.sends()[before:], [], "no Claude turn after the handoff, before Codex registers")
        c1 = self.coordinators()[0]
        first = next(a for a in self.rex_calls() if a[0] == "split")[-1]
        thread = new_thread()
        rollout(self.env["CODEX_HOME"], thread, *codex_turn("2026-12-11T00:00:01Z", first, "Ready."))
        (self.fake / "lost_gone1").touch()
        self.env.update(CODEX_THREAD_ID=thread, REX_BLOCK="gone1")
        self.bp("up", "--here", "--no-board", "--claim", c1["claim"])
        del self.env["CODEX_THREAD_ID"]
        self.env["REX_BLOCK"] = "me"
        self.assertEqual(self.coordinators()[0]["chat"], thread)
        self.bp("_mirror", "c1")
        rollout(self.env["CODEX_HOME"], thread, *codex_turn("2026-12-11T00:00:02Z", "Look at BP-1", "On it."))
        self.bp("_event", c1["block"], "working", "", "")
        self.bp("_mirror", "c1")
        sent = self.sends()[before:]
        self.assertTrue(sent, "Codex's turns go to the thread")
        said = [line for run in sent for line in self.run_prompt(run)]
        self.assertTrue(sent[-1].startswith("[bullpen catch-up c1: 2 turns"), sent)
        self.assertIn("Ready.", said)
        self.assertIn("On it.", said)
        self.assertNotIn("Turn 2 done.", said, "Claude Code's late turn isn't Codex's")
        starts = [c for c in self.t3_calls() if c[:2] == ["thread", "start"]]
        self.assertEqual(len(starts), 1, "one thread throughout")
