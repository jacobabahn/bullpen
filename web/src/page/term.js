// >_: the pane's screen, from `screen` events, with its prompt's keys under it.
"use strict";

let paneScreen = null; // the screen the `screen` events last brought: {key, lines, at, prompt, error}
let charWidth = 0; // a character's width in the screen's face at 1px, measured once

/** >_ in place of the chat: whose pane it is, its screen, and under it the prompt's
 * keys and the line to type to it. */
function termView(sel, isCoord) {
  const whose = isCoord ? `${sel.id}'s pane` : `${sel.id}'s ${sel.who} pane`;
  return [
    h("div", { class: "term-bar" }, h("span", { class: "live on" }), h("span", {}, `Live from Rex: ${whose}`), h("span", { class: "at num", id: "screen-at" })),
    h("div", { class: "term", id: "term" }, h("pre", { class: "screen", id: "screen" })),
    dock(sel, isCoord),
  ];
}

function heardScreen(key, data) {
  let s;
  try { s = JSON.parse(data); } catch (e) { return; }
  for (const [id, pr] of Object.entries(act.pressed)) if (pr.sent) delete act.pressed[id]; // the screen went on: its keys work again
  paneScreen = { key, lines: s.lines || [], at: s.at, prompt: s.prompt || null, error: s.error || null };
  if (!paneScreen.prompt) promptGone();
  drawScreen();
}

/** The screen's lines into >_ (at the bottom stays at the bottom), at a size that fits
 * them across, and the prompt's keys under it. */
function drawScreen() {
  const pre = $("screen"), box = $("term"), sel = route();
  if (!pre || !sel) return;
  const s = paneScreen && paneScreen.key === keyOf(sel) ? paneScreen : null;
  const atEnd = !s || box.scrollHeight - box.scrollTop - box.clientHeight < 40;
  pre.classList.toggle("note", !s || !!s.error || !s.lines.length);
  if (!s) pre.textContent = "Reading its screen…";
  else if (s.error) pre.textContent = `Its screen can't be read: ${s.error}`;
  else if (!s.lines.length) pre.textContent = "Its screen is empty.";
  else pre.innerHTML = s.lines.join("\n"); // escaped by the server's screen.rs: spans with classes, and text
  fit(pre);
  if (atEnd) box.scrollTop = box.scrollHeight;
  $("screen-at").textContent = s && s.at ? `read at ${new Date(s.at).toLocaleTimeString()}` : "";
  drawKeys();
}

/** The prompt's options as keys, each its key and its label, pressed in its pane as a
 * card's are (press): the screen's own prompt, so they match what it shows. */
function drawKeys() {
  const keys = $("keys"), sel = route();
  if (!keys || !sel) return;
  const p = paneScreen && paneScreen.key === keyOf(sel) ? paneScreen.prompt : null;
  const opts = p && Array.isArray(p.options) ? p.options : [];
  const pr = (p && act.pressed[p.id]) || {};
  keys.hidden = !opts.length;
  keys.replaceChildren(
    act.refused ? h("p", { class: "bad" }, `${act.refused}. These are the keys of the prompt there now.`) : "",
    ...opts.map(([key, label]) => h("button", { class: "key", type: "button", "data-press": key, "data-prompt": p.id, "data-label": label,
      disabled: !!(pr.sending || pr.sent), "aria-pressed": String(pr.key === key) }, h("span", { class: "kbd" }, key), h("span", {}, label))),
    pr.sending ? h("span", { class: "pressing" }, pressedLine(p)) : "");
  drawHint();
}

/** The screen's face at the size that fits its widest line (80 columns at least)
 * across the view, from 9 to 13 px: below that a phone scrolls it sideways. */
function fit(pre) {
  if (!charWidth) {
    const probe = h("span", { class: "probe" }, "M".repeat(100));
    pre.append(probe);
    charWidth = probe.getBoundingClientRect().width / 100 / 100 || 0.6;
    probe.remove();
  }
  const cols = Math.max(80, ...pre.textContent.split("\n").map((l) => [...l].length));
  const css = getComputedStyle(pre);
  const room = pre.parentElement.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight);
  const size = Math.min(13, Math.max(9, Math.floor((room / (cols * charWidth)) * 10) / 10));
  pre.style.fontSize = `${size}px`; // set through the CSSOM: the page has no style attributes
}

window.addEventListener("resize", () => {
  const pre = $("screen");
  if (pre) fit(pre);
});
