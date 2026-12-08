// The question an accept or a drop asks first (bullpen_core::confirm): where its button was, in the strip or an Inbox row, else over the page.
"use strict";

const READ = 1000; // how long a question that changed is there before a key says yes to it

/** Ask before an accept or a drop of the task shown (or of a row of Mission's): the question is that task's, as it is
 * now ({action, key, t, where, status, force, error}), asked where the page is, and `at` the strip or the Inbox when
 * they asked it; the keyboard goes back (`from`) to where it was. `drawn` is what it says, `changed` when that last
 * changed while it showed, `downs` when the Space or Enter that's down on its yes went down, by key (keys.js). */
function askFirst(action, sel, more) {
  const r = rowFor(sel);
  const from = act.confirm ? act.confirm.from : placeNow();
  act.confirm = { action, key: keyOfTask(sel), t: aimOf(sel), where: whereNow(), status: r && r.status, at: "", from, drawn: "", changed: -Infinity,
    downs: new Map(), ...more };
}

function confirmPlace(c) {
  if (c.at === "strip" && c.where !== "mission" && !act.drawer) return "strip";
  if (c.at === "inbox" && c.where === "mission" && inboxOf(rows).some((r) => keyOfTask(r) === c.key)) return "inbox";
  return "over";
}

/** What it asks, or null once it's not to be asked: the page has gone elsewhere, or its
 * task isn't as it was when it was asked (ready, say). */
function question() {
  const c = act.confirm, r = c.where === whereNow() && rowFor(c.t);
  const all = r && (c.force || r.status === c.status) && r.confirm;
  const q = all && (c.force ? all.force : c.action === "accept" ? all.accept : all.drop);
  if (!q || !q.ask) return null;
  const verb = c.force ? "Drop anyway" : c.action === "drop" ? "Drop" : r.status === "finished" ? "Close" : "Accept";
  return { r, ask: q.ask, risky: !!q.risky, verb };
}

const answerBtns = (q, size) => [
  h("button", { class: `btn ghost ${size}`, type: "button", "data-confirm": "no" }, "Cancel"),
  h("button", { class: `btn ${q.risky ? "red" : "go"} ${size}`, type: "button", "data-confirm": "yes" }, q.verb)];

function confirmEl() {
  const q = question(), c = act.confirm;
  if (!q) return null;
  const name = `${q.verb} ${q.r.id}`, tone = q.risky ? "risky" : "safe";
  const more = c.error ? h("span", { class: "bad", title: c.error }, c.error) : q.r.task.diffstat ? h("span", { class: "num" }, q.r.task.diffstat) : "";
  switch (confirmPlace(c)) {
    case "strip": return h("section", { class: `strip asking ${tone}`, id: "confirm", role: "group", "aria-label": name },
      h("div", { class: "strip-words" }, h("b", { class: "ask st" }, q.ask), more), h("div", { class: "strip-acts" }, answerBtns(q, "")));
    case "inbox": return h("div", { class: `acts asking ${tone}`, id: "confirm", role: "group", "aria-label": name },
      h("span", { class: `ir-ask ask ${tone}` }, q.ask), answerBtns(q, "small"));
    default: return h("div", { class: `confirm on ${tone}`, id: "confirm", role: "dialog", "aria-label": name },
      h("h4", { class: "ask" }, `${q.r.id}: ${q.ask}`), c.error ? h("p", { class: "bad" }, c.error) : "", h("p", {}, q.r.title),
      h("div", { class: "row-b" }, answerBtns(q, "")));
  }
}

/** The question in place of a row's buttons (`at`: "strip" or "inbox"), when it's asked there; else null. */
function confirmAt(at, r) {
  const c = act.confirm;
  return c && r && c.key === keyOfTask(r) && confirmPlace(c) === at ? confirmEl() : null;
}

/** All a question says: itself, and the task's risk and its review's verdict. */
function saidBy(el) {
  const { risk: level, review } = rowFor(act.confirm.t).task;
  return el.outerHTML + JSON.stringify([level, review && review.verdict]);
}

function drawConfirm() {
  const c = act.confirm, old = $("confirm");
  if (!c) return place(null);
  const el = confirmEl();
  if (!el) return closeConfirm();
  const said = saidBy(el), first = !c.drawn;
  if (!first && said !== c.drawn) unread();
  c.drawn = said;
  if (old && el.outerHTML === old.outerHTML) return; // as it is: keep its focus
  const on = document.activeElement, was = old && old.contains(on) ? on.dataset.confirm : "";
  place(el);
  const now = $("confirm");
  // one that asks by itself (to drop anyway) isn't answered by the next Enter; nor does one take what's being typed
  const typing = (c.force && typedInto(on)) || typingOn(performance.now());
  if (first || !old) typing || now.querySelector(`[data-confirm=${c.force ? "no" : "yes"}]`).focus();
  else if (was) now.querySelector(`[data-confirm=${was}]`).focus();
}

/** Put it where it's asked, and take it from where it was: the strip and the Inbox draw theirs themselves. */
function place(el) {
  const old = $("confirm"), over = !!el && el.matches(".confirm");
  if (old && old.matches(".confirm") && !over) old.remove();
  if (lanes.main.sel && $("strip")) drawStrip(rowFor(lanes.main.sel));
  drawMission();
  if (over) overlay("confirm", el);
}

/** What the question says may not have been read: a key says yes to it in a moment. */
function unread() {
  act.confirm.changed = performance.now();
}
/** Is a press made then too soon after the question changed to be an answer to it? */
const tooSoon = (at) => at - act.confirm.changed < READ;
/** When a press of yes that isn't the mouse's was made: when its key went down, so one that
 * was waiting behind a redraw is too soon, and a Space held over it; a screen reader's has no
 * key. With both down the click is the Enter's, which clicks as it goes down; the earlier
 * says when, so nothing pressed meanwhile makes a held Space an answer. */
function pressedAt(e) {
  const { downs } = act.confirm, key = ["Enter", " "].find((k) => downs.has(k));
  const at = key ? Math.min(...downs.values()) : e.timeStamp;
  downs.delete(key);
  return at;
}

function closeConfirm() {
  const c = act.confirm;
  act.confirm = null;
  letGo($("confirm"));
  drawConfirm();
  c.from();
}

/** y: yes to the question on screen, for the task it names, as it was read. Never to drop
 * anyway, and not while the page may not know how things are. */
function sayYes(e) {
  const c = act.confirm;
  if (c.force || !live || act.running.has(c.key) || tooSoon(e.timeStamp)) return false;
  confirmed(true);
  return true;
}

function confirmed(yes) {
  const c = act.confirm, el = c && confirmEl();
  if (!c) return;
  const asked = el && saidBy(el) === c.drawn; // what's on screen is still what there is to answer
  closeConfirm();
  if (!yes || !asked) return;
  if (c.action === "accept" && act.drawer && act.drawer.kind === "tour") closeDrawer(); // accepted from its end
  const on = c.where === "mission" ? c.t : undefined;
  if (c.ask) run("yes", undefined, { repo: "", id: c.ask, ask: true });
  else if (c.force) run("drop", { force: true }, on);
  else run(c.action, undefined, on);
}
