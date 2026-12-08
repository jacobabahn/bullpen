#!/usr/bin/env python3
"""A stand-in for `bullpen web`, for checking bullpen desktop headless: plain HTTP on
127.0.0.1, the routes the app reads (/api/fleet, /api/chat/{repo}/{id}, /api/diff/{repo}/{id},
/api/tour/{repo}/{id}[?step=N], /events) in the shapes the server sends (web/src/fleet.rs,
web/src/chat.rs, web/src/diff.rs, web/src/act_routes.rs, web/src/events.rs), with
made-up content (`--calm`: a snapshot where nothing needs you; `--moved`: one where a coordinator
has gone, one has a new number and one is new; `--agents`: OR-12 stays working, its sub-agents
starting and ending as the seconds go), and the POSTs it sends
(/api/act/{repo}/{id}/{tell|reply|answer|accept|start|resume|drop|tour|send|comment|uncomment|place}). On /events it sends the
snapshot, then, watching a chat, a working line, a new item, a changed tool line and a
snapshot where a task became ready (and LR-5's drop asks in other words); watching OR-14, the prompt it's at; watching OR-15, the
message Claude Code suggests. A task's diff has a file of each kind (committed, not committed,
untracked, binary), a long line and a long hunk, and is cut; LR-4's has no changes, and MP-3's
is refused as the server refuses one whose worktree is gone. OR-15's tour has three steps (the
first and last with a check), a draft on the second and its place there; MP-3's is stale, with
two steps (the second with no code); with `--calm`, OR-20 has none: the first `tour` writes one
that fails, the next one that's written. `comment`, `uncomment` and `place` change the drafts and
the place; `send` takes the drafts and puts the task back to work. Each task has the board's
questions (`confirm`). Accept, start,
resume and drop answer `running` at once, and a second later every stream hears their `done`
and a snapshot where the task has moved on; a task's first drop without `force` is refused
for its worktree's uncommitted changes. A
POST is refused, as the server refuses it, without JSON, `X-Bullpen: 1` and this server's
own address as its Origin; a message with "refuse" in it is refused as a busy agent's; one
taken comes back to every stream watching its chat as a `you` item, and one with "queue" in it
is queued first, as an agent that works queues it. Every request's method
and path goes to stdout, a POST's with its body and those headers as JSON after it.

    python3 desktop/tests/standin.py PORT [--calm | --moved | --agents]
"""

import json
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlsplit

STAMP = "2026-06-10T10:00:00Z"
CALM = False
MOVED = False
AGENTS = False
BEGUN = time.time()
SUGGESTION = "Run the tests again"
SLOW = {"accept", "start", "resume", "drop", "tour", "send"}
MOVES = {"accept": ("done", "Accepted."), "start": ("working", ""), "resume": ("working", ""), "drop": ("dropped", "Dropped."),
         "send": ("working", "")}
TOURS = {}
WRITTEN = []
STATUS = {}
REFUSED = set()
DONE = []
DONE_LOCK = threading.Lock()


def ago(secs):
    """A time `secs` before now, as the server writes one."""
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() - secs))


def task(tid, status, title, words, group, coordinator="c1", since=0):
    if tid in STATUS:
        status, words = STATUS[tid]
        group = "done" if status in ("done", "dropped") else "active"
    out = {"mark": "", "words": words, "group": group, "doing": None, "confirm": confirm(status),
           "task": {"id": tid, "status": status, "title": title, "coordinator": coordinator,
                    "updated": ago(since), "since": ago(since)}}
    if tid in TOURS and TOURS[tid]["state"] != "none":
        state = TOURS[tid]["state"]
        out["task"]["tour"] = {"state": "written" if state in ("current", "stale") else state}
    return out


def confirm(status):
    """The board's questions, as web/src/fleet.rs's confirm gives them."""
    accept = {"ready": {"ask": "Accept and merge?", "risky": False},
              "finished": {"ask": "Close it and remove its worktree?", "risky": False}}.get(status)
    return {"accept": accept, "drop": {"ask": "Drop it?", "risky": True},
            "force": {"ask": "Discard uncommitted changes?", "risky": True}}


def failing(t, pr):
    t["task"]["pr"] = pr
    t["task"]["diffstat"] = "+40 -3"
    if t["confirm"]["accept"]:
        t["confirm"]["accept"] = {"ask": "Checks failing. Accept and merge anyway?", "risky": True}
    t["confirm"]["drop"]["ask"] = "Drop it and close PR #29?"
    return t


