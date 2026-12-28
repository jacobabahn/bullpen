"""OpenCode (`opencode` 2.5.1) as a coordinator, worker or reviewer, by fakes and by what it
has been seen to draw (cli/src/screen/tests/input/opencode_*): opencode itself is never run."""

import datetime as dt
import json
import re
import sqlite3
import shutil
import subprocess
import unittest
from pathlib import Path

from support import ROOT, setUpModule, tearDownModule, BULLPEN, BullpenTest, sh

SCREENS = ROOT / "cli" / "src" / "screen" / "tests" / "input"
OPENCODE = ["opencode", "--standalone", "--auto"]
DRIVE = """
import plugin from "./bullpen.mjs";
const hooks = {}, prompts = [];
const ctx = {
  session: {
    hook: async (name, fn) => { hooks[name] = fn; },
    get: async ({ sessionID }) => (sessionID === "ses_child" ? { parentID: "ses_a" } : {}),
    context: async () => [{ type: "assistant", finish: "stop", content: [{ type: "text", text: "Done." }] }],
    prompt: async (p) => { prompts.push(p); },
  },
  event: { subscribe: () => ({ [Symbol.asyncIterator]: () => ({ next: () => new Promise(() => {}) }) }) },
};
await plugin.setup(ctx);
for (const sessionID of ["ses_a", "ses_a", "ses_child", "ses_a", "ses_a"]) {
  await hooks["experimental.idle"]({ sessionID, background: [] });
}
console.log(JSON.stringify(prompts));
"""
SESSION = re.compile(r"^ses_[0-9a-f]{12}[0-9A-Za-z]{14}$")


def screen(name):
    return (SCREENS / name).read_bytes().decode()


def fake_opencode(test):
    """An `opencode` on PATH that only says its version, as doctor asks: never the person's."""
    program = test.fake / "opencode"
    program.write_text("#!/bin/sh\necho 'opencode v2.5.1'\n")
    program.chmod(0o755)
    test.env["PATH"] = f"{test.fake}:{test.env['PATH']}"


