// The sidebar: a section for each coordinator with its tasks under it (sections.js), what's
// open and closed in it (kept in the browser), and the counts at the top.
"use strict";

let sections = []; // the snapshot's, as sectionsOf has them
// What's open and closed: a section the person opened or closed by its key ({open}, and
// for a closed one `seen`, what in it needed them then), a Done opened, and Quiet.
let fold = { sections: {}, done: {}, quiet: false };
let shownRow = ""; // the row shown ("repo/id") whose section has been opened for it
const went = {}; // the row each count went to last, for a phone's list, where none is shown
let listTop = 0; // where the list is scrolled to, kept while a phone shows a chat
let listSeen = false; // it was there to be scrolled when last drawn

// ---------- kept in the browser ----------
function keep(name, value) {
  try { localStorage.setItem(name, JSON.stringify(value)); } catch (e) { /* kept for this visit only */ }
}
function kept(name) {
  try { return JSON.parse(localStorage.getItem(name)); } catch (e) { return null; }
}
const isObject = (v) => !!v && typeof v === "object" && !Array.isArray(v);
const oneOf = (v) => (isObject(v) ? v : {});
function readFold() {
  const k = oneOf(kept("side"));
  fold = { sections: oneOf(k.sections), done: oneOf(k.done), quiet: k.quiet === true };
}
const keepFold = () => keep("side", fold);

// ---------- what's open ----------
/** A section's open until it's closed; one in Quiet is closed until it's opened. */
function isOpen(s) {
  const f = fold.sections[s.key];
  return isObject(f) ? f.open === true : !s.quiet;
}
function setOpen(s, open) {
  fold.sections[s.key] = open ? { open } : { open, seen: wanting(s) };
}

/** Open a closed section once something in it starts to need the person: what it's not
 * known to have had when they closed it, or since. */
function openWanting() {
  let changed = false;
  for (const s of sections) {
    const f = fold.sections[s.key];
    if (isOpen(s)) continue;
    const now = wanting(s), seen = isObject(f) && Array.isArray(f.seen) ? f.seen : [];
    if (now.some((w) => !seen.includes(w))) setOpen(s, true);
    else if (now.length < seen.length) f.seen = now;
    else continue;
    changed = true;
  }
  if (changed) keepFold();
}

/** Open what a row is in, so it's there to be seen. */
function reveal(r) {
  const s = sectionFor(sections, r);
  if (!s) return;
  if (s.quiet) fold.quiet = true;
  if (r !== s.coord && !isOpen(s)) setOpen(s, true);
  if (s.done.includes(r)) fold.done[s.key] = true;
  keepFold();
}

/** Open what the row shown is in, once: the person may close it again. Whether it did. */
function revealShown() {
  const sel = route(), key = sel ? `${sel.repo}/${sel.id}` : "";
  if (key === shownRow) return false;
  const r = rowFor(sel);
  if (sel && !r) return false; // not in the snapshot yet
  shownRow = key;
  if (r) reveal(r);
  return !!r;
}

/** The row shown, scrolled to where it's seen. */
function showRow() {
  const el = $("groups").querySelector('[aria-current="page"]');
  if (el) el.scrollIntoView({ block: "nearest" });
}

/** Press on one of the sidebar's own buttons (the rows are links). */
function pressSide(b) {
  const s = sections.find((x) => x.key === b.dataset.s);
  if (b.dataset.side === "count") return goCount(b.dataset.kind);
  if (b.dataset.side === "quiet") fold.quiet = !fold.quiet;
  else if (s && b.dataset.side === "section") setOpen(s, !isOpen(s));
  else if (s && b.dataset.side === "done") {
    if (fold.done[s.key]) delete fold.done[s.key];
    else fold.done[s.key] = true;
  }
  keepFold();
  drawSide();
}

/** Go to the next row a count counts, after the one shown, or the one it went to last
 * when none is (a phone's list). */
