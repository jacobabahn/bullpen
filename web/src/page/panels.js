// Mission's panels (docs/prd/mission-web.md, decisions 10 to 14): Usage limit, Health,
// Throughput, and Backlogs and PRs, under the repositories. A row of switches heads them and
// each has its ✕; which are off is kept in this browser. Only those on are asked for: the
// stream names them (`panels=`) and the server sends them as `mission` events (docs/web.md,
// The panels' data). Keep and Drop on a backlog item that asks run `bullpen later`, and
// Clear on a usage limit in force, asked first, `bullpen limit --clear`; a coordinator a limit
// holds has a line under it, with a cold handoff to the other agent (handoff.js).
"use strict";

const PANELS = [
  { key: "limit", name: "Usage limit" },
  { key: "health", name: "Health" },
  { key: "stats", name: "Throughput" },
  { key: "backlog", name: "Backlogs and PRs" },
];

const panels = {
  data: {},
  droppingAsks: "",
  clearing: "",
  running: new Map(),
  keptOrDropped: new Set(),
};

function panelsOff() {
  const off = kept("panels-off");
  return Array.isArray(off) ? off : [];
}
const panelsOn = () => PANELS.filter((p) => !panelsOff().includes(p.key));
const panelQuery = () => panelsOn().map((p) => p.key).join(",");

function setPanel(key, on) {
  const off = panelsOff().filter((k) => k !== key);
  keep("panels-off", on ? off : [...off, key]);
  delete panels.data[key];
  if (onMission()) watch(lanes.chief);
  drawMission();
}

function heardMission(e) {
  let data;
  try { data = JSON.parse(e.data); } catch (err) { return; }
  const on = panelQuery().split(",");
  for (const [k, v] of Object.entries(data || {})) if (on.includes(k) && v) panels.data[k] = v;
  const listed = new Set(((panels.data.backlog || {}).repos || []).flatMap((r) => (r.asking || []).map((i) => `${r.repo}/${i.id}`)));
  for (const k of panels.keptOrDropped) if (!listed.has(k)) panels.keptOrDropped.delete(k);
  drawMission();
}

function panelsEl() {
  const on = panelsOn();
  return h("section", { class: "block panels-b", "aria-label": "Panels", "data-m": "panels" },
    h("div", { class: "fh" }, h("h3", {}, "Panels"), h("span", { class: "sp" }),
      h("div", { class: "switches", role: "group", "aria-label": "Panels shown" }, PANELS.map((p) => {
        const shown = on.includes(p);
        return h("button", { class: "pswitch", type: "button", "aria-pressed": String(shown), "data-panel": p.key, "data-m": `sw ${p.key}`,
          title: shown ? `Hide ${p.name}` : `Show ${p.name}` }, h("span", { class: "pbox" }), p.name);
      }))),
    on.length ? h("div", { class: "panels" }, on.map(panelEl)) : h("div", { class: "calm-line" }, "Every panel is off: ",
      h("span", { class: "wide-only" }, "a switch above shows it again."), h("span", { class: "phone-only" }, "⋯ shows it again.")));
}

function panelEl(p) {
  const d = panels.data[p.key], [sub, body] = d ? DRAW[p.key](d) : ["", [h("div", { class: "pdim" }, "Reading…")]];
  return h("div", { class: `panel ${p.key}`, role: "group", "aria-label": p.name, "data-m": `panel ${p.key}` },
    h("div", { class: "panel-h" }, h("h4", {}, p.name), sub ? h("span", { class: "pdim" }, sub) : "", h("span", { class: "sp" }),
      p.key === "health" ? checkBtn(d) : "",
      h("button", { class: "btn ghost icon-btn", type: "button", "data-hide": p.key, "aria-label": `Hide ${p.name}`, title: "Hide" }, "✕")),
    h("div", { class: "panel-b" }, body));
}

const taskLink = (t) => h("a", { href: hashOf(t.repo, t.id, "worker"), title: t.title }, `${t.repo} ${t.id}`);
const joined = (els, by = ", ") => els.flatMap((e, i) => (i ? [by, e] : [e]));

const SVG = svg("<svg></svg>").namespaceURI;
function svgEl(tag, attrs, ...kids) {
  const el = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  el.append(...kids);
  return el;
}