class OpenCodeTest(BullpenTest):
    def setUp(self):
        super().setUp()
        fake_opencode(self)
        self.bp("config", "--agent", "opencode")

    def coordinator_run(self):
        return [a for a in self.rex_calls() if a[0] == "run"][-1]

    def last_argv(self):
        return self.made()[-1]["options"]["command"]

    def excluded(self):
        return (self.repo / ".git" / "info" / "exclude").read_text()

    def plugin_hooks(self, top):
        text = (Path(top) / ".opencode" / "plugins" / "bullpen.js").read_text()
        line = next(l for l in text.splitlines() if l.startswith("const HOOKS = "))
        return json.loads(line[len("const HOOKS = "):].rstrip(";"))

    def test_config_agent_opencode_sets_the_commands_and_claude_puts_them_back(self):
        cfg = json.loads(self.bp("config", "--json").stdout)
        for key in ("worker", "reviewer", "coordinator_cmd"):
            self.assertEqual(cfg[key], OPENCODE, key)
        self.assertEqual(cfg["tour"][0], "claude")
        self.bp("config", "--agent", "claude")
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["worker"][0], "claude")
        p = self.bp("config", "--agent", "opencode", "--news", "monitor", ok=False)
        self.assertIn("needs Claude Code's Monitor tool, and this repo's coordinator is OpenCode:", p.stderr)

    def test_the_coordinator_starts_in_a_session_bullpen_picked_with_its_guide_in_its_prompt(self):
        self.bp("up")
        run = self.coordinator_run()
        argv = run[run.index("--") + 1:]
        self.assertEqual(Path(argv[0]).name, "opencode")
        self.assertEqual(argv[1:3], ["--standalone", "--auto"])
        session = argv[argv.index("--session") + 1]
        self.assertRegex(session, SESSION)
        prompt = argv[argv.index("--prompt") + 1]
        self.assertIn("You are the bullpen coordinator", prompt)
        self.assertIn("Your guide follows", prompt)
        for flag in ("-n", "--append-system-prompt", "--session-id", "--model"):
            self.assertNotIn(flag, argv)
        env = run[:run.index("--")]
        db = str(self.tmp / "state" / "opencode" / "opencode.db")
        self.assertIn(f"OPENCODE_DB={db}", env)
        self.assertFalse(any(e.startswith("OPENCODE_CONFIG_CONTENT") for e in env))
        c = self.coordinators()[0]
        self.assertEqual((c.get("agent"), c.get("chat")), ("opencode", session))

    def coordinators(self):
        return json.loads(next((self.tmp / "state").rglob("config.json")).read_text())["coordinators"]

    def test_a_worker_starts_in_its_session_with_the_plugin_in_its_worktree(self):
        tid = self.start_task()
        argv = self.last_argv()
        session = argv[argv.index("--session") + 1]
        self.assertRegex(session, SESSION)
        self.assertIn("--standalone", argv)
        first = argv[argv.index("--prompt") + 1]
        self.assertIn(f"You are the worker for bullpen task {tid}", first)
        self.assertNotIn("-n", argv)
        t = self.show(tid)
        self.assertEqual((t["agent"], t["chat"], t["stop_hook"]), ("opencode", session, "opencode"))
        wt = Path(t["worktree"])
        self.assertEqual(self.made()[-1]["options"]["env"]["OPENCODE_DB"], str(self.tmp / "state" / "opencode" / "opencode.db"))
        hooks = self.plugin_hooks(wt)
        self.assertEqual(list(hooks), ["bullpen-worker-stop"])
        self.assertIn("_worker_stop", hooks["bullpen-worker-stop"]["idle"])
        self.assertIn("_agy_turn", hooks["bullpen-worker-stop"]["turn"])
        self.assertIn("/.opencode/plugins/bullpen.js", self.excluded())
        self.assertEqual(sh("git", "status", "--porcelain", cwd=wt), "")
        self.assertFalse((wt / ".claude" / "settings.local.json").exists())
        self.assertIn("don't write to OpenCode's memory or settings", self.full_brief(tid))
        _, lines = self.doctor()
        self.assertEqual(lines["workers"][0], "ok")
        (wt / ".opencode" / "plugins" / "bullpen.js").unlink()
        _, lines = self.doctor()
        self.assertEqual(lines["workers"][0], "FAIL")
        self.bp("doctor", "--fix", ok=False)
        self.assertIn("bullpen-worker-stop", self.plugin_hooks(wt))

    def idle(self, cmd, wt, **turn):
        p = subprocess.run(
            ["sh", "-c", cmd], input=json.dumps({"agent": "opencode", **turn}),
            env=self.env, text=True, capture_output=True, cwd=str(wt),
        )
        self.assertEqual((p.returncode, p.stdout), (0, "{}\n"))

    def test_its_turn_end_says_what_it_waits_on_and_what_it_asked(self):
        tid = self.start_task()
        t = self.show(tid)
        wt, blk = Path(t["worktree"]), t["block"]
        cmd = self.plugin_hooks(wt)["bullpen-worker-stop"]["idle"]
        self.bp("_event", blk, "working", "", "Testing")
        shell = {"kind": "shell", "command": "cargo test", "sessionID": t["chat"]}
        sub = {"kind": "subagent", "childSessionID": "ses_c", "agent": "general", "description": "Look"}
        self.idle(cmd, wt, sessionID=t["chat"], background=[shell, sub], said="Waiting on tests.", finish="stop")
        self.bp("_event", blk, "idle", "", "")
        self.assertEqual(self.show(tid)["status"], "working")
        self.assertEqual(self.show(tid)["job"]["what"], "cargo test")
        self.bp("_event", blk, "working", "", "Thinking")
        self.idle(cmd, wt, sessionID=t["chat"], background=[], said="Which port should it listen on?", finish="stop")
        self.bp("_event", blk, "idle", "", "")
        self.assertEqual(self.show(tid)["status"], "triage")
        self.assertIn("Which port should it listen on?", self.news()[-1])

    def session_db(self, session, messages):
        db = self.tmp / "state" / "opencode" / "opencode.db"
        db.parent.mkdir(parents=True, exist_ok=True)
        c = sqlite3.connect(db)
        c.execute("CREATE TABLE IF NOT EXISTS session_v2 (id TEXT PRIMARY KEY, directory TEXT, time_updated INTEGER)")
        c.execute("CREATE TABLE IF NOT EXISTS session_message (id TEXT PRIMARY KEY, session_id TEXT, type TEXT, seq INTEGER,"
                  " time_created INTEGER, time_updated INTEGER, data TEXT)")
        c.execute("INSERT OR REPLACE INTO session_v2 VALUES (?, ?, ?)", (session, str(self.repo), 0))
        for seq, (kind, ms) in enumerate(messages):
            c.execute("INSERT OR REPLACE INTO session_message VALUES (?, ?, ?, ?, ?, ?, ?)",
                      (f"msg_{seq}", session, kind, seq, ms, ms, json.dumps({"time": {"created": ms}})))
        c.commit()
        c.close()
        return db / session

    def test_its_turn_has_run_since_its_sessions_first_message_after_its_last_idle(self):
        tid = self.start_task()
        t = self.show(tid)
        (self.fake / f"status_{t['block']}.json").write_text(json.dumps({"state": "working", "app": "opencode"}))
        (self.fake / f"screen_{t['block']}").write_text(screen("opencode_working_shell.txt"))
        now = int(dt.datetime.now(dt.timezone.utc).timestamp() * 1000)
        session = self.session_db(t["chat"], [("user", now - 600_000), ("idle", now - 500_000), ("user", now - 90_000)])
        secs = json.loads(self.bp("_turn", tid, "--transcript", str(session)).stdout)["secs"]
        self.assertTrue(88 <= secs <= 120, secs)
        self.session_db(t["chat"], [("user", now - 600_000), ("idle", now - 500_000), ("user", now - 90_000), ("idle", now)])
        self.assertIsNone(json.loads(self.bp("_turn", tid, "--transcript", str(session)).stdout)["secs"])

    @unittest.skipUnless(shutil.which("node"), "needs node to run the plugin")
    def test_the_plugin_has_a_turn_go_on_once_and_only_the_turn_it_asked_for_says_so(self):
        tid = self.start_task()
        text = (Path(self.show(tid)["worktree"]) / ".opencode" / "plugins" / "bullpen.js").read_text()
        given = self.tmp / "idle.jsonl"
        hook = f"cat >> {given}; echo >> {given}; echo '{json.dumps({'decision': 'continue', 'reason': 'Go on.'})}'"
        here = self.tmp / "plugin"
        here.mkdir()
        hooks = json.dumps({"test": {"idle": hook}})
        (here / "bullpen.mjs").write_text(re.sub(r"(?m)^const HOOKS = .*;$", lambda _: f"const HOOKS = {hooks};", text))
        (here / "drive.mjs").write_text(DRIVE)
        p = subprocess.run(["node", "drive.mjs"], cwd=here, text=True, capture_output=True, timeout=30)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(json.loads(p.stdout), [{"sessionID": "ses_a", "text": "Go on."}] * 2)
        turns = [json.loads(l) for l in given.read_text().splitlines() if l.strip()]
        self.assertEqual([(t["sessionID"], t["continued"], t["said"]) for t in turns],
                         [("ses_a", False, "Done."), ("ses_a", True, "Done."), ("ses_a", False, "Done."),
                          ("ses_a", True, "Done.")])

    def test_resume_goes_on_in_its_own_session(self):
        tid = self.start_task()
        session = self.show(tid)["chat"]
        block = self.block(tid)
        (self.fake / "alive" / block).unlink()
        self.bp("_gone", block)
        self.bp("resume", tid)
        argv = self.last_argv()
        self.assertEqual(argv[argv.index("--session") + 1], session)
        self.assertNotIn("--resume", argv)
        self.assertNotIn("--continue", argv)

    def enters(self, block):
        return [c for c in self.rex_calls() if c[0] == "send-key" and block in c and c[-1] == "enter"]

    def test_resume_presses_enter_on_its_message_which_opencode_leaves_in_its_box(self):
        first = next_block(self.fake)
        tid = self.start_task()
        self.assertEqual(self.enters(first), [], "a new session sends its --prompt itself")
        t = self.show(tid)
        write_session(self.tmp, t["chat"], [("user", ms_now() - 60_000, {"text": "Go."}),
                                            ("idle", ms_now() - 50_000, {"outcome": "succeeded"})])
        (self.fake / "alive" / t["block"]).unlink()
        self.bp("_gone", t["block"])
        block = next_block(self.fake)
        (self.fake / f"screen_{block}").write_text(screen("opencode_idle_draft.txt"), newline="")
        (self.fake / f"on_enter_{block}").write_text(screen("opencode_idle.txt"), newline="")
        self.bp("resume", tid)
        self.assertEqual(self.show(tid)["block"], block)
        self.assertEqual(self.enters(block), [["send-key", "-s", "session:1", "-b", block, "enter"]])

    def test_a_model_goes_to_its_config_and_claudes_names_never_reach_it(self):
        self.bp("config", "--worker-model", "opus")
        tid = self.start_task()
        options = self.made()[-1]["options"]
        self.assertNotIn("OPENCODE_CONFIG_CONTENT", options["env"])
        self.assertNotIn("--model", options["command"])
        self.assertIsNone(self.show(tid).get("model"))
        self.bp("config", "--worker-model", "opencode/big-pickle")
        tid2 = self.bp("add", "Another", "--brief", "x").stdout.strip()
        self.bp("start", tid2)
        options = self.made()[-1]["options"]
        self.assertEqual(json.loads(options["env"]["OPENCODE_CONFIG_CONTENT"]), {"model": "opencode/big-pickle"})
        self.assertNotIn("--model", options["command"])
        self.assertEqual(self.show(tid2)["model"], "opencode/big-pickle")

    def test_its_reviewer_starts_in_a_session_of_its_own(self):
        tid = self.start_task()
        worker = self.show(tid)["chat"]
        self.commit_and_ready(tid)
        argv = self.last_argv()
        session = argv[argv.index("--session") + 1]
        self.assertRegex(session, SESSION)
        self.assertNotEqual(session, worker)
        self.assertIn(f"You are the reviewer for bullpen task {tid}", argv[argv.index("--prompt") + 1])
        r = self.show(tid)["review"]
        self.assertEqual((r["agent"], r["chat"]), ("opencode", session))

    def test_news_by_wake_is_its_plugins_in_the_repository_and_goes_with_it(self):
        self.bp("config", "--news", "wake")
        hooks = self.plugin_hooks(self.repo)
        self.assertIn("_opencode_stop", hooks["bullpen-news-wake"]["idle"])
        self.assertFalse((self.repo / ".claude" / "settings.local.json").exists())
        self.assertIn("/.opencode/plugins/bullpen.js", self.excluded())
        _, lines = self.doctor()
        self.assertEqual(lines["news"], ("ok", "by wake: the hook is in .opencode/plugins/bullpen.js (Stop)"))
        self.assertIn("with your shell tool's\n`background` set", self.bp("guide").stdout)
        env = {**self.env, "REX_BLOCK": "blk1"}
        self.bp("up")
        turn = {"agent": "opencode", "sessionID": "ses_c1", "background": [], "said": "Ready.", "finish": "stop"}
        p = subprocess.run([str(BULLPEN), "_opencode_stop"], cwd=self.repo, env=env, input=json.dumps(turn),
                           text=True, capture_output=True, check=True)
        reply = json.loads(p.stdout)
        self.assertEqual(reply["decision"], "continue")
        self.assertIn("news --wait` with your shell tool's `background` set", reply["reason"])
        for again in ({"continued": True}, {"finish": "error"}):
            p = subprocess.run([str(BULLPEN), "_opencode_stop"], cwd=self.repo, env=env,
                               input=json.dumps({**turn, **again}), text=True, capture_output=True, check=True)
            self.assertEqual(json.loads(p.stdout), {}, again)
        self.bp("config", "--news", "type")
        self.assertFalse((self.repo / ".opencode").exists())
        self.assertNotIn(".opencode", self.excluded())


