#!/usr/bin/env python3
"""bullpen desktop, checked headless (docs/desktop.md): it starts the stand-in server
(standin.py), runs the app's debug build with Rune's headless tooling (`--realtime`, so
its network threads run on the wall clock; `--script` presses rows and lines and types;
`--tree` dumps the element tree; `--chrome` says what's under a Mac's window buttons), and
checks what the trees say and what the stand-in was sent. No screenshots, never the real
server. Build first: `cd desktop && ../bin/bullpen-cargo build`.

    python3 desktop/tests/check.py
"""

import json
import os
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "target" / "debug" / "bullpen-desktop"


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def start_standin(port, log):
    proc = subprocess.Popen([sys.executable, "-I", str(HERE / "standin.py"), str(port)], stdout=log, stderr=subprocess.STDOUT)
    for _ in range(50):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return proc
        except OSError:
            time.sleep(0.1)
    proc.kill()
    raise SystemExit("the stand-in didn't start")


def run(port, tmp, name, events, theme, marks, more=()):
    script = tmp / f"{name}.json"
    script.write_text(json.dumps({"events": events}))
    tree = tmp / f"{name}.tree.json"
    args = [str(APP), "--realtime", "--script", str(script), "--tree", str(tree), "--size", "1180x760", "--theme", theme, *more]
    if marks:
        args += ["--tree-at", ",".join(f"mark:{m}" for m in marks)]
    env = dict(os.environ, BULLPEN_DESKTOP_SERVER=f"http://127.0.0.1:{port}")
    out = subprocess.run(args, env=env, capture_output=True, text=True, timeout=120)
    if out.returncode != 0:
        raise SystemExit(f"{name}: the app exited {out.returncode}\n{out.stderr[-2000:]}")
    trees = [json.loads((tmp / f"{name}.tree.{i}.json").read_text()) for i in range(len(marks))]
    RUNS[name] = out.stderr
    return trees + [json.loads(tree.read_text())]


RUNS = {}


def posted(log):
    """The POSTs the stand-in heard: each one's path, with its body and headers."""
    out = []
    for line in log:
        if line.startswith("POST "):
            _, path, seen = line.split(" ", 2)
            out.append(dict(json.loads(seen), path=path))
    return out


def text_of(tree, key):
    return by_key(tree).get(key, {}).get("text")


def by_key(tree):
    return {e["key"]: e for e in tree["elements"] if e.get("key")}


def texts(tree):
    return [e["text"] for e in tree["elements"] if e.get("text")]


def under(tree, key):
    path = by_key(tree)[key]["path"]
    return [e for e in tree["elements"] if e["path"].startswith(path)]


def state_of(tree, row):
    words = [e["text"] for e in under(tree, row) if e.get("key") == "state"]
    return words[0] if words else None


FAILED = []


def check(what, ok):
    print(("ok    " if ok else "FAIL  ") + what)
    if not ok:
        FAILED.append(what)


def main():
    if not APP.exists():
        raise SystemExit(f"{APP} isn't built: cd desktop && ../bin/bullpen-cargo build")
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        port = free_port()
        log = open(tmp / "standin.log", "w")
        standin = start_standin(port, log)
        try:
            light(port, tmp)
            dark(port, tmp)
            reading = len((tmp / "standin.log").read_text().splitlines())
            sending(port, tmp)
            asking(port, tmp)
        finally:
            standin.kill()
            standin.wait()
            log.close()
        heard = (tmp / "standin.log").read_text().splitlines()[1:]
        check("reading and scrolling, it only GETs", all(line.startswith("GET ") for line in heard[:reading - 1]))
        check("it watches the open task as its worker, from the chat's cursor",
              any("watch=orchard/OR-12/worker&cursor=1000&transcript=t1" in line for line in heard))
        posts = posted(heard)
        check("each POST is as the page sends it: JSON, X-Bullpen: 1, the server's address as its Origin",
              bool(posts) and all(p["type"] == "application/json" and p["x-bullpen"] == "1"
                                  and p["origin"] == f"http://127.0.0.1:{port}" for p in posts))
        tells = [p for p in posts if p["path"] == "/api/act/orchard/c1/tell"]
        check("a message is a tell, with its words and an ID",
              [t["body"]["text"] for t in tells] == ["Add a weight column", "Stop and weigh them", "please refuse this"]
              and len({t["body"]["send"] for t in tells}) == 3)
        check("⌘⏎ sends it now", tells[1]["body"].get("now") is True and tells[1]["body"].get("others") == 0
              and "now" not in tells[0]["body"])
        check("a press on a prompt's option answers it with its key and the prompt's ID",
              {"path": "/api/act/orchard/OR-14/answer", "key": "1", "prompt": "a1b2c3"} in
              [{"path": p["path"], **p["body"]} for p in posts])
        check("an answer to the coordinator's question is a reply",
              any(p["path"] == "/api/act/orchard/OR-16/reply" and p["body"]["text"] == "Kilograms" for p in posts))
        check("Edit sends nothing", len(posts) == 5)
    if FAILED:
        raise SystemExit(f"{len(FAILED)} failed")