function limitPanel(d) {
  const last = d.last, waiting = d.waiting || [], limits = d.limits || [], held = atLimit();
  const words = last ? `No agent is at the limit. The last one was hit ${clock(last.at)}${last.resets ? `, and reset at ${clock(last.resets)}` : ""}.`
    : "No agent has hit the limit.";
  const coordsOf = (scope) => held.filter((r) => scope === null ? !limits.some((l) => l.scope === handoffOf(r).limit.scope) : handoffOf(r).limit.scope === scope);
  return ["", [
    d.limited || held.length ? h("div", { class: "big amber" }, "At the limit") : h("div", { class: "big green" }, "Clear"),
    ...(d.limited ? limits.flatMap((l) => [limitLine(l), ...coordsOf(l.scope).map(heldLine)])
      : held.length ? [] : [h("div", { class: "pdim", title: (last && last.text) || false }, words)]),
    ...coordsOf(null).map(heldLine),
    h("dl", { class: "kv" },
      h("dt", { title: "What spends the usage limit" }, "Running now"), h("dd", {}, agentWords(d.agents || {})),
      waiting.length ? [h("dt", {}, "Waiting for it"), h("dd", {}, joined(waiting.map(taskLink)))] : ""),
  ]];
}

/** A coordinator a limit holds: its words, and a cold handoff to the other agent (handoff.js). */
function heldLine(r) {
  const ho = handoffOf(r), said = (d) => `${r.id} in ${r.repo} (${agentName(ho.agent)}) ${d}`;
  const at = ho.limit.screen ? said(`stopped at ${ho.limit.name}: its pane says so.`) : said(`is held by ${ho.limit.name}.`);
  return h("div", { class: "lim held", "data-m": `held ${r.repo}/${r.id}` }, h("span", { class: "pdim tt", title: ho.limit.text || false }, at), handoffBtn(r, "panel"));
}

function limitLine(l) {
  const busy = panels.running.get(`limit/${l.scope}`), asking = panels.clearing === l.scope;
  const btn = (label, does, cls) => h("button", { class: `btn small ${cls || ""}`, type: "button", "data-limit": does, "data-scope": l.scope,
    disabled: !!busy || !live }, label);
  const resets = l.resets ? `It resets at ${clock(l.resets)}.` : "No reset time is known, so starts wait 5 hours.";
  return h("div", { class: "lim", "data-m": `limit ${l.scope}` },
    h("span", { class: "pdim tt", title: l.text || false }, `${upper(l.name)}: an agent hit it ${clock(l.at)}. ${resets}`),
    busy ? h("span", { class: "said" }, "Clearing…")
      : asking ? [h("span", { class: "q" }, "Clear it?"), btn("Clear", "clear", "red"), btn("Cancel", "cancel", "ghost")]
        : btn("Clear", "ask", "ghost"));
}

async function clearLimit(scope) {
  const k = `limit/${scope}`;
  panels.clearing = "";
  panels.running.set(k, "clear");
  drawMission();
  const out = await post(`/api/limit/${enc(scope)}/clear`);
  panels.running.delete(k);
  if (!out.ok) toast(out.error || "It didn't work.", true);
  else if (out.said) toast(out.said);
  drawMission();
}

function agentWords(a) {
  const n = (k, one) => (a[k] ? plural(a[k], one) : "");
  return [n("workers", "worker"), n("reviewers", "reviewer"), n("coordinators", "coordinator"),
    a.chief ? "the chief" : ""].filter(Boolean).join(" · ") || "No agent";
}

const OUTCOMES = ["accepted", "closed", "dropped"];
const SHARES = [["working", "working"], ["review", "review"], ["person", "waiting for you"], ["coordinator", "coordinator"], ["stalled", "stalled"], ["queued", "queued"]];
const closedOn = (day) => OUTCOMES.reduce((n, k) => n + (day[k] || 0), 0);

