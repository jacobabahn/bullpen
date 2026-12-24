"""Dependencies and the run queue."""

import json

from support import setUpModule, tearDownModule, BullpenTest  # a temp folder for each module


class QueueTest(BullpenTest):
    def set_config(self, **kv):
        path = next((self.tmp / "state" / "repos").iterdir()) / "config.json"
        path.write_text(json.dumps({**json.loads(path.read_text()), **kv}))

    def test_add_after_takes_repeats_and_commas_and_refuses_unknown_ids(self):
        for title in ("A", "B", "C"):
            self.bp("add", title, "--brief", "x")
        self.bp("add", "D", "--brief", "x", "--after", "BP-1", "--after", "2,bp-3")
        self.assertEqual(self.show("BP-4")["after"], ["BP-1", "BP-2", "BP-3"])
        p = self.bp("add", "E", "--brief", "x", "--after", "BP-9", ok=False)
        self.assertIn("no task BP-9", p.stderr)
        self.assertEqual(self.bp("add", "E", "--brief", "x").stdout.strip(), "BP-5")  # no ID was used up
        self.assertNotIn("after", self.show("BP-5"))

    def test_after_sets_changes_and_clears_and_refuses_cycles(self):
        for title in ("A", "B", "C"):
            self.bp("add", title, "--brief", "x")
        self.bp("after", "BP-2", "BP-1")
        self.bp("after", "BP-3", "BP-2")
        self.assertEqual(self.show("BP-3")["after"], ["BP-2"])
        p = self.bp("after", "BP-1", "BP-3", ok=False)
        self.assertIn("BP-3 already waits on BP-1 (BP-3 → BP-2 → BP-1): that would be a cycle", p.stderr)
        self.assertIn("can't wait on itself", self.bp("after", "BP-1", "BP-1", ok=False).stderr)
        self.assertIn("no task BP-7", self.bp("after", "BP-1", "BP-7", ok=False).stderr)
        self.assertNotEqual(self.bp("after", "BP-1", ok=False).returncode, 0)  # neither tasks nor --none
        self.bp("after", "BP-3", "BP-1,BP-2")
        self.assertEqual(self.show("BP-3")["after"], ["BP-1", "BP-2"])
        self.bp("after", "BP-3", "--none")
        self.assertNotIn("after", self.show("BP-3"))

    def test_start_refuses_a_task_whose_dependencies_arent_done_unless_forced(self):
        self.start_task("First")
        self.bp("add", "Second", "--brief", "x", "--after", "BP-1")
        p = self.bp("start", "BP-2", ok=False)
        self.assertIn("BP-2 waits on BP-1 (working)", p.stderr)
        self.assertIn("--force", p.stderr)
        self.assertEqual(self.show("BP-2")["status"], "todo")
        self.bp("start", "BP-2", "--force")
        self.assertEqual(self.show("BP-2")["status"], "working")
        self.assertIn("### BP-1: First (working, not accepted yet)", self.full_brief("BP-2"))

    def test_ls_and_show_say_what_a_todo_task_waits_on(self):
        self.start_task("First")
        self.bp("add", "Second", "--brief", "x", "--after", "BP-1")
        self.assertIn("Second  now  Waits on BP-1.", self.bp("ls").stdout)
        self.assertIn("waits: Waits on BP-1", self.bp("show", "BP-2").stdout)
        self.bp("drop", "BP-1", "--force")
        self.assertIn("Waits on BP-1 (dropped).", self.bp("ls").stdout)

    def test_accept_starts_queued_tasks_in_id_order_within_max_running(self):
        tid = self.ready_with_a_commit()
        self.bp("add", "Plain", "--brief", "x")  # BP-2: no dependencies, waits for the coordinator
        for title in ("Next", "Then", "Later"):
            self.bp("add", title, "--brief", "x", "--after", tid)
        self.bp("add", "Other", "--brief", "x")
        self.bp("start", "BP-6")
        self.set_config(max_running=3)
        self.merge_on_github(tid)
        self.bp("accept", tid)
        status = {t: self.show(t)["status"] for t in ("BP-2", "BP-3", "BP-4", "BP-5")}
        self.assertEqual(status, {"BP-2": "todo", "BP-3": "working", "BP-4": "working", "BP-5": "todo"})
        news = self.news_lines()
        self.assertIn("bullpen · BP-3 started (BP-1 was accepted)", news)
        self.assertIn("bullpen · BP-4 started (BP-1 was accepted)", news)
        self.assertFalse(any("BP-5 started" in l or "BP-2 started" in l for l in news))
        # BP-6 is dropped: its slot goes to BP-5, which was queued; BP-2 still waits
        self.bp("drop", "BP-6", "--force")
        self.assertEqual(self.show("BP-5")["status"], "working")
        self.assertEqual(self.show("BP-2")["status"], "todo")
        self.assertIn("bullpen · BP-5 started (BP-6 was dropped, freeing a slot)", self.news_lines())

    def test_a_queued_task_starts_from_the_coordinators_pane_too(self):
        tid = self.ready_with_a_commit()
        self.bp("add", "Next", "--brief", "x", "--after", tid)
        self.env["REX_BLOCK"] = "blk1"
        self.merge_on_github(tid)
        self.bp("accept", tid)
        self.assertEqual(self.news_lines()[-1], "bullpen · BP-2 started (BP-1 was accepted)")

    def test_a_task_waits_for_all_its_dependencies(self):
        tid = self.ready_with_a_commit()
        self.bp("add", "Other", "--brief", "x")
        self.bp("add", "Both", "--brief", "x", "--after", f"{tid},BP-2")
        self.merge_on_github(tid)
        self.bp("accept", tid)
        self.assertEqual(self.show("BP-3")["status"], "todo")

    def test_a_dropped_dependency_starts_nothing_and_asks_once(self):
        self.start_task("First")
        self.bp("add", "Second", "--brief", "x", "--after", "BP-1")
        self.bp("add", "Third", "--brief", "x", "--after", "BP-1")
        self.bp("drop", "BP-1", "--force")
        self.assertEqual((self.show("BP-2")["status"], self.show("BP-3")["status"]), ("todo", "todo"))
        asks = [l for l in self.news_lines() if "which was dropped" in l]
        self.assertEqual(len(asks), 1)
        self.assertIn("BP-2, BP-3 wait on BP-1, which was dropped, so they stay queued", asks[0])
        self.assertIn("bullpen after BP-2 --none", asks[0])
        self.assertIn("was dropped", self.bp("after", "BP-2", "BP-1", ok=False).stderr)

    def mark(self, tid, **fields):
        path = next((self.tmp / "state" / "repos").iterdir()) / "tasks" / f"{tid}.json"
        path.write_text(json.dumps({**json.loads(path.read_text()), **fields}))

    def accepted(self):
        tid = self.ready_with_a_commit()
        self.merge_on_github(tid)
        self.bp("accept", tid)
        return tid

    def test_add_after_an_accepted_task_starts_it_and_says_so(self):
        self.accepted()  # BP-1
        p = self.bp("add", "Next", "--brief", "x", "--after", "BP-1")
        self.assertEqual(p.stdout.strip(), "BP-2")  # stdout stays the ID
        self.assertIn("BP-2 started: BP-1 is accepted already", p.stderr)
        self.assertEqual(self.show("BP-2")["status"], "working")
        self.assertIn("bullpen · BP-2 started (BP-1 is accepted already)", self.news_lines())

    def break_the_queue(self):
        """The queue's run fails: the usage limit's file doesn't parse."""
        (self.tmp / "state" / "limit.json").write_text("{")

    def test_add_after_a_done_task_succeeds_even_if_starting_it_fails(self):
        self.accepted()  # BP-1
        self.break_the_queue()
        p = self.bp("add", "Next", "--brief", "x", "--after", "BP-1")  # exits 0: the task is saved
        self.assertEqual(p.stdout.strip(), "BP-2")
        self.assertIn("bullpen: ", p.stderr)
        self.assertIn("BP-2 is saved: `bullpen start BP-2` starts it", p.stderr)
        self.assertEqual(self.show("BP-2")["status"], "todo")

    def test_after_on_a_done_task_succeeds_even_if_starting_it_fails(self):
        self.accepted()  # BP-1
        self.bp("add", "Next", "--brief", "x")  # BP-2
        self.break_the_queue()
        p = self.bp("after", "BP-2", "BP-1")  # exits 0: what it waits on is saved
        self.assertEqual(p.stdout.strip(), "BP-2 waits on BP-1")
        self.assertIn("bullpen: ", p.stderr)
        self.assertIn("BP-2 is saved: `bullpen start BP-2` starts it", p.stderr)
        self.assertEqual(self.show("BP-2")["after"], ["BP-1"])

    def break_the_news(self):
        """news.log can't be written (a folder stands in its place) until the returned
        function puts it back."""
        log = next((self.tmp / "state" / "repos").iterdir()) / "news.log"
        kept = log.read_bytes() if log.exists() else None
        log.unlink(missing_ok=True)
        log.mkdir()

        def mend():
            log.rmdir()
            if kept is not None:
                log.write_bytes(kept)
        return mend

    def test_the_queue_goes_on_when_its_news_cant_be_written(self):
        dep = self.done_dependency()  # BP-1
        self.bp("add", "Waiting", "--brief", "x")  # BP-2
        self.mark("BP-2", after=[dep])  # queued, as if BP-1 landed while nothing ran the queue
        mend = self.break_the_news()
        p = self.bp("add", "Next", "--brief", "x", "--after", dep)  # BP-3
        mend()
        self.assertEqual(p.stdout.strip(), "BP-3")
        self.assertEqual((self.show("BP-2")["status"], self.show("BP-3")["status"]), ("working", "working"))
        self.assertIn("BP-3 started: BP-1 is accepted already", p.stderr)
        self.assertNotIn("is saved", p.stderr)
        self.assertEqual(p.stderr.count("bullpen: "), 2)  # one for each start's news line

    def test_the_queue_lets_go_of_each_task_before_the_next(self):
        self.bp("up")
        dep = self.done_dependency()
        self.set_config(max_running=9)
        for title in ("Starts", "Setup fails", "No base"):
            self.bp("add", title, "--brief", "x")
        for tid in ("BP-2", "BP-3", "BP-4"):
            self.mark(tid, after=[dep])
        self.mark("BP-4", base="nowhere")
        hands, seen = next((self.tmp / "state" / "repos").iterdir()) / "hands", self.tmp / "seen.json"
        look = self.tmp / "look.py"
        look.write_text(f"""
import fcntl, json, pathlib
def free(p):
    with p.open("a") as f:
        try:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return False
    return p.read_text() == ""
hands = pathlib.Path({str(hands)!r})
pathlib.Path({str(seen)!r}).write_text(json.dumps({{p.stem: free(p) for p in sorted(hands.glob("BP-[2-5].json"))}}))
""")
        self.bp("config", "--setup", f"""
            test "$BULLPEN_TASK" != BP-3 || exit 1
            test "$BULLPEN_TASK" != BP-5 || python3 {look}
        """)
        p = self.bp("add", "Last", "--brief", "x", "--after", dep)
        self.assertIn("BP-5 started", p.stderr)
        self.assertEqual([self.show(t)["status"] for t in ("BP-2", "BP-3", "BP-4")], ["working", "triage", "todo"])
        self.assertIn("BP-4 couldn't start", "\n".join(self.news_lines()))
        self.assertEqual(json.loads(seen.read_text()), {"BP-2": True, "BP-3": True, "BP-4": True, "BP-5": False})

    def test_the_usage_limit_news_that_cant_be_written_still_says_it_waits(self):
        dep = self.done_dependency()  # BP-1
        (self.tmp / "state" / "limit.json").write_text(json.dumps(
            {"at": "2026-01-01T00:00:00+00:00", "resets": "2999-01-01T00:00:00+00:00", "text": "x"}))
        mend = self.break_the_news()
        p = self.bp("add", "Next", "--brief", "x", "--after", dep)  # BP-2
        mend()
        self.assertEqual(self.show("BP-2")["status"], "todo")
        self.assertIn("bullpen: ", p.stderr)
        self.assertIn("BP-2 can start (BP-1 is accepted already), but the usage limit is reached", p.stderr)
        self.assertNotIn("is saved", p.stderr)

    def test_add_after_a_task_closed_with_nothing_to_merge_starts_it(self):
        self.bp("up")
        dep = self.done_dependency()  # BP-1
        self.mark(dep, closed=True)
        p = self.bp("add", "Next", "--brief", "x", "--after", dep)
        self.assertIn("BP-2 started: BP-1 is closed already", p.stderr)
        self.assertEqual(self.show("BP-2")["status"], "working")

    def test_add_after_a_done_task_with_no_slot_says_it_is_queued(self):
        self.bp("config", "--max-running", "1")
        self.start_task("First")  # BP-1 takes the one slot
        dep = self.done_dependency()  # BP-2
        p = self.bp("add", "Next", "--brief", "x", "--after", dep)
        self.assertIn("BP-3 is queued (BP-2 is accepted already): max_running (1) tasks are working", p.stderr)
        self.assertEqual(self.show("BP-3")["status"], "todo")

    def test_add_after_a_dropped_or_kept_task_refuses_it_and_says_why(self):
        self.start_task("First")  # BP-1
        dep = self.done_dependency()  # BP-2
        self.bp("drop", "BP-1", "--force")
        p = self.bp("add", "Next", "--brief", "x", "--after", f"{dep},BP-1", ok=False)
        self.assertIn("BP-1 was dropped: BP-3 would wait on it forever", p.stderr)
        self.mark(dep, kept={"branch": "x", "remote": None})
        p = self.bp("add", "Next", "--brief", "x", "--after", dep, ok=False)
        self.assertIn("BP-2 was closed with its branch kept, not merged: BP-3 would wait on it forever", p.stderr)
        self.assertEqual(self.bp("add", "Plain", "--brief", "x").stdout.strip(), "BP-3")  # no ID was used up

    def test_add_after_a_mix_of_done_and_open_waits_for_the_open_ones(self):
        tid = self.ready_with_a_commit()  # BP-1, not accepted yet
        dep = self.done_dependency()  # BP-2
        p = self.bp("add", "Both", "--brief", "x", "--after", f"{tid},{dep}")
        self.assertEqual(p.stderr, "")
        self.assertEqual(self.show("BP-3")["status"], "todo")
        self.assertIn("Waits on BP-1.", self.bp("ls").stdout)
        self.merge_on_github(tid)
        self.bp("accept", tid)
        self.assertEqual(self.show("BP-3")["status"], "working")
        self.assertIn("bullpen · BP-3 started (BP-1 was accepted)", self.news_lines())

    def test_after_on_an_accepted_task_starts_it_and_says_so(self):
        self.accepted()  # BP-1
        self.bp("add", "Next", "--brief", "x")  # BP-2: plain, waits for the coordinator
        out = self.bp("after", "BP-2", "BP-1").stdout
        self.assertIn("BP-2 waits on BP-1", out)
        self.assertIn("BP-2 started: BP-1 is accepted already", out)
        self.assertEqual(self.show("BP-2")["status"], "working")

    def test_after_on_a_mix_or_a_dropped_task_starts_nothing(self):
        self.start_task("First")  # BP-1, working
        dep = self.done_dependency()  # BP-2
        self.bp("add", "Next", "--brief", "x")  # BP-3
        self.assertEqual(self.bp("after", "BP-3", f"BP-1,{dep}").stdout.strip(), "BP-3 waits on BP-1, BP-2")
        self.assertEqual(self.show("BP-3")["status"], "todo")
        self.bp("drop", "BP-1", "--force")
        self.assertIn("was dropped: BP-3 would wait on it forever", self.bp("after", "BP-3", "BP-1", ok=False).stderr)
        self.assertIn("Waits on BP-1 (dropped)", self.bp("ls").stdout)  # still, as set before the drop

    def test_a_started_dependent_hears_what_landed(self):
        tid = self.ready_with_a_commit()
        briefs = next((self.tmp / "state" / "repos").iterdir()) / "briefs"
        (briefs / f"{tid}.review-1.findings.md").write_text("Looks fine.\n")
        self.bp("add", "Next", "--brief", "Build on it.", "--after", tid)
        self.merge_on_github(tid)
        self.bp("accept", tid)
        brief = self.full_brief("BP-2")
        self.assertIn("## What this builds on", brief)
        self.assertIn("### BP-1: Fix the thing (accepted, PR #7)", brief)
        self.assertIn("done", brief.split("### BP-1")[1])  # its summary
        self.assertIn(f"Review findings: {briefs / 'BP-1.review-1.findings.md'}", brief)
        self.assertLess(brief.index("Build on it."), brief.index("## What this builds on"))
        self.assertNotIn("## What this builds on", self.full_brief("BP-1"))  # no dependencies, no section

    def test_queued_tasks_wait_at_the_usage_limit(self):
        tid = self.ready_with_a_commit()
        self.bp("add", "Next", "--brief", "x", "--after", tid)
        (self.tmp / "state" / "limit.json").write_text(json.dumps(
            {"at": "2026-01-01T00:00:00+00:00", "resets": "2999-01-01T00:00:00+00:00", "text": "x"}))
        self.merge_on_github(tid)
        self.bp("accept", tid)
        self.assertEqual(self.show("BP-2")["status"], "todo")
        self.assertIn("BP-2 can start (BP-1 was accepted), but the usage limit is reached", self.news_lines()[-1])

    def test_review_frees_a_slot_and_a_task_sent_back_takes_one_again(self):
        self.bp("config", "--max-running", "1")
        self.start_task("First")  # BP-1 works: the one slot is taken
        dep = self.done_dependency()  # BP-2
        self.bp("add", "Next", "--brief", "x", "--after", dep)  # BP-3: queued, nothing frees a slot yet
        self.assertEqual(self.show("BP-3")["status"], "todo")
        # BP-1 goes to review: review doesn't take a slot, so BP-3 starts
        self.commit_and_ready("BP-1")
        self.assertEqual((self.show("BP-1")["status"], self.show("BP-3")["status"]), ("review", "working"))
        self.assertIn("bullpen · BP-3 started (BP-1 went to review, freeing a slot)", self.news_lines())
        self.bp("add", "Later", "--brief", "x", "--after", dep)  # BP-4
        # sent back with findings, BP-1 works again, over the limit: allowed, it's finishing its work
        self.verdict("BP-1", "changes", "Misses the empty case.")
        self.assertEqual(self.show("BP-1")["status"], "working")
        # BP-3 goes to review, but BP-1 still takes the one slot: BP-4 waits
        self.commit_and_ready("BP-3")
        self.assertEqual((self.show("BP-3")["status"], self.show("BP-4")["status"]), ("review", "todo"))
        self.assertFalse(any("BP-4 started" in l for l in self.news_lines()))
        # BP-1 back in review: nothing works, so BP-4 starts
        self.commit_and_ready("BP-1", 2)
        self.assertEqual(self.show("BP-4")["status"], "working")
        self.assertIn("bullpen · BP-4 started (BP-1 went to review, freeing a slot)", self.news_lines())

    def test_the_queue_keeps_to_max_running_among_working_tasks(self):
        self.bp("config", "--max-running", "2")
        self.start_task("First")
        self.bp("add", "Second", "--brief", "x")
        self.bp("start", "BP-2")
        dep = self.done_dependency()  # BP-3
        for title in ("A", "B", "C"):  # BP-4, BP-5, BP-6
            self.bp("add", title, "--brief", "x", "--after", dep)
        self.commit_and_ready("BP-1")  # BP-2 still works: one slot, for BP-4
        status = {t: self.show(t)["status"] for t in ("BP-4", "BP-5", "BP-6")}
        self.assertEqual(status, {"BP-4": "working", "BP-5": "todo", "BP-6": "todo"})

    def test_ready_without_review_and_finish_free_a_slot(self):
        self.bp("config", "--review", "off")
        self.bp("config", "--max-running", "1")
        self.start_task("First")
        dep = self.done_dependency()  # BP-2
        self.bp("add", "Next", "--brief", "x", "--after", dep)  # BP-3
        self.commit_and_ready_no_review("BP-1")
        self.assertEqual(self.show("BP-3")["status"], "working")
        self.assertIn("bullpen · BP-3 started (BP-1 is ready, freeing a slot)", self.news_lines())
        self.bp("add", "Then", "--brief", "x", "--after", dep)  # BP-4
        self.bp("finish", "BP-3", "--summary", "Answered.", cwd=self.show("BP-3")["worktree"])
        self.assertEqual(self.show("BP-4")["status"], "working")
        self.assertIn("bullpen · BP-4 started (BP-3 finished, freeing a slot)", self.news_lines())

    def test_the_queue_starts_after_the_news_of_what_freed_the_slot(self):
        tid = self.ready_with_a_commit()
        self.bp("add", "Next", "--brief", "x", "--after", tid)
        self.merge_on_github(tid)
        self.bp("accept", tid)
        news = self.news_lines()
        accepted = news.index("bullpen · BP-1 accepted (merged PR #7, rebase)")
        self.assertGreater(news.index("bullpen · BP-2 started (BP-1 was accepted)"), accepted)

    def test_a_stop_frees_no_slot(self):
        # a worker waiting on the person comes back to its task: its slot stays taken
        self.bp("config", "--max-running", "1")
        self.start_task("First")
        dep = self.done_dependency()  # BP-2
        self.bp("add", "Next", "--brief", "x", "--after", dep)  # BP-3
        self.ask("BP-1", "Which one?")
        self.assertEqual(self.show("BP-1")["status"], "needs")
        self.assertEqual(self.show("BP-3")["status"], "todo")
