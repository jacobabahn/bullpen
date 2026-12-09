// Mission (docs/prd/mission-web.md): the page's home, #mission. The whole fleet in the main
// part: a header with mission control's top line, then the inbox (inbox.js), a card for
// each repository, the panels (panels.js) and the chief's log, with the chief's column
// beside them (chief.js). A coordinator a usage limit holds says so on its card, with a
// cold handoff to the other agent (handoff.js). Its row
// heads the sidebar, `m` goes to it, and ⌘K lists it first. Drawn from the snapshot alone,
// and patched in place as it changes, as the sidebar is.
"use strict";

function goMission() {
  openPalette(false, onMission());
  if (!onMission()) location.hash = MISSION;
  return true;
}

function totals() {
  const open = rows.filter((r) => r.kind === "task" && r.group !== "done");
  const n = (...sts) => open.filter((r) => sts.includes(r.status)).length;
  return { blocked: rows.filter((r) => r.kind === "coordinator" && r.status === "blocked").length, needs: n("needs", "stopped"), asks: (chiefNow() || {}).asks || 0,
    ready: n("ready", "finished"), running: n("working", "review"), open: open.length, repos: fleet && !fleet.error ? (fleet.repos || []).length : 0 };
}

function runningWords(t = totals()) {
  return t.running ? `${t.running} of ${t.open} running` : t.open ? `${t.open} open` : "";
}

function topLine() {
  const t = totals(), out = [];
  if (t.blocked) out.push(h("span", { class: "warn" }, `${t.blocked} ${t.blocked === 1 ? "coordinator" : "coordinators"} blocked`));
  if (t.needs) out.push(h("span", { class: "warn" }, countWords("amber", t.needs)));
  if (t.asks) out.push(h("span", { class: "warn" }, `the chief asks ${t.asks}`));
  if (t.ready) out.push(h("span", {}, countWords("green", t.ready)));
  if (runningWords(t)) out.push(h("span", {}, runningWords(t)));
  out.push(h("span", {}, t.repos === 1 ? "1 repo" : `${t.repos} repos`));
  return out;
}

function missionWords() {
  const n = tally(rows), c = chiefNow(), asks = c && c.asks ? [`the chief asks ${c.asks}`] : [];
  const waits = [...KINDS.slice(0, 2).filter((k) => n[k]).map((k) => countWords(k, n[k])), ...asks].join(" · ");
  return [waits ? h("b", {}, waits) : fleet && !fleet.error ? "Nothing needs you" : "", n.green ? ` · ${countWords("green", n.green)}` : "",
    c ? ` · chief ${(COORD[c.state] || c.state || "").toLowerCase()}` : ""];
}

function missionRow() {
  const on = onMission();
  return h("a", { class: on ? "missionrow sel" : "missionrow", href: MISSION, "aria-current": on ? "page" : false, "data-m": "mission", "data-k": "mission",
    title: "Mission: the whole fleet (m)", "aria-keyshortcuts": "m" },
    h("span", { class: "mk" }, svg(ICON.mission)), h("span", { class: "tx" }, h("span", { class: "name" }, "Mission"), h("span", { class: "d" }, missionWords())));
}

