"""The backstop for news no coordinator reads (`_wake_check`), news --pause, and the
waiter a coordinator's Stop hook runs (`news --wake`)."""

import datetime as dt
import fcntl
import json
import os
import re
import signal
import subprocess
import time

from support import setUpModule, tearDownModule, BullpenTest, BULLPEN  # a temp folder for each module

STAMP = re.compile(r"^\S+")


def give_input(p, text):
    """Write text to p's stdin and close it. A waiter with nothing to wait for (not a pane
    of bullpen's) exits without reading its input, as a hook may, so its pipe can be gone
    by then: that is no failure. Its exit code and output say how it went, and the tests
    check those."""
    try:
        p.stdin.write(text)
    except BrokenPipeError:
        pass
    try:
        p.stdin.close()  # flushes: where a gone reader shows
    except BrokenPipeError:
        pass  # closed all the same


class WakeCase(BullpenTest):
    """A task, and news that isn't typed."""
    def setUp(self):
        super().setUp()
        self.tid = self.start_task()
        self.bp("config", "--news", "monitor")  # typed once: the line saying so
        self.told = len(self.news())

    def state(self, name):
        return self.tmp / "state" / name

    def repo_file(self, name):
        return next((self.tmp / "state" / "repos").glob(f"*/{name}"), None)

    def age_news(self, seconds, log=None):
        """Every news line (of the only repo's log, or of this one) was logged this many
        seconds ago (same length: cursors hold)."""
        at = (dt.datetime.now().astimezone() - dt.timedelta(seconds=seconds)).isoformat(timespec="seconds")
        log = log or self.repo_file("news.log")
        log.write_text("".join(l if l.startswith("\t") else STAMP.sub(at, l) for l in
                               log.read_text().splitlines(keepends=True)))

    def age_wait(self, key, seconds):
        """news-c1.wait's stamp under key (or held's) is this many seconds old."""
        f = self.repo_file("news-c1.wait")
        w = json.loads(f.read_text())
        at = (dt.datetime.now().astimezone() - dt.timedelta(seconds=seconds)).isoformat(timespec="seconds")
        if key == "held":
            w["held"]["since"] = at
        else:
            w[key] = at
        f.write_text(json.dumps(w))

    def unread_typed(self):
        return self.news()[self.told:]

    def wait_json(self):
        f = self.repo_file("news-c1.wait")
        return json.loads(f.read_text()) if f else {}

    def set_wait(self, w):
        self.repo_file("news.log").with_name("news-c1.wait").write_text(json.dumps(w))


