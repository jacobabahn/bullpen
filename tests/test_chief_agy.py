"""The chief on Antigravity (`agy`), beside Claude Code (cli/src/chief/agy.rs): the command
line it starts with, its folder's hooks (its tools that write files refused, its Stop),
its acts held as Claude Code's are, its news by `chief news --wait`, what changed in its
guide, and switching it back to Claude Code. agy itself is never run: the fake Rex keeps
what it was asked to start."""

import datetime as dt
import json
import subprocess
import time

from support import setUpModule, tearDownModule, BullpenTest, BULLPEN  # noqa: F401
from test_wake import give_input

AGY = ["agy", "--model", "gemini-4-neon"]
SKIP = "--dangerously-skip-permissions"
CANT = "that isn't the chief's to do"
QUIET = "AGY_CLI_BACKGROUND_TASK_IDLE_NUDGE_SECONDS=31536000"


class ChiefAgyTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.global_config(chief_cmd=AGY)

    def state(self):
        return self.tmp / "state"

    def folder(self):
        return self.state() / "chief"

    def record(self):
        return json.loads((self.state() / "chief.json").read_text())

    def global_config(self, **cfg):
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        was = json.loads(path.read_text()) if path.exists() else {}
        path.write_text(json.dumps({**was, **cfg}))

    def chief(self):
        self.bp("chief", "up")
        return self.record()["block"]

    def started(self):
        return self.start_call()[1]

    def start_call(self):
        """Rex's words before the chief's command, and its command."""
        for a in reversed(self.rex_calls()):
            if a[0] == "new" and a[1] == "chief" or a[0] == "run" and "bullpen: chief" in a:
                return a[:a.index("--")], a[a.index("--") + 1:]
        self.fail("the chief wasn't started")

    def pane_env(self):
        rex, _ = self.start_call()
        return [rex[i + 1] for i, a in enumerate(rex) if a == "--env"]

    def hooks(self):
        return json.loads((self.folder() / ".agents" / "hooks.json").read_text())

    def hook(self, name, event, given, block):
        entry = self.hooks()[name][event][0]
        command = entry["hooks"][0]["command"] if "hooks" in entry else entry["command"]
        p = subprocess.run(["sh", "-c", command], input=json.dumps(given), text=True, capture_output=True,
                           env={**self.env, "REX_BLOCK": block}, cwd=self.folder(), check=True)
        return json.loads(p.stdout)

    def log(self):
        path = self.folder() / "log.jsonl"
        return [json.loads(l) for l in path.read_text().splitlines()] if path.exists() else []

    def test_it_starts_with_its_guide_in_its_first_message_its_settings_and_no_skipped_permissions(self):
        self.global_config(coordinator_cmd=["agy", SKIP, "--model", "gemini-4-neon"])
        self.global_config(chief_cmd=[])
        block = self.chief()
        argv = self.started()
        cmd = argv[argv.index("--model") - 1:]
        self.assertEqual((cmd[0].rsplit("/", 1)[-1], cmd[1:3]), ("agy", ["--model", "gemini-4-neon"]))
        for flag in ("--dangerously-skip-permissions", "--append-system-prompt", "-n", "--session-id"):
            self.assertNotIn(flag, cmd)
        settings = json.loads(cmd[cmd.index("--settings") + 1])
        self.assertEqual(settings["trustedWorkspaces"], [str(self.folder())])
        self.assertIs(settings["showFeedbackSurvey"], False)
        allow = settings["permissions"]["allow"]
        self.assertEqual(allow[0], f"command({BULLPEN.resolve()})")
        self.assertIn("command(cd)", allow)
        self.assertIn("command(git status)", allow)
        self.assertNotIn("command(git diff)", allow)
        first = cmd[cmd.index("--prompt-interactive") + 1]
        self.assertEqual(cmd[-1], first)
        self.assertTrue(first.startswith(f"You are the bullpen chief. The bullpen CLI is {BULLPEN.resolve()}. Start "
                                         "your wait for news first, as your guide says."), first)
        words, guide = first.split("\nYour guide follows. Follow it from now on.\n\n")
        self.assertEqual(guide, self.bp("chief", "guide").stdout)
        self.assertTrue(guide.startswith("# Bullpen chief\n"))
        self.assertIn("## News by wake", guide)
        self.assertIn(f"    {BULLPEN.resolve()} chief news --wait\n", guide)
        self.assertNotIn("{{", guide)
        rec = self.record()
        self.assertEqual((rec["agent"], rec["block"], "chat" in rec), ("agy", block, False))
        self.assertFalse((self.folder() / "guide.md").exists())

    def test_antigravitys_idle_notice_never_wakes_it_while_its_wait_runs(self):
        self.chief()
        self.assertIn(QUIET, self.pane_env())
        self.assertIn(f"BULLPEN_STATE={self.state()}", self.pane_env())
        (self.fake / "alive" / self.record()["block"]).unlink()
        self.global_config(chief_cmd=["claude"])
        self.chief()
        self.assertNotIn(QUIET, self.pane_env())
        self.assertIn(f"BULLPEN_STATE={self.state()}", self.pane_env())

    def test_its_tools_that_write_files_are_refused_and_logged_and_the_rest_left_to_it(self):
        block = self.chief()
        self.assertEqual(set(self.hooks()), {"bullpen-chief-tools", "bullpen-chief-news"})
        self.assertEqual(self.hooks()["bullpen-chief-tools"]["PreToolUse"][0]["matcher"], "*")
        call = {"name": "write_to_file", "args": {"TargetFile": "/r/notes.md", "CodeContent": "x"}}
        said = self.hook("bullpen-chief-tools", "PreToolUse", {"hookEventName": "PreToolUse", "toolCall": call},
                         block)
        self.assertEqual(said["decision"], "deny")
        self.assertIn("the chief never writes files", said["reason"])
        entry = self.log()[-1]
        self.assertEqual((entry["act"], entry["outcome"]), ("write_to_file", "refused"))
        self.assertIn("/r/notes.md", entry["command"])
        for name in ("view_file", "run_command"):
            said = self.hook("bullpen-chief-tools", "PreToolUse", {"toolCall": {"name": name, "args": {}}}, block)
            self.assertEqual(said, {"decision": "ask"}, name)
        self.assertEqual(len(self.log()), 1)

    def test_skipped_permissions_are_kept_from_its_own_command_and_said(self):
        self.global_config(chief_cmd=["agy", SKIP, "--model", "gemini-4-neon"])
        out = self.bp("chief", "up").stdout
        argv = self.started()
        self.assertIn(SKIP, argv)
        self.assertIn("--settings", argv)
        self.assertEqual(self.record()["unasked"], True)
        self.assertIn("Note: it runs with --dangerously-skip-permissions, as chief_cmd says: nothing it runs asks "
                      "you first, and only bullpen's hook that refuses its tools that write keeps it from writing "
                      "files.", out)
        self.assertEqual(set(self.hooks()), {"bullpen-chief-tools", "bullpen-chief-news"})
        (self.fake / "alive" / self.record()["block"]).unlink()
        self.global_config(chief_cmd=AGY)
        out = self.bp("chief", "up").stdout
        self.assertNotIn(SKIP, self.started())
        self.assertNotIn("unasked", self.record())
        self.assertNotIn("Note:", out)

    def test_a_tool_check_that_fails_refuses(self):
        self.chief()
        command = self.hooks()["bullpen-chief-tools"]["PreToolUse"][0]["hooks"][0]["command"]
        broken = command.replace(str(BULLPEN.resolve()), "/nowhere/bullpen")
        p = subprocess.run(["sh", "-c", broken], input="{}", text=True, capture_output=True, check=True)
        self.assertEqual(json.loads(p.stdout), {"decision": "deny",
                                                "reason": "bullpen's check of the chief's tools failed"})

    def test_a_command_with_settings_of_its_own_is_refused_and_starts_nothing(self):
        self.global_config(chief_cmd=["agy", "--settings", "{}"])
        said = self.bp("chief", "up", ok=False).stderr
        self.assertIn("has its own --settings: bullpen gives an Antigravity chief its own", said)
        self.assertFalse((self.state() / "chief.json").exists())

    def test_its_acts_are_held_and_what_isnt_its_refused_as_claude_codes_are(self):
        self.bp("up")
        tid = self.ready_with_a_commit()
        block = self.chief()
        self.assertIn(CANT, self.bp_in(block, "tell", tid, "hi", ok=False).stderr)
        self.assertIn(CANT, self.bp_in(block, "config", "--merge", "squash", ok=False).stderr)
        self.bp("chief", "hold")
        said = self.bp_in(block, "accept", tid, "--reason", "you asked", ok=False).stderr
        self.assertIn("the chief is on hold (since ", said)
        self.assertEqual(self.show(tid)["status"], "ready")
        self.assertEqual(self.log()[-1]["outcome"], "refused")
        self.bp_in(block, "say", "start BP-9")
        self.assertEqual(self.typed()[-1], ("blk1", "Chief: start BP-9"))

    def here_under_agy(self, folder, *flags):
        """`chief up --here` run by a fake `agy` in folder (its workspace), as Antigravity runs a command."""
        agy = self.tmp / "fakeagy" / "agy"
        agy.parent.mkdir(parents=True, exist_ok=True)
        agy.write_text('#!/bin/sh\n"$BULLPEN" chief up --here\n')
        agy.chmod(0o755)
        folder.mkdir(parents=True, exist_ok=True)
        pane = self.new_pane()
        env = {**self.env, "REX_BLOCK": pane, "ANTIGRAVITY_CONVERSATION_ID": "c-1", "BULLPEN": str(BULLPEN)}
        return pane, subprocess.run([str(agy), *flags], cwd=folder, text=True, capture_output=True, env=env)

    def test_up_here_in_an_antigravity_pane_is_refused_outside_the_chiefs_folder(self):
        _, p = self.here_under_agy(self.tmp / "elsewhere")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn(f"an Antigravity chief runs in the chief's folder, {self.folder()}", p.stderr)
        self.assertFalse((self.state() / "chief.json").exists())
        self.assertFalse((self.folder() / ".agents" / "hooks.json").exists())
        p = subprocess.run([str(BULLPEN), "chief", "up", "--here"], text=True, capture_output=True,
                           env={**self.env, "REX_BLOCK": self.new_pane(), "ANTIGRAVITY_CONVERSATION_ID": "c-1"})
        self.assertIn("the folder it runs in can't be read", p.stderr)

    def test_up_here_in_an_antigravity_pane_in_its_folder_makes_it_the_chief_with_its_guard(self):
        pane, p = self.here_under_agy(self.folder(), SKIP)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn(f"the chief: this pane ({pane}).", p.stdout)
        self.assertIn("nothing it runs asks you first", p.stdout)
        rec = self.record()
        self.assertEqual((rec["block"], rec["agent"], rec["chat"], rec.get("unasked")), (pane, "agy", "c-1", True))
        hooks = json.loads((self.folder() / ".agents" / "hooks.json").read_text())
        self.assertIn("bullpen-chief-tools", hooks)
        self.assertIn("bullpen-chief-news", hooks)
        guide = subprocess.run([str(BULLPEN), "chief", "guide"], text=True, capture_output=True, env=self.env).stdout
        self.assertIn("chief news --wait", guide)
        self.assertIn(CANT, self.bp_in(pane, "add", "A task", ok=False).stderr)

    def wait(self, block, conversation="agy-chief-1"):
        p = subprocess.Popen([str(BULLPEN), "chief", "news", "--wait", "--every", "0.05"], cwd=self.tmp,
                             env={**self.env, "REX_BLOCK": block, "BULLPEN_SETTLE_WAIT": "0.2",
                                  "ANTIGRAVITY_CONVERSATION_ID": conversation},
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.poll() is None and p.kill(), p.wait(), p.stdout.close(), p.stderr.close()))
        path = self.folder() / "news.wait"
        end = time.time() + 10
        while time.time() < end:
            try:
                if json.loads(path.read_text()).get("waiter", {}).get("pid") == p.pid:
                    return p
            except (OSError, ValueError):
                pass
            self.assertIsNone(p.poll(), p.stderr.read() if p.poll() is not None else "")
            time.sleep(0.02)
        self.fail("the wait never took its place")

    def chiefs_task(self):
        """A task the chief's news wakes it for: one marked `"by": "chief"`, a job of its own."""
        tid = self.start_task()
        f = next((self.state() / "repos").glob("*-proj")) / "tasks" / f"{tid}.json"
        f.write_text(json.dumps({**json.loads(f.read_text()), "by": "chief"}))
        return tid

    def stop(self, block):
        given = {"conversationId": "agy-chief-2", "transcriptPath": "/t/agy.jsonl", "hookEventName": "Stop",
                 "terminationReason": "NO_TOOL_CALL", "continuationActive": False}
        return self.hook("bullpen-chief-news", "Stop", given, block)

    def test_its_news_comes_by_its_wait_and_its_stop_hook_has_it_start_one(self):
        tid = self.chiefs_task()
        block = self.chief()
        said = self.stop(block)
        self.assertEqual(said["decision"], "continue")
        self.assertIn(f"Run `{BULLPEN.resolve()} chief news --wait` in the background", said["reason"])
        self.assertEqual(self.record()["chat"], "agy-chief-2")
        self.assertEqual(self.stop("blk1"), {})
        p = self.wait(block)
        self.assertEqual(self.record()["chat"], "agy-chief-1")
        self.assertEqual(self.stop(block), {})
        self.ask(tid, "Which one?")
        out, err = p.communicate(timeout=15)
        self.assertEqual((p.returncode, err), (0, ""))
        self.assertIn(f"│ proj: {tid} is at a prompt (question): Which one?", out)
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")

    def test_its_stop_hook_stops_asking_after_three_waits_that_never_started_and_says_so_once(self):
        block = self.chief()
        for _ in range(3):
            self.assertEqual(self.stop(block)["decision"], "continue")
        for _ in range(2):
            self.assertEqual(self.stop(block), {})
        gave_up = [e for e in self.log() if e["act"] == "news"]
        self.assertEqual(len(gave_up), 1)
        self.assertEqual(gave_up[0]["outcome"], "failed")
        self.assertIn("didn't start after 3 reminders running, so its Stop hook stopped asking", gave_up[0]["said"])
        self.assertIn("news: failed: its wait for news", self.bp("chief", "log").stdout)
        p = self.wait(block)
        p.kill()
        p.wait()
        (self.folder() / "news.wait").write_text(json.dumps({k: v for k, v in json.loads(
            (self.folder() / "news.wait").read_text()).items() if k != "waiter"}))
        self.assertEqual(self.stop(block)["decision"], "continue")

    def test_its_wait_lasts_thirty_days_as_no_hooks_timeout_ends_it(self):
        self.wait(self.chief())
        waiter = json.loads((self.folder() / "news.wait").read_text())["waiter"]
        lasts = dt.datetime.fromisoformat(waiter["until"]) - dt.datetime.fromisoformat(waiter["started"])
        self.assertEqual(round(lasts.total_seconds() / 60), 30 * 24 * 60 - 1)

    def test_a_wait_outside_its_pane_ends_saying_not_to_start_it_again(self):
        self.chief()
        p = subprocess.run([str(BULLPEN), "chief", "news", "--wait"], text=True, capture_output=True,
                           env={**self.env, "REX_BLOCK": "elsewhere"}, timeout=10, check=True)
        self.assertIn("this isn't the chief's pane, so it doesn't read the chief's news: don't start", p.stdout)

    def test_its_working_line_isnt_its_wait(self):
        block = self.chief()
        doing = self.state() / "doing"
        doing.mkdir(exist_ok=True)
        (doing / f"{block}.json").write_text(json.dumps({"state": "working", "text": "", "at": time.time()}))
        (self.fake / f"screen_{block}").write_text(" ⠋ Working\n")
        before = self.bp("_turn", "--chief").stdout
        self.wait(block)
        self.assertEqual(self.bp("_turn", "--chief").stdout, "null\n", before)

    def test_what_changed_in_its_guide_comes_with_its_next_news(self):
        tid = self.chiefs_task()
        block = self.chief()
        given = self.record()["guide"]
        self.global_config(chief_burst=7)
        p = self.wait(block)
        self.ask(tid, "Which one?")
        out, err = p.communicate(timeout=15)
        self.assertIn("Which one?", out, err)
        self.assertIn("bullpen · Your guide changed (section: Acting). Read the change below", out)
        self.assertIn("+- **The brake**: more than 7 acts in 10 minutes", out)
        self.assertNotEqual(self.record()["guide"], given)
        self.ask(tid, "And this one?")
        out = self.bp_in(block, "chief", "news").stdout
        self.assertIn("And this one?", out)
        self.assertNotIn("guide", out)

    def test_switching_back_to_claude_code_takes_its_hooks_out(self):
        block = self.chief()
        (self.folder() / ".agents" / "hooks.json").write_text(json.dumps({**self.hooks(), "mine": {"Stop": []}}))
        (self.fake / "alive" / block).unlink()
        self.global_config(chief_cmd=["claude", "--permission-mode", "auto"])
        self.chief()
        argv = self.started()
        cmd = argv[argv.index("--permission-mode") - 1:]
        self.assertIn("--append-system-prompt", cmd)
        self.assertNotIn("--prompt-interactive", cmd)
        rec = self.record()
        self.assertNotIn("agent", rec)
        self.assertEqual(rec["chat"], cmd[cmd.index("--session-id") + 1])
        self.assertEqual(self.hooks(), {"mine": {"Stop": []}})
        settings = json.loads((self.folder() / ".claude" / "settings.local.json").read_text())
        self.assertEqual(settings["permissions"]["deny"], ["Write", "Edit", "NotebookEdit"])
        self.assertNotIn("## News by wake", self.bp("chief", "guide").stdout)
        (self.fake / "alive" / self.record()["block"]).unlink()
        (self.folder() / ".agents" / "hooks.json").write_text("{}")
        self.global_config(chief_cmd=AGY)
        self.chief()
        self.global_config(chief_cmd=["claude"])
        (self.fake / "alive" / self.record()["block"]).unlink()
        self.chief()
        self.assertFalse((self.folder() / ".agents").exists())
