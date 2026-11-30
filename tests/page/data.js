// The staged data: a snapshot with every status in it, one with more than fits, and a chat.
// All made up, and as the server sends it (web/src/fleet.rs, web/src/chat.rs).
"use strict";
const NOW = Date.parse("2026-06-10T10:30:00-07:00");
const MIN = 60e3;
const iso = (minutes) => new Date(NOW - minutes * MIN).toISOString();
const groupOf = (status) => (["needs", "stopped", "ready", "finished"].includes(status) ? "needs" : ["done", "dropped"].includes(status) ? "done" : "active");

const task = (id, status, title, words, minutes, more = {}) => ({
  mark: "", words, group: groupOf(status),
  confirm: {
    accept: { ask: status === "finished" ? "Close it and remove its worktree?" : "Accept and merge into main?", risky: false },
    drop: { ask: "Drop it?", risky: true }, force: { ask: "Discard uncommitted changes?", risky: true },
  },
  task: { id, status, title, coordinator: "c4", worker_model: "opus", updated: iso(minutes), since: iso(minutes), ...more },
});
const coord = (id, word, minutes, block, more = {}) => ({
  id, block, session: "s", alive: word !== "gone", word, state: word, text: "", at: (NOW - minutes * MIN) / 1000,
  group: word === "blocked" ? "needs" : "active", ...more,
});
const repo = (name, coordinators, tasks) => ({ name, root: `/src/${name}`, dir: `/state/${name}`, coordinators, tasks, counts: {}, broken: [], settings: {} });

const review = { kind: "full", round: 1, model: "opus", verdict: "" };
const ready = (id, title, level, minutes, more = {}) => task(id, "ready", title,
  `Local branch bullpen/${id.toLowerCase()}-its-branch, approved by full review. ${level[0].toUpperCase()}${level.slice(1)} risk: changes how accept merges.`, minutes,
  { risk: { level, why: "changes how accept merges" }, local: true, branch: "b", diffstat: "8 files, +475 −207", review: { ...review, verdict: "approved" }, ...more });
const LONG = "Read the weather once for every page that shows it, and keep it for ten minutes when the service is slow to answer";
const PR = "https://example.test/o/r/pull/16";

/** The snapshot most checks use. */
const fleet = () => ({ repos: [
  repo("bullpen", [coord("c4", "working", 3, "b1")], [
    task("BP-31", "needs", "Retry the watcher's reads when the state folder moves", "Needs you (permission): Bash command: rm -r build/cache", 12),
    task("BP-28", "stopped", "Sort the board's marks by age within a group", "Its agent exited. r resumes it.", 41),
    ready("BP-26", "web: the sidebar's rows say what they wait on", "medium", 34),
    ready("BP-25", LONG, "high", 50, { pr: PR, local: false }),
    task("BP-23", "finished", "Find out why the frost alarm fired twice", "Finished, nothing to merge: The sensor sends twice. a closes it.", 20,
      { diffstat: "1 file, +3 −0" }),
    task("BP-33", "review", "Keep a tour's step over a rebuild", "Full review on round 1 of 2.", 6, { review, diffstat: "2 files, +10 −2" }),
    task("BP-34", "working", "Count a paste's lines once", "Running the tests for the composer", 18),
    task("BP-37", "triage", "Name each colour", "Ended its turn without ready.", 8),
    task("BP-35", "todo", "Name the settings page's sections", "Started by itself (L4). Waits on BP-33.", 55),
    task("BP-38", "todo", "Print two to a page", "Not started. s starts it.", 55),
    task("BP-30", "done", "Say which settings need a restart", "Accepted. Merged into main.", 120),
  ]),
  repo("orchard", [coord("c1", "idle", 25, "b2")], [
    task("OR-12", "working", "Export the season's harvest as a spreadsheet", "Writing the column headings", 9, { coordinator: "c1" }),
  ]),
  repo("lanternroom", [coord("c1", "gone", 3000, "b4")], [
    task("LR-3", "done", "Dim the lamps by the minute", "Accepted. Merged into main.", 1500, { coordinator: "c1" }),
  ]),
] });

/** Its orchard's coordinator, changed: blocked at a prompt, with none. */
const blocked = (minutes = 8) => {
  const f = fleet();
  f.repos[1].coordinators = [coord("c1", "blocked", minutes, "b2", { text: "Bash command: git push --force-with-lease" })];
  return f;
};

/** More rows than a window has room for, each repository with something that needs you. */
const many = () => ({ repos: ["bullpen", "orchard", "a-rather-long-repository-name", "saltmarsh", "millrace", "gatehouse"].map((name, i) =>
  repo(name, [coord(`c${i + 1}`, "working", 7 + i, `m${i}`)], ["needs", "ready", "review", "working", "working", "todo"].map((status, j) =>
    task(`T-${i}${j}`, status, `${LONG.slice(0, 40 + 9 * j)}`,
      { needs: "Needs you (permission): Bash command: ls", ready: "Local branch b. Low risk." }[status] || "Running the tests", 10 + i * 6 + j,
      { coordinator: `c${i + 1}`, ...(status === "ready" ? { risk: { level: "low", why: "" } } : {}) })))) });

/** So many that need you, stopped and are ready, in one section. */
const counted = (amber, red, green) => ({ repos: [repo("bullpen", [coord("c4", "working", 3, "b1")],
  [...Array(amber + red + green).keys()].map((i) => task(`BP-${i}`, i < amber ? "needs" : i < amber + red ? "stopped" : "ready", "One of many",
    "Its agent exited. r resumes it.", 10)))] });

const CHAT = [
  { id: "brief", kind: "brief", at: iso(60), file: "BP-26.full.md" },
  { id: "you", kind: "you", at: iso(50), text: "What's left before the next release?" },
  ...[...Array(12).keys()].map((i) => ({ id: `said${i}`, kind: "said", at: iso(40 - i),
    html: `<p>Part ${i + 1}. The tour keeps its step over a rebuild, which is in review now, and the settings page's section names wait on it.</p>` })),
  { id: "tools", kind: "tools", at: iso(24), summary: "Ran 3 commands", ms: 14000, calls: [{ name: "Bash", what: "ls -la", state: "done", tail: "total 8" }] },
  { id: "last", kind: "said", at: iso(23), html: "<p>THE LAST WORDS.</p>" },
];

module.exports = { NOW, iso, task, coord, repo, review, ready, LONG, PR, fleet, blocked, many, counted, CHAT };