class WakeTest(WakeCase):

    def test_unread_news_is_typed_once_after_a_minute(self):
        self.ask(self.tid, "Which one?")
        self.assertTrue(self.state("wake-due").exists())
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), [])  # under a minute: a reader may come
        self.assertTrue(self.state("wake-due").exists())
        self.age_news(61)
        self.bp("_wake_check")
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), ["bullpen · BP-1 is at a prompt (question): Which one?"])
        self.assertFalse(self.state("wake-due").exists())
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")  # the cursor moved past it

    def test_bookkeeping_wakes_nobody_and_rides_along_with_the_next_wake(self):
        self.bp("add", "Other", "--brief", "x")
        self.bp("start", "BP-2")
        self.bp("drop", "BP-2")  # "dropped": not worth a wake
        self.assertFalse(self.state("wake-due").exists())
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        self.bp("_wake_check")
        typed = self.unread_typed()
        self.assertEqual(len(typed), 2)
        self.assertIn("BP-2", typed[0])  # dropped
        self.assertIn("Which one?", typed[1])

    def test_a_line_the_backstop_typed_whose_enter_failed_is_entered_not_typed_again(self):
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        (self.fake / "key_fails_blk1").write_text("")
        self.bp("_wake_check")
        line = "bullpen · BP-1 is at a prompt (question): Which one?"
        self.assertEqual(self.unread_typed(), [line])
        self.assertTrue(self.state("outbox").exists())
        (self.fake / "key_fails_blk1").unlink()
        rule = "─" * 10
        (self.fake / "screen").write_text(f"{rule}\n❯ {line}\n{rule}\n  ? for shortcuts\n")
        (self.fake / "on_enter_blk1").write_text("❯ \n")
        self.bp("_wake_check")
        self.bp("_flush")
        self.assertEqual(self.unread_typed(), [line])
        enter_was_pressed = not (self.fake / "on_enter_blk1").exists()
        self.assertTrue(enter_was_pressed)
        self.assertEqual(list((self.tmp / "state").rglob("outbox*.txt")), [])

    def test_a_live_reader_holds_the_backstop(self):
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        with open(self.repo_file("news.log").parent / "news-c1.lock", "a") as f:
            fcntl.flock(f, fcntl.LOCK_EX)  # a `news --follow` runs
            self.bp("_wake_check")
            self.assertEqual(self.unread_typed(), [])
            self.assertTrue(self.state("wake-due").exists())
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 1)

    def test_a_follower_reads_it_and_nothing_is_typed(self):
        p, lines, _ = self.follow()
        self.ask(self.tid, "Which one?")
        self.assertEqual(len(lines(1)), 1)
        self.stop_follower(p)
        self.age_news(61)
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), [])
        self.assertFalse(self.state("wake-due").exists())

    def stop_follower(self, p):
        p.terminate()
        p.wait()

    def test_a_draft_holds_it_and_the_person_hears_once_after_ten_minutes(self):
        (self.fake / "screen").write_text("❯ half a message\n")
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        self.bp("_wake_check")
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), [])
        self.assertNotIn("hasn't seen", self.repo_file("notify.log").read_text())  # not yet
        self.age_wait("held", 601)
        self.bp("_wake_check")
        self.ask(self.tid, "And this?")  # the same batch: no second notification
        self.age_news(61)
        self.bp("_wake_check")
        log = self.repo_file("notify.log").read_text()
        self.assertEqual(log.count("has news it hasn't seen"), 1)
        (self.fake / "screen").write_text("❯ \n")
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 2)

    def test_while_a_chief_runs_held_news_still_pings_from_the_coordinators_pane(self):
        self.bp("chief", "up")
        chief = json.loads(self.state("chief.json").read_text())["block"]
        from_chief = self.terminal(chief)
        from_coordinator = self.terminal("blk1")
        (self.fake / "screen").write_text("❯ half a message\n")
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        self.bp("_wake_check")
        self.age_wait("held", 601)
        self.bp("_wake_check")
        self.assertEqual(from_chief(), "")
        self.assertIn("has news it hasn't seen", from_coordinator())
        log = self.repo_file("notify.log").read_text()
        self.assertIn(" c1 sent to blk1: Your coordinator (c1) has news it hasn't seen", log)

    def test_a_pause_quiets_the_backstop_until_resume(self):
        p = self.bp_in("blk1", "news", "--pause")
        self.assertIn("news for c1 is paused", p.stdout)
        self.assertIn("paused already", self.bp_in("blk1", "news", "--pause").stdout)
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), [])
        self.assertFalse(self.state("wake-due").exists())  # nothing for the watcher to do
        self.assertIn("news for c1 is on again", self.bp_in("blk1", "news", "--resume").stdout)
        self.assertIn("wasn't paused", self.bp_in("blk1", "news", "--resume").stdout)
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), [])  # a minute from the resume for a reader
        self.age_wait("resumed", 61)
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 1)

    def test_up_ends_a_pause_with_one_line(self):
        self.bp_in("blk1", "news", "--pause")
        out = self.bp("up").stdout
        self.assertEqual(out.count("was paused: `up` ended the pause"), 1)
        self.assertNotIn("paused", self.bp("up").stdout)

    def test_pause_refuses_typed_news_and_other_panes(self):
        p = self.bp("news", "--pause", ok=False)  # from "me", not a coordinator
        self.assertIn("isn't one of this repo's coordinators", p.stderr)
        self.bp("config", "--news", "type")
        p = self.bp_in("blk1", "news", "--pause", ok=False)
        self.assertIn("nothing to pause", p.stderr)

    def test_pause_refuses_outside_rex(self):
        self.env.pop("REX_BLOCK")  # a shell outside Rex: whose pane it is can't be told
        for flag in ("--pause", "--resume"):
            p = self.bp("news", flag, ok=False)
            self.assertIn("isn't one of this repo's coordinators", p.stderr)
        self.assertIsNone(self.repo_file("news-c1.wait"))

    def test_a_line_logged_while_the_backstop_looks_keeps_its_mark(self):
        p = subprocess.Popen([str(BULLPEN), "_wake_check"], cwd=self.repo,
                             env={**self.env, "BULLPEN_MARK_WAIT": "1.5"})
        self.addCleanup(p.wait)
        time.sleep(0.6)  # it has looked at every repo: nothing waits
        self.ask(self.tid, "Which one?")
        p.wait()
        self.assertTrue(self.state("wake-due").exists())

    def test_typed_news_that_has_to_wait_while_the_watcher_flushes_keeps_its_mark(self):
        self.bp("config", "--news", "type")
        p = subprocess.Popen([str(BULLPEN), "_flush"], cwd=self.repo, env={**self.env, "BULLPEN_MARK_WAIT": "1.5"})
        self.addCleanup(p.wait)
        time.sleep(0.6)  # its round is done: nothing waited
        (self.fake / "screen").write_text("❯ half a message\n")
        self.ask(self.tid, "Which one?")  # held by the draft
        p.wait()
        self.assertTrue(self.state("outbox").exists())

    def test_typed_news_needs_no_backstop(self):
        self.bp("config", "--news", "type")
        self.ask(self.tid, "Which one?")
        self.assertFalse(self.state("wake-due").exists())