class OpenCodePromptsTest(BullpenTest):
    def setUp(self):
        super().setUp()
        fake_opencode(self)
        self.bp("config", "--agent", "opencode")
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        self.bp("_event", self.blk, "blocked", "question", "Input needs response")

    def put(self, text, name="screen"):
        (self.fake / f"{name}_{self.blk}").write_text(text, newline="")

    def keys(self):
        return [c[c.index("-b") + 2:] for c in self.rex_calls() if c[0] == "send-key" and self.blk in c]

    def sent(self):
        return [c[-1] for c in self.rex_calls() if c[0] == "send" and self.blk in c and "--submit" not in c]

    def prompt(self):
        return json.loads(self.bp("prompt", self.tid, "--json").stdout)

    def test_a_question_is_answered_by_its_digit_alone(self):
        self.put(screen("opencode_ask.vt"))
        p = self.prompt()
        self.assertEqual((p["question"], p["several"]), ("Which color do you prefer?", False))
        self.assertEqual(p["options"], [["1", "Red"], ["2", "Blue"], ["3", "Green"]])
        out = self.bp("answer", self.tid, "2", "--prompt", p["id"]).stdout
        self.assertEqual(out, f"answered {self.tid}'s worker: 2 (Blue)\n")
        self.assertEqual(self.sent(), ["2"])
        self.assertEqual(self.keys(), [])

    def test_several_are_checked_then_submitted_from_its_submit_page(self):
        self.put(screen("opencode_ask_several.txt"))
        p = self.prompt()
        self.assertEqual((p["several"], p["checked"]), (True, []))
        self.put(screen("opencode_ask_several.txt").replace("1. [ ] Apple", "1. [✓] Apple"), "on_1")
        self.put(screen("opencode_ask_toggled.txt"), "on_3")
        self.put(screen("opencode_ask_submit.txt"), "on_tab")
        out = self.bp("answer", self.tid, "1,3", "--prompt", p["id"]).stdout
        self.assertEqual(out, f"answered {self.tid}'s worker: 1,3 (Apple, Cherry)\n")
        self.assertEqual(self.keys(), [["1"], ["3"], ["tab"], ["enter"]])

    def test_a_permission_moves_right_to_its_button_and_confirms_once_it_shows_there(self):
        allow = screen("opencode_permission.vt")
        self.put(allow)
        p = self.prompt()
        self.assertEqual(p["options"], [["1", "Allow once"], ["2", "Always allow"], ["3", "Reject"]])
        reject = allow.replace("\x1b[48;2;35;52;75m Allow once \x1b[48;2;32;32;32m  Always allow   Reject",
                               " Allow once   Always allow   \x1b[48;2;35;52;75mReject\x1b[48;2;32;32;32m")
        self.put(reject, "on_right")
        self.bp("answer", self.tid, "3", "--prompt", p["id"])
        self.assertEqual(self.keys(), [["right"], ["right"], ["enter"]])

    def test_a_message_waits_while_a_menu_is_up_and_a_draft_holds_it(self):
        self.put(screen("opencode_ask.txt"))
        out = self.bp("tell", self.tid, "hello", ok=False)
        self.assertNotEqual(out.returncode, 0)
        self.assertEqual(self.sent(), [])