function statsPanel(d) {
  const days = d.days || [], sum = (k) => days.reduce((n, x) => n + (x[k] || 0), 0);
  const of = OUTCOMES.filter((k) => sum(k)).map((k) => `${sum(k)} ${k}`).join(", ");
  const per = [d.rounds_per_task != null ? `${d.rounds_per_task} review rounds` : "", d.trips_per_task != null ? `${d.trips_per_task} trips back` : ""]
    .filter(Boolean).join(" · ");
  return ["last 7 days", [
    h("div", { class: "closed-n" }, h("span", { class: "big" }, d.count || 0), " ",
      h("span", { class: "pdim" }, `closed${of ? `: ${of}` : ""}${d.median != null ? ` · median ${span(d.median * 1000)} from added to closed` : ""}`)),
    barsEl(days),
    h("div", { class: "days" }, days.map((x) => h("span", {}, new Date(`${x.day}T12:00:00`).toLocaleDateString([], { weekday: "short" })))),
    ...shareEls(d.shares || {}),
    per ? h("div", { class: "pdim per" }, `${per} per task`) : "",
    (d.repos || []).length ? h("table", { class: "mini" }, inFleetOrder(d.repos).map((r) => h("tr", {}, h("td", { class: "l rn" }, r.repo),
      r.error ? h("td", { class: "l bad", colspan: "2" }, r.error)
        : [h("td", {}, `${r.count} closed`), h("td", {}, r.median != null ? `median ${span(r.median * 1000)}` : "")]))) : "",
  ]];
}

function barsEl(days) {
  const most = Math.max(1, ...days.map(closedOn)), wide = 100 / Math.max(1, days.length), TALL = 52;
  return svgEl("svg", { class: "bars", width: "100%", height: TALL, role: "img",
    "aria-label": `Closed each day: ${days.map(closedOn).join(", ")}` },
  ...days.map((x, i) => {
    const n = closedOn(x), tall = n ? Math.max(4, Math.round((n / most) * TALL)) : 2;
    const title = svgEl("title", {});
    title.textContent = `${x.day}: ${OUTCOMES.filter((k) => x[k]).map((k) => `${x[k]} ${k}`).join(", ") || "none closed"}`;
    return svgEl("rect", { x: `${i * wide + 1.5}%`, y: TALL - tall, width: `${wide - 3}%`, height: tall, rx: 2, class: n ? "on" : "none" }, title);
  }));
}

function shareEls(shares) {
  const parts = SHARES.filter(([k]) => shares[k] > 0);
  if (!parts.length) return [];
  let at = 0;
  const bar = svgEl("svg", { class: "share", width: "100%", height: 8, "aria-hidden": "true" }, ...parts.map(([k]) => {
    const rect = svgEl("rect", { x: `${at}%`, y: 0, width: `${shares[k]}%`, height: 8, class: k });
    at += shares[k];
    return rect;
  }));
  return [bar, h("div", { class: "legend" }, parts.map(([k, label]) => h("span", {}, h("i", { class: k }), `${label} ${shares[k]}%`)))];
}

function inFleetOrder(list) {
  const names = fleet && !fleet.error ? reposInOrder().map((r) => r.name) : [];
  const at = (r) => (names.includes(r.repo) ? names.indexOf(r.repo) : names.length);
  return list.slice().sort((a, b) => at(a) - at(b));
}

const CHECKS = { passing: ["ok", "checks pass"], failing: ["bad", "checks fail"], running: ["", "checks running"] };

function backlogPanel(d) {
  const repos = inFleetOrder(d.repos || []);
  return ["", repos.length ? repos.map(backlogRepo) : [h("div", { class: "pdim" }, "No repository has a backlog yet.")]];
}

function backlogRepo(r) {
  const asking = (r.asking || []).filter((i) => !panels.keptOrDropped.has(`${r.repo}/${i.id}`));
  const words = [`${r.length} on the backlog`, r.asks ? `${r.asks} ${r.asks === 1 ? "asks" : "ask"} for a yes` : "",
    r.issues ? `${plural(r.issues, "issue")} to judge` : ""].filter(Boolean).join(" · ");
  const more = (r.asking || []).length < r.asks ? r.asks - (r.asking || []).length : 0;
  return h("div", { class: "bk", "data-m": `bk ${r.repo}` }, h("span", { class: "rn" }, r.repo), " ", h("span", { class: "pdim" }, words),
    r.error ? h("div", { class: "bline note" }, r.error) : "",
    (r.prs || []).map((pr) => prLine(r.repo, pr)),
    asking.map((i) => askLine(r.repo, i)),
    more ? h("div", { class: "bline" }, `and ${more} more that ask: bullpen later lists them`) : "",
    r.next ? h("div", { class: "bline" }, "Next", h("span", { class: "tt" }, h("b", {}, r.next.id), ` ${r.next.title}`)) : "");
}

