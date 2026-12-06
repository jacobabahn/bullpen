// What scrolls: the message box only past its most, and only the page's own scroll boxes, never the document or a column beside them.
"use strict";
const { withChief } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const CHIEF = { mode: JSON.stringify("chief") };
const SCROLLERS = ["groups", "scroll", "chief-scroll", "fleet"];

const OVERFLOWING_OUTSIDE_SCROLL_BOXES = (scrollers) => {
  const d = document.documentElement, out = [];
  if (d.scrollWidth > d.clientWidth || d.scrollHeight > d.clientHeight) out.push(`the document, ${d.scrollWidth}x${d.scrollHeight} in ${d.clientWidth}x${d.clientHeight}`);
  for (const e of document.querySelectorAll("body, body *")) {
    if (!e.getClientRects().length || scrollers.includes(e.id) || e.closest("svg")) continue;
    const s = getComputedStyle(e), scrolls = /auto|scroll/.test(s.overflowX + s.overflowY);
    const column = e.matches("body, .app, .app > *, .side > *, .main > *, .mgrid > *");
    if (s.visibility !== "hidden" && (scrolls || column) && (e.scrollWidth > e.clientWidth || e.scrollHeight > e.clientHeight)) {
      out.push(`${e.id || e.className || e.tagName}, ${e.scrollWidth}x${e.scrollHeight} in ${e.clientWidth}x${e.clientHeight}`);
    }
  }
  return out;
};
const box = (id) => {
  const ta = document.getElementById(id);
  return { over: ta.scrollHeight > ta.clientHeight, most: parseFloat(getComputedStyle(ta).maxHeight), height: ta.clientHeight };
};

const PLACES = [
  ["a coordinator's chat", "#bullpen/c4", {}],
  ["a coordinator's chat, the sidebar hidden", "#bullpen/c4", { storage: { "side-hidden": "true" } }],
  ["a task's chat, the sidebar hidden", "#bullpen/BP-26", { storage: { "side-hidden": "true" } }],
  ["Mission", "#mission", { fleet: withChief("idle") }],
  ["Mission, the sidebar hidden", "#mission", { fleet: withChief("idle"), storage: { "side-hidden": "true" } }],
  ["Mission in Chief mode", "#mission", { fleet: withChief("idle"), storage: CHIEF }],
  ["Status in Chief mode", "#status", { fleet: withChief("idle"), storage: CHIEF }],
  ["a chat in Chief mode", "#bullpen/BP-26", { size: WIDE, fleet: withChief("idle"), storage: CHIEF }],
  ["a chat in Chief mode, the chief hidden", "#bullpen/BP-26", { size: WIDE, fleet: withChief("idle"), storage: { ...CHIEF, "side-hidden": "true" } }],
  ["a chat at the narrowest", "#bullpen/c4", { size: "small" }],
  ["a phone's list", "", { size: "phone" }],
  ["a phone's chat", "#bullpen/c4", { size: "phone" }],
  ["a phone's Mission", "#mission", { size: "phone", fleet: withChief("idle") }],
  ["a phone's chief", "", { size: "phone", fleet: withChief("idle"), storage: CHIEF }],
  ["a chat at 320 px", "#bullpen/BP-26", { size: "narrow" }],
];

module.exports = {
  "An empty message box and a one-line one don't scroll, one past its most does: on a chat, the chief's and a phone's": async (t) => {
    for (const [where, hash, id, o] of [["a chat", "#bullpen/c4", "say", {}], ["the chief's", "#mission", "chief-say", { size: WIDE, fleet: withChief("idle"), storage: CHIEF }],
      ["a phone's", "#bullpen/c4", "say", { size: "phone" }]]) {
      const v = await t.open(hash, o);
      t.is(`${where}: empty`, (await v.run(box, id)).over, false);
      await v.p.fill(`#${id}`, "One line to send");
      t.is(`${where}: one line`, (await v.run(box, id)).over, false);
      await v.p.fill(`#${id}`, "A line\n".repeat(3));
      t.is(`${where}: three lines`, (await v.run(box, id)).over, false);
      await v.p.fill(`#${id}`, "A line\n".repeat(20));
      const { over, most, height } = await v.run(box, id);
      t.is(`${where}: past its most, it scrolls at that height`, [over, height], [true, most]);
    }
  },

  "Nothing scrolls but the page's scroll boxes: not the document nor a column, on a chat, Mission, Status, in Chief mode, the left column shown and hidden, and a phone": async (t) => {
    for (const [where, hash, o] of PLACES) {
      const v = await t.open(hash, o);
      t.is(`${where}: what overflows`, await v.run(OVERFLOWING_OUTSIDE_SCROLL_BOXES, SCROLLERS), []);
    }
  },
};