function goCount(kind) {
  const r = after(rows.filter(kind === "amber" ? wants : awaiting), route() || went[kind]);
  if (!r) return;
  went[kind] = { repo: r.repo, id: r.id };
  goTo(r);
}

// ---------- drawing ----------
/** Note where the list is scrolled to, while it's there (a phone's goes for a chat). */
function noteScroll() {
  const box = $("groups");
  if (box.clientHeight) listTop = box.scrollTop;
}

function drawSide() {
  const sel = route();
  const box = $("groups");
  if (listSeen) noteScroll();
  const refocus = keepSideFocus();
  const kids = [];
  if (!fleet) {
    kids.push(h("div", { class: "side-note" }, "Reading what bullpen runs…"));
  } else if (fleet.error) {
    kids.push(h("div", { class: "side-note bad" }, `bullpen's state can't be read: ${fleet.error}`));
  } else if (!rows.length) {
    kids.push(h("div", { class: "side-note" }, "Nothing yet. Run bullpen up in a repository to start its coordinator."));
  }
  for (const s of sections.filter((x) => !x.quiet)) kids.push(sectionEl(s, sel));
  const quiet = sections.filter((x) => x.quiet);
  if (quiet.length) {
    kids.push(h("div", { class: "sect quiet" },
      foldLine("quiet", "", fold.quiet, "Quiet", quiet.length), fold.quiet ? quiet.map((s) => sectionEl(s, sel)) : ""));
  }
  box.replaceChildren(...kids);

  const needs = rows.filter((r) => r.group === "needs");
  const amber = needs.filter(wants).length, green = needs.length - amber;
  $("counts").replaceChildren(
    amber ? countEl("amber", `${amber} ${amber === 1 ? "needs" : "need"} you`, [h("span", { class: "dot" }), amber]) : "",
    green ? countEl("green", `${green} ready or finished`, `✓ ${green}`) : "",
  );
  refocus();
  listSeen = box.clientHeight > 0;
  if (listSeen) box.scrollTop = listTop;
  document.title = needs.length ? `${needs.length} ${needs.length === 1 ? "needs" : "need"} you · bullpen` : "bullpen";
  const n = fleet && fleet.repos ? fleet.repos.length : 0;
  $("live").classList.toggle("on", live);
  $("live-words").textContent = live ? `Live · ${n} ${n === 1 ? "repository" : "repositories"}` : "Reconnecting…";
}

/** A count at the top: a button to the next row it counts. */
function countEl(kind, words, kids) {
  return h("button", { class: "count", type: "button", "data-side": "count", "data-kind": kind, "data-k": `count ${kind}`,
    title: words, "aria-label": `${words}: go to the next` }, h("span", { class: `chip ${kind}` }, kids));
}

/** Keep the keyboard's place over a redraw: the control with the same data-k, else its
 * section's header (a task closed, a section folded), else the list. */
function keepSideFocus() {
  const el = document.activeElement;
  if (!el || !el.dataset || !el.dataset.k || !$("side").contains(el)) return () => {};
  const { k, s } = el.dataset;
  return () => {
    const all = [...$("side").querySelectorAll("[data-k]")];
    const to = all.find((x) => x.dataset.k === k) || (s && all.find((x) => x.dataset.s === s)) || $("jump");
    to.focus({ preventScroll: true });
  };
}

function isSel(r, sel) {
  return sel && sel.repo === r.repo && sel.id === r.id;
}

function sectionEl(s, sel) {
  const open = isOpen(s), name = s.coord ? `${s.repo} ${s.coord.id}` : s.repo;
  const kids = s.tasks.length + s.done.length > 0;
  return h("div", { class: "sect", role: "group", "aria-label": name },
    h("div", { class: "sect-h" }, s.coord ? coordEl(s, sel, open) : h("div", { class: "row coord" }, sectionWords(s, open)),
      kids ? h("button", { class: "fold", type: "button", "data-side": "section", "data-s": s.key, "data-k": `fold ${s.key}`,
        "aria-expanded": String(open), "aria-label": `${name}'s tasks` }, svg(ICON.chev)) : ""),
    open && kids ? h("div", { class: "nest" }, s.tasks.map((r) => rowEl(r, sel, s.key)), doneEl(s, sel)) : "");
}

