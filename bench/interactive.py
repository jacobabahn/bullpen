"""The benchmark's long-running programs: the board (in a pty, as text and as images) and bullpen
web (on its Unix socket). Each is started as a person starts it, then used, then left alone."""

import http.client
import json
import os
import signal
import socket
import subprocess
import threading
import time
import zlib
from pathlib import Path

from term import Term, cpu_ns, memory

HOST = "box.tail1.ts.net"
SENT = {"Host": "localhost", "X-Forwarded-Host": HOST, "X-Forwarded-Proto": "https", "X-Forwarded-For": "100.64.0.7",
        "Tailscale-User-Login": "me@example.com"}
STARTS, KEYS, IDLE = 12, 60, 4.0


def summary(values, scale=1.0):
    import bench
    return bench.summary(values, scale)


def merged(rounds):
    """{impl: {metric: [values]}} into the results' shape."""
    return {i: {m: summary(v) for m, v in row.items() if v} for i, row in rounds.items()}


def png_pixels(path):
    """A PNG's size and its unfiltered pixels (8-bit RGBA or RGB, as either program writes)."""
    data = Path(path).read_bytes()
    at, idat, head = 8, b"", None
    while at < len(data):
        n, kind = int.from_bytes(data[at:at + 4], "big"), data[at + 4:at + 8]
        body = data[at + 8:at + 8 + n]
        if kind == b"IHDR":
            head = body
        elif kind == b"IDAT":
            idat += body
        at += 12 + n
    w, h, bpp = int.from_bytes(head[:4], "big"), int.from_bytes(head[4:8], "big"), {6: 4, 2: 3}[head[9]]
    raw, stride, prev, out = zlib.decompress(idat), w * bpp, bytearray(w * bpp), bytearray()
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for x in range(stride):
            a, b = line[x - bpp] if x >= bpp else 0, prev[x]
            c = prev[x - bpp] if x >= bpp else 0
            if f == 1:
                line[x] = (line[x] + a) & 255
            elif f == 2:
                line[x] = (line[x] + b) & 255
            elif f == 3:
                line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        out += line
        prev = line
    return w, h, bpp, bytes(out)


def board_argv(d, fx):
    return [str(d / "target" / "bullpen-board"), "--dir", str(fx.dir), "--root", str(fx.proj), "--bullpen", str(d / "bin" / "bullpen")]


