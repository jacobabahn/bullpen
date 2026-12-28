#!/usr/bin/env python3
"""verify-bullpen's harness: a bullpen of its own, driven the way a person drives it, that
never touches the person's bullpen.

    sandbox.py new [--board] [--agy|--opencode]   build, then make a run: prints its ID (real_agy.py, real_opencode.py)
    sandbox.py doctor RUN                 is this run worth driving? (read-only)
    sandbox.py bp RUN [--stdin F] [--cwd D] -- ARGS   bullpen ARGS in the run (logged as evidence)
    sandbox.py run RUN [--cwd D] -- CMD   any command in the run's environment (a worker's commit)
    sandbox.py web RUN start|stop         `bullpen web` and the stand-in for `tailscale serve`
    sandbox.py browser RUN -- STEPS       drive the page in headless Chromium (browser.js)
    sandbox.py board RUN [--size CxR] -- KEYS   `bullpen board` in a terminal of its own
    sandbox.py t3 RUN start|stop          the fake T3's server (`t3 serve`), with bullpen as its ACP provider
    sandbox.py acp RUN [--session S] [--cancel-after N] [--answer C] -- TEXT  `bullpen acp` as T3 runs it: TEXT typed in a thread
    sandbox.py settle RUN [--secs N]      wait until bullpen's background jobs (a mirror, an accept) are done
    sandbox.py save RUN NAME PATH         copy a file of the sandbox into the evidence
    sandbox.py procs RUN [--save NAME]    the run's processes and the ports they listen on
    sandbox.py pane RUN [BLOCK [KEYS]]    --agy, --opencode: the panes, or one's screen after pressing KEYS
    sandbox.py cleanup RUN                stop what the run started, remove the sandbox, keep evidence/

A run is $BULLPEN_VERIFY_DIR/<id> (default /tmp/bullpen-verify/<id>): sandbox/ (the state,
settings, home, fakes and project; cleanup removes it), evidence/ (kept), run.json.
"""

import argparse
import contextlib
import fcntl
import importlib.util
import json
import os
import re
import secrets
import select
import shutil
import signal
import socket
import struct
import subprocess
import sys
import termios
import threading
import time
from pathlib import Path

import real_agy
import real_opencode

BASE_ENV = dict(os.environ)
SKILL = Path(__file__).resolve().parent.parent
ROOT = SKILL.parent.parent.parent
BULLPEN = ROOT / "bin" / "bullpen"
BASE = Path(os.environ.get("BULLPEN_VERIFY_DIR") or "/tmp/bullpen-verify").expanduser().resolve()
SOCKET_LIMIT = 103
MARK = "BULLPEN_VERIFY_RUN"
LOGIN = "verify@example.com"
BROWSER_KEPT = ("PATH", "HOME", "LANG", "TERM", "USER", "LOGNAME", "TZ", "TMPDIR", "XDG_CACHE_HOME")
KEPT = ("PATH", "LANG", "TERM", "COLORTERM", "USER", "LOGNAME", "SHELL", "TZ", "TMPDIR", "BULLPEN_VERIFY_DIR")
PATHS = ("BULLPEN_STATE", "XDG_CONFIG_HOME", "HOME", "FAKE_DIR", "T3CODE_HOME", "CLAUDE_CONFIG_DIR",
         "BULLPEN_CLAUDE_TMP", "ANTIGRAVITY_APP_DATA_DIR")
FAKE_TAILSCALE = """#!/bin/sh
if [ "$*" = "serve status --json" ]; then echo '{}'; exit 0; fi
echo "verify-bullpen's tailscale: nothing to do for $*" >&2
exit 1
"""
NO_AGENT = """#!/bin/sh
if [ "$*" = "--version" ]; then exit 1; fi  # doctor asks every agent it uses
echo "$(basename "$0") $*" >> "$FAKE_DIR/refused.log"
echo "verify-bullpen: no real $(basename "$0") in a sandbox: $*" >&2
exit 1
"""
AGENTS = ("claude", "agy", "codex")


def die(msg):
    sys.exit(f"sandbox.py: {msg}")


def run_dir(rid):
    d = BASE / rid
    if not (d / "run.json").exists():
        die(f"no run {rid} in {BASE}")
    return d


def meta(d):
    return json.loads((d / "run.json").read_text())


def save_meta(d, m):
    (d / "run.json").write_text(json.dumps(m, indent=2) + "\n")


def is_worktree():
    return (ROOT / ".git").is_file()


