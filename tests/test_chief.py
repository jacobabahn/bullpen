"""The chief: `bullpen chief`, `up`, `up --here`, `tell` and `guide`, its session and
folder, `say`'s prefix from its pane, the coordinator's guide section while it runs, and
every command from its pane that isn't its own refused (cli/src/chief/). Its acts and
their safeguards are test_chief_acts's."""

import json
import os

from support import setUpModule, tearDownModule, BullpenTest, BULLPEN  # noqa: F401

CANT = "that isn't the chief's to do"


class ChiefTest(BullpenTest):
    def state(self):
        return self.tmp / "state"

    def record(self):
        return json.loads((self.state() / "chief.json").read_text())

    def entry(self, block):
        path = self.state() / "blocks" / f"{block}.json"
        return json.loads(path.read_text()) if path.exists() else None

    def chief(self):
        """Start the chief; its block."""
        self.bp("chief", "up")
        return self.record()["block"]

    def started(self):
        """The argv of the chief's pane, as `rex new` or `rex run` was given it."""
        for a in reversed(self.rex_calls()):
            if a[0] == "new" and a[1] == "chief" or a[0] == "run" and "bullpen: chief" in a:
                return a[a.index("--") + 1:]
        self.fail("the chief wasn't started")

    def global_config(self, **cfg):
        path = self.tmp / "xdg" / "bullpen" / "config.json"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(cfg))

    def test_chief_makes_its_session_in_its_folder_then_focuses_it_and_starts_again_when_its_pane_closed(self):
        out = self.bp("chief", "--from", "blk9", "--session", "session:1", cwd=self.tmp).stdout
        new = [a for a in self.rex_calls() if a[0] == "new"]
        self.assertEqual(len(new), 1)
        self.assertEqual(new[0][:6], ["new", "chief", "--json", "--window", "Chief", "-c"])
        self.assertEqual(new[0][6], str(self.state() / "chief"))
        self.assertEqual(new[0][new[0].index(f"BULLPEN_STATE={self.state()}") - 1], "--env")
        self.assertNotEqual(new[0][new[0].index("--") + 1], "env")
        self.assertIn(["block", "rename", "-s", "session:chief", self.record()["block"], "bullpen: chief"], self.rex_calls())
        rec = self.record()
        self.assertEqual(rec["session"], "session:chief")
        self.assertEqual(out, f"the chief started: {rec['block']}\n")
        self.assertEqual(self.rex_calls()[-1], ["focus", "-s", "session:chief", rec["block"]])
        self.assertEqual(self.entry(rec["block"]), {"role": "chief"})
        self.assertEqual(self.bp("chief").stdout, f"the chief focused: {rec['block']}\n")
        self.assertEqual(self.bp("chief", "up").stdout, f"the chief is running already: {rec['block']}\n")
        self.assertEqual(len([a for a in self.rex_calls() if a[0] in ("new", "run")]), 1)
        (self.fake / "alive" / rec["block"]).unlink()
        self.bp("_gone", rec["block"])
        self.assertIsNone(self.entry(rec["block"]))
        self.assertTrue(self.bp("chief", "up").stdout.startswith("the chief started: "))
        run = [a for a in self.rex_calls() if a[0] == "run"]
        self.assertEqual(len(run), 1)
        self.assertEqual(run[0][run[0].index("-s") + 1], "session:chief")
        self.assertEqual(run[0][run[0].index("--label") + 1], "bullpen: chief")
        self.assertNotEqual(self.record()["block"], rec["block"])

    def test_a_chief_rex_brought_back_as_a_bare_shell_is_closed_and_started_again(self):
        block = self.chief()
        (self.fake / f"shell_{block}").write_text("")
        self.assertTrue(self.bp("chief", "up").stdout.startswith("the chief started: "))
        self.assertIn(["block", "close", block], [a[:3] for a in self.rex_calls()])
        self.assertNotEqual(self.record()["block"], block)

    def test_the_command_line_it_starts_is_claude_named_with_its_session_and_guide(self):
        self.chief()
        argv = self.started()
        cmd = argv[argv.index("--permission-mode") - 1:]
        self.assertEqual(cmd[1:3], ["--permission-mode", "auto"])
        session = cmd[cmd.index("--session-id") + 1]
        self.assertRegex(session, r"^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
        self.assertEqual(self.record()["chat"], session)
        self.assertEqual(cmd[cmd.index("-n") + 1], "bullpen: chief")
        self.assertEqual(cmd[cmd.index("--append-system-prompt") + 1], self.bp("chief", "guide").stdout)
        self.assertEqual(cmd[-1], f"You are the bullpen chief. The bullpen CLI is {BULLPEN.resolve()}. Run "
                                  f"`{BULLPEN.resolve()} repos` and `{BULLPEN.resolve()} ls --all-repos`, then say "
                                  "in one short line that you are ready.")
        settings = json.loads((self.state() / "chief" / ".claude" / "settings.local.json").read_text())
        self.assertEqual(settings["permissions"]["deny"], ["Write", "Edit", "NotebookEdit"])

    def test_a_codex_chief_registers_only_its_own_thread_and_inherits_only_the_model(self):
        self.global_config(coordinator_cmd=["codex", "-m", "gpt-test", "--sandbox", "workspace-write"])
        block = self.chief()
        argv = self.started()
        self.assertTrue(argv[0].endswith("codex"))
        self.assertEqual(argv[1:-1], ["--model", "gpt-test", "--sandbox", "read-only",
                                      "--ask-for-approval", "on-request"])
        self.assertIn("_codex_started chief", argv[-1])
        self.assertIn("Your guide follows", argv[-1])
        self.env["CODEX_THREAD_ID"] = "chief-thread"
        self.assertNotEqual(self.bp_in("other", "_codex_started", "chief", ok=False).returncode, 0)
        self.bp_in(block, "_codex_started", "chief")
        self.assertEqual(self.record()["chat"], "chief-thread")

    def test_chief_cmd_chooses_its_command_and_refuses_unsupported_agents(self):
        self.global_config(chief_cmd=["claude", "--model", "opus"], coordinator_cmd=["claude", "--model", "haiku"])
        self.chief()
        self.assertEqual(self.models(self.started()), ["opus"])
        (self.fake / "alive" / self.record()["block"]).unlink()
        self.global_config(coordinator_cmd=["aider"])
        said = self.bp("chief", "up", ok=False).stderr
        self.assertIn("the chief runs Claude Code, Codex or Antigravity, and its command is `aider`: set `chief_cmd`", said)

    def test_its_guide_names_this_bullpen_and_its_rules(self):
        guide = self.bp("chief", "guide", cwd=self.tmp).stdout
        self.assertTrue(guide.startswith("# Bullpen chief\n"))
        self.assertIn(f"The bullpen CLI is `{BULLPEN.resolve()}`", guide)
        self.assertNotIn("{{", guide)
        for heading in ("## Rules", "## Reading", "## Delegating", "## Reporting"):
            self.assertIn(heading, guide)
        self.assertIn("**Act yourself only on what waits on the person**", guide)
        self.assertIn("more than 20 acts in 10 minutes puts you on hold", guide)

    def test_say_from_its_pane_types_chief_first_and_from_anywhere_else_not(self):
        self.bp("up")
        chief = self.chief()
        self.bp_in(chief, "say", "the", "person", "wants", "BP-1", "started")
        self.bp_in(chief, "say", "Chief: said once")
        self.bp("say", "from the person")
        sent = [text for block, text in self.typed() if block == "blk1"]
        self.assertEqual(sent, ["Chief: the person wants BP-1 started", "Chief: said once", "from the person"])

    def test_a_command_its_agent_runs_from_another_pane_is_the_chiefs_too(self):
        self.bp("up")
        pane = self.new_pane()
        (self.fake / f"pid_{pane}").write_text(str(os.getpid()))
        self.bp_in(pane, "chief", "up", "--here")
        self.bp_in("elsewhere", "say", "hello")
        self.assertEqual(self.typed()[-1], ("blk1", "Chief: hello"))
        self.assertIn(CANT, self.bp_in("elsewhere", "add", "A task", ok=False).stderr)

    def test_the_coordinators_guide_has_its_section_while_a_chief_runs(self):
        self.bp("up")
        self.assertNotIn("## The chief", self.bp("guide").stdout)
        chief = self.chief()
        guide = self.bp("guide").stdout
        self.assertIn("## The chief", guide)
        self.assertIn("Its messages to you start `Chief: `", guide)
        told = [text for block, text in self.typed(guide=True) if block == "blk1"]
        self.assertEqual(len(told), 1)
        self.assertTrue(told[0].startswith("bullpen · Your coordinator guide changed now that the chief runs: it "
                                           "has the section The chief now."), told[0])
        (self.fake / "alive" / chief).unlink()
        self.assertNotIn("## The chief", self.bp("guide").stdout)

    def test_a_command_that_isnt_the_chiefs_is_refused_from_its_pane_and_changes_nothing(self):
        tid = self.ready_with_a_commit()
        self.bp("later", "An idea")
        chief = self.chief()
        tasks = sorted((self.state() / "repos").rglob("tasks/*.json"))
        before = {p: p.read_text() for p in tasks}
        said = self.bp_in(chief, "tell", tid, "hi", ok=False).stderr
        self.assertEqual(said, f"bullpen: not running `bullpen tell`: this is the chief's pane, and {CANT}. It "
                               "reads every repository, delegates work to their coordinators with `bullpen say "
                               "--repo REPO`, and acts only on what waits on the person (accept, close, drop, "
                               "revert, answer, reply, start, resume, limit), on the person's word\n")
        for args in (["config", "--merge", "squash"], ["doctor", "--fix"], ["news"], ["add", "More"],
                     ["up", "--here"], ["rules", "--edit"], ["brief", tid, "--add", "More"],
                     ["issue", "12", "--score", "clear,small,low,yes", "--why", "Worth it"], ["diff", tid, "--pane"]):
            self.assertIn(CANT, self.bp_in(chief, *args, ok=False).stderr, args)
        self.assertIn(f"not changing L1: this is the chief's pane, and {CANT}",
                      self.bp_in(chief, "later", "L1", "--drop", ok=False).stderr)
        self.assertIn(f"not adding \"Another idea\" to {self.repo.name}'s backlog: this is the chief's pane, and {CANT}",
                      self.bp_in(chief, "later", "Another idea", ok=False).stderr)
        self.assertEqual([i["title"] for i in json.loads(self.bp("later", "--json").stdout)], ["An idea"])
        self.assertEqual({p: p.read_text() for p in tasks}, before)
        self.assertEqual(self.show(tid)["status"], "ready")
        for args in (["ls", "--all-repos"], ["show", tid], ["repos", "--json"], ["news", "--recent"],
                     ["later", "--json"], ["guide"]):
            self.bp_in(chief, *args)
        self.bp("accept", tid)

    def test_chief_tell_types_to_it_but_not_from_its_own_pane_or_with_none(self):
        self.assertIn("no chief is running: `bullpen chief up` starts one",
                      self.bp("chief", "tell", "hello", ok=False).stderr)
        chief = self.chief()
        self.assertEqual(self.bp("chief", "tell", "what's", "waiting?").stdout, "typed to the chief\n")
        self.assertEqual(self.typed()[-1], (chief, "what's waiting?"))
        self.assertIn("this is the chief's own pane", self.bp_in(chief, "chief", "tell", "me", ok=False).stderr)

    def test_up_here_makes_this_pane_the_chief_once_and_never_a_panes_of_bullpens(self):
        self.bp("up")
        pane = self.new_pane()
        out = self.bp_in(pane, "chief", "up", "--here").stdout
        self.assertEqual(out.splitlines()[0], f"the chief: this pane ({pane}).")
        self.assertIn("chief guide` to read the chief's guide", out)
        self.assertEqual(self.record()["block"], pane)
        self.assertEqual(self.entry(pane), {"role": "chief"})
        self.assertIn("already", self.bp_in(pane, "chief", "up", "--here").stdout)
        other = self.new_pane()
        self.assertIn(f"the chief runs already, in {pane}", self.bp_in(other, "chief", "up", "--here", ok=False).stderr)
        said = self.bp_in("blk1", "chief", "up", "--here", ok=False).stderr
        self.assertIn("this pane is bullpen's already (its coordinator's)", said)
        tid = self.bp("add", "A task", "--brief", "Do it.").stdout.strip()
        self.bp("start", tid)
        said = self.bp_in(self.block(tid), "chief", "up", "--here", ok=False).stderr
        self.assertIn(f"not making this pane the chief: this is {tid}'s worker's pane", said)

    def test_up_here_keeps_the_session_rex_says_holds_this_pane_else_rex_session(self):
        self.rex_session("session:7")
        pane = self.new_pane()
        self.bp_in(pane, "chief", "up", "--here")
        self.assertEqual(self.record()["session"], "session:7")
        other = self.new_pane()
        self.rex_lost(other)
        said = self.bp_in(other, "chief", "up", "--here", ok=False).stderr
        self.assertIn(f"Rex can't say which session holds this pane ({other})", said)
        (self.fake / "alive" / pane).unlink()
        self.rex_lost(other, "session:8")
        self.bp_in(other, "chief", "up", "--here")
        self.assertEqual(self.record()["session"], "session:8")
