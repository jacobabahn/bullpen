// The order the sidebar's sections are in: the server's, until the person moves one, by
// dragging its header or with alt and an arrow on it. Their order is kept in the browser,
// and goes back to the server's with a button at the list's end. Quiet isn't moved. While
// one is dragged the list is held as it is drawn (listHeld): a redraw then waits for the drop.
"use strict";

const FAR = 5; // px the pointer goes before a press is a drag
const EDGE = 48; // px from the list's top and bottom where a drag scrolls it
const FAST = .6; // px a millisecond it scrolls at the edge itself
const MISSED = 50; // how many sections that aren't listed have their places kept
const STEPS = { ArrowUp: -1, ArrowDown: 1 };

let places = readPlaces(); // the order kept: [a section's key, when it was last listed as one was moved]; none, the server's
let pressed = null; // a press on a header, not a drag yet: {id, key, x, y, had (the keyboard's place), ring}
let carry = null; // a drag under way: see startCarry
let carried = false; // the press under way became a drag: no click follows it

// ---------- the order ----------
function readPlaces() {
  const k = kept("order"), seen = new Set();
  const good = (p) => Array.isArray(p) && typeof p[0] === "string" && Number.isFinite(p[1]) && !seen.has(p[0]) && seen.add(p[0]);
  return Array.isArray(k) ? k.filter(good).map(([key, at]) => [key, at]) : [];
}
/** The repository a section's key ("<its state folder>/c4", or "/" alone) is of. */
const repoOf = (key) => key.slice(0, key.lastIndexOf("/"));

/** The places kept, for what's listed now: a repository's only section has the place of
 * one that went, so a coordinator's new number (c4, then c5) doesn't lose it. */
function placesNow() {
  const out = places.map((p) => [...p]), has = new Set(places.map(([k]) => k));
  for (const s of sections) {
    const mine = repoOf(s.key);
    if (has.has(s.key) || sections.some((x) => x !== s && repoOf(x.key) === mine)) continue;
    const place = out.find(([k]) => repoOf(k) === mine);
    if (place) place[0] = s.key;
  }
  return out;
}

/** The sections as they're shown: the live ones in the order kept, those not in it after
 * them in the server's, then Quiet's. */
function inOrder() {
  const at = new Map(placesNow().map(([k], i) => [k, i]));
  const rank = (s) => at.get(s.key) ?? at.size;
  const live = sections.filter((s) => !s.quiet).sort((a, b) => rank(a) - rank(b));
  return [...live, ...sections.filter((s) => s.quiet)];
}
/** Does that differ from the server's? */
function orderChanged() {
  const now = inOrder();
  return sections.filter((s) => !s.quiet).some((s, i) => s !== now[i]);
}

/** Put a section before another, or after it, and keep the order: the live ones change
 * places among themselves, and the rest (Quiet's, and those gone) stay where they were. */
function putSection(key, by, after) {
  const list = placesNow(), has = new Set(list.map(([k]) => k));
  list.push(...sections.filter((s) => !has.has(s.key)).map((s) => [s.key, 0]));
  const live = new Set(sections.filter((s) => !s.quiet).map((s) => s.key));
  const moved = list.filter(([k]) => live.has(k));
  const [it] = moved.splice(moved.findIndex(([k]) => k === key), 1);
  moved.splice(moved.findIndex(([k]) => k === by) + (after ? 1 : 0), 0, it);
  keepPlaces(list.map((p) => (live.has(p[0]) ? moved.shift() : p)));
}
/** Keep an order: the server's is none, and of those not listed only the latest to go. */
function keepPlaces(list) {
  const here = new Set(sections.map((s) => s.key));
  const gone = list.filter(([k]) => !here.has(k)).sort((a, b) => b[1] - a[1]);
  const over = new Set(gone.slice(MISSED));
  const same = !gone.length && list.every(([k], i) => k === sections[i].key);
  places = same ? [] : list.filter((p) => !over.has(p)).map(([k, at]) => [k, here.has(k) ? Date.now() : at]);
  keep("order", places);
}
function defaultOrder() {
  places = [];
  keep("order", places);
  drawSide();
  sayPlace("The default order");
}
/** The way back, at the list's end, when there's one. */
function orderBack() {
  return h("button", { class: "order-back", type: "button", "data-side": "order", "data-m": "order", "data-k": "order",
    title: "Put the coordinators back in bullpen's own order" }, "Default order");
}

// ---------- what's drawn of it ----------
const sectKey = (el) => el.dataset.m.slice("sect ".length);
/** The sections that are moved, as drawn: not Quiet, nor those in it. */
function liveSects() {
  return [...$("groups").children].filter((el) => el.matches(".sect:not(.quiet)"));
}
const sectOf = (key) => liveSects().find((el) => sectKey(el) === key);

const heard = h("div", { class: "hear", role: "status", "aria-live": "polite" });
document.body.append(heard);
function sayPlace(words) {
  heard.textContent = words;
}
/** Say where a section is, to a screen reader. */
function tellPlace(key) {
  const all = liveSects(), i = all.findIndex((el) => sectKey(el) === key);
  if (i >= 0) sayPlace(`${all[i].getAttribute("aria-label")}, ${i + 1} of ${all.length}`);
}