function prLine(repo, pr) {
  const [cls, checks] = CHECKS[pr.checks] || ["", ""];
  return h("a", { class: "bline pr", href: hashOf(repo, pr.id, "worker"), title: `${pr.id}: ${pr.title}`, "data-m": `pr ${repo}/${pr.id}` }, pr.name,
    h("span", { class: "tt" }, `${pr.id} ${pr.title}`), checks ? h("span", { class: cls }, checks) : "",
    pr.feedback ? h("span", { class: "note" }, plural(pr.feedback, "new comment")) : "");
}

function askLine(repo, item) {
  const k = `${repo}/${item.id}`, busy = panels.running.get(k), dropping = panels.droppingAsks === k;
  const btn = (label, does, cls) => h("button", { class: `btn small ${cls || ""}`, type: "button", "data-later": does, "data-key": k,
    disabled: !!busy || !live }, label);
  return h("div", { class: dropping ? "ask dropping" : "ask", "data-m": `ask ${k}` },
    h("span", { class: "tt", title: [item.title, item.by && `asked by ${item.by === "issue" ? "an issue" : item.by}`].filter(Boolean).join(": ") },
      h("b", {}, item.id), ` ${item.title}`, item.issue ? ` (#${item.issue})` : ""),
    busy ? h("span", { class: "said" }, busy === "keep" ? "Keeping…" : "Dropping…")
      : dropping ? [h("span", { class: "q" }, "Drop it?"), btn("Drop", "drop", "red"), btn("Cancel", "cancel", "ghost")]
        : [btn("Keep", "keep"), btn("Drop", "ask", "ghost")]);
}

async function later(k, action) {
  const [repo, id] = k.split("/");
  panels.droppingAsks = "";
  panels.running.set(k, action);
  drawMission();
  const out = await post(`/api/later/${enc(repo)}/${enc(id)}/${action}`);
  panels.running.delete(k);
  if (out.ok) panels.keptOrDropped.add(k);
  if (!out.ok) toast(`${id}: ${out.error || "It didn't work."}`, true);
  else if (out.said) toast(out.said);
  drawMission();
}

function healthPanel(d) {
  const doc = d.doctor || {}, lines = (d.lines || []).map(healthLine);
  if (doc.error) lines.push(h("div", { class: "hline" }, h("span", { class: "dot quiet" }), h("span", {}, `doctor couldn't run: ${doc.error}`)));
  return [doctorWords(doc), lines.length ? lines : [h("div", { class: "big green" }, "All well")]];
}

function doctorWords(doc) {
  if (doc.running) return "doctor runs now…";
  if (!doc.at) return "";
  const a = ago(Date.parse(doc.at));
  return a === "now" ? "doctor just now" : `doctor ${a} ago`;
}

function healthLine(l) {
  const tag = l.id ? "a" : "div";
  return h(tag, { class: `hline ${l.level}`, href: l.id ? hashOf(l.repo, l.id, "worker") : false },
    h("span", { class: `dot ${l.level === "fail" ? "red" : "amber"}` }),
    h("span", {}, l.repo ? [h("span", { class: "rn" }, l.repo), " "] : "", l.text));
}

function checkBtn(d) {
  const running = !!(d && d.doctor && d.doctor.running);
  return h("button", { class: "btn small ghost", type: "button", "data-check": "doctor", disabled: running || !live,
    title: "Run bullpen doctor --all-repos now" }, "Check now");
}

async function checkNow() {
  const out = await post("/api/mission/check");
  if (out.error) toast(out.error, true);
}

const DRAW = { limit: limitPanel, health: healthPanel, stats: statsPanel, backlog: backlogPanel };

document.addEventListener("click", (e) => {
  const sw = e.target.closest("[data-panel]");
  if (sw) return setPanel(sw.dataset.panel, !panelsOn().some((p) => p.key === sw.dataset.panel));
  const hide = e.target.closest("[data-hide]");
  if (hide) return setPanel(hide.dataset.hide, false);
  const check = e.target.closest("[data-check]");
  if (check) return void (check.disabled || checkNow());
  const l = e.target.closest("[data-limit]");
  if (l && !l.disabled) {
    if (l.dataset.limit === "clear") return clearLimit(l.dataset.scope);
    panels.clearing = l.dataset.limit === "ask" ? l.dataset.scope : "";
    return drawMission();
  }
  const b = e.target.closest("[data-later]");
  if (!b || b.disabled) return;
  const does = b.dataset.later, k = b.dataset.key;
  if (does === "ask" || does === "cancel") {
    panels.droppingAsks = does === "ask" ? k : "";
    return drawMission();
  }
  later(k, does);
});