function missionHead() {
  const now = new Date();
  const when = now.toLocaleString([], { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  return h("header", { class: "head mission-h" }, showSideBtn(),
    h("a", { class: "back", href: "#", "aria-label": "All coordinators and tasks" }, svg(ICON.back)),
    h("div", { class: "head-main" }, h("h1", { class: "head-title" }, "Mission"),
      h("div", { class: "head-sub" }, h("div", { class: "about" }, fleet && !fleet.error ? topLine() : []))),
    h("div", { class: "head-acts" }, h("span", { class: "time num" }, when), chiefBtn(), panelsMenu(), tabsEl()), showChiefBtn());
}

/** Mission's part of the main part, beside the chief's column: its header and the fleet. */
function missionLead() {
  return [missionHead(), h("div", { class: "fleet", id: "fleet", role: "region", "aria-label": "The fleet" }, fleetEls())];
}

function fleetEls() {
  if (!fleet) return [h("div", { class: "empty" }, "Reading what bullpen runs…")];
  if (fleet.error) return [h("div", { class: "empty" }, h("b", {}, "bullpen's state can't be read"), fleet.error)];
  const list = inboxOf(rows);
  readPrompts(list);
  return [inboxEl(list), reposEl(), panelsEl(), logEl()];
}

function drawMission() {
  const main = $("main");
  if (!onMission() || !main.querySelector(".mission-h")) return;
  patch(main.querySelector(".mission-h"), missionHead());
  patchKids($("fleet"), fleetEls());
  drawChief();
}

function reposInOrder() {
  const all = fleet.repos || [], out = [];
  for (const s of inOrder()) {
    const r = all.find((x) => x.dir === repoOf(s.key));
    if (r && !out.includes(r)) out.push(r);
  }
  return [...out, ...all.filter((r) => !out.includes(r))];
}

function reposEl() {
  return h("section", { class: "block", "aria-label": "Repositories", "data-m": "repos" },
    h("div", { class: "fh" }, h("h3", {}, "Repositories"), h("span", { class: "sub" }, "their coordinators, and the work not in the inbox")),
    h("div", { class: "repos" }, reposInOrder().map(repoCard)));
}

const SHOWN = 5; // a card's tasks; past this, "and N more"
const TASKS_FOR_A_ROW = 3;
const home = (path) => path.replace(/^\/(?:Users|home)\/[^/]+(?=\/|$)/, "~");

function repoCard(repo) {
  const mine = rows.filter((r) => r.dir === repo.dir);
  const coords = mine.filter((r) => r.kind === "coordinator"), tasks = mine.filter((r) => r.kind === "task" && r.group === "active");
  const run = repo.running, full = !!run && run.now >= run.max && run.queued > 0;
  const runs = run ? [`${run.now} of ${run.max} running`, run.queued ? `${run.queued} queued` : ""].filter(Boolean).join(" · ") : "";
  const broken = (repo.broken || []).length;
  const more = tasks.length - SHOWN, to = coords[0] || tasks[SHOWN];
  return h("div", { class: tasks.length >= TASKS_FOR_A_ROW ? "repo-c spans" : "repo-c", role: "group", "aria-label": repo.name, "data-m": `repo ${repo.dir}` },
    h("div", { class: "repo-h" }, h("span", { class: "name" }, repo.name), h("span", { class: "dir", title: repo.root }, home(repo.root || "")),
      runs ? h("span", { class: full ? "run full" : "run", title: full ? "Every slot works, and more wait for one" : false }, runs) : ""),
    h("div", { class: "coords" }, coords.length ? coords.map(coordLine) : missingLine(repo)),
    broken ? h("div", { class: "broken" }, `${broken} task ${broken === 1 ? "file doesn't" : "files don't"} parse: bullpen doctor says which`) : "",
    tasks.length ? h("div", { class: "tl" }, tasks.slice(0, SHOWN).map(taskLine),
      more > 0 ? h("a", { class: "tmore", href: hashOf(to.repo, to.id, "worker") }, `and ${more} more`) : "") : "");
}

function coordLine(c) {
  const word = c.status, gone = word === "gone", ho = handoffOf(c), limit = !gone && ho && ho.limit;
  const says = limit ? `${limitSays(limit)} (${agentName(ho.agent)})` : word === "blocked" ? `${COORD.blocked} (in the inbox)`
    : COORD[word] + (c.coord.text && word !== "gone" ? `: ${c.coord.text}` : "");
  return h("div", { class: `co ${word}${limit ? " limited" : ""}`, "data-m": `co ${c.id}` }, mark(markFor(c)),
    h("a", { class: "who", href: hashOf(c.repo, c.id, "worker") }, c.id),
    h("span", { class: "w", title: says }, says), gone ? startBtn(c.repo, c.id) : handoffBtn(c, "card"));
}

function missingLine(repo) {
  return h("div", { class: "co gone" }, mark("c-gone"), h("span", { class: "who" }, ""), h("span", { class: "w" }, "No coordinator"), startBtn(repo.name, "c1"));
}

function startBtn(repo, id) {
  const busy = runningOn({ repo, id });
  return h("button", { class: "btn small", type: "button", "data-up": id, "data-repo": repo, disabled: !!busy || !live,
    title: "bullpen up, in its repository: starts its coordinator" }, busy ? [mark("working"), h("span", {}, DOING.up)] : "Start");
}

function taskLine(r) {
  const words = rowWords(r) || STATUS[r.status];
  return h("a", { class: `tline ${r.status}`, href: hashOf(r.repo, r.id, "worker"), title: [r.title, r.line].filter(Boolean).join("\n"), "data-m": `t ${r.id}` },
    mark(markFor(r)), h("span", { class: "id" }, r.id), h("span", { class: "t" }, r.title),
    h("span", { class: "w" }, words, ago(r.since) ? ` · ${ago(r.since)}` : ""));
}

document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-up]");
  if (b && !b.disabled) run("up", undefined, { repo: b.dataset.repo, id: b.dataset.up });
});
