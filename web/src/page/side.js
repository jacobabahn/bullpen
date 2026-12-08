// The sidebar: a section for each coordinator with its tasks under it (sections.js; their
// order is order.js's), what's open and closed in it (kept in the browser), and the counts
// at the top.
"use strict";

let sections = []; // the snapshot's, as sectionsOf has them
// What's open and closed: a section the person opened or closed by its key ({open}, and
// for a closed one `seen`, what in it needed them then), a Done opened, and Quiet.
let fold = { sections: {}, done: {}, quiet: false };
let shownRow = ""; // the row shown ("repo/id") whose section has been opened for it
const went = {}; // the row each count went to last, for a phone's list, where none is shown
let lastRow = null; // the row shown last ({repo, id}): a phone's list marks it
let listTop = 0; // where the list is scrolled to, kept while a phone shows a chat
let listSeen = false; // it was there to be scrolled when last drawn

// ---------- kept in the browser ----------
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
/** Done is closed until it's opened, but for one that's all a section in Quiet has. */
function doneOpen(s) {
  return s.key in fold.done ? fold.done[s.key] === true : s.quiet && !s.tasks.length;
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
  const sel = isChief(route()) ? null : route(), key = sel ? `${sel.repo}/${sel.id}` : "";
  if (sel) lastRow = { repo: sel.repo, id: sel.id };
  if (key === shownRow) return false;
  const r = rowFor(sel);
  if (sel && !r) return false; // not in the snapshot yet
  shownRow = key;
  if (r) reveal(r);
  return !!r;
}

/** The row shown, scrolled to where it's seen; not under a section that's being dragged. */
function showRow() {
  if (!listHeld()) seeRow($("groups").querySelector('[aria-current="page"]'));
}
/** Scroll the list to where a row is seen: not under its section's header, which stays at
 * the top. */
function seeRow(el) {
  if (!el) return;
  const box = $("groups"), head = el.closest(".nest") ? el.closest(".sect").firstChild.offsetHeight : 0;
  el.scrollIntoView({ block: "nearest" });
  const under = box.getBoundingClientRect().top + head - el.getBoundingClientRect().top;
  if (under > 0) box.scrollTop -= under + 4;
}

/** Press on one of the sidebar's own buttons (the rows are links). `all`, with alt held,
 * opens or closes every section. */
function pressSide(b, all) {
  const s = sections.find((x) => x.key === b.dataset.s);
  if (b.dataset.side === "count") return goCount(b.dataset.kind);
  if (b.dataset.side === "order") return defaultOrder();
  if (b.dataset.side === "quiet") fold.quiet = !fold.quiet;
  else if (s && b.dataset.side === "section") {
    const open = !isOpen(s);
    for (const x of all && !s.quiet ? sections.filter((y) => !y.quiet) : [s]) setOpen(x, open);
  } else if (s && b.dataset.side === "done") fold.done[s.key] = !doneOpen(s);
  keepFold();
  drawSide();
}

/** Go to the next row a count counts, after the one shown, or the one it went to last
 * when none is (a phone's list). */
function goCount(kind) {
  const r = after(rows.filter((x) => kindOf(x) === kind), route() || went[kind]);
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
  const box = $("groups"), held = listHeld();
  if (listSeen) noteScroll();
  const refocus = keepSideFocus();
  const kids = [missionRow()];
  if (!fleet) {
    kids.push(h("div", { class: "side-note" }, "Reading what bullpen runs…"));
  } else if (fleet.error) {
    kids.push(h("div", { class: "side-note bad" }, `bullpen's state can't be read: ${fleet.error}`));
  } else if (!rows.length) {
    kids.push(h("div", { class: "side-note" }, "Nothing yet. Run bullpen up in a repository to start its coordinator."));
  }
  for (const s of inOrder().filter((x) => !x.quiet)) kids.push(sectionEl(s, sel));
  const quiet = sections.filter((x) => x.quiet);
  if (quiet.length) {
    kids.push(h("div", { class: "sect quiet", "data-m": "quiet" },
      foldLine("quiet", "", fold.quiet, "Quiet", quiet.length, "Coordinators that are gone, with nothing waiting on you"), fold.quiet ? quiet.map((s) => sectionEl(s, sel)) : ""));
  }
  if (orderChanged()) kids.push(orderBack());
  if (!held) patchKids(box, kids);

  const n = tally(rows);
  patchKids($("counts"), fleet && !fleet.error && rows.length ? countEls(n) : []);
  refocus();
  listSeen = box.clientHeight > 0;
  if (listSeen) box.scrollTop = listTop;
  markBeyond();
  const waits = n.amber + n.red;
  document.title = waits ? `${countWords("amber", waits)} · bullpen` : n.green ? `${countWords("green", n.green)} · bullpen` : "bullpen";
  $("live").classList.toggle("on", live);
  $("live").title = live ? "Live" : "Reconnecting…";
  $("live-words").textContent = live ? "" : "Reconnecting…";
  drawShowSide();
  drawMission();
  drawCard();
}