def light(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-12", "wait_s": 5},
        {"t": 0.9, "type": "mark", "name": "opened"},
        {"t": 2.6, "type": "tap", "key": "line", "wait_s": 3},
        {"t": 2.9, "type": "mark", "name": "tools"},
        {"t": 3.1, "type": "drag", "key": "item/said29", "to": "item/said99", "dur": 0.4},
        {"t": 4.0, "type": "mark", "name": "end"},
    ]
    opened, tools, end = run(port, tmp, "light", events, "light", ["opened", "tools"])
    keys = by_key(opened)
    check("the sidebar has each coordinator and its tasks",
          all(f"row/{r}" in keys for r in ["orchard/c1", "orchard/OR-14", "orchard/OR-12", "orchard/OR-15", "lanternroom/c1", "lanternroom/LR-4", "lanternroom/LR-5"]))
    check("what needs you comes first", keys["row/orchard/OR-14"]["rect"][1] < keys["row/orchard/OR-12"]["rect"][1])
    check("a row says its state", state_of(opened, "row/lanternroom/LR-4") == "Stopped")
    check("what needs you is on the amber wash", keys["row/orchard/OR-14"].get("fill") == "#fbeed3ff")
    check("the light side is themes.css's", keys["side"].get("fill") == "#f0f2eeff")
    side = keys["side"]["rect"]
    check("a coordinator's tasks are nested under it, inside the sidebar",
          all(keys[f"row/orchard/{t}"]["rect"][0] - keys["row/orchard/c1"]["rect"][0] == 16
              and sum(keys[f"row/orchard/{t}"]["rect"][::2]) <= side[0] + side[2] for t in ["OR-14", "OR-12", "OR-15"]))
    check("Done is in the nest, with its tasks", keys["side/done0"]["rect"][0] == keys["row/orchard/OR-12"]["rect"][0]
          and keys["side/done0"]["text"] == "Done · 1")
    check("the header says what's open", by_key(opened)["head/under"]["text"] == "OR-12 · Working · orchard")
    check("the chat's last page is read", "item/said14" in keys and "item/said13" not in keys)
    check("what the agent said is Markdown: a list, a table, a fence",
          {"variety", "Column", 'fn main() {\n    println!("harvest");\n}'} <= set(texts(opened)))
    check("a tool line is one line, closed", "Ran 2 commands" in texts(opened) and "Bash  cat rows/1.csv" not in texts(opened))
    check("pressed, it opens to its calls", {"Bash  cat rows/1.csv", "No such file"} <= set(texts(tools)))
    final = by_key(end)
    check("a fleet event changes a row in place", state_of(end, "row/orchard/OR-12") == "Ready")
    check("a chat event adds its item at the end", "item/said99" in final
          and final["item/said99"]["rect"][1] > final["item/worked1"]["rect"][1])
    check("the working line says what it does", any(t.startswith("Working · ") and t.endswith("Bash: ls rows/") for t in texts(end)))
    check("at the end, it hasn't loaded the items before", "item/brief" not in final and "chat/earlier" in final)
    check("the stream is live", final["side/link"]["text"] == "Live")
    long = under(end, "item/youlong")
    chat = final["chat/items"]["rect"]
    check("a long message of yours wraps inside the chat",
          all(e["rect"][0] + e["rect"][2] <= chat[0] + chat[2] for e in long) and long[-1]["rect"][3] > 40)
    chosen = {e.get("text") for e in end["elements"] if e.get("selected")}
    check("a drag selects across items, a table and a fence",
          {"The columns:", "Column", "A new item, heard live."} <= chosen and any(t and t.startswith("fn main") for t in chosen))


