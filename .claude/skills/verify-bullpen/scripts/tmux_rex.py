#!/usr/bin/env python3
"""verify-bullpen's Rex for a real agent (`sandbox.py new --agy`): the tests' fake `rex` keeps
the sessions, windows and blocks as always, and every block made with a command also gets a
window of a tmux server of the run's own (its socket in the sandbox), running that command
for real. What a pane does is tmux's: typing (`send`, `send-key`), reading (`capture`, `format`),
whether it's open (`block inspect`), closing it, and its process (`block call ... process`).
`program_status` isn't there (as on a Rex older than 1.0.1): bullpen reads the screen. A
window runs its command through a file (`_exec`): tmux takes a command of at most about 16 KB,
and a coordinator's first message is its guide.

Never a Rex: not the person's, not a scratch server. Its environment says where things are:
FAKE_REX (the fake), REX_TMUX (the socket).
"""

import json
import os
import subprocess
import sys
from pathlib import Path

FAKE = os.environ["FAKE_REX"]
SOCK = os.environ["REX_TMUX"]
KEYS = {"enter": "Enter", "esc": "Escape", "escape": "Escape", "up": "Up", "down": "Down", "left": "Left",
        "right": "Right", "space": "Space", "tab": "Tab", "shift+tab": "BTab", "backspace": "BSpace"}


def tmux(*a, check=False):
    return subprocess.run(["tmux", "-S", SOCK, *a], text=True, capture_output=True, check=check,
                          stdin=subprocess.DEVNULL)


def fake(a):
    return subprocess.run([FAKE, *a], text=True, capture_output=True, stdin=subprocess.DEVNULL)


def passthrough(p):
    sys.stdout.write(p.stdout)
    sys.stderr.write(p.stderr)
    sys.exit(p.returncode)


def opt(a, flag):
    return a[a.index(flag) + 1] if flag in a else None


def window(block):
    """tmux's name for a block's window: the block's own ID."""
    out = tmux("list-windows", "-a", "-F", "#{window_id} #{window_name}").stdout
    for row in out.splitlines():
        wid, _, name = row.partition(" ")
        if name == block:
            return wid
    return None


def ensure_server():
    if tmux("has-session", "-t", "rex").returncode != 0:
        tmux("new-session", "-d", "-s", "rex", "-x", "160", "-y", "50", "-n", "base", check=True)
        tmux("set-option", "-g", "history-limit", "20000")
        tmux("set-option", "-g", "remain-on-exit", "off")


def open_window(block, argv, cwd, env):
    ensure_server()
    flags = ["new-window", "-d", "-t", "rex", "-n", block]
    if cwd:
        flags += ["-c", cwd]
    for e in [*env, f"REX_BLOCK={block}"]:
        flags += ["-e", e]
    spec = Path(os.environ["FAKE_DIR"]) / "argv" / f"{block}.json"
    spec.parent.mkdir(exist_ok=True)
    spec.write_text(json.dumps(argv))
    tmux(*flags, "--", sys.executable, os.path.abspath(__file__), "_exec", str(spec), check=True)
    with open(Path(os.environ["FAKE_DIR"]) / "panes.log", "a") as f:
        f.write(json.dumps({"block": block, "argv": argv, "cwd": cwd}) + "\n")


def after_dashes(a):
    return a[a.index("--") + 1:] if "--" in a else []


def envs(a):
    return [a[i + 1] for i, x in enumerate(a) if x == "--env" and i + 1 < len(a)]


def blocks_in(out):
    try:
        v = json.loads(out)
    except ValueError:
        return []
    found = v.get("block_ids") or []
    if v.get("block_id"):
        found.append(v["block_id"])
    for w in v.get("initial_windows") or []:
        found += w.get("block_ids") or []
    return found


def terminal_in(v):
    """The terminal options (command, cwd, env) somewhere in an API call's arguments."""
    if isinstance(v, dict):
        if isinstance(v.get("command"), list) and v.get("command"):
            return v
        for x in v.values():
            t = terminal_in(x)
            if t:
                return t
    if isinstance(v, list):
        for x in v:
            t = terminal_in(x)
            if t:
                return t
    return None