/** The counts at the top: each a button to the next row it counts. */
function countEls(n) {
  const els = KINDS.filter((k) => n[k]).map((k) => {
    const words = countWords(k, n[k]);
    return h("button", { class: "count", type: "button", "data-side": "count", "data-kind": k, "data-k": `count ${k}`,
      title: `Go to the next of the ${words}`, "aria-label": `${words}: go to the next` }, chip(k, words, true));
  });
  return n.amber + n.red ? els : [h("span", { class: "calm" }, "Nothing needs you"), ...els];
}
/** A count, with its kind's mark. */
function chip(kind, words, way) {
  return h("span", { class: `chip ${kind}` }, kind === "green" ? "✓" : h("i"), h("span", {}, words), way ? h("span", { class: "way", "aria-hidden": "true" }) : "");
}

/** Scrolled: say on the counts where what each counts is out of sight (above, below), and
 * mark the header that's stuck at the top, so what goes under it has an edge. */
function markBeyond() {
  const box = $("groups").getBoundingClientRect();
  const out = {};
  for (const el of listSeen ? $("groups").querySelectorAll("[data-kinds]") : []) {
    const r = el.getBoundingClientRect();
    const head = el.matches(".sect-h") ? 0 : el.closest(".sect").firstChild.offsetHeight;
    const way = r.bottom <= box.top + head ? "↑" : r.top > box.bottom - 20 ? "↓" : "";
    for (const k of way ? el.dataset.kinds.split(" ") : []) out[k] = out[k] && out[k] !== way ? "↕" : way;
  }
  for (const b of $("counts").querySelectorAll(".count")) {
    const at = b.querySelector(".way"), way = out[b.dataset.kind] || "";
    if (at.textContent !== way) at.textContent = way;
  }
  for (const el of $("groups").querySelectorAll(".sect-h")) {
    el.classList.toggle("stuck", el.parentElement.getBoundingClientRect().top < box.top - 1 && el.nextElementSibling !== null);
  }
}

// ---------- patching: what's drawn stays the same elements, so a hover, a turning mark, the
// keyboard's place and a turning arrow aren't lost to a redraw ----------
const patchKey = (el) => (el.dataset && (el.dataset.m || el.dataset.k)) || "";
function patchKids(box, kids) {
  const nodes = kids.flat().filter((k) => k != null && k !== false && k !== "");
  const keys = new Set(nodes.map(patchKey).filter(Boolean));
  const mine = new Map([...box.children].filter(patchKey).map((el) => [patchKey(el), el]));
  let at = box.firstChild;
  for (const kid of nodes) {
    while (at && patchKey(at) && !keys.has(patchKey(at))) at = dropped(at);
    const k = patchKey(kid);
    const el = k ? mine.get(k) : at && !patchKey(at) ? at : null;
    if (!el) box.insertBefore(kid, at);
    else {
      if (el === at) at = at.nextSibling;
      else moveTo(box, el, at);
      patch(el, kid);
    }
  }
  while (at) at = dropped(at);
}
/** Move an element that's there already; what's turning in it goes on from where it was. */
function moveTo(box, el, at) {
  if (box.moveBefore) return box.moveBefore(el, at); // the keyboard's place too
  const turning = () => el.getAnimations({ subtree: true });
  const was = new Map(turning().map((a) => [a.effect.target, a.startTime]));
  box.insertBefore(el, at);
  for (const a of turning()) if (was.get(a.effect.target) != null) a.startTime = was.get(a.effect.target);
}
function dropped(node) {
  const next = node.nextSibling;
  if (!leavesSlowly(node)) node.remove();
  return next;
}
function patch(el, to) {
  if (el.nodeName !== to.nodeName) return el.replaceWith(to);
  if (el.nodeType !== 1) {
    if (el.data !== to.data) el.data = to.data;
    return;
  }
  for (const { name } of [...el.attributes]) if (!to.hasAttribute(name)) el.removeAttribute(name);
  for (const { name, value } of [...to.attributes]) if (el.getAttribute(name) !== value) el.setAttribute(name, value);
  patchKids(el, [...to.childNodes]);
}

// ---------- keys ----------
/** What the arrows go through: the rows and the lines that open (a section's header with
 * no coordinator is its arrow), then Default order. */
function stops() {
  return [...$("groups").querySelectorAll("a.missionrow, a.row, .fold-line, .sect-h > div.row + .sect-end > .fold, .order-back")];
}
function goStop(el) {
  el.focus({ preventScroll: true });
  seeRow(el);
}
/** Where the keyboard is in the list, or null. */
function sideAt() {
  const at = document.activeElement;
  return at && at.dataset.k && $("groups").contains(at) ? at : null;
}
const stopIndex = (all, at) => all.indexOf((at.matches(".fold") && at.closest(".sect-h").querySelector("a.row")) || at);

