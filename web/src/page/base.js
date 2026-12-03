// bullpen web's page (docs/prd/web.md): what every script here uses: what the page knows
// (its state), elements and icons, the board's marks and words, times, and the hash that
// says what's shown (#mission, #repo/BP-3, #repo/BP-3/reviewer, #repo/c1, with /term its screen;
// on Mission, what's shown is the chief's chat, #mission/term its screen).
// The scripts are plain ones sharing one scope, run in index.html's order, this one first
// and app.js, which starts the page, last. The page draws what the server sends and
// decides little itself: the groups, the board's words and the chat items are the
// server's, and which section a row is under is sections.js's. What an agent said and a
// screen's lines come as HTML the server escaped and go in as they are; everything else
// goes in as text.
"use strict";

const $ = (id) => document.getElementById(id);

// ---------- state ----------
let fleet = null; // the latest snapshot
let rows = []; // the coordinators and tasks, in the server's groups' order (rowsOf)
let live = false; // the event stream is open
let stream = null;
let retry; // the timer that opens a refused stream again
let shown; // the key of what's shown (keyOf), once something is
let shownView; // and its view: "chat" or "term"
let chat = null; // the chat shown: {key, state, items, more, source, why, agent, cursor, transcript, error, lost, turn}
const opened = new Set(); // the tool lines opened, by item ID
const pal = { on: false, q: "", i: 0 };

// ---------- small helpers ----------
/** An element: h("div", {class: "x"}, child, "text", …); text is always text. */
function h(tag, attrs, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v === false || v == null) continue;
    if (k === "class") el.className = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const k of kids.flat()) {
    if (k == null || k === false) continue;
    el.append(k instanceof Node ? k : document.createTextNode(String(k)));
  }
  return el;
}

/** Our own SVG (never data) as an element. */
function svg(markup) {
  const t = document.createElement("template");
  t.innerHTML = markup.trim();
  return t.content.firstChild;
}

const ICON = {
  chev: '<svg class="chev" width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M3.5 2l3 3-3 3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  up: '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 13V3.5M3.8 7.5L8 3.3l4.2 4.2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  back: '<svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M12.5 4l-6 6 6 6" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  more: '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><g fill="currentColor"><circle cx="3" cy="8" r="1.5"/><circle cx="8" cy="8" r="1.5"/><circle cx="13" cy="8" r="1.5"/></g></svg>',
  doc: '<svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 1.8h5.2L12.5 5v9.2H4z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>',
  side: '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.7" y="2.7" width="12.6" height="10.6" rx="2.2" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M6.2 3v10" stroke="currentColor" stroke-width="1.4"/></svg>',
  chief: '<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><rect x="1.7" y="2.7" width="12.6" height="10.6" rx="2.2" fill="none" stroke="currentColor" stroke-width="1.4"/><path d="M9.8 3v10" stroke="currentColor" stroke-width="1.4"/></svg>',
  mission: '<svg class="m" viewBox="0 0 16 16" aria-hidden="true"><g fill="currentColor"><rect x="2" y="2" width="5" height="5" rx="1.4"/><rect x="9" y="2" width="5" height="5" rx="1.4"/><rect x="2" y="9" width="5" height="5" rx="1.4"/><rect x="9" y="9" width="5" height="5" rx="1.4" opacity=".45"/></g></svg>',
};

// The board's marks, drawn: a task's by its status, a coordinator's by its word.
const RING = (cls) => `<circle cx="8" cy="8" r="5" class="${cls}" stroke-width="2"/>`;
const ARC = (cls, d) => `<g class="spin"><path d="${d}" class="${cls}" stroke-width="2" stroke-linecap="round"/></g>`;
const MARKS = {
  needs: '<circle cx="8" cy="8" r="5" class="f-amber"/>',
  stopped: '<rect x="3" y="3" width="10" height="10" rx="2.5" class="f-red"/>',
  triage: '<circle cx="8" cy="8" r="5.2" class="s-ink2" stroke-width="1.5"/><circle cx="8" cy="8" r="2.2" class="s-ink2" stroke-width="1.5"/>',
  ready: '<path d="M3.5 8.4l3 3 6-6.6" class="s-green" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
  finished: '<path d="M8 2.5l5.5 5.5L8 13.5 2.5 8z" class="f-green"/>',
  review: RING("s-blue-fill") + ARC("s-blue", "M8 3a5 5 0 0 1 5 5"),
  working: RING("s-line2") + ARC("s-ink2", "M8 3a5 5 0 0 1 4.3 2.5"),
  todo: '<circle cx="8" cy="8" r="5" class="s-ink3" stroke-width="1.6" stroke-dasharray="1.6 2.3"/>',
  done: '<circle cx="8" cy="8" r="2.2" class="f-ink3"/>',
  dropped: '<path d="M4.5 8h7" class="s-ink3" stroke-width="1.8" stroke-linecap="round"/>',
  "c-working": RING("s-line2") + ARC("s-ink2", "M8 3a5 5 0 0 1 4.3 2.5"),
  "c-idle": '<circle cx="8" cy="8" r="5" class="s-ink3" stroke-width="1.6"/>',
  "c-blocked": '<circle cx="8" cy="8" r="5" class="f-amber"/>',
  "c-unknown": '<circle cx="8" cy="8" r="5" class="s-ink3" stroke-width="1.6" stroke-dasharray="1.6 2.3"/>', // the board's: todo's dotted ring
  "c-gone": '<path d="M4.5 4.5l7 7M11.5 4.5l-7 7" class="s-amber" stroke-width="2" stroke-linecap="round"/>',
};
function mark(kind) {
  const body = MARKS[kind] || MARKS.done;
  return svg(`<svg class="m" viewBox="0 0 16 16" aria-hidden="true">${body}</svg>`);
}

