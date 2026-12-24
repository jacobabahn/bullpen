"""A machine's worth of bullpen state for the benchmark, the same for every implementation: a
project with a real git worktree, tasks in every status, a history of closed ones, news and the
tests' fake `rex` and `gh`. Every folder is under one temp folder, HOME included, so nothing here
reads or writes the person's own bullpen."""

import datetime as dt
import json
import os
import random
import shutil
import subprocess
from pathlib import Path

LONG = "Image board: make j and k feel instant, measured first and then climbed one change at a time"
ODD = "Überprüfe die Größe: 日本語のタイトル and an emoji 🧪 in one row"
OPEN = [
    {"status": "needs", "ask": True, "title": "Architecture round 2: review",
     "why": "Which of the two should own the queue: the watcher, or the save itself?"},
    {"status": "needs", "title": LONG, "why": "Asks: python3 or python? The tests run both and the docs name one."},
    {"status": "stopped", "title": "Release notes for the board", "why": "The worker stopped: its pane closed."},
    {"status": "triage", "title": "Tours: say what a tour shows before it opens", "coordinator": "c1"},
    {"status": "ready", "title": LONG, "diffstat": "3 files, +13 −16", "pr": 41},
    {"status": "ready", "title": "Doctor: warn when /tmp is nearly full", "diffstat": "1 file, +40 −2"},
    {"status": "finished", "title": "Report: what the reviewers asked for most this month"},
    {"status": "review", "title": ODD, "pr": 42},
    {"status": "working", "title": "Mission control: a repo's coordinators in one line each"},
    {"status": "working", "title": LONG},
    {"status": "todo", "title": "Accept: rebase the branch first when main moved"},
    {"status": "todo", "title": "Queue: start the next task when one is dropped", "after": ["BP-11"]},
]
CLOSED = ["done", "done", "done", "dropped"]


def sh(*cmd, cwd=None, env=None):
    return subprocess.run(cmd, cwd=cwd, env=env, check=True, text=True, capture_output=True).stdout


def stamp(ago):
    """An ISO time `ago` seconds before now, as bullpen writes it."""
    return (dt.datetime.now().astimezone() - dt.timedelta(seconds=ago)).isoformat(timespec="seconds")


class Fixture:
    """`tasks` tasks (the first dozen open, in every status) in one repository, `extra` other
    repositories of 20 tasks each. `ref` is the checkout whose bullpen and fakes make it."""

    def __init__(self, root, ref, tasks=30, extra=0):
        self.root, self.ref = Path(root), Path(ref)
        self.home, self.fake, self.proj = self.root / "home", self.root / "fake", self.root / "proj"
        for d in (self.home, self.fake, self.proj):
            d.mkdir(parents=True)
        for name in ("rex", "gh", "t3"):
            (self.fake / name).symlink_to(self.ref / "target" / f"fake-{name}")
        self.state = self.root / "state"
        self.make_repo(self.proj)
        self.bp("add", "seed", "--brief", "Seed.")
        self.bp("up")
        self.dir = next((self.state / "repos").iterdir())
        self.fill(self.dir, self.proj, tasks)
        for n in range(extra):
            repo = self.root / f"other{n}"
            repo.mkdir()
            self.make_repo(repo)
            self.bp("add", "seed", "--brief", "Seed.", cwd=repo)
            d = next(p for p in (self.state / "repos").iterdir() if p.name.endswith(f"other{n}"))
            self.fill(d, repo, 20)

    def make_repo(self, repo):
        git = ("git", "-C", str(repo))
        sh("git", "init", "-q", "-b", "main", str(repo))
        sh(*git, "config", "user.email", "t@example.com")
        sh(*git, "config", "user.name", "T")
        rng = random.Random(7)
        for i in range(40):
            f = repo / "src" / f"file{i}.py"
            f.parent.mkdir(exist_ok=True)
            f.write_text("".join(f"value_{n} = {rng.randrange(10**6)}\n" for n in range(120)))
        sh(*git, "add", ".")
        sh(*git, "commit", "-qm", "init")

    def fill(self, d, repo, tasks):
        rng = random.Random(11)
        tree = self.root / f"{repo.name}-bullpen" / "BP-9"
        sh("git", "-C", str(repo), "worktree", "add", "-q", "-b", "bullpen/bp-9-work", str(tree))
        for i in range(0, 40, 3):
            f = tree / "src" / f"file{i}.py"
            f.write_text(f.read_text().replace("value_5 ", "renamed_5 ").replace("value_70 ", "renamed_70 "))
        sh("git", "-C", str(tree), "commit", "-qam", "rename")
        for n in range(1, tasks + 1):
            spec = dict(OPEN[n - 1]) if n <= len(OPEN) else {
                "status": CLOSED[n % 4], "title": f"{rng.choice(['Fix', 'Add', 'Move', 'Measure'])} thing {n}: " + LONG[:50]}
            tid, at = f"BP-{n}", stamp(7200 + n * 5400)
            started = spec["status"] != "todo"
            t = {"id": tid, "title": spec.pop("title"), "status": spec.pop("status"), "created": at, "base": "main",
                 "branch": f"bullpen/{tid.lower()}-work" if started else None,
                 "worktree": str(tree.parent / tid) if started else None,
                 "block": f"w{n}" if started and n <= len(OPEN) else None, "session": "session:1" if started else None,
                 "pr": None, "why": None, "last": None, "updated": at, "note": None, "since": at, "model": None}
            pr = spec.pop("pr", None)
            t.update(spec)
            if pr:
                t["pr"] = f"https://github.com/me/proj/pull/{pr}"
            (d / "tasks").mkdir(exist_ok=True)
            (d / "briefs").mkdir(exist_ok=True)
            (d / "tasks" / f"{tid}.json").write_text(json.dumps(t, indent=2) + "\n")
            (d / "briefs" / f"{tid}.md").write_text(f"Do {tid}.\n\n" + "A line of the brief.\n" * 20)
        c = json.loads((d / "config.json").read_text())
        c["next"] = tasks + 1
        (d / "config.json").write_text(json.dumps(c, indent=2) + "\n")

    def env(self, state=None):
        keep = {k: v for k, v in os.environ.items() if k in ("PATH", "LANG", "LC_ALL", "TZ", "USER")}
        return {**keep, "HOME": str(self.home), "BULLPEN_STATE": str(state or self.state),
                "XDG_CONFIG_HOME": str(self.root / "xdg"), "BULLPEN_NO_BUILD": "1", "BULLPEN_REX": str(self.fake / "rex"),
                "BULLPEN_GH": str(self.fake / "gh"), "BULLPEN_T3": str(self.fake / "t3"), "FAKE_DIR": str(self.fake),
                "T3CODE_HOME": str(self.root / "t3"), "REX_BLOCK": "me", "TERM": "xterm-256color",
                "BULLPEN_CLAUDE_TMP": str(self.root / "ctmp"), "PATH": f"{self.fake}:{keep.get('PATH', '')}",
                "ANTIGRAVITY_APP_DATA_DIR": str(self.root / "agy")}

    def bp(self, *args, cwd=None):
        return sh(str(self.ref / "bin" / "bullpen"), *args, cwd=cwd or self.proj, env=self.env())

    def copy_state(self, name):
        """A state folder of an implementation's own, for the cases that write."""
        to = self.root / f"state-{name}"
        shutil.copytree(self.state, to, ignore=shutil.ignore_patterns("*.sock"))
        to.chmod(0o700)
        return to
