"""verify-bullpen's runs with a real Antigravity (`sandbox.py new --agy`): bullpen's panes are
windows of a tmux server of the run's own (tmux_rex.py, over the tests' fake `rex`), and `agy`
is the real one, logged in as the person, so the run's agents think and act for real.

What a run of this kind changes from the rule that a sandbox runs no agent, and why:

- `agy` runs with the person's HOME: its login is there, and a scratch HOME asks to log in
  again. Its conversations go in its own folder (`ANTIGRAVITY_APP_DATA_DIR`, the person's),
  which bullpen in the run reads too. Every other path variable stays the run's.
- Each `agy` started is logged (`fake/agy.log`), and each prompt it was given, whole, is one
  line of `fake/agy-prompts.jsonl`: an argument's, or a headless one's stdin (a tour's).
  `claude` is still refused.
- Cleanup stops the tmux server and every process of the run, then deletes the conversations
  the run started (`conversations`), each by `agy conversations clean` (which refuses a list
  with one it never indexed in it, a `-p` run's or one stopped early, and leaves the folder
  of one it did) and then its folder. No other is touched.
"""

import contextlib
import json
import os
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import quote

SKILL = Path(__file__).resolve().parent
WRAPPER = """#!/bin/sh
exec "{python}" "{script}" _agy "{fake}" "$@"
"""
PROMPTS = ("-p", "--print", "--prompt", "-i", "--prompt-interactive")


def real_agy(base_env):
    found = shutil.which("agy", path=base_env.get("PATH", ""))
    return Path(found).resolve() if found else None


def data_dir(base_env):
    return Path(base_env.get("HOME", "/")) / ".gemini" / "antigravity-cli"


def setup(d, env, base_env, root):
    """Point the run's Rex at tmux and its `agy` at the real one; the env to keep."""
    agy = real_agy(base_env)
    if not agy:
        raise SystemExit("sandbox.py: --agy needs Antigravity's `agy` on your PATH")
    fake = d / "sandbox" / "fake"
    (fake / "rex").unlink()
    (fake / "rex").symlink_to(SKILL / "tmux_rex.py")
    (fake / "agy").write_text(WRAPPER.format(python=sys.executable, script=Path(__file__).resolve(), fake=fake))
    (fake / "agy.json").write_text(json.dumps({"agy": str(agy), "home": base_env["HOME"],
                                               "data": str(data_dir(base_env))}) + "\n")
    (fake / "agy").chmod(0o755)
    env.update({"FAKE_REX": str(root / "target" / "fake-rex"), "REX_TMUX": str(d / "sandbox" / "tmux.sock"),
                "ANTIGRAVITY_APP_DATA_DIR": str(data_dir(base_env))})
    brain = data_dir(base_env) / "brain"
    known = sorted(p.name for p in brain.iterdir()) if brain.is_dir() else []
    (d / "evidence" / "agy-brain-launch.json").write_text(json.dumps(known) + "\n")
    return {"agy": str(agy)}


def isolated_paths(m, paths):
    """The path variables doctor holds to the sandbox: all but the conversations' folder."""
    return [k for k in paths if not (m.get("agy") and k == "ANTIGRAVITY_APP_DATA_DIR")]


def rex_ok(m, root, rex):
    if m.get("agy") or m.get("opencode"):
        return rex == (SKILL / "tmux_rex.py").resolve()
    return rex == (root / "target" / "fake-rex").resolve()


def tmux(env, *a):
    return subprocess.run(["tmux", "-S", env["REX_TMUX"], *a], text=True, capture_output=True,
                          stdin=subprocess.DEVNULL)


def panes(env):
    out = tmux(env, "list-windows", "-a", "-F", "#{window_name} #{pane_pid} #{pane_current_command}").stdout
    return [line for line in out.splitlines() if not line.startswith("base ")]


def screen(env, block, keys=()):
    """What the person sees in a pane, after pressing keys there (tmux key names)."""
    for k in keys:
        tmux(env, "send-keys", "-t", f"rex:={block}", k)
    return tmux(env, "capture-pane", "-p", "-J", "-t", f"rex:={block}").stdout


