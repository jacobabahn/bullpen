"""Rules, the agents' model and the global config."""

import json
import os
import re
import subprocess
import unittest
from pathlib import Path

from support import setUpModule, tearDownModule, sh, BullpenTest, ROOT, BULLPEN, NO_CONFIG, NO_STATE  # a temp folder for each module


class ConfigTest(BullpenTest):
    def commit_rules(self, text):
        (self.repo / ".bullpen").mkdir(exist_ok=True)
        (self.repo / ".bullpen" / "rules.md").write_text(text)
        sh("git", "-C", str(self.repo), "add", ".")
        sh("git", "-C", str(self.repo), "commit", "-qm", "Rules")
        sh("git", "-C", str(self.repo), "push", "-q", "origin", "main")

    def personal_rules(self, text):
        d = next((self.tmp / "state" / "repos").iterdir())
        (d / "rules.md").write_text(text)

    def test_rules_from_the_repo_go_in_the_brief(self):
        self.commit_rules("- Keep functions small.\n")
        self.start_task()
        brief = self.full_brief()
        self.assertIn("## Rules for this repository\n\n- Keep functions small.\n", brief)
        self.assertLess(brief.index("Make it work."), brief.index("Keep functions small."))
        self.assertLess(brief.index("Keep functions small."), brief.index("## How you work"))

    def test_personal_rules_go_in_the_brief(self):
        self.bp("up")
        self.personal_rules("- Say it plainly.\n")
        self.bp("add", "Fix", "--brief", "Make it work.")
        self.bp("start", "BP-1")
        self.assertIn("## Rules for this repository\n\n- Say it plainly.\n", self.full_brief())

    def test_both_rules_files_repo_first(self):
        self.commit_rules("- Repo rule.\n")
        self.bp("up")
        self.personal_rules("- My rule.\n")
        self.bp("add", "Fix", "--brief", "Make it work.")
        self.bp("start", "BP-1")
        brief = self.full_brief()
        self.assertEqual(brief.count("## Rules for this repository"), 1)
        self.assertLess(brief.index("Repo rule."), brief.index("My rule."))
        out = self.bp("rules").stdout
        self.assertIn("From .bullpen/rules.md on origin/main", out)
        self.assertIn("rules.md\n\n- My rule.", out)
        self.assertLess(out.index("Repo rule."), out.index("My rule."))

    def test_no_rules_no_heading(self):
        self.start_task()
        self.assertNotIn("Rules for this repository", self.full_brief())
        self.commit_and_ready("BP-1")
        prompt = next((self.tmp / "state").rglob("BP-1.review-1.md")).read_text()
        self.assertNotIn("Rules for this repository", prompt)
        self.assertIn("No rules.", self.bp("rules").stdout)

    def test_uncommitted_rules_in_the_main_checkout_are_not_used(self):
        self.commit_rules("- Committed rule.\n")
        (self.repo / ".bullpen" / "rules.md").write_text("- Half-written rule.\n")
        self.start_task()
        brief = self.full_brief()
        self.assertIn("Committed rule.", brief)
        self.assertNotIn("Half-written", brief)
        self.assertNotIn("Half-written", self.bp("rules").stdout)

    def test_reviewer_gets_the_workers_rules(self):
        self.commit_rules("- Repo rule.\n")
        tid = self.start_task()
        wt = self.show(tid)["worktree"]
        (Path(wt) / ".bullpen" / "rules.md").write_text("- Changed by the worker.\n")
        self.commit_and_ready(tid)
        prompt = next((self.tmp / "state").rglob("BP-1.review-1.md")).read_text()
        self.assertIn("## Rules for this repository", prompt)
        self.assertIn("Check that the work follows them.", prompt)
        self.assertIn("- Repo rule.", prompt)
        self.assertNotIn("Changed by the worker", prompt)

    def test_a_restarted_task_keeps_the_base_rules(self):
        self.commit_rules("- Repo rule.\n")
        tid = self.start_task()
        wt = self.show(tid)["worktree"]
        (Path(wt) / ".bullpen" / "rules.md").write_text("- Changed by the worker.\n")
        self.bp("_gone", self.block(tid))
        self.assertEqual(self.show(tid)["status"], "stopped")
        self.bp("start", tid)
        brief = self.full_brief()
        self.assertIn("- Repo rule.", brief)
        self.assertNotIn("Changed by the worker", brief)
        saved = next((self.tmp / "state").rglob("BP-1.rules.md")).read_text()
        self.assertEqual(saved, "- Repo rule.\n")

    def test_rules_edit_opens_the_personal_file(self):
        self.bp("up")
        editor = self.tmp / "ed"
        editor.write_text("#!/bin/sh\necho '- Edited.' > \"$1\"\n")
        editor.chmod(0o755)
        self.env = {**self.env, "EDITOR": str(editor), "VISUAL": ""}
        self.bp("rules", "--edit")
        out = self.bp("rules").stdout
        self.assertIn("- Edited.", out)
        self.assertIn(str(self.tmp / "state" / "repos"), out)

    def test_no_model_set_leaves_the_command_alone(self):
        tid = self.start_task()
        self.assertNotIn("--model", self.last_command())
        self.assertIsNone(self.show(tid).get("model"))
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["models"], {"worker": "default (Claude Code picks)",
                                         "reviewer": "default (Claude Code picks)"})

    def test_config_model_sets_both_and_the_per_role_flags_one_each(self):
        cfg = json.loads(self.bp("config", "--model", "opus", "--json").stdout)
        self.assertEqual((cfg["worker_model"], cfg["reviewer_model"]), ("opus", "opus"))
        self.assertEqual(cfg["models"], {"worker": "opus", "reviewer": "opus"})
        cfg = json.loads(self.bp("config", "--reviewer-model", "sonnet", "--json").stdout)
        self.assertEqual((cfg["worker_model"], cfg["reviewer_model"]), ("opus", "sonnet"))
        cfg = json.loads(self.bp("config", "--worker-model", "claude-opus-4-1", "--json").stdout)
        self.assertEqual((cfg["worker_model"], cfg["reviewer_model"]), ("claude-opus-4-1", "sonnet"))
        cfg = json.loads(self.bp("config", "--model", "default", "--json").stdout)
        self.assertEqual((cfg["worker_model"], cfg["reviewer_model"]), ("default", "default"))

    def test_model_is_passed_at_start_resume_and_review(self):
        self.bp("config", "--worker-model", "opus", "--reviewer-model", "sonnet")
        tid = self.start_task()
        self.assertEqual(self.models(self.last_command()), ["opus"])
        self.assertEqual(self.show(tid)["model"], "opus")
        self.assertIn("    model: opus", self.bp("show", tid).stdout)
        blk = self.block(tid)
        (self.fake / "alive" / blk).unlink()
        self.bp("_gone", blk)
        self.bp("resume", tid)
        cmd = self.last_command()
        self.assertIn("--resume", cmd)
        self.assertEqual(self.models(cmd), ["opus"])
        self.commit_and_ready(tid)
        self.assertEqual(self.models(self.last_command()), ["sonnet"])

    def test_config_model_replaces_one_in_the_command(self):
        self.set_commands(worker=["claude", "--permission-mode", "auto", "--model", "opus"],
                          reviewer=["claude", "--model=haiku", "--permission-mode", "auto"])
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["models"], {"worker": "opus", "reviewer": "haiku"})
        self.bp("config", "--model", "sonnet")
        tid = self.start_task()
        self.assertEqual(self.models(self.last_command()), ["sonnet"])
        self.assertEqual(self.show(tid)["model"], "sonnet")
        self.commit_and_ready(tid)
        cmd = self.last_command()
        self.assertEqual(self.models(cmd), ["sonnet"])
        self.assertFalse(any(a.startswith("--model=") for a in cmd))

    def test_model_default_drops_the_commands_own(self):
        self.set_commands(worker=["claude", "--permission-mode", "auto", "--model", "opus"],
                          reviewer=["claude", "--permission-mode", "auto", "--model=opus"])
        cfg = json.loads(self.bp("config", "--model", "default", "--json").stdout)
        self.assertEqual(cfg["models"], {"worker": "default (Claude Code picks)",
                                         "reviewer": "default (Claude Code picks)"})
        tid = self.start_task()
        self.assertEqual(self.models(self.last_command()), [])
        self.assertIsNone(self.show(tid).get("model"))
        self.commit_and_ready(tid)
        cmd = self.last_command()
        self.assertEqual(self.models(cmd), [])
        self.assertFalse(any(a.startswith("--model") for a in cmd))

    def test_start_model_is_for_that_task_and_stays_on_resume(self):
        self.bp("config", "--model", "opus")
        self.bp("up")
        tid = self.bp("add", "Fix it", "--brief", "x").stdout.strip()
        self.bp("start", tid, "--model", "haiku")
        self.assertEqual(self.models(self.last_command()), ["haiku"])
        blk = self.block(tid)
        (self.fake / "alive" / blk).unlink()
        self.bp("_gone", blk)
        self.bp("resume", tid)
        self.assertEqual(self.models(self.last_command()), ["haiku"])
        tid2 = self.bp("add", "Other", "--brief", "x").stdout.strip()
        self.bp("start", tid2)
        self.assertEqual(self.models(self.last_command()), ["opus"])

    def test_add_model_carries_to_a_start_by_itself(self):
        self.bp("config", "--worker-model", "opus")
        tid = self.ready_with_a_commit()
        self.assertEqual(self.models(self.api("session.new_layer")[0]["layout"]["block"]["options"]["command"]), ["opus"])
        nxt = self.bp("add", "Next", "--brief", "x", "--after", tid, "--model", "haiku").stdout.strip()
        self.assertEqual(self.show(nxt)["worker_model"], "haiku")
        self.assertIn("Model: haiku.", self.bp("ls").stdout)
        self.assertIn("    model: haiku (its own, over the config's opus)", self.bp("show", nxt).stdout)
        self.merge_on_github(tid)
        self.bp("accept", tid)
        self.assertEqual(self.show(nxt)["status"], "working")
        self.assertEqual(self.models(self.last_command()), ["haiku"])
        self.assertEqual(self.show(nxt)["model"], "haiku")

    def test_model_sets_and_clears_a_tasks_own(self):
        self.bp("config", "--worker-model", "opus")
        self.bp("up")
        tid = self.bp("add", "Fix it", "--brief", "x").stdout.strip()
        self.assertIn(f"{tid} uses sonnet", self.bp("model", tid, "sonnet").stdout)
        self.bp("start", tid)
        self.assertEqual(self.models(self.last_command()), ["sonnet"])
        out = self.bp("model", tid, "--clear").stdout
        self.assertIn(f"{tid} uses the config's worker model (opus)", out)
        self.assertIn("takes effect at its next start or resume", out)
        self.assertNotIn("worker_model", self.show(tid))
        self.assertNotIn("Model:", self.bp("ls").stdout)
        self.assertEqual(len(self.api("session.new_layer")), 1)  # nothing restarted
        self.bp("model", tid, "haiku")
        self.assertIn("running sonnet until its next start or resume", self.bp("show", tid).stdout)
        blk = self.block(tid)
        (self.fake / "alive" / blk).unlink()
        self.bp("_gone", blk)
        self.bp("resume", tid)
        self.assertEqual(self.models(self.last_command()), ["haiku"])
        self.assertNotEqual(self.bp("model", tid, ok=False).returncode, 0)

    def test_start_model_overrides_the_tasks_own(self):
        self.bp("up")
        tid = self.bp("add", "Fix it", "--brief", "x", "--model", "haiku").stdout.strip()
        self.bp("start", tid, "--model", "sonnet")
        self.assertEqual(self.models(self.last_command()), ["sonnet"])
        self.assertEqual(self.show(tid)["worker_model"], "sonnet")
        blk = self.block(tid)
        (self.fake / "alive" / blk).unlink()
        self.bp("_gone", blk)
        self.bp("resume", tid)
        self.assertEqual(self.models(self.last_command()), ["sonnet"])

    def test_other_agents_commands_are_left_alone(self):
        self.set_commands(worker=["codex", "--permission-mode", "auto"])
        cfg = json.loads(self.bp("config", "--model", "opus", "--json").stdout)
        self.assertIn("not claude", cfg["models"]["worker"])
        self.assertEqual(cfg["models"]["reviewer"], "opus")
        tid = self.start_task()
        cmd = self.api("session.new_layer")[-1]["layout"]["block"]["options"]["command"]
        self.assertNotIn("--model", cmd)
        self.assertIsNone(self.show(tid).get("model"))

    # ---------- global config ----------

    def global_cfg(self):
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        return json.loads(path.read_text()) if path.exists() else None

    def cfg(self, *args):
        return json.loads(self.bp("config", *args, "--json").stdout)

    def test_repo_settings_over_global_ones_over_defaults(self):
        self.bp("up")
        cfg = self.cfg("--global", "--merge", "squash", "--max-running", "5", "--worker-model", "opus")
        self.assertEqual(self.global_cfg(), {"merge": "squash", "max_running": 5, "worker_model": "opus"})
        self.assertEqual((cfg["merge"], cfg["max_running"], cfg["worker_model"]), ("squash", 5, "opus"))
        self.assertEqual(cfg["sources"]["merge"], "global")
        self.assertEqual(cfg["sources"]["stuck_after"], "default")
        cfg = self.cfg("--merge", "merge")
        self.assertEqual((cfg["merge"], cfg["sources"]["merge"]), ("merge", "repo"))
        self.assertEqual(self.global_cfg()["merge"], "squash")  # the repo's own doesn't change it
        # a later global change reaches what the repo doesn't set itself
        self.bp("config", "--global", "--max-running", "2")
        cfg = self.cfg()
        self.assertEqual((cfg["max_running"], cfg["merge"]), (2, "merge"))
        out = self.bp("config").stdout
        self.assertRegex(out, r"(?m)^  merge +merge +repo$")
        self.assertRegex(out, r"(?m)^  max_running +2 +global$")
        self.assertRegex(out, r"(?m)^  triage_minutes +10 +default$")
        self.assertIn("models: worker opus;", out)
        # the repo's config.json holds only its own settings
        own = json.loads(next((self.tmp / "state" / "repos").iterdir()).joinpath("config.json").read_text())
        self.assertEqual(own["merge"], "merge")
        self.assertNotIn("max_running", own)
        self.assertNotIn("worker_model", own)

    def test_unset_lets_the_global_value_apply(self):
        self.bp("config", "--global", "--review-rounds", "3")
        self.assertEqual(self.cfg("--review-rounds", "1")["review_rounds"], 1)
        cfg = self.cfg("--unset", "review_rounds")
        self.assertEqual((cfg["review_rounds"], cfg["sources"]["review_rounds"]), (3, "global"))
        cfg = self.cfg("--global", "--unset", "review_rounds")
        self.assertEqual((cfg["review_rounds"], cfg["sources"]["review_rounds"]), (2, "default"))
        self.assertEqual(self.global_cfg(), {})
        self.bp("config", "--unset", "merge")  # nothing of its own: nothing to do
        p = self.bp("config", "--unset", "nope", ok=False)
        self.assertIn("no setting nope", p.stderr)
        p = self.bp("config", "--unset", "prefix", ok=False)
        self.assertIn("prefix is this repository's own: change it with --prefix", p.stderr)
        self.assertEqual(self.cfg("--base", "dev")["base"], "dev")
        self.assertIsNone(self.cfg("--unset", "base")["base"])

    def test_global_refuses_what_only_a_repository_has(self):
        for flags in (["--prefix", "XY"], ["--base", "dev"], ["--news", "monitor"],
                      ["--board-others", "on", "--coordinator", "c1"]):
            p = self.bp("config", "--global", *flags, ok=False)
            self.assertIn("per repository, so not for the global config", p.stderr)
        p = self.bp("config", "--global", "--unset", "prefix", ok=False)
        self.assertIn("prefix is this repository's own: it can't be in the global config.json", p.stderr)
        self.assertIsNone(self.global_cfg())
        # one written by hand is ignored there
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True)
        path.write_text(json.dumps({"prefix": "XY", "merge": "squash"}))
        cfg = self.cfg()
        self.assertEqual((cfg["prefix"], cfg["merge"]), ("BP", "squash"))

    def at_the_default_places(self):
        """Settings and state where they are with nothing set, in a home of the test's own:
        never the machine's. The path of its global config.json."""
        home = self.tmp / "home"
        home.mkdir()
        self.env["HOME"] = str(home)
        del self.env["XDG_CONFIG_HOME"], self.env["BULLPEN_STATE"]
        return home / ".config" / "bullpen" / "config.json"

    def test_an_agents_pane_cant_change_the_persons_global_settings(self):
        path = self.at_the_default_places()
        tid = self.start_task()
        worker = self.block(tid)
        self.commit_and_ready(tid)
        reviewer = self.show(tid)["review"]["block"]
        self.bp("config", "--global", "--web-users", "me@x.test")  # the person, in a pane of their own
        before = path.read_text()
        for block, who in ((worker, "worker"), (reviewer, "reviewer")):
            for args in (["--web-users", "x@x.test"], ["--unset", "web_users"], ["--pickup", "on"], ["--model", "opus"]):
                p = self.bp_in(block, "config", "--global", *args, ok=False)
                self.assertEqual(p.returncode, 1)
                self.assertIn(f"not changing ~/.config/bullpen/config.json: this is {tid}'s {who}'s pane", p.stderr)
                self.assertIn("XDG_CONFIG_HOME", p.stderr)
            self.assertEqual(path.read_text(), before)
            self.assertIn("me@x.test", self.bp_in(block, "config", "--global").stdout)  # reading isn't refused
            self.assertIn("me@x.test", self.bp_in(block, "config", "--global", "--json").stdout)
        self.assertFalse((self.tmp / "home/.local/state/bullpen/pickup").exists())
        # a settings file of its own is the agent's to change
        self.env["XDG_CONFIG_HOME"] = str(self.tmp / "own")
        self.bp_in(worker, "config", "--global", "--merge", "squash")
        self.assertEqual(json.loads((self.tmp / "own/bullpen/config.json").read_text()), {"merge": "squash"})
        self.assertEqual(path.read_text(), before)
        # and the default one by another name is still the default one
        (self.tmp / "link").symlink_to(self.tmp / "home" / ".config")
        for config_home in (self.tmp / "link", self.tmp / "home" / ".config"):
            self.env["XDG_CONFIG_HOME"] = str(config_home)
            self.bp_in(worker, "config", "--global", "--merge", "squash", ok=False)
        self.assertEqual(path.read_text(), before)

    def test_the_person_the_board_and_the_coordinator_change_the_global_settings(self):
        path = self.at_the_default_places()
        self.start_task()
        for n, block in enumerate(("me", "blk1", "blk2"), 2):  # a pane of the person's, the coordinator's, the board's
            self.bp_in(block, "config", "--global", "--max-running", str(n))
            self.assertEqual(json.loads(path.read_text()), {"max_running": n})
        del self.env["REX_BLOCK"]  # a shell outside Rex
        self.bp("config", "--global", "--max-running", "9")
        self.assertEqual(json.loads(path.read_text()), {"max_running": 9})

    def test_a_state_folder_apart_cant_change_the_default_global_settings(self):
        path = self.at_the_default_places()
        state = self.tmp / "home" / ".local" / "state" / "bullpen"
        self.env["BULLPEN_STATE"] = str(self.tmp / "scratch")
        for pane in (True, False):
            if not pane:
                del self.env["REX_BLOCK"]
            for args in (["--web-users", "me@x.test"], ["--unset", "web_users"], ["--pickup", "on"]):
                p = self.bp("config", "--global", *args, ok=False)
                self.assertEqual(p.returncode, 1)
                self.assertIn("not changing ~/.config/bullpen/config.json: BULLPEN_STATE is", p.stderr)
                self.assertIn("XDG_CONFIG_HOME", p.stderr)
            self.assertIn("(none yet)", self.bp("config", "--global").stdout)
        self.assertFalse(path.exists() or (self.tmp / "scratch").exists())
        # both apart, or the default state folder named (as the watcher and bullpen web do): as ever
        self.env["XDG_CONFIG_HOME"] = str(self.tmp / "own")
        self.bp("config", "--global", "--merge", "squash")
        self.assertFalse(path.exists())
        del self.env["XDG_CONFIG_HOME"]
        self.env["BULLPEN_STATE"] = f"{state}/"
        self.bp("config", "--global", "--merge", "squash")
        self.assertEqual(json.loads(path.read_text()), {"merge": "squash"})

    def test_new_flags_check_their_numbers(self):
        for flag in ("--max-running", "--review-rounds"):
            p = self.bp("config", flag, "0", ok=False)
            self.assertIn("1 or more", p.stderr)
            p = self.bp("config", "--global", flag, "0", ok=False)
            self.assertIn("1 or more", p.stderr)
        self.assertEqual(self.cfg("--max-running", "4")["max_running"], 4)

    def test_the_tests_read_no_settings_of_this_machines(self):
        # what every test process has (support.py), and a bullpen run with it: never ~/.config/bullpen
        self.assertEqual((os.environ["XDG_CONFIG_HOME"], os.environ["BULLPEN_STATE"]), (NO_CONFIG, NO_STATE))
        p = subprocess.run([str(BULLPEN), "config", "--global"], cwd=self.tmp,
                           env={**os.environ, "BULLPEN_NO_BUILD": "1"}, text=True, capture_output=True, check=True)
        self.assertIn(f"global: {NO_CONFIG}/bullpen/config.json (none yet)", p.stdout)
        self.assertRegex(p.stdout, r"\n  board_look +text +default\n")
        self.assertFalse(Path(NO_CONFIG).exists() or Path(NO_STATE).exists())
        # a test's own: in its temp folder
        self.assertEqual((self.env["XDG_CONFIG_HOME"], self.env["BULLPEN_STATE"]),
                         (str(self.tmp / "xdg"), str(self.tmp / "state")))

    def test_doctor_and_config_write_home_as_a_tilde(self):
        self.healthy()
        self.env["HOME"] = str(self.tmp)
        out = self.bp("doctor").stdout
        self.assertNotIn(str(self.tmp), out)
        self.assertIn("ok    state: ~/state is writable", out)
        out = self.bp("config").stdout
        self.assertNotIn(str(self.tmp), out)
        self.assertEqual(out.splitlines()[0], "repo:   ~/proj")
        self.assertIn("global: ~/xdg/bullpen/config.json (none yet)", out)
        self.assertIn("no task BP-9 in ~/proj: `bullpen ls --all` lists them", self.bp("show", "BP-9", ok=False).stderr)

    def test_config_lists_the_settings_in_groups(self):
        out = self.bp("config").stdout
        # the groups come from the settings table: facts about them, not a copy of their titles
        titles = [l for l in out.splitlines() if l and not l.startswith(" ") and ":" not in l]
        self.assertEqual(len(titles), len(set(titles)))
        self.assertNotIn("Other", titles)  # each setting has a group
        self.assertEqual(titles[0], "Tasks")
        self.assertTrue(all(f"\n{t}\n  " in out for t in titles), out)  # none empty
        self.assertIn("Board\n  board_layout      grouped  default\n", out)
        self.assertRegex(out, r"(?m)^  worker +claude --permission-mode auto +default$")

    def test_piped_config_lines_up_only_the_short_values(self):
        # piped (no terminal): a long risk_paths is printed whole without padding its section
        why = "changes something that matters a great deal to everyone who uses it"
        for n in range(15):
            self.bp("config", "--risk-path", f"area{n}/", "--level", "high", "--why", why)
        paths = self.cfg()["risk_paths"]
        out = self.bp("config").stdout
        line = next(l for l in out.splitlines() if l.startswith("  risk_paths "))
        self.assertGreater(len(line), 1000)
        self.assertRegex(line, rf"^  risk_paths +{re.escape(json.dumps(paths))}  repo$")
        section = out.split("\n\n")
        review = next(s for s in section if "\n  risk_paths " in s)
        for l in review.splitlines()[1:]:
            if not l.startswith("  risk_paths "):
                self.assertNotRegex(l, r" {60}", l)

    def test_global_config_outside_a_repository(self):
        elsewhere = self.tmp / "elsewhere"
        elsewhere.mkdir()
        p = self.bp("config", "--global", "--notify", "all", cwd=elsewhere)
        self.assertIn("none: not in a git repository", p.stdout)
        self.assertRegex(p.stdout, r"(?m)^  notify +all +global$")
        self.assertNotRegex(p.stdout, r"(?m)^ *prefix")
        self.assertEqual(self.global_cfg(), {"notify": "all"})

    def test_global_stuck_after_reaches_the_panes_the_watcher_reads(self):
        tid = self.start_task()
        entry = self.tmp / "state" / "blocks" / f"{self.block(tid)}.json"
        elsewhere = self.tmp / "elsewhere"
        elsewhere.mkdir()
        self.bp("config", "--global", "--stuck-after", "45", cwd=elsewhere)
        self.assertEqual(json.loads(entry.read_text())["stuck_after"], 45)

    def test_a_config_from_before_the_global_one_keeps_only_what_isnt_the_default(self):
        self.bp("up")
        path = next((self.tmp / "state" / "repos").iterdir()) / "config.json"
        old = json.loads(path.read_text())
        old.pop("layered")
        for k in ("merge", "review_rounds", "notify", "max_running"):  # every setting, as bullpen wrote them
            old[k] = {"merge": "rebase", "review_rounds": 2, "notify": "needs", "max_running": 3}[k]
        old["stuck_after"] = 45
        path.write_text(json.dumps(old))
        self.bp("config", "--global", "--merge", "squash")
        cfg = self.cfg()
        self.assertEqual((cfg["merge"], cfg["sources"]["merge"]), ("squash", "global"))
        self.assertEqual((cfg["stuck_after"], cfg["sources"]["stuck_after"]), (45, "repo"))
        own = json.loads(path.read_text())
        self.assertTrue(own["layered"])
        for k in ("merge", "review_rounds", "notify", "max_running"):
            self.assertNotIn(k, own)
        self.assertEqual(len(cfg["coordinators"]), 1)

    def test_doctor_checks_the_global_config(self):
        self.healthy()
        _, lines = self.doctor()
        self.assertEqual(lines["global"][0], "--")
        self.bp("config", "--global", "--merge", "squash")
        p, lines = self.doctor()
        self.assertEqual(lines["global"][0], "ok", p.stdout)
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.write_text(json.dumps({"prefix": "XY"}))
        _, lines = self.doctor()
        self.assertEqual(lines["global"][0], "FAIL")
        self.assertIn("prefix, which only a repository can have", lines["global"][1])
        path.write_text("{oops")
        p, lines = self.doctor()
        self.assertEqual(p.returncode, 1)
        self.assertEqual(lines["global"][0], "FAIL")
        self.assertIn("doesn't parse", lines["global"][1])
        self.assertEqual(lines["setup"], ("--", "can't tell: the global config.json doesn't parse"))
        p = self.bp("ls", ok=False)
        self.assertIn(f"{path} doesn't parse", p.stderr)

    def test_doctor_on_an_unwritable_state_folder(self):
        if os.geteuid() == 0:
            self.skipTest("root writes anywhere")
        self.healthy()
        state = self.tmp / "state"
        state.chmod(0o555)
        self.addCleanup(state.chmod, 0o755)
        _, lines = self.doctor()
        self.assertEqual(lines["state"][0], "FAIL")
        self.assertIn(f"can't write to {state}", lines["state"][1])

    def test_doctor_outside_a_repository(self):
        self.healthy()
        elsewhere = self.tmp / "elsewhere"
        elsewhere.mkdir()
        p, lines = self.doctor(cwd=elsewhere)
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertEqual(lines["setup"][0], "--")

    def test_doctor_checks_the_setup_hook(self):
        self.healthy()
        self.commit_hook("setup", "#!/bin/sh\nnpm ci\n")
        self.assertEqual(self.doctor()[1]["setup"], ("ok", ".bullpen/setup.sh on origin/main"))
        self.commit_hook("setup", "#!/usr/bin/env -S sh -e\nnpm ci\n")  # env's options aren't the program
        self.assertEqual(self.doctor()[1]["setup"], ("ok", ".bullpen/setup.sh on origin/main"))
        self.commit_hook("setup", "#!/usr/bin/env -S sh -e\nif true; then\n")  # and sh still checks it
        self.assertIn("isn't valid sh", self.doctor()[1]["setup"][1])
        self.commit_hook("setup", "#!/usr/bin/env no-such-shell\necho hi\n")
        line = self.doctor()[1]["setup"]
        self.assertEqual(line[0], "FAIL")
        self.assertIn("runs under no-such-shell", line[1])
        self.commit_hook("setup", "if true; then\n")  # no #!: sh runs it, and it doesn't parse
        line = self.doctor()[1]["setup"]
        self.assertEqual(line[0], "FAIL")
        self.assertIn("isn't valid sh", line[1])
        (self.repo / ".bullpen" / "teardown.sh").write_text("echo bye\n")  # never committed
        line = self.doctor()[1]["teardown"]
        self.assertEqual(line[0], "FAIL")
        self.assertIn("isn't committed on origin/main", line[1])

    def test_doctor_checks_the_setup_command(self):
        self.healthy()
        self.bp("config", "--setup", "cd . && echo hi")
        self.assertEqual(self.doctor()[1]["setup"], ("ok", "config.json's setup: cd . && echo hi"))
        self.bp("config", "--setup", "no-such-tool install")
        line = self.doctor()[1]["setup"]
        self.assertEqual(line[0], "FAIL")
        self.assertIn("runs no-such-tool, which isn't on PATH", line[1])

    def test_up_hints_at_doctor_without_its_slow_checks(self):
        self.healthy()
        (self.fake / "gh_signed_out").write_text("")  # gh needs the network: up doesn't ask
        self.assertNotIn("problem", self.bp("up").stdout)
        self.env["BULLPEN_BOARD"] = str(self.tmp / "missing")
        (self.fake / "actions.json").write_text(json.dumps({"actions": []}))
        out = self.bp("up").stdout.splitlines()
        self.assertEqual(out[-1], "2 problems: run `bullpen doctor`")

    # ---------- one table of settings ----------

    def test_rebase_others_and_gh_have_flags(self):
        cfg = self.cfg("--rebase-others", "off", "--gh", "/opt/gh/bin/gh")
        self.assertEqual((cfg["rebase_others"], cfg["gh"]), (False, "/opt/gh/bin/gh"))
        self.assertEqual(cfg["sources"]["gh"], "repo")
        cfg = self.cfg("--gh", "")  # "": back to the gh on PATH
        self.assertIsNone(cfg["gh"])
        self.bp("config", "--global", "--rebase-others", "off")
        self.assertEqual(self.global_cfg(), {"rebase_others": False})

    def test_config_help_states_the_defaults(self):
        out = self.bp("config", "--help").stdout
        out = " ".join(out.split())
        for says in ("(default 3)", "(default 40)", "(default sonnet)", "(default rebase)",
                     "(default on)", "(default off)", "(default 20)", "(default needs)", "(default background)",
                     "(default 1 while workers or reviewers float, else 0)"):
            self.assertIn(says, out)
        self.assertNotIn("--coordinators", out)  # the command lists and the coordinators are file-only
        self.assertNotIn("--worker ", out)


