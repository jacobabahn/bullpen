// The composer: tell (a worker; in a reviewer's chat, still its worker) or say (a
// coordinator).
"use strict";

/** Nothing to type to: not in the snapshot (yet), or closed. */
function offFor(sel) {
  const r = rowFor(sel);
  return !r || r.group === "done";
}

function dock(sel, isCoord) {
  const to = isCoord ? `${sel.id}, ${sel.repo}'s coordinator` : `${sel.id}'s worker`;
  const placeholder = act.instead ? "Tell it what to do instead" : isChief(sel) ? "Ask the chief" : `Message ${to}`;
  const off = offFor(sel);
  return h("div", { class: "dock", id: "dock" }, h("div", { class: "col" },
    sel.view === "term" ? h("div", { class: "keys", id: "keys", role: "group", "aria-label": "The prompt's keys", hidden: true }) : "",
    h("div", { id: "strip" }, stripEl(rowFor(sel))),
    sel.view === "term" ? h("div", { class: "sends", id: "sends" }, overBox(sel)) : "",
    h("form", { class: "composer", id: "composer" },
      boxEl(placeholder, off), takeEl(),
      h("button", { class: "send", type: "submit", id: "send", "aria-label": "Send", disabled: true }, svg(ICON.up))),
    hintEl(sel, isCoord, off)));
}

/** Does what the box types to work now, by the snapshot? */
function worksNow(sel) {
  const r = rowFor(sel);
  return !!r && r.status === "working" && sel.who !== "reviewer";
}

function hintEl(sel, isCoord, off) {
  const now = worksNow(sel) ? " It's working: ⏎ queues it, ⌘⏎ (or ctrl+⏎) sends it now, cutting short what it writes or reads." : "";
  const words = act.hint ? act.hint.text
    : off ? "It isn't running: there's nothing to type to."
    : act.prompt && act.prompt.who === whoOf(sel)
      ? `Answer ${sel.view === "term" ? "its prompt with the keys" : "the card"} above first: nothing is typed into a prompt.`
    : isChief(sel) ? `Typed into its pane as bullpen chief tell types it, on one line; c comes here from anywhere on Mission.${now}`
    : isCoord ? `Typed into its pane as bullpen say types it: once its input is empty, on one line.${now}`
    : sel.who === "reviewer" ? "This goes to its worker, as the board's t does: on one line."
    : `Typed into its pane as bullpen tell types it, on one line; never into something half-typed there.${now}`;
  return h("div", { class: act.hint && act.hint.warn ? "hint warn" : "hint", id: "hint" }, words);
}

function drawHint() {
  const sel = route(), old = $("hint");
  if (!sel || !old) return;
  const toEnd = keepEnd();
  old.replaceWith(hintEl(sel, isCoordId(sel.id), offFor(sel)));
  toEnd(); // it may be more lines now, or fewer
}

// ----- the cursor in the message box -----
/** Put the cursor in the message box. Whether it's there to be typed in. */
function toBox() {
  const ta = $("say");
  if (!ta || ta.disabled) return false;
  ta.focus();
  return true;
}
/** Put it back there, unless the person has gone elsewhere meanwhile. */
function backToBox() {
  const on = document.activeElement;
  if (!covered() && (onPage() || on === $("say") || on === $("send"))) toBox();
}
/** Is something over the page that keeps the cursor from it? Not a question. */
const covered = () => !["", "question"].includes(onTop());

/** The dock again (its placeholder changed), keeping what's typed. */
function drawDockAgain() {
  const sel = route(), old = $("dock");
  if (!sel || !old) return;
  const typed = $("say").value;
  old.replaceWith(dock(sel, isCoordId(sel.id)));
  $("say").value = typed;
  backToBox();
  sized();
  drawKeys();
}

/** The textarea as tall as what's in it (app.css has its least and most), and Send only with words. */
function sized() {
  const ta = $("say");
  if (!ta) return;
  const toEnd = keepEnd();
  ta.style.height = ""; // through the CSSOM: the page has no style attributes
  if (ta.value) ta.style.height = `${ta.scrollHeight}px`;
  toEnd(); // the taller it is, the less room there's above
  $("send").disabled = ta.disabled || !ta.value.trim();
  drawSuggest();
}

/** Send what's in the box (now: a working agent takes it in at once): it's empty at once, and
 * the cursor stays in it. */
function sendTell(now = false) {
  const sel = route(), ta = $("say");
  if (!sel || !ta || ta.disabled || !ta.value.trim()) return;
  const raw = ta.value;
  ta.value = "";
  suggest.away = true; // it answered what was said before this: not for the box just emptied
  if (act.instead) {
    act.instead = false;
    drawDockAgain();
  }
  act.hint = null;
  drawHint();
  sized();
  backToBox();
  sendFrom(sel, "tell", raw, undefined, now);
}

// A press of Send (the box's, or a reply's) doesn't take the keyboard out of what's typed in:
// a phone's stays up.
document.addEventListener("mousedown", (e) => {
  const form = e.target.closest(".send, [data-reply] .btn") && e.target.closest("form");
  if (form && form.contains(document.activeElement)) e.preventDefault();
});
