// The left column: the sidebar, or the chief's chat in Chief mode (modes.js). Its width is set
// by a handle on its right edge (dragged, or moved with the keys) and kept in this browser;
// it's hidden and shown again by its buttons, [ and ⌘K's row, which is kept too, as its mode
// is. With themes.js it isn't deferred: it runs before there's anything to paint, so the page
// is never drawn at one width or in one mode and then another. It sets --side-w; the CSS
// clamps it to what fits, so a window made smaller shows less without changing what's kept.
// Hidden is the class side-away on the page's root, at desktop width only; Chief mode is the
// class chief-mode.
"use strict";

// app.css has these too, in the column: what's shown before there's a handle
const SIDE = { usual: 356, least: 260, main: 420, key: "[" };
const STEP = 16, SLIDE = 200;
let colDrag = null; // a drag under way: {el, id, x, from, width, was, frame, place}
let mode = kept("mode") === "chief" ? "chief" : "fleet";
setWanted(readWidth());
SIDE.hidden = kept("side-hidden") === true;
document.documentElement.classList.toggle("side-away", SIDE.hidden);
document.documentElement.classList.toggle("chief-mode", mode === "chief");

function keep(name, value) {
  try { localStorage.setItem(name, JSON.stringify(value)); } catch (e) { /* kept for this visit only */ }
}
function kept(name) {
  try { return JSON.parse(localStorage.getItem(name)); } catch (e) { return null; }
}

/** The width kept, or the usual one: none kept, not one, or storage refused. */
function readWidth() {
  const w = kept("width");
  return Number.isFinite(w) && w >= SIDE.least ? w : SIDE.usual;
}

function setWanted(w) {
  SIDE.wanted = w;
  document.documentElement.style.setProperty("--side-w", `${w}px`); // through the CSSOM: the page has no style attributes
}

// ---------- what fits ----------
/** The widest it may be: the main part keeps its least. */
function colMost() {
  const box = $("app");
  if (!box) return SIDE.least;
  return Math.max(SIDE.least, Math.floor(box.clientWidth - SIDE.main));
}
const colFits = (w) => Math.round(Math.min(colMost(), Math.max(SIDE.least, w)));
const colShown = () => colFits(SIDE.wanted);

function tellWidth() {
  const grip = $("grip");
  if (!grip) return;
  const at = { now: colShown(), min: SIDE.least, max: colMost() };
  for (const [k, v] of Object.entries(at)) grip.setAttribute(`aria-value${k}`, v);
}

// ---------- changing it ----------
/** Show a width, with the list and a chat at its end where they were (`place`, listPlace's),
 * and the rest of the page told as it is of a window's resize: markBeyond, the composer
 * and the screen measure then. */
function showWidth(w, place) {
  const back = keepEnd();
  setWanted(w);
  putBack(place);
  window.dispatchEvent(new Event("resize")); // tellWidth too
  back();
}

/** Go to a width and keep it. One that shows as it does now keeps what was kept: at the
 * most a small window allows, a key doesn't lose the wider one. */