def next_block(fake):
    """The block the fake Rex makes next."""
    reg = fake / "reg.json"
    return f"blk{len(json.loads(reg.read_text())['blocks']) + 1 if reg.exists() else 1}"


def ms_now():
    return int(dt.datetime.now(dt.timezone.utc).timestamp() * 1000)


def write_session(tmp, session, messages, directory="/r"):
    """Bullpen's OpenCode database with the session's messages, as (type, ms, data)."""
    db = tmp / "state" / "opencode" / "opencode.db"
    db.parent.mkdir(parents=True, exist_ok=True)
    c = sqlite3.connect(db)
    c.execute("CREATE TABLE IF NOT EXISTS session_v2 (id TEXT PRIMARY KEY, directory TEXT, time_updated INTEGER)")
    c.execute("CREATE TABLE IF NOT EXISTS session_message (id TEXT PRIMARY KEY, session_id TEXT, type TEXT, seq INTEGER,"
              " time_created INTEGER, time_updated INTEGER, data TEXT)")
    c.execute("INSERT OR REPLACE INTO session_v2 VALUES (?, ?, ?)", (session, directory, 0))
    c.execute("DELETE FROM session_message WHERE session_id = ?", (session,))
    for seq, (kind, ms, data) in enumerate(messages):
        c.execute("INSERT INTO session_message VALUES (?, ?, ?, ?, ?, ?, ?)",
                  (f"msg_{session}_{seq}", session, kind, seq, ms, ms, json.dumps({"time": {"created": ms}, **data})))
    c.commit()
    c.close()


