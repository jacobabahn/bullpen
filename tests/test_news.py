"""News: the log, news --follow, and telling coordinators their guide changed."""

import hashlib
import json
import signal
import shutil
import subprocess
import time
from pathlib import Path

from support import setUpModule, tearDownModule, BULLPEN, BullpenTest  # a temp folder for each module


class NewsTest(BullpenTest):
    def stop(self, p):
        p.terminate()
        p.wait()

    def test_follow_prints_each_new_line_as_it_is_logged(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        p, lines, quiet = self.follow()
        self.assertTrue(quiet())  # nothing logged yet (and no news.log): nothing printed
        self.ask(tid, "first")
        self.assertEqual(lines(1), ["bullpen · BP-1 is at a prompt (question): first"])
        self.ask(tid, "second")
        self.ask(tid, "third")
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines(2)], ["second", "third"])
        self.assertIsNone(p.poll())

    def test_a_restarted_follower_prints_what_it_missed_once(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        p, lines, _ = self.follow()
        self.ask(tid, "one")
        self.assertEqual(len(lines(1)), 1)
        self.stop(p)
        self.ask(tid, "two")  # logged while no follower runs
        self.ask(tid, "three")
        p, lines, quiet = self.follow()
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines(2)], ["two", "three"])
        self.ask(tid, "four")
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines(1)], ["four"])
        self.stop(p)
        p, lines, quiet = self.follow()
        self.assertTrue(quiet())  # nothing new: nothing again

    def test_a_second_follower_waits_and_takes_over(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        first, lines1, _ = self.follow()
        self.ask(tid, "one")
        self.assertEqual(len(lines1(1)), 1)
        second, lines2, quiet2 = self.follow()
        self.ask(tid, "two")
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines1(1)], ["two"])
        self.assertTrue(quiet2())  # not printed twice
        p = self.bp_in("blk1", "news", ok=False)  # a one-off read doesn't wait
        self.assertIn("followed already", p.stderr)
        self.stop(first)
        self.ask(tid, "three")
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines2(1)], ["three"])

    def test_ctrl_c_ends_a_follower_quietly(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        p, lines, _ = self.follow()
        self.ask(tid, "one")
        self.assertEqual(len(lines(1)), 1)
        p.send_signal(signal.SIGINT)
        self.assertEqual(p.wait(10), 0)
        self.assertEqual(p.stderr.read(), b"")

    def test_a_follower_whose_reader_is_gone_leaves_the_line_it_lost(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        p, lines, _ = self.follow()
        self.ask(tid, "one")
        self.assertEqual(len(lines(1)), 1)
        p.stdout.close()  # the monitor is gone
        self.ask(tid, "two")
        self.assertEqual(p.wait(10), 0)
        self.assertEqual(p.stderr.read(), b"")
        p, lines, quiet = self.follow()
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines(1)], ["two"])  # printed to nobody: it comes again
        self.assertTrue(quiet())

    def test_news_prints_the_lines_since_last_time_and_exits(self):
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")  # no news.log yet
        tid = self.start_task()
        self.ask(tid, "one")
        self.ask(tid, "two")
        out = self.bp_in("blk1", "news").stdout.splitlines()
        self.assertEqual(out, ["bullpen · BP-1 is at a prompt (question): one",
                               "bullpen · BP-1 is at a prompt (question): two"])
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")
        self.ask(tid, "three")
        self.assertEqual(self.bp_in("blk1", "news").stdout, "bullpen · BP-1 is at a prompt (question): three\n")

    def test_news_never_replays_what_was_logged_before_it_first_ran(self):
        tid = self.start_task()
        self.ask(tid, "old")  # typed, in the default mode
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")
        self.ask(tid, "older still")
        self.bp_in("blk1", "news")
        self.ask(tid, "typed too")
        self.bp("config", "--news", "monitor")  # switching starts from here
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")
        self.ask(tid, "new")
        self.assertEqual(self.bp_in("blk1", "news").stdout, "bullpen · BP-1 is at a prompt (question): new\n")

    def test_news_recent_prints_the_last_lines_and_moves_no_cursor(self):
        self.assertEqual(self.bp("news", "--recent").stdout, "no news yet\n")
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        self.bp_in("blk1", "news")  # the coordinator's cursor starts here
        p, lines, _ = self.follow()
        for word in ["one", "two", "three"]:
            self.ask(tid, word)
        self.assertEqual(len(lines(3)), 3)
        self.stop(p)
        cursors = {c.name: c.read_text() for c in (self.tmp / "state").rglob("*.cursor")}
        for word in ["four", "five"]:  # logged while no monitor runs
            self.ask(tid, word)
        out = self.bp("news", "--recent").stdout.splitlines()  # from any pane, or none
        self.assertEqual([l.split("  ", 1)[1].lstrip() for l in out[-2:]], ["BP-1 is at a prompt (question): four",
                                                                   "BP-1 is at a prompt (question): five"])
        self.assertRegex(out[-1], r"^\d{1,2}:\d\d [AP]M +BP-1 ")  # today's time first
        self.assertEqual(len(self.bp_in("blk9", "news", "--recent", "2").stdout.splitlines()), 2)
        js = json.loads(self.bp_in("blk1", "news", "--recent", "1", "--json").stdout)
        self.assertEqual([(j["repo"], j["task"], j["event"], j["text"]) for j in js],
                         [(str(self.repo), "BP-1", "needs-you", "BP-1 is at a prompt (question): five")])
        self.assertRegex(js[0]["time"], r"^\d{4}-\d\d-\d\dT")
        self.assertEqual({c.name: c.read_text() for c in (self.tmp / "state").rglob("*.cursor")}, cursors)
        p, lines, quiet = self.follow()  # the coordinator still gets every line after
        self.assertEqual([l.rsplit(" ", 1)[-1] for l in lines(2)], ["four", "five"])
        self.assertTrue(quiet())
        self.assertIn("don't go together", self.bp("news", "--recent", "--follow", ok=False).stderr)
        self.assertIn("go with --recent", self.bp("news", "--json", ok=False).stderr)
        self.assertIn("not a count", self.bp("news", "--recent", "many", ok=False).stderr)

    def test_news_recent_all_repos_puts_every_repo_in_time_order(self):
        here = self.start_task("Here")
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        self.bp("add", "Sell it", "--brief", "x", cwd=shop)
        self.bp("start", "BP-1", cwd=shop)
        theirs = json.loads(self.bp("show", "BP-1", "--json", cwd=shop).stdout)["block"]
        self.ask(here, "early")
        self.bp("_event", theirs, "blocked", "question", "middle", cwd=shop)
        self.ask(here, "late")
        minute = {"early": 1, "middle": 2, "late": 3}
        for log in (self.tmp / "state").rglob("news.log"):  # stamps a minute apart, whatever the clock did
            log.write_text("".join(f"2026-11-15T09:0{minute[l.split()[-1]]}:00-06:00 {l.split(' ', 1)[1]}"
                                   if l.split()[-1] in minute else l
                                   for l in log.read_text().splitlines(keepends=True)))
        out = self.bp("news", "--recent", "--all-repos", cwd=self.tmp).stdout  # works outside a repository
        said = [l for l in out.splitlines() if l.split()[-1] in minute]
        self.assertEqual([l.split("  ", 1)[1].lstrip() for l in said], [
            "proj  BP-1 is at a prompt (question): early",
            "shop  BP-1 is at a prompt (question): middle",
            "proj  BP-1 is at a prompt (question): late"])
        js = json.loads(self.bp("news", "--recent", "2", "--all-repos", "--json").stdout)
        self.assertEqual([(j["repo"], j["text"].split()[-1]) for j in js], [(str(shop), "middle"), (str(self.repo), "late")])

    def test_monitor_mode_types_nothing_and_keeps_no_outbox(self):
        tid = self.start_task()
        p = self.bp("config", "--news", "monitor", "--json")
        self.assertEqual(json.loads(p.stdout)["news"], "monitor")
        self.assertIn("news --follow", p.stderr)
        self.ask(tid, "Which one?")
        self.bp("_event", self.block(tid), "working", "", "")
        self.bp("_event", self.block(tid), "done", "", "")
        self.bp("_flush")
        typed = [l for b, l in self.typed() if b == "blk1"]
        self.assertEqual(len(typed), 1)  # only the line that said news moved to the monitor
        self.assertIn("news now comes by monitor", typed[0])
        state = self.tmp / "state"
        self.assertFalse((state / "outbox").exists())
        self.assertEqual(list(state.rglob("outbox*.txt")), [])
        log = next(state.rglob("news.log")).read_text().splitlines()
        self.assertEqual(len(log), 2)
        self.assertIn("BP-1 needs-you: bullpen · BP-1 is at a prompt (question): Which one?", log[0])

    def test_type_is_the_default_and_can_be_set_back(self):
        tid = self.start_task()
        self.assertEqual(json.loads(self.bp("config", "--json").stdout)["news"], "type")
        self.bp("config", "--news", "monitor")
        self.bp("config", "--news", "type")
        self.ask(tid, "Which one?")
        self.assertEqual([l for b, l in self.typed() if b == "blk1"][1:],
                         ["bullpen · BP-1 is at a prompt (question): Which one?"])

    def test_switching_to_type_ends_a_running_follower_with_one_line(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        p, lines, quiet = self.follow()
        self.ask(tid, "one")
        self.assertEqual(len(lines(1)), 1)
        self.bp("config", "--news", "type")
        self.assertTrue(lines(1)[0].startswith("bullpen · news is typed into your pane now"))
        self.assertEqual(p.wait(timeout=10), 0)
        self.ask(tid, "two")  # typed, and not printed by a follower started again
        self.assertIn("two", self.typed()[-1][1])
        p, lines, quiet = self.follow()
        self.assertEqual(len(lines(1)), 1)  # the same one line, then it's gone
        self.assertEqual(p.wait(timeout=10), 0)
        self.assertEqual(p.stdout.read(), b"")
        self.bp("config", "--news", "monitor")  # switching again starts after "two": it was typed
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")

    def test_switching_to_monitor_tells_a_running_coordinator_by_one_last_typed_line(self):
        tid = self.start_task()
        self.bp("config", "--news", "monitor")
        told = [l for b, l in self.typed() if b == "blk1"]
        self.assertEqual(len(told), 1)
        self.assertTrue(told[0].startswith("bullpen · news now comes by monitor"))
        self.assertIn(f"{BULLPEN} news --follow", told[0])
        self.bp("config", "--news", "monitor")  # no switch: not said again
        self.ask(tid, "one")
        self.assertEqual(len([l for b, l in self.typed() if b == "blk1"]), 1)

    def test_the_switch_line_waits_for_an_empty_input_like_other_typed_news(self):
        self.start_task()
        (self.fake / "screen").write_text("❯ half a message\n")
        self.bp("config", "--news", "monitor")
        self.assertFalse(any(b == "blk1" for b, _ in self.typed()))
        (self.fake / "screen").write_text("❯ \n")
        self.bp("_flush")
        self.assertEqual(len([l for b, l in self.typed() if b == "blk1"]), 1)

    def queue_news(self, *lines, to=()):
        """Typed news that waits in c1's outbox (to: say's --coordinator): a draft held it."""
        (self.fake / "screen").write_text("❯ half a message\n")
        for line in lines:
            self.bp("say", *to, line)
        (self.fake / "screen").write_text("❯ \n")

    def enters(self):
        return sum(a[0] == "send-key" and a[-2:] == ["blk1", "enter"] for a in self.rex_calls())

    def in_box(self, typed):
        (self.fake / "screen").write_text(f"──────────\n❯ {typed}\n──────────\n  ? for shortcuts\n")

    def test_a_line_whose_enter_failed_is_entered_and_never_typed_again(self):
        self.bp("up")
        self.queue_news("Look at this", "And then this")
        (self.fake / "key_fails_blk1").write_text("")
        self.bp("_flush")
        self.assertEqual(self.typed(), [("blk1", "Look at this")])
        watcher_comes_back = (self.tmp / "state" / "outbox").exists()
        self.assertTrue(watcher_comes_back)
        self.in_box("Look at this")
        enters = self.enters()
        self.bp("_flush")
        self.assertEqual((self.typed(), self.enters()), ([("blk1", "Look at this")], enters + 1))
        (self.fake / "key_fails_blk1").unlink()
        (self.fake / "on_enter_blk1").write_text("❯ \n")
        self.bp("_flush")
        self.assertEqual(self.typed(), [("blk1", "Look at this"), ("blk1", "And then this")])
        self.assertEqual(self.enters(), enters + 3)
        self.assertEqual(list((self.tmp / "state").rglob("outbox*.txt")), [])

    def test_a_line_whose_enter_failed_is_left_to_a_box_that_holds_more(self):
        self.bp("up")
        self.queue_news("Look at this", "And then this")
        (self.fake / "key_fails_blk1").write_text("")
        self.bp("_flush")
        (self.fake / "key_fails_blk1").unlink()
        enters = self.enters()
        self.in_box("Look at this and my own words")
        self.bp("_flush")
        self.assertEqual((self.typed(), self.enters()), ([("blk1", "Look at this")], enters))
        self.in_box("")
        self.bp("_flush")
        self.assertEqual(self.typed(), [("blk1", "Look at this"), ("blk1", "And then this")])

    def test_a_line_waiting_on_its_enter_behind_newer_news_is_never_typed(self):
        self.bp("up")
        for box, enter_works in (("Look at this", True), ("", False)):
            (self.fake / "screen_blk1").unlink(missing_ok=True)
            self.queue_news("Newer")
            outbox = next((self.tmp / "state").rglob("outbox-c1.txt"))
            outbox.write_text("Newer\n\x15Look at this\nAnd then this\n")
            self.in_box(box)
            (self.fake / "on_enter_blk1").write_text("❯ \n")
            typed, enters = len(self.typed()), self.enters()
            self.bp("_flush")
            self.assertEqual(self.typed()[typed:], [("blk1", "Newer"), ("blk1", "And then this")], box)
            self.assertEqual(self.enters() - enters, 3 if enter_works else 2, box)
            self.assertFalse(outbox.exists())

    def test_a_line_whose_text_failed_is_put_back_and_typed_later(self):
        self.bp("up")
        self.queue_news("Look at this", "And then this")
        (self.fake / "send_fails_blk1").write_text("")
        self.bp("_flush", ok=False)
        (self.fake / "send_fails_blk1").unlink()
        self.bp("_flush")
        self.assertEqual([t for _, t in self.typed()], ["Look at this", "Look at this", "And then this"])

    def test_a_failed_delivery_leaves_the_watcher_its_mark(self):
        self.bp("up")
        self.queue_news("Look at this")
        (self.fake / "send_fails_blk1").write_text("")
        self.bp("_flush", ok=False)
        self.assertTrue((self.tmp / "state" / "outbox").exists())

    def deliver_partway(self, to=()):
        """A delivery of c1's two lines, held by Rex in the middle of typing the first: the
        delivery's process, and the file whose removal lets it go on."""
        self.queue_news("Look at this", "And then this", to=to)
        (self.fake / "send_waits_blk1").write_text("")
        delivery = subprocess.Popen([str(BULLPEN), "_flush"], cwd=self.repo, env=self.env)
        self.addCleanup(delivery.wait)
        sending = self.fake / "sending_blk1"
        self.addCleanup(sending.unlink, missing_ok=True)
        end = time.time() + 10
        while not sending.exists() and time.time() < end:
            time.sleep(0.02)
        return delivery, sending

    def say_meanwhile(self, *args):
        p = subprocess.Popen([str(BULLPEN), "say", *args], cwd=self.repo, env=self.env,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(p.communicate)
        return p

    def test_lines_put_back_when_their_text_failed_stay_ahead_of_what_came_meanwhile(self):
        self.bp("up")
        delivery, sending = self.deliver_partway()
        outbox = next((self.tmp / "state" / "repos").iterdir()) / "outbox-c1.txt"
        with outbox.open("a") as f:
            f.write("Came meanwhile\n")
        (self.fake / "send_fails_blk1").write_text("")
        sending.unlink()
        self.assertNotEqual(delivery.wait(timeout=30), 0)
        self.assertEqual(outbox.read_text().splitlines(), ["Look at this", "And then this", "Came meanwhile"])

    def stop_partway(self):
        """A delivery of c1's two lines, killed in the middle of typing the first, with a third
        come meanwhile. Its outbox."""
        self.bp("up")
        delivery, sending = self.deliver_partway()
        delivery.kill()
        delivery.wait()
        sending.unlink()
        outbox = next((self.tmp / "state" / "repos").iterdir()) / "outbox-c1.txt"
        with outbox.open("a") as f:
            f.write("Came meanwhile\n")
        return outbox

    def test_a_delivery_stopped_partway_leaves_the_rest_to_the_next_in_order(self):
        outbox = self.stop_partway()
        self.bp("_flush")
        self.assertEqual(self.typed(), [("blk1", "Look at this"), ("blk1", "And then this"), ("blk1", "Came meanwhile")])
        self.assertFalse(outbox.exists())

    def test_the_line_in_hand_at_a_stop_is_entered_when_the_box_holds_just_that(self):
        self.stop_partway()
        self.in_box("Look at this")
        (self.fake / "on_enter_blk1").write_text("❯ \n")
        enters = self.enters()
        self.bp("_flush")
        self.assertEqual([t for _, t in self.typed()], ["Look at this", "And then this", "Came meanwhile"])
        self.assertEqual(self.enters() - enters, 3)

    def test_after_a_stop_nothing_is_typed_into_a_draft(self):
        outbox = self.stop_partway()
        self.in_box("my own words")
        enters = self.enters()
        self.bp("_flush")
        self.assertEqual((self.typed(), self.enters()), ([("blk1", "Look at this")], enters))
        self.assertEqual(outbox.read_text(), "And then this\nCame meanwhile\n")

    def hand_over_partway(self, gone="outbox-c9.txt"):
        """Two lines of a gone coordinator's, in c1's outbox already and not in c2's, whose write
        failed. c2's block, and the outboxes' folder."""
        other = self.two_coordinators()
        d = next((self.tmp / "state" / "repos").iterdir())
        (d / gone).write_text("Look at this\nAnd then this\n")
        theirs = d / "outbox-c2.txt"
        theirs.write_text("Older\n")
        theirs.chmod(0o444)
        before = len(self.typed())
        self.bp("_flush", ok=False)
        self.assertEqual(self.typed()[before:], [])
        for f in (d / gone, d / "outbox-c1.txt"):
            self.assertEqual([l.split("\x17")[-1] for l in f.read_text().splitlines()], ["Look at this", "And then this"])
        theirs.chmod(0o644)
        return other, d

    def typed_to(self, block):
        return [t for b, t in self.typed() if b == block]

    def test_a_gone_coordinators_news_stays_until_every_live_one_has_it(self):
        other, d = self.hand_over_partway()
        self.bp("_flush")
        self.assertEqual(self.typed_to("blk1"), ["Look at this", "And then this"])
        self.assertEqual(self.typed_to(other), ["Older", "Look at this", "And then this"])
        self.assertEqual(list(d.glob("outbox*.txt")), [])

    def test_a_hand_over_done_again_after_more_news_came_tells_each_line_once(self):
        other, d = self.hand_over_partway("outbox.txt")
        with (d / "outbox.txt").open("a") as f:
            f.write("Came meanwhile\n")
        self.bp("_flush")
        self.assertEqual(self.typed_to("blk1"), ["Look at this", "And then this", "Came meanwhile"])
        self.assertEqual(self.typed_to(other), ["Older", "Look at this", "And then this", "Came meanwhile"])

    def half_handed_copy_goes_too(self, gone):
        other, d = self.hand_over_partway(gone)
        (self.fake / "alive" / "blk1").unlink()
        with (d / gone).open("a") as f:
            f.write("Came meanwhile\n")
        self.bp("_flush")
        self.assertEqual(self.typed_to(other), ["Older", "Look at this", "And then this", "Came meanwhile"])
        self.assertEqual(list(d.glob("outbox*.txt")), [])

    def test_a_half_handed_copy_handed_on_first_is_told_once(self):
        self.half_handed_copy_goes_too("outbox-c9.txt")

    def test_a_half_handed_copy_handed_on_last_is_told_once(self):
        self.half_handed_copy_goes_too("outbox-c0.txt")

    def test_a_new_watcher_looks_at_what_the_last_one_left(self):
        self.stop_partway()
        mark = self.tmp / "state" / "outbox"
        self.assertFalse(mark.exists())
        watcher = json.loads((self.tmp / "state" / "watcher.json").read_text())["block"]
        (self.fake / "alive" / watcher).unlink()
        self.bp("up")
        self.assertTrue(mark.exists())

    def test_two_deliveries_at_once_type_each_line_once_and_in_order(self):
        tid = self.start_task()
        before = len(self.typed())
        first, sending = self.deliver_partway()
        self.ask(tid, "Which one?")
        self.bp("_flush")
        self.assertEqual(self.typed()[before:], [("blk1", "Look at this")])
        sending.unlink()
        self.assertEqual(first.wait(timeout=15), 0)
        self.assertTrue((self.tmp / "state" / "outbox").exists())
        self.bp("_flush")
        news = [t for _, t in self.typed()[before:]]
        self.assertEqual(news, ["Look at this", "And then this", "bullpen · BP-1 is at a prompt (question): Which one?"])

    def test_say_during_a_delivery_is_typed_after_it(self):
        self.bp("up")
        before = len(self.typed())
        delivery, sending = self.deliver_partway()
        say = self.say_meanwhile("Me too")
        time.sleep(0.5)
        self.assertEqual(self.typed()[before:], [("blk1", "Look at this")])
        sending.unlink()
        self.assertEqual(delivery.wait(timeout=15), 0)
        out, err = say.communicate(timeout=15)
        self.assertEqual((say.returncode, out, err), (0, "typed to c1 in proj\n", ""))
        news = [t for _, t in self.typed()[before:]]
        self.assertEqual(news, ["Look at this", "And then this", "Me too"])

    def test_say_behind_a_delivery_that_goes_on_is_left_to_the_watcher(self):
        self.bp("up")
        before = len(self.typed())
        delivery, sending = self.deliver_partway()
        out, err = self.say_meanwhile("Me too").communicate(timeout=15)
        self.assertEqual(out, "something is being typed to proj's coordinators: this is typed into c1's pane once that's done\n")
        self.assertEqual(self.typed()[before:], [("blk1", "Look at this")])
        sending.unlink()
        self.assertEqual(delivery.wait(timeout=15), 0)
        self.assertTrue((self.tmp / "state" / "outbox").exists())
        self.bp("_flush")
        news = [t for _, t in self.typed()[before:]]
        self.assertEqual(news, ["Look at this", "And then this", "Me too"])
        self.assertEqual(list((self.tmp / "state").rglob("outbox*.txt")), [])

    def test_say_to_another_coordinator_behind_a_delivery_names_the_pane_its_words_wait_for(self):
        other = self.two_coordinators()
        before = len(self.typed())
        delivery, sending = self.deliver_partway(to=("--coordinator", "c1"))
        out, err = self.say_meanwhile("--coordinator", "c2", "Me too").communicate(timeout=15)
        self.assertEqual(out, "something is being typed to proj's coordinators: this is typed into c2's pane once that's done\n")
        sending.unlink()
        self.assertEqual(delivery.wait(timeout=15), 0)
        self.bp("_flush")
        self.assertEqual(self.typed()[before:], [("blk1", "Look at this"), ("blk1", "And then this"), (other, "Me too")])

    def test_say_now_queued_presses_nothing_while_a_delivery_goes_on(self):
        self.bp("up")
        calls = len(self.rex_calls())
        delivery, sending = self.deliver_partway()
        p = self.bp("say", "--now", "--queued", "Me too", ok=False)
        self.assertEqual(p.returncode, 1)
        self.assertIn("something is being typed to proj's coordinators, so nothing was pressed in c1's pane", p.stderr)
        self.assertEqual([a[0] for a in self.rex_calls()[calls:] if a[0] in ("send", "send-key")], ["send"])
        sending.unlink()
        self.assertEqual(delivery.wait(timeout=15), 0)

    def test_switching_to_monitor_types_nothing_from_the_coordinators_pane_or_without_one(self):
        self.bp("config", "--news", "monitor")  # no coordinator yet
        self.bp("config", "--news", "type")
        self.bp("up", "--here")  # this pane ("me") is the coordinator
        p = self.bp("config", "--news", "monitor")
        self.assertIn("news --follow", p.stderr)
        self.assertEqual(self.typed(), [])
        self.assertEqual(list((self.tmp / "state").rglob("outbox*.txt")), [])
        self.assertIn("News comes by monitor: start it first", self.bp("up", "--here").stdout)

    def test_up_says_one_plain_line_and_verbose_names_the_panes(self):
        self.assertEqual(self.bp("up").stdout,
                         "Coordinator, board and watcher started. Tell the coordinator what you want.\n")
        self.assertEqual(self.bp("up").stdout, "Coordinator already running.\n")
        (self.fake / "alive" / "blk2").unlink()  # the board, quit
        self.assertEqual(self.bp("up").stdout, "Coordinator already running. Board started.\n")
        self.assertEqual(self.bp("up", "--verbose").stdout.splitlines(),
                         ["coordinator already running: c1 (blk1)",
                          "news: typed into the coordinator's pane (`bullpen config --news wake`: a hook in "
                          "Claude Code wakes the coordinator instead, with nothing typed)."])

    def test_errors_say_a_status_in_the_boards_words(self):
        self.bp("up")
        for n in range(1, 5):
            self.bp("add", f"Task {n}", "--brief", "b")
        self.bp("start", "BP-1")

        def set_status(tid, status):
            f = next((self.tmp / "state").rglob(f"tasks/{tid}.json"))
            f.write_text(json.dumps({**json.loads(f.read_text()), "status": status}))
        set_status("BP-2", "stopped")
        set_status("BP-3", "ready")
        self.bp("after", "BP-4", "BP-3")
        said = {args: self.bp(*args.split(), ok=False).stderr.strip() for args in (
            "accept BP-1", "go BP-4", "diff BP-4", "ok BP-1", "ok BP-2", "close BP-3", "start BP-4", "tour BP-2")}
        self.assertEqual(said, {
            "accept BP-1": "bullpen: BP-1 is working, not ready to accept or finished",
            "go BP-4": "bullpen: BP-4 has no pane: it's queued (todo)",
            "diff BP-4": "bullpen: BP-4 is queued (todo), with no worktree, so there's nothing to diff",
            "ok BP-1": "bullpen: BP-1 is working, not waiting on its coordinator",
            "ok BP-2": "bullpen: BP-2 needs you (stopped), not waiting on its coordinator",
            "close BP-3": "bullpen: BP-3 is ready to accept, not finished: `accept BP-3` merges it",
            "start BP-4": "bullpen: BP-4 waits on BP-3 (ready to accept): it starts by itself once they're "
                          "accepted; `start BP-4 --force` starts it now",
            "tour BP-2": "bullpen: BP-2 needs you (stopped): a tour is only for a task that is ready or in "
                         "review, whose code isn't changing"})

    def test_up_says_how_news_arrives(self):
        out = self.bp("up", "--verbose").stdout.splitlines()
        self.assertEqual(out[:3], ["coordinator started: blk1", "board started: blk2", "watcher started: blk3"])
        self.assertTrue(out[-1].startswith("news: typed into the coordinator's pane"))
        self.bp("config", "--news", "monitor")
        for args in (["up"], ["up", "--here"]):
            last = self.bp(*args).stdout.splitlines()[-1]
            self.assertTrue(last.startswith("news: by monitor"))
            self.assertIn(f"{BULLPEN} news --follow", last)

    def test_the_guide_names_the_follow_command_in_full(self):
        self.assertNotIn("news --follow", self.bp("guide").stdout)  # typed news: no monitor to start
        self.bp("config", "--news", "monitor")
        guide = self.bp("guide").stdout
        self.assertIn(f"{BULLPEN} news --follow`", guide)
        self.assertNotIn("{{", guide)
        self.bp("up")
        run = next(a for a in self.rex_calls() if a[0] == "run")
        prompt = run[run.index("--append-system-prompt") + 1]
        self.assertEqual(prompt.strip(), guide.strip())
        self.assertIn("News comes by monitor", run[-1])

    def test_hide_puts_a_worker_away_and_goes_to_the_board(self):
        tid = self.start_task()
        self.bp("go", tid)
        self.assertEqual(self.layer_states(), {"lyr1": "normal"})
        self.bp("hide", "--from", self.block(tid))
        self.assertEqual(self.layer_states(), {"lyr1": "minimized"})
        self.assertEqual(self.focused()[-1], "blk2")  # the board

    def test_hide_finds_a_worker_in_its_own_session_not_its_reviewers(self):
        tid = self.start_task()
        path = next((self.tmp / "state" / "repos").iterdir()) / "tasks" / f"{tid}.json"
        t = json.loads(path.read_text())
        path.write_text(json.dumps({**t, "review": {"session": "elsewhere", "block": "blk9"}}))
        self.bp("go", tid)
        self.bp("hide", "--from", self.block(tid))
        self.assertEqual(self.layer_states(), {"lyr1": "minimized"})

    def test_hide_lets_the_key_through_elsewhere(self):
        self.start_task()
        for pane in ("blk1", "blk2", "someone-elses"):  # coordinator, board, not ours
            p = self.bp("hide", "--from", pane, ok=False)
            self.assertEqual(p.returncode, 3)

    def test_go_focuses_coordinator_and_board(self):
        self.start_task()
        self.bp("go")
        self.bp("go", "--board")
        self.assertEqual(self.focused(), ["blk1", "blk2"])

    def test_workers_start_as_minimized_floating_panes(self):
        tid = self.start_task()
        self.assertEqual([a[0] for a in self.rex_calls()].count("run"), 1)  # only the coordinator
        layer = self.api("session.new_layer")[0]
        self.assertEqual(layer["window_id"], "w1")  # the coordinator's window
        self.assertEqual(self.layer_states(), {"lyr1": "minimized"})

    def test_go_brings_one_worker_up_at_a_time(self):
        self.start_task("First")
        self.bp("add", "Second", "--brief", "x")
        self.bp("start", "BP-2")
        self.bp("go", "BP-1")
        self.assertEqual(self.layer_states(), {"lyr1": "normal", "lyr2": "minimized"})
        self.assertTrue(self.api("session.set_layer_state")[-1].get("focus"))
        self.bp("go", "BP-2")
        self.assertEqual(self.layer_states(), {"lyr1": "minimized", "lyr2": "normal"})
        self.bp("go")  # back to the coordinator: workers go back to capsules
        self.assertEqual(self.layer_states(), {"lyr1": "minimized", "lyr2": "minimized"})
        self.assertEqual(self.focused(), ["blk1"])

    def test_workers_tabs_setting(self):
        self.bp("up")
        self.bp("config", "--workers", "tabs")
        self.bp("add", "T", "--brief", "x")
        self.bp("start", "BP-1")
        run = [a for a in self.rex_calls() if a[0] == "run"][-1]
        self.assertIn("bullpen: BP-1", run)
        self.assertEqual(self.api("session.new_layer"), [])

    def test_up_finds_its_panes_again_after_a_rex_restart(self):
        a = self.start_task("First")
        self.bp("add", "Second", "--brief", "x")
        self.bp("start", "BP-2")
        (self.fake / "alive" / self.block("BP-2")).unlink()  # closed while Rex was down
        self.restart_rex()
        runs = [x for x in self.rex_calls() if x[0] == "run"]
        self.bp("up")
        self.assertEqual([x for x in self.rex_calls() if x[0] == "run"], runs)  # no second coordinator
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["coordinators"][0]["block"], "blk6")
        self.assertEqual(cfg["coordinators"][0]["board"]["block"], "blk7")
        self.assertEqual(self.block(a), "blk8")
        self.assertEqual(self.show("BP-2")["status"], "stopped")
        self.assertEqual(len(self.api("session.new_block")), 2)  # the watcher, again
        self.bp("_event", "blk8", "blocked", "permission", "ok?")  # events reach the task
        self.assertEqual(self.show(a)["status"], "needs")

    def test_a_pane_from_before_the_hide_hint_is_found_again(self):
        tid = self.start_task()
        reg = self.fake / "reg.json"
        R = json.loads(reg.read_text())
        R["blocks"][self.block(tid)]["label"] = "bullpen: BP-1"  # started by an older bullpen
        reg.write_text(json.dumps(R))
        self.restart_rex()
        self.bp("go", tid)
        self.assertEqual(self.block(tid), "blk7")

    def test_worker_panes_in_tabs_have_no_hide_hint(self):
        self.bp("up")
        self.bp("config", "--workers", "tabs")
        self.bp("add", "Fix", "--brief", "x")
        self.bp("start", "BP-1")
        run = [a for a in self.rex_calls() if a[0] == "run"][-1]
        self.assertEqual(run[run.index("--label") + 1], "bullpen: BP-1")  # ctrl+esc only hides floating ones

    def test_up_after_a_restart_that_renamed_the_session(self):
        tid = self.start_task()
        self.restart_rex(new_session=True)
        self.bp("up")
        self.assertEqual([x[0] for x in self.rex_calls()].count("run"), 1)  # no second coordinator
        cfg = json.loads(self.bp("config", "--json").stdout)
        c = cfg["coordinators"][0]
        self.assertEqual((c["block"], c["session"]), ("blk5", "session:2"))
        self.assertEqual(self.show(tid)["block"], "blk7")
        self.assertEqual(self.show(tid)["session"], "session:2")
        self.assertEqual(self.show(tid)["status"], "working")

    def test_go_after_a_restart_that_renamed_the_session(self):
        tid = self.start_task()
        self.restart_rex(new_session=True)
        env = {k: v for k, v in self.env.items() if k != "REX_BLOCK"}  # as a key binding runs it
        p = subprocess.run([str(BULLPEN), "go", tid, "--session", "session:2", "--from", "x"],
                           cwd=self.tmp, env=env, text=True, capture_output=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(self.block(tid), "blk7")

    def test_go_finds_a_pane_again_after_a_rex_restart(self):
        tid = self.start_task()
        self.restart_rex()
        self.bp("go", tid)
        self.assertEqual(self.block(tid), "blk7")

    def test_go_relinks_in_the_session_rex_says_holds_this_pane_else_rex_session(self):
        tid = self.start_task()
        self.restart_rex(new_session=True)
        self.bp("go", tid)
        self.assertEqual(self.block(tid), "blk7")
        self.restart_rex()
        self.rex_lost("me", "session:2")
        self.bp("go", tid)
        self.assertEqual(self.block(tid), "blk10")

    def test_news_is_one_line(self):
        tid = self.start_task()
        self.bp("_event", self.block(tid), "blocked", "question", "Which one?\nA or B")
        line = self.typed()[-1][1]
        self.assertEqual(line, "bullpen · BP-1 is at a prompt (question): Which one? A or B")

    def guide(self):
        return self.bp("guide").stdout[:-1]  # print's own newline

    def give_old_guide(self, block, text, keep=True):
        """The coordinator in pane block was given the guide text (None: from before
        hashes); keep=False: its text wasn't kept."""
        cfg_path = next((self.tmp / "state" / "repos").glob("*/config.json"))
        cfg = json.loads(cfg_path.read_text())
        c = next(c for c in cfg["coordinators"] if c["block"] == block)
        c.pop("guide", None)
        if text is not None:
            c["guide"] = hashlib.sha256(text.encode()).hexdigest()
            if keep:
                (self.tmp / "state" / "guides" / f"{c['guide']}.md").write_text(text)
        cfg_path.write_text(json.dumps(cfg))

    def guide_hashes(self):
        return {c["block"]: c.get("guide") for c in self.coordinators()}

    def guide_news(self, block="blk1"):
        return [l for b, l in self.typed(guide=True) if b == block and "coordinator guide" in l]

    def test_a_short_guide_change_is_told_once_with_its_diff(self):
        self.bp("up")
        now = self.guide()
        # two lines of the guide now in place of one: two changed lines in one section
        old = now.replace("- When there's nothing to add, reply with a single short line or nothing at all.\n"
                          "  Several news lines at once get one reply.", "- Reply to each news line.")
        self.assertNotEqual(old, now)
        self.give_old_guide("blk1", old)
        self.bp("up")
        [msg] = self.guide_news()
        lines = msg.split("\n")
        self.assertEqual(lines[0], "bullpen · Your coordinator guide changed (section: News). "
                                   "Read the change below and follow it from now on:")
        self.assertEqual(lines[1:3], ["│ --- guide (yours)", "│ +++ guide (now)"])
        self.assertIn("│ -- Reply to each news line.", lines)
        self.assertIn("│ +  Several news lines at once get one reply.", lines)
        self.assertEqual([l for l in lines[1:] if not l.startswith("│ ")], [])
        self.assertIn("\t-- Reply to each news line.\n", self.news_log())  # the log keeps the bare diff
        self.assertEqual(self.guide_hashes()["blk1"], hashlib.sha256(now.encode()).hexdigest())
        self.bp("up")
        self.assertEqual(len(self.guide_news()), 1)

    def test_an_unchanged_guide_is_no_news(self):
        tid = self.ready_with_a_commit()
        self.bp("up")
        self.bp("accept", tid)
        self.assertEqual(self.guide_news(), [])
        self.assertNotIn(" guide guide: ", self.news_log())

    def test_a_long_guide_change_names_its_sections_and_points_at_the_guide(self):
        self.bp("up")
        now = self.guide()
        old = now.replace("## Plan\n", "## Plan\n" + "An old rule.\n" * 50)
        old = old.replace("- When there's nothing to add, reply with a single short line or nothing at all.\n"
                          "  Several news lines at once get one reply.", "- Reply to each news line.")
        old = old.replace("When a worker runs `ready`, bullpen publishes its branch", "When a worker is ready")
        self.assertEqual(old.count("When a worker is ready"), 1)
        self.give_old_guide("blk1", old)
        self.bp("up")
        [msg] = self.guide_news()
        self.assertNotIn("\n", msg)
        self.assertRegex(msg, r"^bullpen · Your coordinator guide changed \(sections: Plan, News\), "
                              r"\d+ lines of diff: run `bullpen guide` to read it all, and follow it from now on\.$")

    def test_a_coordinator_from_before_guide_hashes_is_told_once_without_a_diff(self):
        self.bp("up")
        self.give_old_guide("blk1", None)
        self.bp("up")
        self.bp("up")
        self.assertEqual(self.guide_news(), [
            "bullpen · Your coordinator guide may have changed since you were given it: run "
            "`bullpen guide` to read it all, and follow it from now on."])
        self.give_old_guide("blk1", "a guide whose text wasn't kept", keep=False)
        self.bp("up")
        self.assertEqual(len(self.guide_news()), 2)
        self.assertIn("may have changed", self.guide_news()[1])

    def test_a_guide_change_is_told_to_each_running_coordinator_alone(self):
        tid = self.ready_with_a_commit()
        other = self.new_pane()
        self.bp_in(other, "up", "--here")
        third = self.new_pane()
        self.bp_in(third, "up", "--here")
        now = self.guide()
        self.assertEqual(set(self.guide_hashes().values()), {hashlib.sha256(now.encode()).hexdigest()})
        old = now.replace("## News\n", "## News\nOld words.\n")
        self.give_old_guide("blk1", old)
        self.give_old_guide(other, old)
        self.give_old_guide(third, old)
        (self.fake / "alive" / third).unlink()  # its agent is closed: nobody to tell
        before = self.typed(guide=True)
        self.bp("accept", tid)
        told = [(b, l.split("\n")[0]) for b, l in self.typed(guide=True)[len(before):] if "coordinator guide" in l]
        line = "bullpen · Your coordinator guide changed (section: News). Read the change below and follow it from now on:"
        self.assertEqual(sorted(told), sorted([("blk1", line), (other, line)]))
        self.assertEqual(self.guide_hashes()[third], hashlib.sha256(old.encode()).hexdigest())
        self.bp("up")  # drops the closed one; nothing more to tell
        self.assertEqual(len([l for b, l in self.typed(guide=True) if "guide changed (section: News)" in l]), 2)

    def test_a_guide_diff_comes_after_its_line_by_monitor(self):
        self.bp("up")
        self.bp("config", "--news", "monitor")
        self.bp_in("blk1", "news")  # its cursor starts here
        now = self.guide()
        self.give_old_guide("blk1", now.replace("## News\n", "## News\nOld words.\n"))
        self.bp("up")
        out = self.bp_in("blk1", "news").stdout.splitlines()
        self.assertEqual(out[0], "bullpen · Your coordinator guide changed (section: News). "
                                 "Read the change below and follow it from now on:")
        self.assertEqual(out[1:3], ["│ --- guide (yours)", "│ +++ guide (now)"])
        self.assertIn("│ -Old words.", out)
        # a monitor trims its lines and drops blank ones: every line of the diff stays one
        self.assertEqual([l for l in out[1:] if not l.strip().startswith("│")], [])
        self.assertEqual(self.bp_in("blk1", "news").stdout, "")
        self.assertEqual(self.guide_news(), [])  # nothing typed

    def test_go_refuses_a_task_without_a_pane(self):
        self.bp("up")
        tid = self.bp("add", "Later", "--brief", "x").stdout.strip()
        p = self.bp("go", tid, ok=False)
        self.assertIn("no pane", p.stderr)

    def test_go_next_cycles_through_tasks_needing_you(self):
        a = self.start_task("First")
        self.bp("add", "Second", "--brief", "x")
        b = "BP-2"
        self.bp("start", b)
        self.start_task("Third")  # working: never a target
        p = self.bp("go", "--next", "--from", "elsewhere")  # nothing needs you: the board
        self.assertIn("nothing needs you", p.stderr)
        self.assertEqual(self.focused()[-1], "blk2")
        self.bp("_event", self.block(b), "blocked", "permission", "Allow?")
        self.bp("_event", self.block(a), "blocked", "question", "Which?")
        nxt = lambda frm: json.loads(self.bp("go", "--next", "--json", "--from", frm).stdout)["block"]
        first = nxt("elsewhere")
        self.assertEqual(first, self.block(b))  # waiting longest comes first
        self.assertEqual(nxt(first), self.block(a))
        self.assertEqual(nxt(self.block(a)), self.block(b))

    def test_go_next_falls_through_to_a_ready_task_on_the_board(self):
        self.start_task("Working")
        for title in ("Finished", "Ready", "Ready too"):
            self.bp("add", title, "--brief", "x")
        d = next((self.tmp / "state").rglob("config.json")).parent
        for tid, status, since in (("BP-2", "finished", "2026-01-01T00:00:00+00:00"),
                                   ("BP-3", "ready", "2026-01-03T00:00:00+00:00"),
                                   ("BP-4", "ready", "2026-01-02T00:00:00+00:00")):
            f = d / "tasks" / f"{tid}.json"
            f.write_text(json.dumps({**json.loads(f.read_text()), "status": status, "since": since}))
        sel = d / "select" / "c1"
        # nothing needs you: the board, on the ready task that has waited longest
        p = self.bp("go", "--next", "--from", "elsewhere")
        self.assertIn("nothing needs you; BP-4 is ready, on the board", p.stderr)
        self.assertEqual(self.focused()[-1], "blk2")
        self.assertEqual(sel.read_text(), "BP-4\n")
        self.assertEqual(json.loads(self.bp("go", "--next", "--json", "--from", "x").stdout)["block"], "blk2")
        # a finished one once nothing is ready
        for tid in ("BP-3", "BP-4"):
            self.bp("drop", tid)
        p = self.bp("go", "--next", "--from", "elsewhere")
        self.assertIn("BP-2 is finished, on the board", p.stderr)
        self.assertEqual(sel.read_text(), "BP-2\n")
        # a board that was quit starts again, on the task
        (self.fake / "alive" / "blk2").unlink()
        p = self.bp("go", "--next", "--from", "elsewhere")
        self.assertIn("BP-2 is finished, on the board", p.stderr)
        board = self.coordinators()[0]["board"]["block"]
        self.assertNotEqual(board, "blk2")
        self.assertEqual(self.focused()[-1], board)
        self.assertEqual(sel.read_text(), "BP-2\n")
        # what needs you still comes first
        self.bp("_event", self.block("BP-1"), "blocked", "question", "Which?")
        self.assertEqual(json.loads(self.bp("go", "--next", "--json").stdout)["block"], self.block("BP-1"))

    def test_ls_all_repos_lists_each_repo_with_something_open(self):
        self.bp("add", "Here", "--brief", "x")
        shop = self.other_repo("shop")
        self.bp("add", "Sell it", "--brief", "x", cwd=shop)
        self.bp("add", "Ship it", "--brief", "x", cwd=shop)
        quiet = self.other_repo("quiet")
        self.bp("add", "Done already", "--brief", "x", cwd=quiet)
        self.bp("drop", "BP-1", cwd=quiet)  # nothing open: left out
        gone = self.other_repo("gone")
        self.bp("add", "Lost", "--brief", "x", cwd=gone)
        shutil.rmtree(gone)  # its checkout is gone: left out
        out = self.bp("ls", "--all-repos", cwd=self.tmp).stdout  # works outside a repository
        self.assertEqual([l.split()[:2] for l in out.splitlines() if l], [
            ["proj", f"({self.repo})"], ["◌", "BP-1"],
            ["shop", f"({shop})"], ["◌", "BP-1"], ["◌", "BP-2"]])
        self.assertIn("  ◌ BP-2  Ship it  now  Not started. s starts it.", out)
        self.assertNotIn("Done already", out)
        with_closed = self.bp("ls", "--all-repos", "--all").stdout
        self.assertIn("Done already", with_closed)
        self.assertNotIn("Lost", with_closed)
        js = json.loads(self.bp("ls", "--all-repos", "--json").stdout)
        self.assertEqual([(g["repo"], [t["id"] for t in g["tasks"]]) for g in js],
                         [(str(self.repo), ["BP-1"]), (str(shop), ["BP-1", "BP-2"])])
        self.assertEqual(self.bp("ls").stdout.count("BP-"), 1)  # plain ls: this repo's alone
        self.bp("drop", "BP-1")
        self.bp("drop", "BP-1", cwd=shop)
        self.bp("drop", "BP-2", cwd=shop)
        self.assertEqual(self.bp("ls", "--all-repos").stdout, "no open tasks in any repository "
                         "(--all shows finished ones)\n")

    def test_repos_says_each_repos_coordinators_and_counts(self):
        self.start_task("Here")  # proj: c1 (blk1), and a task running
        self.bp("add", "Later", "--brief", "x")
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        self.bp("add", "Sell it", "--brief", "x", cwd=shop)
        self.bp("ask", "BP-1", "Which shop?", cwd=shop)
        quiet = self.other_repo("quiet")
        self.bp("add", "Some day", "--brief", "x", cwd=quiet)  # no bullpen up: no coordinator
        gone = self.other_repo("gone")
        self.bp("add", "Lost", "--brief", "x", cwd=gone)
        shutil.rmtree(gone)  # its checkout is gone: left out
        theirs = json.loads(self.bp("config", "--json", cwd=shop).stdout)["coordinators"][0]["block"]
        (self.fake / "alive" / theirs).unlink()  # shop's coordinator's pane closed
        doing = self.tmp / "state" / "doing" / "blk1.json"  # the watcher's note: proj's c1 is working
        doing.write_text(json.dumps({"state": "working", "text": "Reading the news", "at": time.time()}))
        out = self.bp("repos", cwd=self.tmp).stdout  # works outside a repository
        self.assertEqual(out.splitlines(), [
            "proj   c1 working · 1 running",
            "quiet  no coordinator · 1 open",
            "shop   c1 gone · 1 needs you"])
        js = json.loads(self.bp("repos", "--json").stdout)
        self.assertEqual([r["name"] for r in js["repos"]], ["proj", "quiet", "shop"])
        proj = js["repos"][0]
        self.assertEqual((proj["root"], proj["counts"]), (str(self.repo), {"needs": 0, "ready": 0, "running": 1}))
        c1 = proj["coordinators"][0]
        self.assertEqual((c1["id"], c1["alive"], c1["word"], c1["text"]), ("c1", True, "working", "Reading the news"))
        self.assertEqual([(t["task"]["id"], t["mark"]) for t in proj["tasks"]], [("BP-1", "○"), ("BP-2", "◌")])
        self.assertEqual(proj["tasks"][1]["words"], "Not started. s starts it.")
        self.assertEqual(proj["settings"]["prefix"], "BP")
        self.assertEqual(js["repos"][2]["coordinators"][0]["alive"], False)
        for d in (shop, quiet):
            shutil.rmtree(d)
        shutil.rmtree(self.tmp / "state" / "repos")
        self.assertEqual(self.bp("repos").stdout, "no repositories yet: `bullpen up` in one starts its bullpen\n")

    def test_go_next_all_repos_goes_across_repos(self):
        here = self.start_task("Here")
        shop = self.other_repo("shop")
        self.bp("up", cwd=shop)
        self.bp("add", "Sell it", "--brief", "x", cwd=shop)
        self.bp("start", "BP-1", cwd=shop)
        theirs = json.loads(self.bp("show", "BP-1", "--json", cwd=shop).stdout)["block"]
        p = self.bp("go", "--next", "--all-repos", "--from", "elsewhere")
        self.assertIn("nothing needs you in any repository; showing the board", p.stderr)
        self.bp("_event", self.block(here), "blocked", "question", "Which?")
        self.bp("_event", theirs, "blocked", "question", "Which?", cwd=shop)
        go = lambda frm, *more: json.loads(self.bp("go", "--next", "--json", "--from", frm, *more).stdout)
        first = go("elsewhere", "--all-repos")
        self.assertEqual((first["block"], first["name"]), (self.block(here), here))  # waiting longest
        second = go(first["block"], "--all-repos")
        self.assertEqual((second["block"], second["name"]), (theirs, "shop BP-1"))
        self.assertEqual(go(theirs, "--all-repos")["block"], self.block(here))  # back from the other repo
        self.assertEqual(go(self.block(here))["block"], self.block(here))  # without it: this repo only
        self.bp("go", "--next", "--all-repos", "--from", self.block(here))
        layer = json.loads((self.fake / "reg.json").read_text())["blocks"][theirs]["layer"]
        self.assertEqual(self.api("session.set_layer_state")[-1], {"layer_id": layer, "state": "normal", "focus": True})
        self.assertIn("goes with --next", self.bp("go", "--all-repos", ok=False).stderr)