def made(a):
    """`run`, `split`, `new`: the fake's block, and a window running the command."""
    p = fake(a)
    blocks = blocks_in(p.stdout) if p.returncode == 0 else []
    argv = after_dashes(a)
    if blocks and argv:
        open_window(blocks[0], argv, opt(a, "-c"), envs(a))
    passthrough(p)


def api(a):
    p = fake(a)
    rest = a[2:]
    if rest and rest[0] == "-s":
        rest = rest[2:]
    args = json.loads(rest[1]) if len(rest) > 1 else {}
    t = terminal_in(args)
    blocks = blocks_in(p.stdout) if p.returncode == 0 else []
    if t and blocks:
        env = [f"{k}={v}" for k, v in (t.get("env") or {}).items()]
        open_window(blocks[0], t["command"], t.get("cwd"), env)
    passthrough(p)


def key(k):
    k = k.lower()
    if k in KEYS:
        return KEYS[k]
    if k.startswith("alt+"):
        return "M-" + k[4:]
    if k.startswith("ctrl+"):
        return "C-" + k[5:]
    return k


def capture(block, vt, live=False):
    w = window(block)
    if not w:
        return None
    flags = ["capture-pane", "-p", "-J", "-t", w]
    if not live:
        flags += ["-S", "-"]
    if vt:
        flags.append("-e")
    return tmux(*flags).stdout


def gone(block):
    sys.stderr.write(f'Error: block target "{block}" not found\n')
    sys.exit(3)


def pane_process(block):
    w = window(block)
    if not w:
        gone(block)
    pid = tmux("display-message", "-p", "-t", w, "#{pane_pid}").stdout.strip()
    try:
        argv = Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0")
        exe = os.readlink(f"/proc/{pid}/exe")
    except OSError:
        gone(block)
    child = {"pid": int(pid), "name": Path(exe).name, "path": exe, "argv0": argv[0].decode(errors="replace")}
    print(json.dumps({"child": child, "foreground": child}))
    sys.exit(0)


def main():
    a = sys.argv[1:]
    if a[:1] == ["_exec"]:
        argv = json.loads(Path(a[1]).read_text())
        os.execvp(argv[0], argv)
    if not a:
        passthrough(fake(a))
    first = a[0]
    two = a[:2]
    if "--help" in (a[:a.index("--")] if "--" in a else a):
        passthrough(fake(a))
    if first in ("run", "split", "new"):
        made(a)
    if two == ["api", "call"]:
        api(a)
    if first == "send":
        b = opt(a, "-b")
        fake(a)
        w = window(b)
        if not w:
            sys.exit("rex: couldn't send to the block")
        tmux("send-keys", "-t", w, "-l", "--", a[-1], check=True)
        sys.exit(0)
    if first == "send-key":
        b = opt(a, "-b")
        fake(a)
        w = window(b)
        if not w:
            sys.exit("rex: couldn't press a key in the block")
        for k in a[a.index(b) + 1:]:
            tmux("send-keys", "-t", w, key(k), check=True)
        sys.exit(0)
    if first == "capture":
        text = capture(opt(a, "-b"), "--format=vt" in a)
        if text is None:
            gone(opt(a, "-b"))
        sys.stdout.write(text)
        sys.exit(0)
    if two == ["block", "call"] and a[-1] == "process":
        pane_process(opt(a, "-b"))
    if two == ["block", "call"] and a[-1] == "program_status":
        sys.exit("rex: no such method")
    if two == ["block", "call"] and "format" in a:
        text = capture(opt(a, "-b"), json.loads(a[-1]).get("format") == "vt")
        if text is None:
            gone(opt(a, "-b"))
        print(json.dumps({"content": text}))
        sys.exit(0)
    if two == ["block", "inspect"]:
        b = a[2]
        if not window(b) and os.environ.get("REX_BLOCK") != b:
            gone(b)
        passthrough(fake(a))
    if two == ["block", "close"]:
        w = window(a[2])
        if w:
            tmux("kill-window", "-t", w)
        passthrough(fake(a))
    passthrough(fake(a))


if __name__ == "__main__":
    main()