/** A coordinator's row, its section's header: to its chat. */
function coordEl(s, sel, open) {
  const c = s.coord, on = isSel(c, sel);
  const cls = ["row", "coord", c.status === "blocked" ? "wash" : "", on ? "sel" : ""].filter(Boolean).join(" ");
  return h("a", { class: cls, href: hashOf(c.repo, c.id, "worker"), "aria-current": on ? "page" : false, title: c.coord.text || false,
    "data-s": s.key, "data-k": `row ${s.key}` }, sectionWords(s, open));
}
function sectionWords(s, open) {
  const c = s.coord, blocked = c && c.status === "blocked";
  const amber = open ? 0 : s.tasks.filter(wants).length, green = open ? 0 : s.tasks.filter(awaiting).length;
  return [h("span", { class: "mk" }, mark(c ? markFor(c) : "c-unknown")),
    h("span", {},
      h("span", { class: "l1" }, h("span", { class: "name" }, s.repo), c ? h("span", { class: "id" }, c.id) : "",
        h("span", { class: "end" },
          amber ? h("span", { class: "chip amber" }, h("span", { class: "dot" }), amber, h("span", { class: "hear" }, amber === 1 ? " needs you" : " need you")) : "",
          green ? h("span", { class: "chip green" }, `✓ ${green}`, h("span", { class: "hear" }, " ready or finished")) : "",
          blocked ? ageEl(c) : "")),
      h("span", { class: "d" }, sectionLine(s)))];
}

function ageEl(r) {
  const age = ago(r.since);
  return age ? h("span", { class: r.overdue ? "age over" : "age", title: r.overdue ? "Waiting over 5 minutes" : false }, age) : "";
}

/** A task's row: what needs you, stopped, is ready or finished has up to two lines of its
 * title and three of its words (more when it's shown); the rest a line each. */
function rowEl(r, sel, key) {
  const on = isSel(r, sel), full = r.group === "needs", done = r.group === "done";
  const cls = ["row", full ? "" : "small", r.status === "needs" ? "wash" : "", on ? "sel" : "", done ? "dim" : ""].filter(Boolean).join(" ");
  const id = h("span", { class: "id" }, r.id), line = h("span", { class: "line" }, r.line);
  return h("a", { class: cls, href: hashOf(r.repo, r.id, on ? sel.who : "worker"), "aria-current": on ? "page" : false,
    title: r.line || false, "data-s": key, "data-k": `row ${key} ${r.id}` },
    h("span", { class: "mk" }, mark(markFor(r))),
    h("span", {},
      h("span", { class: "l1" }, id, full ? "" : line, ageEl(r)),
      h("span", { class: "t" }, r.title),
      full ? h("span", { class: "d" }, line, r.risk ? risk(r.risk, "", r.task.risk.why) : "") : ""));
}

/** The tasks closed lately, behind one line. */
function doneEl(s, sel) {
  if (!s.done.length) return "";
  const open = fold.done[s.key] === true;
  return [foldLine("done", s.key, open, "Done today and yesterday", s.done.length), ...(open ? s.done.map((r) => rowEl(r, sel, s.key)) : [])];
}

/** One closed line with its count: Done at a section's end, Quiet at the list's. */
function foldLine(what, key, open, words, n) {
  return h("button", { class: `fold-line ${what}`, type: "button", "data-side": what, "data-s": key || false, "data-k": `${what} ${key}`,
    "aria-expanded": String(open) }, svg(ICON.chev), h("span", {}, words), h("span", { class: "n" }, n));
}

function risk(level, suffix, why) {
  return h("span", { class: `risk ${level}`, title: why || false }, h("i"), level, suffix ? h("span", { class: "of" }, suffix) : null);
}
