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
  const placeholder = act.instead ? "Tell it what to do instead" : `Message ${to}`;
  const off = offFor(sel);
  return h("div", { class: "dock", id: "dock" }, h("div", { class: "col" },
    sel.view === "term" ? h("div", { class: "keys", id: "keys", role: "group", "aria-label": "The prompt's keys", hidden: true }) : "",
    h("div", { id: "strip" }, stripEl(rowFor(sel))),
    h("form", { class: "composer", id: "composer" },
      h("textarea", { rows: "1", id: "say", placeholder, "aria-label": placeholder, disabled: off || act.sending.has(keyOf(sel)), enterkeyhint: "send" }),
      h("button", { class: "send", type: "submit", id: "send", "aria-label": "Send", disabled: true }, svg(ICON.up))),
    hintEl(sel, isCoord, off)));
}

function hintEl(sel, isCoord, off) {
  const words = act.hint ? act.hint.text
    : off ? "It isn't running: there's nothing to type to."
    : act.prompt && act.prompt.who === (isCoord ? "coordinator" : sel.who)
      ? `Answer ${sel.view === "term" ? "its prompt with the keys" : "the card"} above first: nothing is typed into a prompt.`
    : isCoord ? "Typed into its pane as bullpen say types it: once its input is empty, on one line."
    : sel.who === "reviewer" ? "This goes to its worker, as the board's t does: on one line."
    : "Typed into its pane as bullpen tell types it, on one line; never into something half-typed there.";
  return h("div", { class: act.hint && act.hint.warn ? "hint warn" : "hint", id: "hint" }, words);
}

function drawHint() {
  const sel = route(), old = $("hint");
  if (sel && old) old.replaceWith(hintEl(sel, isCoordId(sel.id), offFor(sel)));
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
/** Is something over the page that keeps the cursor from it? Not a question: one that's
 * there while words are sent (Drop anyway) isn't what's being typed to. */
const covered = () => !["", "question"].includes(onTop());
/** Are words typed here (or a reply's, in its line) on their way, the person still there? */
function boxComes() {
  const sel = route();
  const reply = sel && act.replied[keyOfTask(sel)];
  return !!sel && (act.sending.get(keyOf(sel)) === true || !!(reply && reply.sending && reply.back));
}
/** The person has gone elsewhere: the cursor isn't going back to the box, or a reply's line. */
function leftBox() {
  for (const k of act.sending.keys()) act.sending.set(k, false);
  for (const r of Object.values(act.replied)) r.back = false;
}

/** The dock again (its placeholder changed), keeping what's typed. */
function drawDockAgain(back = true) {
  const sel = route(), old = $("dock");
  if (!sel || !old) return;
  const typed = $("say").value;
  old.replaceWith(dock(sel, isCoordId(sel.id)));
  $("say").value = typed;
  if (back) backToBox();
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
}

async function sendTell() {
  const sel = route(), ta = $("say");
  if (!sel || !ta || ta.disabled) return;
  const text = ta.value.replace(/\s*\n\s*/g, " ").trim(); // one line: a line break is a space
  if (!text) return;
  const key = keyOf(sel), raw = ta.value;
  act.sending.set(key, true);
  ta.disabled = true;
  sized();
  const out = await post(actUrl(sel, "tell"), { text });
  const back = act.sending.get(key);
  act.sending.delete(key);
  if (route() && keyOf(route()) !== key) return;
  const now = $("say"); // the one on the page: going to >_ or back drew it again meanwhile
  if (now) now.disabled = offFor(sel);
  if (out.ok) {
    if (now && now.value.startsWith(raw)) now.value = now.value.slice(raw.length).trimStart(); // what's typed since stays
    act.sent.push({ key, text, at: Date.now() });
    act.hint = { text: out.said ? `${upper(out.said)}.` : "Sent." };
    if (act.instead) {
      act.instead = false;
      drawDockAgain(false);
    }
    drawItems(true);
  } else act.hint = { text: out.error || "It wasn't sent.", warn: true };
  drawHint();
  sized();
  if (back) backToBox();
}
