// The working line at the chat's end (the `working` event): that the agent's working, how
// long its turn has run, and what it does when that's known and the chat doesn't say it
// already. A message from here that was just typed has it at once, as "On its way…", until
// the agent is heard to work. It says nothing that isn't known: not while the stream is down
// or quiet, nor at a prompt, whose card says so.
"use strict";

const working = {
  on: null, // what was heard last for what's shown: {doing, tool, from (when the turn began, by this clock; 0: not known)}
  soon: null, // a message just typed: {key (the chat its item comes in), until}
  said: false, // a screen reader heard that it works
};
const SOON = 2000; // how long a message just typed may take to be heard worked on
const SILENT = 20 * 1000; // the server pings every 15 s: quieter than this, what was heard may be over
const TURN_DOES = { thinking: "Thinking", compacting: "Compacting the conversation" };

const heardWork = h("div", { class: "hear", id: "heard-working", role: "status", "aria-live": "polite" });
document.body.append(heardWork);

/** The line, after the chat's column: its parts are only ever changed in place. */
function workingEl() {
  return h("div", { class: "turn", id: "working", hidden: true }, mark("working"),
    h("span", { class: "w-is" }), h("span", { class: "w-for num" }), h("span", { class: "w-doing" }));
}

/** Does it work, as far as is known now? */
function works(sel) {
  if (!working.on || !live || Date.now() - heardAt > SILENT) return false;
  const p = act.prompt;
  return !(p && p.who === (isCoordId(sel.id) ? "coordinator" : sel.who));
}
/** Was a message from here typed just now, or taken in before its answer came? */
function onItsWay(sel) {
  const key = keyOf(sel), soon = working.soon;
  if (!live || act.prompt) return false;
  if (soon && soon.key === key && Date.now() < soon.until) return true;
  return sends.some((s) => s.to === key && s.state === "going" && s.item && s.item.kind !== "queued");
}

/** What it does, "" when that isn't known or a line of the chat says it: a tool is its own
 * line's while it runs, and over once the chat has anything later. */
function doingNow(w) {
  if (w.doing === "compacting") return TURN_DOES.compacting;
  const items = chat && chat.state === "ok" ? chat.items : [];
  if (items.some((i) => i.kind === "tools" && i.doing)) return "";
  if (w.doing) return TURN_DOES[w.doing] || "";
  if (!w.tool || !items.length) return "";
  const last = Math.max(...items.map((i) => stamp(i.at) + (i.kind === "tools" ? i.ms || 0 : 0)));
  return w.tool.at > last ? w.tool.text : "";
}

function drawWorking() {
  const el = $("working"), sel = route();
  if (!el || !sel) return;
  const on = works(sel), w = working.on, shows = !!chat && chat.state === "ok" && (on || onItsWay(sel));
  const words = [on ? "Working" : "On its way…", on && w.from ? span(Date.now() - w.from) : "", on ? doingNow(w) : ""];
  if (shows) [...el.querySelectorAll("span")].forEach((e, i) => { if (e.textContent !== words[i]) e.textContent = words[i]; });
  if (el.hidden === shows) {
    const toEnd = keepEnd();
    el.hidden = !shows;
    toEnd();
  }
  const say = shows && on;
  if (say === working.said) return;
  working.said = say;
  heardWork.replaceChildren(say ? h("span", {}, "Working") : "");
}

/** Whether the watched agent works, or null. */
function heardWorking(e) {
  let w;
  try { w = JSON.parse(e.data); } catch (err) { return; }
  const on = !!w && typeof w === "object";
  working.on = on ? { doing: w.doing, tool: w.tool, from: w.ms == null ? 0 : Date.now() - w.ms } : null;
  if (on) working.soon = null;
  drawWorking();
}

/** A message from here was typed into its agent's pane. */
function workSoon(s) {
  working.soon = { key: s.to, until: Date.now() + SOON };
  setTimeout(drawWorking, SOON + 50);
  drawWorking();
}

/** What was heard is of another chat, or of a stream that's down: it isn't known now. */
function noWorking() {
  working.on = null;
  drawWorking();
}

setInterval(drawWorking, 1000);