def build(board):
    """The worktree's command line, bullpen web and the fakes, as tests/run.py builds them;
    and the board, with --board."""
    spec = importlib.util.spec_from_file_location("bullpen_tests_run", ROOT / "tests" / "run.py")
    runner = importlib.util.module_from_spec(spec)
    sys.path.insert(0, str(ROOT / "tests"))
    spec.loader.exec_module(runner)
    runner.build()
    os.environ.clear()
    os.environ.update(BASE_ENV)
    if board:
        p = subprocess.run([str(ROOT / "blood" / "build"), "bullpen-board"], cwd=ROOT,
                           stdin=subprocess.DEVNULL, text=True, capture_output=True)
        if p.returncode != 0:
            die(f"the board didn't build:\n{p.stdout}{p.stderr}")


def sandbox_env(d, board):
    s, fake = d / "sandbox", d / "sandbox" / "fake"
    env = {k: v for k, v in BASE_ENV.items() if k in KEPT or k.startswith("LC_")}
    env.update({
        "BULLPEN_VERIFY_DIR": str(BASE),
        MARK: str(d), "BULLPEN_STATE": str(s / "state"), "XDG_CONFIG_HOME": str(s / "xdg"), "HOME": str(s / "home"),
        "BULLPEN_REX": str(fake / "rex"), "BULLPEN_GH": str(fake / "gh"), "BULLPEN_T3": str(fake / "t3"),
        "BULLPEN_BOARD": str(board), "BULLPEN_NO_BUILD": "1", "FAKE_DIR": str(fake), "REX_BLOCK": "me",
        "T3CODE_HOME": str(s / "t3home"), "CLAUDE_CONFIG_DIR": str(s / "claude"), "BULLPEN_CLAUDE_TMP": str(s / "ctmp"),
        "ANTIGRAVITY_APP_DATA_DIR": str(s / "antigravity"), "PATH": f"{fake}:{BASE_ENV.get('PATH', '')}",
        "GIT_AUTHOR_NAME": "Verify", "GIT_AUTHOR_EMAIL": LOGIN,
        "GIT_COMMITTER_NAME": "Verify", "GIT_COMMITTER_EMAIL": LOGIN,
        "GIT_CONFIG_GLOBAL": str(s / "home" / ".gitconfig"),
    })
    return env


def make_fakes(fake, board):
    fake.mkdir(parents=True)
    for name in ("rex", "gh", "t3"):
        (fake / name).symlink_to(ROOT / "target" / f"fake-{name}")
    (fake / "tailscale").write_text(FAKE_TAILSCALE)
    (fake / "tailscale").chmod(0o755)
    for name in AGENTS:
        (fake / name).write_text(NO_AGENT)
        (fake / name).chmod(0o755)
    if not board.exists():
        board.write_text("#!/bin/sh\n")
        board.chmod(0o755)


def make_project(repo, env):
    def git(*a):
        subprocess.run(["git", "-C", str(repo), *a], check=True, env=env, capture_output=True)
    subprocess.run(["git", "init", "-q", "-b", "main", str(repo)], check=True, env=env)
    (repo / "README").write_text("hi\n")
    git("add", ".")
    git("commit", "-qm", "init")


def cmd_new(a):
    if not is_worktree():
        die(f"{ROOT} is a checkout of its own, maybe the bullpen that runs you: verify from a git worktree")
    rid = a.id or f"{time.strftime('%m%d-%H%M%S')}-{secrets.token_hex(2)}"
    d = BASE / rid
    sock = d / "sandbox" / "state" / "web.sock"
    if len(str(sock).encode()) > SOCKET_LIMIT:
        die(f"the run's socket would be {sock} ({len(str(sock).encode())} bytes), over the {SOCKET_LIMIT} a "
            f"Unix socket's path may have on a Mac: set BULLPEN_VERIFY_DIR to a shorter folder (the default is "
            f"/tmp/bullpen-verify)")
    build(a.board)
    if d.exists():
        die(f"{d} is there already")
    s = d / "sandbox"
    for sub in ("state", "xdg", "home", "t3home", "claude", "ctmp", "antigravity"):
        (s / sub).mkdir(parents=True)
    (s / "state").chmod(0o700)
    (d / "evidence").mkdir()
    board = ROOT / "target" / "blood" / "bullpen-board" if a.board else s / "fake" / "bullpen-board"
    make_fakes(s / "fake", board)
    env = sandbox_env(d, board)
    make_project(s / "proj", env)
    if a.agy and a.opencode:
        die("a run has one real agent: --agy or --opencode")
    extra = real_agy.setup(d, env, BASE_ENV, ROOT) if a.agy else {}
    if a.opencode:
        extra = real_opencode.setup(d, env, BASE_ENV, ROOT, a.model or real_opencode.MODEL)
    save_meta(d, {"id": rid, "root": str(ROOT), "commit": git_head(), "made": now(), "env": env,
                  "project": str(s / "proj"), "procs": [], "cleaned": None, **extra})
    snapshot(d, "launch")
    print(rid)
    print(f"run: {d}\nproject: {s / 'proj'}\nevidence: {d / 'evidence'}", file=sys.stderr)