const STATUS = {
  needs: "Needs you", stopped: "Stopped", triage: "Coordinator on it", ready: "Ready to accept",
  finished: "Finished", review: "In review", working: "Working", todo: "Queued", done: "Done", dropped: "Dropped",
};
const COORD = { working: "Working", idle: "Idle", blocked: "Blocked at a prompt", gone: "Gone", unknown: "Not known" };
const upper = (s) => (s ? s[0].toUpperCase() + s.slice(1) : s);

/** "now", "6m", "2h", "1d", as the board says an age. */
function ago(ms) {
  if (!ms) return "";
  const s = Math.max(0, (Date.now() - ms) / 1000);
  for (const [u, n] of [["d", 86400], ["h", 3600], ["m", 60]]) if (s >= n) return Math.floor(s / n) + u;
  return "now";
}
/** A length of time as the chat's items say it: "26 s", "4 min 38 s", "1 h 29 min". */
function span(ms) {
  const t = Math.floor((ms || 0) / 1000), hr = Math.floor(t / 3600), m = Math.floor(t / 60) % 60, s = t % 60;
  if (!hr && !m) return `${s} s`;
  if (!hr) return m < 10 && s ? `${m} min ${s} s` : `${m} min`;
  return m ? `${hr} h ${m} min` : `${hr} h`;
}
function clock(at) {
  const d = new Date(at);
  if (isNaN(d)) return "";
  const t = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  return d.toDateString() === new Date().toDateString() ? t : `${d.toLocaleDateString([], { day: "numeric", month: "short" })}, ${t}`;
}
let ahead = null; // how far this browser's clock is ahead of the server's, in ms: the least an answer's Date has said, while that can be so
/** Note the server's clock, by an answer that just came to what was asked `from` then. */
function noteClock(res, from) {
  const at = stamp(res.headers.get("Date"));
  if (!at) return;
  const moved = ahead !== null && from - at - 1000 > ahead + 500; // it's more than the least even as it was asked: a clock was put right
  ahead = Math.min(moved || ahead === null ? Infinity : ahead, Date.now() - at - 500); // a Date is whole seconds
}
const stamp = (s) => (s ? Date.parse(s) || 0 : 0);

// ---------- where we are: the hash ----------
const MISSION = "#mission";
const onMission = () => location.hash === MISSION || location.hash === `${MISSION}/term`;
const isChief = (sel) => !!sel && sel.repo === "" && sel.id === "chief";
/** {repo, id, who, view} from #repo/ID[/reviewer][/term], or null; on Mission, the chief's. */
function route() {
  if (onMission()) return { repo: "", id: "chief", who: "worker", view: location.hash.endsWith("/term") ? "term" : "chat" };
  const parts = location.hash.slice(1).split("/").filter(Boolean).map(decodeURIComponent);
  if (parts.length < 2) return null;
  const view = parts.length > 2 && parts[parts.length - 1] === "term" ? "term" : "chat";
  return { repo: parts[0], id: parts[1], who: parts[2] === "reviewer" ? "reviewer" : "worker", view };
}
function hashOf(repo, id, who, view) {
  if (isChief({ repo, id })) return MISSION + (view === "term" ? "/term" : "");
  return "#" + [repo, id].map(encodeURIComponent).join("/") + (who === "reviewer" ? "/reviewer" : "") + (view === "term" ? "/term" : "");
}
const keyOf = (r) => r && `${r.repo}/${r.id}/${r.who}`;
