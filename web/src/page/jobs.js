// The chief's running jobs, on Mission in Chief mode (docs/web.md, Chief mode): the tasks
// its word started (`chief_job` on the task, or `"by": "chief"` from before jobs were kept:
// cli/src/chief/jobs.rs) that are still open, grouped by job, each with its coordinator and
// what the chief asked; then a quiet count of the rest that's running, which goes to Fleet.
// A job is jobs.rs's `of`, {key, of, at, asked}; one from before jobs were kept is the task's
// own, with no time, and goes last. The rest that runs is the open tasks in neither the inbox
// nor a job.
"use strict";

function jobOf(r) {
  const j = r.task.chief_job;
  if (j && typeof j === "object") return { key: `${r.dir} ${j.of} ${j.at}`, of: j.of || "", at: j.at || "", asked: j.asked || "" };
  return r.task.by === "chief" ? { key: `${r.dir} ${r.id}`, of: "", at: "", asked: "" } : null;
}

function jobsNow() {
  const out = new Map();
  for (const r of rows.filter((x) => x.kind === "task" && x.group !== "done" && jobOf(x))) {
    const j = jobOf(r), key = j.key;
    if (!out.has(key)) out.set(key, { key, repo: r.repo, of: j.of, at: j.at, asked: j.asked, tasks: [] });
    out.get(key).tasks.push(r);
  }
  return [...out.values()].sort((a, b) => (a.at < b.at ? 1 : a.at > b.at ? -1 : 0));
}

function jobsEl() {
  const all = jobsNow();
  return h("section", { class: "block", "aria-label": "The chief's jobs", "data-m": "jobs" },
    h("div", { class: "fh" }, h("h3", {}, "The chief's jobs"), all.length ? h("span", { class: "sub" }, "what its word started, still open") : ""),
    all.length ? h("div", { class: "repos" }, all.map(jobCard)) : h("div", { class: "calm-line" }, "None running"));
}

function jobCard(j) {
  const who = j.of === "chief" ? "Started by the chief" : j.of ? `Given to ${j.of}` : "On the chief's word";
  return h("div", { class: "repo-c job", role: "group", "aria-label": `${j.repo}: ${who}`, "data-m": `job ${j.key}` },
    h("div", { class: "repo-h" }, h("span", { class: "name" }, j.repo), h("span", { class: "by" }, who)),
    j.asked ? h("div", { class: "asked", title: j.asked }, `“${j.asked}”`) : "",
    h("div", { class: "tl" }, j.tasks.map(taskLine)));
}

function othersEl() {
  const mine = new Set(jobsNow().flatMap((j) => j.tasks));
  const n = rows.filter((r) => r.kind === "task" && r.group === "active" && ["working", "review"].includes(r.status) && !mine.has(r)).length;
  return h("div", { class: "calm-line others", "data-m": "others" },
    n ? `${n} other ${n === 1 ? "task runs" : "tasks run"}` : "Nothing else runs",
    h("button", { class: "btn small", type: "button", "data-mode": "fleet", title: "The fleet, in the left column (])" }, "See the fleet"));
}
