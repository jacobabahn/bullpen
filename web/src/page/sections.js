// The sidebar's rows, the order they're gone through in (⌘K, n), and the coordinators'
// sections they're drawn in. Plain functions over the snapshot, with no page in them.
"use strict";

const NEEDS_ORDER = { needs: 0, stopped: 0, ready: 1, finished: 2 };
const ACTIVE_ORDER = { review: 0, working: 1, triage: 2, todo: 3 };
const SECTION_ORDER = { needs: 0, stopped: 1, ready: 2, finished: 2, review: 3, working: 4, triage: 5, todo: 6 };
const OVERDUE = 5 * 60 * 1000;

function taskRow(repo, t) {
  const task = t.task || {};
  const st = task.status || "";
  const since = stamp(task.since || task.updated);
  const awaits = st === "ready" || st === "finished";
  return {
    kind: "task", repo: repo.name, dir: repo.dir, id: task.id, group: t.group, status: st, mark: st, task,
    title: task.title || "", line: t.words || "", since,
    overdue: st === "needs" && since && Date.now() - since > OVERDUE,
    risk: awaits && task.risk && task.risk.level,
    coordinator: task.coordinator, confirm: t.confirm,
  };
}
function coordRow(repo, c) {
  const word = c.word || "idle";
  const since = c.at ? c.at * 1000 : 0;
  return {
    kind: "coordinator", repo: repo.name, dir: repo.dir, id: c.id, group: c.group, status: word, mark: "c-" + word, coord: c,
    title: `${repo.name}'s coordinator`, line: COORD[word] + (c.text ? `: ${c.text}` : ""),
    since, overdue: word === "blocked" && since && Date.now() - since > OVERDUE,
  };
}

/** The rows in the server's groups, across repositories: needs longest-waiting first
 * (tasks that need you, then ready, finished, then blocked coordinators); active a
 * repository at a time, its coordinators then its tasks (in review, working, the
 * coordinator's, queued); done newest first. */
function rowsOf(f) {
  const needs = [], active = [], done = [];
  (f.repos || []).forEach((repo, ri) => {
    for (const c of repo.coordinators || []) {
      const r = coordRow(repo, c);
      (r.group === "needs" ? needs : active).push([r, ri, -1]);
    }
    (repo.tasks || []).forEach((t, ti) => {
      const r = taskRow(repo, t);
      ({ needs, done }[r.group] || active).push([r, ri, ti]);
    });
  });
  const rank = (r, order) => (r.kind === "coordinator" ? (order === NEEDS_ORDER ? 3 : -1) : order[r.status] ?? 4);
  needs.sort((a, b) => rank(a[0], NEEDS_ORDER) - rank(b[0], NEEDS_ORDER) || (a[0].since || Infinity) - (b[0].since || Infinity));
  active.sort((a, b) => a[1] - b[1] || rank(a[0], ACTIVE_ORDER) - rank(b[0], ACTIVE_ORDER) || a[2] - b[2]);
  done.sort((a, b) => b[0].since - a[0].since);
  return [...needs, ...active, ...done].map((x) => x[0]);
}

/** What a row of the server's needs group is counted as: amber when it needs you now (a
 * task, or a coordinator blocked at a prompt), red when it stopped, green when it's ready
 * or finished; "" for the rest. */
function kindOf(r) {
  if (r.group !== "needs") return "";
  if (r.kind === "coordinator" || r.status === "needs") return "amber";
  return r.status === "stopped" ? "red" : "green";
}
const KINDS = ["amber", "red", "green"];
const wants = (r) => ["amber", "red"].includes(kindOf(r));
/** How many rows are of each kind: {amber, red, green}. */
function tally(list) {
  const n = { amber: 0, red: 0, green: 0 };
  for (const r of list) if (kindOf(r)) n[kindOf(r)]++;
  return n;
}
/** A count in words: "2 need you", "1 stopped", "3 ready". */
function countWords(kind, n) {
  return `${n} ${kind === "amber" ? (n === 1 ? "needs you" : "need you") : kind === "red" ? "stopped" : "ready"}`;
}

/** The rows in their sections, in the server's order: one for each coordinator, its tasks
 * under it, and one of a repository's own when it has tasks and no coordinator. A task
 * whose coordinator isn't listed is under its repository's first. Each is {key, repo,
 * coord, tasks, done, quiet, pane}: `quiet` when its coordinator is gone and none of its
 * tasks needs you, is ready or finished; `pane`, whose pane it shares ("bullpen's c4"). */
function sectionsOf(f, all) {
  const out = [], panes = new Map();
  for (const repo of f.repos || []) {
    const mine = all.filter((r) => r.dir === repo.dir);
    const byId = new Map();
    const add = (id, coord) => {
      const s = { key: `${repo.dir}/${id}`, repo: repo.name, coord, tasks: [], done: [], quiet: false, pane: "" };
      out.push(s);
      byId.set(id, s);
      return s;
    };
    for (const c of repo.coordinators || []) {
      const s = add(c.id, mine.find((r) => r.kind === "coordinator" && r.id === c.id));
      if (c.block && c.word !== "gone") {
        if (panes.has(c.block)) s.pane = panes.get(c.block);
        else panes.set(c.block, `${repo.name}'s ${c.id}`);
      }
    }
    for (const r of mine.filter((x) => x.kind === "task")) {
      const s = byId.get(r.coordinator) || byId.values().next().value || add("", null);
      (r.group === "done" ? s.done : s.tasks).push(r);
    }
  }
  for (const s of out) {
    const order = (r) => SECTION_ORDER[r.status] ?? 7;
    const wait = (r) => (r.group === "needs" ? r.since || Infinity : 0); // the rest stay as the rows are
    s.tasks.sort((a, b) => order(a) - order(b) || (wait(a) === wait(b) ? 0 : wait(a) - wait(b)));
    s.quiet = !!s.coord && s.coord.status === "gone" && !s.tasks.some((r) => r.group === "needs");
  }
  return out;
}

