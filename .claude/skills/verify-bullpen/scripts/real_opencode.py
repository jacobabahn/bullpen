"""verify-bullpen's runs with a real OpenCode (`sandbox.py new --opencode`): bullpen's panes are
windows of a tmux server of the run's own (tmux_rex.py, over the tests' fake `rex`, as for
`--agy`), and `opencode` is the real one, on a free model, so the run's agents think and act for
real.

Unlike `--agy`, nothing of the person's is used. The run's own, each in its sandbox:

- OpenCode's config (`XDG_CONFIG_HOME`, the run's settings folder), data, state and cache
  folders, its temporary folder (`TMPDIR`: what an agent writes for itself, a summary, goes
  there) and its shell daemon's sockets (`OPENCODE_PTY_SOCKET_DIR`, else
  `/tmp/opencode-pty-<uid>`, which the person's own share);
- its sessions, in bullpen's database in the run's state (`OPENCODE_DB`);
- its server: each agent runs its own (`--standalone`, which bullpen adds).

The free `opencode/...-free` models need no login. Its config sets that model, and no
update or sharing; `OPENCODE_DISABLE_AUTOUPDATE` says no update too, as the binary is the
person's. Each `opencode` started is logged (`fake/opencode.log`, one JSON argv a line).
`claude` and `agy` are still refused.

Cleanup stops the tmux server and keeps the run's database (`evidence/opencode.db`) and
OpenCode's logs (`evidence/opencode-log/`) before the sandbox goes.
"""

import json
import os
import shutil
import sqlite3
import sys
from pathlib import Path
from urllib.parse import quote

import real_agy

SKILL = Path(__file__).resolve().parent
MODEL = "opencode/deepseek-v4.1-flash-free"
WRAPPER = """#!/bin/sh
exec "{python}" "{script}" _opencode "{fake}" "$@"
"""
FOLDERS = {"XDG_DATA_HOME": "ocdata", "XDG_STATE_HOME": "ocstate", "XDG_CACHE_HOME": "occache", "TMPDIR": "tmp",
           "OPENCODE_PTY_SOCKET_DIR": "ocpty"}


def real_opencode(base_env):
    """The person's `opencode`: on their PATH, or where its installer puts it."""
    found = shutil.which("opencode", path=base_env.get("PATH", ""))
    if not found:
        installed = Path(base_env.get("HOME", "/")) / ".opencode" / "bin" / "opencode"
        found = str(installed) if os.access(installed, os.X_OK) else None
    return Path(found).resolve() if found else None


def setup(d, env, base_env, root, model=MODEL):
    """Point the run's Rex at tmux and its `opencode` at the real one, every folder of its the
    run's; what run.json keeps."""
    if not model.startswith("opencode/") or not model.endswith("-free"):
        raise SystemExit(f"sandbox.py: --opencode runs a free model (opencode/...-free), which needs no login: not {model}")
    oc = real_opencode(base_env)
    if not oc:
        raise SystemExit("sandbox.py: --opencode needs `opencode` on your PATH or in ~/.opencode/bin")
    s, fake = d / "sandbox", d / "sandbox" / "fake"
    (fake / "rex").unlink()
    (fake / "rex").symlink_to(SKILL / "tmux_rex.py")
    (fake / "opencode").write_text(WRAPPER.format(python=sys.executable, script=Path(__file__).resolve(), fake=fake))
    (fake / "opencode").chmod(0o755)
    (fake / "opencode.json").write_text(json.dumps({"opencode": str(oc)}) + "\n")
    for var, sub in FOLDERS.items():
        (s / sub).mkdir(mode=0o700)
        env[var] = str(s / sub)
    config = Path(env["XDG_CONFIG_HOME"]) / "opencode"
    config.mkdir(parents=True, exist_ok=True)
    (config / "opencode.json").write_text(json.dumps({"$schema": "https://opencode.ai/config.json", "model": model,
                                                      "autoupdate": False, "share": "disabled"}, indent=2) + "\n")
    env.update({"FAKE_REX": str(root / "target" / "fake-rex"), "REX_TMUX": str(s / "tmux.sock"),
                "OPENCODE_DISABLE_AUTOUPDATE": "1", "OPENCODE_DB": str(Path(env["BULLPEN_STATE"]) / "opencode" /
                                                                       "opencode.db")})
    return {"opencode": str(oc), "model": model}


def paths(m, paths):
    """The path variables doctor holds to the sandbox: OpenCode's folders too."""
    return [*paths, *(k for k in (*FOLDERS, "OPENCODE_DB") if m.get("opencode"))]


def sessions(db):
    """Every session in a database: its ID, parent, folder and title, read-only."""
    if not Path(db).exists():
        return []
    con = sqlite3.connect(f"file:{quote(str(db))}?mode=ro", uri=True)
    try:
        rows = con.execute("SELECT id, parent_id, directory, title FROM session_v2 ORDER BY id").fetchall()
    finally:
        con.close()
    return [dict(zip(("id", "parent", "directory", "title"), r)) for r in rows]


def cleanup(d, m):
    """Stop the tmux server; keep the run's database and OpenCode's logs as evidence."""
    env = m["env"]
    if Path(env["REX_TMUX"]).exists():
        real_agy.tmux(env, "kill-server")
    ev = d / "evidence"
    db = Path(env["OPENCODE_DB"])
    for f in (db, db.with_name(db.name + "-wal"), db.with_name(db.name + "-shm")):
        if f.exists():
            shutil.copy(f, ev / f.name)
    logs = Path(env["XDG_DATA_HOME"]) / "opencode" / "log"
    if logs.is_dir():
        shutil.copytree(logs, ev / "opencode-log", dirs_exist_ok=True)
    found = sessions(ev / db.name)
    (ev / "opencode-sessions.json").write_text(json.dumps(found, indent=2) + "\n")
    return found


def wrapped(fake, argv):
    """The run's `opencode`: log its arguments, then run the real one with them."""
    cfg = json.loads((fake / "opencode.json").read_text())
    with (fake / "opencode.log").open("a") as f:
        f.write(json.dumps(argv) + "\n")
    os.execve(cfg["opencode"], [cfg["opencode"], *argv], dict(os.environ))


if __name__ == "__main__" and sys.argv[1:2] == ["_opencode"]:
    wrapped(Path(sys.argv[2]), sys.argv[3:])