class OpenCodeSteerTest(BullpenTest):
    """`tell --now` to an OpenCode worker: the Enter that typed it steered it in, nothing more
    is pressed, and it's taken once its session has it (cli/src/host/steer.rs)."""

    WORDS = "Also, at the end, say the word BANANA."

    def setUp(self):
        super().setUp()
        fake_opencode(self)
        self.bp("config", "--agent", "opencode")
        self.tid = self.start_task()
        t = self.show(self.tid)
        self.blk, self.chat = t["block"], t["chat"]
        (self.fake / f"status_{self.blk}.json").write_text(json.dumps({"state": "working", "app": "opencode"}))
        self.put(screen("opencode_working_shell.txt"))

    def put(self, text):
        (self.fake / f"screen_{self.blk}").write_text(text, newline="")

    def session(self, *typed):
        now = ms_now()
        rows = [("user", now - 60_000, {"text": "Run the tests."}), *(("user", now, {"text": w}) for w in typed)]
        write_session(self.tmp, self.chat, rows)

    def keys(self):
        return [c for c in self.rex_calls() if c[0] == "send-key" and self.blk in c]

    def test_a_message_its_session_has_is_taken_in_now(self):
        self.session(self.WORDS)
        out = self.bp("tell", self.tid, "--now", self.WORDS).stdout
        self.assertEqual(out, f"sent to {self.tid}, and taken in now\n")
        self.assertEqual(self.keys(), [["send-key", "-s", "session:1", "-b", self.blk, "enter"]], "typing it alone")

    def test_one_its_session_hasnt_yet_waits_for_its_next_step(self):
        self.session()
        out = self.bp("tell", self.tid, "--now", self.WORDS).stdout
        self.assertEqual(out, f"queued for {self.tid}: OpenCode takes it in at its next step, once what it runs now ends\n")
        self.assertEqual(len(self.keys()), 1, "typing it alone")

    def test_queued_is_one_its_pane_shows_and_its_session_hasnt_yet(self):
        self.put(screen("opencode_steered.txt"))
        self.session()
        out = self.bp("tell", self.tid, "--now", "--queued", self.WORDS).stdout
        self.assertIn(f"queued for {self.tid}: OpenCode takes it in at its next step", out)
        self.session(self.WORDS)
        p = self.bp("tell", self.tid, "--now", "--queued", self.WORDS, ok=False)
        self.assertIn("doesn't show that as queued (it may have been taken in", p.stderr)
        self.session()
        p = self.bp("tell", self.tid, "--now", "--queued", "Words it never showed", ok=False)
        self.assertIn("doesn't show that as queued", p.stderr)
        self.assertEqual(self.keys(), [])

    def test_nothing_is_sent_while_a_menu_is_up(self):
        self.put(screen("opencode_ask.txt"))
        self.session()
        p = self.bp("tell", self.tid, "--now", "--queued", self.WORDS, ok=False)
        self.assertIn("not sent now, so it's still queued", p.stderr)
        self.assertIn("it's at a prompt, which comes first", p.stderr)
        p = self.bp("tell", self.tid, "--now", self.WORDS, ok=False)
        self.assertIn("nothing was sent", p.stderr)
        self.assertEqual(self.keys(), [])


