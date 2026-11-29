// The sidebar: the snapshot's coordinators and tasks as rows, in their three groups.
"use strict";

const NEEDS_ORDER = { needs: 0, stopped: 0, ready: 1, finished: 2 };
const ACTIVE_ORDER = { review: 0, working: 1, triage: 2, todo: 3 };

function taskRow(repo, t) {
  const task = t.task || {};
  const st = task.status || "";
  const since = stamp(task.since || task.updated);
  const awaits = st === "ready" || st === "finished";
  return {
    kind: "task", repo: repo.name, id: task.id, group: t.group, status: st, mark: st, task,
    title: task.title || "", line: t.words || "", since,
    overdue: st === "needs" && since && Date.now() - since > 5 * 60 * 1000,
    risk: awaits && task.risk && task.risk.level,
    coordinator: task.coordinator, confirm: t.confirm,
  };
}
function coordRow(repo, c) {
  const word = c.word || "idle";
  return {
    kind: "coordinator", repo: repo.name, id: c.id, group: c.group, status: word, mark: "c-" + word, coord: c,
    title: `${repo.name}'s coordinator`, line: COORD[word] + (c.text ? `: ${c.text}` : ""),
    since: c.at ? c.at * 1000 : 0,
  };
}

/** The rows in their groups, across repositories: Needs you longest-waiting first (tasks
 * that need you, then ready, finished, then blocked coordinators); Active a repository
 * at a time, its coordinators then its tasks (in review, working, the coordinator's,
 * queued); Done newest first. */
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

const GROUPS = [["needs", "Needs you"], ["active", "Active"], ["done", "Done today and yesterday"]];

function drawSide() {
  const sel = route();
  const box = $("groups");
  const top = box.scrollTop;
  box.replaceChildren();
  if (!fleet) {
    box.append(h("div", { class: "side-note" }, "Reading what bullpen runs…"));
  } else if (fleet.error) {
    box.append(h("div", { class: "side-note bad" }, `bullpen's state can't be read: ${fleet.error}`));
  } else if (!rows.length) {
    box.append(h("div", { class: "side-note" }, "Nothing yet. Run bullpen up in a repository to start its coordinator."));
  }
  for (const [g, name] of GROUPS) {
    const these = rows.filter((r) => r.group === g);
    if (!these.length) continue;
    box.append(h("div", { class: `group-h ${g}` }, h("span", {}, name), h("span", { class: "n" }, these.length)));
    for (const r of these) box.append(sideRow(r, sel));
  }
  box.scrollTop = top;

  const needs = rows.filter((r) => r.group === "needs");
  const wanting = needs.filter((r) => r.kind === "coordinator" || NEEDS_ORDER[r.status] === 0).length;
  const ready = needs.length - wanting;
  $("counts").replaceChildren(
    wanting ? h("span", { class: "chip amber", title: `${wanting} ${wanting === 1 ? "needs" : "need"} you` }, h("span", { class: "dot" }), wanting) : "",
    ready ? h("span", { class: "chip green", title: `${ready} ready or finished` }, `✓ ${ready}`) : "",
  );
  document.title = needs.length ? `${needs.length} ${needs.length === 1 ? "needs" : "need"} you · bullpen` : "bullpen";
  const n = fleet && fleet.repos ? fleet.repos.length : 0;
  $("live").classList.toggle("on", live);
  $("live-words").textContent = live ? `Live · ${n} ${n === 1 ? "repository" : "repositories"}` : "Reconnecting…";
}

function isSel(r, sel) {
  return sel && sel.repo === r.repo && sel.id === r.id;
}

function sideRow(r, sel) {
  const on = isSel(r, sel);
  const cls = ["row", r.status === "needs" || r.mark === "c-blocked" ? "wash" : "", on ? "sel" : "",
    r.group === "done" ? "dim" : "", r.kind === "coordinator" ? "coord" : ""].filter(Boolean).join(" ");
  const age = ago(r.since);
  return h("a", { class: cls, href: hashOf(r.repo, r.id, on ? sel.who : "worker"), "aria-current": on ? "page" : false },
    h("span", { class: "mk" }, mark(markFor(r))),
    h("span", {},
      h("span", { class: "l1" }, h("span", { class: "id" }, r.id), h("span", { class: "repo" }, r.repo),
        age ? h("span", { class: r.overdue ? "age over" : "age", title: r.overdue ? "Waiting over 5 minutes" : false }, age) : ""),
      h("span", { class: "t" }, r.title),
      h("span", { class: "d" }, h("span", {}, r.line), r.risk ? risk(r.risk, "", r.task.risk.why) : "")));
}

function risk(level, suffix, why) {
  return h("span", { class: `risk ${level}`, title: why || false }, h("i"), level, suffix ? h("span", { class: "of" }, suffix) : null);
}
