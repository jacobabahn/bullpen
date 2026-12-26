"""Interactive Codex on Rex. All pane I/O and codex queue calls stay local to the fixture."""

import json
import re
import subprocess
import time
from pathlib import Path

from support import BULLPEN, BullpenTest, setUpModule, tearDownModule

WRAPPED_MENU = """\
  Would you like to run the following command?
 
  Environment: local
 
  Reason: May I register this Codex thread in Bullpen’s state directory
  outside the read-only sandbox?
 
  $ /home/me/dev/bullpen/bin/bullpen up --here --no-board --claim
  claim-37635e57aa6a4e28a6a202486573b3a9
 
 
› 1. Yes, proceed (y)                                                           
  2. Yes, and don't ask again for commands that start with `/home/me/dev/
     bullpen/bin/bullpen up --here --no-board --claim claim-
     37635e57aa6a4e28a6a202486573b3a9` (p)
  3. No, and tell Codex what to do differently (esc)
 
  Press enter to confirm or esc to cancel                                       
"""
RATE_LIMIT_MENU = """\
  Approaching rate limits
  Switch to gpt-6-luna for lower credit usage?

› 1. Switch to gpt-6-luna
  2. Keep current model
  3. Keep current model (never show again)

  enter select · esc back
"""
EMPTY = "────\n› Ask Codex to do anything\n────\n  ? for shortcuts\n"


def new_thread():
    """A Codex thread ID: a UUIDv7, whose first 48 bits are when it was made."""
    ms = f"{int(time.time() * 1000):012x}"
    return f"{ms[:8]}-{ms[8:]}-7abc-8def-{time.time_ns() % 16**12:012x}"


def rollout(home, thread, *records):
    """A Codex thread's local rollout, as Codex writes it in $CODEX_HOME/sessions."""
    day = time.strftime("%Y/%m/%d", time.gmtime(int(thread[:13].replace("-", ""), 16) / 1000))
    path = Path(home) / "sessions" / day / f"rollout-2026-12-11T00-00-00-{thread}.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a") as f:
        f.writelines(json.dumps(r) + "\n" for r in records)
    return path


def event(kind, at, **payload):
    return {"timestamp": at, "type": "event_msg", "payload": {"type": kind, **payload}}


def codex_turn(at, typed, reply):
    """One Codex turn in a rollout: what was typed, Codex's reply and the turn's end."""
    return [event("user_message", at, message=typed), event("agent_message", at, message=reply),
            event("task_complete", at)]


class CodexTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.codex = self.fake / "codex"
        self.codex.write_text("#!/bin/sh\nexit 1\n")
        self.codex.chmod(0o755)
        self.env["PATH"] = str(self.fake) + ":" + self.env["PATH"]

    def command(self):
        return self.made()[-1]["options"]["command"]

    def gone(self, tid):
        block = self.block(tid)
        (self.fake / "alive" / block).unlink()
        self.bp("_gone", block)

    def register(self, block):
        (self.fake / f"status_{block}.json").write_text(json.dumps({"app": "codex", "state": "idle"}))
        (self.fake / f"resume_{block}.json").write_text(json.dumps([{"argv": ["codex", "resume", "coord-id"]}]))
        self.env["CODEX_THREAD_ID"] = "coord-id"
        claim = self.coordinators()[0].get("claim")
        self.bp_in(block, "up", "--here", "--no-board", *(["--claim", claim] if claim else []))
        del self.env["CODEX_THREAD_ID"]
        c = self.coordinators()[0]
        self.assertEqual((c["agent"], c["chat"]), ("codex", "coord-id"))

    def test_config_launch_review_and_separate_threads(self):
        cfg = json.loads(self.bp("config", "--agent", "codex", "--json").stdout)
        for key in ("coordinator_cmd", "worker", "reviewer"):
            self.assertEqual(cfg[key], ["codex"])
        self.assertEqual(cfg["tour"], ["codex"])
        self.assertNotEqual(self.bp("config", "--news", "monitor", ok=False).returncode, 0)
        tid = self.start_task()
        run = next(a for a in self.rex_calls() if a[0] == "run")
        cmd = run[run.index("--") + 1:]
        self.assertEqual(len(cmd), 2)
        self.assertIn("Your guide follows", cmd[-1])
        self.assertIn("up --here", cmd[-1])
        self.assertEqual(len(self.command()), 2)
        self.assertIn(f"worker for bullpen task {tid}", self.command()[-1])
        t = self.show(tid)
        self.assertEqual(t["agent"], "codex")
        self.assertEqual(t.get("stop_hook"), "codex")
        self.assertFalse((Path(t["worktree"]) / ".claude/settings.local.json").exists())
        self.env.update(REX_BLOCK=t["block"], CODEX_THREAD_ID="worker-id")
        reviewer = self.commit_and_ready(tid)
        self.assertEqual(len(self.command()), 2)
        self.assertIn(f"reviewer for bullpen task {tid}", self.command()[-1])
        self.env.update(REX_BLOCK=reviewer, CODEX_THREAD_ID="review-id")
        self.verdict(tid, "approve")
        t = self.show(tid)
        self.assertEqual(t["chat"], "worker-id")
        self.assertEqual(t["review"]["chat"], "review-id")

    def test_one_task_on_codex_resumes_only_its_thread(self):
        self.bp("up")
        tid = self.bp("add", "Test", "--brief", "x", "--model", "codex:gpt-test").stdout.strip()
        self.bp("start", tid)
        self.assertEqual(self.command()[:-1], [str(self.codex), "--model", "gpt-test"])
        self.assertEqual(self.show(tid)["model"], "gpt-test")
        self.env["CODEX_THREAD_ID"] = "mine"
        self.assertIn(f"_codex_started {tid}", self.command()[-1])
        self.assertNotEqual(self.bp_in("blk1", "_codex_started", tid, ok=False).returncode, 0)
        self.assertIsNone(self.show(tid)["chat"])
        self.bp_in(self.block(tid), "_codex_started", tid)
        self.gone(tid)
        self.bp("resume", tid, "Continue")
        self.assertEqual(self.command()[1:], ["--model", "gpt-test", "resume", "mine", "Continue"])

    def test_missing_thread_starts_with_the_brief(self):
        self.set_commands(worker=["codex", "-m", "old", "--no-alt-screen"])
        self.bp("config", "--worker-model", "new")
        tid = self.start_task()
        self.gone(tid)
        self.bp("resume", tid, "Continue")
        self.assertEqual(self.command()[1:-1], ["--no-alt-screen", "--model", "new"])
        self.assertIn("Read your brief", self.command()[-1])

    def test_news_queues_by_thread_and_retries_without_typing(self):
        tid = self.start_task()
        self.register("blk1")
        screen = self.fake / "screen_blk1"
        screen.write_text("› my draft")
        self.ask(tid, "check delivery")
        outbox = next((self.tmp / "state").rglob("outbox-*.txt"))
        self.assertIn("check delivery", outbox.read_text())
        self.codex.write_text(f'#!/bin/sh\necho "came meanwhile" >> "{outbox}"\nexit 1\n')
        self.bp("_flush")
        first, second = outbox.read_text().splitlines()
        self.assertIn("check delivery", first, "the older line stays first")
        self.assertEqual(second, "came meanwhile")
        outbox.write_text(first + "\n")
        record = self.tmp / "queued"
        self.codex.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > "{record}"\n')
        self.bp("_flush")
        args = record.read_text().splitlines()
        self.assertEqual(args[:4], ["queue", "--thread", "coord-id", "--message"])
        self.assertIn("check delivery", args[4])
        self.assertFalse(outbox.exists())
        self.assertEqual(screen.read_text(), "› my draft")

    def test_a_delivery_stopped_while_it_queues_leaves_the_rest_in_order(self):
        tid = self.start_task()
        self.register("blk1")
        (self.fake / "screen_blk1").write_text("› my draft")
        self.ask(tid, "first")
        outbox = next((self.tmp / "state").rglob("outbox-*.txt"))
        outbox.write_text("first\nsecond\nthird\n")
        record, go_on = self.tmp / "queued", self.tmp / "go-on"
        self.codex.write_text(f'#!/bin/sh\necho "$5" >> "{record}"\n'
                              f'while [ ! -e "{go_on}" ]; do sleep 0.05; done\n')
        self.addCleanup(go_on.touch)
        delivery = subprocess.Popen([str(BULLPEN), "_flush"], cwd=self.repo, env=self.env)
        self.addCleanup(delivery.wait)
        end = time.time() + 10
        while not record.exists() and time.time() < end:
            time.sleep(0.02)
        delivery.kill()
        delivery.wait()
        go_on.touch()
        with outbox.open("a") as f:
            f.write("came meanwhile\n")
        self.bp("_flush")
        self.assertEqual(record.read_text().splitlines(), ["first", "second", "third", "came meanwhile"])
        self.assertFalse(outbox.exists())

    def first_message(self):
        """The message the last Codex coordinator bullpen split or ran a pane for was started with."""
        call = [a for a in self.rex_calls() if a[0] in ("split", "run") and "up --here" in a[-1]][-1]
        return call[-1]

    def from_codex(self, thread, rex_block):
        """Commands from Codex thread thread, whose shell has this (out of date) REX_BLOCK."""
        self.env.update(CODEX_THREAD_ID=thread, REX_BLOCK=rex_block)

    def test_handoff_binds_its_thread_by_claim_with_a_stale_rex_block(self):
        """L139: Claude c1 handed to Codex, whose commands run with REX_BLOCK of a pane that is
        gone, or of another coordinator's pane, as from a Codex app server another pane started."""
        self.env["BULLPEN_CLAIM_WAIT"] = "0"
        self.bp("up")
        self.bp("handoff", "--agent", "codex", "--cold")
        c1 = self.coordinators()[0]
        codex_pane, claim = c1["block"], c1["claim"]
        self.assertNotIn("chat", c1)
        self.assertIn(f"up --here --no-board --claim {claim}`", self.first_message())
        other = self.new_pane()
        self.bp_in(other, "up", "--here", "--no-board")
        thread = new_thread()
        rollout(self.env["CODEX_HOME"], thread, event("user_message", "2026-12-11T00:00:00Z",
                                                      message=self.first_message()))
        c2_before = self.coordinators()[1]
        self.from_codex(thread, other)
        tid = self.bp("add", "Before registering", "--brief", "x").stdout.strip()
        self.assertEqual(self.show(tid)["coordinator"], "c1", "the primary's: not REX_BLOCK's Claude c2")
        p = self.bp("up", "--here", "--no-board", ok=False)
        self.assertIn(f"Rex doesn't say that pane {other} runs Codex", p.stderr)
        (self.fake / f"status_{other}.json").write_text(json.dumps({"app": "claude-code", "state": "idle"}))
        p = self.bp("up", "--here", "--no-board", ok=False)
        self.assertIn(f"pane {other} runs claude-code, not Codex", p.stderr)
        self.assertEqual(self.coordinators()[1], c2_before, "c2's entry is left as it was")
        (self.fake / "lost_gone1").touch()
        self.from_codex(thread, "gone1")
        p = self.bp("up", "--here", "--no-board", ok=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("REX_BLOCK (gone1) names no live pane", p.stderr)
        self.assertEqual([c["id"] for c in self.coordinators()], ["c1", "c2"], "no c3 for the gone pane")
        self.from_codex(thread, other)
        p = self.bp("up", "--here", "--no-board", "--claim", claim)
        self.assertIn(f"coordinator c1: this Codex thread ({thread}) in pane {codex_pane}, by its claim.", p.stdout)
        c1, c2 = self.coordinators()
        self.assertEqual((c1["block"], c1["agent"], c1["chat"]), (codex_pane, "codex", thread))
        self.assertNotIn("claim", c1)
        self.assertEqual((c2["block"], c2.get("agent", "claude")), (other, "claude"))
        tid = self.bp("add", "From Codex", "--brief", "x").stdout.strip()
        self.assertEqual(self.show(tid)["coordinator"], "c1", "the thread's coordinator, not REX_BLOCK's c2")
        self.from_codex(thread, "gone1")
        p = self.bp("up", "--here", "--no-board")
        self.assertIn(f"coordinator c1: this Codex thread, in pane {codex_pane}, already.", p.stdout)
        self.assertEqual(len(self.coordinators()), 2)
        record = self.tmp / "queued"
        self.codex.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > "{record}"\n')
        del self.env["CODEX_THREAD_ID"]
        self.env["REX_BLOCK"] = "me"
        self.bp("start", tid)
        self.ask(tid, "Which file?")
        self.assertEqual(record.read_text().splitlines()[:3], ["queue", "--thread", thread])

    def test_a_claim_binds_only_the_thread_it_went_to(self):
        self.env["BULLPEN_CLAIM_WAIT"] = "0"
        self.bp("up")
        self.bp("handoff", "--agent", "codex", "--cold")
        claim = self.coordinators()[0]["claim"]
        mine, other = new_thread(), new_thread()
        rollout(self.env["CODEX_HOME"], mine, event("user_message", "2026-12-11T00:00:00Z",
                                                    message=self.first_message()))
        rollout(self.env["CODEX_HOME"], other, event("user_message", "2026-12-11T00:00:00Z",
                                                     message=f"Run up --here --claim {claim[:-1]}x"))
        self.from_codex(other, "gone1")
        p = self.bp("up", "--here", "--no-board", "--claim", claim, ok=False)
        self.assertIn("wasn't given c1's claim", p.stderr)
        self.assertEqual(self.coordinators()[0]["claim"], claim, "the claim waits for its own thread")
        p = self.bp("up", "--here", "--no-board", "--claim", "claim-0000", ok=False)
        self.assertIn("no coordinator of", p.stderr)
        self.from_codex(mine, "gone1")
        self.bp("up", "--here", "--no-board", "--claim", claim)
        self.assertEqual(self.coordinators()[0]["chat"], mine)
        self.from_codex(mine, "gone1")
        self.bp("up", "--here", "--no-board", "--claim", claim)
        self.assertEqual(len(self.coordinators()), 1)
        self.from_codex(other, self.coordinators()[0]["block"])
        p = self.bp("up", "--here", "--no-board", ok=False)
        self.assertIn(f"bound to Codex thread {mine}", p.stderr)
        self.assertEqual(self.bp("add", "Other thread's", "--brief", "x").returncode, 0)

    def test_without_a_claim_only_a_codex_pane_that_resumes_this_thread_registers(self):
        """L139: up --here without a claim, from a Codex thread whose REX_BLOCK names a live Codex
        pane, binds it only when Rex's resume record for that pane names the thread."""
        self.bp("config", "--news", "type")
        self.bp("up")
        theirs, mine = self.new_pane("codex"), new_thread()
        (self.fake / f"status_{theirs}.json").write_text(json.dumps({"app": "codex", "state": "idle"}))
        self.from_codex(mine, theirs)
        p = self.bp("up", "--here", "--no-board", ok=False)
        self.assertIn(f"nothing ties pane {theirs} to this Codex thread", p.stderr)
        (self.fake / f"resume_{theirs}.json").write_text(json.dumps([{"argv": ["codex", "resume", new_thread()]}]))
        p = self.bp("up", "--here", "--no-board", ok=False)
        self.assertIn(f"nothing ties pane {theirs} to this Codex thread", p.stderr)
        self.assertEqual([c["id"] for c in self.coordinators()], ["c1"], "someone else's Codex pane isn't taken")
        (self.fake / f"resume_{theirs}.json").write_text(json.dumps([{"argv": ["codex", "resume", mine]}]))
        p = self.bp("up", "--here", "--no-board")
        c2 = self.coordinators()[1]
        self.assertEqual((c2["block"], c2["agent"], c2["chat"]), (theirs, "codex", mine))

    def test_up_starts_a_codex_coordinator_with_a_claim(self):
        self.set_commands(coordinator_cmd=["codex"])
        self.bp("config", "--news", "type")
        self.bp("up")
        c = self.coordinators()[0]
        self.assertIn(f"--claim {c['claim']}`", self.first_message())

    def test_handoff_resumes_codex_by_id(self):
        self.bp("up")
        self.bp("handoff", "--agent", "codex", "--cold")
        self.register(self.coordinators()[0]["block"])
        self.bp("handoff", "--back", "--cold")
        self.bp("handoff", "--back", "--cold")
        split = [a for a in self.rex_calls() if a[0] == "split"][-1]
        self.assertEqual(split[split.index("--") + 2:-1], ["resume", "coord-id"])

    def test_tell_preserves_drafts_and_verifies_enter(self):
        self.set_commands(worker=["codex"])
        tid = self.start_task()
        b = self.block(tid)
        screen = self.fake / f"screen_{b}"
        (self.fake / f"codex_composer_{b}").touch()
        screen.write_text("────\n› my draft\n────")
        before = self.typed()
        self.assertNotEqual(self.bp("tell", tid, "leave it", ok=False).returncode, 0)
        self.assertEqual(self.typed(), before)
        screen.write_text(EMPTY)
        (self.fake / f"on_enter_{b}").write_text(EMPTY)
        self.bp("tell", tid, "one\n\ntwo")
        self.assertEqual(screen.read_text(), EMPTY)
        p = self.bp("tell", tid, "stuck", ok=False)
        self.assertIn("submission unconfirmed", p.stderr)
        self.assertEqual(self.typed().count((b, "stuck")), 1)

    def test_worker_hook_excludes_reviewers_and_child_threads(self):
        self.set_commands(worker=["codex"])
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        hook = json.loads((wt / ".codex/hooks.json").read_text())["hooks"]["Stop"][0]["hooks"][0]["command"]
        self.assertIn(" codex 2>/dev/null", hook)
        worker = self.block(tid)
        self.env["CODEX_THREAD_ID"] = "w"
        self.bp_in(worker, "_codex_started", tid)

        def stop(block, session, said, **extra):
            payload = dict(hook_event_name="Stop", session_id=session, last_assistant_message=said, **extra)
            p = subprocess.run(["sh", "-c", hook], cwd=wt, env={**self.env, "REX_BLOCK": block},
                               input=json.dumps(payload), text=True, capture_output=True, check=True)
            self.assertEqual(json.loads(p.stdout), {})

        stop(worker, "w", "Which file?")
        turn = next((self.tmp / "state").rglob(f"turns/{tid}.json"))
        stop(worker, "child", "Other")
        stop(worker, "w", "Child", agent_id="sub")
        stop("review", "w", "Reviewer")
        self.assertEqual(json.loads(turn.read_text())["said"], "Which file?")

    def test_command_prompt_requires_an_explicit_current_answer(self):
        self.set_commands(worker=["codex"])
        tid = self.start_task()
        b = self.block(tid)
        screen = self.fake / f"screen_{b}"
        menu = ("Would you like to run the following command?\n  $ cargo test\n"
                "› 1. Yes, proceed (y)\n  2. No, and tell Codex what to do differently (esc)\n"
                "Press enter to confirm or esc to cancel")
        self.bp("_event", b, "blocked", "permission", "Approve cargo test")
        screen.write_text(menu)
        prompt = json.loads(self.bp("prompt", tid).stdout)
        self.assertIn("cargo test", prompt["question"])
        screen.write_text(menu.replace("cargo test", "cargo check"))
        self.assertNotEqual(self.bp("answer", tid, "1", "--prompt", prompt["id"], ok=False).returncode, 0)
        self.assertFalse([a for a in self.rex_calls() if a[0] == "send-key" and b in a])
        screen.write_text(menu)
        (self.fake / f"on_down_{b}").write_text(menu.replace("› 1", "  1").replace("  2", "› 2"))
        self.bp("answer", tid, "2", "--prompt", prompt["id"])
        self.assertEqual([a[-1] for a in self.rex_calls() if a[0] == "send-key" and b in a], ["down", "enter"])

    def test_a_menu_whose_options_wrap_is_read_and_answered(self):
        self.set_commands(worker=["codex"])
        tid = self.start_task()
        b = self.block(tid)
        screen = self.fake / f"screen_{b}"
        self.bp("_event", b, "blocked", "permission", "Approve bullpen up")
        screen.write_text(WRAPPED_MENU)
        prompt = json.loads(self.bp("prompt", tid).stdout)
        self.assertIn("claim-37635e57aa6a4e28a6a202486573b3a9", prompt["question"])
        self.assertEqual([key for key, _ in prompt["options"]], ["1", "2", "3"])
        self.assertTrue(prompt["options"][1][1].endswith("37635e57aa6a4e28a6a202486573b3a9` (p)"))
        screen.write_text(WRAPPED_MENU.replace("  claim-3", "  claim-4"))
        self.assertNotEqual(self.bp("answer", tid, "3", "--prompt", prompt["id"], ok=False).returncode, 0)
        self.assertFalse([a for a in self.rex_calls() if a[0] == "send-key" and b in a])
        screen.write_text(WRAPPED_MENU.replace("› 1", "  1").replace("  2. Yes", "› 2. Yes"))
        (self.fake / f"on_down_{b}").write_text(WRAPPED_MENU.replace("› 1", "  1").replace("  3. No", "› 3. No"))
        self.bp("answer", tid, "3", "--prompt", prompt["id"])
        self.assertEqual([a[-1] for a in self.rex_calls() if a[0] == "send-key" and b in a], ["down", "enter"])

    def test_news_waits_while_the_rate_limit_menu_shows(self):
        self.bp("up")
        tid = self.start_task()
        self.bp("handoff", "--agent", "codex", "--cold")
        b = self.coordinators()[0]["block"]
        self.assertNotIn("chat", self.coordinators()[0], "its news is typed")
        screen = self.fake / f"screen_{b}"
        screen.write_text("• Ready.\n\n" + RATE_LIMIT_MENU)
        self.assertIsNone(json.loads(self.bp("prompt", "--coordinator", "c1").stdout)["question"])
        before = self.typed()
        self.ask(tid, "Which file?")
        self.bp("_flush")
        self.assertEqual(self.typed(), before)
        self.assertFalse([a for a in self.rex_calls() if a[0] == "send-key" and b in a])
        self.assertIn("Which file?", next((self.tmp / "state").rglob("outbox-*.txt")).read_text())
        (self.fake / f"codex_tui_{b}").touch()
        screen.write_text(EMPTY)
        self.bp("_flush")
        self.assertIn("Which file?", (self.fake / f"codex_sent_{b}").read_text())

    def test_usage_limit_only_holds_codex(self):
        self.bp("up")
        tid = self.bp("add", "Fix", "--brief", "x", "--model", "codex:default").stdout.strip()
        self.bp("start", tid)
        self.bp("_event", self.block(tid), "error", "", "You've hit your usage limit. Try again at 3:00 PM")
        task = self.show(tid)
        self.assertEqual(task["limit"]["scope"], "codex")
        self.assertTrue(task["limit"]["resets"])
        other = self.bp("add", "Other", "--brief", "x").stdout.strip()
        self.bp("start", other)
        self.assertEqual(self.show(other)["status"], "working")