def reworded(t, later):
    if later:
        t["confirm"]["drop"]["ask"] = "Drop it? LR-4 waits on it."
    return t


def with_agents(t):
    if AGENTS and agents_now():
        t["agents"] = agents_now()
    return t


def coordinator(cid, word, group="active", text="", block=None, since=0):
    return {"id": cid, "block": block or f"b-{cid}-{word}", "session": "s", "alive": word != "gone", "word": word,
            "state": word, "text": text, "at": time.time() - since, "group": group, "chat": None}


def repo(name, coordinators, tasks):
    return {"name": name, "root": f"/src/{name}", "dir": f"/state/{name}", "coordinators": coordinators,
            "counts": {}, "tasks": tasks, "broken": [], "settings": {}}


def asking(t, why):
    t["task"]["ask"] = True
    t["task"]["why"] = why
    return t


def risky(t, level, why):
    t["task"]["risk"] = {"level": level, "why": why}
    return t


PROMPT = {"who": "worker", "question": "Do you want to proceed?", "id": "a1b2c3",
          "options": [{"key": "1", "label": "Yes"}, {"key": "2", "label": "Yes, and don't ask again"},
                      {"key": "3", "label": "No, and tell Claude what to do differently"}],
          "asked": ["Bash command", "ls rows/", "List the rows"], "review": False, "draft": False}


def agents_now():
    """`--agents`: OR-12's sub-agents, as they start and end: two for 8 seconds, then one, then
    none from 11 seconds, then one started again from 13."""
    provider = {"id": "t1", "role": "Provider", "kind": "general-purpose", "at": ago(150), "doing": "Editing model.rs"}
    tools = {"id": "t2", "role": "Tools", "kind": "general-purpose", "at": ago(75), "doing": "Running clippy"}
    again = {"id": "t3", "role": "Docs", "kind": "general-purpose", "at": ago(5), "doing": "Reading docs/web.md"}
    ran = time.time() - BEGUN
    return [provider, tools] if ran < 8 else [tools] if ran < 11 else [] if ran < 13 else [again]


def fleet(later=False):
    if CALM:
        return calm()
    if MOVED:
        return moved()
    if AGENTS:
        later = False
    harvest = ("ready", "Local branch b. Low risk.", "needs") if later else ("working", "Running cd /src/orchard && make", "active")
    return {"repos": [
        repo("orchard", [coordinator("c1", "working", block="b-orchard")], [
            task("OR-14", "needs", "Pick the apple varieties to list", "Needs you (permission): Bash command: ls", "needs", since=420),
            asking(task("OR-16", "needs", "Weigh the crates", "Your coordinator asks: kilograms or pounds?", "needs", since=30),
                   "Kilograms or pounds for the crates?"),
            with_agents(task("OR-12", harvest[0], "Export the season's harvest as a spreadsheet, one sheet for each row of trees",
                             harvest[1], harvest[2], since=1080 if AGENTS else 0)),
            task("OR-15", "review", "Name the orchard's rows", "Full review on round 1 of 2.", "active", since=7200),
            task("OR-9", "done", "Count the crates", "Accepted. Merged into main.", "done", since=86400),
        ]),
        repo("lanternroom", [coordinator("c1", "blocked", "needs", "Bash command: git push", since=60)], [
            task("LR-4", "stopped", "Dim the lamps by the minute", "Its agent exited. r resumes it.", "needs", since=600),
            reworded(task("LR-5", "todo", "Light the lamps at dusk", "Not started. s starts it.", "active"), later),
        ]),
        repo("millpond", [coordinator("c2", "gone")], [
            failing(risky(task("MP-3", "ready", "Let the wheel turn at night", "PR #29, approved by follow-up review. Medium risk: the gate's timing.",
                               "needs", "c2", since=3600), "medium", "the gate's timing"), "https://github.com/o/millpond/pull/29"),
            task("MP-4", "todo", "Oil the wheel", "Waits on MP-3. s starts it.", "active", "c2"),
        ]),
        repo("ferry", [coordinator("c1", "idle", block="b-orchard")], []),
        repo("oldmill", [coordinator("c6", "gone")], [
            task("OM-2", "done", "Sweep the floor", "Accepted.", "done", "c6", since=7200),
        ]),
    ]}


