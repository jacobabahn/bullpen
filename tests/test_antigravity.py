"""Antigravity CLI (`agy`) as a coordinator, worker, reviewer or tour agent, by fakes and
by what it has been seen to draw and write: agy itself is never run."""

import datetime as dt
import json
import re
import subprocess
import textwrap
import time
from pathlib import Path

from support import ROOT, setUpModule, tearDownModule, BULLPEN, BullpenTest, sh  # a temp folder for each module


FAKE_AGY = textwrap.dedent("""\
    #!/usr/bin/env python3
    import json, os, sys
    from pathlib import Path
    d = Path(os.environ["FAKE_DIR"])
    (d / "agy_prompt.md").write_text(sys.stdin.read())
    (d / "agy_argv.json").write_text(json.dumps(sys.argv[1:]))
    out = d / "agy_out"
    sys.stdout.write(out.read_text() if out.exists() else "")
""")


class AntigravityTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.set_commands(
            coordinator_cmd=["agy", "--dangerously-skip-permissions"],
            worker=["agy", "--dangerously-skip-permissions"],
            reviewer=["agy", "--dangerously-skip-permissions"],
            tour=["agy"],
        )

    def coordinator_argv(self):
        """The command `up` gave the coordinator's pane, past Rex's `--`."""
        run = [a for a in self.rex_calls() if a[0] == "run"][-1]
        return run[run.index("--") + 1:]

    def last_argv(self):
        """The command of the last pane bullpen made."""
        return self.made()[-1]["options"]["command"]

    def test_the_coordinator_gets_its_guide_in_prompt_interactive(self):
        self.bp("up")
        argv = self.coordinator_argv()
        self.assertIn("--prompt-interactive", argv)
        self.assertNotIn("--append-system-prompt-file", argv)
        self.assertNotIn("--prompt", argv)
        self.assertNotIn("-n", argv)
        prompt = argv[argv.index("--prompt-interactive") + 1]
        self.assertIn("You are the bullpen coordinator", prompt)
        self.assertIn("Your guide follows", prompt)
        self.assertIn("## Rules", prompt)

    def test_antigravitys_idle_notice_never_wakes_a_coordinator_or_a_worker(self):
        quiet = ("AGY_CLI_BACKGROUND_TASK_IDLE_NUDGE_SECONDS", "31536000")
        self.bp("up")
        run = [a for a in self.rex_calls() if a[0] == "run"][-1]
        self.assertIn("=".join(quiet), run[:run.index("--")])
        self.start_task()
        self.assertEqual(self.made()[-1]["options"]["env"][quiet[0]], quiet[1])

    def test_a_worker_gets_prompt_interactive_and_agy_stop_hook(self):
        tid = self.start_task()
        argv = self.last_argv()
        self.assertIn("--prompt-interactive", argv)
        self.assertNotIn("--prompt", argv)
        self.assertNotIn("-n", argv)
        self.assertIn("--settings", argv)
        wt = Path(self.show(tid)["worktree"])
        self.assertEqual(json.loads(argv[argv.index("--settings") + 1]), {"trustedWorkspaces": [str(wt)]})
        first = argv[argv.index("--prompt-interactive") + 1]
        self.assertIn(f"You are the worker for bullpen task {tid}", first)
        self.assertFalse((wt / ".claude" / "settings.local.json").exists())
        self.assertEqual(self.show(tid)["stop_hook"], "agy")
        hooks = json.loads((wt / ".agents" / "hooks.json").read_text())
        cmd = hooks["bullpen-worker-stop"]["Stop"][0]["command"]
        self.assertIn("_worker_stop", cmd)
        self.assertTrue(cmd.endswith("|| true; echo '{}'"))
        # simulate agy Stop hook with transcriptPath + fullyIdle: false -> waits on background job
        transcript = self.tmp / "transcript_full.jsonl"
        transcript.write_text("\n".join([
            json.dumps({"step_index": 1, "type": "GENERIC", "status": "RUNNING", "content":
                        "Tool is running as a background task with task id: c/task-1\nTask Description: cargo test\n"}),
            json.dumps({"step_index": 2, "type": "PLANNER_RESPONSE", "content": "Waiting on tests."}),
        ]) + "\n")
        blk = self.block(tid)
        self.bp("_event", blk, "working", "", "Testing")
        p = subprocess.run(
            ["sh", "-c", cmd],
            input=json.dumps({
                "conversationId": "c-1", "fullyIdle": False, "hookEventName": "Stop",
                "transcriptPath": str(transcript),
            }),
            env=self.env, text=True, capture_output=True, cwd=str(wt),
        )
        self.assertEqual((p.returncode, p.stdout), (0, "{}\n"))
        self.bp("_event", blk, "idle", "", "")
        self.assertEqual(self.show(tid)["status"], "working")
        self.assertEqual(self.show(tid)["job"]["what"], "cargo test")
        # next turn ends fullyIdle: true with a question -> triage quotes the question
        transcript.write_text(json.dumps({
            "step_index": 3, "type": "PLANNER_RESPONSE", "content": "Which port should it listen on?"
        }) + "\n")
        self.bp("_event", blk, "working", "", "Thinking")
        subprocess.run(
            ["sh", "-c", cmd],
            input=json.dumps({
                "conversationId": "c-1", "fullyIdle": True, "hookEventName": "Stop",
                "transcriptPath": str(transcript),
            }),
            env=self.env, text=True, capture_output=True, cwd=str(wt), check=True,
        )
        self.bp("_event", blk, "idle", "", "")
        self.assertEqual(self.show(tid)["status"], "triage")
        self.assertIn("Which port should it listen on?", self.news()[-1])

    def gone(self, tid):
        block = self.block(tid)
        (self.fake / "alive" / block).unlink()
        self.bp("_gone", block)

    def test_resume_takes_the_workers_own_conversation(self):
        tid = self.start_task()
        self.gone(tid)
        self.bp("resume", tid)  # none recorded, none found: it begins anew, told what it is
        argv = self.last_argv()
        self.assertNotIn("--continue", argv)  # the newest in the worktree may be its reviewer's
        self.assertNotIn("--conversation", argv)
        first = argv[argv.index("--prompt-interactive") + 1]
        self.assertTrue(first.startswith(f"You are the worker for bullpen task {tid}. Read your brief at "), first)
        self.assertIn("You were stopped before finishing", first)
        # found by its opening words, before its first turn's end recorded it
        logs = self.tmp / "antigravity" / "brain" / "abc-1" / ".system_generated" / "logs"
        logs.mkdir(parents=True)
        (logs / "transcript_full.jsonl").write_text(json.dumps({"type": "USER_INPUT", "content": first}) + "\n")
        self.gone(tid)
        self.bp("resume", tid)
        argv = self.last_argv()
        self.assertEqual(argv[argv.index("--conversation") + 1], "abc-1")
        self.assertLess(argv.index("--conversation"), argv.index("--prompt-interactive"))
        self.assertEqual(self.show(tid)["chat"], "abc-1")
        # a worker that's another agent now never takes it
        self.bp("config", "--agent", "claude")
        self.gone(tid)
        self.bp("resume", tid)
        argv = self.last_argv()
        self.assertNotIn("abc-1", argv)
        self.assertEqual(self.show(tid)["chat"], argv[argv.index("--session-id") + 1])
        self.assertIn(f"You are the worker for bullpen task {tid}", argv[-1])

    def test_a_reviewer_gets_prompt_interactive_and_skips_claude_default_alias(self):
        tid = self.start_task()
        self.commit_and_ready(tid)
        argv = self.last_argv()
        self.assertIn("--prompt-interactive", argv)
        self.assertNotIn("-n", argv)
        self.assertNotIn("--model", argv)  # default reviewer_followup_model ("sonnet") is skipped for agy
        self.assertIsNone(self.show(tid)["review"]["model"])
        self.assertIn(f"You are the reviewer for bullpen task {tid}", argv[argv.index("--prompt-interactive") + 1])

    def test_config_agent_sets_every_command_and_back(self):
        cfg = json.loads(self.bp("config", "--agent", "antigravity", "--json").stdout)
        for key in ("worker", "coordinator_cmd", "reviewer"):
            self.assertEqual(cfg[key], ["agy", "--dangerously-skip-permissions"])
        self.assertEqual(cfg["tour"], ["agy"])
        self.assertEqual(cfg["models"], {
            "worker": "default (Antigravity picks)",
            "reviewer": "default (Antigravity picks)",
        })
        cfg = json.loads(self.bp("config", "--agent", "claude", "--json").stdout)
        for key in ("worker", "coordinator_cmd", "reviewer"):
            self.assertEqual(cfg[key], ["claude", "--permission-mode", "auto"])
        self.assertEqual(cfg["tour"], ["claude"])

    def test_models_pass_through_to_agy_while_claude_aliases_are_ignored(self):
        self.bp("config", "--worker-model", "gemini-4-neon-high", "--reviewer-model", "gemini-4-neon-xhigh")
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["models"], {"worker": "gemini-4-neon-high", "reviewer": "gemini-4-neon-xhigh"})
        tid = self.start_task()
        self.assertEqual(self.models(self.last_argv()), ["gemini-4-neon-high"])
        self.assertEqual(self.show(tid)["model"], "gemini-4-neon-high")
        # light review: default reviewer_followup_model ("sonnet") is ignored, falls back to reviewer_model
        self.commit_and_ready(tid)
        self.assertEqual(self.models(self.last_argv()), ["gemini-4-neon-xhigh"])
        self.assertEqual(self.show(tid)["review"]["model"], "gemini-4-neon-xhigh")
        # explicit Antigravity follow-up model wins
        self.bp("config", "--reviewer-followup-model", "gemini-3.8-flash-high")
        tid2 = self.bp("add", "Other", "--brief", "x", "--model", "gemini-3.8-flash-medium").stdout.strip()
        self.bp("start", tid2)
        self.assertEqual(self.models(self.last_argv()), ["gemini-3.8-flash-medium"])
        self.commit_and_ready(tid2)
        self.assertEqual(self.models(self.last_argv()), ["gemini-3.8-flash-high"])
        # a bare Claude alias (e.g. from global config) is never passed to agy
        self.bp("config", "--worker-model", "opus")
        tid3 = self.bp("add", "Global claude", "--brief", "x").stdout.strip()
        self.bp("start", tid3)
        self.assertEqual(self.models(self.last_argv()), [])
        self.assertIsNone(self.show(tid3).get("model"))

    def test_news_by_monitor_needs_claude_while_wake_works_for_antigravity(self):
        p = self.bp("config", "--news", "monitor", ok=False)
        self.assertIn("needs Claude Code's Monitor tool", p.stderr)
        self.assertIn("--news wake` or `--news type", p.stderr)
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["news"], "type")
        # `wake` works for Antigravity, writing `.agents/hooks.json` (never `.claude/settings.local.json`)
        self.bp("config", "--news", "wake")
        agy_hook = self.repo / ".agents" / "hooks.json"
        claude_hook = self.repo / ".claude" / "settings.local.json"
        self.assertTrue(agy_hook.exists())
        self.assertFalse(claude_hook.exists())
        hooks = json.loads(agy_hook.read_text())
        self.assertIn("bullpen-news-wake", hooks)
        self.assertIn("_agy_stop", hooks["bullpen-news-wake"]["Stop"][0]["command"])
        self.assertIn("/.agents/hooks.json", self.excluded())
        # back to `type`: nothing of it is left
        self.bp("config", "--news", "type")
        self.assertFalse(agy_hook.parent.exists())
        self.assertNotIn(".agents", self.excluded())

    def excluded(self):
        return (self.repo / ".git" / "info" / "exclude").read_text()

    def test_the_hooks_leave_nothing_behind_and_touch_nothing_else(self):
        own = {"lint": {"PostToolUse": [{"matcher": "run_command", "hooks": [{"command": "./lint"}]}]}}
        hooks = self.repo / ".agents" / "hooks.json"
        hooks.parent.mkdir()
        hooks.write_text(json.dumps(own))
        was = self.excluded()
        self.bp("config", "--news", "wake")
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        self.assertEqual(sh("git", "status", "--porcelain", cwd=wt), "")
        self.assertEqual(list(json.loads(hooks.read_text())), ["lint", "bullpen-news-wake"])
        self.bp("config", "--news", "type")
        self.assertEqual(json.loads(hooks.read_text()), own)
        self.assertIn("/.agents/hooks.json", self.excluded())  # the worker's is there
        self.gone(tid)
        self.bp("config", "--agent", "claude")
        self.bp("resume", tid)  # a Claude Code worker now
        self.assertFalse((wt / ".agents").exists())
        self.assertIs(self.show(tid)["stop_hook"], True)
        self.assertEqual(self.excluded().replace("/.claude/settings.local.json\n", ""), was)
        self.bp("config", "--agent", "antigravity")
        other = self.start_task()
        self.assertIn("/.agents/hooks.json", self.excluded())
        self.bp("drop", other)
        self.assertNotIn(".agents", self.excluded())

    def test_a_hooks_file_that_isnt_bullpens_to_write_is_left_alone(self):
        (self.repo / ".agents").mkdir()
        (self.repo / ".agents" / "hooks.json").write_text("{}\n")
        sh("git", "add", "-f", ".agents/hooks.json", cwd=self.repo)
        sh("git", "commit", "-q", "-m", "hooks", cwd=self.repo)
        sh("git", "push", "-q", "origin", "main", cwd=self.repo)
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        self.assertEqual((wt / ".agents" / "hooks.json").read_text(), "{}\n")
        self.assertIsNone(self.show(tid).get("stop_hook"))
        self.assertNotIn(".agents", self.excluded())

    def test_up_refuses_monitored_antigravity_and_tracked_hooks_for_wake(self):
        self.set_commands(news="monitor")
        p = self.bp("up", ok=False)
        self.assertIn("needs Claude Code's Monitor tool", p.stderr)
        self.assertEqual([a for a in self.rex_calls() if a[0] == "run"], [])
        # if `.agents/hooks.json` is tracked in git, `wake` refuses cleanly rather than dirtying the repo
        self.set_commands(news="type")
        agy_hook = self.repo / ".agents" / "hooks.json"
        agy_hook.parent.mkdir(parents=True, exist_ok=True)
        agy_hook.write_text("{}\n")
        subprocess.run(["git", "-C", str(self.repo), "add", "-f", ".agents/hooks.json"], check=True)
        subprocess.run(["git", "-C", str(self.repo), "commit", "-m", "track hooks"], check=True, capture_output=True)
        p = self.bp("config", "--news", "wake", ok=False)
        self.assertIn("git tracks .agents/hooks.json", p.stderr)
        self.assertIn("--news type", p.stderr)
        self.assertEqual(agy_hook.read_text(), "{}\n")

    def test_doctor_names_antigravity_when_agy_is_missing(self):
        self.healthy()
        # put a clean PATH without agy (healthy() already put fake rex/gh/claude in fake/bin)
        agy_in_fake = self.fake / "bin" / "agy"
        if agy_in_fake.exists():
            agy_in_fake.unlink()
        self.env["PATH"] = f"{self.fake / 'bin'}:/usr/bin:/bin"
        _, lines = self.doctor()
        self.assertEqual(lines["agents"][0], "FAIL")
        self.assertIn("install Antigravity CLI (https://antigravity.google)", lines["agents"][1])

    def test_headless_tour_runs_agy_in_plan_mode_and_reads_structured_output(self):
        agy = self.fake / "agy"
        agy.write_text(FAKE_AGY)
        agy.chmod(0o755)
        self.set_commands(tour=[str(agy)])
        tid = self.start_task()
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        steps = [{"title": "The fix", "note": "Why it changed.", "hunks": [{"file": "fix1.txt", "lines": [1, 1]}]}]
        (self.fake / "agy_out").write_text(json.dumps({
            "conversation_id": "conv-1",
            "status": "SUCCESS",
            "response": json.dumps({"steps": steps}),
            "structured_output": {"steps": steps},
        }))
        self.bp("tour", tid, "--wait")
        argv = json.loads((self.fake / "agy_argv.json").read_text())
        self.assertNotIn("--model", argv)  # default tour_model ("sonnet") is ignored for agy
        self.assertIn("--output-format", argv)
        self.assertEqual(argv[argv.index("--output-format") + 1], "json")
        self.assertIn("--mode", argv)
        self.assertEqual(argv[argv.index("--mode") + 1], "plan")
        self.assertIn("--settings", argv)
        self.assertIn("--json-schema", argv)
        tour = json.loads(next((self.tmp / "state").rglob(f"{tid}.tour.json")).read_text())
        self.assertEqual([s["title"] for s in tour["steps"]], ["The fix"])
        self.assertIsNone(tour["model"])
        # explicit Antigravity tour_model is passed and recorded
        self.bp("config", "--tour-model", "gemini-3.8-flash-medium")
        self.bp("tour", tid, "--new", "--wait")
        argv = json.loads((self.fake / "agy_argv.json").read_text())
        self.assertEqual(self.models(argv), ["gemini-3.8-flash-medium"])
        tour = json.loads(next((self.tmp / "state").rglob(f"{tid}.tour.json")).read_text())
        self.assertEqual(tour["model"], "gemini-3.8-flash-medium")

    def test_switching_agents_swaps_wake_hook_and_downgrades_monitor(self):
        self.bp("config", "--agent", "claude")
        self.bp("config", "--news", "wake")
        claude_hook = self.repo / ".claude" / "settings.local.json"
        agy_hook = self.repo / ".agents" / "hooks.json"
        self.assertTrue(claude_hook.exists())
        self.assertFalse(agy_hook.exists())
        # switching to antigravity keeps `wake` and swaps the hook to `.agents/hooks.json`
        cfg = json.loads(self.bp("config", "--agent", "antigravity", "--json").stdout)
        self.assertEqual(cfg["news"], "wake")
        self.assertFalse(claude_hook.exists())
        self.assertTrue(agy_hook.exists())
        # switching back to claude swaps the hook back to `.claude/settings.local.json`
        cfg = json.loads(self.bp("config", "--agent", "claude", "--json").stdout)
        self.assertEqual(cfg["news"], "wake")
        self.assertTrue(claude_hook.exists())
        self.assertFalse(agy_hook.exists())
        # monitor still downgrades to `type` on antigravity
        self.bp("config", "--news", "monitor")
        cfg = json.loads(self.bp("config", "--agent", "antigravity", "--json").stdout)
        self.assertEqual(cfg["news"], "type")
        self.assertFalse(claude_hook.exists())
        self.assertFalse(agy_hook.exists())

    def test_claude_usage_limit_does_not_block_antigravity_workers(self):
        import datetime as dt
        self.bp("up")
        resets = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(hours=2)).isoformat()
        (self.tmp / "state" / "limit.json").write_text(json.dumps({"at": resets, "resets": resets, "text": "limit"}))
        tid = self.bp("add", "Run anyway", "--brief", "x").stdout.strip()
        self.bp("start", tid)
        self.assertEqual(self.show(tid)["status"], "working")

    def test_prompt_and_answer_work_on_antigravity_permission_and_trust_prompts(self):
        tid = self.start_task()
        blk = self.block(tid)
        self.bp("_event", blk, "blocked", "permission", "Approve Bash: touch foo")
        (self.fake / "screen").write_text(
            "Command\n"
            "────────────────────────────────────────\n"
            "Requesting permission for:\n   touch foo\n\n"
            "Run this command?\n"
            "> 1. Yes, run command\n"
            "  2. Yes, and always allow in this conversation for commands that start with\n"
            "'touch'\n"
            "  3. No, cancel\n\n"
            "  ↑/↓ Navigate · tab Amend\n"
            "esc to cancel    accept-edits · Gemini 3.8 Flash · low\n"
        )
        p = json.loads(self.bp("prompt", tid).stdout)
        self.assertEqual(p["question"], "Run this command?")
        self.assertEqual([k for k, _ in p["options"]], ["1", "2", "3"])
        self.bp("answer", tid, "1", "--prompt", p["id"])
        self.assertIn(["send", "-s", "session:1", "-b", blk, "--", "1"], self.rex_calls())
        # unnumbered workspace trust prompt -> answered with arrow keys + enter
        (self.fake / "screen").write_text(
            "Accessing workspace:\n\n/tmp/wt\n\n"
            "Do you trust the contents of this project?\n\n"
            "Antigravity CLI requires permission to read, edit, and execute files here.\n\n"
            "> Yes, I trust this folder\n"
            "  No, exit\n\n"
            "  ↑/↓ Navigate · enter Confirm\n"
        )
        p2 = json.loads(self.bp("prompt", tid).stdout)
        self.assertEqual(p2["question"], "Do you trust the contents of this project?")
        self.assertEqual(p2["options"], [["1", "Yes, I trust this folder"], ["2", "No, exit"]])
        # Enter is pressed only once the screen says the option is chosen
        keys = lambda: [c[-1] for c in self.rex_calls() if c[0] == "send-key" and blk in c]
        p = self.bp("answer", tid, "2", "--prompt", p2["id"], ok=False)
        self.assertIn("doesn't show that option as the one chosen", p.stderr)
        self.assertEqual(keys()[-1:], ["down"])
        self.assertNotIn("enter", keys())
        trust = (self.fake / "screen").read_text()
        (self.fake / f"on_down_{blk}").write_text(trust.replace("> Yes", "  Yes").replace("  No, exit", "> No, exit"))
        self.bp("answer", tid, "2", "--prompt", p2["id"])
        self.assertEqual(keys()[-2:], ["down", "enter"])

    def test_doctor_checks_monitor_and_agy_worker_stop_hook(self):
        self.healthy()
        agy_bin = self.fake / "bin" / "agy"
        agy_bin.parent.mkdir(parents=True, exist_ok=True)
        agy_bin.write_text("#!/bin/sh\nexit 0\n")
        agy_bin.chmod(0o755)
        self.env["PATH"] = f"{self.fake / 'bin'}:{self.env['PATH']}"
        tid = self.start_task()
        _, lines = self.doctor()
        self.assertEqual(lines["workers"][0], "ok")
        self.assertIn("1 running Antigravity worker has its Stop hook", lines["workers"][1])
        # removing .agents/hooks.json is caught and fixed by doctor --fix
        hooks_file = Path(self.show(tid)["worktree"]) / ".agents" / "hooks.json"
        hooks_file.unlink()
        _, lines = self.doctor()
        self.assertEqual(lines["workers"][0], "FAIL")
        self.bp("doctor", "--fix", ok=False)
        self.assertTrue(hooks_file.exists())
        _, lines = self.doctor()
        self.assertEqual(lines["workers"][0], "ok")
        self.set_commands(news="monitor")
        _, lines = self.doctor()
        self.assertEqual(lines["news"][0], "FAIL")
        self.assertIn("Monitor tool", lines["news"][1])

    def test_antigravity_news_by_wake_stop_hook_waiter_and_doctor(self):
        self.bp("config", "--news", "wake")
        self.healthy()
        agy = self.fake / "agy"
        agy.write_text("#!/bin/sh\necho '1.5.13'\n")
        agy.chmod(0o755)
        argv = self.coordinator_argv()
        prompt = argv[argv.index("--prompt-interactive") + 1]
        self.assertIn("## News by wake", prompt)
        self.assertIn("start your wait for it first", prompt)
        self.assertIn("news --wait", prompt)
        # doctor reports the Antigravity Stop hook as ok
        _, lines = self.doctor()
        self.assertEqual(lines["news"], ("ok", "by wake: the hook is in .agents/hooks.json (Stop)"))
        # Stop hook with no waiter running tells the coordinator to continue and start `news --wait`
        env = {**self.env, "REX_BLOCK": "blk1"}
        stop_in = json.dumps({
            "conversationId": "conv-c1",
            "hookEventName": "Stop",
            "terminationReason": "NO_TOOL_CALL",
            "fullyIdle": True,
            "continuationActive": False,
        })
        p = subprocess.run(
            [str(BULLPEN), "_agy_stop"],
            cwd=self.repo, env=env, input=stop_in, text=True, capture_output=True, check=True,
        )
        reply = json.loads(p.stdout)
        self.assertEqual(reply["decision"], "continue")
        self.assertIn("news --wait", reply["reason"])
        # Start `bullpen news --wait` (allowed under `wake` for agy): now the Stop hook returns `{}`
        proc = subprocess.Popen(
            [str(BULLPEN), "news", "--wait", "--every", "0.05"],
            cwd=self.repo, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        try:
            wait_file = next((self.tmp / "state" / "repos").iterdir()) / "news-c1.wait"
            end = time.time() + 5
            while "waiter" not in json.loads(wait_file.read_text()) and time.time() < end:
                time.sleep(0.05)
            waiter = json.loads(wait_file.read_text())["waiter"]
            lasts = dt.datetime.fromisoformat(waiter["until"]) - dt.datetime.fromisoformat(waiter["started"])
            self.assertEqual(round(lasts.total_seconds() / 60), 30 * 24 * 60 - 1)
            p2 = subprocess.run(
                [str(BULLPEN), "_agy_stop"],
                cwd=self.repo, env=env, input=stop_in, text=True, capture_output=True, check=True,
            )
            self.assertEqual(json.loads(p2.stdout), {})
            # News arrives and wakes `news --wait` on stdout
            tid = self.start_task()
            self.bp("_event", self.block(tid), "blocked", "permission", "Allow git push?")
            out, err = proc.communicate(timeout=10)
            self.assertEqual((proc.returncode, err), (0, ""))
            self.assertIn("Allow git push?", out)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
        # Switching `wake` -> `type` stops a running `--wait` with a notice and removes `.agents/hooks.json`
        proc2 = subprocess.Popen(
            [str(BULLPEN), "news", "--wait", "--every", "0.05"],
            cwd=self.repo, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        try:
            time.sleep(0.2)
            self.bp("config", "--news", "type")
            out, err = proc2.communicate(timeout=5)
            self.assertEqual((proc2.returncode, err), (0, ""))
            self.assertIn("news is typed into your pane now: don't start", out)
            self.assertFalse((self.repo / ".agents" / "hooks.json").exists())
        finally:
            if proc2.poll() is None:
                proc2.kill()
                proc2.wait()

    def test_antigravity_verdict_records_reviewer_chat_from_own_pane(self):
        self.bp("config", "--agent", "antigravity")
        self.bp("up")
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        (wt / "notes.md").write_text("hi\n")
        subprocess.run(["git", "add", "notes.md"], cwd=wt, env=self.env, check=True, capture_output=True)
        subprocess.run(["git", "commit", "-m", "add notes"], cwd=wt, env=self.env, check=True, capture_output=True)
        # Worker runs `ready` from its own pane: records task.chat without waiting for Stop hook
        w_block = self.block(tid)
        env_w = {**self.env, "REX_BLOCK": w_block, "ANTIGRAVITY_CONVERSATION_ID": "agy-worker-1"}
        subprocess.run([str(BULLPEN), "ready", tid, "--summary", "Added notes."], cwd=wt, env=env_w, check=True, capture_output=True)
        t = self.show(tid)
        self.assertEqual(t["chat"], "agy-worker-1")
        self.assertEqual(t["status"], "review")
        self.assertIsNone(t["review"]["chat"])
        # Reviewer runs `verdict` from its own pane (closes pane before Stop hook can fire): records review.chat
        r_block = t["review"]["block"]
        env_r = {**self.env, "REX_BLOCK": r_block, "ANTIGRAVITY_CONVERSATION_ID": "agy-reviewer-1"}
        subprocess.run([str(BULLPEN), "verdict", tid, "approve", "--summary", "Looks good."], cwd=wt, env=env_r, check=True, capture_output=True)
        t = self.show(tid)
        self.assertEqual(t["status"], "ready")
        self.assertEqual(t["review"]["chat"], "agy-reviewer-1")

    def test_antigravity_verdict_from_other_pane_does_not_overwrite_reviewer_chat(self):
        self.bp("config", "--agent", "antigravity")
        self.bp("up")
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        (wt / "notes.md").write_text("hi\n")
        subprocess.run(["git", "add", "notes.md"], cwd=wt, env=self.env, check=True, capture_output=True)
        subprocess.run(["git", "commit", "-m", "add notes"], cwd=wt, env=self.env, check=True, capture_output=True)
        self.bp("ready", tid, "--summary", "Added notes.", cwd=wt)
        # Verdict run from another pane (e.g., coordinator) must not record the caller's conversation ID
        env_other = {**self.env, "REX_BLOCK": "blk-coord", "ANTIGRAVITY_CONVERSATION_ID": "agy-coord-9"}
        subprocess.run([str(BULLPEN), "verdict", tid, "approve", "--summary", "Approved."], cwd=wt, env=env_other, check=True, capture_output=True)
        self.assertIsNone(self.show(tid)["review"]["chat"])

    IDLE = "I looked.\n\n" + "─" * 40 + "\n>\n" + "─" * 40 + "\n? for shortcuts      Gemini 4 Neon\n"

    def record(self, blk, state, app="agy"):
        (self.fake / f"status_{blk}.json").write_text(json.dumps({"state": state, "app": app, "effective_app": app}))

    def pressed(self, blk):
        return [a[a.index("-b") + 2:] for a in self.rex_calls() if a[0] == "send-key" and blk in a and a[-1] != "enter"]

    def test_now_presses_nothing_in_its_pane_and_says_so(self):
        tid = self.start_task()
        blk = self.block(tid)
        queued = (ROOT / "cli" / "src" / "screen" / "tests" / "input" / "queued.vt").read_text()
        cases = [("agy", self.IDLE), ("agy", queued), ("claude-code", self.IDLE), ("", "no such screen\n")]
        for app, screen in cases:
            self.record(blk, "working", app)
            (self.fake / f"screen_{blk}").write_text(screen)
            said = self.bp("tell", tid, "--now", "also say QUINCE").stdout
            self.assertNotIn("taken in now", said)
            self.assertIn(f" to {tid}" if screen != queued else f" for {tid}", said)
            p = self.bp("tell", tid, "--now", "--queued", "also say QUINCE", ok=False)
            self.assertIn("nothing was pressed" if screen != queued else "not sent now", p.stderr)
        self.assertEqual(self.pressed(blk), [])
        self.record(blk, "working")
        (self.fake / f"screen_{blk}").write_text(self.IDLE)
        self.assertIn("Antigravity runs in its pane", self.bp("tell", tid, "--now", "Hi").stdout)

    RULE = "─" * 40
    WORKING = f"> Fix it.\n⣯  Running command... 5s\n{RULE}\n>\n{RULE}\nesc to cancel      Gemini 4 Neon · high\n"
    WAITS = (f"  Waiting for news.\n\n{RULE}\n>\n{RULE}\n  ● [00:25:39] bullpen news --wait running\n{RULE}\n"
             "? for shortcuts      Gemini 4 Neon · high · 1 task(s) · /tasks\n")

    def conversation(self, steps):
        logs = self.tmp / "antigravity" / "brain" / "conv-1" / ".system_generated" / "logs"
        logs.mkdir(parents=True, exist_ok=True)
        (logs / "transcript_full.jsonl").write_text("".join(json.dumps(s) + "\n" for s in steps))
        return logs / "transcript_full.jsonl"

    def test_it_suggests_nothing_and_its_turn_says_what_it_does_and_how_long_by_its_conversation(self):
        tid = self.start_task()
        blk = self.block(tid)
        (self.fake / f"screen_{blk}").write_text(self.IDLE)
        self.record(blk, "idle")
        self.assertEqual(self.bp("_suggestion", tid).stdout, "null\n")
        self.assertEqual(self.bp("_turn", tid).stdout, "false\n")
        self.record(blk, "working")
        (self.fake / f"screen_{blk}").write_text(self.WORKING)
        turn = json.loads(self.bp("_turn", tid).stdout)
        self.assertEqual((turn["secs"], turn["line"], turn["doing"], turn["tool"]["text"]),
                         (None, False, None, "Running command"))
        began = (dt.datetime.now(dt.timezone.utc) - dt.timedelta(seconds=90)).strftime("%Y-%m-%dT%H:%M:%SZ")
        file = self.conversation([
            {"step_index": 0, "type": "USER_INPUT", "source": "USER_EXPLICIT", "created_at": began,
             "content": "<USER_REQUEST>\nFix it.\n</USER_REQUEST>"},
            {"step_index": 1, "type": "PLANNER_RESPONSE", "status": "DONE", "created_at": began,
             "tool_calls": [{"name": "run_command", "args": {"CommandLine": "make test"}}]},
        ])
        secs = json.loads(self.bp("_turn", tid, "--transcript", str(file)).stdout)["secs"]
        self.assertTrue(88 <= secs <= 120, secs)
        (self.fake / f"screen_{blk}").write_text(self.WAITS)
        self.assertEqual(self.bp("_turn", tid, "--transcript", str(file)).stdout, "false\n")
        (self.fake / f"screen_{blk}").write_text("Starting up...\n")
        self.assertEqual(self.bp("_turn", tid).stdout, "null\n")

    def test_a_coordinator_that_waits_for_its_news_isnt_said_to_work(self):
        self.bp("config", "--news", "wake")
        self.bp("up")
        self.record("blk1", "working")
        (self.fake / "screen_blk1").write_text(self.WORKING)
        self.assertIsInstance(json.loads(self.bp("_turn", "--coordinator", "c1").stdout), dict)
        proc = subprocess.Popen([str(BULLPEN), "news", "--wait", "--every", "0.05"], cwd=self.repo, text=True,
                                env={**self.env, "REX_BLOCK": "blk1"}, stdout=subprocess.PIPE)
        self.addCleanup(lambda: (proc.kill(), proc.communicate()))
        (self.fake / "screen_blk1").write_text(self.WAITS)
        self.assertEqual(self.bp("_turn", "--coordinator", "c1").stdout, "false\n")
        doing = self.tmp / "state" / "doing"
        doing.mkdir(exist_ok=True)
        (doing / "blk1.json").write_text(json.dumps({"state": "working", "text": "Initialize", "at": time.time()}))
        repos = json.loads(self.bp("repos", "--json").stdout)
        c1 = repos["repos"][0]["coordinators"][0]
        self.assertEqual((c1["waits"], c1["word"]), (True, "idle"))
        self.assertIn("c1 idle", self.bp("repos").stdout)
        (self.fake / "screen_blk1").write_text(self.WORKING)
        c1 = json.loads(self.bp("repos", "--json").stdout)["repos"][0]["coordinators"][0]
        self.assertEqual((c1["waits"], c1["word"]), (False, "working"))
        # an accept by the person wakes it, as it does a Claude Code one
        tid = self.start_task()
        self.commit_and_ready(tid)
        self.verdict(tid, "approve")
        self.bp("accept", tid)
        out, _ = proc.communicate(timeout=15)
        self.assertIn(tid, out)

    def test_a_wait_is_only_for_a_coordinators_pane(self):
        self.bp("config", "--news", "wake")
        tid = self.start_task()
        for block in (self.block(tid), None):
            env = {k: v for k, v in self.env.items() if k != "REX_BLOCK"}
            p = subprocess.run([str(BULLPEN), "news", "--wait"], cwd=self.repo, text=True, capture_output=True,
                               env={**env, **({"REX_BLOCK": block} if block else {})}, timeout=10)
            self.assertEqual(p.returncode, 0, p.stderr)
            self.assertIn("isn't one of a repository's coordinators", p.stdout)

    def test_the_settings_are_the_persons_in_its_pane_too(self):
        tid = self.start_task()
        was = json.loads(self.bp("config", "--json").stdout)
        for args in (["config", "--agent", "claude"], ["config", "--news", "wake"]):
            p = self.bp_in(self.block(tid), *args, ok=False)
            self.assertIn("the person's", p.stderr)
        self.assertEqual(json.loads(self.bp("config", "--json").stdout), was)
        self.assertFalse((self.repo / ".agents").exists())

    def test_every_repositorys_agent_is_set_in_the_global_settings_alone(self):
        self.set_commands(worker=["claude"])  # one that sets its own
        self.bp("config", "--global", "--agent", "antigravity")
        other = self.tmp / "other"
        sh("git", "init", "-q", "-b", "main", str(other), cwd=self.tmp)
        cfg = json.loads(self.bp("config", "--json", cwd=other).stdout)
        self.assertEqual((cfg["worker"], cfg["tour"]), (["agy", "--dangerously-skip-permissions"], ["agy"]))
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["worker"], ["claude"])

    def test_a_message_waits_at_a_menu_of_its_which_isnt_said_to_be_a_draft(self):
        self.bp("up")
        # a menu `prompt` doesn't read (several can be chosen): its pane answers it
        menu = "Run this command?\n> 1. Yes, run command\n  2. No, cancel\n\n  ↑/↓ Navigate · space Toggle\nesc to cancel\n"
        (self.fake / "screen_blk1").write_text(menu)
        typed = self.typed()
        said = self.bp("say", "Hello").stdout  # Enter would choose its first option
        to = f"c1 in {self.repo.name}"
        self.assertEqual(said, f"{to} is at a menu, where Enter would choose: this is typed once it's answered\n")
        self.assertEqual(self.typed(), typed)
        p = json.loads(self.bp("prompt", "--coordinator", "c1").stdout)
        self.assertEqual((p["question"], p["draft"]), (None, False))
        rule = "─" * 40
        (self.fake / "screen_blk1").write_text(f"{rule}\n> half\n{rule}\n? for shortcuts\n")
        said = self.bp("say", "Hello").stdout
        self.assertEqual(said, f"something is half-typed in {to}'s input: this is typed once it's empty\n")
        self.assertTrue(json.loads(self.bp("prompt", "--coordinator", "c1").stdout)["draft"])
        tid = self.start_task()
        (self.fake / f"screen_{self.block(tid)}").write_text(menu)
        p = self.bp("tell", tid, "Hello", ok=False)
        self.assertEqual(p.returncode, 1)
        self.assertIn(f"{tid}'s agent is at a menu, where Enter would choose: answer it in its pane first", p.stderr)
        self.assertNotIn("half-typed", p.stderr)
        self.assertEqual(self.typed(), typed)

    def test_news_whose_enter_failed_is_entered_in_its_box_and_not_typed_again(self):
        self.bp("up")
        rule = "─" * 40
        box = lambda typed: (self.fake / "screen_blk1").write_text(f"{rule}\n> {typed}\n{rule}\n? for shortcuts\n")
        box("half")
        self.bp("say", "Look at this")
        box("")
        (self.fake / "key_fails_blk1").write_text("")
        self.bp("_flush")
        (self.fake / "key_fails_blk1").unlink()
        box("Look at this")
        (self.fake / "on_enter_blk1").write_text(self.IDLE)
        self.bp("_flush")
        self.assertEqual([t for b, t in self.typed() if b == "blk1"], ["Look at this"])
        enter_was_pressed = not (self.fake / "on_enter_blk1").exists()
        self.assertTrue(enter_was_pressed)
        self.assertEqual(list((self.tmp / "state").rglob("outbox*.txt")), [])

    def test_news_held_by_a_menu_of_its_says_so_to_the_person(self):
        self.bp("config", "--news", "wake")
        self.bp("up")
        state = next((self.tmp / "state" / "repos").iterdir())
        (self.fake / "screen_blk1").write_text(
            "Run this command?\n> 1. Yes\n  2. No\n\n  ↑/↓ Navigate · enter Select\nesc to cancel\n")
        self.ask(self.start_task(), "Which one?")
        ago = lambda s: (dt.datetime.now().astimezone() - dt.timedelta(seconds=s)).isoformat(timespec="seconds")
        log = state / "news.log"
        log.write_text("".join(l if l.startswith("\t") else re.sub(r"^\S+", ago(61), l)
                               for l in log.read_text().splitlines(keepends=True)))
        typed = self.typed()
        self.bp("_wake_check")
        wait = state / "news-c1.wait"
        w = json.loads(wait.read_text())
        w["held"]["since"] = ago(601)
        wait.write_text(json.dumps(w))
        self.bp("_wake_check")
        self.assertEqual(self.typed(), typed)
        said = (state / "notify.log").read_text()
        self.assertIn("a menu in its pane, waiting on an answer, has held it for 10 minutes", said)
        self.assertNotIn("draft", said)

    def test_an_exclude_that_isnt_text_keeps_every_byte(self):
        exclude = self.repo / ".git" / "info" / "exclude"
        was = b"/caf\xe9.txt\n/mine.txt"  # no line break at its end
        exclude.write_bytes(was)
        self.bp("config", "--news", "wake")
        self.assertTrue(exclude.read_bytes().startswith(was + b"\n#"))
        self.bp("config", "--news", "type")
        self.assertEqual(exclude.read_bytes(), was + b"\n")

    def test_an_exclude_that_cant_be_read_is_left_and_wake_refused(self):
        exclude = self.repo / ".git" / "info" / "exclude"
        exclude.unlink()
        exclude.mkdir()
        self.assertIn("can't be read", self.bp("config", "--news", "wake", ok=False).stderr)
        self.assertFalse((self.repo / ".agents").exists())
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["news"], "type")

    def test_a_hook_stays_while_the_exclude_cant_be_read_and_goes_with_its_line_after(self):
        self.bp("config", "--news", "wake")
        exclude, hooks = self.repo / ".git" / "info" / "exclude", self.repo / ".agents" / "hooks.json"
        was, text = exclude.read_text(), hooks.read_text()
        exclude.unlink()
        exclude.mkdir()
        said = self.bp("config", "--news", "type").stderr
        self.assertIn("the news hook wasn't removed", said)
        self.assertIn("can't be read", said)
        self.assertEqual(hooks.read_text(), text)  # as said: nothing changed
        exclude.rmdir()
        exclude.write_text(was)
        self.bp("doctor", "--fix", ok=False)
        self.assertFalse(hooks.exists())
        self.assertNotIn(".agents", self.excluded())

    def test_a_hook_in_a_tracked_file_isnt_said_to_go_by_doctor(self):
        self.bp("config", "--news", "wake")
        sh("git", "add", "-f", ".agents/hooks.json", cwd=self.repo)
        sh("git", "commit", "-q", "-m", "hooks", cwd=self.repo)
        said = self.bp("config", "--news", "type").stderr
        self.assertIn("git tracks .agents/hooks.json, so bullpen doesn't change it: take bullpen-news-wake out", said)
        self.assertNotIn("doctor --fix", said)

    def test_a_hooks_file_the_branch_committed_is_never_changed(self):
        tid = self.start_task()
        wt = Path(self.show(tid)["worktree"])
        hooks = wt / ".agents" / "hooks.json"
        text = hooks.read_text()
        sh("git", "add", "-f", ".agents/hooks.json", cwd=wt)
        sh("git", "commit", "-q", "-m", "hooks", cwd=wt)
        self.gone(tid)
        self.bp("config", "--agent", "claude")
        said = self.bp("resume", tid).stderr
        self.assertIn("git tracks .agents/hooks.json, so bullpen doesn't change it", said)
        self.assertEqual(hooks.read_text(), text)
        self.assertEqual(sh("git", "status", "--porcelain", cwd=wt), "")

    def test_a_hook_behind_a_link_isnt_taken_out(self):
        self.bp("config", "--news", "wake")
        real = self.tmp / "elsewhere"
        (self.repo / ".agents").rename(real)
        (self.repo / ".agents").symlink_to(real)
        text = (real / "hooks.json").read_text()
        said = self.bp("config", "--news", "type").stderr
        self.assertIn("is behind a link, so bullpen doesn't change it: take bullpen-news-wake out of it yourself", said)
        self.assertNotIn("doctor --fix", said)  # it doesn't
        self.assertEqual((real / "hooks.json").read_text(), text)
        self.healthy()
        said = self.doctor()[1]["news"]
        self.assertEqual(said[0], "FAIL")
        self.assertIn("take bullpen-news-wake out of it yourself", said[1])

    def test_a_refused_switch_of_agents_changes_no_hook(self):
        claudes, agys = self.repo / ".claude" / "settings.local.json", self.repo / ".agents" / "hooks.json"
        self.bp("config", "--news", "wake")
        was = agys.read_text()
        claudes.parent.mkdir(exist_ok=True)
        claudes.write_text("{not json")
        p = self.bp("config", "--agent", "claude", ok=False)
        self.assertIn("doesn't parse", p.stderr)
        self.assertEqual(agys.read_text(), was)
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["coordinator_cmd"][0], "agy")
        # the other way round Claude Code's file isn't needed: it's said, and the switch is whole
        claudes.unlink()
        self.bp("config", "--agent", "claude")
        claudes.write_text("{not json")
        p = self.bp("config", "--agent", "antigravity")
        self.assertIn("wasn't removed from .claude/settings.local.json", p.stderr)
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["coordinator_cmd"][0], "agy")
        self.assertEqual(agys.read_text(), was)

    def test_permissions_are_skipped_only_where_the_person_asked_for_it(self):
        flag = "--dangerously-skip-permissions"
        self.set_commands(worker=["agy"], reviewer=["agy", "--mode", "accept-edits"], coordinator_cmd=["agy"])
        tid = self.start_task()
        self.assertNotIn(flag, self.last_argv())
        self.commit_and_ready(tid)
        self.assertNotIn(flag, self.last_argv())
        self.assertNotIn(flag, self.coordinator_argv())


