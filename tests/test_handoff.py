"""`bullpen handoff`: a coordinator swapped between agents in place (docs/handoff.md)."""

import json
import subprocess
import time

from support import setUpModule, tearDownModule, BullpenTest, BULLPEN


class HandoffTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.env["CLAUDE_CONFIG_DIR"] = str(self.tmp / "claude")
        self.env["BULLPEN_HANDOFF_WAIT"] = "20"

    def c1(self):
        return self.coordinators()[0]

    def cfg(self):
        return json.loads(self.bp("config", "--json").stdout)

    def state_dir(self):
        return next((self.tmp / "state" / "repos").iterdir())

    def note(self):
        return (self.state_dir() / "handoff.md").read_text()

    def calls(self, first):
        return [a for a in self.rex_calls() if a[0] == first]

    def closed(self):
        return [a[2] for a in self.rex_calls() if a[:2] == ["block", "close"]]

    def launched(self):
        """The command of the last pane split off another, and the block it was split from."""
        a = self.calls("split")[-1]
        return a[a.index("--") + 1:], a[a.index("-b") + 1]

    def test_cold_swap_keeps_the_id_the_slot_the_tasks_and_the_news_cursor(self):
        self.bp("up")
        tid = self.bp("add", "Fix the login", "--brief", "x").stdout.strip()
        self.bp("later", "Tidy the docs")
        self.bp_in("blk1", "news")
        cursor = (self.state_dir() / "news-c1.cursor").read_text()
        chat = self.c1()["chat"]
        out = self.bp("handoff", "--agent", "agy", "--cold").stdout
        self.assertIn("c1 handed from claude to agy: in a new conversation", out)
        self.assertIn("in pane blk4, in place of blk1", out)
        argv, beside = self.launched()
        self.assertEqual(beside, "blk1")
        self.assertEqual(self.closed(), ["blk1"])
        self.assertEqual(argv[0].rsplit("/", 1)[-1], "agy")
        first = argv[argv.index("--prompt-interactive") + 1]
        self.assertIn("You take c1's place from claude", first)
        self.assertIn(str(self.state_dir() / "handoff.md"), first)
        c = self.c1()
        self.assertEqual((c["id"], c["block"], c["agent"]), ("c1", "blk4", "agy"))
        self.assertEqual(c["sessions"]["claude"]["chat"], chat)
        self.assertTrue(c["sessions"]["claude"]["stepped_down_at"])
        self.assertIsInstance(c["sessions"]["claude"]["news_cursor"], int)
        self.assertEqual((c["handoff"]["how"], c["handoff"]["why"]), ("cold", "asked for with --cold"))
        self.assertNotIn("chat", c)
        self.assertEqual(self.cfg()["coordinator_cmd"][0], "agy")
        self.assertEqual(self.cfg()["worker"][0], "claude")
        self.assertEqual(self.show(tid)["coordinator"], "c1")
        self.assertEqual((self.state_dir() / "news-c1.cursor").read_text(), cursor)
        note = self.note()
        self.assertIn("# Handoff: c1, proj's coordinator, from claude to agy", note)
        self.assertIn("cold: asked for with --cold", note)
        self.assertIn(f"- {tid} · ", note)
        self.assertIn("Fix the login", note)
        self.assertIn("Tidy the docs", note)
        blocks = self.tmp / "state" / "blocks"
        self.assertEqual(json.loads((blocks / "blk4.json").read_text())["role"], "coordinator")
        self.assertFalse((blocks / "blk1.json").exists())

    def test_graceful_the_outgoing_coordinator_writes_handoff_md(self):
        self.bp("up")
        p = subprocess.Popen([str(BULLPEN), "handoff", "--agent", "agy"], cwd=self.repo, env=self.env,
                             text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, pass_fds=(self.held,))
        self.addCleanup(lambda: p.poll() is None and p.kill())
        end = time.time() + 15
        while not any("You are handing off as c1" in t for b, t in self.typed() if b == "blk1"):
            self.assertLess(time.time(), end, "the outgoing coordinator wasn't asked")
            time.sleep(0.1)
        asked = [t for b, t in self.typed() if b == "blk1"][-1]
        self.assertIn("agy takes over in your pane", asked)
        self.assertIn(str(self.state_dir() / "handoff.md"), asked)
        self.assertEqual(self.calls("split")[1:], [])
        (self.state_dir() / "handoff.md").write_text("# Handoff\n\nThe person wants BP-3 before BP-2.\n")
        out, err = p.communicate(timeout=30)
        self.assertEqual(p.returncode, 0, err)
        self.assertIn("handoff.md (written by claude)", out)
        self.assertEqual(self.note(), "# Handoff\n\nThe person wants BP-3 before BP-2.\n")
        self.assertEqual(self.c1()["handoff"]["how"], "graceful")
        self.assertEqual(self.closed(), ["blk1"])

    def test_graceful_that_times_out_goes_cold(self):
        self.bp("up")
        self.env["BULLPEN_HANDOFF_WAIT"] = "1"
        self.bp("handoff", "--agent", "agy")
        self.assertEqual(self.c1()["handoff"]["why"], "it didn't write handoff.md within 1 seconds")
        self.assertIn("cold: it didn't write handoff.md", self.note())

    def test_cold_when_the_pane_is_gone_without_a_pane_to_close(self):
        self.bp("up")
        (self.fake / "alive" / "blk1").unlink()
        out = self.bp("handoff", "--agent", "agy").stdout
        self.assertEqual(self.c1()["handoff"]["why"], "its pane is gone")
        self.assertIn("in a new pane, blk4", out)
        self.assertEqual(self.closed(), [])
        self.assertEqual(self.c1()["block"], "blk4")
        self.assertEqual(self.typed(), [])

    def test_cold_when_the_pane_is_a_bare_shell(self):
        self.bp("up")
        (self.fake / "shell_blk1").write_text("")
        self.bp("handoff", "--agent", "agy")
        self.assertEqual(self.c1()["handoff"]["why"], "its pane is a bare shell")
        self.assertEqual(self.typed(), [])

    def test_cold_when_it_is_at_its_usage_limit(self):
        self.bp("up")
        self.agent("blk1", "error", msg="")
        (self.fake / "screen_blk1").write_text("You've hit your 5-hour limit · resets 3pm\n")
        self.bp("handoff", "--agent", "agy")
        self.assertTrue(self.c1()["handoff"]["why"].startswith("it is at its usage limit: You've hit your"))
        self.assertEqual(self.typed(), [])

    def test_back_resumes_the_conversation_with_what_changed_while_it_was_away(self):
        self.bp("up")
        chat = self.c1()["chat"]
        self.bp("handoff", "--agent", "agy", "--cold")
        tid = self.bp("add", "Fix the logout", "--brief", "x").stdout.strip()
        self.bp("start", tid)
        self.ask(tid, "Which login page?")
        out = self.bp("handoff", "--back", "--cold").stdout
        self.assertIn(f"c1 handed from agy to claude: resumed its own conversation ({chat})", out)
        argv, beside = self.launched()
        self.assertEqual(beside, "blk4")
        self.assertEqual(argv[argv.index("--resume") + 1], chat)
        self.assertIn("--append-system-prompt", argv)
        msg = argv[-1]
        self.assertTrue(msg.startswith("bullpen · While you were away: you are c1, proj's coordinator, again. agy had"))
        self.assertIn(f"{tid} ", msg.split("News since")[1])
        self.assertIn("Which login page?", msg)
        self.assertIn(f"Open tasks now: {tid} ", msg)
        self.assertIn(f"Read {self.state_dir() / 'handoff.md'} first", msg)
        c = self.c1()
        self.assertEqual((c["id"], c["block"], c["chat"]), ("c1", "blk6", chat))
        self.assertNotIn("agent", c)
        self.assertEqual(self.closed(), ["blk1", "blk4"])
        self.assertEqual(self.cfg()["coordinator_cmd"][0], "claude")
        self.assertEqual(c["handoff"]["from"], "agy")
        self.assertEqual(self.show(tid)["coordinator"], "c1")

    def test_agy_resumes_its_own_conversation_and_fresh_starts_anew(self):
        self.bp("up")
        self.bp("handoff", "--agent", "agy", "--cold")
        env = self.env
        self.env = {**env, "ANTIGRAVITY_CONVERSATION_ID": "conv-1"}
        self.bp_in("blk4", "up", "--here", "--no-board")
        self.env = env
        self.bp("handoff", "--back", "--cold")
        self.assertEqual(self.c1()["sessions"]["agy"]["chat"], "conv-1")
        self.bp("handoff", "--agent", "agy", "--cold")
        argv, _ = self.launched()
        self.assertEqual(argv[argv.index("--conversation") + 1], "conv-1")
        self.assertIn("While you were away", argv[argv.index("--prompt-interactive") + 1])
        self.assertEqual(self.c1()["chat"], "conv-1")
        self.bp("handoff", "--agent", "claude", "--fresh", "--cold")
        argv, _ = self.launched()
        self.assertNotIn("--resume", argv)
        new = argv[argv.index("--session-id") + 1]
        self.assertNotEqual(new, self.c1()["sessions"]["claude"].get("stepped_down_at"))
        self.assertEqual(self.c1()["chat"], new)
        self.assertIn("You take c1's place from agy", argv[-1])

    def test_fresh_to_the_same_agent_and_what_it_refuses(self):
        self.bp("up")
        p = self.bp("handoff", "--agent", "claude", ok=False)
        self.assertIn("c1 runs claude already: `--fresh` starts it a new conversation", p.stderr)
        p = self.bp("handoff", ok=False)
        self.assertIn("say which agent: --agent claude|agy|opencode|codex, or --back", p.stderr)
        p = self.bp("handoff", "--back", ok=False)
        self.assertIn("c1 has no agent to go back to: it was never handed off", p.stderr)
        p = self.bp("handoff", "--agent", "unknown", ok=False)
        self.assertIn("invalid choice", p.stderr)
        self.bp("handoff", "--agent", "claude", "--fresh", "--cold")
        self.assertEqual(self.c1()["block"], "blk4")
        self.assertEqual(self.cfg()["coordinator_cmd"][0], "claude")

    def test_refused_while_another_coordinator_runs(self):
        other = self.two_coordinators()
        p = self.bp("handoff", "--agent", "agy", "--coordinator", "c1", ok=False)
        self.assertIn(f"proj's coordinators share one agent (coordinator_cmd), and c2 runs too", p.stderr)
        p = self.bp("handoff", "--agent", "agy", ok=False)
        self.assertIn("proj has 2 coordinators (c1, c2): say which with --coordinator", p.stderr)
        (self.fake / "alive" / other).unlink()
        self.bp("handoff", "--agent", "agy", "--coordinator", "c1", "--cold")
        self.assertEqual(self.coordinators()[0]["agent"], "agy")

    def test_the_news_hook_switches_with_the_agent(self):
        self.bp("up")
        self.bp("config", "--news", "wake")
        claude = self.repo / ".claude" / "settings.local.json"
        agy = self.repo / ".agents" / "hooks.json"
        self.assertIn("news --wake", claude.read_text())
        out = self.bp("handoff", "--agent", "agy", "--cold").stdout
        self.assertIn("News hook: wrote the news hook to .agents/hooks.json.", out)
        self.assertFalse(claude.exists())
        self.assertIn("bullpen-news-wake", json.loads(agy.read_text()))
        first = self.launched()[0]
        self.assertIn("News comes by wake: start your wait for it first",
                      first[first.index("--prompt-interactive") + 1])
        self.bp("handoff", "--back", "--cold")
        self.assertFalse(agy.exists())
        self.assertIn("news --wake", claude.read_text())
        self.assertEqual(self.cfg()["news"], "wake")

    def test_a_launch_that_fails_puts_the_old_agents_hook_back(self):
        self.bp("up")
        self.bp("config", "--news", "wake")
        claude = self.repo / ".claude" / "settings.local.json"
        (self.fake / "split_fails").write_text("")
        p = self.bp("handoff", "--agent", "agy", "--cold", ok=False)
        self.assertIn("couldn't split the block", p.stderr)
        self.assertIn("news --wake", claude.read_text())
        self.assertFalse((self.repo / ".agents" / "hooks.json").exists())
        c = self.c1()
        self.assertEqual((c["block"], c.get("agent"), c.get("sessions")), ("blk1", None, None))
        self.assertEqual(self.cfg()["coordinator_cmd"][0], "claude")
        self.assertEqual(self.closed(), [])

    def test_news_by_monitor_goes_typed_for_agy(self):
        self.bp("up")
        self.bp("config", "--news", "monitor")
        out = self.bp("handoff", "--agent", "agy", "--cold").stdout
        self.assertIn("News for agy now comes typed, not by monitor", out)
        self.assertEqual(self.cfg()["news"], "type")

    def test_model_goes_on_the_new_agents_command(self):
        self.bp("up")
        self.bp("handoff", "--agent", "agy", "--model", "gemini-3-pro", "--cold")
        self.assertEqual(self.models(self.cfg()["coordinator_cmd"]), ["gemini-3-pro"])
        self.bp("handoff", "--back", "--model", "opus", "--cold")
        self.assertEqual(self.models(self.cfg()["coordinator_cmd"]), ["opus"])
        out = self.bp("handoff", "--agent", "agy", "--model", "sonnet", "--cold").stdout
        self.assertIn("agy takes no model called sonnet: it picks its own.", out)
        self.assertEqual(self.models(self.cfg()["coordinator_cmd"]), ["gemini-3-pro"])

    def test_typing_and_the_chiefs_routing_reach_the_new_pane(self):
        self.bp("up")
        self.bp("handoff", "--agent", "agy", "--cold")
        self.bp("handoff", "--back", "--cold")
        shop = self.other_repo("shop")
        p = self.bp("say", "--repo", str(self.repo), "Look", "at", "it", cwd=shop)
        self.assertEqual(p.stdout, "typed to c1 in proj\n")
        self.assertEqual(self.typed()[-1], ("blk5", "Look at it"))

    def test_from_its_own_pane_it_goes_on_in_the_background(self):
        self.bp("up")
        out = self.bp_in("blk1", "handoff", "--agent", "agy", "--cold").stdout
        self.assertIn("Handing c1 to agy in the background: end your turn now.", out)
        end = time.time() + 20
        while self.c1().get("agent") != "agy":
            self.assertLess(time.time(), end, "the handoff didn't happen")
            time.sleep(0.2)
        self.assertEqual(self.closed(), ["blk1"])