def calm():
    """A snapshot where nothing needs you: two ready, the rest idle."""
    return {"repos": [
        repo("orchard", [coordinator("c1", "idle")], [
            task("OR-20", "ready", "Count the baskets", "PR #3, approved by full review.", "needs", since=300),
            task("OR-21", "finished", "Paint the gate", "Finished: it changed nothing.", "needs", since=200),
        ]),
    ]}


def moved():
    """The snapshot after some time: lanternroom's coordinator has gone, ferry's only one has a
    new number, and quarry's is new."""
    return {"repos": [
        repo("orchard", [coordinator("c1", "working", block="b-orchard")], [
            task("OR-12", "working", "Export the season's harvest", "Running make", "active"),
        ]),
        repo("millpond", [coordinator("c2", "idle")], [task("MP-4", "todo", "Oil the wheel", "Not started.", "active", "c2")]),
        repo("ferry", [coordinator("c4", "idle")], []),
        repo("quarry", [coordinator("c1", "idle")], []),
    ]}


def said(i, html):
    return {"id": f"said{i}", "at": STAMP, "kind": "said", "html": html}


def chat_items():
    items = [
        {"id": "brief", "at": STAMP, "kind": "brief", "text": "", "file": "OR-12.full.md"},
        {"id": "you1", "at": STAMP, "kind": "you", "text": "Which columns does it need?",
         "parts": [{"text": "Which columns does it need?"}]},
    ]
    long = "A long message from you, " + "with words that go on and on past the chat's right edge, " * 8 + "to the end."
    for i in range(30):
        items.append(said(i, f"<p>Part {i + 1}. The <strong>harvest</strong> has a row for each crate, "
                             f"and <code>weight_kg</code> is its weight.</p>"))
    items.append(said(30, "<p>The columns:</p><ul><li>variety</li><li>row, and <em>tree</em></li></ul>"
                          "<table><thead><tr><th>Column</th><th>Kind</th></tr></thead>"
                          "<tbody><tr><td>variety</td><td>text</td></tr></tbody></table>"
                          "<pre><code>fn main() {\n    println!(\"harvest\");\n}</code></pre>"))
    items.append({"id": "tools1", "at": STAMP, "kind": "tools", "summary": "Ran 2 commands", "doing": None, "ms": 2000,
                  "calls": [{"id": "t1", "name": "Bash", "what": "ls rows/", "doing": "", "state": "done", "error": None},
                            {"id": "t2", "name": "Bash", "what": "cat rows/1.csv", "doing": "", "state": "failed",
                             "error": "No such file"}]})
    items.append({"id": "worked1", "at": STAMP, "kind": "worked", "ms": 64000, "text": "Worked for 1 min 4 s"})
    items.append({"id": "youlong", "at": STAMP, "kind": "you", "text": long, "parts": [{"text": long}]})
    return items


FINDINGS = "/state/lanternroom/briefs/LR-5.review-1.findings.md"
SAYS = " ".join(f"Line {i} of what c1 says, which goes on for long enough to wrap where the column is narrow." for i in range(1, 13))
DIGEST = "\n".join([
    "news from 2 repositories since 6:54 PM:",
    f"lanternroom: LR-5 is ready: Lamp timers: findings in {FINDINGS}; risk: low · 40 lines in 2 files",
    "lanternroom: LR-4 is at a permission prompt: Allow rm?",
    "orchard: OR-12 started (it ran `make seed`)",
    "orchard: OR-9 accepted (merged PR #144, rebase)",
    f"orchard: c1 sent the chief: {SAYS}",
    "  and a line after it",
    "  (3 more lines; the whole reply: `bullpen chief replies R3`)",
    "lanternroom: a line of a shape nobody knows",
])