class OpenCodeLimitTest(BullpenTest):
    """OpenCode's limits, read from its session as opencode 2.5.1 wrote its free gateway's
    refusal (core/src/chat/tests/fixtures/opencode-2.5.1/limit-free-tier.json)."""

    MODEL = {"id": "deepseek-v4.1-flash-free", "providerID": "opencode"}
    ERROR = {"type": "provider.free-limit", "status": 429, "retryAfterMs": 9689000,
             "message": "Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, "
                        "or switch models."}

    def setUp(self):
        super().setUp()
        fake_opencode(self)
        self.bp("config", "--agent", "opencode")

    def limit_file(self):
        return self.tmp / "state" / "limit.json"

    def refused(self, tid, at):
        rows = [("user", at - 300, {"text": "Fix it."}),
                ("assistant", at - 200, {"model": self.MODEL, "finish": "error", "error": self.ERROR}),
                ("idle", at, {"outcome": "failed", "error": self.ERROR})]
        write_session(self.tmp, self.show(tid)["chat"], rows)

    def test_a_refused_turn_holds_its_model_until_its_retry_after_and_then_goes_on(self):
        self.bp("config", "--worker-model", "opencode/deepseek-v4.1-flash-free")
        tid = self.start_task()
        at = ms_now()
        self.refused(tid, at)
        self.bp("_event", self.block(tid), "idle", "", "")
        t = self.show(tid)
        scope = "opencode:opencode/deepseek-v4.1-flash-free"
        self.assertEqual((t["status"], t["limit"]["scope"]), ("working", scope))
        self.assertTrue(t["limit"]["text"].startswith("Free usage limit reached."))
        resets = dt.datetime.fromisoformat(t["limit"]["resets"]).timestamp()
        self.assertAlmostEqual(resets, (at + 9689000) / 1000, delta=1)
        self.assertRegex(t["why"], r"^OpenCode opencode/deepseek-v4\.1-flash-free limit, resets ")
        self.assertRegex(self.news()[-1], r"stopped at OpenCode's opencode/deepseek-v4\.1-flash-free limit, resets .*: "
                                          r"nothing to do, it is continued then\. `bullpen start` refuses OpenCode's "
                                          r"tasks on opencode/deepseek-v4\.1-flash-free meanwhile")
        held = self.bp("add", "Another", "--brief", "x").stdout.strip()
        p = self.bp("start", held, ok=False)
        self.assertIn("OpenCode's opencode/deepseek-v4.1-flash-free limit is reached", p.stderr)
        self.bp("config", "--worker-model", "opencode/big-pickle")
        self.assertEqual(self.show(self.start_task())["status"], "working")
        self.assertIn("continued 1 agent", self.bp("limit", "--clear", scope).stdout)
        self.assertIn((self.block(tid), "bullpen · The usage limit has reset. Carry on where you stopped."),
                      self.typed())

    def test_a_turn_that_failed_otherwise_or_was_continued_is_no_limit(self):
        tid = self.start_task()
        at = ms_now()
        error = {"type": "provider.error", "status": 500, "message": "Internal error"}
        write_session(self.tmp, self.show(tid)["chat"], [("user", at - 300, {"text": "Fix it."}),
                                                       ("idle", at, {"outcome": "failed", "error": error})])
        self.bp("_event", self.block(tid), "idle", "", "")
        self.assertNotIn("limit", self.show(tid))
        self.refused(tid, at)
        write_session(self.tmp, self.show(tid)["chat"], [
            ("user", at - 300, {"text": "Fix it."}), ("idle", at - 100, {"outcome": "failed", "error": self.ERROR}),
            ("user", at, {"text": "bullpen · The usage limit has reset. Carry on where you stopped."})])
        self.bp("_event", self.block(tid), "idle", "", "")
        self.assertNotIn("limit", self.show(tid))
        self.assertFalse(self.limit_file().exists())


