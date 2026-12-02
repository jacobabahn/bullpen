#!/usr/bin/env python3
"""bullpen desktop, checked headless (docs/desktop.md): it starts the stand-in server
(standin.py), runs the app's debug build with Rune's headless tooling (`--realtime`, so
its network threads run on the wall clock; `--script` presses rows and lines; `--tree`
dumps the element tree), and checks what the trees say. No screenshots, never the real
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


def run(port, tmp, name, events, theme, marks):
    script = tmp / f"{name}.json"
    script.write_text(json.dumps({"events": events}))
    tree = tmp / f"{name}.tree.json"
    args = [str(APP), "--realtime", "--script", str(script), "--tree", str(tree), "--size", "1180x760", "--theme", theme]
    if marks:
        args += ["--tree-at", ",".join(f"mark:{m}" for m in marks)]
    env = dict(os.environ, BULLPEN_DESKTOP_SERVER=f"http://127.0.0.1:{port}")
    out = subprocess.run(args, env=env, capture_output=True, text=True, timeout=120)
    if out.returncode != 0:
        raise SystemExit(f"{name}: the app exited {out.returncode}\n{out.stderr[-2000:]}")
    trees = [json.loads((tmp / f"{name}.tree.{i}.json").read_text()) for i in range(len(marks))]
    return trees + [json.loads(tree.read_text())]


def by_key(tree):
    return {e["key"]: e for e in tree["elements"] if e.get("key")}


def texts(tree):
    return [e["text"] for e in tree["elements"] if e.get("text")]


def under(tree, key):
    path = by_key(tree)[key]["path"]
    return [e for e in tree["elements"] if e["path"].startswith(path)]


def state_of(tree, row):
    words = [e["text"] for e in under(tree, row) if e.get("text")]
    return words[1] if len(words) > 1 else None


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
        finally:
            standin.kill()
            standin.wait()
            log.close()
        heard = (tmp / "standin.log").read_text().splitlines()[1:]
        check("it only ever GETs", bool(heard) and all(line.startswith("GET ") for line in heard))
        check("it watches the open task as its worker, from the chat's cursor",
              any("watch=orchard/OR-12/worker&cursor=1000&transcript=t1" in line for line in heard))
    if FAILED:
        raise SystemExit(f"{len(FAILED)} failed")


def light(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-12", "wait_s": 5},
        {"t": 0.9, "type": "mark", "name": "opened"},
        {"t": 2.6, "type": "tap", "key": "line", "wait_s": 3},
        {"t": 2.9, "type": "mark", "name": "tools"},
        {"t": 3.1, "type": "drag", "key": "item/said28", "to": "item/said99", "dur": 0.4},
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
    check("the header says what's open", by_key(opened)["head/under"]["text"] == "OR-12 · Working · orchard")
    check("the chat's last page is read", "item/said13" in keys and "item/said12" not in keys)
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
    (end,) = run(port, tmp, "dark", events, "dark", [])
    keys = by_key(end)
    check("the dark side is themes.css's", keys["side"].get("fill") == "#1d221fff")
    check("a coordinator's chat opens from its row", keys["head/under"]["text"].startswith("c1 · Working"))
    check("scrolled to the top, it loads the items before", "item/brief" in keys and "item/said0" in keys and "chat/earlier" not in keys)


if __name__ == "__main__":
    main()