class SettingsCopiesTest(unittest.TestCase):
    """The watcher keeps its own short copies of some settings: they must agree with
    the table in core/src/settings.rs. (The board reads core's.)"""

    @classmethod
    def setUpClass(cls):
        src = (ROOT / "core" / "src" / "settings.rs").read_text()
        consts = {"AGENT": ["claude", "--permission-mode", "auto"]}
        def val(v):
            kind, _, arg = v.partition("(")
            arg = arg[:-1]
            if kind == "List":
                return consts[arg[1:]] if arg.startswith("&") and arg[1:] in consts else re.findall(r'"([^"]*)"', arg)
            return {"Null": lambda: None, "Bool": lambda: arg == "true", "Int": lambda: int(arg),
                    "Str": lambda: json.loads(arg)}[kind]()
        table = src[src.index("pub static SETTINGS"):]
        table = table[:table.index("\n];\n")]
        rows = re.findall(r'base\("(\w+)", (Null|Bool\(\w+\)|Int\(\d+\)|Str\("[^"]*"\)|List\([^)]*\))', table)
        cls.DEFAULT_CONFIG = {k: val(v) for k, v in rows}
        assert len(cls.DEFAULT_CONFIG) == table.count("base(\"")  # every row read

    def test_the_watchers_stuck_after_agrees(self):
        src = (ROOT / "lua" / "watch.lua").read_text()
        m = re.search(r'"stuck_after":%s\*\(%d\+\)\'\)\) or (\d+)', src)
        self.assertEqual(int(m.group(1)), self.DEFAULT_CONFIG["stuck_after"])
