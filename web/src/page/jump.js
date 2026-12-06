// ⌘K: jump to any row by its ID, title or repository; Mission, first; and the next that needs you.
"use strict";

const GROUPS = [["needs", "Needs you"], ["active", "Active"], ["done", "Done"]];

/** The next that needs you after the one shown, as go --next takes them. */
function nextNeeding() {
  return after(rows.filter((r) => r.group === "needs"), route());
}

function palRows() {
  const q = pal.q.trim().toLowerCase();
  const hits = rows.filter((r) => !q || `${r.id} ${r.title} ${r.repo}`.toLowerCase().includes(q));
  const out = [];
  const next = !q && nextNeeding();
  if (!q || "mission".includes(q)) out.push({ head: "Go" }, { row: { mission: true }, key: "m", text: "Mission: the whole fleet" });
  if (next) out.push(...(out.length ? [] : [{ head: "Go" }]), { row: next, key: "n", text: `The next that needs you: ${next.id}${next.since ? `, waiting ${ago(next.since)}` : ""}` });
  const cols = [!phoneWide() && sideFound(q) ? { row: { col: "side" }, key: SIDE.key, text: sideWords() } : null,
    modeFound(q) ? { row: { mode: otherMode().key }, key: "]", text: `Switch to ${otherMode().name}` } : null].filter(Boolean);
  const page = cols.length ? [{ head: "The page" }, ...cols] : [];
  if (!q) out.push(...page);
  for (const [g, name] of GROUPS) {
    const these = hits.filter((r) => r.group === g);
    if (these.length) out.push({ head: name }, ...these.map((r) => ({ row: r })));
  }
  if (q) out.push(...page);
  return out;
}

/** Whether a search finds the left column's rows: each of its words, but "the", starts one of the row's. */
function sideFound(q) {
  return !q || wordsFound([SIDE.hidden ? "show" : "hide", chiefMode() ? "chief" : "sidebar", "left", "column", "collapse", "expand"], q);
}
const modeFound = (q) => !q || wordsFound(["switch", "to", "chief", "fleet", "mode", "left", "column", "toggle"], q);
function wordsFound(words, q) {
  const asked = q.split(/\s+/).filter((w) => w && w !== "the");
  return asked.length > 0 && asked.every((a) => words.some((w) => w.startsWith(a)));
}

/** Text with what matches the search underlined, as text nodes. */
function marked(text, q) {
  if (!q) return [text];
  const out = [], low = text.toLowerCase();
  let at = 0, i;
  while (q && (i = low.indexOf(q, at)) >= 0) {
    out.push(text.slice(at, i), h("mark", {}, text.slice(i, i + q.length)));
    at = i + q.length;
  }
  out.push(text.slice(at));
  return out;
}

function drawPalette() {
  $("veil").classList.toggle("on", pal.on);
  if (!pal.on) return;
  const list = $("pal-list"), q = pal.q.trim().toLowerCase();
  const items = palRows();
  const picks = items.filter((x) => x.row);
  pal.i = Math.min(pal.i, Math.max(0, picks.length - 1));
  let n = 0;
  const kids = items.map((x) => {
    if (x.head) return h("div", { class: "pal-h" }, x.head);
    const r = x.row, hl = n++ === pal.i;
    return h("a", { class: hl ? "pal-row hl" : "pal-row", href: r.col || r.mode ? false : r.mission ? MISSION : hashOf(r.repo, r.id, "worker"), "data-pick": n - 1,
      "data-col": r.col, "data-to": r.mode },
      r.mission ? svg(ICON.mission) : r.col || r.mode ? svg(ICON.side) : mark(r.mark), h("span", { class: "id" }, x.key || r.id),
      h("span", { class: "tt" }, x.text ? x.text : marked(r.title, q)), h("span", { class: "rp" }, x.text ? "" : r.repo));
  });
  if (!picks.length) kids.push(h("div", { class: "pal-none" }, q ? `Nothing open or closed lately matches “${pal.q}”.` : "Nothing to jump to yet."));
  list.replaceChildren(...kids);
  const hl = list.querySelector(".hl");
  if (hl) hl.scrollIntoView({ block: "nearest" });
  pal.picks = picks;
}

/** Open ⌘K, or close it: back to where the keyboard was, unless it goes to a row (`back`). */
function openPalette(on, back = true) {
  if (on) openList(false);
  if (on) openThemes(false);
  if (on && !pal.on) pal.from = placeNow();
  const was = pal.on;
  if (was && act.confirm) unread(); // it may have changed under this
  pal.on = on;
  pal.q = "";
  pal.i = 0;
  $("pal-in").value = "";
  drawPalette();
  if (on) $("pal-in").focus();
  else $("pal-in").blur(); // a hidden field can keep the keyboard
  if (was && !on && back) pal.from();
}

/** A key while ⌘K is open. */
function jumpKey(e) {
  const picks = pal.picks || [];
  if (e.key === "Escape") {
    e.preventDefault();
    openPalette(false);
  } else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && picks.length) {
    e.preventDefault();
    pal.i = (pal.i + (e.key === "ArrowDown" ? 1 : -1) + picks.length) % picks.length;
    drawPalette();
  } else if (e.key === "Enter" && picks[pal.i]) {
    e.preventDefault();
    goTo(picks[pal.i].row);
  }
}

/** Show a row's chat, its section opened: it may be the one shown, its section closed
 * since. */
function goTo(r) {
  if (!r) return;
  if (r.mission) return void goMission();
  if (r.col) return void (openPalette(false), hideSide(!SIDE.hidden));
  if (r.mode) return void (openPalette(false), pickTab(r.mode));
  const here = isSel(r, route());
  openPalette(false, here);
  reveal(r);
  drawSide();
  location.hash = hashOf(r.repo, r.id, "worker");
  if (here) showRow(); // another's is once it's drawn as the one shown (picked)
}
