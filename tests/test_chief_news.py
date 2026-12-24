"""The chief's news (cli/src/news/chief*.rs): the kind table's chief column, its own
cursors, the digest across repositories, its waiter and the backstop for its pane,
`bullpen chief news`, and the lines for the chief alone."""

import datetime as dt
import json
import os
import re
import subprocess
import time

from support import setUpModule, tearDownModule, BullpenTest, BULLPEN, ROOT, news_kinds  # noqa: F401
from test_wake import give_input, STAMP

COLUMNS = {"wakes", "rides", "never", "rides unless triage"}


def kinds_table():
    return json.loads(subprocess.run([str(BULLPEN), "_news_kinds"], env={**os.environ, "BULLPEN_NO_BUILD": "1"},
                                     text=True, capture_output=True, check=True).stdout)["kinds"]


def kinds_by_column(column="chief"):
    out = {}
    for k in kinds_table():
        out.setdefault(k[column], []).append(k["event"])
    return out


class ChiefColumnTest(BullpenTest):
    def test_each_kind_has_its_chief_column_and_docs_news_lists_them_so(self):
        columns = kinds_by_column()
        self.assertEqual(set(columns), COLUMNS)
        self.assertEqual(sum(len(v) for v in columns.values()), len(news_kinds()["kinds"]))
        for event, column in (("ready", "rides"), ("needs-you", "rides"), ("coordinator-blocked", "rides"),
                              ("chief-answer", "wakes"), ("job-done", "wakes"), ("started", "rides"),
                              ("later", "never"), ("guide", "never"), ("quiet", "rides unless triage")):
            self.assertIn(event, columns[column])
        doc = (ROOT / "docs" / "news.md").read_text()
        for column, events in columns.items():
            line = re.search(rf"^- \*\*{re.escape(column.capitalize())}\*\*: (.*)$", doc, re.M)
            self.assertIsNotNone(line, f"docs/news.md has no line for {column}")
            self.assertEqual(sorted(re.findall(r"`([^`]+)`", line.group(1))), sorted(events), column)

    def test_the_chiefs_own_work_wakes_it_where_other_work_rides_and_docs_news_lists_those(self):
        louder = [k for k in kinds_table() if k["chiefs_work"] != k["chief"]]
        self.assertEqual({(k["chiefs_work"], k["chief"]) for k in louder},
                         {("wakes", "rides"), ("wakes unless triage", "rides unless triage")})
        louder = [k["event"] for k in louder]
        self.assertIn("needs-you", louder)
        self.assertIn("coordinator-blocked", louder)
        self.assertNotIn("ready", louder)
        doc = (ROOT / "docs" / "news.md").read_text()
        line = re.search(r"^- \*\*Wakes about the chief's own work\*\*: (.*)$", doc, re.M)
        self.assertIsNotNone(line, "docs/news.md has no line for what wakes about the chief's own work")
        self.assertEqual(sorted(re.findall(r"`([^`]+)`", line.group(1))), sorted(louder))


class ChiefNewsCase(BullpenTest):
    def state(self):
        return self.tmp / "state"

    def chief(self):
        self.bp("chief", "up")
        return json.loads((self.state() / "chief.json").read_text())["block"]

    def repo_dir(self, name):
        return next((self.state() / "repos").glob(f"*-{name}"))

    def cursors(self):
        path = self.state() / "chief" / "cursors.json"
        return json.loads(path.read_text()) if path.exists() else {}

    def wake(self, block, *args, settle="1", event="Stop"):
        p = subprocess.Popen([str(BULLPEN), "chief", "news", "--wake", "--every", "0.05", *args], cwd=self.tmp,
                             env={**self.env, "REX_BLOCK": block, "BULLPEN_SETTLE_WAIT": settle},
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.kill(), p.wait(), p.stdout.close(), p.stderr.close()))
        give_input(p, json.dumps({"session_id": "sess-9", "hook_event_name": event,
                                  "transcript_path": "/t/sess-9.jsonl"}))
        return p

    def parked(self, p):
        path = self.state() / "chief" / "news.wait"
        end = time.time() + 10
        while time.time() < end:
            try:
                if json.loads(path.read_text()).get("waiter", {}).get("pid") == p.pid:
                    return
            except (OSError, ValueError):
                pass
            if p.poll() is not None:
                self.fail(f"the waiter ended ({p.returncode}): {p.stderr.read()}")
            time.sleep(0.02)
        self.fail("the waiter never took the wait")

    def age_news(self, seconds, log):
        at = (dt.datetime.now().astimezone() - dt.timedelta(seconds=seconds)).isoformat(timespec="seconds")
        log.write_text("".join(l if l.startswith("\t") else STAMP.sub(at, l) for l in
                               log.read_text().splitlines(keepends=True)))

    def typed_to(self, block):
        return [l for b, l in self.typed() if b == block]

    def chiefs_task(self, title="Fix the thing"):
        """A task started on the chief's word, marked as before jobs were kept: `"by": "chief"`,
        no `chief_job`, so a job of its own."""
        tid = self.start_task(title)
        f = self.repo_dir("proj") / "tasks" / f"{tid}.json"
        f.write_text(json.dumps({**json.loads(f.read_text()), "by": "chief"}))
        return tid