function goWidth(w) {
  if (colFits(w) === colShown()) return;
  showWidth(colFits(w), listPlace());
  keep("width", SIDE.wanted);
}
function resetWidth() {
  showWidth(SIDE.usual, listPlace());
  keep("width", SIDE.usual);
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
function startDrag(e) {
  if (colDrag || e.button !== 0 || e.ctrlKey || !e.isPrimary) return;
  const el = e.currentTarget;
  el.setPointerCapture(e.pointerId);
  colDrag = { el, id: e.pointerId, x: e.clientX, from: colShown(), was: SIDE.wanted, width: colShown(), frame: 0, place: listPlace() };
  document.documentElement.classList.add("resizing");
  el.classList.add("dragged");
  window.addEventListener("keydown", escDrag, true);
}
function moveDrag(e) {
  const d = colDrag;
  if (!d || e.pointerId !== d.id) return;
  d.width = colFits(d.from + e.clientX - d.x);
  d.frame = d.frame || requestAnimationFrame(drawDrag);
}
/** The drag's width, at most once a frame. */
function drawDrag() {
  const d = colDrag;
  d.frame = 0;
  if (d.place && (!d.place.el.isConnected || $("groups").scrollTop !== d.place.top)) d.place = listPlace(); // scrolled meanwhile
  if (d.width !== colShown()) showWidth(d.width, d.place);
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
  if (d.width === d.from) setWanted(d.was);
  else keep("width", SIDE.wanted);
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
  const now = colShown();
  const to = { ArrowLeft: now - STEP, ArrowRight: now + STEP, Home: SIDE.least, End: colMost() }[e.key];
  if (to === undefined && e.key !== "Enter") return;
  e.preventDefault();
  e.stopPropagation();
  if (colDrag) return;
  if (to === undefined) resetWidth();
  else goWidth(to);
}

function bindGrip(el) {
  el.addEventListener("mousedown", (e) => e.preventDefault()); // the keyboard's place stays, and no text is selected
  el.addEventListener("pointerdown", startDrag);
  el.addEventListener("pointermove", moveDrag);
  for (const over of ["pointerup", "pointercancel", "lostpointercapture"]) el.addEventListener(over, overDrag);
  el.addEventListener("dblclick", resetWidth);
  el.addEventListener("keydown", gripKey);
}

// ---------- hidden ----------
const phoneWide = () => matchMedia("(max-width: 720px)").matches;
const sideAway = () => SIDE.hidden && !phoneWide();
const sideName = () => (mode === "chief" ? "the chief" : "the sidebar");

function hideSide(on) {
  if (on === SIDE.hidden || phoneWide() || colDrag) return false;
  const back = keepEnd();
  const from = document.activeElement, root = document.documentElement;
  root.style.setProperty("--side-was", `${colShown()}px`);
  root.classList.add("side-sliding");
  SIDE.hidden = on;
  root.classList.toggle("side-away", on);
  keep("side-hidden", on);
  const to = on ? document.querySelector("#main .show-side") : $("hide-side");
  if (from && from.closest(on ? "#side, #grip" : ".show-side")) to ? to.focus({ preventScroll: true }) : from.blur();
  clearTimeout(SIDE.timer);
  SIDE.timer = setTimeout(() => {
    root.classList.remove("side-sliding");
    window.dispatchEvent(new Event("resize"));
    back();
  }, matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : SLIDE);
  return true;
}
const sideWords = () => `${SIDE.hidden ? "Show" : "Hide"} ${sideName()}`;

function showSideBtn() {
  const n = tally(rows), waits = KINDS.slice(0, 2).filter((k) => n[k]).map((k) => [k, n[k], countWords(k, n[k])]);
  const words = waits.map(([, , w]) => w).join(", ");
  return h("button", { class: "btn ghost show-side", type: "button", "data-m": "show-side", title: `Show ${sideName()} (${SIDE.key})`,
    "aria-label": words ? `Show ${sideName()}: ${words}` : `Show ${sideName()}`, "aria-keyshortcuts": SIDE.key },
    svg(ICON.side), waits.map(([k, num]) => h("span", { class: `chip ${k}`, "data-m": k }, h("i"), h("span", { class: "num" }, num))));
}
const drawShowSide = () => document.querySelectorAll(".show-side").forEach((b) => patch(b, showSideBtn()));
function drawHideSide() {
  const b = $("hide-side");
  b.title = `Hide ${sideName()} (${SIDE.key})`;
  b.setAttribute("aria-label", `Hide ${sideName()}`);
}

document.addEventListener("DOMContentLoaded", () => {
  document.addEventListener("click", (e) => {
    const b = e.target.closest(".show-side, .hide-side");
    if (b) hideSide(b.classList.contains("hide-side"));
  });
  bindGrip($("grip"));
  window.addEventListener("resize", tellWidth);
  tellWidth();
  drawHideSide();
});
