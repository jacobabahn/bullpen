"""The chief hears back from what it starts (cli/src/chief/waits.rs, replies.rs, word.rs): a
coordinator's answer to a `Chief: ` message at its turn's end, a result sent with `say
--chief`, `bullpen chief replies`, and the news of a task started on the chief's word."""

import datetime as dt
import json
import subprocess

from support import setUpModule, tearDownModule, BullpenTest, BULLPEN  # noqa: F401
from test_wake import give_input
from test_chief_news import ChiefNewsCase

REPLY = "Three changes matter:\n" + "\n".join(f"- change {i}" for i in range(1, 11))


def stamp(seconds=0):
    at = dt.datetime.now(dt.timezone.utc) + dt.timedelta(seconds=seconds)
    return at.isoformat(timespec="milliseconds").replace("+00:00", "Z")


def typed(text, seconds=1):
    return {"type": "user", "uuid": f"u{seconds}", "timestamp": stamp(seconds),
            "message": {"role": "user", "content": text}}


def said(text, seconds=2):
    return {"type": "assistant", "uuid": f"a{seconds}", "timestamp": stamp(seconds),
            "message": {"id": f"m{seconds}", "role": "assistant", "content": [{"type": "text", "text": text}]}}


class ChiefAnswersTest(ChiefNewsCase):
    def setUp(self):
        super().setUp()
        self.env["CLAUDE_CONFIG_DIR"] = str(self.tmp / "claude")

    def transcript(self, records, name="coordinator"):
        path = self.tmp / "claude" / "projects" / "-proj" / f"{name}.jsonl"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("".join(json.dumps(r) + "\n" for r in records))
        return path

    def turn_ends(self, block, transcript, last=""):
        """The coordinator's Stop hook, `news --wake`, as Claude Code runs it at a turn's end,
        with its news read first, so the waiter has nothing to wake it for."""
        self.bp_in(block, "news")
        p = subprocess.Popen([str(BULLPEN), "news", "--wake", "--every", "0.05", "--timeout", "61.2"],
                             cwd=self.repo, env={**self.env, "REX_BLOCK": block}, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        self.addCleanup(lambda: (p.kill(), p.wait(), p.stdout.close(), p.stderr.close()))
        give_input(p, json.dumps({"session_id": "sess-c1", "hook_event_name": "Stop",
                                  "transcript_path": str(transcript), "last_assistant_message": last}))
        self.assertEqual(p.wait(timeout=15), 0, p.stderr.read())

    def replies(self):
        out = self.bp("chief", "replies", "--json").stdout
        return [json.loads(l) for l in out.splitlines()]

    def answers(self):
        return [l for l in self.news_log().splitlines() if " chief-answer: " in l]

    def test_the_coordinators_answer_at_its_turns_end_reaches_the_chief_from_its_transcript(self):
        self.bp("up")
        self.bp("config", "--news", "wake")
        chief = self.chief()
        self.bp_in(chief, "say", "review Rex's changelogs\nand say what matters")
        transcript = self.transcript([typed("Chief: review Rex's changelogs"), said("Looking."), said(REPLY, 3)])
        p = self.wake(chief)
        self.parked(p)
        self.turn_ends("blk1", transcript)
        self.assertEqual(p.wait(timeout=15), 2)
        lines = p.stderr.read().splitlines()
        self.assertEqual(lines[1], "│ proj: c1 answered the chief: Three changes matter:")
        self.assertEqual(lines[2:8], [f"│   - change {i}" for i in range(1, 7)])
        self.assertEqual(lines[8], "│   (4 more lines; the whole reply: `bullpen chief replies R1`)")
        (r,) = self.replies()
        self.assertEqual((r["id"], r["repo"], r["coordinator"], r["asked"], r["said"], r["how"]),
                         ("R1", "proj", "c1", ["review Rex's changelogs"], REPLY, "turn"))
        self.assertIn("answering \"review Rex's changelogs\":\n\nThree changes matter:\n- change 1\n",
                      self.bp_in(chief, "chief", "replies", "R1").stdout)
        self.assertNotIn("answered the chief", self.bp_in("blk1", "news").stdout)
        self.turn_ends("blk1", transcript)
        self.assertEqual(len(self.answers()), 1)

    def test_a_long_message_claude_code_took_as_a_paste_is_answered_at_the_turns_end(self):
        self.bp("up")
        self.bp("config", "--news", "wake")
        chief = self.chief()
        words = "take on issues #2, #3, #4 and #5:\n- #2: route the ping\n- #3: the column\n- #4: the replies"
        self.bp_in(chief, "say", words)
        pasted = f'\n\n<pasted_content id="d536">\nChief: {words}\n</pasted_content id="d536">\n'
        self.turn_ends("blk1", self.transcript([typed(pasted), said("Two questions first:\n1. one\n2. two")]))
        self.assertEqual(len(self.answers()), 1, self.news_log())
        (r,) = self.replies()
        self.assertEqual((r["asked"], r["said"]), (["take on issues #2, #3, #4 and #5:"],
                                                   "Two questions first:\n1. one\n2. two"))

    def test_a_turns_end_with_no_chief_message_waiting_logs_nothing(self):
        self.bp("up")
        self.bp("config", "--news", "wake")
        self.chief()
        self.bp("say", "from the person")
        transcript = self.transcript([typed("Chief: an old one", -3600), said("Old answer.", -3599),
                                      typed("from the person"), said("Done.")])
        self.turn_ends("blk1", transcript, last="Done.")
        self.assertEqual(self.answers(), [])
        self.assertEqual(self.replies(), [])

    def test_a_message_still_queued_waits_for_the_turn_that_takes_it_in(self):
        self.bp("up")
        self.bp("config", "--news", "wake")
        chief = self.chief()
        self.bp_in(chief, "say", "look at BP-3")
        before = [typed("fix the flaky test", -5), said("Fixed.", -4)]
        self.turn_ends("blk1", self.transcript(before), last="Fixed.")
        self.assertEqual(self.answers(), [])
        self.turn_ends("blk1", self.transcript([*before, typed("Chief: look at BP-3"), said("BP-3 is fine.")]),
                       last="BP-3 is fine.")
        self.assertEqual(len(self.answers()), 1)
        self.assertTrue(self.answers()[0].endswith(" [chief] c1 chief-answer: bullpen · c1 answered the chief: BP-3 "
                                                   "is fine."), self.answers())

    def test_without_the_hook_the_watcher_seeing_its_pane_go_idle_answers(self):
        self.bp("up")
        chief = self.chief()
        self.bp_in(chief, "say", "look at BP-3")
        chat = self.coordinators()[0]["chat"]
        self.bp("_event", "blk1", "idle")
        self.assertEqual(self.answers(), [])
        self.transcript([typed("Chief: look at BP-3"), said("BP-3 is fine.")], name=chat)
        self.bp("_event", "blk1", "idle")
        self.assertIn("│ proj: c1 answered the chief: BP-3 is fine.", self.bp_in(chief, "chief", "news").stdout)

    def test_say_chief_answers_only_what_the_coordinator_took_in(self):
        self.bp("up")
        chief = self.chief()
        self.bp_in(chief, "say", "first thing")
        self.bp_in(chief, "say", "second thing")
        self.transcript([typed("Chief: first thing"), said("On it.")], name=self.coordinators()[0]["chat"])
        self.bp_in("blk1", "say", "--chief", "The first is done")
        self.assertEqual(self.replies()[0]["asked"], ["first thing"])
        waiting = json.loads(next((self.repo_dir("proj") / "chief-waits").glob("*.json")).read_text())
        self.assertEqual([a["line"] for a in waiting["asked"]], ["second thing"])
        refused = self.bp_in("blk1", "say", "--chief", "--now", "x", ok=False).stderr
        self.assertIn("--now is for a message to a coordinator", refused)

    def test_a_task_pickup_starts_by_itself_is_never_the_chiefs(self):
        self.bp("up")
        self.bp("config", "--pickup", "on")
        chief = self.chief()
        self.bp_in(chief, "say", "how is the backlog?")
        brief = self.tmp / "b.md"
        brief.write_text("Do the thing.\n")
        self.bp_in("blk1", "later", "Tidy", "--brief-file", str(brief))
        t = self.show("BP-1")
        self.assertEqual(t["started_by"], "itself")
        self.assertNotIn("by", t)

    def test_say_chief_sends_a_result_from_a_coordinators_pane_only(self):
        tid = self.start_task()
        chief = self.chief()
        self.bp_in(chief, "say", "run the long job")
        out = self.bp_in("blk1", "say", "--chief", "The job is done:", "all green").stdout
        self.assertEqual(out, "sent to the chief as R1: it hears it as news\n")
        self.assertIn("│ proj: c1 sent the chief: The job is done: all green", self.bp_in(chief, "chief", "news").stdout)
        self.assertEqual(self.replies()[0]["asked"], ["run the long job"])
        self.assertEqual(list((self.repo_dir("proj") / "chief-waits").glob("*.json")), [])
        worker = self.bp_in(self.block(tid), "say", "--chief", "hi", ok=False).stderr
        self.assertIn("only a coordinator of proj sends the chief a result", worker)
        own = self.bp_in(chief, "say", "--chief", "hi", ok=False).stderr
        self.assertIn("this is the chief's own pane", own)
        self.assertEqual(len(self.replies()), 1)

    def test_say_chief_goes_through_only_about_the_chiefs_own_work(self):
        self.bp("up")
        chief = self.chief()
        other = self.bp_in("blk1", "add", "Not the chief's", "--brief", "x").stdout.strip()
        refused = self.bp_in("blk1", "say", "--chief", f"{other} accepted", ok=False).stderr
        self.assertEqual(refused, "bullpen: not sent to the chief: it waits on no answer of c1's, and this names no "
                                  "task of a job it gave; the person sees the rest in bullpen web's Inbox\n")
        self.bp_in(chief, "say", "split the parser")
        tid = self.bp_in("blk1", "add", "Split the parser", "--brief", "x").stdout.strip()
        self.bp_in("blk1", "start", tid)
        self.bp_in("blk1", "say", "--chief", f"Started {tid}")
        self.bp_in("blk1", "say", "--chief", f"{tid} is halfway.")
        self.assertIn("not sent to the chief", self.bp_in("blk1", "say", "--chief", f"{other} too", ok=False).stderr)
        self.bp("drop", tid)
        self.bp_in("blk1", "say", "--chief", f"{tid} was dropped: the person chose another way")
        self.assertEqual([r["said"] for r in self.replies()], [f"Started {tid}", f"{tid} is halfway.",
                                                                f"{tid} was dropped: the person chose another way"])

    def test_a_task_started_on_the_chiefs_word_rides_along_with_its_news(self):
        self.bp("up")
        chief = self.chief()
        other = self.bp_in("blk1", "add", "Not the chief's", "--brief", "x").stdout.strip()
        self.bp_in("blk1", "start", other)
        self.assertNotIn(f"{other} started", self.bp_in(chief, "chief", "news").stdout)
        self.bp_in(chief, "say", "start a task for the parser")
        tid = self.bp_in("blk1", "add", "Split the parser", "--brief", "x").stdout.strip()
        self.assertEqual(self.show(tid)["by"], "chief")
        self.bp_in("blk1", "start", tid)
        p = self.wake(chief, "--timeout", "61.5")
        self.assertEqual(p.wait(timeout=15), 0)
        self.assertIn(f" [chief] {tid} started: ", self.news_log())
        self.assertIn(f"│ proj: {tid} started by c1, on the chief's word", self.bp_in(chief, "chief", "news").stdout)
        self.assertNotIn("by", self.show(other))

    def in_pane(self, block, cwd, *args, ok=True):
        p = subprocess.run([str(BULLPEN), *args], cwd=cwd, env={**self.env, "REX_BLOCK": block},
                           text=True, capture_output=True)
        self.assertEqual(p.returncode == 0, ok, p.stderr)
        return p

    def coordinating_two(self):
        """blk1 is c1 of proj (`up`) and, by `up --here` from shop's folder, c1 of shop too."""
        self.bp("up")
        shop = self.other_repo("shop")
        self.in_pane("blk1", shop, "up", "--here")
        return shop

    def test_say_chief_from_a_pane_coordinating_two_repos_names_the_one_whose_folder_it_runs_in(self):
        shop = self.coordinating_two()
        chief = self.chief()
        self.bp_in(chief, "say", "--repo", str(self.repo), "how is proj?")
        self.bp_in(chief, "say", "--repo", str(shop), "how is the shop?")
        self.in_pane("blk1", self.repo, "say", "--chief", "About proj")
        (shop / "sub").mkdir()
        self.in_pane("blk1", shop / "sub", "say", "--chief", "About shop")
        self.assertEqual([(r["repo"], r["said"]) for r in self.replies()],
                         [("proj", "About proj"), ("shop", "About shop")])
        news = self.bp_in(chief, "chief", "news").stdout
        self.assertIn("│ proj: c1 sent the chief: About proj", news)
        self.assertIn("│ shop: c1 sent the chief: About shop", news)
        refused = self.in_pane("blk1", self.tmp, "say", "--chief", "About what?", ok=False).stderr
        self.assertIn("this pane coordinates 2 repositories (proj, shop), and this folder is in none of them: give "
                      f"the one you mean, --repo {self.repo} or --repo {shop}", refused)
        self.bp_in(chief, "say", "--repo", str(shop), "and now?")
        self.in_pane("blk1", self.tmp, "say", "--chief", "--repo", str(shop), "Named")
        self.assertEqual(self.replies()[-1]["repo"], "shop")
        self.assertEqual(len(self.replies()), 3)

    def test_a_key_binding_in_a_pane_coordinating_two_runs_outside_both_and_takes_the_last_up_here(self):
        self.coordinating_two()
        go = lambda *a: json.loads(self.bp("go", "--json", "--from", "blk1", *a, cwd=self.tmp).stdout)
        self.assertEqual(go()["block"], "blk1")
        self.assertEqual(go("--board")["name"], "board")
        self.assertIn("block", go("--next"))
        refused = self.in_pane("blk1", self.tmp, "go", "--json", ok=False).stderr
        self.assertIn("this pane coordinates 2 repositories (proj, shop)", refused)

    def test_a_pane_coordinating_one_repo_still_says_from_any_folder(self):
        self.bp("up")
        self.bp_in(self.chief(), "say", "how is it going?")
        self.in_pane("blk1", self.tmp, "say", "--chief", "From outside")
        self.assertEqual(self.replies()[0]["repo"], "proj")

    def test_the_watcher_seeing_a_pane_coordinating_two_go_idle_answers_the_chief_in_each(self):
        shop = self.coordinating_two()
        chief = self.chief()
        self.bp_in(chief, "say", "--repo", str(self.repo), "look at BP-3")
        self.bp_in(chief, "say", "--repo", str(shop), "look at the shop")
        chat = self.coordinators()[0]["chat"]
        shop_cfg = self.repo_dir("shop") / "config.json"
        cfg = json.loads(shop_cfg.read_text())
        cfg["coordinators"][0]["chat"] = chat
        shop_cfg.write_text(json.dumps(cfg))
        self.transcript([typed("Chief: look at BP-3"), typed("Chief: look at the shop", 2), said("Both fine.", 3)],
                        name=chat)
        self.bp("_event", "blk1", "idle")
        self.assertEqual(sorted((r["repo"], r["asked"]) for r in self.replies()),
                         [("proj", ["look at BP-3"]), ("shop", ["look at the shop"])])


def agy_typed(step, text, seconds=1):
    return {"step_index": step, "source": "USER_EXPLICIT", "type": "USER_INPUT", "created_at": stamp(seconds),
            "content": f"<USER_REQUEST>\n{text}\n</USER_REQUEST>\n<ADDITIONAL_METADATA>x</ADDITIONAL_METADATA>"}


def agy_said(step, text, seconds=2):
    return {"step_index": step, "source": "MODEL", "type": "PLANNER_RESPONSE", "created_at": stamp(seconds),
            "content": text, "tool_calls": []}


class AgyChiefAnswersTest(ChiefNewsCase):
    """An Antigravity coordinator's answer comes back as Claude Code's does, from its
    conversation in Antigravity's brain folder."""

    def setUp(self):
        super().setUp()
        self.set_commands(coordinator_cmd=["agy", "--dangerously-skip-permissions"])

    def up(self, *args):
        self.bp("up", *args)
        run = [a for a in self.rex_calls() if a[0] == "run"][-1]
        argv = run[run.index("--") + 1:]
        return argv[argv.index("--prompt-interactive") + 1]

    def conversation(self, cid, records):
        logs = self.tmp / "antigravity" / "brain" / cid / ".system_generated" / "logs"
        logs.mkdir(parents=True, exist_ok=True)
        path = logs / "transcript_full.jsonl"
        path.write_text("".join(json.dumps(r) + "\n" for r in records))
        return path

    def stop(self, conversation, transcript):
        given = {"conversationId": conversation, "transcriptPath": str(transcript), "hookEventName": "Stop",
                 "terminationReason": "NO_TOOL_CALL", "fullyIdle": True, "continuationActive": False}
        subprocess.run([str(BULLPEN), "_agy_stop"], cwd=self.repo, env={**self.env, "REX_BLOCK": "blk1"},
                       input=json.dumps(given), text=True, capture_output=True, check=True)

    def replies(self):
        out = self.bp("chief", "replies", "--json").stdout
        return [json.loads(l) for l in out.splitlines()]

    def test_its_stop_hook_sends_the_chief_its_answer_once_and_say_chief_sends_only_a_later_result(self):
        opening = self.up()
        self.bp("config", "--news", "wake")
        chief = self.chief()
        self.bp_in(chief, "say", "review Rex's changelogs\nand say what matters")
        transcript = self.conversation("c0ffee-1", [
            agy_typed(0, opening, -60), agy_typed(1, "Chief: review Rex's changelogs\nand say what matters"),
            agy_said(2, "Looking."), agy_said(3, REPLY, 3)])
        self.stop("c0ffee-1", transcript)
        news = self.bp_in(chief, "chief", "news").stdout
        self.assertIn("│ proj: c1 answered the chief: Three changes matter:", news)
        self.assertIn("│   - change 1", news)
        (r,) = self.replies()
        self.assertEqual((r["coordinator"], r["asked"], r["said"], r["how"]),
                         ("c1", ["review Rex's changelogs"], REPLY, "turn"))
        self.stop("c0ffee-1", transcript)
        self.bp("_event", "blk1", "idle")
        self.assertEqual(len(self.replies()), 1)
        self.assertIn("not sent to the chief: it waits on no answer of c1's",
                      self.bp_in("blk1", "say", "--chief", "The job is done", ok=False).stderr)
        self.bp_in(chief, "say", "then run the long job")
        self.bp_in("blk1", "say", "--chief", "The job is done")
        self.assertEqual([(r["how"], r["asked"]) for r in self.replies()], [("turn", ["review Rex's changelogs"]),
                                                                             ("sent", [])])

    def test_without_its_hook_the_watcher_seeing_it_idle_answers_from_the_conversation_its_words_open(self):
        opening = self.up()
        chief = self.chief()
        self.bp_in(chief, "say", "look at BP-3")
        self.bp("_event", "blk1", "idle")
        self.assertEqual(self.replies(), [])
        self.conversation("someone-elses", [agy_typed(0, "You are the bullpen coordinator for /elsewhere."),
                                            agy_typed(1, "Chief: look at BP-3"), agy_said(2, "Not mine.")])
        self.conversation("c0ffee-2", [agy_typed(0, opening, -60), agy_typed(1, "Chief: look at BP-3"),
                                       agy_said(2, "BP-3 is fine.")])
        self.bp("_event", "blk1", "idle")
        self.assertIn("│ proj: c1 answered the chief: BP-3 is fine.", self.bp_in(chief, "chief", "news").stdout)