class OpenCodeRestartTest(BullpenTest):
    """A Rex restart, `handoff` and `doctor` with OpenCode coordinators (docs/opencode.md,
    A Rex restart)."""

    RULES = ROOT / "cli" / "src" / "doctor" / "tests" / "rex_config_check.json"

    def runs(self):
        return [a[a.index("--") + 1:] for a in self.rex_calls() if a[0] == "run"]

    def test_a_coordinator_rex_brought_back_bare_starts_again_in_its_session(self):
        self.bp("config", "--agent", "opencode")
        self.bp("up")
        first = self.runs()[-1]
        session = first[first.index("--session") + 1]
        (self.fake / "shell_blk1").write_text("")
        self.bp("up")
        again = self.runs()[-1]
        self.assertEqual(again[again.index("--session") + 1], session)
        said = again[again.index("--prompt") + 1]
        self.assertTrue(said.startswith("Rex was restarted and came back without you"), said)
        self.assertNotIn("Your guide follows", said)
        self.assertIn("--standalone", again)
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual((cfg["coordinators"][0]["chat"], cfg["coordinators"][0]["agent"]), (session, "opencode"))

    def test_a_coordinator_started_again_in_its_session_has_its_message_sent(self):
        self.bp("config", "--agent", "opencode")
        self.bp("up")
        first = self.runs()[-1]
        write_session(self.tmp, first[first.index("--session") + 1], [("user", ms_now() - 60_000, {"text": "Go."})])
        (self.fake / "shell_blk1").write_text("")
        block = next_block(self.fake)
        (self.fake / f"screen_{block}").write_text(screen("opencode_idle_draft.txt"), newline="")
        (self.fake / f"on_enter_{block}").write_text(screen("opencode_idle.txt"), newline="")
        self.bp("up")
        enters = [c for c in self.rex_calls() if c[0] == "send-key" and c[-1] == "enter"]
        self.assertEqual(enters, [["send-key", "-s", "session:1", "-b", block, "enter"]])

    def test_handoff_to_opencode_and_back_resumes_its_own_session(self):
        self.env["CLAUDE_CONFIG_DIR"] = str(self.tmp / "claude")
        self.bp("up")
        out = self.bp("handoff", "--agent", "opencode", "--cold").stdout
        self.assertIn("c1 handed from claude to opencode: in a new conversation", out)
        split = [a for a in self.rex_calls() if a[0] == "split"][-1]
        argv = split[split.index("--") + 1:]
        self.assertEqual(Path(argv[0]).name, "opencode")
        session = argv[argv.index("--session") + 1]
        self.assertRegex(session, SESSION)
        self.assertIn("You take c1's place from claude", argv[argv.index("--prompt") + 1])
        self.assertIn(f"OPENCODE_DB={self.tmp / 'state' / 'opencode' / 'opencode.db'}", split)
        c = self.coordinators()[0]
        self.assertEqual((c["agent"], c["chat"]), ("opencode", session))
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["coordinator_cmd"], OPENCODE)
        enters = lambda: [c for c in self.rex_calls() if c[0] == "send-key" and c[-1] == "enter"]  # noqa: E731
        self.assertEqual(enters(), [], "a new session sends its --prompt itself")
        self.bp("handoff", "--back", "--cold")
        write_session(self.tmp, session, [("user", ms_now() - 60_000, {"text": "Go."})])
        block = next_block(self.fake)
        (self.fake / f"screen_{block}").write_text(screen("opencode_idle_draft.txt"), newline="")
        (self.fake / f"on_enter_{block}").write_text(screen("opencode_idle.txt"), newline="")
        self.bp("handoff", "--agent", "opencode", "--cold")
        split = [a for a in self.rex_calls() if a[0] == "split"][-1]
        argv = split[split.index("--") + 1:]
        self.assertEqual(argv[argv.index("--session") + 1], session)
        self.assertIn("While you were away", argv[argv.index("--prompt") + 1])
        self.assertEqual(argv.count("--prompt"), 1)
        self.assertEqual(enters(), [["send-key", "-s", "session:1", "-b", block, "enter"]])

    def test_handoff_goes_cold_when_its_session_ended_at_a_limit(self):
        self.bp("config", "--agent", "opencode")
        self.bp("up")
        self.env["BULLPEN_HANDOFF_WAIT"] = "20"
        c = self.coordinators()[0]
        at = ms_now()
        error = OpenCodeLimitTest.ERROR
        write_session(self.tmp, c["chat"], [("user", at - 300, {"text": "Go."}),
                                            ("idle", at, {"outcome": "failed", "error": error})])
        self.bp("handoff", "--agent", "claude")
        c = self.coordinators()[0]
        self.assertEqual(c["handoff"]["how"], "cold")
        self.assertTrue(c["handoff"]["why"].startswith("it is at its usage limit: Free usage limit reached."))

    def coordinators(self):
        return json.loads(self.bp("config", "--json").stdout)["coordinators"]

    def test_doctor_says_when_rex_wont_bring_them_back(self):
        fake_opencode(self)
        _, lines = self.doctor()
        self.assertEqual(lines["restarts"], ("--", "no agent here runs opencode"))
        self.bp("config", "--agent", "opencode")
        _, lines = self.doctor()
        self.assertEqual(lines["restarts"][0], "--")
        rules = json.loads(self.RULES.read_text())
        (self.fake / "config_check.json").write_text(json.dumps({"resume_rules": rules["resume_rules"][:1]}))
        _, lines = self.doctor()
        mark, text = lines["restarts"]
        self.assertEqual(mark, "WARN")
        self.assertIn("Add the detect rule in docs/opencode.md (A Rex restart) to your Rex config", text)
        (self.fake / "config_check.json").write_text(json.dumps(rules))
        _, lines = self.doctor()
        self.assertEqual(lines["restarts"],
                         ("ok", "Rex brings them back after a restart, by your rule opencode-bullpen"))
