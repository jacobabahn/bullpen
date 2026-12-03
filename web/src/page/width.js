// The page's two columns that keep a width and can be hidden: the sidebar, on the left, and
// on Mission the chief's, on the right (chief.js); either can be moved to the other side of
// the main part (the class side-right or chief-left on the page's root). Each has a handle on
// its inner edge (dragged, or moved with the keys), its width kept in this browser, and
// buttons and a key ([ and ]) that hide it and show it again, which is kept too, as its side
// is. With themes.js it isn't deferred: it runs before there's anything to paint, so the
// page is never drawn at one width or side and then another. It sets --side-w and
// --chief-w; the CSS clamps them to what fits, so a window made smaller shows less without
// changing what's kept. Hidden is the class side-away or chief-away on the page's root, at
// desktop width only.
"use strict";

// app.css and mission.css have these too, in the columns: what's shown before there's a handle
const COLS = {
  side: { id: "side", name: "the sidebar", usual: 356, least: 260, main: 420, home: "left", key: "[", width: "width", grip: "grip",
    words: ["sidebar"], inside: "#side, #grip", box: () => $("app"), can: () => !phoneWide(), place: () => listPlace() },
  chief: { id: "chief", name: "the chief", usual: 430, least: 320, main: 560, home: "right", key: "]", width: "chief-width", grip: "chief-grip",
    words: ["chief", "column"], inside: "#chief, #chief-grip", box: () => document.querySelector(".mgrid"), can: () => onMission() && !phoneWide() && !asDrawer(),
    place: () => null },
};
const STEP = 16, SLIDE = 200;
let colDrag = null; // a drag under way: {col, el, id, x, from, width, was, frame, place}
for (const c of Object.values(COLS)) {
  setWanted(c, readWidth(c));
  c.hidden = kept(`${c.id}-hidden`) === true;
  document.documentElement.classList.toggle(`${c.id}-away`, c.hidden);
  const at = kept(`${c.id}-at`);
  c.at = ["left", "right"].includes(at) ? at : c.home;
  placeCol(c);
}

function keep(name, value) {
  try { localStorage.setItem(name, JSON.stringify(value)); } catch (e) { /* kept for this visit only */ }
}
function kept(name) {
  try { return JSON.parse(localStorage.getItem(name)); } catch (e) { return null; }
}

/** The width kept, or the usual one: none kept, not one, or storage refused. */
function readWidth(c) {
  const w = kept(c.width);
  return Number.isFinite(w) && w >= c.least ? w : c.usual;
}

function setWanted(c, w) {
  c.wanted = w;
  document.documentElement.style.setProperty(`--${c.id}-w`, `${w}px`); // through the CSSOM: the page has no style attributes
}

// ---------- what fits ----------
/** The widest it may be: the main part, or the fleet, keeps its least. */
function colMost(c) {
  const box = c.box();
  if (!box) return c.least;
  const css = getComputedStyle(box);
  const room = box.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
  return Math.max(c.least, Math.floor(room - c.main));
}
const colFits = (c, w) => Math.round(Math.min(colMost(c), Math.max(c.least, w)));
const colShown = (c) => colFits(c, c.wanted);
const edgeOf = (c) => (c.at === "left" ? 1 : -1);

function tellWidth(c) {
  const grip = $(c.grip);
  if (!grip) return;
  const at = { now: colShown(c), min: c.least, max: colMost(c) };
  for (const [k, v] of Object.entries(at)) grip.setAttribute(`aria-value${k}`, v);
}

// ---------- changing it ----------
/** Show a width, with the list and a chat at its end where they were (`place`, listPlace's),
 * and the rest of the page told as it is of a window's resize: markBeyond, the composer
 * and the screen measure then. */
function showWidth(c, w, place) {
  const back = holdEnd();
  setWanted(c, w);
  putBack(place);
  window.dispatchEvent(new Event("resize")); // tellWidth too
  back();
}

function holdEnd() {
  const box = $("scroll") || $("term");
  const atEnd = box && box.scrollHeight - box.scrollTop - box.clientHeight < 40;
  return () => atEnd && box.isConnected && (box.scrollTop = box.scrollHeight);
}

