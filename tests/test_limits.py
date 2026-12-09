"""Usage limits by scope: a model's own limit holds only the agents on that model, the
global one every Claude agent; an old limit.json is the global one; `bullpen limit` shows
them and `--clear` forgets one, continuing what it held."""

import datetime as dt
import json

from support import setUpModule, tearDownModule, BullpenTest


def resets_in(minutes=60):
    when = dt.datetime.now() + dt.timedelta(minutes=minutes)
    return f"{when.hour % 12 or 12}:{when.minute:02d}{'am' if when.hour < 12 else 'pm'}"


def later(hours=1):
    return (dt.datetime.now().astimezone() + dt.timedelta(hours=hours)).isoformat(timespec="seconds")


class LimitScopeTest(BullpenTest):
    def limit_file(self):
        return self.tmp / "state" / "limit.json"

    def start_on(self, model, title="Fix the thing"):
        tid = self.bp("add", title, "--brief", "Make it work.").stdout.strip()
        self.bp("start", tid, "--model", model)
        return tid

    def fable_limit(self):
        """BP-1, on Fable, stops at Fable's limit."""
        self.bp("up")
        tid = self.start_on("fable")
        self.bp("_event", self.block(tid), "error", "", f"You've hit your Fable limit · resets {resets_in()}")
        return tid

    def test_a_fable_limit_holds_a_fable_task_and_not_an_opus_one(self):
        tid = self.fable_limit()
        t = self.show(tid)
        self.assertEqual((t["status"], t["limit"]["scope"]), ("working", "fable"))
        self.assertRegex(t["why"], r"^Fable limit, resets (\w{3} )?\d{1,2}:\d\d [AP]M$")
        self.assertRegex(self.news()[-1], r"^bullpen · BP-1 stopped at Fable's limit, resets .*: nothing to do, it is "
                                          r"continued then\. `bullpen start` refuses tasks on Fable meanwhile")
        self.assertEqual(list(json.loads(self.limit_file().read_text())), ["fable"])
        opus = self.start_on("opus", "On Opus")
        self.assertEqual(self.show(opus)["status"], "working")
        fable = self.bp("add", "On Fable", "--brief", "x").stdout.strip()
        p = self.bp("start", fable, "--model", "claude-fable-5-2", ok=False)
        self.assertRegex(p.stderr, r"Fable's limit is reached \(resets .*[AP]M\)")
        self.assertEqual(self.show(fable)["status"], "todo")
        self.bp("start", fable)
        self.assertEqual(self.show(fable)["status"], "working")

    def test_a_5_hour_limit_holds_every_task(self):
        self.bp("up")
        tid = self.start_on("opus")
        self.bp("_event", self.block(tid), "error", "", f"You've hit your 5-hour limit · resets {resets_in()}")
        self.assertEqual(self.show(tid)["limit"]["scope"], "global")
        for model in ("fable", "sonnet"):
            other = self.bp("add", f"On {model}", "--brief", "x").stdout.strip()
            p = self.bp("start", other, "--model", model, ok=False)
            self.assertIn("The usage limit is reached", p.stderr)

    def test_a_word_that_names_no_model_it_runs_is_the_global_limit(self):
        self.bp("up")
        tid = self.start_on("opus")
        self.bp("_event", self.block(tid), "error", "", f"You've hit your Max plan limit · resets {resets_in()}")
        self.assertEqual(self.show(tid)["limit"]["scope"], "global")
        self.assertEqual(list(json.loads(self.limit_file().read_text())), ["global"])

    def test_an_old_limit_json_is_read_as_global(self):
        self.bp("up")
        self.limit_file().write_text(json.dumps({"at": later(-1), "resets": later(), "text": "You've hit your limit"}))
        tid = self.bp("add", "Next", "--brief", "x").stdout.strip()
        self.assertIn("The usage limit is reached", self.bp("start", tid, "--model", "fable", ok=False).stderr)
        self.assertRegex(self.bp("limit").stdout, r"^global: the usage limit, resets ")

    def test_the_queue_holds_only_the_tasks_on_the_limited_model(self):
        self.bp("up")
        self.limit_file().write_text(json.dumps({"fable": {"at": later(-1), "resets": later(), "text": "x"}}))
        dep = self.done_dependency()
        p = self.bp("add", "On Fable", "--brief", "x", "--after", dep, "--model", "fable")
        self.assertIn("BP-2 can start (BP-1 is accepted already), but Fable's limit is reached (resets", p.stderr)
        self.assertEqual(self.show("BP-2")["status"], "todo")
        p = self.bp("add", "On Opus", "--brief", "x", "--after", dep, "--model", "opus")
        self.assertIn("BP-3 started: BP-1 is accepted already", p.stderr)
        self.assertEqual(self.show("BP-3")["status"], "working")

    def test_limit_shows_the_limits_in_force_and_clear_continues_what_they_held(self):
        tid = self.fable_limit()
        worker = self.block(tid)
        out = self.bp("limit").stdout
        self.assertRegex(out, r"^fable: Fable's limit, resets .* · waiting: \S+ BP-1 · You've hit your Fable limit")
        self.assertIn("Opus's limit isn't noted, so there's nothing to clear", self.bp("limit", "--clear", "opus", ok=False).stderr)
        p = self.bp("limit", "--clear", "Fable")
        self.assertEqual(p.stdout.strip(), "cleared Fable's limit: continued 1 agent (the news names them)")
        self.assertIn((worker, "bullpen · The usage limit has reset. Carry on where you stopped."), self.typed())
        self.assertEqual(self.news()[-1], "bullpen · Fable's limit was cleared: continued BP-1: nothing to do")
        t = self.show(tid)
        self.assertEqual((t["status"], t["why"]), ("working", None))
        self.assertNotIn("limit", t)
        self.assertFalse(self.limit_file().exists())
        self.assertEqual(self.bp("limit").stdout.strip(), "no usage limit is in force")
        self.assertEqual(self.bp("limit", "--clear").stdout.strip(), "no usage limit is noted: nothing to clear")

    def test_clearing_is_the_persons_and_the_chief_asks_them_first(self):
        tid = self.fable_limit()
        said = self.bp_in(self.block(tid), "limit", "--clear", ok=False).stderr
        self.assertIn("not clearing a usage limit: this is BP-1's worker's pane", said)
        self.bp("chief", "up")
        chief = json.loads((self.tmp / "state" / "chief.json").read_text())["block"]
        self.assertIn("fable: Fable's limit", self.bp_in(chief, "limit").stdout)
        out = self.bp_in(chief, "limit", "--clear", "fable", "--reason", "the person said so").stdout
        self.assertIn("Asked the person (A1)", out)
        ask = json.loads((self.tmp / "state" / "chief" / "asks" / "A1.json").read_text())
        self.assertEqual((ask["act"], ask["argv"], ask["rule"], ask["why"]),
                         ("limit", ["--clear", "fable"], "clear-limit", "the person said so"))
        self.assertTrue(self.limit_file().exists())
        self.assertIn("limit", self.show(tid))
        self.bp("chief", "yes", "A1")
        self.assertFalse(self.limit_file().exists())
        self.assertNotIn("limit", self.show(tid))