def bench_board(impls, fixtures, only):
    ref, out = next(iter(impls)), {}
    for which in ("small", "large"):
        fx = fixtures(which)
        for look in ("text", "image"):
            name = f"board, {look}, {which}"
            if only and not any(o in name for o in only):
                continue
            conf = fx.root / "xdg" / "bullpen" / "config.json"
            conf.parent.mkdir(parents=True, exist_ok=True)
            conf.write_text(json.dumps({"board_look": look, "board_motion": False}))
            rows = {i: {m: [] for m in ("first_frame_ms", "key_first_byte_ms", "key_ms", "key_bytes", "key_cpu_ms", "idle_cpu_ms_per_s", "rss_kb", "private_kb")}
                    for i in impls}
            bad = {}
            for n in range(STARTS):
                for i, d in impls.items() if n % 2 else reversed(impls.items()):
                    if i in bad:
                        continue
                    t = Term(board_argv(d, fx), fx.env(), fx.proj, graphics=look == "image")
                    try:
                        rows[i]["first_frame_ms"].append(t.first_frame() * 1e3)
                        if n >= 3:
                            continue
                        t.quiet(0.3, limit=3)
                        for k in range(KEYS):
                            before = cpu_ns(t.pid)
                            first, whole, got = t.key(b"j" if k % 20 < 10 else b"k", gap=0.04)
                            if not got:
                                continue
                            rows[i]["key_first_byte_ms"].append(first * 1e3)
                            rows[i]["key_ms"].append(whole * 1e3)
                            rows[i]["key_bytes"].append(got)
                            rows[i]["key_cpu_ms"].append((cpu_ns(t.pid) - before) / 1e6)
                        t.quiet(0.5, limit=3)
                        before = cpu_ns(t.pid)
                        t.quiet(IDLE, limit=IDLE, need=1 << 40)
                        rows[i]["idle_cpu_ms_per_s"].append((cpu_ns(t.pid) - before) / 1e6 / IDLE)
                        rss, private = memory(t.pid)
                        rows[i]["rss_kb"].append(rss)
                        rows[i]["private_kb"].append(private)
                    except (RuntimeError, OSError) as e:
                        bad[i] = str(e)[:200]
                    finally:
                        t.close()
            out[name] = merged({i: r for i, r in rows.items() if i not in bad}) | {i: {"error": e} for i, e in bad.items()}
            conf.unlink()
        name = f"board --render, {which}"
        if only and not any(o in name for o in only):
            continue
        times, pixels = {i: [] for i in impls}, {}
        for n in range(STARTS):
            for i, d in impls.items() if n % 2 else reversed(impls.items()):
                png = fx.root / f"{i}.png"
                at = time.perf_counter()
                subprocess.run([*board_argv(d, fx), "--render", str(png)], env=fx.env(), cwd=fx.proj, check=False,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                times[i].append((time.perf_counter() - at) * 1e3)
                if n == 0:
                    pixels[i] = png_pixels(png) if png.exists() else None
        out[name] = {}
        for i in impls:
            a, b = pixels[ref], pixels[i]
            row = {"wall_ms": summary(times[i]), "same": a == b}
            if a and b and a[:3] == b[:3]:
                diff = [abs(x - y) for x, y in zip(a[3], b[3]) if x != y]
                row["pixels_differ_pct"] = 100 * len(diff) / len(a[3])
                row["worst_pixel_diff"] = max(diff, default=0)
            out[name][i] = row
    return out


class Unix(http.client.HTTPConnection):
    def __init__(self, path):
        super().__init__("localhost", timeout=20)
        self.unix = str(path)

    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(20)
        self.sock.connect(self.unix)


def get(c, path):
    c.request("GET", path, headers=SENT)
    r = c.getresponse()
    body = r.read()
    return r.status, body


def event_latency(sock, fx, tries=15):
    """Seconds from a task file's change to the end of the `fleet` event that says it."""
    c = Unix(sock)
    c.request("GET", "/events", headers={**SENT, "Accept": "text/event-stream"})
    stream = c.getresponse()
    f, took = fx.dir / "tasks" / "BP-9.json", []
    whole, seen, more = b"", threading.Condition(), True

    def read():
        nonlocal whole
        while more:
            try:
                data = stream.read1(1 << 20)
            except (OSError, ValueError, AttributeError):
                return
            if not data:
                return
            with seen:
                whole += data
                seen.notify()
    threading.Thread(target=read, daemon=True).start()
    time.sleep(1)
    before = f.read_text()
    for n in range(tries):
        t = json.loads(before) | {"title": f"Changed title {n} of the benchmark"}
        tmp = f.with_name(".bench.tmp")
        tmp.write_text(json.dumps(t, indent=2) + "\n")
        want, at = t["title"].encode(), time.perf_counter()
        os.replace(tmp, f)
        with seen:
            if seen.wait_for(lambda: want in whole, timeout=5):
                took.append(time.perf_counter() - at)
            whole = b""
        time.sleep(0.35)
    f.write_text(before)
    more = False
    c.close()
    return took


def bench_web(impls, fixtures, only):
    ref, out = next(iter(impls)), {}
    for which in ("small", "large"):
        name = f"web, {which}"
        if only and not any(o in name for o in only):
            continue
        fx = fixtures(which)
        conf = fx.root / "xdg" / "bullpen" / "config.json"
        conf.parent.mkdir(parents=True, exist_ok=True)
        conf.write_text(json.dumps({"web_users": "me@example.com", "web_host": HOST}))
        (fx.fake / "tailscale").write_text("#!/bin/sh\necho '{}'\n")
        (fx.fake / "tailscale").chmod(0o755)
        fx.state.chmod(0o700)
        rows = {i: {m: [] for m in ("ready_ms", "fleet_ms", "page_ms", "requests_per_s", "event_ms", "idle_cpu_ms_per_s", "rss_kb",
                                    "private_kb")} for i in impls}
        bodies, bad = {}, {}
        for n in range(4):
            for i, d in impls.items() if n % 2 else reversed(impls.items()):
                sock = fx.state / "web.sock"
                sock.unlink(missing_ok=True)
                at = time.perf_counter()
                p = subprocess.Popen([str(d / "target" / "bullpen-web"), "--state", str(fx.state), "--bullpen", str(d / "bin" / "bullpen")],
                                     cwd=fx.proj, env=fx.env(), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
                try:
                    c = Unix(sock)
                    while True:
                        try:
                            status, body = get(c, "/api/fleet")
                            break
                        except OSError:
                            c.close()
                            if p.poll() is not None or time.perf_counter() - at > 10:
                                raise RuntimeError(f"it didn't serve (exit {p.poll()})") from None
                            time.sleep(0.0005)
                    if status != 200:
                        raise RuntimeError(f"/api/fleet answered {status}")
                    rows[i]["ready_ms"].append((time.perf_counter() - at) * 1e3)
                    time.sleep(1.5)
                    bodies.setdefault(i, tuple(get(c, u)[1] for u in ("/api/fleet", "/")))
                    for path, metric in (("/api/fleet", "fleet_ms"), ("/", "page_ms")):
                        for _ in range(200):
                            at = time.perf_counter()
                            get(c, path)
                            rows[i][metric].append((time.perf_counter() - at) * 1e3)
                    rows[i]["requests_per_s"].append(throughput(sock))
                    rows[i]["event_ms"] += [x * 1e3 for x in event_latency(sock, fx)]
                    time.sleep(1)
                    before = cpu_ns(p.pid)
                    time.sleep(IDLE)
                    rows[i]["idle_cpu_ms_per_s"].append((cpu_ns(p.pid) - before) / 1e6 / IDLE)
                    rss, private = memory(p.pid)
                    rows[i]["rss_kb"].append(rss)
                    rows[i]["private_kb"].append(private)
                except (RuntimeError, OSError, http.client.HTTPException) as e:
                    bad[i] = str(e)[:200]
                finally:
                    try:
                        os.killpg(p.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                    p.wait()
        out[name] = merged({i: r for i, r in rows.items() if i not in bad}) | {i: {"error": e} for i, e in bad.items()}
        for i in bodies:
            out[name][i]["same"] = same_fleet(bodies[i][0], bodies[ref][0]) and bodies[i][1] == bodies[ref][1]
        conf.unlink()
    return out


def same_fleet(a, b):
    """The same snapshot, but for what tells the time or numbers the snapshots."""
    def plain(x):
        if isinstance(x, dict):
            return {k: plain(v) for k, v in x.items() if k not in ("at", "seq", "version", "now")}
        return [plain(v) for v in x] if isinstance(x, list) else x
    try:
        return plain(json.loads(a)) == plain(json.loads(b))
    except ValueError:
        return False


def throughput(sock, clients=8, secs=1.5):
    done, stop = [0] * clients, time.perf_counter() + secs

    def run(n):
        c = Unix(sock)
        while time.perf_counter() < stop:
            get(c, "/api/fleet")
            done[n] += 1
        c.close()
    threads = [threading.Thread(target=run, args=(n,)) for n in range(clients)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    return sum(done) / secs