class ClaudeAndCodexTest(BullpenTest):
    """What Antigravity brought changes nothing for another agent."""

    def test_claude_codes_commands_hooks_and_records_are_as_they_were(self):
        self.bp("up")
        tid = self.start_task()
        t = self.show(tid)
        argv = self.made()[-1]["options"]["command"]
        self.assertEqual([a for a in argv[-5:] if a != t["chat"]],
                         ["--session-id", "-n", f"{tid}: {t['title']}", argv[-1]])
        self.assertNotIn("--settings", argv)
        wt = Path(t["worktree"])
        self.assertIs(t["stop_hook"], True)
        self.assertFalse((wt / ".agents").exists())
        hook = json.loads((wt / ".claude" / "settings.local.json").read_text())["hooks"]["Stop"][0]["hooks"][0]
        self.assertTrue(hook["command"].endswith("2>/dev/null || true"), hook)
        brief = (next((self.tmp / "state").rglob(f"{tid}.full.md"))).read_text()
        self.assertIn("don't write to Claude's memory or settings.", brief)
        self.assertIn("mention of AI or Claude to commits", brief)
        chat = t["chat"]
        env = {**self.env, "REX_BLOCK": self.block(tid), "ANTIGRAVITY_CONVERSATION_ID": "not-its-own"}
        (wt / "a.txt").write_text("a\n")
        sh("git", "add", "a.txt", cwd=wt)
        sh("git", "commit", "-q", "-m", "a", cwd=wt)
        subprocess.run([str(BULLPEN), "ready", tid, "--summary", "A."], cwd=wt, env=env, check=True, capture_output=True)
        t = self.show(tid)
        self.assertEqual(t["chat"], chat)
        cfg = json.loads(self.bp("config", "--json").stdout)
        for record in (t, t["review"], cfg["coordinators"][0] if "coordinators" in cfg else {}):
            self.assertNotIn("agent", record)
        self.assertNotIn(".agents", (self.repo / ".git" / "info" / "exclude").read_text())
        self.assertIn("a hook in Claude Code wakes", self.bp("config", "--news", "type").stderr)

    def test_another_agents_are_too(self):
        codex = ["other-agent", "--yolo"]
        self.set_commands(worker=codex, reviewer=codex, coordinator_cmd=codex)
        self.bp("config", "--news", "monitor")  # it isn't refused what Antigravity is
        self.bp("up")
        tid = self.start_task()
        argv = self.made()[-1]["options"]["command"]
        argv = argv[argv.index("other-agent"):]
        self.assertEqual(argv[:4], [*codex, "-n", f"{tid}: {self.show(tid)['title']}"])
        self.assertIsNone(self.show(tid).get("stop_hook"))
        block = self.block(tid)
        (self.fake / "alive" / block).unlink()
        self.bp("_gone", block)
        self.bp("resume", tid)
        self.assertIn("--continue", self.made()[-1]["options"]["command"])
        p = self.bp("config", "--news", "wake", ok=False)
        self.assertIn("`wake` needs Claude Code as the coordinator (its Stop hook parks the waiter)", p.stderr)
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["models"]["worker"], "not set by bullpen: the command is other-agent, not claude")

    def test_another_agents_screen_is_read_as_ever(self):
        self.set_commands(coordinator_cmd=["aider"])
        self.bp("up")
        rule = "─" * 40
        turn = f"{rule}\n> fix the bug\n\nI fixed it.\n\n{rule}\n"
        screens = [turn + "> \n", f"{rule}\n> fix the bug\n{rule}\n? for shortcuts\n"]
        for n, screen in enumerate(screens):
            (self.fake / "screen_blk1").write_text(screen)
            self.assertFalse(json.loads(self.bp("prompt", "--coordinator", "c1").stdout)["draft"])
            self.bp("say", f"Message {n}")
            self.assertIn(("blk1", f"Message {n}"), self.typed())
        (self.fake / "screen_blk1").write_text(turn + "Run shell command? (y/n)\n")
        p = json.loads(self.bp("prompt", "--coordinator", "c1").stdout)
        self.assertEqual(p["question"], "Run shell command? (y/n)")

    def test_another_agents_news_whose_enter_failed_isnt_entered_or_typed_again(self):
        self.set_commands(coordinator_cmd=["codex"])
        self.bp("up")
        (self.fake / "screen_blk1").write_text("❯ half\n")
        self.bp("say", "Look at this")
        (self.fake / "screen_blk1").write_text("› \n")
        (self.fake / "key_fails_blk1").write_text("")
        self.bp("_flush")
        (self.fake / "key_fails_blk1").unlink()
        a_box_bullpen_cant_read = "› Look at this\n"
        (self.fake / "screen_blk1").write_text(a_box_bullpen_cant_read)
        enters = lambda: sum(a[0] == "send-key" and a[-2:] == ["blk1", "enter"] for a in self.rex_calls())
        pressed = enters()
        self.bp("_flush")
        self.assertEqual((self.typed()[-1], enters()), (("blk1", "Look at this"), pressed))
        self.assertEqual(list((self.tmp / "state").rglob("outbox*.txt")), [])

    def test_claude_code_hears_nothing_of_a_hooks_file_of_someone_elses(self):
        (self.repo / ".agents").mkdir()
        (self.repo / ".agents" / "hooks.json").write_text("[1]")
        for args in (["config", "--news", "wake"], ["up"], ["config", "--news", "type"]):
            self.assertNotIn(".agents", self.bp(*args).stderr)
        self.assertEqual((self.repo / ".agents" / "hooks.json").read_text(), "[1]")
