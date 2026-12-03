"""What bullpen desktop's headless checks share (check.py, check_tour.py): starting the stand-in
server (standin.py), running the app's debug build against it with Rune's headless tooling and
reading the element trees it dumps, the POSTs the stand-in heard, and saying what passed. No
screenshots, never the real server.
"""

import json
import os
import socket
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
APP = HERE.parent / "target" / "debug" / "bullpen-desktop"


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def start_standin(port, log, *more):
    proc = subprocess.Popen([sys.executable, "-I", str(HERE / "standin.py"), str(port), *more], stdout=log, stderr=subprocess.STDOUT)
    for _ in range(50):
        try:
            socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
            return proc
        except OSError:
            time.sleep(0.1)
    proc.kill()
    raise SystemExit("the stand-in didn't start")


def run(port, tmp, name, events, theme, marks, more=(), settings=None, size="1180x760"):
    script = tmp / f"{name}.json"
    script.write_text(json.dumps({"events": events}))
    tree = tmp / f"{name}.tree.json"
    args = [str(APP), "--realtime", "--script", str(script), "--tree", str(tree), "--size", size, "--theme", theme, *more]
    if marks:
        args += ["--tree-at", ",".join(f"mark:{m}" for m in marks)]
    home = str(tmp / "settings" / (settings or name))
    env = dict(os.environ, BULLPEN_DESKTOP_SERVER=f"http://127.0.0.1:{port}", HOME=home, XDG_CONFIG_HOME=home, APPDATA=home)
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


def label_of(tree, key):
    return by_key(tree).get(key, {}).get("label")


def text_of(tree, key):
    return by_key(tree).get(key, {}).get("text")


def by_key(tree):
    """What's drawn, by its key: not what's on its way out."""
    return {e["key"]: e for e in tree["elements"] if e.get("key") and not e.get("exiting")}


def texts(tree):
    return [e["text"] for e in tree["elements"] if e.get("text")]


def under(tree, key):
    path = by_key(tree)[key]["path"]
    return [e for e in tree["elements"] if e["path"].startswith(path) and not e.get("exiting")]


def state_of(tree, row):
    """A row's state, as its mark says it ("working: Working")."""
    marks = [e["label"] for e in under(tree, row) if e.get("key") == "row:mark"]
    return marks[0].split(": ", 1)[1] if marks else None


def mark_of(tree, row):
    marks = [e["label"] for e in under(tree, row) if e.get("key") == "row:mark"]
    return marks[0].split(": ", 1)[0] if marks else None


def keyed(tree, row, key):
    """The text of what's keyed `key` in a row."""
    found = [e.get("text") for e in under(tree, row) if e.get("key") == f"row:{key}"]
    return found[0] if found else None


FAILED = []


def check(what, ok):
    print(("ok    " if ok else "FAIL  ") + what)
    if not ok:
        FAILED.append(what)


def own_standin(tmp, name, *more):
    port = free_port()
    log = open(tmp / f"{name}.log", "w")
    return port, log, start_standin(port, log, *more)
