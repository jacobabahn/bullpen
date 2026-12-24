#!/usr/bin/env python3
"""bullpen's benchmark: one or more builds of it, side by side, as the programs a person runs.

    python3 bench/bench.py --impl rust=DIR --impl blood=DIR --out bench/results/NAME.json
    python3 bench/bench.py --impl rust=DIR --only cli --runs 10      # quick, one part
    python3 bench/bench.py --show bench/results/NAME.json            # the table again

DIR is a checkout with target/bullpen, target/bullpen-board and target/bullpen-web built for
release. The first --impl is the reference: its bullpen and its fakes make the fixture, and every
other is compared with it. Nothing is timed by the program itself and nothing here knows what
language it is in, so the same run measures any implementation. docs/experiments/blood.md says how
to read the numbers.

The rules it holds to:
- Runs of the implementations are interleaved, in an order that turns round each time, so a busy
  moment falls on each alike. Medians, with the 10th and 90th percentile.
- State is SETTLE seconds old before it's read: bullpen keeps nothing of a file newer than two.
- A command's output is compared with the reference's first. One that differs is marked and its
  time isn't a result: fast and wrong is wrong.
- The 1-minute load is noted at the start and the end; over --max-load it refuses to start.
"""

import argparse
import contextlib
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fixture import Fixture  # noqa: E402
import interactive  # noqa: E402

CLI = [
    ("start-up (_nop)", "small", ["_nop"], False),
    ("--help", "small", ["--help"], False),
    ("ls", "small", ["ls"], False),
    ("ls --all", "small", ["ls", "--all"], False),
    ("show BP-5", "small", ["show", "BP-5"], False),
    ("config", "small", ["config"], False),
    ("news", "small", ["news", "--recent"], False),
    ("diff --stat", "small", ["diff", "BP-9", "--stat"], False),
    ("check", "small", ["check"], False),
    ("prompt-free guide", "small", ["guide"], False),
    ("ls, 1000 tasks", "large", ["ls"], False),
    ("ls --all --json, 1000 tasks", "large", ["ls", "--all", "--json"], False),
    ("repos --json, 9 repos", "large", ["repos", "--json"], False),
    ("stats, 1000 tasks", "large", ["stats"], False),
    ("note (writes)", "small", ["note", "BP-9", "a note from the benchmark"], True),
    ("model (writes)", "small", ["model", "BP-11", "opus"], True),
    ("add (writes)", "small", ["add", "Bench task", "--brief", "A brief."], True),
    ("later (writes)", "small", ["later", "An idea from the benchmark"], True),
]
SETTLE = 4
MORE_IS_BETTER = ("requests_per_s",)
FIXTURES = {"small": {"tasks": 30}, "large": {"tasks": 1000, "extra": 8}}


def summary(values, scale=1.0):
    v = sorted(x * scale for x in values)
    at = lambda q: v[min(len(v) - 1, int(q * len(v)))]  # noqa: E731
    return {"median": statistics.median(v), "p10": at(0.1), "p90": at(0.9), "min": v[0], "n": len(v)}