class AcceptCase(WakeCase):
    """Ready tasks to accept, with news by wake."""
    def setUp(self):
        super().setUp()
        self.bp("config", "--review", "off", "--news", "wake")
        self.make_ready(self.tid)
        self.read()

    def make_ready(self, tid):
        self.commit_file(tid, f"{tid}.txt", "done\n")
        self.bp("ready", tid, "--summary", "done")

    def another(self, title="Other"):
        tid = self.bp("add", title, "--brief", "x").stdout.strip()
        self.bp("start", tid)
        return tid

    def read(self):
        """c1 has read all its news, and nothing waits for the backstop."""
        self.bp_in("blk1", "news")
        self.state("wake-due").unlink(missing_ok=True)
        self.told = len(self.news())
        self.logged = len(self.news_log().splitlines())

    def accept(self, tid, block="me"):
        """Accept it from pane block (None: from no pane)."""
        self.merge_on_github(tid)
        env, self.env = self.env, {k: v for k, v in self.env.items() if k != "REX_BLOCK"}
        if block:
            self.env["REX_BLOCK"] = block
        try:
            self.bp("accept", tid)
        finally:
            self.env = env
        self.assertEqual(self.show(tid)["status"], "done")

    def events(self):
        """(whom, event) of each line logged since read()."""
        lines = self.news_log().splitlines()[self.logged:]
        return [re.match(r"\S+ \[(.*?)\] \S+ (\S+):", l).groups() for l in lines if not l.startswith("\t")]

    def woken(self):
        """What the backstop types a minute later."""
        self.age_news(61)
        self.bp("_wake_check")
        return self.unread_typed()