/** Go to a width and keep it. One that shows as it does now keeps what was kept: at the
 * most a small window allows, a key doesn't lose the wider one. */
function goWidth(c, w) {
  if (colFits(c, w) === colShown(c)) return;
  showWidth(c, colFits(c, w), c.place());
  keep(c.width, c.wanted);
}
function resetWidth(c) {
  showWidth(c, c.usual, c.place());
  keep(c.width, c.usual);
}

// ---------- the list's place ----------
/** The first row that's whole in the list, and how far below what's over it: {el, off, top}. */
function listPlace() {
  for (const el of $("groups").querySelectorAll(".sect, .nest > .row, .fold-line")) {
    const off = placeOf(el);
    if (off >= 0) return { el, off, top: $("groups").scrollTop };
  }
  return null;
}
/** How far an element is below the list's top, or below its section's header there. */
function placeOf(el) {
  const head = el.closest(".nest") ? el.closest(".sect").firstChild.offsetHeight : 0;
  return el.getBoundingClientRect().top - $("groups").getBoundingClientRect().top - head;
}
function putBack(place) {
  if (!place || !place.el.isConnected) return;
  $("groups").scrollTop += placeOf(place.el) - place.off;
  place.top = $("groups").scrollTop;
}

// ---------- the handle ----------
const colOf = (el) => COLS[el.dataset.col];

function startDrag(e) {
  if (colDrag || e.button !== 0 || e.ctrlKey || !e.isPrimary) return;
  const el = e.currentTarget, c = colOf(el);
  el.setPointerCapture(e.pointerId);
  colDrag = { col: c, el, id: e.pointerId, x: e.clientX, from: colShown(c), was: c.wanted, width: colShown(c), frame: 0, place: c.place() };
  document.documentElement.classList.add("resizing");
  el.classList.add("dragged");
  window.addEventListener("keydown", escDrag, true);
}
function moveDrag(e) {
  const d = colDrag;
  if (!d || e.pointerId !== d.id) return;
  d.width = colFits(d.col, d.from + edgeOf(d.col) * (e.clientX - d.x));
  d.frame = d.frame || requestAnimationFrame(drawDrag);
}
/** The drag's width, at most once a frame. */
function drawDrag() {
  const d = colDrag;
  d.frame = 0;
  if (d.place && (!d.place.el.isConnected || $("groups").scrollTop !== d.place.top)) d.place = listPlace(); // scrolled meanwhile
  if (d.width !== colShown(d.col)) showWidth(d.col, d.width, d.place);
}
/** It ends: kept where it is, or put back; one that ends where it began changes nothing. */
function endDrag(back) {
  const d = colDrag;
  if (!d) return;
  cancelAnimationFrame(d.frame);
  if (back || d.width === d.from) d.width = d.from;
  drawDrag();
  colDrag = null;
  document.documentElement.classList.remove("resizing");
  d.el.classList.remove("dragged");
  window.removeEventListener("keydown", escDrag, true);
  if (d.el.hasPointerCapture(d.id)) d.el.releasePointerCapture(d.id);
  if (d.width === d.from) setWanted(d.col, d.was);
  else keep(d.col.width, d.col.wanted);
}
/** Esc during a drag is the drag's alone: a drawer stays open. */
function escDrag(e) {
  if (e.key !== "Escape") return;
  e.preventDefault();
  e.stopImmediatePropagation();
  endDrag(true);
}
const overDrag = (e) => colDrag && e.pointerId === colDrag.id && endDrag(false);

/** The handle's keys are its alone: the list's arrows aren't moved by them. */
function gripKey(e) {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  const c = colOf(e.currentTarget), now = colShown(c);
  const to = { ArrowLeft: now - edgeOf(c) * STEP, ArrowRight: now + edgeOf(c) * STEP, Home: c.least, End: colMost(c) }[e.key];
  if (to === undefined && e.key !== "Enter") return;
  e.preventDefault();
  e.stopPropagation();
  if (colDrag) return;
  if (to === undefined) resetWidth(c);
  else goWidth(c, to);
}