def normal(text, fx, state):
    """What a command said, without what differs between two runs of one program."""
    text = text.replace(str(state), "<state>").replace(str(fx.state), "<state>").replace(str(fx.root), "<tmp>")
    text = re.sub(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?([+-]\d\d:\d\d)?", "<time>", text)
    text = re.sub(r"\bBP-\d{2,}\b", "BP-n", text)
    return re.sub(r"\bL\d+\b", "Ln", text)


def once(argv, cwd, env):
    """Run it with its output thrown away: wall seconds, CPU seconds."""
    null = os.open(os.devnull, os.O_RDWR)
    try:
        at = time.perf_counter()
        pid = os.posix_spawn(argv[0], argv, env, file_actions=[(os.POSIX_SPAWN_DUP2, null, n) for n in (0, 1, 2)])
        _, _, used = os.wait4(pid, 0)
        return time.perf_counter() - at, used.ru_utime + used.ru_stime
    finally:
        os.close(null)


def peak_kb(argv, cwd, env):
    """Its peak resident memory, through `time`, whose own few MB are the floor."""
    p = subprocess.run(["/usr/bin/time", "-f", "%M", *argv], cwd=cwd, env=env, stdout=subprocess.DEVNULL,
                       stderr=subprocess.PIPE, stdin=subprocess.DEVNULL, text=True)
    return int(p.stderr.strip().splitlines()[-1])


def bench_cli(impls, fixtures, runs, only, direct=()):
    out = {}
    ref = next(iter(impls))
    for name, which, args, writes in CLI:
        if only and not any(o in name for o in only):
            continue
        fx = fixtures(which)
        states = {i: fx.copy_state(f"{i}-{hashlib.sha1(name.encode()).hexdigest()[:6]}") if writes else fx.state for i in impls}
        argv = {i: [str(d / ("target" if i in direct else "bin") / "bullpen"), *args] for i, d in impls.items()}
        said, row = {}, {}
        os.chdir(fx.proj)
        for i in impls:
            p = subprocess.run(argv[i], cwd=fx.proj, env=fx.env(states[i]), capture_output=True, text=True, stdin=subprocess.DEVNULL)
            said[i] = (p.returncode, normal(p.stdout, fx, states[i]), normal(p.stderr, fx, states[i]))
            row[i] = {"exit": p.returncode, "same": said[i] == said[ref], "peak_kb": peak_kb(argv[i], fx.proj, fx.env(states[i]))}
        wall, cpu = {i: [] for i in impls}, {i: [] for i in impls}
        order = list(impls)
        for n in range(runs + 5):
            for i in order if n % 2 else reversed(order):
                w, c = once(argv[i], fx.proj, fx.env(states[i]))
                if n >= 5:
                    wall[i].append(w)
                    cpu[i].append(c)
        for i in impls:
            row[i] |= {"wall_ms": summary(wall[i], 1e3), "cpu_ms": summary(cpu[i], 1e3)}
        out[name] = row
        show_row(name, row, "wall_ms", ref)
    return out


def sizes(impls):
    out = {}
    for i, d in impls.items():
        out[i] = {}
        for p in ("bullpen", "bullpen-board", "bullpen-web"):
            f = d / "target" / p
            if f.exists():
                stripped = subprocess.run(["strip", "-o", "/dev/stdout", str(f)], capture_output=True).stdout
                out[i][p] = {"bytes": f.stat().st_size, "stripped": len(stripped),
                             "sha256": hashlib.sha256(f.read_bytes()).hexdigest()}
    return out


def value(v, metric):
    x = v.get(metric)
    return x["median"] if isinstance(x, dict) else x


def show_row(name, row, metric, ref):
    base = value(row[ref], metric) if ref in row else None
    cells = []
    for i, v in row.items():
        x = value(v, metric)
        if x is None:
            cells.append(f"{i} {v.get('error', 'not measured')}")
            continue
        spread = f" ({v[metric]['p10']:.2f}–{v[metric]['p90']:.2f})" if isinstance(v.get(metric), dict) else ""
        better = x / base if base and metric in MORE_IS_BETTER else base / x if base and x else 0
        ratio = f" {better:.2f}x" if i != ref and better else ""
        cells.append(f"{i} {x:.2f}{spread}{ratio}" + ("" if v.get("same", True) else " DIFFERS"))
    print(f"  {name:<34} {metric:<14} " + "  |  ".join(cells), flush=True)


def markdown(r):
    """The results as a page's tables: each measurement's median, and how the others compare with the first."""
    impls = list(r["impls"])
    ref = impls[0]
    lines = []
    for part in ("cli", "board", "web"):
        if not r.get(part):
            continue
        lines += [f"### {part}", "", "| | | " + " | ".join(impls) + (" | " + " | ".join(f"{i} vs {ref}" for i in impls[1:]) if impls[1:] else "") + " |",
                  "|---" * (2 + len(impls) + len(impls[1:])) + "|"]
        for name, row in r[part].items():
            metrics = [m for m in row[ref] if m not in ("exit", "same", "error", "note")]
            for m in metrics:
                vals = [value(row.get(i, {}), m) for i in impls]
                cells = ["—" if v is None else f"{v:,.2f}" if v < 100 else f"{v:,.0f}" for v in vals]
                for n, i in enumerate(impls):
                    if not row.get(i, {}).get("same", True):
                        cells[n] += " (differs)"
                rel = ["—" if v is None or not vals[0] else f"{v / vals[0]:.2f}×" for v in vals[1:]]
                lines.append(f"| {name} | {m} | " + " | ".join(cells + rel) + " |")
        lines.append("")
    lines += ["### size", "", "| program | " + " | ".join(impls) + " |", "|---" * (1 + len(impls)) + "|"]
    for p in ("bullpen", "bullpen-board", "bullpen-web"):
        lines.append(f"| {p}, stripped (MB) | " + " | ".join(
            f"{r['sizes'][i][p]['stripped'] / 1e6:.2f}" if p in r["sizes"].get(i, {}) else "—" for i in impls) + " |")
    return "\n".join(lines)


def commit(folder):
    said = subprocess.run(["git", "-C", str(folder), "describe", "--always", "--dirty"], capture_output=True, text=True)
    return said.stdout.strip()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--impl", action="append", default=[], metavar="NAME=DIR")
    ap.add_argument("--direct", action="append", default=[], metavar="NAME",
                    help="people run this one's target/bullpen, not its bin/bullpen")
    ap.add_argument("--only", action="append", choices=["cli", "board", "web"])
    ap.add_argument("--case", action="append", help="only cases whose name has this")
    ap.add_argument("--runs", type=int, default=60)
    ap.add_argument("--max-load", type=float, default=3.0)
    ap.add_argument("--out")
    ap.add_argument("--show", metavar="FILE")
    a = ap.parse_args()
    if a.show:
        print(markdown(json.loads(Path(a.show).read_text())))
        return
    a.out = a.out and Path(a.out).resolve()
    impls = {k: Path(v).expanduser().resolve() for k, v in (i.split("=", 1) for i in a.impl)}
    if not impls:
        ap.error("--impl NAME=DIR is needed")
    load = os.getloadavg()[0]
    if load > a.max_load:
        sys.exit(f"the machine is busy (load {load:.1f}, over {a.max_load}): these times would mean little")
    parts = a.only or ["cli", "board", "web"]
    r = {"at": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "runs": a.runs, "load": [load], "direct": a.direct, "cpus": os.cpu_count(),
         "machine": platform.platform(), "impls": {i: {"commit": commit(d)} for i, d in impls.items()}, "sizes": sizes(impls)}
    ref = next(iter(impls))
    with tempfile.TemporaryDirectory(prefix="bullpen-bench-") as tmp:
        made = {}

        def fixtures(which):
            if which not in made:
                made[which] = Fixture(Path(tmp) / which, impls[ref], **FIXTURES[which])
                time.sleep(SETTLE)
            return made[which]

        try:
            if "cli" in parts:
                print("cli")
                r["cli"] = bench_cli(impls, fixtures, a.runs, a.case, a.direct)
            for part, run in (("board", interactive.bench_board), ("web", interactive.bench_web)):
                if part in parts:
                    print(part)
                    r[part] = run(impls, fixtures, a.case)
                    for name, row in r[part].items():
                        for m in (m for m in row[ref] if m not in ("same", "error", "note")):
                            show_row(name, row, m, ref)
        finally:
            os.chdir("/")
            with contextlib.suppress(OSError):
                r["load"].append(os.getloadavg()[0])
    if a.out:
        Path(a.out).parent.mkdir(parents=True, exist_ok=True)
        Path(a.out).write_text(re.sub(r"\n {3,}|\n {2}(?=[}\\]])", " ", json.dumps(r, indent=1)) + "\n")
        print(f"wrote {a.out}")


if __name__ == "__main__":
    main()
