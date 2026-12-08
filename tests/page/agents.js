// A working task's sub-agents in the sidebar (agents.js; docs/subagents.md): the badge in its
// age's place, the lines it opens and closes, what moves when one starts or ends, and motion.
"use strict";
const { fleet, iso } = require("./data.js");
const { rowOf } = require("./lib.js");

const agent = (id, role, doing, minutes) => ({ id, role, kind: "general-purpose", at: iso(minutes), doing });
const PROVIDER = agent("t1", "Provider", "Editing model.rs", 2), TOOLS = agent("t2", "Tools", "Running clippy", 1);
const withAgents = (agents, id = "BP-34", f = fleet()) => {
  const t = f.repos.flatMap((r) => r.tasks).find((x) => x.task.id === id);
  if (agents.length) t.agents = agents;
  else delete t.agents;
  return f;
};
const TASK = (id = "BP-34", dir = "/state/bullpen/c4") => `#side [data-m="task ${dir} ${id}"]`;
const badge = (id, dir) => `${TASK(id, dir)} > .badge`;
const seen = (s) => {
  const task = document.querySelector(s), b = task.querySelector(".badge"), subs = task.querySelector(".subs-in");
  return {
    badge: b && getComputedStyle(b).visibility === "visible" ? b.textContent : null,
    age: getComputedStyle(task.querySelector(".slot .age")).opacity,
    open: b ? b.getAttribute("aria-expanded") : null,
    lines: getComputedStyle(subs).visibility === "visible" ? [...subs.querySelectorAll(".sub-in")].map((l) => [...l.children].slice(1).map((e) => e.textContent)) : [],
  };
};
const places = () => [...document.querySelectorAll("#groups a.row, #groups .fold-line")].map((e) => [e.dataset.k, Math.round(e.getBoundingClientRect().top)]);
const titleBox = (s) => { const r = document.querySelector(s).querySelector(".t").getBoundingClientRect(); return [Math.round(r.right), Math.round(r.height)]; };
const moving = (s) => [...new Set([...document.querySelectorAll(`${s} .subs, ${s} .chev`)].flatMap((e) => e.getAnimations({ subtree: true }))
  .map((a) => a.transitionProperty).filter((p) => p && p !== "visibility"))].sort();
const done = (v, s) => v.sees("its motion ends", (x) => document.querySelector(x).getAnimations({ subtree: true }).filter((a) => a.transitionProperty).length, 0, s);