def kinds_items():
    """lanternroom/c1's chat: bullpen's news (naming LR-4, with several lines, naming no task, a
    digest of two repositories and one of one), a message with a pasted text, an error, a question answered and a tool line still running."""
    return [
        {"id": "news1", "at": STAMP, "kind": "news", "text": "LR-4 stopped: its agent exited.", "task": "LR-4"},
        {"id": "news2", "at": STAMP, "kind": "news", "text": "Your coordinator guide changed:\n@@ -4 +4 @@\n-Ask first.\n+Ask before you merge.",
         "task": None},
        {"id": "news3", "at": STAMP, "kind": "news", "text": "Nothing waits on you.", "task": None},
        {"id": "news4", "at": STAMP, "kind": "news", "text": DIGEST, "task": None},
        {"id": "news5", "at": STAMP, "kind": "news", "task": None,
         "text": "news from 1 repository since 7:00 PM:\nlanternroom: LR-5 started\nlanternroom: LR-4 needs the person: which lamp?"},
        {"id": "paste1", "at": STAMP, "kind": "you", "text": "Use these:\nrow,variety\n1,Gala",
         "parts": [{"text": "Use these:"}, {"pasted": "row,variety\n1,Gala", "lines": 2}]},
        {"id": "err1", "at": STAMP, "kind": "error", "text": "API Error: overloaded"},
        {"id": "ask1", "at": STAMP, "kind": "question", "answers": {"Which lamp first?": "The porch"},
         "questions": [{"question": "Which lamp first?", "header": "Lamp",
                        "options": [{"label": "The porch", "description": "By the door"}, {"label": "The hall"}]}]},
        {"id": "tools2", "at": STAMP, "kind": "tools", "summary": "Ran a command", "doing": "Running make", "ms": 3000,
         "calls": [{"id": "t9", "name": "Bash", "what": "make", "doing": "Running make", "state": "running", "error": None,
                    "tail": "cc -o lamp lamp.c"}]},
    ]


ITEMS = chat_items()
KINDS = kinds_items()
SENT = []
SENT_LOCK = threading.Lock()
STREAMED = set()


WIDE = "+    let night = Wheel::new(" + ", ".join(f"spoke_{i}" for i in range(40)) + ");"


def change(rid):
    """`bullpen diff`'s change, as web/src/diff.rs gives it: a status and its JSON."""
    if rid == "LR-4":
        return 200, {"files": [], "note": "LR-4 has no changes against main.", "cut": False}
    if rid == "MP-3":
        return 409, {"ok": False, "error": "MP-3's worktree is gone: there's nothing to diff"}
    wheel = [" fn turn(&mut self) {", "-    self.at += 1;", "+    self.at += self.step;", WIDE, "     self.check();", " }"]
    nights = [f"+// night {n}" for n in range(1, 121)]
    gate = ["-pub const OPEN: u8 = 1;", "+pub const OPEN: u8 = 2;", " pub const SHUT: u8 = 0;", "\\ No newline at end of file"]
    return 200, {"files": [
        {"path": "src/wheel.rs", "added": 123, "removed": 1, "uncommitted": False, "untracked": False, "binary": False,
         "hunks": [{"at": "@@ -10,4 +10,5 @@ impl Wheel", "lines": wheel}, {"at": "@@ -40,0 +41,120 @@", "lines": nights}]},
        {"path": "src/gate.rs", "added": 1, "removed": 1, "uncommitted": True, "untracked": False, "binary": False,
         "hunks": [{"at": "@@ -1,2 +1,2 @@", "lines": gate}]},
        {"path": "notes/night.md", "added": 0, "removed": 0, "uncommitted": True, "untracked": True, "binary": False, "hunks": []},
        {"path": "img/wheel.png", "added": 0, "removed": 0, "uncommitted": False, "untracked": False, "binary": True, "hunks": []},
    ], "note": "", "cut": True}


def step(n, title, note, check, change):
    return {"n": n, "title": title, "note": note, "check": check, "change": change}


def wheel_change():
    _, c = change("OR-15")
    return {"files": [dict(c["files"][0], hunks=c["files"][0]["hunks"][:1])], "note": "", "cut": False}


def file_change(i):
    _, c = change("OR-15")
    return {"files": [c["files"][i]], "note": "", "cut": False}


def tours():
    """The tours to begin with, as the task's file and its drafts would have them."""
    return {
        "OR-15": {"state": "current", "why": None, "commit": "abc123", "at": 2, "steps": [
            step(1, "The wheel turns by its step", "It turns by `step` now, not by one.", "Run it at night: `make night`.",
                 wheel_change()),
            step(2, "The gate opens wider", "`OPEN` is **2** now.", "", file_change(1)),
            step(3, "Notes for the night", "A file of notes, not tracked yet.", "Read the notes before accepting.",
                 file_change(2)),
        ], "drafts": [{"id": 1, "step": 2, "title": "The gate opens wider", "text": "Why two and not three?", "here": True}]},
        "MP-3": {"state": "stale", "why": "the code changed since: 2 new commits", "commit": "def456", "at": 1, "steps": [
            step(1, "The wheel at night", "It turns at night too.", "Check the gate's timing.", wheel_change()),
            step(2, "Its worktree", "Where it was.", "", {"files": [], "note": "", "cut": False}),
        ], "drafts": []},
        "OR-20": {"state": "none", "why": None, "commit": None, "at": 1, "steps": [], "drafts": []},
    }