def conversations(d, base_env):
    """The run's own conversations, new since launch: those it started, whose workspace is in its
    sandbox (one with no database, whose first request is in the log of the `agy` it started),
    and their sub-agents, whose first step is a message from one of them. One that only talks
    about the run isn't one."""
    data = data_dir(base_env)
    launch = d / "evidence" / "agy-brain-launch.json"
    known = set(json.loads(launch.read_text())) if launch.exists() else set()
    sandbox = d / "sandbox"
    roots = {str(sandbox), str(sandbox.resolve())}
    firsts = {}
    for conv in sorted((data / "brain").iterdir()) if (data / "brain").is_dir() else []:
        log = conv / ".system_generated" / "logs" / "transcript.jsonl"
        if conv.name not in known and log.exists():
            with log.open(errors="replace") as f:
                line = f.readline()
            with contextlib.suppress(ValueError):
                firsts[conv.name] = json.loads(line)
    record = sandbox / "fake" / "agy-prompts.jsonl"
    lines = record.read_text(errors="replace").splitlines() if record.exists() else []
    started = {json.loads(line).strip() for line in lines if line.strip()}
    mine = {c for c, step in firsts.items()
            if started_in(data / "conversations" / f"{c}.db", step, roots, started)}
    while True:
        more = {c for c, step in firsts.items() if c not in mine and sender(step) in mine}
        if not more:
            return sorted(mine)
        mine |= more


def started_in(db, step, roots, started):
    """Whether a conversation's workspace, from its database, is under one of roots; with no
    database, whether its first step's request is one of the prompts the run gave (started),
    whole, a tour's with the `/plan ` its `--mode plan` shows it with."""
    if not db.exists():
        found = re.search(r"<USER_REQUEST>\n(.*?)\n</USER_REQUEST>", step.get("content", ""), re.S)
        if step.get("type") != "USER_INPUT" or not found or not found[1].strip():
            return False
        return any(asked.strip() in started for asked in (found[1], found[1].removeprefix("/plan ")))
    try:
        con = sqlite3.connect(f"file:{quote(str(db))}?mode=ro&immutable=1", uri=True)
        try:
            blobs = [row[0] for row in con.execute("SELECT data FROM trajectory_metadata_blob")]
        finally:
            con.close()
    except sqlite3.Error:
        return False
    return any(f"file://{quote(r)}/".encode() in b for r in roots for b in blobs if isinstance(b, bytes))


def sender(step):
    """The conversation a sub-agent's first step is a message from, or None."""
    if step.get("type") != "SYSTEM_MESSAGE":
        return None
    found = re.search(r"\[Message\][^\n]*? sender=([0-9a-f-]{36}) ", step.get("content", ""))
    return found and found[1]


def cleanup(d, m, base_env):
    """Stop the tmux server and delete the run's conversations; what was deleted."""
    env = m["env"]
    if Path(env["REX_TMUX"]).exists():
        tmux(env, "kill-server")
    mine = conversations(d, base_env)
    for conv in mine:
        (d / "evidence" / "agy").mkdir(exist_ok=True)
        logs = data_dir(base_env) / "brain" / conv / ".system_generated" / "logs" / "transcript_full.jsonl"
        if logs.exists():
            shutil.copy(logs, d / "evidence" / "agy" / f"{conv}.jsonl")
    for conv in mine:
        subprocess.run([m["agy"], "conversations", "clean", "--yes", conv], env={**base_env}, text=True,
                       capture_output=True, stdin=subprocess.DEVNULL)
        shutil.rmtree(data_dir(base_env) / "brain" / conv, ignore_errors=True)
    left = set(conversations(d, base_env)) & set(mine)
    (d / "evidence" / "agy-conversations.json").write_text(json.dumps({"deleted": mine, "left": sorted(left)}) + "\n")
    return mine, sorted(left)


def prompts_in(argv):
    """The prompts an agy command line gives, each whole."""
    found = []
    for i, arg in enumerate(argv):
        flag, eq, value = arg.partition("=")
        if flag in PROMPTS and (eq or i + 1 < len(argv)):
            found.append(value if eq else argv[i + 1])
    return found


def wrapped(fake, argv):
    """The run's `agy`: log its arguments and its prompts, then run the real one with them. A
    headless one with no prompt argument reads its prompt from stdin, which is kept for it."""
    cfg = json.loads((fake / "agy.json").read_text())
    with (fake / "agy.log").open("a") as f:
        f.write(" ".join(argv) + "\n")
    asked = prompts_in(argv)
    headless = any(a == "--output-format" or a.startswith("--output-format=") for a in argv)
    if not asked and headless and stat.S_ISFIFO(os.fstat(0).st_mode):
        given = sys.stdin.buffer.read()
        with tempfile.TemporaryFile() as kept:
            kept.write(given)
            kept.seek(0)
            os.dup2(kept.fileno(), 0)
        asked = [given.decode(errors="replace")]
    with (fake / "agy-prompts.jsonl").open("a") as f:
        f.writelines(json.dumps(p) + "\n" for p in asked)
    os.execve(cfg["agy"], [cfg["agy"], *argv],
              {**os.environ, "HOME": cfg["home"], "ANTIGRAVITY_APP_DATA_DIR": cfg["data"]})


if __name__ == "__main__" and sys.argv[1:2] == ["_agy"]:
    wrapped(Path(sys.argv[2]), sys.argv[3:])
