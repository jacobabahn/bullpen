// The working line at the chat's end (the `working` event): that the agent's working, how
// long its turn has run, and what it does when that's known and the chat doesn't say it
// already. A message from here that was just typed has it at once, as "On its way…", until
// the agent is heard to work. It says nothing that isn't known: not while the stream is down
// or quiet, nor at a prompt, whose card says so. Each lane's (lanes.js) `working`: {on: what
// was heard last for its chat, {doing, tool, from (when the turn began, by this clock; 0: not
// known)}; soon: a message just typed, {s (its send, sends.js), until}; said: a screen reader
// heard that it works, in this chat; ended: and a turn was heard to end since}. heardFor is the
// lane whose working the screen reader heard last.
"use strict";

const SOON = 2000; // how long a message just typed may take to be heard worked on
const SILENT = 20 * 1000; // the server pings every 15 s: quieter than this, what was heard may be over
const TURN_DOES = { thinking: "Thinking", compacting: "Compacting the conversation" };

const heardWork = h("div", { class: "hear", id: "heard-working", role: "status", "aria-live": "polite" });
document.body.append(heardWork);
let heardFor = null;

/** The line, after the chat's column: its parts are only ever changed in place. */
function workingEl(L) {
  return h("div", { class: "turn", id: L.pre + "working", hidden: true }, mark("working"),
    h("span", { class: "w-is" }), h("span", { class: "w-for num" }), h("span", { class: "w-doing" }));
}

/** Does its agent work, as far as is known now? */
function works(L) {
  return !!L.working.on && Date.now() - L.heardAt <= SILENT && !atPrompt(L);
}
const atPrompt = (L) => !!L.prompt && L.prompt.who === whoOf(L.sel);
/** Was a message from here typed just now, or taken in before its answer came? */
function onItsWay(L) {
  const key = keyOf(L.sel), soon = L.working.soon;
  if (!live || L.prompt) return false;
  if (soon && soon.s.to === key && !soon.s.over && Date.now() < soon.until) return true;
  return sends.some((s) => s.to === key && s.state === "going" && takenIn(s) && !s.over);
}
const takenIn = (s) => !!s.item && s.item.kind !== "queued";

/** What it does, "" when that isn't known or a line of the chat says it: a tool is its own
 * line's while it runs, and over once the chat has anything later. */
function doingNow(L, w) {
  if (w.doing === "compacting") return TURN_DOES.compacting;
  const items = L.chat && L.chat.state === "ok" ? L.chat.items : [];
  if (items.some((i) => i.kind === "tools" && i.doing)) return "";
  if (w.doing) return TURN_DOES[w.doing] || "";
  if (!w.tool || !items.length) return "";
  const last = Math.max(...items.map((i) => stamp(i.at) + (i.kind === "tools" ? i.ms || 0 : 0)));
  return w.tool.at > last ? w.tool.text : "";
}

function drawWorking(L) {
  const el = my(L, "working");
  if (!el || !L.sel) return;
  const on = works(L), w = L.working.on, shows = !!L.chat && L.chat.state === "ok" && (on || onItsWay(L));
  const words = [on ? "Working" : "On its way…", on && w.from ? span(Date.now() - w.from) : "", on ? doingNow(L, w) : ""];
  if (shows) [...el.querySelectorAll("span")].forEach((e, i) => { if (e.textContent !== words[i]) e.textContent = words[i]; });
  if (el.hidden === shows) {
    const toEnd = keepEnd(L);
    el.hidden = !shows;
    toEnd();
  }
  if (!(shows && on)) {
    if (heardFor === L && heardWork.hasChildNodes()) heardWork.replaceChildren();
    return;
  }
  if (L.working.said && !L.working.ended) return; // the same turn, though the stream dropped meanwhile
  Object.assign(L.working, { said: true, ended: false });
  heardFor = L;
  const both = lanes.main.sel && lanes.chief.sel; // which of the two works
  heardWork.replaceChildren(h("span", {}, both && L === lanes.chief ? "The chief is working" : "Working"));
}

/** What the lane's agent does, false when it works in no turn, or null when that isn't known. */
function heardWorking(L, e) {
  let w;
  try { w = JSON.parse(e.data); } catch (err) { return; }
  const on = !!w && typeof w === "object";
  L.working.on = on ? { doing: w.doing, tool: w.tool, from: w.ms == null ? 0 : Date.now() - w.ms } : null;
  if (on) L.working.soon = null;
  else {
    if (w === false) L.working.ended = true; // at a prompt it isn't known: the turn goes on once that's answered
    const key = keyOf(L.sel);
    for (const s of [...sends, ...(L.working.soon ? [L.working.soon.s] : [])]) if (s.to === key && takenIn(s)) s.over = true;
  }
  drawWorking(L);
}

/** A message from here was typed into its agent's pane. (`over`: the turn it was taken into
 * was heard to end, or it isn't known any more whether its agent works.) */
function workSoon(s) {
  const L = laneShowing(s.to);
  if (!L) return;
  L.working.soon = { s, until: Date.now() + SOON };
  setTimeout(() => drawWorking(L), SOON + 50);
  drawWorking(L);
}

/** What was heard is of another chat, or of a stream that's down: it isn't known now. */
function noWorking(L) {
  L.working.on = null;
  drawWorking(L);
}

setInterval(() => lanesOn().forEach(drawWorking), 1000);
