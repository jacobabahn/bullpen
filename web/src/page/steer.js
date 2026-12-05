// Send now: a message the agent has queued (it was working when it came) is taken in at
// once. Its bubble in the chat says it's queued and has the button; ⌘⏎ in the message box
// sends one that way from the start (keys.js, sends.js). Both run the command's --now, which
// presses the key in the pane only when it's safe (docs/web.md, Send now). All that's queued
// in a pane goes with one press, so the button says how many.
"use strict";

const NOW_DOES = "Send now cuts short what it's writing or reading; a command it's running goes on in the background.";

// What was pressed, by the agent: {key (the item's), uid (its POST's ID), going, why, lost (it isn't
// known: pressed again, it's the same POST)}. The last of each agent's.
const steers = new Map();
const steerKey = (L, item) => `${L.chat.key} ${item.id} ${item.text}`;
/** Is a Send now of this agent's on its way? A message waits for it, as for another message. */
const steering = (agent) => !!(steers.get(agent) || {}).going;

const queuedNow = (L) => (L.chat && L.chat.state === "ok" ? L.chat.items.filter((i) => i.kind === "queued") : []);

/** How many of what's queued were sent from here, to this agent: ⌘⏎ sends them along. One
 * queued by hand in the pane isn't counted, so it isn't sent by it. */
function queuedHere(agent) {
  const L = laneReading(`${agent}/worker`);
  if (!L) return 0;
  const ids = new Set(queuedNow(L).map((i) => i.id));
  return sends.filter((s) => s.agent === agent && s.to === L.chat.key && s.item && ids.has(s.item.id)).length;
}

/** A queued message's bubble: that it waits, or why it wasn't sent now, and Send now. */
function queuedEl(item, L) {
  const sel = L.sel, all = queuedNow(L), agent = keyOfTask(sel), last = all.at(-1) === item;
  const st = steers.get(agent) || {}, mine = st.key === steerKey(L, item);
  const sent = sends.find((s) => s.to === L.chat.key && s.item && s.item.id === item.id);
  const why = mine && st.why ? st.why : sent && sent.now && waits(sent) ? `${upper(sent.said)}.` : "";
  const canNow = sel.who !== "reviewer"; // what's sent from a reviewer's chat goes to its worker
  return h("div", { class: "msg me queued", "data-queued": item.id, tabindex: "-1" }, h("div", {},
    h("div", { class: "bubble" }, parts(item)),
    h("div", { class: why ? "meta why" : "meta" }, why || "Queued: it's taken in after the step it's on"),
    canNow ? h("div", { class: "now-b" },
      h("button", { class: "btn", type: "button", "data-now": item.id, title: NOW_DOES, disabled: offFor(sel) || busy(agent) },
        mine && st.going ? "Sending…" : all.length > 1 ? `Send all ${all.length} now` : "Send now")) : "",
    canNow && last ? h("div", { class: "meta" }, NOW_DOES) : ""));
}

/** Is something of the agent's being sent? The server takes one at a time. */
const busy = (agent) => steering(agent) || sends.some((s) => s.agent === agent && ["waiting", "going"].includes(s.state));

/** Send what's queued now: this one, and all that's shown as queued with it. Nothing is typed. */
async function sendNow(L, id) {
  const sel = L.sel, all = queuedNow(L), item = all.find((i) => i.id === id);
  if (!sel || !item || sel.who === "reviewer") return;
  const agent = keyOfTask(sel), was = steers.get(agent) || {}, again = !!was.lost && was.key === steerKey(L, item);
  const st = { key: steerKey(L, item), uid: again ? was.uid : newId(), going: true, why: "" };
  steers.set(agent, st);
  drawSends(false);
  // none in as long as a message's answer may take is a lost one, so that messages go on
  let late;
  const lost = new Promise((go) => { late = setTimeout(() => go({ lost: true }), ANSWER); });
  const out = await Promise.race([post(actUrl(sel, "now"), { text: item.text, others: all.length - 1, send: st.uid }), lost]);
  clearTimeout(late);
  st.going = false;
  st.lost = !!out.lost || (again && !!out.bare);
  const took = out.ok && /^sent /.test(out.said || "");
  if (!took) st.why = st.lost ? "The server's answer didn't come, so it isn't known whether it was sent now." : out.unknown ? `It isn't known whether it was sent now: ${out.error}.` : `${upper(out.ok ? out.said : out.error || "it wasn't sent now")}.`.replace(/\.\.$/, ".");
  const words = took ? `${upper(out.said)}.` : st.why;
  if (lanesOn().some((x) => keyOfTask(x.sel) === agent)) hear(words);
  else if (!took) toast(`${sel.id}: ${words}`, true);
  if (took) steers.delete(agent);
  drawSends(false);
  next(agent);
}

document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-now]");
  if (b && !b.disabled) sendNow(laneOf(b), b.dataset.now);
});