def dark(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/c1", "wait_s": 5},
        {"t": 1.5, "type": "wheel", "key": "chat/items", "dy": 4000},
        {"t": 1.6, "type": "wheel", "key": "chat/items", "dy": -4000},
        {"t": 3.0, "type": "mark", "name": "end"},
    ]
    (end,) = run(port, tmp, "dark", events, "dark", [], ["--chrome"])
    keys = by_key(end)
    check("the dark side is themes.css's", keys["side"].get("fill") == "#1d221fff")
    check("a coordinator's chat opens from its row", keys["head/under"]["text"].startswith("c1 · Working"))
    check("its header names it once", keys["head/title"]["text"] == "orchard's coordinator")
    check("nothing is under a Mac's window buttons", "traffic lights at" in RUNS["dark"]
          and " 0 overlapping elements" in RUNS["dark"])
    check("nothing is under the box when there's nothing to warn about, taking no space",
          "hint" not in keys and keys["dock"]["rect"][3] == keys["composer"]["rect"][3] + 22)
    check("no line above the box, which keeps its own", "borderColor" not in keys["dock"] and "borderColor" in keys["composer"])
    check("scrolled to the top, it loads the items before", "item/brief" in keys and "item/said0" in keys and "chat/earlier" not in keys)


def sending(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/c1", "wait_s": 5},
        {"t": 1.6, "type": "type", "text": "Add a weight column"},
        {"t": 2.4, "type": "mark", "name": "typed"},
        {"t": 2.5, "type": "key", "name": "Enter"},
        {"t": 3.0, "type": "type", "text": "Stop and weigh them"},
        {"t": 3.8, "type": "key", "name": "Enter", "cmd": True},
        {"t": 4.3, "type": "mark", "name": "taken"},
        {"t": 4.4, "type": "type", "text": "please refuse this"},
        {"t": 5.2, "type": "key", "name": "Enter"},
        {"t": 5.8, "type": "mark", "name": "refused"},
        {"t": 6.0, "type": "tap", "key": "send/3/edit"},
        {"t": 6.5, "type": "mark", "name": "end"},
    ]
    typed, taken, refused, end = run(port, tmp, "sending", events, "light", ["typed", "taken", "refused"])
    check("while it works, nothing is under the box", text_of(typed, "hint") is None)
    check("a row pressed, what's typed goes in its box", text_of(typed, "say") == "Add a weight column")
    keys = by_key(taken)
    check("once its chat has it, a message is its item, and the box is empty",
          "item/sent1" in keys and "item/sent2" in keys and "send/1" not in keys and not text_of(taken, "say"))
    keys = by_key(refused)
    check("one refused stays, saying why, with Retry and Edit",
          text_of(refused, "send/3/words") == "C1 is busy: nothing was sent."
          and {"send/3/retry", "send/3/edit"} <= set(keys) and "item/sent3" not in keys)
    check("Edit puts its words back in the box", text_of(end, "say") == "please refuse this" and "send/3" not in by_key(end))


def asking(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-14", "wait_s": 5},
        {"t": 1.5, "type": "mark", "name": "prompt"},
        {"t": 1.6, "type": "tap", "key": "opt/1"},
        {"t": 2.2, "type": "mark", "name": "pressed"},
        {"t": 2.4, "type": "tap", "key": "row/orchard/OR-16", "wait_s": 5},
        {"t": 3.4, "type": "tap", "key": "reply"},
        {"t": 3.5, "type": "type", "text": "Kilograms"},
        {"t": 4.0, "type": "key", "name": "Enter"},
        {"t": 4.6, "type": "mark", "name": "end"},
    ]
    prompt, pressed, end = run(port, tmp, "asking", events, "dark", ["prompt", "pressed"])
    keys = by_key(prompt)
    check("the prompt a task is at is a card with its options",
          text_of(prompt, "card/question") == "Do you want to proceed?" and {"opt/1", "opt/2", "opt/3"} <= set(keys))
    check("while it asks, the box says to answer the card", text_of(prompt, "hint").startswith("Answer the card above first"))
    check("a pressed option says so", text_of(pressed, "card/foot") == "Pressed 1 in its pane: the chat goes on when it does.")
    keys = by_key(end)
    check("the coordinator's question about a task is a card with an answer line", "card/ask" in keys and "reply" in keys)
    check("an answer sent shows under its question", any(t == "Sent" for t in texts(end)) and not text_of(end, "reply"))


if __name__ == "__main__":
    main()
