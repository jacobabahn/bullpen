// The card a working task's sub-agents badge shows while its lines are closed (subcard.js;
// docs/subagents.md): when it shows and hides, what it says, where it sits, and its motion.
"use strict";
const { fleet, iso } = require("./data.js");

const agent = (id, role, doing, minutes) => ({ id, role, kind: "general-purpose", at: iso(minutes), doing });
const PROVIDER = agent("t1", "Provider", "Editing model.rs", 2), TOOLS = agent("t2", "Tools", "Running clippy", 1);
const withAgents = (agents, f = fleet(), id = "BP-34") => {
  const t = f.repos.flatMap((r) => r.tasks).find((x) => x.task.id === id);
  if (agents.length) t.agents = agents;
  else delete t.agents;
  return f;
};
const both = () => withAgents([TOOLS], withAgents([PROVIDER, TOOLS]), "OR-12");
const badge = (id = "BP-34", dir = "/state/bullpen/c4") => `#side [data-m="task ${dir} ${id}"] > .badge`;
const OR12 = badge("OR-12", "/state/orchard/c1");
const TALL = { width: 1280, height: 1400 };

const card = () => {
  const c = document.getElementById("subcard");
  return getComputedStyle(c).visibility !== "visible" ? null
    : [c.querySelector(".ch").textContent, ...[...c.querySelectorAll(".cl")].map((l) => [l.firstChild.matches("svg.m"), ...[...l.children].slice(1).map((e) => e.textContent)])];
};
const shows = (v) => v.run(() => getComputedStyle(document.getElementById("subcard")).visibility === "visible");
const untimed = (c) => c.map((l) => (Array.isArray(l) ? l.slice(0, 3) : l));
const secs = (words) => [...words.matchAll(/(\d+) (min|s)/g)].reduce((n, [, x, u]) => n + Number(x) * (u === "min" ? 60 : 1), 0);
const SHOWN = ["2 agents on BP-34 · working 18m", [true, "Provider", "editing model.rs", "2 min"], [true, "Tools", "running clippy", "1 min"]];

const placed = ([s, edge]) => {
  const c = document.getElementById("subcard").getBoundingClientRect(), p = document.querySelector(s).querySelector(".pill").getBoundingClientRect();
  const origin = getComputedStyle(document.getElementById("subcard")).transformOrigin.split(" ").map((x) => Math.round(parseFloat(x)));
  const mid = Math.round((p.left + p.right) / 2), above = c.bottom <= p.top;
  return { inside: c.left >= edge && c.right <= innerWidth - edge && c.top >= edge && c.bottom <= innerHeight - edge,
    beside: above ? Math.round(p.top - c.bottom) : Math.round(c.top - p.bottom), above, centred: Math.abs((c.left + c.right) / 2 - mid) <= 1,
    origin: [origin[0] === Math.round(mid - c.left), origin[1] === (above ? Math.round(c.height) : 0)] };
};
const moving = () => document.getElementById("subcard").getAnimations().map((a) => a.transitionProperty).filter((p) => p !== "visibility").sort();

