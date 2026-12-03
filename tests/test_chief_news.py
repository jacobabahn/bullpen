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

COLUMNS = {"wakes", "rides", "never", "wakes unless triage"}


def kinds_by_column():
    table = json.loads(subprocess.run([str(BULLPEN), "_news_kinds"], env={**os.environ, "BULLPEN_NO_BUILD": "1"},
                                      text=True, capture_output=True,
                                      check=True).stdout)
    out = {}
    for k in table["kinds"]:
        out.setdefault(k["chief"], []).append(k["event"])
    return out


class ChiefColumnTest(BullpenTest):
    def test_each_kind_has_its_chief_column_and_docs_news_lists_them_so(self):
        columns = kinds_by_column()
        self.assertEqual(set(columns), COLUMNS)
        self.assertEqual(sum(len(v) for v in columns.values()), len(news_kinds()["kinds"]))
        for event, column in (("ready", "wakes"), ("needs-you", "wakes"), ("coordinator-blocked", "wakes"),
                              ("coordinator-gone", "wakes"), ("started", "rides"), ("closed", "rides"),
                              ("later", "never"), ("guide", "never"), ("quiet", "wakes unless triage")):
            self.assertIn(event, columns[column])
        doc = (ROOT / "docs" / "news.md").read_text()
        for column, events in columns.items():
            line = re.search(rf"^- \*\*{re.escape(column.capitalize())}\*\*: (.*)$", doc, re.M)
            self.assertIsNotNone(line, f"docs/news.md has no line for {column}")
            self.assertEqual(sorted(re.findall(r"`([^`]+)`", line.group(1))), sorted(events), column)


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


class ChiefNewsTest(ChiefNewsCase):
    def test_a_batch_across_two_repositories_is_one_digest_grouped_and_the_coordinators_cursor_stays(self):
        tid = self.start_task()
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

    def test_the_backstop_types_the_digest_into_its_pane_after_a_minute(self):
        tid = self.start_task()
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
        tid = self.start_task()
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
        tid = self.start_task()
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