class AntigravityLimitTest(BullpenTest):
    """Antigravity's own limits, in agy 1.5.27's words: held apart from Claude's, by the model
    they name, and continued once they reset (cli/src/limit_agy.rs)."""

    RULE = "─" * 40

    MODELS = ("gemini-4-neon-high\tGemini 4 Neon (High)\ngemini-4-carbon-high\tGemini 4 Carbon (High)\n"
              "gemini-pro-orchestrator\tOrchestrator (Carbon)\n")

    def setUp(self):
        super().setUp()
        agy = self.fake / "agy"
        agy.write_text(f"#!/bin/sh\n[ \"$1\" = models ] && printf '{self.MODELS}'\n")
        agy.chmod(0o755)
        self.set_commands(worker=[str(agy), "--dangerously-skip-permissions"])
        self.bp("up")

    def limit_file(self):
        return self.tmp / "state" / "limit.json"

    def start(self, *args, title="Fix the thing"):
        tid = self.bp("add", title, "--brief", "Make it work.").stdout.strip()
        self.bp("start", tid, *args)
        return tid

    def stops(self, tid, said, model="Gemini 4 Neon", state="error", msg=""):
        screen = f"  {said}\n\n{self.RULE}\n>\n{self.RULE}\n? for shortcuts      {model} · high\n"
        (self.fake / f"screen_{self.block(tid)}").write_text(screen)
        self.bp("_event", self.block(tid), state, "", msg)

    def conversation(self, tid, steps):
        argv = self.made()[-1]["options"]["command"]
        opening = argv[argv.index("--prompt-interactive") + 1]
        typed = {"type": "USER_INPUT", "source": "USER_EXPLICIT", "created_at": "2026-12-09T08:00:00Z",
                 "content": f"<USER_REQUEST>\n{opening}\n</USER_REQUEST>"}
        logs = self.tmp / "antigravity" / "brain" / "conv-1" / ".system_generated" / "logs"
        logs.mkdir(parents=True, exist_ok=True)
        (logs / "transcript_full.jsonl").write_text("".join(json.dumps(s) + "\n" for s in [typed, *steps]))

    def test_its_quota_holds_its_models_agents_and_no_claude_agent(self):
        tid = self.start("--model", "gemini-4-neon-high")
        self.stops(tid, "Error: You have exhausted your quota on this model. Your quota will reset after 2h30m.")
        t = self.show(tid)
        self.assertEqual((t["status"], t["limit"]["scope"]), ("working", "antigravity:gemini-4-neon"))
        self.assertRegex(t["why"], r"^Antigravity gemini-4-neon limit, resets ")
        self.assertRegex(self.news()[-1], r"^bullpen · BP-1 stopped at Antigravity's gemini-4-neon limit, resets .*: "
                                          r"nothing to do, it is continued then\. `bullpen start` refuses Antigravity's "
                                          r"tasks on gemini-4-neon meanwhile")
        held = self.bp("add", "On Neon", "--brief", "x").stdout.strip()
        p = self.bp("start", held, "--model", "gemini-4-neon-low", ok=False)
        self.assertIn("Antigravity's gemini-4-neon limit is reached", p.stderr)
        self.assertEqual(self.show(self.start("--model", "gemini-4-carbon-high", title="On Carbon"))["status"],
                         "working")
        self.set_commands(worker=["claude"])
        self.assertEqual(self.show(self.start(title="On Claude"))["status"], "working")
        self.assertIn("cleared Antigravity's gemini-4-neon limit: continued 1 agent",
                      self.bp("limit", "--clear", "antigravity:gemini-4-neon").stdout)
        self.assertIn((self.block(tid), "bullpen · The usage limit has reset. Carry on where you stopped."),
                      self.typed())

    def test_a_rolling_limit_with_no_time_resets_within_five_hours_and_its_footer_names_the_model(self):
        tid = self.start()
        self.stops(tid, "5-hour usage limit reached", model="Gemini 4 Carbon")
        lim = json.loads(self.limit_file().read_text())["antigravity:gemini-4-carbon"]
        self.bp("limit", "--clear")
        self.stops(tid, "Error: You have exhausted your quota on this model.", model="Orchestrator (Carbon)")
        self.assertEqual(list(json.loads(self.limit_file().read_text())), ["antigravity:gemini-pro-orchestrator"])
        self.bp("limit", "--clear")
        self.stops(tid, "Error (429): Resource has been exhausted (e.g. check quota).", model="Orchestrator (Argon)")
        self.assertEqual(list(json.loads(self.limit_file().read_text())), ["antigravity"])
        hours = (dt.datetime.fromisoformat(lim["resets"]) - dt.datetime.now().astimezone()).total_seconds() / 3600
        self.assertTrue(4.9 < hours <= 5, hours)

    def test_the_error_its_conversation_ends_with_is_read_before_its_screen(self):
        tid = self.start()
        self.conversation(tid, [{"type": "ERROR_MESSAGE", "source": "SYSTEM", "created_at": "2026-12-09T08:01:00Z",
                                 "error": "Resource has been exhausted (e.g. check quota). Retry in 45s."}])
        self.stops(tid, "Nothing about a limit here.")
        t = self.show(tid)
        self.assertEqual((t["limit"]["scope"], t["limit"]["text"]),
                         ("antigravity:gemini-4-neon", "Resource has been exhausted (e.g. check quota). Retry in 45s."))

    def test_an_error_that_isnt_a_limit_is_none(self):
        tid = self.start()
        self.conversation(tid, [{"type": "ERROR_MESSAGE", "created_at": "2026-12-09T08:01:00Z",
                                 "error": "The stream was interrupted. Please continue the task you were working on."}])
        self.stops(tid, "Something else went wrong.")
        self.assertNotIn("limit", self.show(tid))
        self.assertFalse(self.limit_file().exists())

    def test_a_turn_that_only_names_or_quotes_its_limit_words_isnt_at_a_limit(self):
        tid = self.start(title="Detect usage limit reached")
        answer = ("  I made bullpen read agy's errors, like You have exhausted your quota on this model.\n"
                  "  and 5-hour usage limit reached, out of quota, and Resource has been exhausted.")
        for state in ("done", "idle", "error"):
            self.stops(tid, answer, state=state, msg="Detecting usage limit reached")
            self.assertNotIn("limit", self.show(tid), state)
        self.assertFalse(self.limit_file().exists())
        self.stops(tid, "Error: You have exhausted your quota on this model.", state="done")
        self.assertFalse(self.limit_file().exists(), "a turn that finished isn't read off its screen")

