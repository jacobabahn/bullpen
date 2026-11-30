// The sidebar's width: the handle on its right edge (dragged, or moved with the keys), and
// the width kept in this browser. Alone of the scripts it isn't deferred: it runs before
// there's anything to paint, so the page is never drawn at one width and then another. It
// sets --side-w; app.css clamps that to what fits, so a window made smaller shows less
// without changing what's kept.
"use strict";

// app.css has these too, in .app's columns: what's shown before there's a handle
const SIDE = { usual: 356, least: 260, main: 420, step: 16 };

let sideWanted = readWidth(); // the width kept, whatever fits now
let sideDrag = null; // a drag under way: {id, x, from, width, was, frame, place}
setWanted(sideWanted);

/** The width kept, or the usual one: none kept, not one, or storage refused. */
function readWidth() {
  let w = null;
  try { w = JSON.parse(localStorage.getItem("width")); } catch (e) { /* the usual one */ }
  return Number.isFinite(w) && w >= SIDE.least ? w : SIDE.usual;
}

function setWanted(w) {
  sideWanted = w;
  document.documentElement.style.setProperty("--side-w", `${w}px`); // through the CSSOM: the page has no style attributes
}

// ---------- what fits ----------
/** The widest it may be: the main part keeps its least. */
function sideMost() {
  const app = $("app"), css = getComputedStyle(app);
  const room = app.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
  return Math.max(SIDE.least, Math.floor(room - SIDE.main));
}
const sideFits = (w) => Math.round(Math.min(sideMost(), Math.max(SIDE.least, w)));
/** What's shown: the width kept, as far as it fits. */
const sideShown = () => sideFits(sideWanted);

/** Say the width and its limits on the handle. */
function tellWidth() {
  const at = { now: sideShown(), min: SIDE.least, max: sideMost() };
  for (const [k, v] of Object.entries(at)) $("grip").setAttribute(`aria-value${k}`, v);
}

// ---------- changing it ----------
/** Show a width, with the list and a chat at its end where they were (`place`, listPlace's),
 * and the rest of the page told as it is of a window's resize: markBeyond, the composer
 * and the screen measure then. */
function showWidth(w, place) {
  const box = $("scroll") || $("term");
  const atEnd = box && box.scrollHeight - box.scrollTop - box.clientHeight < 40;
  setWanted(w);
  putBack(place);
  window.dispatchEvent(new Event("resize")); // tellWidth too
  if (atEnd) box.scrollTop = box.scrollHeight;
}

/** Go to a width and keep it. One that shows as it does now keeps what was kept: at the
 * most a small window allows, a key doesn't lose the wider one. */
function goWidth(w) {
  if (sideFits(w) === sideShown()) return;
  showWidth(sideFits(w), listPlace());
  keep("width", sideWanted);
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
  if (sideDrag || e.button !== 0 || e.ctrlKey || !e.isPrimary) return;
  const grip = $("grip");
  grip.setPointerCapture(e.pointerId);
  sideDrag = { id: e.pointerId, x: e.clientX, from: sideShown(), was: sideWanted, width: sideShown(), frame: 0, place: listPlace() };
  document.documentElement.classList.add("resizing");
  window.addEventListener("keydown", escDrag, true);
}
function moveDrag(e) {
  const d = sideDrag;
  if (!d || e.pointerId !== d.id) return;
  d.width = sideFits(d.from + e.clientX - d.x);
  d.frame = d.frame || requestAnimationFrame(drawDrag);
}
/** The drag's width, at most once a frame. */
function drawDrag() {
  const d = sideDrag;
  d.frame = 0;
  if (d.place && (!d.place.el.isConnected || $("groups").scrollTop !== d.place.top)) d.place = listPlace(); // scrolled meanwhile
  if (d.width !== sideShown()) showWidth(d.width, d.place);
}
/** It ends: kept where it is, or put back; one that ends where it began changes nothing. */
function endDrag(back) {
  const d = sideDrag;
  if (!d) return;
  cancelAnimationFrame(d.frame);
  if (back || d.width === d.from) d.width = d.from;
  drawDrag();
  sideDrag = null;
  document.documentElement.classList.remove("resizing");
  window.removeEventListener("keydown", escDrag, true);
  if ($("grip").hasPointerCapture(d.id)) $("grip").releasePointerCapture(d.id);
  if (d.width === d.from) setWanted(d.was);
  else keep("width", sideWanted);
}
/** Esc during a drag is the drag's alone: a drawer stays open. */
function escDrag(e) {
  if (e.key !== "Escape") return;
  e.preventDefault();
  e.stopImmediatePropagation();
  endDrag(true);
}
const overDrag = (e) => sideDrag && e.pointerId === sideDrag.id && endDrag(false);

/** The handle's keys are its alone: the list's arrows aren't moved by them. */
function gripKey(e) {
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  const to = { ArrowLeft: sideShown() - SIDE.step, ArrowRight: sideShown() + SIDE.step, Home: SIDE.least, End: sideMost() }[e.key];
  if (to === undefined && e.key !== "Enter") return;
  e.preventDefault();
  e.stopPropagation();
  if (sideDrag) return;
  if (to === undefined) resetWidth();
  else goWidth(to);
}

document.addEventListener("DOMContentLoaded", () => {
  const grip = $("grip");
  grip.addEventListener("mousedown", (e) => e.preventDefault()); // the keyboard's place stays, and no text is selected
  grip.addEventListener("pointerdown", startDrag);
  grip.addEventListener("pointermove", moveDrag);
  for (const over of ["pointerup", "pointercancel", "lostpointercapture"]) grip.addEventListener(over, overDrag);
  grip.addEventListener("dblclick", resetWidth);
  grip.addEventListener("keydown", gripKey);
  window.addEventListener("resize", tellWidth);
  tellWidth();
});