// ---------- the keys ----------
/** alt and an arrow on a header moves its section one place. Whether it was that. */
function moveKey(e) {
  if (!e.altKey || e.metaKey || e.ctrlKey || e.shiftKey || !(e.key in STEPS)) return false;
  const at = sideAt(), head = at && at.closest(".sect-h");
  const all = liveSects(), i = head ? all.indexOf(head.parentElement) : -1;
  if (i < 0) return false;
  const by = all[i + STEPS[e.key]], key = sectKey(all[i]);
  if (carry) return true;
  if (by) {
    putSection(key, sectKey(by), STEPS[e.key] > 0);
    drawSide();
    seeRow(at);
  }
  tellPlace(key);
  return true;
}

// ---------- a press that may be a drag ----------
const onPhone = () => matchMedia("(max-width: 720px)").matches;
function holdHeader(e) {
  if (carry) return;
  carried = false;
  pressed = null;
  if (e.pointerType !== "mouse" || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey || onPhone()) return;
  const head = e.target.closest(".sect-h"), el = head && head.parentElement;
  if (!head || e.target.closest(".fold") || !liveSects().includes(el)) return;
  const had = onPage() ? null : document.activeElement;
  pressed = { id: e.pointerId, key: sectKey(el), x: e.clientX, y: e.clientY, had, ring: !!had && had.matches(":focus-visible") };
}
/** Is the list held as it's drawn, for a drag? One whose section has gone, or into Quiet,
 * is over. */
function listHeld() {
  if (carry && !sections.some((s) => s.key === carry.key && !s.quiet)) endCarry();
  return !!carry;
}

// ---------- the drag ----------
/** The section's header is in the hand: a copy of it follows the pointer, and a line says
 * where it lands; in the list it stays as a faded header, where it was seen, its tasks
 * hidden. `top` is where the list was scrolled to; `free`, the pointer has been away from
 * the list's edges, so it scrolls there now whichever way it's going. */
function startCarry(e) {
  const p = pressed, el = sectOf(p.key), box = $("groups");
  pressed = null;
  if (!el) return; // gone since
  const head = el.firstChild, at = head.getBoundingClientRect();
  const ghost = h("div", { class: "carry", inert: true, "aria-hidden": "true" }, head.cloneNode(true));
  const line = h("div", { class: "carry-line", hidden: true });
  carry = { id: p.id, key: p.key, el, head, ghost, line, x: e.clientX, y: e.clientY, from: p.y, off: p.y - at.top, high: at.height,
    top: box.scrollTop, free: false, frame: 0, then: 0 };
  carried = true;
  ghost.firstChild.classList.remove("stuck");
  for (const [k, v] of [["left", at.left], ["width", at.width]]) for (const x of [ghost, line]) x.style.setProperty(k, `${v}px`);
  document.body.append(ghost, line);
  document.documentElement.classList.add("moving");
  el.classList.add("carried");
  focusAgain(p);
  listTo(box.scrollTop + headTop(el) - at.top);
  box.setPointerCapture(p.id);
  window.addEventListener("keydown", escCarry, true);
  drawCarry();
}
/** The press gave the header the keyboard, as any does: it goes back to where it was. */
function focusAgain({ had, ring }) {
  if (had && had.isConnected) had.focus({ preventScroll: true, focusVisible: ring });
  else if (!onPage()) document.activeElement.blur();
}
/** Where a section's header would be if it didn't stay at the list's top. */
const headTop = (el) => el.getBoundingClientRect().top + el.clientTop;
/** Scroll the list to there, with room made at its end when there isn't enough. */
function listTo(top) {
  const box = $("groups");
  const room = () => top - (box.scrollHeight - box.clientHeight);
  if (room() > 0) box.style.setProperty("--spare", `${Math.ceil(room())}px`); // through the CSSOM: the page has no style attributes
  box.scrollTop = top;
}

