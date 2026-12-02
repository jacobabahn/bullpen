"""bullpen web sends a message at most once, however often its POST comes: the ID each has
(`send`), what the server keeps of it, and web.log's line for each POST."""

import json
import socket
import threading
import time
import uuid

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web import POST, SENT
from test_web_act import ActCase

IDLE = "● Done.\n\n❯ \n"


class SendsTest(ActCase):
    def setUp(self):
        super().setUp()
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        (self.fake / f"screen_{self.blk}").write_text(IDLE)

    def tell(self, text, send, agent=None, action="tell", **more):
        return self.post(f"/api/act/proj/{agent or self.tid}/{action}", {"text": text, "send": send, **more})

    def times(self, text):
        return sum(t == text for _, t in self.typed())

    def log_words(self):
        return [line.split(" ", 1)[1] for line in self.log().splitlines()]

    def restart(self, p):
        self.stop(p)
        return self.serve()[0]

    def test_the_same_id_is_typed_once_and_answered_the_same_after_a_restart_too(self):
        p, _ = self.serve()
        send = str(uuid.uuid4())
        want = (200, {"ok": True, "said": f"sent to {self.tid}", "error": ""})
        self.assertEqual(self.tell("plum pudding", send), want)
        self.assertEqual(self.tell("plum pudding", send), want)
        self.restart(p)
        self.assertEqual(self.tell("plum pudding", send), want)
        self.assertEqual(self.times("plum pudding"), 1)
        told = f"tell proj/{self.tid} {send[:8]}: "
        self.assertEqual(self.log_words(), [told + "sent", told + "again", told + "again"])
        self.assertNotIn("plum", self.log() + (self.state / "web-sends.jsonl").read_text())
        # the same words with another ID are another message
        self.assertTrue(self.tell("plum pudding", str(uuid.uuid4()))[1]["ok"])
        self.assertEqual(self.times("plum pudding"), 2)

    def test_a_coordinators_is_typed_once_too(self):
        self.serve()
        send = str(uuid.uuid4())
        for _ in range(2):
            self.assertEqual(self.tell("hello", send, "c1")[1]["said"], "typed to c1 in proj")
        self.assertEqual(self.times("hello"), 1)

    def test_one_that_comes_again_while_it_runs_is_waited_for(self):
        self.serve()
        send, answers = str(uuid.uuid4()), []
        threads = [threading.Thread(target=lambda: answers.append(self.tell("at once", send))) for _ in range(5)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        self.assertEqual(answers, [(200, {"ok": True, "said": f"sent to {self.tid}", "error": ""})] * 5)
        self.assertEqual(self.times("at once"), 1)

    def test_one_whose_connection_is_lost_is_sent_and_answered_when_it_comes_again(self):
        self.serve()
        send = str(uuid.uuid4())
        body = json.dumps({"text": "lost", "send": send}).encode()
        lines = [f"POST /api/act/proj/{self.tid}/tell HTTP/1.1",
                 *(f"{k}: {v}" for k, v in {**SENT, **POST, "Content-Length": len(body)}.items()), "", ""]
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.connect(str(self.sock))
            s.sendall("\r\n".join(lines).encode() + body)
            file, deadline = self.state / "web-sends.jsonl", time.monotonic() + 5
            while not (file.exists() and send in file.read_text()) and time.monotonic() < deadline:
                time.sleep(0.005)
        self.assertEqual(self.tell("lost", send)[1]["said"], f"sent to {self.tid}")
        self.assertEqual(self.times("lost"), 1)
        self.assertEqual([w.rsplit(" ", 1)[1] for w in self.log_words() if send[:8] in w].count("sent"), 1)

    def test_an_id_is_one_agents_and_one_texts(self):
        self.serve()
        send = str(uuid.uuid4())
        self.tell("mine", send)
        for other in (self.tell("not mine", send), self.tell("mine", send, "c1"), self.tell("mine", send, action="reply")):
            self.assertEqual(other, (409, {"ok": False, "error": "its ID is another message's: nothing was sent"}))
        self.assertEqual((self.times("mine"), self.times("not mine")), (1, 0))
        self.assertEqual(self.tell("mine", "short")[0], 400)

    def test_one_refused_stays_refused_and_another_id_sends_it(self):
        (self.fake / f"screen_{self.blk}").write_text(self.PERMISSION)
        p, _ = self.serve()
        send = str(uuid.uuid4())
        first = self.tell("later", send)
        self.assertIn("is at a prompt", first[1]["error"])
        self.assertNotIn("unknown", first[1])
        (self.fake / f"screen_{self.blk}").write_text(IDLE)
        self.assertEqual(self.tell("later", send), first)
        self.restart(p)
        self.assertEqual(self.tell("later", send), first)
        self.assertEqual(self.times("later"), 0)
        self.assertTrue(self.tell("later", str(uuid.uuid4()))[1]["ok"])

    def test_one_that_failed_once_it_was_typed_isnt_known_and_isnt_typed_again(self):
        self.serve()
        for agent, blk in ((self.tid, self.blk), ("c1", "blk1")):
            (self.fake / f"key_fails_{blk}").write_text("")
            send = str(uuid.uuid4())
            first = self.tell(f"half to {agent}", send, agent)
            self.assertEqual((first[0], first[1]["ok"], first[1]["unknown"]), (200, False, True))
            self.assertIn("couldn't press a key", first[1]["error"])
            self.assertEqual(self.tell(f"half to {agent}", send, agent), first)
            self.assertEqual(self.times(f"half to {agent}"), 1)
        self.assertIn("unknown", self.log())

    def test_a_send_that_fails_keeps_and_says_none_of_its_words(self):
        self.bp("ask", self.tid, "Which?")
        self.serve()
        for blk in (self.blk, "blk1"):
            (self.fake / f"send_fails_{blk}").write_text("")
        for agent, action in ((self.tid, "tell"), ("c1", "tell"), (self.tid, "reply")):
            out = self.tell("SECRETWORDS here", str(uuid.uuid4()), agent, action)[1]
            self.assertEqual((out["ok"], out.get("unknown")), (False, True), (agent, action, out))
            self.assertIn("couldn't send to the block", out["error"])
            self.assertNotIn("SECRETWORDS", out["error"])
        self.assertNotIn("SECRETWORDS", self.log() + (self.state / "web-sends.jsonl").read_text())

    def test_a_message_that_starts_with_a_dash_is_typed(self):
        self.bp("ask", self.tid, "Which?")
        self.serve()
        for agent, action in ((self.tid, "reply"), (self.tid, "tell"), ("c1", "tell")):
            out = self.tell("- a point", str(uuid.uuid4()), agent, action)[1]
            self.assertTrue(out["ok"], (agent, action, out))
        typed = [t for _, t in self.typed()]
        self.assertEqual([t for t in typed if t.startswith("- a point")], ["- a point", "- a point"], typed)

    def test_one_after_a_line_cut_short_is_still_typed_once(self):
        p, _ = self.serve()
        self.tell("one", str(uuid.uuid4()))
        with (self.state / "web-sends.jsonl").open("a") as f:
            f.write('\n{"id":"abcd')
        send = str(uuid.uuid4())
        first = self.tell("two", send)
        self.restart(p)
        self.assertEqual(self.tell("two", send), first)
        self.assertEqual(self.times("two"), 1)

    def test_one_the_restart_cut_short_isnt_known(self):
        p, _ = self.serve()
        send = str(uuid.uuid4())
        self.tell("cut", send)
        self.stop(p)
        file = self.state / "web-sends.jsonl"
        file.write_text("".join(line for line in file.read_text().splitlines(True) if '"of"' in line))
        self.serve()
        status, out = self.tell("cut", send)
        self.assertEqual((status, out["ok"], out["unknown"]), (200, False, True))
        self.assertEqual(self.times("cut"), 1)

    def test_a_page_from_before_they_had_ids_still_sends(self):
        self.serve()
        self.assertTrue(self.post(f"/api/act/proj/{self.tid}/tell", {"text": "old"})[1]["ok"])
        self.assertEqual(self.log_words(), [f"tell proj/{self.tid} no-id: sent"])
