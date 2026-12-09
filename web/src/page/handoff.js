// A coordinator's Handoff (docs/handoff.md; docs/web.md, Handing a coordinator off): `bullpen
// handoff`, which swaps the agent a coordinator runs in place. Its chat's ⋯ has Hand off…,
// which opens the choice in the strip: to the other agent (Back to it, when that's where the
// last handoff came from), or anew with the agent it has, each with New conversation and
// Cold as switches. A coordinator that a usage limit holds (the snapshot's `handoff.limit`)
// has that strip by itself, Cold on, as the way on; and Mission's card and its Usage limit
// panel have one press for it, a cold handoff to the other agent, asked first in its line.
"use strict";

const AGENT = { claude: "Claude Code", agy: "Antigravity" };
const handoff = {
  open: "", // "repo/id" whose chat strip has the choice, from ⋯
  asking: "", // "repo/id where" asked in Mission's card or the Usage limit panel
  flags: {}, // "repo/id" -> {fresh, cold}, as switched in its strip
};

/** What a coordinator's Handoff offers ({agent, other, back, last, limit}), from its row; null for anything else. */
const handoffOf = (r) => (r && r.kind === "coordinator" && r.coord && r.coord.handoff) || null;
const agentName = (a) => AGENT[a] || a;
/** To the other agent: `back` when the last handoff came from it. */
const toOther = (ho) => (ho.back === ho.other ? "back" : ho.other);
const otherLabel = (ho) => `${ho.back === ho.other ? "Back to" : "To"} ${agentName(ho.other)}`;
/** "off to Antigravity", or "back to Claude Code". */
const handWords = (ho) => `${ho.back === ho.other ? "back" : "off"} to ${agentName(ho.other)}`;

/** Its limit, in words: "At Fable's limit, resets 3:00 PM", or what its pane says. */
function limitSays(l) {
  const when = l.resets ? `, resets ${clock(l.resets)}` : l.screen ? ": its pane says so" : "";
  return `At ${l.name}${when}`;
}

function flagsOf(r) {
  const k = keyOfTask(r), ho = handoffOf(r);
  return handoff.flags[k] || { fresh: false, cold: !!(ho && ho.limit) };
}

/** ⋯'s Hand off…: the choice in the strip. */
function openHandoff(sel) {
  handoff.open = keyOfTask(sel);
  drawHead();
  const to = [...document.querySelectorAll("#strip [data-ho]")].pop(); // to the other agent
  if (to) to.focus();
}

/** The strip of a coordinator's chat: the choice, when ⋯ opened it or a limit holds it; else "". */
function handoffStrip(r) {
  const ho = handoffOf(r), k = keyOfTask(r), busy = runningOn(r) === "handoff";
  if (!ho || r.status === "gone" || (handoff.open !== k && !ho.limit && !busy)) return "";
  const f = flagsOf(r);
  const words = ho.limit
    ? [h("b", { class: "st lim-st" }, limitSays(ho.limit)), h("span", {}, `${agentName(ho.agent)} now: a handoff goes on without it`)]
    : [h("b", { class: "st" }, `Hand ${r.id} off`), h("span", {}, `${agentName(ho.agent)} now`)];
  const flag = (key, label, title) => h("button", { class: "pswitch", type: "button", "aria-pressed": String(!!f[key]), "data-ho-flag": key,
    "data-m": `ho ${key}`, title, disabled: busy || !live }, h("span", { class: "pbox" }), label);
  const go = (agent, label, cls, fresh) => h("button", { class: `btn ${cls}`, type: "button", "data-ho": agent, "data-ho-fresh": fresh ? "1" : false,
    "data-m": `ho to ${agent}${fresh ? " anew" : ""}`, disabled: busy || !live }, h("span", {}, label));
  const acts = busy ? [h("span", { class: "said" }, mark("working"), DOING.handoff)] : [
    flag("fresh", "New conversation", "--fresh: a new conversation, seeded with handoff.md, even where it has one to resume"),
    flag("cold", "Cold", `--cold: bullpen writes handoff.md, without asking ${r.id} to`),
    handoff.open === k ? h("button", { class: "btn ghost", type: "button", "data-ho-cancel": "", "data-m": "ho cancel" }, "Cancel") : "",
    go(ho.agent, `${agentName(ho.agent)}, anew`, "ghost", true),
    go(toOther(ho), otherLabel(ho), "primary")];
  return h("section", { class: `strip handoff${ho.limit ? " limited" : ""}`, role: "group", "aria-label": `Hand ${r.id} off`, "data-m": "handoff" },
    h("div", { class: "strip-words" }, words), h("div", { class: "strip-acts" }, acts));
}

/** One press, where a limit holds it (Mission's card, the Usage limit panel): a cold
 * handoff to the other agent, asked first in its line. `where` tells the two apart. */
function handoffBtn(r, where) {
  const ho = handoffOf(r);
  if (!ho || !ho.limit || r.status === "gone") return "";
  const k = keyOfTask(r), busy = runningOn(r) === "handoff", asking = handoff.asking === `${k} ${where}`;
  const btn = (label, does, cls) => h("button", { class: `btn small ${cls}`, type: "button", "data-ho-quick": does, "data-repo": r.repo, "data-id": r.id,
    "data-where": where, disabled: !!runningOn(r) || !live }, label);
  const box = (...kids) => h("span", { class: "ho-quick", "data-m": `ho ${where}` }, ...kids);
  if (busy) return box(h("span", { class: "said" }, DOING.handoff));
  if (asking) return box(h("span", { class: "q" }, `Hand ${r.id} ${handWords(ho)}, cold?`), btn("Hand off", "yes", "primary"), btn("Cancel", "cancel", "ghost"));
  return box(btn(`Hand ${handWords(ho)}`, "ask", "ghost"));
}

/** The coordinators a limit holds now, from the snapshot. */
const atLimit = () => rows.filter((r) => { const ho = handoffOf(r); return ho && ho.limit && r.status !== "gone"; });

function handOff(sel, body) {
  handoff.open = "";
  handoff.asking = "";
  delete handoff.flags[keyOfTask(sel)];
  run("handoff", body, { repo: sel.repo, id: sel.id });
}

document.addEventListener("click", (e) => {
  const t = e.target, sel = lanes.main.sel;
  const flag = t.closest("[data-ho-flag]");
  if (flag && !flag.disabled && sel) {
    const r = rowFor(sel), f = { ...flagsOf(r) };
    f[flag.dataset.hoFlag] = !f[flag.dataset.hoFlag];
    handoff.flags[keyOfTask(sel)] = f;
    return drawHead();
  }
  if (t.closest("[data-ho-cancel]")) {
    handoff.open = "";
    if (sel) delete handoff.flags[keyOfTask(sel)];
    return drawHead();
  }
  const go = t.closest("[data-ho]");
  if (go && !go.disabled && sel) {
    const f = flagsOf(rowFor(sel));
    return handOff(sel, { agent: go.dataset.ho, fresh: f.fresh || go.dataset.hoFresh === "1", cold: f.cold });
  }
  const quick = t.closest("[data-ho-quick]");
  if (!quick || quick.disabled) return;
  const on = { repo: quick.dataset.repo, id: quick.dataset.id }, does = quick.dataset.hoQuick;
  if (does === "yes") {
    const ho = handoffOf(rowFor(on));
    return ho && handOff(on, { agent: toOther(ho), cold: true });
  }
  handoff.asking = does === "ask" ? `${keyOfTask(on)} ${quick.dataset.where}` : "";
  drawMission();
});