function movePointer(e) {
  if (pressed && e.pointerId === pressed.id) {
    if (!(e.buttons & 1)) pressed = null;
    else if (Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) >= FAR) startCarry(e);
  } else if (carry && e.pointerId === carry.id) {
    if (!(e.buttons & 1)) return putBackCarry(); // let go where the page wasn't told
    carry.x = e.clientX;
    carry.y = e.clientY;
    redrawCarry();
  }
}
function redrawCarry() {
  if (carry) carry.frame = carry.frame || requestAnimationFrame(drawCarry);
}
/** Draw the drag, at most once a frame: the list scrolled near its edges, the copy, the line. */
function drawCarry(now) {
  const c = carry, box = $("groups").getBoundingClientRect();
  cancelAnimationFrame(c.frame); // one that's waiting, when this is a drop's
  c.frame = 0;
  c.inside = c.x >= box.left && c.x < box.right && c.y >= box.top && c.y < box.bottom;
  if (now) edgeScroll(c, box, now);
  c.ghost.classList.toggle("off", !c.inside);
  c.ghost.style.setProperty("top", `${Math.max(box.top, Math.min(box.bottom - c.high, c.y - c.off))}px`);
  c.land = c.inside ? landing(c) : null;
  c.line.hidden = !c.land || c.land.own;
  if (c.land) c.line.style.setProperty("top", `${Math.max(box.top + 1, Math.min(box.bottom - 4, c.land.y - 1))}px`);
}
function edgeScroll(c, box, now) {
  const up = box.top + EDGE - c.y, down = c.y - (box.bottom - EDGE);
  if (up <= 0 && down <= 0) c.free = true;
  const by = up > 0 && (c.free || c.y < c.from) ? -up : down > 0 && (c.free || c.y > c.from) ? down : 0;
  const ms = Math.min(50, now - (c.then || now));
  c.then = c.inside && by ? now : 0;
  if (!c.then) return;
  const step = Math.sign(by) * Math.max(1, Math.round(Math.abs(by) / EDGE * FAST * ms)), was = $("groups").scrollTop;
  if (ms) $("groups").scrollTop += step;
  if (!ms || $("groups").scrollTop !== was) redrawCarry();
}
/** Where it lands: past the middle of each section above the pointer. {prev, next, y, own}:
 * between which, where that is, and whether it's where it was. */
function landing(c) {
  const all = liveSects(), rest = all.filter((el) => el !== c.el), i = all.indexOf(c.el);
  const mid = (el) => { const r = el.getBoundingClientRect(); return r.top + r.height / 2; };
  const to = rest.findIndex((el) => c.y < mid(el));
  const n = to < 0 ? rest.length : to, prev = rest[n - 1], next = rest[n];
  return { prev, next, own: n === i, y: next ? next.getBoundingClientRect().top : prev ? prev.getBoundingClientRect().bottom : headTop(c.el) };
}

/** Let go: it goes where the line is, and its header is seen there; outside the list, back. */
function dropCarry(e) {
  const c = carry;
  c.x = e.clientX;
  c.y = e.clientY;
  drawCarry();
  const land = c.land;
  if (!land) return putBackCarry();
  const box = $("groups").getBoundingClientRect();
  const seenAt = Math.max(box.top, Math.min(box.bottom - c.high, land.own ? headTop(c.el) : land.y));
  const keys = liveSects().map(sectKey);
  endCarry();
  if (!land.own) putBetween(c.key, keys, land);
  drawSide();
  const el = sectOf(c.key);
  $("groups").scrollTop += headTop(el) - seenAt;
  if (!land.own) tellPlace(c.key);
}
/** Put it between what was drawn around the line: either may have gone while the list was
 * held. */
function putBetween(key, keys, { prev, next }) {
  const here = new Set(inOrder().filter((s) => !s.quiet && s.key !== key).map((s) => s.key));
  const at = keys.filter((k) => k !== key), n = next ? at.indexOf(sectKey(next)) : at.length;
  const after = at.slice(n).find((k) => here.has(k)), before = at.slice(0, n).reverse().find((k) => here.has(k));
  if (after) putSection(key, after, false);
  else if (before) putSection(key, before, true);
}
/** Back as it was, and the list where it was. */
function putBackCarry() {
  const top = carry.top;
  endCarry();
  drawSide();
  $("groups").scrollTop = top;
}
/** The drag's over: what it drew goes. The list isn't drawn here. */
function endCarry() {
  const c = carry, box = $("groups");
  carry = null;
  cancelAnimationFrame(c.frame);
  c.ghost.remove();
  c.line.remove();
  c.el.classList.remove("carried");
  document.documentElement.classList.remove("moving");
  box.style.removeProperty("--spare");
  window.removeEventListener("keydown", escCarry, true);
  if (box.hasPointerCapture(c.id)) box.releasePointerCapture(c.id);
}
/** Esc during a drag is the drag's alone. */
function escCarry(e) {
  if (e.key !== "Escape") return;
  e.preventDefault();
  e.stopImmediatePropagation();
  putBackCarry();
}

window.addEventListener("pointerdown", holdHeader, true);
document.addEventListener("selectstart", (e) => pressed && e.preventDefault()); // no text is, by a drag
window.addEventListener("pointermove", movePointer);
window.addEventListener("pointerup", (e) => {
  if (carry && e.pointerId === carry.id) dropCarry(e);
  else if (pressed && e.pointerId === pressed.id) pressed = null;
});
for (const lost of ["pointercancel", "lostpointercapture"]) {
  window.addEventListener(lost, (e) => {
    if (pressed && lost === "pointercancel") pressed = null;
    if (carry && e.pointerId === carry.id) putBackCarry();
  });
}
window.addEventListener("click", (e) => {
  if (!carried || !e.detail) return; // a key's has none
  e.preventDefault();
  e.stopImmediatePropagation();
}, true);
window.addEventListener("resize", () => carry && (onPhone() ? putBackCarry() : redrawCarry()));
$("groups").addEventListener("scroll", redrawCarry, { passive: true });