def html_of(md):
    """As web/src/markdown.rs makes it, for the little Markdown here: `code` and **bold**."""
    out, code, bold = "", False, False
    for i, part in enumerate(md.replace("**", "\0").split("`")):
        if i:
            out += "</code>" if code else "<code>"
            code = not code
        for j, bit in enumerate(part.split("\0")):
            if j:
                out += "</strong>" if bold else "<strong>"
                bold = not bold
            out += bit.replace("&", "&amp;").replace("<", "&lt;")
    return f"<p>{out}</p>" if md else ""


def shown_step(st):
    return {"n": st["n"], "title": st["title"], "html": html_of(st["note"]), "check": st["check"],
            "check_html": html_of(st["check"]), "hunks": [], "files": ""}


def tour_of(rid, n):
    """`bullpen tour --show --json` as the server gives it, or step n with its code."""
    t = TOURS.get(rid) or {"state": "none", "why": None, "commit": None, "at": 1, "steps": [], "drafts": []}
    if n is None:
        return 200, {"id": rid, "state": t["state"], "why": t["why"], "commit": t["commit"], "written": None,
                     "comments": len(t["drafts"]), "at": t["at"], "drafts": t["drafts"],
                     "steps": [dict(shown_step(st), comments=sum(c["step"] == st["n"] for c in t["drafts"])) for st in t["steps"]]}
    if not t["steps"] or not 1 <= n <= len(t["steps"]):
        return 409, {"ok": False, "error": f"{rid}'s tour has steps 1 to {len(t['steps'])}"}
    st = t["steps"][n - 1]
    return 200, dict(shown_step(st), of=len(t["steps"]), change=st["change"])


def written(rid):
    """A tour the writer has finished: the first one written fails, the next is a tour."""
    time.sleep(1.0)
    t = TOURS[rid]
    if rid not in WRITTEN:
        t.update(state="failed", why="the agent's answer wasn't a tour")
    else:
        t.update(state="current", why=None, commit="fff000", at=1, steps=[
            step(1, "Baskets are counted", "Each basket is **one** row.", "Count a full basket by hand.", wheel_change()),
            step(2, "The gate", "The gate opens at dawn.", "", file_change(1)),
        ])
    WRITTEN.append(rid)
    with DONE_LOCK:
        DONE.append(None)


def tour_answer(action, rid, body):
    """comment, uncomment and place: at once, as `tour-comment` and `tour --at` answer."""
    t = TOURS.setdefault(rid, tours().get(rid) or {"state": "none", "steps": [], "drafts": [], "at": 1})
    body = body or {}
    if action == "place":
        t["at"] = body.get("step")
        return 200, {"ok": True, "said": "", "error": ""}
    if action == "uncomment":
        if not any(c["id"] == body.get("n") for c in t["drafts"]):
            return 409, {"ok": False, "error": f"{rid} has no comment {body.get('n')}"}
        t["drafts"] = [c for c in t["drafts"] if c["id"] != body.get("n")]
        return 200, {"ok": True, "said": f"Removed comment {body.get('n')}.", "error": ""}
    text = (body.get("text") or "").strip()
    if not text:
        return 400, {"ok": False, "error": "say what the comment is"}
    n = max([c["id"] for c in t["drafts"]] + [0]) + 1
    title = t["steps"][body["step"] - 1]["title"]
    t["drafts"].append({"id": n, "step": body["step"], "title": title, "text": text, "here": True})
    return 200, {"ok": True, "said": f"Added comment {n} on step {body['step']}.", "error": ""}


def body_of(handler):
    n = int(handler.headers.get("Content-Length") or 0)
    raw = handler.rfile.read(n) if n else b""
    try:
        return json.loads(raw or b"null")
    except ValueError:
        return None


def own_page(handler):
    """As the server's same-origin check (web/src/auth.rs): JSON, X-Bullpen: 1, its Origin."""
    kind = (handler.headers.get("Content-Type") or "").split(";")[0].strip()
    origin = handler.headers.get("Origin") or ""
    return kind == "application/json" and handler.headers.get("X-Bullpen") == "1" \
        and origin == f"http://{handler.headers.get('Host')}"