class ChiefNewsTest(ChiefNewsCase):
    def test_a_batch_across_two_repositories_is_one_digest_grouped_and_the_coordinators_cursor_stays(self):
        tid = self.chiefs_task()
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        block = self.chief()
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")
        p = self.wake(block)
        self.parked(p)
        other = self.bp("add", "Shop's", "--brief", "x", cwd=shop).stdout.strip()
        self.bp("drop", other, cwd=shop)
        self.bp_in(self.block(tid), "later", "Split the parser")
        time.sleep(1.1)
        self.assertIsNone(p.poll())
        self.ask(tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        lines = p.stderr.read().splitlines()
        self.assertRegex(lines[0], r"^bullpen · news from 2 repositories since \d+:\d\d [AP]M:$")
        self.assertEqual(len(lines), 3, lines)
        self.assertEqual(lines[1], f"│ shop: {other} dropped")
        self.assertEqual(lines[2], f"│ proj: {tid} is at a prompt (question): Which one?")
        self.assertNotIn("Split the parser", "\n".join(lines))
        coordinator = self.bp_in("blk1", "news").stdout
        self.assertIn("Which one?", coordinator)
        self.assertIn("Split the parser", coordinator)
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")
        rec = json.loads((self.state() / "chief.json").read_text())
        self.assertEqual((rec["chat"], rec["transcript"]), ("sess-9", "/t/sess-9.jsonl"))

    def test_lines_that_only_ride_along_wake_nothing_and_wait_for_chief_news(self):
        self.start_task()
        block = self.chief()
        p = self.wake(block, "--timeout", "61.5")
        self.parked(p)
        self.bp("add", "Other", "--brief", "x")
        self.bp("drop", "BP-2")
        self.assertEqual(p.wait(timeout=15), 0)
        self.assertEqual(p.stderr.read(), "")
        out = self.bp_in(block, "chief", "news").stdout.splitlines()
        self.assertEqual(out[1:], ["│ proj: BP-2 dropped"])
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")

    def test_old_news_stays_old_and_only_its_own_pane_reads_it(self):
        self.start_task()
        self.bp("add", "Before", "--brief", "x")
        self.bp("drop", "BP-2")
        block = self.chief()
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")
        self.assertIn("isn't the chief's pane", self.bp_in("blk1", "chief", "news", ok=False).stderr)
        hook = json.loads((self.state() / "chief" / ".claude" / "settings.local.json").read_text())
        self.assertIn("Write", hook["permissions"]["deny"])
        stop = hook["hooks"]["Stop"][0]["hooks"][0]
        self.assertTrue(stop["command"].endswith("chief news --wake"), stop)
        self.assertTrue(stop["asyncRewake"])

    def test_codex_digest_retries_until_the_queue_accepts_it(self):
        tid = self.chiefs_task()
        cmd = self.fake / "codex"
        cmd.write_text("#!/bin/sh\nexit 1\n")
        cmd.chmod(0o755)
        cfg = self.tmp / "xdg/bullpen/config.json"
        cfg.parent.mkdir(parents=True, exist_ok=True)
        cfg.write_text(json.dumps({"chief_cmd": [str(cmd)]}))
        block = self.chief()
        self.env["CODEX_THREAD_ID"] = "chief-thread"
        self.bp_in(block, "_codex_started", "chief")
        self.ask(tid, "Which one?")
        self.bp("_wake_check")
        log = self.tmp / "queued"
        cmd.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" >> "{log}"\n')
        self.bp("_wake_check")
        self.bp("_wake_check")
        self.assertEqual(log.read_text().splitlines()[:4], ["queue", "--thread", "chief-thread", "--message"])
        self.assertEqual(log.read_text().count("Which one?"), 1)
        self.assertEqual(self.typed_to(block), [])
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")

    def test_the_backstop_types_the_digest_into_its_pane_after_a_minute(self):
        tid = self.chiefs_task()
        block = self.chief()
        self.ask(tid, "Which one?")
        self.assertTrue((self.state() / "wake-due").exists())
        self.bp("_wake_check")
        self.assertEqual(self.typed_to(block), [])
        self.age_news(61, self.repo_dir("proj") / "news.log")
        self.bp("_wake_check")
        self.bp("_wake_check")
        typed = self.typed_to(block)
        self.assertEqual(len(typed), 1, typed)
        self.assertTrue(typed[0].startswith("bullpen · news from 1 repository since "), typed)
        self.assertTrue(typed[0].endswith(f"\n│ proj: {tid} is at a prompt (question): Which one?"), typed)
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")

    def test_a_coordinator_blocked_or_gone_is_news_for_the_chief_alone(self):
        other = self.two_coordinators()
        self.bp("_coordinator_blocked", "blk1", "Allow rm?")
        self.assertNotIn("coordinator-blocked", self.news_log())
        block = self.chief()
        self.bp_in("blk1", "news")
        self.bp("_coordinator_blocked", "blk1", "Allow `rm -rf build/`?")
        self.assertIn(" [chief] c1 coordinator-blocked: ", self.news_log())
        (self.fake / "alive" / other).unlink()
        self.env["BULLPEN_GONE_WAIT"] = "0"
        self.bp("_gone", other)
        self.assertEqual([c["id"] for c in self.coordinators()], ["c1"])
        self.assertNotIn("is blocked", self.bp_in("blk1", "news").stdout)
        out = self.bp_in(block, "chief", "news").stdout.splitlines()
        self.assertEqual(out[1], "│ proj: c1 is blocked at a prompt: Allow `rm -rf build/`?")
        self.assertRegex(out[2], r"^│ proj: c2 of proj is gone: its pane closed, so bullpen dropped it\. Tell the "
                                 r"person: `bullpen up` in \S+ starts one again$")

    def test_a_wake_whose_turn_ended_in_an_api_error_is_said_again_once(self):
        tid = self.chiefs_task()
        block = self.chief()
        p = self.wake(block)
        self.parked(p)
        self.ask(tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        line = f"│ proj: {tid} is at a prompt (question): Which one?"
        self.assertIn(line, p.stderr.read().splitlines())
        failed = self.wake(block, "--timeout", "61.5", event="StopFailure")
        self.assertEqual(failed.wait(timeout=15), 2)
        lines = failed.stderr.read().splitlines()
        self.assertEqual(lines[0], "bullpen · your last turn ended in an error, so here is its news again, in case it "
                                   "wasn't acted on:")
        self.assertIn(line, lines)
        well = self.wake(block, "--timeout", "61.5")
        self.assertEqual(well.wait(timeout=15), 0)
        self.assertEqual(well.stderr.read(), "")

    def enter_failed(self):
        """The backstop typed a digest into a new chief's pane, and its Enter failed: the
        chief's block and what was typed."""
        tid = self.chiefs_task()
        block = self.chief()
        self.ask(tid, "Which one?")
        self.age_news(61, self.repo_dir("proj") / "news.log")
        (self.fake / f"key_fails_{block}").write_text("")
        self.bp("_wake_check")
        typed = self.typed_to(block)
        self.assertEqual(len(typed), 1, typed)
        self.assertTrue((self.state() / "wake-due").exists())
        self.assertIn("unentered", json.loads((self.state() / "chief" / "news.wait").read_text()))
        (self.fake / f"key_fails_{block}").unlink()
        return block, typed

    def enter_works_on(self, block, typed):
        rule = "─" * 10
        box = typed[0].splitlines()
        (self.fake / "screen").write_text("\n".join([rule, f"❯ {box[0]}", *(f"  {l}" for l in box[1:]), rule,
                                                     "  ? for shortcuts", ""]))
        (self.fake / f"on_enter_{block}").write_text("❯ \n")

    def test_a_digest_the_backstop_typed_whose_enter_failed_is_entered_not_typed_again(self):
        block, typed = self.enter_failed()
        self.enter_works_on(block, typed)
        self.bp("_wake_check")
        self.assertFalse((self.fake / f"on_enter_{block}").exists())
        self.assertEqual(len(self.typed_to(block)), 1)
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")

    def test_entering_a_kept_digest_never_moves_a_cursor_back_past_what_was_read_since(self):
        block, typed = self.enter_failed()
        self.bp("add", "Later", "--brief", "x")
        self.bp("drop", "BP-2")
        self.assertIn("BP-2 dropped", self.bp_in(block, "chief", "news").stdout)
        self.enter_works_on(block, typed)
        self.bp("_wake_check")
        self.assertFalse((self.fake / f"on_enter_{block}").exists())
        self.assertEqual(self.bp_in(block, "chief", "news").stdout, "")

    def test_a_kept_digest_goes_with_the_chiefs_pane_and_the_next_chief_hears_its_news(self):
        block, _ = self.enter_failed()
        (self.fake / "alive" / block).unlink()
        self.bp("_gone", block)
        self.assertNotIn("unentered", json.loads((self.state() / "chief" / "news.wait").read_text()))
        new = self.chief()
        self.assertNotEqual(new, block)
        self.assertIn("is at a prompt (question): Which one?", self.bp_in(new, "chief", "news").stdout)


class ChiefJobTest(ChiefNewsCase):
    """A job: the tasks one request of the chief's started (cli/src/chief/jobs.rs). Their
    routine news rides along; what needs the person wakes the chief, and so does the job's
    end, once."""

    def chiefs_job(self, *titles):
        self.bp("up")
        self.bp("config", "--review", "off")
        chief = self.chief()
        self.bp_in(chief, "say", "split the parser")
        tids = [self.bp_in("blk1", "add", t, "--brief", "x").stdout.strip() for t in titles]
        for tid in tids:
            self.bp_in("blk1", "start", tid)
        return chief, tids

    def woken(self, chief):
        """A waiter parked now: the digest it wakes the chief with at once, or None."""
        p = self.wake(chief, "--timeout", "61.5")
        code = p.wait(timeout=15)
        said = p.stderr.read()
        self.assertEqual(code, 2 if said else 0, said)
        return said or None

    def test_a_chiefs_tasks_routine_news_rides_and_its_jobs_end_wakes_it_once(self):
        chief, (a, b) = self.chiefs_job("Split the parser", "Test the parser")
        self.assertEqual(self.show(a)["chief_job"], {**self.show(b)["chief_job"], "asked": "split the parser"})
        self.commit_and_ready_no_review(a)
        self.bp("accept", a)
        self.assertIsNone(self.woken(chief))
        self.age_news(61, self.repo_dir("proj") / "news.log")
        self.bp("_wake_check")
        self.assertEqual(self.typed_to(chief), [])
        self.bp("drop", b)
        said = self.woken(chief).splitlines()
        self.assertIn(f"│ proj: {a} started by c1, on the chief's word", said)
        self.assertTrue(said[-3].startswith(f"│ proj: {a} accepted ("), said)
        self.assertEqual(said[-2], f"│ proj: {b} dropped")
        self.assertEqual(said[-1], f'│ proj: The job you gave c1 ("split the parser") is done: {a} accepted, {b} '
                                   "dropped. Report it to the person")
        self.assertEqual(self.news_log().count(" job-done: "), 1)
        self.assertIn(f" [chief] {b} job-done: ", self.news_log())

    def test_one_task_closing_while_another_of_its_job_runs_says_nothing(self):
        chief, (a, b) = self.chiefs_job("Split the parser", "Test the parser")
        self.bp("drop", a)
        self.assertIsNone(self.woken(chief))
        self.assertNotIn("job-done", self.news_log())
        self.assertIn(f"│ proj: {a} dropped", self.bp_in(chief, "chief", "news").stdout)

    def test_what_needs_the_person_about_a_chiefs_task_still_wakes_it(self):
        chief, (a,) = self.chiefs_job("Split the parser")
        self.bp_in(chief, "chief", "news")
        self.ask(a, "Which one?")
        self.assertIn(f"│ proj: {a} is at a prompt (question): Which one?", self.woken(chief))
        self.bp("ask", a, "Which database?")
        self.assertIn(f"{a} needs the person: Which database?", self.woken(chief))
        self.bp("_coordinator_blocked", "blk1", "Allow rm?")
        self.assertIn("│ proj: c1 is blocked at a prompt: Allow rm?", self.woken(chief))

    def test_the_backstop_types_a_chiefs_task_only_for_what_needs_the_person(self):
        chief, (a,) = self.chiefs_job("Split the parser")
        self.commit_and_ready_no_review(a)
        self.age_news(61, self.repo_dir("proj") / "news.log")
        self.bp("_wake_check")
        self.assertEqual(self.typed_to(chief), [])
        self.ask(a, "Which one?")
        self.age_news(61, self.repo_dir("proj") / "news.log")
        self.bp("_wake_check")
        typed = self.typed_to(chief)
        self.assertEqual(len(typed), 1, typed)
        self.assertIn(f"│ proj: {a} is ready: ", typed[0])
        self.assertTrue(typed[0].endswith(f"│ proj: {a} is at a prompt (question): Which one?"), typed)

    def test_a_task_the_chief_didnt_start_never_wakes_it_and_the_persons_accept_wakes_nobody(self):
        self.bp("config", "--review", "off")
        tid = self.start_task()
        chief = self.chief()
        self.assertNotIn("by", self.show(tid))
        self.ask(tid, "Which one?")
        self.bp("ask", tid, "Which database?")
        self.assertIsNone(self.woken(chief))
        self.commit_and_ready_no_review(tid)
        self.assertIsNone(self.woken(chief))
        self.bp_in("blk1", "news")
        self.bp("accept", tid)
        self.assertIsNone(self.woken(chief))
        self.assertNotIn("job-done", self.news_log())
        self.age_news(61, self.repo_dir("proj") / "news.log")
        self.bp("_wake_check")
        self.assertEqual(self.typed_to(chief), [])
        said = self.bp_in(chief, "chief", "news").stdout
        self.assertIn(f"│ proj: {tid} is at a prompt (question): Which one?", said)
        self.assertIn(f"│ proj: {tid} accepted (", said)

    def test_a_task_marked_before_jobs_were_kept_is_a_job_of_its_own(self):
        self.bp("config", "--review", "off")
        tid = self.chiefs_task()
        chief = self.chief()
        self.commit_and_ready_no_review(tid)
        self.assertIsNone(self.woken(chief))
        self.bp("accept", tid)
        said = self.woken(chief).splitlines()
        self.assertEqual(said[-1], f"│ proj: The work on your word is done: {tid} accepted. Report it to the person")

    def test_a_coordinator_blocked_wakes_it_only_while_it_holds_the_chiefs_work(self):
        self.bp("up")
        chief = self.chief()
        self.bp("_coordinator_blocked", "blk1", "Allow rm?")
        self.assertIsNone(self.woken(chief))
        self.bp_in(chief, "chief", "news")
        self.bp_in(chief, "say", "look at the parser")
        self.bp("_coordinator_blocked", "blk1", "Allow mv?")
        self.assertIn("│ proj: c1 is blocked at a prompt: Allow mv?", self.woken(chief))

    def test_a_coordinator_blocked_with_a_task_of_a_job_the_chief_started_itself_wakes_it(self):
        self.bp("up")
        chief = self.chief()
        tid = self.bp_in("blk1", "add", "Split the parser", "--brief", "x").stdout.strip()
        self.bp_in(chief, "start", tid, "--reason", "the person asked for it")
        self.assertEqual(self.show(tid)["chief_job"]["of"], "chief")
        self.bp_in(chief, "chief", "news")
        self.bp("_coordinator_blocked", "blk1", "Allow rm?")
        self.assertIn("│ proj: c1 is blocked at a prompt: Allow rm?", self.woken(chief))