def git_head():
    return subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True, capture_output=True).stdout.strip()


def now():
    return time.strftime("%Y-%m-%dT%H:%M:%S%z")


def cmd_bp(a):
    d = run_dir(a.run)
    m = meta(d)
    args = a.args[1:] if a.args[:1] == ["--"] else a.args
    stdin = Path(a.stdin).read_text() if a.stdin else None
    cwd = a.cwd or m["project"]
    p = subprocess.run([str(BULLPEN), *args], cwd=cwd, env=m["env"], input=stdin, text=True, capture_output=True,
                       timeout=a.timeout)
    record = {"at": now(), "argv": ["bullpen", *args], "cwd": cwd, "exit": p.returncode, "stdout": p.stdout,
              "stderr": p.stderr}
    with (d / "evidence" / "commands.jsonl").open("a") as f:
        f.write(json.dumps(record) + "\n")
    sys.stdout.write(p.stdout)
    sys.stderr.write(p.stderr)
    sys.exit(p.returncode)


def cmd_run(a):
    """Any command in the run's environment (a worker's git commit, say), in the project or --cwd."""
    m = meta(run_dir(a.run))
    args = a.args[1:] if a.args[:1] == ["--"] else a.args
    if not args:
        die("run what? sandbox.py run RUN [--cwd DIR] -- COMMAND...")
    sys.exit(subprocess.run(args, cwd=a.cwd or m["project"], env=m["env"]).returncode)


def spawn(d, name, argv, cwd=None):
    """Start a process of the run in a session of its own, its output in sandbox/<name>.out."""
    m = meta(d)
    out = (d / "sandbox" / f"{name}.out").open("ab")
    p = subprocess.Popen(argv, cwd=cwd or m["project"], env=m["env"], stdin=subprocess.DEVNULL, stdout=out,
                         stderr=subprocess.STDOUT, start_new_session=True)
    m["procs"].append({"name": name, "pid": p.pid, "argv": argv, "at": now()})
    save_meta(d, m)
    return p


def stop(d, names):
    m = meta(d)
    for proc in [p for p in m["procs"] if p["name"] in names]:
        kill_group(proc["pid"])
        m["procs"].remove(proc)
    save_meta(d, m)


def kill_group(pid, wait=5):
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(pid, sig)
        except ProcessLookupError:
            return
        end = time.monotonic() + wait
        while time.monotonic() < end:
            try:
                os.killpg(pid, 0)
            except ProcessLookupError:
                return
            time.sleep(0.05)


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_for(test, secs, what, proc=None, out=None):
    """Wait until test() holds; give up at once if proc (started with its output in out) exits."""
    end = time.monotonic() + secs
    while time.monotonic() < end:
        if test():
            return
        if proc is not None and proc.poll() is not None:
            said = out.read_text(errors="replace").strip().splitlines() if out and out.exists() else []
            die(f"{what} didn't happen: it exited ({proc.returncode})" + (f", saying: {said[-1]}" if said else ""))
        time.sleep(0.1)
    die(f"{what} didn't happen in {secs}s")


def cmd_web(a):
    d = run_dir(a.run)
    if a.action == "stop":
        return stop(d, ("web", "proxy"))
    m = meta(d)
    if any(p["name"] == "web" and alive_pid(p["pid"]) for p in m["procs"]):
        die("bullpen web is running in this run already")
    m["procs"] = [p for p in m["procs"] if p["name"] not in ("web", "proxy") or alive_pid(p["pid"])]
    save_meta(d, m)
    stop(d, ("proxy",))
    m = meta(d)
    port = free_port()
    bp(m, "config", "--global", "--web-users", LOGIN, "--web-host", "127.0.0.1", "--web-port", str(port))
    sock = Path(m["env"]["BULLPEN_STATE"]) / "web.sock"
    sock.unlink(missing_ok=True)
    out = d / "sandbox" / "web.out"
    web = spawn(d, "web", [str(BULLPEN), "web"])
    wait_for(sock.exists, 20, f"bullpen web's socket ({sock})", web, out)
    spawn(d, "proxy", [sys.executable, str(Path(__file__).resolve()), "_proxy", str(sock), str(port)])
    m = meta(d)
    m["web"] = {"port": port, "url": f"http://127.0.0.1:{port}/", "socket": str(sock)}
    save_meta(d, m)
    try:
        wait_for(lambda: page_answers(port), 20, f"the page on port {port}", web, out)
    except SystemExit:
        stop(d, ("proxy",))
        raise
    print(m["web"]["url"])


def bp(m, *args):
    p = subprocess.run([str(BULLPEN), *args], cwd=m["project"], env=m["env"], text=True, capture_output=True)
    if p.returncode != 0:
        die(f"bullpen {' '.join(args)} failed: {p.stderr}")
    return p.stdout


