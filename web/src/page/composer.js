// The composer, a lane's (lanes.js): tell (a worker; in a reviewer's chat, still its worker)
// or say (a coordinator, or the chief).
"use strict";

/** Nothing to type to: not in the snapshot (yet), or closed. */
function offFor(sel) {
  const r = rowFor(sel);
  return !r || r.group === "done";
}

function dock(L) {
  const sel = L.sel, isCoord = isCoordId(sel.id), id = (x) => L.pre + x;
  const to = isCoord ? `${sel.id}, ${sel.repo}'s coordinator` : `${sel.id}'s worker`;
  const placeholder = L.instead ? "Tell it what to do instead" : isChief(sel) ? "Ask the chief" : `Message ${to}`;
  const off = offFor(sel);
  return h("div", { class: "dock", id: id("dock") }, h("div", { class: "col" },
    sel.view === "term" ? h("div", { class: "keys", id: id("keys"), role: "group", "aria-label": "The prompt's keys", hidden: true }) : "",
    h("div", { id: id("strip") }, stripEl(rowFor(sel))),
    sel.view === "term" ? h("div", { class: "sends", id: id("sends") }, overBox(L)) : "",
    h("form", { class: "composer", id: id("composer") },
      boxEl(L, placeholder, off), takeEl(L),
      h("button", { class: "send", type: "submit", id: id("send"), "aria-label": "Send", disabled: true }, svg(ICON.up))),
    hintEl(L, off)));
}

/** Does what the box types to work now, by the snapshot? */
function worksNow(sel) {
  const r = rowFor(sel);
  return !!r && r.status === "working" && sel.who !== "reviewer";
}

function hintEl(L, off) {
  const sel = L.sel;
  const why = L.hint ? L.hint.text
    : off ? "It isn't running: there's nothing to type to."
    : L.prompt && L.prompt.who === whoOf(sel) ? `Answer ${sel.view === "term" ? "its prompt with the keys" : "the card"} above first.`
    : "";
  if (why) return h("div", { class: L.hint && L.hint.warn ? "hint warn" : "hint", id: L.pre + "hint" }, why);
  return h("div", { class: "hint keys-only", id: L.pre + "hint" }, keysHint(sel));
}

function keysHint(sel) {
  const send = worksNow(sel) ? "⏎ queues · ⌘⏎ sends now" : "⏎ sends";
  return isChief(sel) ? `${send} · c chief` : sel.who === "reviewer" ? `${send} to its worker` : send;
}

function drawHint(L) {
  const old = my(L, "hint");
  if (!L.sel || !old) return;
  const toEnd = keepEnd(L);
  old.replaceWith(hintEl(L, offFor(L.sel)));
  toEnd(); // it may be more lines now, or fewer
}

// ----- the cursor in the message box -----
/** Put the cursor in the lane's message box. Whether it's there to be typed in. */
function toBox(L) {
  const ta = my(L, "say");
  if (!ta || ta.disabled) return false;
  ta.focus();
  return true;
}
/** Put it back there, unless the person has gone elsewhere meanwhile. */
function backToBox(L) {
  const on = document.activeElement;
  if (!covered() && (onPage() || on === my(L, "say") || on === my(L, "send"))) toBox(L);
}
/** Is something over the page that keeps the cursor from it? Not a question. */
const covered = () => !["", "question"].includes(onTop());

/** The dock again (its placeholder changed), keeping what's typed. */
function drawDockAgain(L) {
  const old = my(L, "dock");
  if (!L.sel || !old) return;
  const typed = my(L, "say").value;
  old.replaceWith(dock(L));
  my(L, "say").value = typed;
  backToBox(L);
  sized(L);
  drawKeys(L);
}

/** The textarea as tall as what's in it (app.css has its least and most), and Send only with words. */
function sized(L) {
  const ta = my(L, "say");
  if (!ta) return;
  const toEnd = keepEnd(L);
  ta.style.height = ""; // through the CSSOM: the page has no style attributes
  if (ta.value) ta.style.height = `${ta.scrollHeight}px`;
  toEnd(); // the taller it is, the less room there's above
  my(L, "send").disabled = ta.disabled || !ta.value.trim();
  drawSuggest(L);
}

/** Send what's in the lane's box (now: a working agent takes it in at once): it's empty at
 * once, and the cursor stays in it. */
function sendTell(L, now = false) {
  const sel = L.sel, ta = my(L, "say");
  if (!sel || !ta || ta.disabled || !ta.value.trim()) return;
  const raw = ta.value;
  ta.value = "";
  L.suggest.away = true; // it answered what was said before this: not for the box just emptied
  if (L.instead) {
    L.instead = false;
    drawDockAgain(L);
  }
  L.hint = null;
  drawHint(L);
  sized(L);
  backToBox(L);
  sendFrom(sel, "tell", raw, undefined, now);
}

// A press of Send (the box's, or a reply's) doesn't take the keyboard out of what's typed in:
// a phone's stays up.
document.addEventListener("mousedown", (e) => {
  const form = e.target.closest(".send, [data-reply] .btn") && e.target.closest("form");
  if (form && form.contains(document.activeElement)) e.preventDefault();
});