module.exports = {
  "A working task with sub-agents has a badge with their count in its age's place; one with none has its age; no other task has a badge": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]) });
    t.is("BP-34", await v.run(seen, TASK()), { badge: "2 agents", age: "0", open: "false", lines: [] });
    t.is("OR-12, with none", await v.run(seen, TASK("OR-12", "/state/orchard/c1")), { badge: null, age: "1", open: null, lines: [] });
    t.is("its press is out of the keyboard's way", await v.run((s) => document.querySelector(s).tabIndex, badge("OR-12", "/state/orchard/c1")), -1);
    t.is("no other task's", await v.count("#side .task > .badge"), 2);
    t.is("no tooltip of its own: its card names them (subcard.js)", await v.run((s) => document.querySelector(s).title, badge()), "");
    await v.snapshot(withAgents([PROVIDER]));
    t.is("one", (await v.run(seen, TASK())).badge, "1 agent");
  },

  "The badge opens one line a sub-agent under its task, with its role, what it does and how long it has run, and closes them again": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]) });
    const at = await v.hash();
    await v.click(badge());
    t.is("open", await v.run(seen, TASK()), { badge: "2 agents", age: "0", open: "true",
      lines: [["Provider", "editing model.rs", "2m"], ["Tools", "running clippy", "1m"]] });
    t.is("its chat isn't opened", await v.hash(), at);
    t.is("under the row", await v.run((s) => { const task = document.querySelector(s); return task.querySelector(".subs").getBoundingClientRect().top >= task.querySelector("a.row").getBoundingClientRect().bottom - 1; }, TASK()), true);
    await v.click(badge());
    await v.sees("closed", seen, { badge: "2 agents", age: "0", open: "false", lines: [] }, TASK());
    await v.focus(badge());
    await v.key("Enter");
    t.is("from the keyboard too", (await v.run(seen, TASK())).open, "true");
  },

  "Nothing opens by itself: a sub-agent starting leaves the lines closed, and with the last gone they and the badge go, the next closed": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER]) });
    await v.snapshot(withAgents([PROVIDER, TOOLS]));
    t.is("closed when another starts", (await v.run(seen, TASK())).open, "false");
    await v.click(badge());
    await v.snapshot(withAgents([]));
    await v.sees("with none, no badge and no lines", seen, { badge: null, age: "1", open: null, lines: [] }, TASK());
    await v.snapshot(withAgents([TOOLS]));
    await v.sees("the next start closed", seen, { badge: "1 agent", age: "0", open: "false", lines: [] }, TASK());
  },

  "A sub-agent starting or ending moves nothing in the list while its lines are closed: not the task's title, nor any row": async (t) => {
    for (const size of ["wide", "phone"]) {
      const v = await t.open("", { size });
      const was = await v.run(places), title = await v.run(titleBox, TASK());
      await v.snapshot(withAgents([PROVIDER, TOOLS]));
      t.is(`${size}: one starts`, await v.run(places), was);
      t.is(`${size}: its title`, await v.run(titleBox, TASK()), title);
      await v.snapshot(withAgents([]));
      t.is(`${size}: the last ends`, await v.run(places), was);
    }
  },

  "Open, a sub-agent's line comes and goes in its own room, the rows below moved by it alone, and it leaves the page after": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER]), motion: "no-preference" });
    await v.click(badge());
    await done(v, TASK());
    const was = await v.run(places), line = await v.run((s) => document.querySelector(s).querySelector(".sub").offsetHeight, TASK());
    await v.snapshot(withAgents([PROVIDER, TOOLS]));
    t.is("it comes in by its height and fades in", await v.run(moving, TASK()), ["grid-template-rows", "opacity"]);
    await done(v, TASK());
    const below = (p) => p.filter(([k]) => k === "row /state/bullpen/c4 BP-37" || k === "done /state/bullpen/c4").map((x) => x[1]);
    t.is("the rows below moved down by a line", below(await v.run(places)), below(was).map((y) => y + line));
    t.is("the rows above didn't", (await v.run(places)).slice(0, 4), was.slice(0, 4));
    await v.snapshot(withAgents([TOOLS]));
    t.is("the one that ended closes its gap and fades", await v.run((s) => [...document.querySelectorAll(`${s} .sub`)].map((e) => e.className), TASK()),
      ["sub leaving", "sub"]);
    await v.sees("and is gone after", (s) => document.querySelectorAll(`${s} .sub`).length, 1, TASK());
    t.is("the rows below back where they were", below(await v.run(places)), below(was));
  },

  "Opening and closing moves the lines' room, their fade and the chevron together, and can turn back mid-way": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]), motion: "no-preference" });
    await v.click(badge());
    t.is("what moves", await v.run(moving, TASK()), ["grid-template-rows", "opacity", "transform"]);
    t.is("the chevron turns", await v.run((s) => document.querySelector(s).querySelector(".chev").getAnimations().length, TASK()), 1);
    await v.click(badge());
    t.is("pressed again mid-way, it turns back", [(await v.run(seen, TASK())).open, await v.run(moving, TASK())], ["false", ["grid-template-rows", "opacity", "transform"]]);
    await done(v, TASK());
    t.is("and ends closed", await v.run((s) => document.querySelector(s).querySelector(".subs").offsetHeight, TASK()), 0);
    await v.focus(badge());
    await v.key("Enter");
    t.is("from the keyboard, at once", await v.run(moving, TASK()), []);
  },

  "With reduced motion the lines open and close at once, only fading, and the chevron turns at once": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]) });
    await v.click(badge());
    t.is("opening", (await v.run(moving, TASK())).filter((p) => p !== "opacity"), []);
    t.is("its room at once", await v.run((s) => document.querySelector(s).querySelector(".subs").offsetHeight > 40, TASK()), true);
    await v.snapshot(withAgents([TOOLS]));
    t.is("a line that ends goes at once", await v.count(`${TASK()} .sub`), 1);
  },

  "The badge is in sight on its row, clear of the title, in the age's ink with no fill, light and dark, wide and on a phone; on a touch screen its whole 44 px press is in its row": async (t) => {
    for (const [size, theme, touch] of [["wide", "light", false], ["wide", "dark", false], ["tablet", "light", true], ["phone", "light", true], ["narrow", "dark", true]]) {
      const v = await t.open("", { size, theme, fleet: withAgents([PROVIDER, TOOLS]) });
      const got = await v.run(([s, row, touch]) => {
        const b = document.querySelector(s);
        b.scrollIntoView({ block: "center" });
        const box = b.getBoundingClientRect(), pill = b.querySelector(".pill").getBoundingClientRect();
        const r = document.querySelector(row).getBoundingClientRect(), t = document.querySelector(row).querySelector(".t").getBoundingClientRect();
        const line = parseFloat(getComputedStyle(document.querySelector(row).querySelector(".t")).lineHeight);
        const pst = getComputedStyle(b.querySelector(".pill")), age = getComputedStyle(document.querySelector(row).querySelector(".age"));
        const corners = [[box.left + 2, box.top + 2], [box.right - 2, box.top + 2], [box.left + 2, box.bottom - 2], [box.right - 2, box.bottom - 2]];
        return { inRow: box.top >= r.top && box.bottom <= r.bottom && box.right <= r.right, clear: pill.left >= t.right,
          onFirstLine: Math.abs((pill.top + pill.bottom) / 2 - (t.top + line / 2)) <= 1.5,
          seen: pst.color === age.color && pst.backgroundColor === "rgba(0, 0, 0, 0)",
          press: touch ? Math.min(box.width, box.height) >= 44 && corners.every(([x, y]) => b.contains(document.elementFromPoint(x, y))) : true };
      }, [badge(), rowOf("BP-34"), touch]);
      t.is(`${size}, ${theme}`, got, { inRow: true, clear: true, onFirstLine: true, seen: true, press: true });
    }
  },

  "The badge and the lines are 4.5:1 in every theme and side": async (t) => {
    const v = await t.open("", { fleet: withAgents([PROVIDER, TOOLS]) });
    await v.click(badge());
    for (const theme of await v.run(() => THEMES.map(([k]) => k))) {
      for (const side of ["light", "dark"]) {
        await v.run(([a, b]) => { chooseLook("theme", a); chooseLook("side", b); }, [theme, side]);
        t.is(`${theme} ${side}`, await v.faint(`${TASK()} .pill, ${TASK()} .subs`), []);
      }
    }
  },
};
