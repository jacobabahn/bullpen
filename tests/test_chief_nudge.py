"""A coordinator gone quiet on the chief (cli/src/chief/nudge.rs): a `Chief: ` message still
unanswered ten minutes on, its coordinator quiet as long, gets one reminder typed into the
coordinator's pane, and the chief hears of it. The watcher's `check --fix --all-repos` looks."""

import datetime as dt
import json
import os
import time

from support import setUpModule, tearDownModule  # noqa: F401
from test_chief_news import ChiefNewsCase

REMINDED = "still waits for your answer"


def ago(minutes):
    return (dt.datetime.now().astimezone() - dt.timedelta(minutes=minutes)).isoformat()


class ChiefNudgeTest(ChiefNewsCase):
    def waits(self):
        return next((self.repo_dir("proj") / "chief-waits").glob("*.json"))

    def sent_ago(self, minutes):
        path = self.waits()
        w = json.loads(path.read_text())
        path.write_text(json.dumps({"asked": [{**a, "at": ago(minutes)} for a in w["asked"]]}))

    def look(self):
        p = self.bp("check", "--fix", "--all-repos", ok=False)
        self.assertIn(p.returncode, (0, 1), p.stderr)

    def reminders(self):
        return [l for l in self.typed_to("blk1") if REMINDED in l]

    def nudges(self):
        return [l for l in self.news_log().splitlines() if " chief-nudge: " in l]

    def asked(self):
        chief = self.chief()
        self.bp_in(chief, "say", "look at BP-3")
        return chief

    def test_a_quiet_coordinator_is_reminded_once_and_the_chief_hears_it(self):
        self.bp("up")
        chief = self.asked()
        self.sent_ago(11)
        self.agent("blk1", "idle", ago=660)
        self.look()
        (r,) = self.reminders()
        self.assertTrue(r.startswith("bullpen · The chief's message \"look at BP-3\" still waits for your answer"), r)
        self.assertIn("`bullpen say --chief \"...\"`", r)
        self.assertIn("│ proj: c1 has been quiet for 10 minutes without answering your message \"look at BP-3\": "
                      "bullpen reminded it, once, to answer with `say --chief`", self.bp_in(chief, "chief", "news").stdout)
        self.look()
        self.assertEqual((len(self.reminders()), len(self.nudges())), (1, 1))
        self.assertEqual(json.loads(self.waits().read_text())["asked"][0]["nudged"], True)
        self.bp_in("blk1", "say", "--chief", "BP-3 is fine")
        self.assertFalse((self.repo_dir("proj") / "chief-waits" / "c1.json").exists())

    def test_nothing_is_nudged_before_ten_minutes_or_while_it_works(self):
        self.bp("up")
        self.asked()
        self.agent("blk1", "idle", ago=660)
        self.look()
        self.sent_ago(11)
        self.agent("blk1", "idle", ago=300)
        self.look()
        self.agent("blk1", "working", ago=660)
        self.look()
        self.assertEqual((self.reminders(), self.nudges()), ([], []))

    def test_an_antigravity_coordinator_that_works_is_quiet_only_after_a_turn_end_and_a_still_conversation(self):
        self.set_commands(coordinator_cmd=["agy", "--dangerously-skip-permissions"])
        self.bp("up")
        self.asked()
        self.sent_ago(12)
        (self.fake / "status_blk1.json").write_text(json.dumps({"state": "working", "app": "agy"}))
        self.look()
        wait = self.repo_dir("proj") / "news-c1.wait"
        was = json.loads(wait.read_text()) if wait.exists() else {}

        def turn_ended(minutes):
            wait.write_text(json.dumps({**was, "chat": {"session": "c0ffee", "at": ago(minutes)}}))

        turn_ended(13)
        self.look()
        self.assertEqual(self.reminders(), [], "its last turn ended before the message: the turn it started runs")
        logs = self.tmp / "antigravity" / "brain" / "c0ffee" / ".system_generated" / "logs"
        logs.mkdir(parents=True)
        conversation = logs / "transcript_full.jsonl"
        conversation.write_text("{}\n")
        turn_ended(11)
        written_lately = time.time() - 120
        os.utime(conversation, (written_lately, written_lately))
        self.look()
        self.assertEqual((self.reminders(), self.nudges()), ([], []))
        still = time.time() - 660
        os.utime(conversation, (still, still))
        self.look()
        self.assertEqual((len(self.reminders()), len(self.nudges())), (1, 1))