/** The arrows in the list: up and down its rows, left and right close and open what one
 * is in. Whether the key was one of them. */
function sideKey(e) {
  const at = sideAt();
  if (!at) return false;
  const all = stops(), i = stopIndex(all, at);
  const to = { ArrowDown: all[i + 1], ArrowUp: all[i - 1], Home: all[0], End: all[all.length - 1] }[e.key];
  if (to) goStop(to);
  else if (e.key === "ArrowLeft" || e.key === "ArrowRight") turn(at, e.key === "ArrowRight");
  return !!to || e.key.startsWith("Arrow");
}
// The letters (keys.js) that go through the list, from anywhere on the page: j and k down
// and up its rows, h and l as left and right.
const SIDE_KEYS = { j: 1, k: -1, h: false, l: true };
/** A letter, from where the keyboard is in the list, else from the row that's open. Whether
 * there's a list for it. */
function sideLetter(key) {
  const all = stops();
  if (!all.length || !$("groups").clientHeight || colAway(COLS.side)) return false; // a phone's, behind a chat, or hidden
  const here = sideAt(), at = here || openStop(), does = SIDE_KEYS[key];
  if (typeof does === "number") {
    const i = at ? stopIndex(all, at) : -1;
    goStop(at ? all[i + does] || all[i] || all[0] : all[does > 0 ? 0 : all.length - 1]);
  } else if (at) {
    if (!here) goStop(at);
    turn(at, does);
  }
  return true;
}
/** The row that's open, or the closed line that hides it; null with none. */
function openStop() {
  const box = $("groups"), r = rowFor(route()), s = r && sectionFor(sections, r);
  const row = box.querySelector('[aria-current="page"]');
  if (row || !s) return row;
  const sect = [...box.querySelectorAll("[data-m]")].find((el) => el.dataset.m === `sect ${s.key}`);
  if (!sect) return box.querySelector(".fold-line.quiet");
  return (s.done.includes(r) && sect.querySelector(".fold-line.done")) || sect.querySelector(".sect-h a.row") || sect.querySelector(".fold");
}

/** Open or close what a control opens, or its section; what's open already goes to its
 * first row, and from a task's row, close goes to its section's header. */
function turn(at, open) {
  const sect = at.closest(".sect");
  const b = at.matches("[aria-expanded]") ? at : at.closest(".sect-h") ? sect.querySelector(".fold") : null;
  const first = at.closest(".sect-h") && sect.querySelector(".nest a.row, .nest .fold-line");
  if (b && (b.getAttribute("aria-expanded") === "true") !== open) pressSide(b);
  else if (open && first) goStop(first);
  else if (!open && at.closest(".nest")) goStop(sect.querySelector(".sect-h a.row") || sect.querySelector(".fold"));
}

/** Keep the keyboard's place over a redraw: the control with the same data-k, else its
 * section's header (a task closed, a section folded), else the row that was next. */
function keepSideFocus() {
  const el = document.activeElement;
  if (!el || !el.dataset || !el.dataset.k || !$("side").contains(el)) return () => {};
  const { k, s } = el.dataset;
  const was = stops().map((x) => x.dataset.k), from = was.indexOf(k);
  return () => {
    if (document.activeElement === el && el.isConnected) return;
    const all = [...$("side").querySelectorAll("[data-k]")];
    const by = (key) => all.find((x) => x.dataset.k === key);
    const next = from < 0 ? [] : [...was.slice(from), ...was.slice(0, from).reverse()];
    const to = by(k) || (s && all.find((x) => x.dataset.s === s)) || next.map(by).find(Boolean) || $("jump");
    to.focus({ preventScroll: true });
  };
}

function isSel(r, sel) {
  return sel && sel.repo === r.repo && sel.id === r.id;
}

/** The row marked as shown: the one shown, or on a phone's list, where none is, the last. */
function placed(r, sel) {
  return isSel(r, sel) ? "sel" : !sel && isSel(r, lastRow) ? "was" : "";
}