def page_answers(port):
    try:
        with socket.create_connection(("127.0.0.1", port), timeout=5) as s:
            s.sendall(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            return s.recv(64).startswith(b"HTTP/1.1 200")
    except OSError:
        return False


STRIPPED = ("host", "connection", "keep-alive", "proxy-connection", "tailscale-user-login", "tailscale-user-name",
            "tailscale-funnel-request", "x-forwarded-host", "x-forwarded-proto", "x-forwarded-for")


def proxied_head(head, port):
    """The request's head as `tailscale serve` passes it to the socket."""
    lines = head.decode("latin-1").split("\r\n")
    kept = [l for l in lines[1:] if l and l.split(":", 1)[0].strip().lower() not in STRIPPED]
    added = ["Host: localhost", f"X-Forwarded-Host: 127.0.0.1:{port}", "X-Forwarded-Proto: https",
             "X-Forwarded-For: 127.0.0.1", f"Tailscale-User-Login: {LOGIN}", "Connection: close"]
    return ("\r\n".join([lines[0], *kept, *added]) + "\r\n\r\n").encode("latin-1")


def pump(src, dst):
    try:
        while True:
            data = src.recv(65536)
            if not data:
                break
            dst.sendall(data)
    except OSError:
        pass
    for s in (src, dst):
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass


def serve_one(client, sock_path, port):
    buf = b""
    while b"\r\n\r\n" not in buf:
        data = client.recv(65536)
        if not data:
            return client.close()
        buf += data
    head, rest = buf.split(b"\r\n\r\n", 1)
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
        server.connect(sock_path)
    except OSError:
        client.sendall(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        return client.close()
    server.sendall(proxied_head(head, port) + rest)
    threading.Thread(target=pump, args=(client, server), daemon=True).start()
    pump(server, client)
    client.close()
    server.close()


def cmd_proxy(a):
    """The stand-in for `tailscale serve`: 127.0.0.1:PORT to the socket, with the headers it adds."""
    port = int(a.port)
    with socket.create_server(("127.0.0.1", port)) as srv:
        while True:
            client, _ = srv.accept()
            threading.Thread(target=serve_one, args=(client, a.socket, port), daemon=True).start()


def playwright_core():
    spec = importlib.util.spec_from_file_location("bullpen_page_run", ROOT / "tests" / "page" / "run.py")
    page_run = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(page_run)
    return page_run.playwright()


def cmd_browser(a):
    d = run_dir(a.run)
    m = meta(d)
    if "web" not in m:
        die(f"bullpen web isn't running in this run: sandbox.py web {a.run} start")
    core, node = playwright_core(), shutil.which("node")
    if not core or not node:
        die("the browser needs node and playwright-core (tests/page/run.py's: BULLPEN_PLAYWRIGHT, or node_modules)")
    steps = a.steps[1:] if a.steps[:1] == ["--"] else a.steps
    env = {k: v for k, v in BASE_ENV.items() if k in BROWSER_KEPT or k.startswith(("LC_", "PLAYWRIGHT_"))}
    env.update({MARK: str(d), "BULLPEN_PLAYWRIGHT_CORE": str(core)})
    p = subprocess.run([node, str(SKILL / "scripts" / "browser.js"), m["web"]["url"], str(d / "evidence"), *steps],
                       env=env)
    sys.exit(p.returncode)


KEYS = {"<enter>": "\r", "<esc>": "\x1b", "<up>": "\x1b[A", "<down>": "\x1b[B", "<ctrl-c>": "\x03", "<tab>": "\t",
        "<space>": " "}


class Screen:
    """Enough of a terminal to read what the board drew: the cursor moves and the text."""

    def __init__(self, cols, rows):
        self.cols, self.rows = cols, rows
        self.cells = [[" "] * cols for _ in range(rows)]
        self.r = self.c = 0

    def feed(self, text):
        i = 0
        while i < len(text):
            ch = text[i]
            if ch == "\x1b":
                i = self.escape(text, i)
                continue
            if ch == "\r":
                self.c = 0
            elif ch == "\n":
                self.r = min(self.r + 1, self.rows - 1)
            elif ch >= " ":
                if self.c < self.cols:
                    self.cells[self.r][self.c] = ch
                self.c += 1
            i += 1

    def escape(self, text, i):
        if text.startswith("\x1b]", i):
            ends = [e for e in (text.find("\x07", i), text.find("\x1b\\", i)) if e >= 0]
            return min(ends) + (1 if min(ends) == text.find("\x07", i) else 2) if ends else len(text)
        m = re.compile(r"\x1b\[([?0-9;]*)([@-~])").match(text, i)
        if not m:
            return i + 2
        params, final = m.group(1), m.group(2)
        nums = [int(n) if n.isdigit() else 0 for n in params.lstrip("?").split(";")] if params else []
        if final in "Hf":
            self.r = max((nums[0] if nums else 1) - 1, 0) % self.rows
            self.c = max((nums[1] if len(nums) > 1 else 1) - 1, 0)
        elif final == "J" and (nums[:1] in ([2], [3])):
            self.cells = [[" "] * self.cols for _ in range(self.rows)]
        elif final == "K":
            for c in range(self.c, self.cols):
                self.cells[self.r][c] = " "
        return m.end()

    def text(self):
        return "\n".join("".join(row).rstrip() for row in self.cells).rstrip()


def read_pty(fd, screen, secs):
    end = time.monotonic() + secs
    while time.monotonic() < end:
        if select.select([fd], [], [], max(0.0, end - time.monotonic()))[0]:
            try:
                data = os.read(fd, 65536)
            except OSError:
                return
            if not data:
                return
            screen.feed(data.decode("utf-8", "replace"))


def cmd_board(a):
    """`bullpen board` in a terminal of its own: press KEYS (a character each, <enter>, <down>,
    <wait:SECS>...), then print what it shows."""
    import pty
    d = run_dir(a.run)
    m = meta(d)
    cols, rows = (int(n) for n in a.size.split("x"))
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(m["project"])
        os.execve(str(BULLPEN), [str(BULLPEN), "board"], {**m["env"], "TERM": "xterm-256color"})
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    screen = Screen(cols, rows)
    try:
        read_pty(fd, screen, 1.5)
        for key in (a.keys[1:] if a.keys[:1] == ["--"] else a.keys):
            wait = re.fullmatch(r"<wait:([0-9.]+)>", key)
            if wait:
                read_pty(fd, screen, float(wait.group(1)))
                continue
            os.write(fd, KEYS.get(key, key).encode())
            read_pty(fd, screen, 0.4)
        read_pty(fd, screen, 1.0)
        print(screen.text())
    finally:
        os.kill(pid, signal.SIGKILL)
        os.waitpid(pid, 0)
        os.close(fd)


def cmd_t3(a):
    d = run_dir(a.run)
    if a.action == "stop":
        return stop(d, ("t3",))
    m = meta(d)
    userdata = Path(m["env"]["T3CODE_HOME"]) / "userdata"
    runtime, settings = userdata / "server-runtime.json", userdata / "settings.json"
    if not settings.exists():
        userdata.mkdir(parents=True, exist_ok=True)
        provider = {"driver": "acpRegistry", "enabled": True,
                    "config": {"commandPath": str(BULLPEN), "commandArgs": ["acp"]}}
        settings.write_text(json.dumps({"providerInstances": {"bullpenHere": provider}}))
    spawn(d, "t3", [m["env"]["BULLPEN_T3"], "serve"])
    wait_for(runtime.exists, 10, "the fake T3's server")
    print(runtime.read_text().strip())


def acp(d, m, *messages, cancel_after=None, answer=None):
    """Each message to `bullpen acp`, as T3 sends them: the next once the one before is answered,
    and its input kept open until the last is, as T3 keeps it while a run goes on. With answer,
    a question the run asks (`elicitation/create`) is answered with that choice, as the person
    presses its button in T3; without it, the question stays open."""
    p = subprocess.Popen([str(BULLPEN), "acp"], cwd=m["project"], env=m["env"], stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    out = []
    timer = threading.Timer(300, p.kill)
    timer.start()
    if cancel_after is not None:
        sid = messages[-1]["params"]["sessionId"]
        cancel = {"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": sid}}
        def stop():
            with contextlib.suppress(OSError, ValueError):
                p.stdin.write(json.dumps(cancel) + "\n")
                p.stdin.flush()
        threading.Timer(cancel_after, stop).start()
    try:
        for msg in messages:
            p.stdin.write(json.dumps({"jsonrpc": "2.0", **msg}) + "\n")
            p.stdin.flush()
            for line in p.stdout:
                if line.startswith("{"):
                    out.append(json.loads(line))
                    if out[-1].get("method") == "elicitation/create" and answer:
                        reply = {"jsonrpc": "2.0", "id": out[-1]["id"],
                                 "result": {"action": "accept", "content": {"decision": answer}}}
                        p.stdin.write(json.dumps(reply) + "\n")
                        p.stdin.flush()
                    if out[-1].get("id") == msg.get("id") and ("result" in out[-1] or "error" in out[-1]):
                        break
        p.stdin.close()
        p.stdout.read()
        err = p.stderr.read()
        p.wait()
    finally:
        timer.cancel()
    with (d / "evidence" / "acp.jsonl").open("a") as f:
        f.write(json.dumps({"at": now(), "sent": list(messages), "said": out, "exit": p.returncode,
                            "stderr": err}) + "\n")
    if p.returncode != 0:
        die(f"bullpen acp failed: {err}")
    return out


def cmd_acp(a):
    """`bullpen acp` as T3 runs it: a session (a new one, or --session), then TEXT as the
    person's prompt in it; prints the session and what bullpen said back."""
    d = run_dir(a.run)
    m = meta(d)
    sid = a.session or acp(d, m, {"id": 1, "method": "session/new",
                                  "params": {"cwd": m["project"], "mcpServers": []}})[0]["result"]["sessionId"]
    print(f"session: {sid}")
    if not a.text:
        return
    prompt = [{"type": "text", "text": f"<user_request>\n{' '.join(a.text)}\n</user_request>"}]
    sent = {"id": 2, "method": "session/prompt", "params": {"sessionId": sid, "prompt": prompt}}
    for msg in acp(d, m, sent, cancel_after=a.cancel_after, answer=a.answer):
        update = msg.get("params", {}).get("update", {})
        if update.get("sessionUpdate") == "agent_message_chunk":
            print(update["content"]["text"])
        elif msg.get("method") == "elicitation/create":
            print(f"asks: {msg['params'].get('message')}")
        elif "result" in msg:
            print(f"stop: {msg['result'].get('stopReason')}")


def cmd_save(a):
    d = run_dir(a.run)
    src = Path(a.path)
    if not src.is_absolute():
        src = d / "sandbox" / src
    if d / "sandbox" not in src.resolve().parents:
        die(f"{src} isn't in this run's sandbox")
    dst = d / "evidence" / a.name
    shutil.copyfile(src, dst)
    print(dst)


def marked_pids(d):
    """Every process carrying this run's mark in its environment: what the run started."""
    want = f"{MARK}={d}".encode()
    if Path("/proc/self/environ").exists():
        found = []
        for p in Path("/proc").iterdir():
            if p.name.isdigit():
                try:
                    if want in (p / "environ").read_bytes().split(b"\0"):
                        found.append(int(p.name))
                except OSError:
                    pass
        return sorted(found)
    out = subprocess.run(["ps", "-A", "-E", "-ww", "-o", "pid=,command="], text=True, capture_output=True).stdout
    return sorted(int(l.split()[0]) for l in out.splitlines() if f" {want.decode()} " in f"{l} ")


def described(pids):
    out = []
    for pid in pids:
        p = subprocess.run(["ps", "-o", "pid=,pgid=,command=", "-p", str(pid)], text=True, capture_output=True)
        if p.stdout.strip():
            out.append(p.stdout.strip())
    return out


def listening(pids=None):
    """The TCP ports listened on: by these processes, or by any of the machine's."""
    argv = ["lsof", "-nP", "-iTCP", "-sTCP:LISTEN", "-Fpcn"]
    if pids is not None:
        if not pids:
            return []
        argv[1:1] = ["-a", "-p", ",".join(map(str, pids))]
    out = subprocess.run(argv, text=True, capture_output=True).stdout
    ports, pid, command = set(), None, ""
    for line in out.splitlines():
        if line.startswith("p"):
            pid = line[1:]
        elif line.startswith("c"):
            command = line[1:]
        elif line.startswith("n"):
            ports.add(f"{line[1:]} (pid {pid}, {command})")
    return sorted(ports)


def address(port):
    return port.split(" ", 1)[0]


def snapshot(d, name):
    pids = marked_pids(d)
    sock = Path(meta(d)["env"]["BULLPEN_STATE"]) / "web.sock"
    snap = {"at": now(), "processes": described(pids), "ports": listening(pids), "machine_ports": listening(),
            "web_socket": sock.exists()}
    (d / "evidence" / f"procs-{name}.json").write_text(json.dumps(snap, indent=2) + "\n")
    return snap


def cmd_procs(a):
    d = run_dir(a.run)
    snap = snapshot(d, a.save) if a.save else None
    pids = marked_pids(d)
    print(f"processes of run {a.run}: {len(pids)}")
    for line in (snap["processes"] if snap else described(pids)):
        print(f"  {line}")
    ports = snap["ports"] if snap else listening(pids)
    print(f"TCP ports they listen on: {len(ports)}")
    for p in ports:
        print(f"  {p}")


def pgid(pid):
    try:
        return os.getpgid(pid)
    except ProcessLookupError:
        return None


def jobs(d):
    """The run's processes that aren't the ones it started itself (web, proxy, t3) or theirs,
    nor its panes' tmux and what runs in them (a real agent): the jobs bullpen left running in
    the background (a mirror, an auto-accept)."""
    m = meta(d)
    own = {p["pid"] for p in m["procs"]}
    panes = tmux_server(m)
    return [pid for pid in marked_pids(d)
            if pgid(pid) not in own and pid != os.getpid() and not (panes and panes in ancestors(pid))]


def tmux_server(m):
    """The pid of a --agy or --opencode run's tmux server, or None."""
    sock = m["env"].get("REX_TMUX")
    if not sock or not Path(sock).exists():
        return None
    out = real_agy.tmux(m["env"], "display-message", "-p", "#{pid}").stdout.strip()
    return int(out) if out.isdigit() else None


def ancestors(pid):
    """pid and the processes it descends from."""
    found = []
    while pid and pid not in found:
        found.append(pid)
        p = subprocess.run(["ps", "-o", "ppid=", "-p", str(pid)], text=True, capture_output=True).stdout.strip()
        pid = int(p) if p.isdigit() else None
    return found


def cmd_settle(a):
    d = run_dir(a.run)
    end = time.monotonic() + a.secs
    while jobs(d):
        if time.monotonic() > end:
            print("\n".join(described(jobs(d))))
            die(f"bullpen's background jobs were still running after {a.secs}s")
        time.sleep(0.1)
    print("settled: no background jobs running")


def check(ok, name, text, failed):
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {text}")
    if not ok:
        failed.append(name)


def stale_builds():
    """What isn't built from the worktree's source as it is, by the stamps tests/support.py reads."""
    code = ("import json, support; print(json.dumps([n for n, ok in (('bullpen', support.cli_built()), "
            "('bullpen web', support.web_built()), ('the fakes', support.fakes_built())) if not ok]))")
    p = subprocess.run([sys.executable, "-c", code], cwd=ROOT / "tests", env=BASE_ENV, text=True,
                       capture_output=True)
    return json.loads(p.stdout) if p.returncode == 0 else [f"the build check ({p.stderr.strip()})"]


def cmd_doctor(a):
    d = run_dir(a.run)
    m = meta(d)
    env, failed = m["env"], []
    check(m["cleaned"] is None, "run", f"{d}" + (f", cleaned up {m['cleaned']}" if m["cleaned"] else ""), failed)
    real = (Path(BASE_ENV.get("HOME", "/")) / ".local" / "state" / "bullpen").resolve()
    outside = [k for k in real_opencode.paths(m, real_agy.isolated_paths(m, PATHS))
               if d / "sandbox" not in Path(env[k]).resolve().parents]
    check(not outside, "isolation", f"state, settings, home and fakes all under {d / 'sandbox'}"
          if not outside else f"outside the sandbox: {', '.join(outside)}", failed)
    check(Path(env["BULLPEN_STATE"]).resolve() != real and "REX_SESSION" not in env, "not yours",
          f"BULLPEN_STATE isn't {real}, no REX_SESSION", failed)
    fake_rex = Path(env["BULLPEN_REX"]).resolve()
    check(real_agy.rex_ok(m, ROOT, fake_rex), "fake rex", str(fake_rex), failed)
    if m.get("opencode"):
        check(bool(m.get("model", "").endswith("-free")), "opencode", f"{m['opencode']} on the free {m.get('model')}",
              failed)
    stale = stale_builds()
    check(not stale, "build", "bullpen, bullpen web and the fakes are built from the worktree's source as it is"
          if not stale else f"{', '.join(stale)} not built from the source as it is: run `sandbox.py new` again",
          failed)
    check(Path(m["project"], ".git").is_dir(), "project", m["project"], failed)
    refused = Path(env["FAKE_DIR"]) / "refused.log"
    tried = refused.read_text().splitlines() if refused.exists() else []
    check(not tried, "agents", "no agent program was asked for" if not tried
          else f"bullpen ran an agent, which a sandbox refuses: {tried[-1]} (sandbox/fake/refused.log)", failed)
    web_doctor(d, m, failed)
    procs = described(marked_pids(d))
    print(f"info processes of the run: {len(procs)}")
    for line in procs:
        print(f"       {line}")
    sys.exit(1 if failed else 0)


def web_doctor(d, m, failed):
    if "web" not in m:
        print("info bullpen web: not started (sandbox.py web RUN start)")
        return
    alive = {p["name"]: alive_pid(p["pid"]) for p in m["procs"]}
    check(alive.get("web") and alive.get("proxy"), "bullpen web", f"web {alive.get('web')}, proxy {alive.get('proxy')}",
          failed)
    sock = Path(m["web"]["socket"])
    check(sock.exists() and sock.stat().st_mode & 0o777 == 0o600, "socket", f"{sock}, 0600", failed)
    ours = [p for p in m["procs"] if p["name"] == "proxy"]
    port = m["web"]["port"]
    owned = any(address(l) == f"127.0.0.1:{port}" for l in listening([p["pid"] for p in ours]))
    check(owned and page_answers(port), "port", f"127.0.0.1:{port} is the run's proxy's, and the page answers",
          failed)


def alive_pid(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def cmd_cleanup(a):
    d = run_dir(a.run)
    m = meta(d)
    snapshot(d, "before-cleanup")
    if m.get("agy"):
        deleted, left = real_agy.cleanup(d, m, BASE_ENV)
        print(f"agy conversations of the run deleted: {len(deleted)}, left: {len(left)}")
    if m.get("opencode"):
        found = real_opencode.cleanup(d, m)
        print(f"opencode sessions of the run kept in evidence/opencode.db: {len(found)}")
    for proc in m["procs"]:
        kill_group(proc["pid"])
    for pid in marked_pids(d):
        if pid != os.getpid():
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
    time.sleep(0.5)
    for pid in marked_pids(d):
        if pid != os.getpid():
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
    shutil.rmtree(d / "sandbox", ignore_errors=True)
    m["procs"], m["cleaned"] = [], now()
    save_meta(d, m)
    after = snapshot(d, "after-cleanup")
    launch = json.loads((d / "evidence" / "procs-launch.json").read_text())
    before = {address(p) for p in launch["machine_ports"]}
    new_ports = [p for p in after["machine_ports"] if address(p) not in before]
    print(f"processes left: {len(after['processes'])}, ports left: {len(after['ports'])}")
    print(f"ports listened on now and not at launch, by anyone on this machine: {len(new_ports)}")
    for p in new_ports:
        print(f"  {p}")
    print(f"sandbox removed; evidence kept: {d / 'evidence'}")
    for f in sorted((d / "evidence").iterdir()):
        print(f"  {f.name}")
    sys.exit(1 if after["processes"] or after["ports"] else 0)


def cmd_pane(a):
    m = meta(run_dir(a.run))
    if not (m.get("agy") or m.get("opencode")):
        die("pane is for a run made with --agy or --opencode")
    print("\n".join(real_agy.panes(m["env"])) if not a.block else real_agy.screen(m["env"], a.block, a.keys), end="\n")


def parser():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    new = sub.add_parser("new")
    new.add_argument("--id")
    new.add_argument("--board", action="store_true")
    new.add_argument("--agy", action="store_true")
    new.add_argument("--opencode", action="store_true")
    new.add_argument("--model", help="--opencode: its model, a free one (default " + real_opencode.MODEL + ")")
    sub.add_parser("doctor").add_argument("run")
    b = sub.add_parser("bp")
    b.add_argument("run")
    b.add_argument("--stdin")
    b.add_argument("--cwd")
    b.add_argument("--timeout", type=float, default=120)
    b.add_argument("args", nargs="*")
    r = sub.add_parser("run")
    r.add_argument("run")
    r.add_argument("--cwd")
    r.add_argument("args", nargs="*")
    for name in ("web", "t3"):
        s = sub.add_parser(name)
        s.add_argument("run")
        s.add_argument("action", choices=("start", "stop"))
    ac = sub.add_parser("acp")
    ac.add_argument("run")
    ac.add_argument("--session")
    ac.add_argument("--cancel-after", type=float, help="seconds after TEXT to stop the run, as T3's stop does")
    ac.add_argument("--answer", help="the choice to press on a question the run asks (accept, yes, no, ...)")
    ac.add_argument("text", nargs="*")
    br = sub.add_parser("browser")
    br.add_argument("run")
    br.add_argument("steps", nargs="*")
    bo = sub.add_parser("board")
    bo.add_argument("run")
    bo.add_argument("--size", default="60x30")
    bo.add_argument("keys", nargs="*")
    sv = sub.add_parser("save")
    for name in ("run", "name", "path"):
        sv.add_argument(name)
    st = sub.add_parser("settle")
    st.add_argument("run")
    st.add_argument("--secs", type=float, default=30)
    pr = sub.add_parser("procs")
    pr.add_argument("run")
    pr.add_argument("--save")
    sub.add_parser("cleanup").add_argument("run")
    pa = sub.add_parser("pane")
    pa.add_argument("run")
    pa.add_argument("block", nargs="?")
    pa.add_argument("keys", nargs="*")
    px = sub.add_parser("_proxy")
    px.add_argument("socket")
    px.add_argument("port")
    return p


def main():
    a = parser().parse_args()
    {"new": cmd_new, "doctor": cmd_doctor, "bp": cmd_bp, "run": cmd_run, "acp": cmd_acp, "web": cmd_web, "browser": cmd_browser,
     "board": cmd_board, "t3": cmd_t3, "save": cmd_save, "procs": cmd_procs, "settle": cmd_settle, "cleanup": cmd_cleanup, "pane": cmd_pane,
     "_proxy": cmd_proxy}[a.cmd](a)


if __name__ == "__main__":
    main()