def act(repo_name, rid, action, body):
    """A slow action: `running` now, its `done` a second later, to every stream."""
    with DONE_LOCK:
        n = len(DONE) + 1
    name = f"s1.{n}"
    force = bool((body or {}).get("force"))
    refused = action == "drop" and not force and rid not in REFUSED
    if refused:
        REFUSED.add(rid)
    if action == "tour":
        TOURS.setdefault(rid, {"steps": [], "drafts": [], "at": 1}).update(state="writing", why=None)

    def end():
        time.sleep(1.0)
        done = {"act": name, "repo": repo_name, "task": rid, "action": action, "ok": not refused, "said": "", "error": "",
                "force": refused}
        if refused:
            done["error"] = f"{rid}'s worktree has uncommitted changes: drop --force discards them"
        else:
            n = len(TOURS.get(rid, {}).get("drafts", []))
            done["said"] = {"accept": f"Accepted {rid}.", "drop": f"Dropped {rid}.", "start": f"Started {rid}.",
                            "resume": f"Resumed {rid}.", "tour": f"Writing {rid}'s tour.",
                            "send": f"Sent {n} comment{'' if n == 1 else 's'} to {rid}'s worker."}[action]
            if action in MOVES:
                STATUS[rid] = MOVES[action]
            if action == "send":
                TOURS[rid]["drafts"] = []
            if action == "tour":
                threading.Thread(target=written, args=(rid,), daemon=True).start()
        with DONE_LOCK:
            DONE.append(done)

    threading.Thread(target=end, daemon=True).start()
    return 200, {"ok": True, "running": True, "act": name, "said": "", "error": ""}


def answer(action, rid, body):
    text = (body or {}).get("text", "")
    if action == "answer":
        if (body or {}).get("prompt") != PROMPT["id"]:
            return 409, {"ok": False, "error": "the prompt there now isn't that one: nothing was sent"}
        return 200, {"ok": True, "said": f"pressed {body.get('key')}", "error": ""}
    if not text.strip():
        return 400, {"ok": False, "error": "say what? there's nothing to send"}
    if "refuse" in text:
        return 409, {"ok": False, "error": f"{rid} is busy: nothing was sent"}
    return 200, {"ok": True, "said": f"sent to {rid}", "error": ""}


