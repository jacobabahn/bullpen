// A newer page than this one: after a rebuild the page that's open keeps running its old
// scripts, so a quiet notice says it was updated, with Reload, when the version the server
// has (the `page` event, on each connecting) isn't the one this page was served with
// (index.html's). The page never reloads by itself. And what a load takes with it: what's
// typed in the message box and the reply lines, and what's sent from here (sends.js), are
// kept in the tab while it's loaded again, and nothing is posted by that.
"use strict";

const VERSION = document.querySelector('meta[name="page-version"]').content;
const update = {
  served: VERSION, // the version the server has
  away: new Set(), // those whose notice was put away
  heard: new Set(), // those a screen reader heard of
  stuck: false, // Reload was pressed, the browser won't keep what there is, and that's said: pressed again, it reloads
};
const heardUpdate = h("div", { class: "hear", id: "heard-update", role: "status", "aria-live": "polite" });
document.body.append(heardUpdate);

function heardPage(e) {
  let p;
  try { p = JSON.parse(e.data); } catch (err) { return; }
  if (!p || typeof p.version !== "string") return;
  update.served = p.version;
  drawUpdate();
}

/** Why Reload can't be pressed now, or "". */
function reloadWaits() {
  if (sends.some((s) => ["going", "waiting"].includes(s.state))) return "A message is on its way: Reload waits for its answer.";
  return live ? "" : "Reconnecting: Reload waits for the server.";
}
/** What else there is to say before it's pressed, or "". */
function reloadSays() {
  if (update.stuck) return "This browser keeps nothing over a reload: what's typed or wasn't sent would be lost. Press Reload again to reload anyway.";
  return sends.some((s) => s.state === "unknown") ? "It isn't known whether a message was sent: it stays as it is, and isn't sent again." : "";
}

let updateDue = false;
/** The notice, once what's changing now has changed. */
function drawUpdate() {
  if (updateDue) return;
  updateDue = true;
  queueMicrotask(() => {
    updateDue = false;
    drawNotice();
  });
}

function drawNotice() {
  const on = update.served !== VERSION && !update.away.has(update.served);
  if (!on) heardUpdate.replaceChildren();
  if (!on && $("update").hidden) return;
  if (!losable()) update.stuck = false;
  const waits = reloadWaits(), toEnd = keepEnd();
  $("update-words").textContent = ["This page was updated.", waits || reloadSays()].join(" ").trim();
  $("update").hidden = !on;
  if (waits && document.activeElement === $("reload")) $("reload").blur(); // keys pressed on it would go nowhere
  $("reload").disabled = !!waits;
  toEnd(); // on a phone it's over the chat
  markBeyond(); // else under the list
  if (on && !update.heard.has(update.served)) {
    update.heard.add(update.served);
    heardUpdate.replaceChildren(h("span", {}, "This page was updated. Reload shows the new one."));
  }
}

$("reload").addEventListener("click", (e) => {
  if (reloadWaits()) return drawNotice();
  if (!keepPage() && losable() && (!update.stuck || e.detail > 1)) { // a double-click isn't an answer
    update.stuck = true;
    drawNotice();
    return heardUpdate.replaceChildren(h("span", {}, reloadSays())); // each press that's held back is answered
  }
  location.reload();
});
document.addEventListener("input", drawUpdate);
$("update-away").addEventListener("click", () => {
  update.away.add(update.served);
  drawNotice();
});
// A press of either doesn't take the keyboard out of what's typed in.
$("update").addEventListener("mousedown", (e) => e.preventDefault());

// ----- what's here, over a load -----
let typedLeft = []; // what was typed in a box, kept over the load, until its chat is drawn (picked): the chief's beside a chat comes with the snapshot

function typedBack() {
  typedLeft = typedLeft.filter(([key, text]) => {
    const L = laneShowing(key), box = L && my(L, "say");
    if (!box) return !fleet;
    box.value = text;
    sized(L);
    return false;
  });
}
const OVER = "over a load"; // its name in the tab's storage, there only from when the page goes to when it's back

/** What's typed in each chat's box, by its key: [[key, text]]. */
const typedNow = () => lanesOn().filter((L) => my(L, "say")).map((L) => [keyOf(L.sel), my(L, "say").value]);
const draftsNow = () => Object.entries(act.drafts).filter(([, text]) => text);
/** Is there a line for this draft: its question is still asked, as far as that's known? */
const draftAsked = (k) => !fleet || !!fleet.error || rows.some((r) => asksFor(r) && keyOfTask(r) === k);
/** Is there anything here that a load without keeping it would lose? */
const losable = () => typedNow().some(([, text]) => text.trim()) || draftsNow().some(([k, text]) => text.trim() && draftAsked(k)) || sends.some((s) => s.state !== "taken");

/** What's sent as the next page has it: what's on its way isn't answered here any more. */
function asLeft(s) {
  const over = { ...s, before: s.before && [...s.before] };
  if (s.state === "going") Object.assign(over, { state: "unknown", why: `The page was loaded again before the server's answer came, so it isn't known whether this was sent. ${ONCE}` });
  if (s.state === "waiting") Object.assign(over, unsent(s));
  return over;
}

/** Keep it in the tab. Whether it's kept. */
function keepPage() {
  try {
    sessionStorage.setItem(OVER, JSON.stringify({ v: 2, typed: typedNow(), drafts: draftsNow(), sends: sends.map(asLeft) }));
    return true;
  } catch (e) {
    return false;
  }
}
function forgetPage() {
  try { sessionStorage.removeItem(OVER); } catch (e) { /* nothing was kept */ }
}

/** What was kept (v 1, the version before's, kept one box's words), or null: none, not this shape, or storage refused. */
function readOver() {
  let k = null;
  try { k = JSON.parse(sessionStorage.getItem(OVER)); } catch (e) { /* none */ }
  if (k && k.v === 1 && typeof k.typed === "string") k = { ...k, v: 2, typed: [[k.key, k.typed]] };
  const whole = k && k.v === 2 && Array.isArray(k.typed) && Array.isArray(k.drafts) && Array.isArray(k.sends);
  return whole ? k : null;
}

const SEND_WORDS = ["kind", "agent", "id", "url", "from", "to", "raw", "text", "why", "said"];
const isSend = (s) => s && Number.isInteger(s.n) && ["taken", "refused", "unknown"].includes(s.state) && SEND_WORDS.every((w) => typeof s[w] === "string");

const keptOver = readOver();
if (keptOver) {
  sends = keptOver.sends.filter(isSend).map((s) => ({ ...s, before: Array.isArray(s.before) ? new Set(s.before) : null }));
  sendNo = Math.max(0, ...sends.map((s) => s.n));
  for (const d of keptOver.drafts) if (Array.isArray(d) && typeof d[1] === "string") act.drafts[d[0]] = d[1];
  for (const s of sends) if (s.end) setTimeout(() => drawSends(false), Math.max(0, s.end - Date.now()) + 50);
}

/** The page is drawn: each message box has its words again, and what was kept is here now.
 * Not before that: a load cut short leaves it for the next. */
function pageBack() {
  typedLeft = keptOver ? keptOver.typed.filter((x) => Array.isArray(x) && typeof x[1] === "string" && x[1]) : [];
  typedBack();
  forgetPage();
  window.addEventListener("pagehide", keepPage);
  window.addEventListener("pageshow", (e) => e.persisted && forgetPage()); // the browser kept the page itself
}
