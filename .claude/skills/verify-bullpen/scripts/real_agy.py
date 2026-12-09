"""verify-bullpen's runs with a real Antigravity (`sandbox.py new --agy`): bullpen's panes are
windows of a tmux server of the run's own (tmux_rex.py, over the tests' fake `rex`), and `agy`
is the real one, logged in as the person, so the run's agents think and act for real.

What a run of this kind changes from the rule that a sandbox runs no agent, and why:

- `agy` runs with the person's HOME: its login is there, and a scratch HOME asks to log in
  again. Its conversations go in its own folder (`ANTIGRAVITY_APP_DATA_DIR`, the person's),
  which bullpen in the run reads too. Every other path variable stays the run's.
- Each `agy` started is logged (`fake/agy.log`); `claude` is still refused.
- Cleanup stops the tmux server and every process of the run, then deletes the run's
  conversations, those whose steps name the run's folder or one of them (a sub-agent's
  names its worker's), each by `agy conversations clean` (which refuses a list with one it
  never indexed in it, a `-p` run's or one stopped early, and leaves the folder of one it
  did) and then its folder. No other is touched.
"""

import json
import shutil
import subprocess
from pathlib import Path

SKILL = Path(__file__).resolve().parent
WRAPPER = """#!/bin/sh
printf '%s\\n' "$*" >> "{log}"
HOME="{home}" ANTIGRAVITY_APP_DATA_DIR="{data}" exec "{agy}" "$@"
"""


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
    (fake / "agy").write_text(WRAPPER.format(log=fake / "agy.log", home=base_env["HOME"],
                                             data=data_dir(base_env), agy=agy))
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
    if m.get("agy"):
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
    """The run's own conversations: new since launch, and their steps name the run's folder or
    one of the run's conversations (a sub-agent's names its worker's)."""
    brain = data_dir(base_env) / "brain"
    launch = d / "evidence" / "agy-brain-launch.json"
    known = set(json.loads(launch.read_text())) if launch.exists() else set()
    texts = {}
    for conv in sorted(brain.iterdir()) if brain.is_dir() else []:
        logs = conv / ".system_generated" / "logs"
        files = [p for p in (logs / "transcript.jsonl", logs / "transcript_full.jsonl") if p.exists()]
        if conv.name not in known and files:
            texts[conv.name] = "".join(p.read_text(errors="replace") for p in files)
    mine = {c for c, t in texts.items() if str(d) in t}
    while True:
        more = {c for c, t in texts.items() if c not in mine and any(m in t for m in mine)}
        if not more:
            return sorted(mine)
        mine |= more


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
