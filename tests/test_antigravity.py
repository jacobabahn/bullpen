"""Antigravity CLI (`agy`) as a coordinator, worker, reviewer or tour agent."""

import json
import subprocess
import textwrap
from pathlib import Path

from support import setUpModule, tearDownModule, BULLPEN, BullpenTest  # a temp folder for each module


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
        self.assertTrue(cmd.endswith("|| true"))
        # simulate agy Stop hook with transcriptPath + fullyIdle: false -> waits on background job
        import subprocess
        transcript = self.tmp / "transcript_full.jsonl"
        transcript.write_text("\n".join([
            json.dumps({"step_index": 1, "type": "PLANNER_RESPONSE", "tool_calls": [
                {"name": "run_command", "args": {"CommandLine": "cargo test", "toolSummary": "Tests"}}
            ]}),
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
        self.assertEqual(p.returncode, 0)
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

    def test_resume_continues_the_last_session_with_prompt_interactive(self):
        tid = self.start_task()
        block = self.block(tid)
        (self.fake / "alive" / block).unlink()
        self.bp("_gone", block)
        self.bp("resume", tid)
        argv = self.last_argv()
        self.assertIn("--continue", argv)
        self.assertIn("--prompt-interactive", argv)
        self.assertLess(argv.index("--continue"), argv.index("--prompt-interactive"))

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
        self.assertIn("--news type", p.stderr)
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["news"], "type")
        # `wake` works for Antigravity, writing `.agents/hooks.json` (never `.claude/settings.local.json`)
        self.bp("config", "--news", "wake")
        agy_hook = self.repo / ".agents" / "hooks.json"
        claude_hook = self.repo / ".claude" / "settings.local.json"
        self.assertTrue(agy_hook.exists())
        self.assertFalse(claude_hook.exists())
        hooks = json.loads(agy_hook.read_text())
        self.assertIn("bullpen-news-wake", hooks)
        self.assertTrue(hooks["bullpen-news-wake"]["Stop"][0]["command"].endswith("news --wake"))
        # switching back to `type` removes `.agents/hooks.json`
        self.bp("config", "--news", "type")
        self.assertFalse(agy_hook.exists())

    def test_up_refuses_monitored_antigravity_and_tracked_hooks_for_wake(self):
        self.set_commands(news="monitor")
        p = self.bp("up", ok=False)
        self.assertIn("needs Claude Code's Monitor tool", p.stderr)
        self.assertEqual([a for a in self.rex_calls() if a[0] == "run"], [])
        # if `.agents/hooks.json` is tracked in git, `wake` refuses cleanly rather than dirtying the repo
        import subprocess
        self.set_commands(news="type")
        agy_hook = self.repo / ".agents" / "hooks.json"
        agy_hook.parent.mkdir(parents=True, exist_ok=True)
        agy_hook.write_text("{}\n")
        subprocess.run(["git", "-C", str(self.repo), "add", "-f", ".agents/hooks.json"], check=True)
        subprocess.run(["git", "-C", str(self.repo), "commit", "-m", "track hooks"], check=True, capture_output=True)
        p = self.bp("config", "--news", "wake", ok=False)
        self.assertIn(".agents/hooks.json is tracked in git", p.stderr)
        self.assertIn("--news wait", p.stderr)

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
        self.assertIn(["send", "-s", "session:1", "-b", blk, "1"], self.rex_calls())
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
        self.bp("answer", tid, "2", "--prompt", p2["id"])
        keys = [c for c in self.rex_calls() if c[0] == "send-key" and blk in c]
        self.assertEqual([k[-1] for k in keys[-2:]], ["down", "enter"])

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
        self.assertIn("1 running worker has its Stop hook", lines["workers"][1])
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

    def test_news_by_wait_delivers_batch_to_stdout_and_stops_on_switch(self):
        import subprocess, time
        from support import BULLPEN
        self.bp("config", "--news", "wait")
        up_out = self.bp("up").stdout
        self.assertIn("news: by wait", up_out)
        argv = self.coordinator_argv()
        prompt = argv[argv.index("--prompt-interactive") + 1]
        self.assertIn("News comes by wait", prompt)
        self.assertIn("## News by wait", prompt)
        self.assertIn("news --wait", prompt)
        # start `bullpen news --wait` as coordinator (blk1), then emit a wake-worthy news event
        env = {**self.env, "REX_BLOCK": "blk1"}
        proc = subprocess.Popen(
            [str(BULLPEN), "news", "--wait", "--every", "0.05"],
            cwd=self.repo, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        try:
            # wait until waiter registers itself in news-c1.wait
            wait_file = next((self.tmp / "state" / "repos").iterdir()) / "news-c1.wait"
            end = time.time() + 5
            while not wait_file.exists() and time.time() < end:
                time.sleep(0.05)
            self.assertTrue(wait_file.exists())
            tid = self.start_task()
            self.bp("_event", self.block(tid), "blocked", "permission", "Allow rm?")
            out, err = proc.communicate(timeout=10)
            self.assertEqual((proc.returncode, err), (0, ""))
            self.assertIn("Allow rm?", out)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
        # switching away from `wait` tells a running `--wait` to stop
        proc2 = subprocess.Popen(
            [str(BULLPEN), "news", "--wait", "--every", "0.05"],
            cwd=self.repo, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        try:
            time.sleep(0.2)
            self.bp("config", "--news", "type")
            out, err = proc2.communicate(timeout=5)
            self.assertEqual((proc2.returncode, err), (0, ""))
            self.assertIn("news is typed into your pane now", out)
        finally:
            if proc2.poll() is None:
                proc2.kill()
                proc2.wait()

    def test_antigravity_news_by_wake_stop_hook_waiter_and_doctor(self):
        import subprocess, time
        from support import BULLPEN
        self.bp("config", "--news", "wake")
        self.healthy()
        agy = self.fake / "agy"
        agy.write_text("#!/bin/sh\necho '1.5.13'\n")
        agy.chmod(0o755)
        argv = self.coordinator_argv()
        prompt = argv[argv.index("--prompt-interactive") + 1]
        self.assertIn("## News by wake (Antigravity)", prompt)
        self.assertIn("news --wait", prompt)
        # doctor reports the Antigravity Stop hook as ok
        _, lines = self.doctor()
        self.assertEqual(lines["news"], ("ok", "by wake: the hook is in .agents/hooks.json (Stop)"))
        # Stop hook with no waiter running tells the coordinator to continue and start `news --wait`
        env = {**self.env, "REX_BLOCK": "blk1"}
        stop_in = json.dumps({
            "hookEventName": "Stop",
            "terminationReason": "NO_TOOL_CALL",
            "fullyIdle": True,
            "continuationActive": False,
        })
        p = subprocess.run(
            [str(BULLPEN), "news", "--wake"],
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
            while not wait_file.exists() and time.time() < end:
                time.sleep(0.05)
            self.assertTrue(wait_file.exists())
            p2 = subprocess.run(
                [str(BULLPEN), "news", "--wake"],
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
            self.assertIn("news is typed into your pane now", out)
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