module.exports = {
  "Hovering a working task's sub-agents badge shows, after a wait, a card: the count, the task and its age, then a line each with its mark, role, doing and time": async (t) => {
    const v = await t.open("", { clock: true, fleet: withAgents([PROVIDER, TOOLS]) });
    await v.hover(badge());
    t.is("not at once", await shows(v), false);
    await v.pass(150);
    t.is("nor 150 ms on", await shows(v), false);
    await v.pass(250);
    const was = await v.run(card);
    t.is("400 ms on", untimed(was), untimed(SHOWN));
    t.is("it's the badge's description", await v.run((s) => [document.querySelector(s).getAttribute("aria-describedby"), document.getElementById("subcard").role], badge()),
      ["subcard", "tooltip"]);
    await v.pass(5000);
    t.is("its times count on", (await v.run(card)).slice(1).map((l, i) => secs(l[3]) - secs(was[i + 1][3]) >= 5), [true, true]);
    await v.snapshot(withAgents([PROVIDER, TOOLS, agent("t3", "Docs", "Reading web.md", 0)]));
    t.is("one that starts is on it", (await v.run(card)).map((l) => (Array.isArray(l) ? l[1] : l)), ["3 agents on BP-34 · working 18m", "Provider", "Tools", "Docs"]);
  },

  "It hides at once on a press, which opens the lines, and doesn't show while they're open; it hides on leave, and when the last one ends": async (t) => {
    const v = await t.open("", { clock: true, fleet: withAgents([PROVIDER, TOOLS]) });
    await v.hover(badge());
    await v.pass(400);
    await v.click(badge());
    t.is("pressed: gone at once, the lines open", [await shows(v), await v.run((s) => document.querySelector(s).getAttribute("aria-expanded"), badge())], [false, "true"]);
    t.is("nor the badge's description", await v.run((s) => document.querySelector(s).hasAttribute("aria-describedby"), badge()), false);
    await v.away();
    await v.hover(badge());
    await v.pass(1000);
    t.is("not while they're open", await shows(v), false);
    await v.click(badge());
    await v.away();
    await v.pass(1000);
    await v.hover(badge());
    await v.pass(400);
    t.is("closed, it shows again", await shows(v), true);
    await v.away();
    t.is("it hides on leave", await v.run(() => document.getElementById("subcard").classList.contains("on")), false);
    await v.hover(badge());
    await v.pass(400);
    await v.snapshot(withAgents([]));
    t.is("and when the last one ends", await v.run(() => document.getElementById("subcard").classList.contains("on")), false);
  },

  "Moved from one badge to a neighbour's, or back just after, it shows at once and without motion": async (t) => {
    const v = await t.open("", { size: TALL, clock: true, fleet: both(), motion: "no-preference" });
    await v.hover(badge());
    await v.pass(400);
    await v.hover(OR12);
    t.is("the neighbour's at once", [(await v.run(card))[0], await v.run(moving)], ["1 agent on OR-12 · working 9m", []]);
    await v.away();
    await v.pass(100);
    await v.hover(badge());
    t.is("back just after: at once", (await v.run(card))[0], SHOWN[0]);
    await v.away();
    await v.pass(400);
    await v.hover(OR12);
    t.is("later, the wait again", await v.run(() => document.getElementById("subcard").classList.contains("on")), false);
  },

  "Keyboard focus shows it at once, with no motion, and a blur or Esc hides it": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]), motion: "no-preference" });
    await v.focus(`#side [data-k="row /state/bullpen/c4 BP-34"]`);
    await v.key("Tab");
    t.is("focused", [await v.at(), await v.run(card), await v.run(moving)], ["agents /state/bullpen/c4 BP-34", SHOWN, []]);
    await v.key("Tab");
    t.is("a blur hides it", await v.run(() => document.getElementById("subcard").classList.contains("on")), false);
    await v.key("Shift+Tab");
    await v.key("Escape");
    t.is("so does Esc", await v.run(() => document.getElementById("subcard").classList.contains("on")), false);
  },

  "Hover never shows it on a touch screen": async (t) => {
    const v = await t.open("", { size: "tablet", clock: true, fleet: withAgents([PROVIDER, TOOLS]) });
    await v.hover(badge());
    await v.pass(1000);
    t.is("hovered", await shows(v), false);
  },

  "It sits 6 px from the badge's pill, centred on it, inside the window, flipped above near the bottom, and grows from the pill": async (t) => {
    const v = await t.open("", { size: TALL, fleet: withAgents([PROVIDER, TOOLS]) });
    await v.hover(badge());
    await v.sees("shown", card, SHOWN);
    t.is("below", await v.run(placed, [badge(), 8]), { inside: true, beside: 6, above: false, centred: true, origin: [true, true] });
    const low = await v.run((s) => Math.round(document.querySelector(s).querySelector(".pill").getBoundingClientRect().bottom), badge());
    await v.size(1280, low + 30);
    await v.away();
    await v.hover(badge());
    await v.sees("shown again", card, SHOWN);
    t.is("near the bottom, above", await v.run(placed, [badge(), 8]), { inside: true, beside: 6, above: true, centred: true, origin: [true, true] });
    for (const size of ["phone", "narrow"]) {
      const w = await t.open("", { size, fleet: withAgents([PROVIDER, TOOLS]) });
      await w.focus(`#side [data-k="row /state/bullpen/c4 BP-34"]`);
      await w.key("Tab");
      t.is(`${size}: focused at the window's edge, kept inside`, (await w.run(placed, [badge(), 8])).inside, true);
    }
  },

  "It grows from the pill and fades in 150 ms, and goes in 100 ms; with reduced motion it only fades": async (t) => {
    for (const motion of ["no-preference", "reduce"]) {
      const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]), motion });
      const timing = () => getComputedStyle(document.getElementById("subcard")).transitionDuration;
      await v.hover(badge());
      await v.sees(`${motion}: it comes in`, moving, motion === "reduce" ? ["opacity"] : ["opacity", "transform"]);
      t.is(`${motion}: in`, (await v.run(timing)).split(", ").slice(0, 2), ["0.15s", "0.15s"]);
      await v.sees("in", moving, []);
      await v.away();
      t.is(`${motion}: out`, (await v.run(timing)).split(", ").slice(0, 2), ["0.1s", "0.1s"]);
      await v.sees("out", moving, []);
      t.is(`${motion}: to`, await v.run(() => getComputedStyle(document.getElementById("subcard")).transform), motion === "reduce" ? "none" : "matrix(0.97, 0, 0, 0.97, 0, 0)");
    }
  },

  "The card is 4.5:1 in every theme": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]) });
    await v.hover(badge());
    await v.sees("shown", () => getComputedStyle(document.getElementById("subcard")).visibility, "visible");
    for (const theme of await v.run(() => THEMES.map(([k]) => k))) {
      await v.run((a) => chooseLook("theme", a), theme);
      t.is(theme, await v.faint("#subcard"), []);
    }
  },
};