class AcceptTest(AcceptCase):
    def wakes_from(self, block, whom="c1"):
        self.accept(self.tid, block)
        self.assertEqual(self.events(), [(whom, "accepted-elsewhere")])
        self.assertTrue(self.state("wake-due").exists())
        self.assertEqual(self.woken(), ["bullpen · BP-1 accepted (merged PR #7, rebase)"])

    def test_an_accept_from_the_boards_pane_wakes(self):
        self.wakes_from(self.coordinators()[0]["board"]["block"])

    def test_an_accept_from_another_pane_wakes(self):
        self.wakes_from("me")  # the person's shell

    def test_an_accept_from_no_pane_wakes(self):
        self.wakes_from(None)

    def test_an_accept_from_another_coordinators_pane_wakes_the_tasks(self):
        other = self.new_pane()
        self.bp_in(other, "up", "--here")
        self.read()
        self.wakes_from(other)

    def test_an_accept_from_its_coordinators_pane_wakes_nobody_and_rides_along(self):
        tid = self.another()
        self.read()
        self.accept(self.tid, "blk1")
        self.assertEqual(self.events()[-1], ("c1", "accepted"))
        self.assertNotIn(("c1", "accepted-elsewhere"), self.events())
        self.assertFalse(self.state("wake-due").exists())
        self.assertEqual(self.woken(), [])
        self.ask(tid, "Which one?")
        typed = self.woken()
        self.assertIn("bullpen · BP-1 accepted (merged PR #7, rebase)", typed)
        self.assertIn("Which one?", typed[-1])

    def test_a_gone_owners_task_accepted_by_one_of_two_coordinators_is_one_line(self):
        others = [self.new_pane(), self.new_pane()]
        for block in others:
            self.bp_in(block, "up", "--here")
        (self.fake / "alive" / "blk1").unlink()
        self.read()
        self.accept(self.tid, others[0])
        self.assertEqual(self.events(), [("c3", "accepted-elsewhere")])
        line = "BP-1 accepted (merged PR #7, rebase)"
        self.assertEqual(self.bp("news", "--recent").stdout.count(line), 1)
        self.assertNotIn(line, self.bp_in(others[0], "news").stdout)  # it saw the output
        self.assertIn(line, self.bp_in(others[1], "news").stdout)

    def test_the_after_line_is_in_the_same_wake(self):
        other = self.another()
        self.make_ready(other)
        self.read()
        self.accept(self.tid)
        # the line that wakes is logged last: whatever the rebase took, the After line is there
        self.assertEqual(self.events(), [("c1", "rebased"), ("c1", "accepted-elsewhere")])
        self.assertEqual(self.woken(), ["bullpen · After BP-1: BP-2 rebased.",
                                        "bullpen · BP-1 accepted (merged PR #7, rebase)"])

    def test_an_accepted_line_of_an_old_log_wakes_nobody(self):
        log = self.repo_file("news.log")
        with open(log, "a") as f:
            f.write("2026-11-30T14:36:19-08:00 [c1] BP-1 accepted: bullpen · BP-1 accepted (merged PR #7, rebase)\n")
        self.state("wake-due").touch()
        self.assertEqual(self.woken(), [])

    def test_by_monitor_an_own_accept_is_still_not_logged_and_the_order_stays(self):
        other = self.another()
        self.make_ready(other)
        self.bp("config", "--news", "monitor")
        self.read()
        self.accept(self.tid)
        self.assertEqual(self.events(), [("c1", "accepted-elsewhere"), ("c1", "rebased")])
        self.assertTrue(self.state("wake-due").exists())
        self.read()
        self.accept(other, "blk1")
        self.assertEqual(self.events(), [])