// What a key does on the board, wherever it is in its words (core's words.rs): the page has
// buttons for it.
const KEY_HINT = /(^|[.!?] )(?:[a-z]|⏎) (?:resumes it|starts it|closes it(?:, keeping the branch)?|shows its screen|opens it|tells it to continue)\.(?: |$)/g;
const LOCAL_BRANCH = /(^|[.!?] )Local branch(?: \S+?)?(?:, |\.(?: |$))(.?)/;
const BY_ITSELF = "Started by itself(?: \\([^)]*\\))?\\. "; // before the rest, for a task that did
const NEEDS_YOU = new RegExp(`^(${BY_ITSELF})?Needs you \\((.+?)\\): ?`);
const WAITS_ON = new RegExp(`^(?:${BY_ITSELF})?Waits on `);
/** A task's words as its row says them: the board's, without its keys, and without what
 * its mark already says ("Needs you"), or a ready one's chat does (its local branch). */
function rowWords(r) {
  let words = r.line.replace(KEY_HINT, "$1");
  if (r.status === "needs") words = words.replace(NEEDS_YOU, (m, itself, why) => `${itself || ""}${upper(why)}: `);
  if (r.status === "ready") words = words.replace(LOCAL_BRANCH, (m, before, next) => before + next.toUpperCase());
  return words.trim().replace(/([^.])\.$/, "$1");
}

/** A ready row's words as [its risk, the rest]: the risk's sentence, with its reason when
 * that's in it as the board writes it. */
function riskWords(r, words) {
  const level = `${upper(r.risk)} risk`, why = (r.task.risk.why || "").trim();
  for (const said of [`${level}: ${why}`, level]) {
    const i = why || said === level ? words.indexOf(said) : -1;
    if (i < 0) continue;
    const end = i + said.length, rest = [words.slice(0, i), words.slice(end).replace(/^\. ?/, "")];
    // a reason the page can't find whole stays with its risk
    if (said === level && rest[1].startsWith(":")) return [words.slice(i), tidy(rest[0])];
    return [said, rest.map(tidy).filter(Boolean).join(". ")];
  }
  return [level, words];
}
const tidy = (text) => text.trim().replace(/\.$/, "");

/** The section a row is in. */
function sectionFor(list, r) {
  return list.find((s) => s.coord === r || s.tasks.includes(r) || s.done.includes(r));
}

/** A section's short count: "2 running, 1 queued"; what waits on you when that's all
 * there is (the counts on its header say it otherwise), then what's done. */
function countLine(s) {
  const n = (...sts) => s.tasks.filter((r) => sts.includes(r.status)).length;
  const say = (pairs) => pairs.filter(([k]) => k).map(([k, w]) => `${k} ${w}`).join(", ");
  const need = n("needs");
  return say([[n("working", "review"), "running"], [n("triage"), "with the coordinator"], [n("todo"), "queued"]])
    || say([[need, need === 1 ? "needs you" : "need you"], [n("stopped"), "stopped"], [n("ready", "finished"), "ready"], [s.done.length, "done"]]);
}

/** A section's line under its name: its coordinator's state, or whose pane it shares, and
 * its count (`brief`, beside other counts: the count alone, when its mark says the rest). */
function sectionLine(s, brief) {
  const count = countLine(s);
  if (s.pane) return `Same pane as ${s.pane}` + (count ? ` · ${count}` : "");
  if (brief && count && s.coord && ["working", "idle"].includes(s.coord.status)) return count;
  return `${s.coord ? COORD[s.coord.status] : "No coordinator"} · ${count || "no tasks"}`;
}

/** What in a section needs you, each by a word that's another's when it starts to anew. */
function wanting(s) {
  return [s.coord, ...s.tasks].filter((r) => r && wants(r)).map((r) => `${r.id}@${(r.kind === "task" ? r.task.since : r.coord.at) || ""}`);
}

/** The one after `at` (its {repo, id}, or null) in list, round to the first. */
function after(list, at) {
  const i = at ? list.findIndex((r) => r.repo === at.repo && r.id === at.id) : -1;
  return list.length ? list[(i + 1) % list.length] : null;
}

/** The coordinator a page opened with no address shows: the one last opened in this
 * browser ({repo, id}, or null), if it's still listed, else the first live one, else
 * (`guess`) the first that isn't known to be gone. Null when there's none, undefined when
 * it can't be told yet: a snapshot from before the server asked which are alive. */
function firstCoordinator(list, last, guess) {
  const cs = list.map((s) => s.coord).filter(Boolean);
  const found = (last && cs.find((c) => c.repo === last.repo && c.id === last.id)) || cs.find((c) => c.coord.alive === true);
  if (found) return found;
  const unknown = cs.find((c) => c.coord.alive == null);
  return unknown ? (guess ? unknown : undefined) : null;
}