function bindGrip(el) {
  el.addEventListener("mousedown", (e) => e.preventDefault()); // the keyboard's place stays, and no text is selected
  el.addEventListener("pointerdown", startDrag);
  el.addEventListener("pointermove", moveDrag);
  for (const over of ["pointerup", "pointercancel", "lostpointercapture"]) el.addEventListener(over, overDrag);
  el.addEventListener("dblclick", (e) => resetWidth(colOf(e.currentTarget)));
  el.addEventListener("keydown", gripKey);
  return el;
}

function chiefGrip() {
  queueMicrotask(() => tellWidth(COLS.chief));
  return bindGrip(h("div", { class: "grip chief-grip", id: "chief-grip", role: "separator", tabindex: "0", "aria-orientation": "vertical",
    "aria-label": "The chief's width", "aria-controls": "chief", "data-col": "chief", title: "Drag to set the chief's width; double-click to set it back" }));
}

// ---------- hidden ----------
const phoneWide = () => matchMedia("(max-width: 720px)").matches;
const colAway = (c) => c.hidden && c.can();

function hideCol(c, on) {
  if (on === c.hidden || !c.can() || colDrag) return false;
  const back = holdEnd();
  const from = document.activeElement, root = document.documentElement;
  root.style.setProperty(`--${c.id}-was`, `${colShown(c)}px`);
  root.classList.add(`${c.id}-sliding`);
  c.hidden = on;
  root.classList.toggle(`${c.id}-away`, on);
  keep(`${c.id}-hidden`, on);
  const to = on ? document.querySelector(`#main .show-${c.id}`) : $(`hide-${c.id}`);
  if (from && from.closest(on ? c.inside : `.show-${c.id}`)) to ? to.focus({ preventScroll: true }) : from.blur();
  clearTimeout(c.timer);
  c.timer = setTimeout(() => {
    root.classList.remove(`${c.id}-sliding`);
    window.dispatchEvent(new Event("resize"));
    back();
  }, matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : SLIDE);
  return true;
}
const colWords = (c) => `${c.hidden ? "Show" : "Hide"} ${c.name}`;

// ---------- its side ----------
const otherSide = (c) => (c.at === "left" ? "right" : "left");
function placeCol(c) {
  document.documentElement.classList.toggle(`${c.id}-${c.home === "left" ? "right" : "left"}`, c.at !== c.home);
}

function moveCol(c) {
  if (!c.can() || colDrag) return false;
  const back = holdEnd();
  c.at = otherSide(c);
  keep(`${c.id}-at`, c.at);
  placeCol(c);
  window.dispatchEvent(new Event("resize"));
  back();
  return true;
}
const moveWords = (c) => `Move ${c.name} to the ${otherSide(c)}`;

function hideColBtn(c) {
  return h("button", { class: `btn ghost icon-btn hide-col hide-${c.id}`, id: `hide-${c.id}`, type: "button", "data-col": c.id,
    title: `Hide ${c.name} (${c.key})`, "aria-label": `Hide ${c.name}`, "aria-keyshortcuts": c.key }, svg(ICON[c.id]));
}
function showColBtn(c, waits) {
  const words = waits.map(([k, , w]) => w).join(", ");
  return h("button", { class: `btn ghost show-col show-${c.id}`, type: "button", "data-m": `show-${c.id}`, "data-col": c.id, title: `Show ${c.name} (${c.key})`,
    "aria-label": words ? `Show ${c.name}: ${words}` : `Show ${c.name}`, "aria-keyshortcuts": c.key },
    svg(ICON[c.id]), waits.map(([k, n]) => h("span", { class: `chip ${k}`, "data-m": k }, h("i"), h("span", { class: "num" }, n))));
}
function showSideBtn() {
  const n = tally(rows);
  return showColBtn(COLS.side, KINDS.slice(0, 2).filter((k) => n[k]).map((k) => [k, n[k], countWords(k, n[k])]));
}
const drawShowSide = () => document.querySelectorAll(".show-side").forEach((b) => patch(b, showSideBtn()));

document.addEventListener("DOMContentLoaded", () => {
  document.addEventListener("click", (e) => {
    const b = e.target.closest(".show-col, .hide-col");
    if (b) hideCol(colOf(b), b.classList.contains("hide-col"));
  });
  bindGrip($("grip"));
  window.addEventListener("resize", () => Object.values(COLS).forEach(tellWidth));
  tellWidth(COLS.side);
});