def told(chat, text):
    """A message taken: its `you` item, to every stream watching its chat. One with "queue" in it
    is queued as an agent that works queues it: the POST is answered once its `queued` item is
    streamed, and two seconds later it's taken in, the queued item again with `gone` and its `you` item."""
    you = {"at": STAMP, "kind": "you", "text": text, "parts": [{"text": text}]}
    with SENT_LOCK:
        n = len(SENT) + 1
        if "queue" not in text:
            SENT.append((chat, dict(you, id=f"sent{n}")))
            return
        queued = {"id": f"queued{n}", "at": STAMP, "kind": "queued", "text": text}
        SENT.append((chat, queued))
    for _ in range(100):
        with SENT_LOCK:
            if queued["id"] in STREAMED:
                break
        time.sleep(0.05)

    def taken_in():
        time.sleep(2.0)
        with SENT_LOCK:
            SENT.extend([(chat, dict(queued, gone=True)), (chat, dict(you, id=f"sent{n}"))])

    threading.Thread(target=taken_in, daemon=True).start()


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        pass

    def heard(self):
        print(f"{self.command} {self.path}", flush=True)

    def send_json(self, value, status=200):
        body = json.dumps(value).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        body = body_of(self)
        seen = {"body": body, "type": self.headers.get("Content-Type"), "x-bullpen": self.headers.get("X-Bullpen"),
                "origin": self.headers.get("Origin")}
        print(f"POST {self.path} {json.dumps(seen)}", flush=True)
        if not own_page(self):
            self.send_response(403)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        parts = [unquote(p) for p in urlsplit(self.path).path.strip("/").split("/")]
        if len(parts) != 5 or parts[:2] != ["api", "act"]:
            return self.send_json({"ok": False, "error": "no such action"}, 404)
        if parts[4] in SLOW:
            status, out = act(parts[2], parts[3], parts[4], body)
        elif parts[4] in ("comment", "uncomment", "place"):
            status, out = tour_answer(parts[4], parts[3], body)
        else:
            status, out = answer(parts[4], parts[3], body)
        if out["ok"] and parts[4] == "tell":
            told(f"{parts[2]}/{parts[3]}", body["text"])
        self.send_json(out, status)

    def do_GET(self):
        self.heard()
        url = urlsplit(self.path)
        q = parse_qs(url.query)
        parts = [unquote(p) for p in url.path.strip("/").split("/")]
        if parts == ["api", "fleet"]:
            return self.send_json(fleet())
        if len(parts) == 4 and parts[:2] == ["api", "tour"]:
            n = q.get("step", [None])[0]
            status, out = tour_of(parts[3], int(n) if n else None)
            return self.send_json(out, status)
        if len(parts) == 4 and parts[:2] == ["api", "diff"]:
            status, out = change(parts[3])
            return self.send_json(out, status)
        if len(parts) == 4 and parts[:2] == ["api", "chat"]:
            return self.send_json(self.chat_page(parts[2], parts[3], q.get("before", [None])[0]))
        if parts == ["events"]:
            return self.events(q)
        self.send_json({"error": "no such route"}, 404)

    def chat_page(self, repo, cid, before):
        if (repo, cid) == ("lanternroom", "c1"):
            return {"agent": {"repo": repo, "id": cid, "who": "coordinator", "title": None, "mode": None},
                    "source": "title", "why": None, "items": KINDS, "cursor": 1000, "transcript": "t1", "more": False}
        items = ITEMS
        if before:
            at = next((i for i, item in enumerate(items) if item["id"] == before), len(items))
            page = items[max(0, at - 20):at]
            return {"items": page, "more": at - 20 > 0}
        page = items[-20:]
        return {"agent": {"repo": repo, "id": cid, "who": "worker", "title": None, "mode": None},
                "source": "recorded", "why": None, "items": page, "cursor": 1000, "transcript": "t1",
                "more": len(items) > 20}

    def events(self, q):
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        n = [0]

        def send(name, data):
            n[0] += 1
            self.wfile.write(f"event: {name}\nid: s1.{n[0]}\ndata: {json.dumps(data)}\n\n".encode())
            self.wfile.flush()

        watch = q.get("watch", [""])[0]
        chat = "/".join(watch.split("/")[:2])
        with SENT_LOCK:
            told = len(SENT)
        with DONE_LOCK:
            ended = len(DONE)
        try:
            send("page", {"version": "standin"})
            send("fleet", fleet())
            if watch == "orchard/OR-14/worker":
                send("prompt", PROMPT)
            elif "watch" in q:
                if watch == "orchard/OR-15/worker":
                    send("suggestion", SUGGESTION)
                send("working", {"ms": 4000, "doing": "thinking", "tool": None})
                time.sleep(1.0)
                send("chat", {"items": [{"id": "said99", "at": STAMP, "kind": "said",
                                         "html": "<p>A new <strong>item</strong>, heard live.</p>"}],
                              "cursor": 1100, "transcript": "t1"})
                send("working", {"ms": 5000, "doing": None, "tool": {"text": "Bash: ls rows/", "at": STAMP}})
                time.sleep(0.5)
                send("fleet", fleet(later=True))
            quiet = 0.0
            phase = [a["id"] for a in agents_now()] if AGENTS else None
            while True:
                time.sleep(0.1)
                quiet += 0.1
                if AGENTS and [a["id"] for a in agents_now()] != phase:
                    phase = [a["id"] for a in agents_now()]
                    send("fleet", fleet())
                with SENT_LOCK:
                    new, told = SENT[told:], len(SENT)
                items = [item for to, item in new if to == chat]
                if items:
                    send("chat", {"items": items, "cursor": 2000 + told, "transcript": "t1"})
                    with SENT_LOCK:
                        STREAMED.update(item["id"] for item in items)
                with DONE_LOCK:
                    dones, ended = DONE[ended:], len(DONE)
                for done in dones:
                    if done:
                        send("done", done)
                if dones:
                    send("fleet", fleet())
                if quiet >= 2:
                    quiet = 0.0
                    send("ping", {})
        except (BrokenPipeError, ConnectionResetError):
            pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    CALM = "--calm" in sys.argv
    MOVED = "--moved" in sys.argv
    AGENTS = "--agents" in sys.argv
    TOURS.update(tours())
    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    server.daemon_threads = True
    print(f"standin on {port}", flush=True)
    server.serve_forever()
