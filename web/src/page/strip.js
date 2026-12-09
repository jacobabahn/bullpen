// The strip above the message box: what there is to decide about the task that's open, and where it stands, when
// there's something to do (it's ready, finished, in review, stopped or queued); its Accept and Drop ask in place
// (confirm.js). A coordinator's is its Handoff's, when there's one to choose (handoff.js). The prompt cards are the chat's (cards.js), so a task that needs you has none; Open in Rex is in
// the header's ⋯ (head.js).
"use strict";

/** The slow action this page started on a row that's still running, or undefined. */
const runningOn = (r) => (act.running.get(`${r.repo}/${r.id}`) || {}).action;

/** One of the task's actions as a button; while one of them runs, none can be pressed, and
 * its own says so. */
function actBtn(r, label, action, cls, title) {
  const busy = runningOn(r), key = keyFor(action);
  return h("button", { class: `btn ${cls || ""}`, type: "button", "data-act": action, "data-m": `act ${action}`, disabled: !!busy,
    title: title || `Key: ${key}`, "aria-keyshortcuts": key || false },
    busy === action ? [mark("working"), h("span", {}, DOING[action])] : h("span", {}, label));
}
/** The button for an action that's on the page now, in the strip or the ⋯ menu. */
const actionBtn = (action) => document.querySelector(`.head [data-act="${action}"], #strip [data-act="${action}"]`);

/** A task's actions, as the board has them, the one that moves it on last: a ready one's
 * Diff, Tour, Drop and Accept; a finished one's Diff, Drop and Close; in review, Diff and
 * Tour; a stopped one's Diff, Drop and Resume; a queued one's Drop and Start. */
function stripActions(r) {
  const diff = () => actBtn(r, "Diff", "diff", "ghost"), tour = () => actBtn(r, "Tour", "tour", "ghost"), drop = () => actBtn(r, "Drop", "drop", "ghost danger");
  switch (r.status) {
    case "ready": return [diff(), tour(), drop(), actBtn(r, "Accept", "accept", "go")];
    case "finished": return [diff(), drop(), actBtn(r, "Close", "accept", "go")];
    case "review": return [diff(), tour()];
    case "stopped": return [diff(), drop(), actBtn(r, "Resume", "resume", "primary")];
    case "todo": return [drop(), actBtn(r, "Start", "start", "primary")];
    default: return [];
  }
}

/** A ready or finished task's words: its risk, its size and where its change is. */
function readyWords(t) {
  const out = [], level = t.risk && t.risk.level;
  if (level) out.push(h("span", { class: `risk ${level}`, title: t.risk.why || false }, `${upper(level)} risk`));
  if (t.diffstat) out.push(h("span", { class: "num", title: t.diffstat }, t.diffstat));
  if (typeof t.pr === "string" && t.pr) out.push(prLink(t.pr));
  else if (t.local) out.push(h("span", {}, "Local branch"));
  return out;
}

/** A task's pull request (its `pr` is the URL) as a link: "Pull request #16", as the
 * board's pr_short reads the number. */
function prLink(url) {
  const n = (url.match(/\/pull\/(\d+)/) || [])[1];
  const safe = /^https?:\/\//.test(url);
  return h(safe ? "a" : "span", { "data-m": "pr", href: safe ? url : false, target: safe ? "_blank" : false, rel: safe ? "noreferrer" : false },
    n ? `Pull request #${n}` : "Pull request");
}

/** The strip, or "" with nothing to decide: where it stands, and what its row says; or the question it asks. */
function stripEl(r) {
  if (r && r.kind === "coordinator") return handoffStrip(r);
  const acts = r && r.kind === "task" ? stripActions(r) : [];
  if (!acts.length) return "";
  const asking = confirmAt("strip", r);
  if (asking) return asking;
  const own = r.status === "ready" || r.status === "finished" ? readyWords(r.task) : [rowWords(r)].filter(Boolean).map((w) => h("span", { title: w }, w));
  return h("section", { class: `strip ${r.status}`, "aria-label": `${r.id}: ${STATUS[r.status]}` },
    h("div", { class: "strip-words" }, h("b", { class: "st" }, mark(markFor(r)), STRIP_WORD[r.status]), own), h("div", { class: "strip-acts" }, acts));
}
const STRIP_WORD = { ready: "Ready", finished: "Finished", review: "In review", stopped: "Stopped", todo: "Queued" };

/** The strip again, in place. */
function drawStrip(r) {
  const at = $("strip");
  if (at) patchKids(at, [stripEl(r)]);
}

/** Before what's around a chat (or the screen) changes its height: a function that puts it
 * back at its end, if it's there now; the lane's, or with none every chat's shown. */
function keepEnd(L) {
  const backs = (L ? [L] : lanesOn()).map((x) => {
    const box = my(x, "scroll") || my(x, "term"), atEnd = box && box.scrollHeight - box.scrollTop - box.clientHeight < 40;
    return () => atEnd && box.isConnected && (box.scrollTop = box.scrollHeight);
  });
  return () => backs.forEach((back) => back());
}
function toItsEnd(L) {
  const box = my(L, "scroll") || my(L, "term");
  if (box) box.scrollTop = box.scrollHeight;
}