function sectionEl(s, sel) {
  const open = isOpen(s), name = s.coord ? `${s.repo} ${s.coord.id}` : s.repo;
  const kids = s.tasks.length + s.done.length > 0;
  const n = tally(s.tasks), has = KINDS.filter((k) => n[k]);
  const blocked = s.coord && s.coord.status === "blocked";
  const holds = !open && (n.amber ? "holds" : n.red ? "holds red" : "");
  const cls = ["sect-h", blocked ? "wash" : "", holds, open ? "" : "shut", s.coord ? placed(s.coord, sel) : "", kids ? "" : "lone"].filter(Boolean).join(" ");
  const kinds = [blocked ? "amber" : "", ...(open ? [] : has)].filter(Boolean).join(" ");
  return h("div", { class: "sect", role: "group", "aria-label": name, "data-m": `sect ${s.key}` },
    h("div", { class: cls, "data-kinds": kinds || false }, coordEl(s, sel, !open && has.length > 0),
      h("div", { class: "sect-end" }, blocked ? ageEl(s.coord) : "",
        kids ? h("button", { class: "fold", type: "button", "data-side": "section", "data-s": s.key, "data-k": `fold ${s.key}`,
          "aria-expanded": String(open), title: "Alt-click: every section", "aria-label": `${name}'s tasks${has.map((k) => `, ${countWords(k, n[k])}`).join("")}` },
          has.map((k) => chip(k, n[k])), svg(ICON.chev)) : "")),
    open && kids ? h("div", { class: "nest" }, s.tasks.map((r) => rowEl(r, sel, s.key)), doneEl(s, sel)) : "");
}

/** A coordinator's row, its section's header: to its chat (`brief`: beside the counts of
 * what's hidden). Left and right close and open the section from it. */
function coordEl(s, sel, brief) {
  const c = s.coord;
  const kids = [h("span", { class: "mk" }, mark(c ? markFor(c) : "c-unknown")),
    h("span", { class: "tx" },
      h("span", { class: "l1" }, h("span", { class: "name" }, s.repo), c ? h("span", { class: "id" }, c.id) : ""),
      h("span", { class: "d" }, sectionLine(s, brief)),
      c && c.status === "blocked" && c.coord.text ? h("span", { class: "asks" }, c.coord.text) : "")];
  if (!c) return h("div", { class: "row coord" }, kids);
  return h("a", { class: "row coord", href: hashOf(c.repo, c.id, "worker"), draggable: "false", "aria-current": isSel(c, sel) ? "page" : false, title: c.coord.text || false,
    "data-s": s.key, "data-k": `row ${s.key}` }, kids);
}

function ageEl(r) {
  const age = ago(r.since);
  return age ? h("span", { class: r.overdue ? "age over" : "age", title: r.overdue ? "Waiting over 5 minutes" : false }, age) : "";
}

/** A task's row: its ID, title and age, and under them its words when it needs you,
 * stopped, or is ready or finished; the rest say theirs in the tooltip and the chat, but
 * for what a queued one waits on. A working one has its sub-agents beside it (agents.js). */
function rowEl(r, sel, key) {
  const on = isSel(r, sel), full = r.group === "needs", kind = kindOf(r);
  const words = full || WAITS_ON.test(r.line) ? rowWords(r) : "";
  const cls = ["row", r.status === "needs" ? "wash" : "", r.status, placed(r, sel)].filter(Boolean).join(" ");
  const works = r.status === "working";
  const row = h("a", { class: cls, href: hashOf(r.repo, r.id, on ? sel.who : "worker"), "aria-current": on ? "page" : false,
    title: [r.title, r.line].filter(Boolean).join("\n"), "data-s": key, "data-k": `row ${key} ${r.id}`, "data-kinds": kind || false },
    h("span", { class: "mk" }, mark(markFor(r))),
    h("span", { class: "tx" },
      h("span", { class: "l1" }, h("span", { class: "t" }, h("span", { class: "id" }, r.id), " ", r.title), works ? slotEl(r) : ageEl(r)),
      words || r.risk ? h("span", { class: "d" }, wordsEl(r, words)) : ""));
  return h("div", { class: works && r.agents.length ? "task agents" : "task", "data-m": `task ${key} ${r.id}` }, row, works ? agentsEls(r, key) : "");
}
/** A row's words; a ready one's risk first, with its level's mark. */
function wordsEl(r, words) {
  if (!r.risk) return words;
  const [risk, rest] = riskWords(r, words);
  return [h("span", { class: `risk-mark ${r.risk}` }), risk, rest ? ` · ${rest}` : ""];
}

/** The tasks closed lately, behind one line. */
function doneEl(s, sel) {
  if (!s.done.length) return "";
  const open = doneOpen(s);
  return [foldLine("done", s.key, open, "Done", s.done.length, "Closed today and yesterday"), ...(open ? s.done.map((r) => rowEl(r, sel, s.key)) : [])];
}

/** One closed line with its count: Done at a section's end, Quiet at the list's. */
function foldLine(what, key, open, words, n, title) {
  return h("button", { class: `fold-line ${what}`, type: "button", "data-side": what, "data-s": key || false, "data-k": `${what} ${key}`,
    "aria-expanded": String(open), title: title || false }, svg(ICON.chev), h("span", {}, words), h("span", { class: "n" }, n));
}