class WaiterTest(WakeCase):
    """`news --wake` as a process: what a Stop hook sees of it."""
    def setUp(self):
        super().setUp()
        self.bp("config", "--news", "wake")  # one more typed line: the switch
        self.told = len(self.news())

    def wake(self, block="blk1", event="Stop", *args, transcript="/t/sess-1.jsonl", settle="1"):
        """Start `bullpen news --wake` as the hook of a pane's session would."""
        p = subprocess.Popen([str(BULLPEN), "news", "--wake", "--every", "0.05", *args], cwd=self.repo,
                             env={**self.env, "REX_BLOCK": block, "BULLPEN_SETTLE_WAIT": settle}, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.kill(), p.wait(), p.stdout.close(), p.stderr.close()))
        give_input(p, json.dumps({"session_id": "sess-1", "hook_event_name": event, "transcript_path": transcript}))
        return p

    def parked(self, p):
        """Wait until the waiter p owns c1's wait."""
        end = time.time() + 10
        while time.time() < end:
            f = self.repo_file("news-c1.wait")
            try:
                if f and json.loads(f.read_text()).get("waiter", {}).get("pid") == p.pid:
                    return
            except ValueError:
                pass
            if p.poll() is not None:
                self.fail(f"the waiter ended ({p.returncode}): {p.stderr.read()}")
            time.sleep(0.02)
        self.fail("the waiter never took the wait")

    def test_news_ends_it_with_exit_2_and_the_lines_on_stderr(self):
        p = self.wake()
        self.parked(p)
        self.assertEqual(self.wait_json()["waiter"]["session"], "sess-1")
        # the coordinator's conversation is kept, and stays when the waiter goes
        chat = self.wait_json()["chat"]
        self.assertEqual((chat["session"], chat["transcript"]), ("sess-1", "/t/sess-1.jsonl"))
        self.assertLess(abs((dt.datetime.now().astimezone() - dt.datetime.fromisoformat(chat["at"])).total_seconds()), 60)
        self.bp("add", "Other", "--brief", "x")
        self.bp("start", "BP-2")
        self.bp("drop", "BP-2")  # rides along
        time.sleep(0.3)
        self.assertIsNone(p.poll())  # bookkeeping: still parked
        self.ask(self.tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        lines = p.stderr.read().splitlines()
        self.assertEqual(len(lines), 2, lines)
        self.assertIn("BP-2", lines[0])
        self.assertEqual(lines[1], "bullpen · BP-1 is at a prompt (question): Which one?")
        self.assertEqual(p.stdout.read(), "")
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")  # the cursor is past them
        self.assertNotIn("waiter", self.wait_json())
        self.assertEqual(self.wait_json()["chat"]["session"], "sess-1")
        self.age_news(61)
        self.bp("_wake_check")
        self.assertEqual(self.unread_typed(), [])  # nothing left for the backstop

    def test_two_accepts_close_together_make_one_wake(self):
        self.bp("config", "--review", "off")
        self.bp("add", "Other", "--brief", "x")
        self.bp("start", "BP-2")
        for tid in (self.tid, "BP-2"):
            self.commit_file(tid, f"{tid}.txt", "done\n")
            self.bp("ready", tid, "--summary", "done")
        self.bp_in("blk1", "news")  # it has read all of that
        p = self.wake(settle="4")  # longer than an accept takes here
        self.parked(p)
        for tid in (self.tid, "BP-2"):
            self.merge_on_github(tid)
            self.bp("accept", tid)
        self.assertEqual(p.wait(timeout=30), 2)
        lines = p.stderr.read().splitlines()
        self.assertEqual([l for l in lines if " accepted " in l],
                         ["bullpen · BP-1 accepted (merged PR #7, rebase)",
                          "bullpen · BP-2 accepted (merged PR #7, rebase)"], lines)
        self.assertIn("bullpen · After BP-1: BP-2 rebased.", lines)
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")

    def second_repo(self, news):
        """c1's pane coordinates a second repo too, with news that way: the pane index then
        names that repo alone. Its wait file."""
        shop = self.other_repo("shop")
        block = {"REX_BLOCK": "blk1", "CLAUDE_CODE_SESSION_ID": "sess-0"}
        env, self.env = self.env, {**self.env, **block}
        try:
            self.bp("up", "--here", "--no-board", cwd=shop)
            self.bp("config", "--news", news, cwd=shop)
        finally:
            self.env = env
        entry = json.loads((self.state("blocks") / "blk1.json").read_text())
        self.assertEqual(entry["repo"], str(shop))
        return next((self.tmp / "state" / "repos").glob("*-shop")) / "news-c1.wait"

    def proj_wait(self):
        return self.read_wait(next((self.tmp / "state" / "repos").glob("*-proj")) / "news-c1.wait")

    def read_wait(self, path):
        return json.loads(path.read_text()) if path.exists() else {}

    def test_two_coordinators_in_one_pane_each_keep_its_conversation(self):
        shop = self.second_repo("type")
        p = self.wake()
        end = time.time() + 10
        while "waiter" not in self.proj_wait() and time.time() < end:
            time.sleep(0.02)
        for wait in (self.proj_wait(), self.read_wait(shop)):
            self.assertEqual(wait["chat"]["session"], "sess-1")
        self.assertEqual(self.proj_wait()["waiter"]["pid"], p.pid)  # and the first's news still wakes it
        self.assertNotIn("waiter", self.read_wait(shop))  # typed there
        self.ask(self.tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        self.assertIn("Which one?", p.stderr.read())

    def test_two_coordinators_in_one_pane_are_waited_for_by_one_process(self):
        shop = self.second_repo("wake")
        p = self.wake()
        end = time.time() + 10
        while time.time() < end and not ("waiter" in self.proj_wait() and "waiter" in self.read_wait(shop)):
            time.sleep(0.02)
        self.assertEqual({self.proj_wait()["waiter"]["pid"], self.read_wait(shop)["waiter"]["pid"]}, {p.pid})
        self.ask(self.tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        self.assertNotIn("waiter", self.proj_wait())
        self.assertNotIn("waiter", self.read_wait(shop))  # the turn's end parks the next

    def test_a_second_repo_that_cant_be_written_is_left_out_of_the_wait(self):
        shop = self.second_repo("wake")
        shop.parent.chmod(0o555)
        self.addCleanup(shop.parent.chmod, 0o755)
        p = self.wake()
        end = time.time() + 10
        while "waiter" not in self.proj_wait() and p.poll() is None and time.time() < end:
            time.sleep(0.02)
        self.assertEqual(self.proj_wait()["waiter"]["pid"], p.pid)
        self.ask(self.tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        self.assertIn("Which one?", p.stderr.read())

    def test_a_repo_that_failed_and_couldnt_give_its_wait_up_gets_its_news_typed_later(self):
        self.news_of_a_repo_shut_while_it_waited()

    def test_a_repo_whose_cursor_cant_be_written_gets_its_news_typed_later(self):
        self.news_of_a_repo_shut_while_it_waited(lock=True)

    def news_of_a_repo_shut_while_it_waited(self, lock=False):
        """lock: shop's read lock is there, as once anything has read its news."""
        shop = self.second_repo("wake")
        if lock:
            (shop.parent / "news-c1.lock").touch()
        else:
            (shop.parent / "news-c1.lock").unlink(missing_ok=True)
        log = shop.parent / "news.log"
        (shop.parent / "news-c1.cursor").write_text(str(log.stat().st_size))  # it has read the switch
        p = self.wake()
        end = time.time() + 10
        while time.time() < end and not ("waiter" in self.proj_wait() and "waiter" in self.read_wait(shop)):
            time.sleep(0.02)
        shop.parent.chmod(0o555)
        self.addCleanup(shop.parent.chmod, 0o755)
        at = dt.datetime.now().astimezone().isoformat(timespec="seconds")
        with log.open("a") as f:
            f.write(f"{at} [c1] BP-1 needs-you: bullpen · BP-1 is at a prompt (question): In the shop?\n")
        time.sleep(2)  # its batch settles (1 s here), and it can't hand it over or give its wait up
        self.assertIsNone(p.poll())
        self.assertIn("waiter", self.read_wait(shop))
        shop.parent.chmod(0o755)
        end = time.time() + 10
        while "waiter" in self.read_wait(shop) and time.time() < end:
            time.sleep(0.02)
        self.assertNotIn("waiter", self.read_wait(shop))
        self.assertIsNone(p.poll())  # it waits on for the other
        self.age_news(301, log)
        self.bp("_wake_check")
        self.assertIn("In the shop?", self.typed()[-1][1])
        self.ask(self.tid, "Which one?")
        self.assertEqual(p.wait(timeout=15), 2)
        said = p.stderr.read()
        self.assertIn("Which one?", said)
        self.assertNotIn("In the shop?", said)

    def test_a_guides_section_comes_behind_a_margin(self):
        p = self.wake()
        self.parked(p)
        self.bp("config", "--issues", "on")  # its section quotes a news line
        self.assertEqual(p.wait(timeout=15), 2)
        lines = p.stderr.read().splitlines()
        at = lines.index("│ ## GitHub issues")
        self.assertTrue(lines[at - 1].startswith("bullpen · Your coordinator guide changed"), lines)
        self.assertTrue([l for l in lines if l.startswith("│ bullpen · ")], lines)
        self.assertEqual([l for l in lines[at:] if not (l == "│" or l.startswith("│ "))], [])

    def test_it_exits_at_once_where_there_is_nothing_to_wait_for(self):
        self.assertEqual(self.wake("me").wait(timeout=10), 0)  # not a coordinator's pane
        self.assertEqual(self.wake("blk9").wait(timeout=10), 0)  # not a pane of bullpen's
        self.bp_in("blk1", "news", "--pause")
        self.assertEqual(self.wake().wait(timeout=10), 0)  # paused
        self.bp_in("blk1", "news", "--resume")
        for news in ("type", "monitor"):  # only `wake` has a waiter
            self.bp("config", "--news", news)
            p = self.wake()
            self.assertEqual(p.wait(timeout=10), 0, news)
            self.assertEqual(p.stderr.read(), "")
            self.assertNotIn("waiter", self.wait_json())

    def test_a_signal_ends_it_quietly_and_the_cursor_stays(self):
        for sig in (signal.SIGTERM, signal.SIGHUP, signal.SIGINT):
            p = self.wake()
            self.parked(p)
            self.ask(self.tid, f"Which one ({sig.name})?")
            time.sleep(0.3)  # the batch is settling
            p.send_signal(sig)
            self.assertEqual(p.wait(timeout=10), 0, sig)
            self.assertEqual(p.stderr.read(), "")
            self.assertNotIn("waiter", self.wait_json())
            self.assertIn(sig.name, self.bp_in("blk1", "news").stdout)  # the next reader has it

    def test_the_newest_waiter_wins(self):
        old = self.wake()
        self.parked(old)
        new = self.wake()
        self.assertEqual(old.wait(timeout=10), 0)
        self.assertEqual(old.stderr.read(), "")
        self.parked(new)
        self.ask(self.tid, "Which one?")
        self.assertEqual(new.wait(timeout=15), 2)

    def test_a_pause_ends_a_parked_waiter(self):
        p = self.wake()
        self.parked(p)
        self.bp_in("blk1", "news", "--pause")
        self.assertEqual(p.wait(timeout=10), 0)
        self.assertEqual(list(self.wait_json()), ["chat", "paused"])  # the waiter is gone; its conversation stays

    def test_switching_away_from_wake_ends_a_parked_waiter(self):
        p = self.wake()
        self.parked(p)
        self.bp("config", "--news", "type")
        self.assertEqual(p.wait(timeout=10), 0)
        self.assertEqual(p.stderr.read(), "")
        self.assertNotIn("waiter", self.wait_json())

    def test_follow_leaves_it_to_the_waiter(self):
        p = self.bp_in("blk1", "news", "--follow")
        self.assertEqual(p.stdout, "bullpen · news wakes you by itself now (`bullpen config --news wake`): "
                                   "don't start the monitor again\n")

    def test_the_backstop_leaves_news_to_a_live_waiter(self):
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 1)  # no waiter: typed
        self.set_wait({"woke": {"at": dt.datetime.now().astimezone().isoformat(timespec="seconds")}})
        p = self.wake()  # woke a moment ago: it holds its next wake for a minute
        self.parked(p)
        self.ask(self.tid, "And this?")
        self.age_news(61)
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 1)  # the waiter's to deliver
        self.assertTrue(self.state("wake-due").exists())
        self.assertIsNone(p.poll())
        p.terminate()
        self.assertEqual(p.wait(timeout=10), 0)
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 2)  # the waiter is gone: typed

    def test_a_dead_waiters_entry_doesnt_hold_the_backstop(self):
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        dead = subprocess.Popen(["true"])
        dead.wait()
        until = (dt.datetime.now().astimezone() + dt.timedelta(hours=1)).isoformat(timespec="seconds")
        self.set_wait({"waiter": {"pid": dead.pid, "started": "x", "until": until}})
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 1)

    def test_a_waiter_left_by_a_dead_session_goes_and_takes_no_news(self):
        p = self.wake()
        self.parked(p)
        p.stdout.close()  # the session was killed outright: no signal, only its pipes closing
        p.stderr.close()
        self.assertEqual(p.wait(timeout=10), 0)
        self.assertNotIn("waiter", self.wait_json())
        self.ask(self.tid, "Which one?")
        self.age_news(61)
        self.bp("_wake_check")
        self.assertEqual(len(self.unread_typed()), 1)  # the backstop types it
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")

    def test_wake_goes_alone(self):
        p = self.bp_in("blk1", "news", "--wake", "--follow", ok=False)
        self.assertIn("--wake and --follow don't go together", p.stderr)
        p = self.bp_in("blk1", "news", "--timeout", "5", ok=False)
        self.assertIn("--timeout goes with --wake", p.stderr)

    def test_it_expires_before_its_timeout(self):
        p = self.wake("blk1", "Stop", "--timeout", "60.4")  # a minute before: 0.4 s from now
        self.assertEqual(p.wait(timeout=10), 0)
        self.assertEqual(p.stderr.read(), "")
