// Scroll bars that show only while their box scrolls, where the system would always show
// them (classic ones: macOS's "Always", a mouse plugged in, Windows, Linux): the page's
// root gets the class classic-bars and --bar, their width. A box scrolled by hand (a wheel,
// a trackpad, a key, a drag) is marked data-scrolling until a second after it stops, and the
// one whose bar the pointer is over, data-on-bar; app.css shows a thumb only on those.
// Overlay bars, a phone's among them, are left as they are. With themes.js and width.js it
// isn't deferred: the class is there before the first paint, so no bar shows and then goes.
"use strict";

const BAR_STAYS_MS = 1000, BAR_HAND_MS = 1000;
const bars = { timers: new Map(), on: null, input: -Infinity, at: null, pressed: null, held: false };

function barWidth() {
  const probe = document.createElement("div");
  probe.style.cssText = "position:absolute;top:-200px;width:100px;height:100px;overflow:scroll;visibility:hidden";
  document.documentElement.appendChild(probe);
  const w = probe.offsetWidth - probe.clientWidth;
  probe.remove();
  return w;
}
function seeBars() {
  const root = document.documentElement;
  root.classList.remove("classic-bars");
  const w = barWidth();
  root.classList.toggle("classic-bars", w > 0);
  root.style.setProperty("--bar", `${w}px`);
}
function barsClassic() { return document.documentElement.classList.contains("classic-bars"); }

function barInput(at) {
  bars.input = performance.now();
  bars.at = at;
}
function barKey() {
  const focused = document.activeElement;
  barInput(focused && focused !== document.body ? focused : bars.pressed);
}
function scrolledByHand(box) {
  return bars.at instanceof Node && box.contains(bars.at) && (bars.held || performance.now() - bars.input < BAR_HAND_MS);
}

function barScrolled(e) {
  const box = e.target;
  if (!(box instanceof Element) || !barsClassic() || !scrolledByHand(box)) return;
  clearTimeout(bars.timers.get(box));
  box.setAttribute("data-scrolling", "");
  bars.timers.set(box, setTimeout(() => {
    bars.timers.delete(box);
    box.removeAttribute("data-scrolling");
  }, BAR_STAYS_MS));
}

function onBar(box, x, y) {
  const r = box.getBoundingClientRect(), s = getComputedStyle(box);
  const left = r.left + box.clientLeft, top = r.top + box.clientTop;
  const right = r.right - parseFloat(s.borderRightWidth), bottom = r.bottom - parseFloat(s.borderBottomWidth);
  if (x < left || x >= right || y < top || y >= bottom) return false;
  const shownRight = left + box.clientWidth, shownBottom = top + box.clientHeight;
  return (right - shownRight >= 1 && x >= shownRight) || (bottom - shownBottom >= 1 && y >= shownBottom);
}
function pointBar(box) {
  if (box === bars.on) return;
  if (bars.on) bars.on.removeAttribute("data-on-bar");
  bars.on = box;
  if (box) box.setAttribute("data-on-bar", "");
}
function barPointerMoved(e) {
  if (!barsClassic() || e.pointerType === "touch" || (bars.held && bars.on)) return;
  pointBar(e.target instanceof Element && onBar(e.target, e.clientX, e.clientY) ? e.target : null);
}

seeBars();
addEventListener("focus", seeBars);
const BAR_QUIET = { capture: true, passive: true };
document.addEventListener("scroll", barScrolled, BAR_QUIET);
document.addEventListener("wheel", (e) => barInput(e.target), BAR_QUIET);
document.addEventListener("keydown", barKey, BAR_QUIET);
document.addEventListener("pointerdown", (e) => { bars.held = true; bars.pressed = e.target; barInput(e.target); }, BAR_QUIET);
for (const up of ["pointerup", "pointercancel"]) document.addEventListener(up, () => { bars.held = false; barInput(bars.pressed); }, BAR_QUIET);
document.addEventListener("pointermove", barPointerMoved, BAR_QUIET);
document.addEventListener("pointerout", (e) => { if (!e.relatedTarget && !bars.held) pointBar(null); }, BAR_QUIET);
