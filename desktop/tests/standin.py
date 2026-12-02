#!/usr/bin/env python3
"""A stand-in for `bullpen web`, for checking bullpen desktop headless: plain HTTP on
127.0.0.1, the routes the app reads (/api/fleet, /api/chat/{repo}/{id}, /events) in the
shapes the server sends (web/src/fleet.rs, web/src/chat.rs, web/src/events.rs), with
made-up content. On /events it sends the snapshot, then, watching a chat, a working line,
a new item, a changed tool line and a snapshot where a task became ready. Every request's
method and path goes to stdout, so a check can see the app only ever GETs.

    python3 desktop/tests/standin.py PORT
"""

import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, unquote, urlsplit

STAMP = "2026-06-10T10:00:00Z"


def task(tid, status, title, words, group, coordinator="c1"):
    return {"mark": "", "words": words, "group": group, "doing": None,
            "task": {"id": tid, "status": status, "title": title, "coordinator": coordinator,
                     "updated": STAMP, "since": STAMP}}


def coordinator(cid, word, group="active", text=""):
    return {"id": cid, "block": f"b-{cid}", "session": "s", "alive": word != "gone", "word": word,
            "state": word, "text": text, "at": 0, "group": group, "chat": None}


def repo(name, coordinators, tasks):
    return {"name": name, "root": f"/src/{name}", "dir": f"/state/{name}", "coordinators": coordinators,
            "counts": {}, "tasks": tasks, "broken": [], "settings": {}}


def fleet(later=False):
    harvest = ("ready", "Local branch b. Low risk.", "needs") if later else ("working", "Writing the column headings", "active")
    return {"repos": [
        repo("orchard", [coordinator("c1", "working")], [
            task("OR-14", "needs", "Pick the apple varieties to list", "Needs you (permission): Bash command: ls", "needs"),
            task("OR-12", harvest[0], "Export the season's harvest as a spreadsheet", harvest[1], harvest[2]),
            task("OR-15", "review", "Name the orchard's rows", "Full review on round 1 of 2.", "active"),
            task("OR-9", "done", "Count the crates", "Accepted. Merged into main.", "done"),
        ]),
        repo("lanternroom", [coordinator("c1", "blocked", "needs", "Bash command: git push")], [
            task("LR-4", "stopped", "Dim the lamps by the minute", "Its agent exited. r resumes it.", "needs"),
            task("LR-5", "todo", "Light the lamps at dusk", "Not started. s starts it.", "active"),
        ]),
    ]}


def said(i, html):
    return {"id": f"said{i}", "at": STAMP, "kind": "said", "html": html}


def chat_items():
    items = [
        {"id": "brief", "at": STAMP, "kind": "brief", "text": "", "file": "OR-12.full.md"},
        {"id": "you1", "at": STAMP, "kind": "you", "text": "Which columns does it need?",
         "parts": [{"text": "Which columns does it need?"}]},
    ]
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
    return items


ITEMS = chat_items()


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
        self.heard()
        self.send_json({"error": "read-only"}, 405)

    def do_GET(self):
        self.heard()
        url = urlsplit(self.path)
        q = parse_qs(url.query)
        parts = [unquote(p) for p in url.path.strip("/").split("/")]
        if parts == ["api", "fleet"]:
            return self.send_json(fleet())
        if len(parts) == 4 and parts[:2] == ["api", "chat"]:
            return self.send_json(self.chat_page(parts[2], parts[3], q.get("before", [None])[0]))
        if parts == ["events"]:
            return self.events(q)
        self.send_json({"error": "no such route"}, 404)

    def chat_page(self, repo, cid, before):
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

        try:
            send("page", {"version": "standin"})
            send("fleet", fleet())
            if "watch" in q:
                send("working", {"ms": 4000, "doing": "thinking", "tool": None})
                time.sleep(1.0)
                send("chat", {"items": [{"id": "said99", "at": STAMP, "kind": "said",
                                         "html": "<p>A new <strong>item</strong>, heard live.</p>"}],
                              "cursor": 1100, "transcript": "t1"})
                send("working", {"ms": 5000, "doing": None, "tool": {"text": "Bash: ls rows/", "at": STAMP}})
                time.sleep(0.5)
                send("fleet", fleet(later=True))
            while True:
                time.sleep(2)
                send("ping", {})
        except (BrokenPipeError, ConnectionResetError):
            pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    server.daemon_threads = True
    print(f"standin on {port}", flush=True)
    server.serve_forever()
