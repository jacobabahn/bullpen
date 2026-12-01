"""Nothing is typed into an input box in shell mode, where it would run as a command: each
thing bullpen types waits, or is refused. The screen is a real pane's (cli/src/screen/tests/input)."""

from support import ROOT, BullpenTest, setUpModule, tearDownModule  # a temp folder for each module

SCREENS = ROOT / "cli" / "src" / "screen" / "tests" / "input"
WHY = "its input box is in shell mode, where a message would run as a command"


class ShellModeTest(BullpenTest):
    def put(self, blk, name="shell_idle"):
        (self.fake / f"screen_{blk}").write_bytes((SCREENS / f"{name}.vt").read_bytes())

    def empty(self, blk):
        (self.fake / f"screen_{blk}").write_text("❯ \n")

    def told(self, blk):
        return [text for b, text in self.typed() if b == blk]

    def test_tell_is_refused(self):
        tid = self.start_task()
        blk = self.block(tid)
        for name in ("shell_idle", "shell_truecolor", "shell_working", "shell_draft"):
            self.put(blk, name)
            p = self.bp("tell", tid, "Also this", ok=False)
            self.assertIn(f"something is half-typed in {tid}'s pane: nothing was sent", p.stderr, name)
        self.assertEqual(self.told(blk), [])

    def test_what_the_person_says_and_news_wait_for_an_empty_input(self):
        self.bp("up")
        tid = self.start_task()
        was = len(self.told("blk1"))
        self.put("blk1")
        p = self.bp("say", "Look at this")
        self.assertIn("half-typed in c1 in proj's input: this is typed once it's empty", p.stdout)
        self.bp_in(self.block(tid), "ask", tid, "Which one?")
        self.bp("_flush")
        self.assertEqual(len(self.told("blk1")), was)
        self.empty("blk1")
        self.bp("_flush")
        self.assertEqual(self.told("blk1")[was], "Look at this")
        self.assertIn("Which one?", self.told("blk1")[was + 1])

    def test_a_brief_that_changed_isnt_typed(self):
        tid = self.start_task()
        blk = self.block(tid)
        self.put(blk)
        p = self.bp("brief", tid, "--add", "More.", ok=False)
        self.assertIn("the message didn't reach its worker", p.stderr)
        self.assertIn(WHY, p.stderr)
        self.assertEqual(self.told(blk), [])

    def test_a_reviewers_findings_go_to_the_coordinator(self):
        tid = self.start_task()
        blk = self.block(tid)
        self.commit_and_ready(tid)
        was = self.told(blk)
        self.put(blk)
        self.verdict(tid, "changes", "The fix misses the empty case.")
        self.assertEqual(self.show(tid)["why"], "Review findings didn't reach its worker")
        self.assertEqual(self.told(blk), was)
        self.empty(blk)
        self.bp("tell", tid, "Read the findings.")
        self.assertEqual(self.told(blk)[-1], "Read the findings.")

    def test_a_question_over_it_isnt_answered(self):
        tid = self.start_task()
        blk = self.block(tid)
        screen = self.fake / f"screen_{blk}"
        self.bp("_event", blk, "blocked", "permission", "Allow it?")
        said = " Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n"
        screen.write_text(said + "────\n! \n────\n  ! for shell mode\n")
        self.assertIn("isn't at that prompt any more", self.bp("answer", tid, "1", ok=False).stderr)
        self.assertEqual(self.told(blk), [])

    def test_news_that_couldnt_be_typed_is_kept(self):
        self.bp("up")
        self.put("blk1")
        self.bp("say", "Look at this")
        self.empty("blk1")
        (self.fake / "send_fails_blk1").write_text("")
        self.bp("_flush", ok=False)
        (self.fake / "send_fails_blk1").unlink()
        self.bp("_flush")
        self.assertEqual(self.told("blk1")[-1], "Look at this")
