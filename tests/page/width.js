// The sidebar's width: its handle and keys, its limits, and what's kept.
"use strict";
const { many, ready, fleet } = require("./data.js");

const shown = () => document.getElementById("side").offsetWidth;
const grip = (v) => v.run(() => { const r = document.getElementById("grip").getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + 300 }; });
/** Drag the handle by so many pixels, without letting go. */
async function drag(v, by) {
  const { x, y } = await grip(v);
  await v.p.mouse.move(x, y);
  await v.p.mouse.down();
  await v.p.mouse.move(x + by / 2, y);
  await v.p.mouse.move(x + by, y);
}

// Each rule, and its check.
module.exports = {
  "Dragging its edge sets the width, from 260 to what leaves the main part 420, and keeps it": async (t) => {
    const v = await t.open("#bullpen/c4");
    t.is("the usual", await v.run(shown), 356);
    await drag(v, 120);
    await v.sees("120 wider, while it's dragged", shown, 476);
    t.is("not kept yet", await v.kept("width"), null);
    await v.p.mouse.up();
    t.is("kept once let go", await v.kept("width"), 476);
    await drag(v, -600);
    await v.p.mouse.up();
    await v.sees("the least", shown, 260);
    await drag(v, 1200);
    await v.p.mouse.up();
    await v.sees("the main part at its least", () => document.getElementById("main").offsetWidth, 420);
  },

  "Esc during a drag puts the width back, and is the drag's alone": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("v");
    t.is("a drawer is open", await v.top(), "drawer");
    await drag(v, 90);
    await v.sees("wider", shown, 446);
    await v.key("Escape");
    await v.sees("back", shown, 356);
    await v.p.mouse.up();
    await v.settle();
    t.is("nothing kept, and the drawer open", [await v.run(shown), await v.kept("width"), await v.top()], [356, null, "drawer"]);
  },

  "A drag that ends where it began changes nothing; a double-click sets the usual width": async (t) => {
    const v = await t.open("#bullpen/c4", { storage: { width: "900" }, size: { width: 900, height: 700 } });
    const was = await v.run(shown);
    await drag(v, -80);
    await v.sees("80 narrower, meanwhile", shown, was - 80);
    const { x: now, y: at } = await grip(v);
    await v.p.mouse.move(now + 80, at);
    await v.p.mouse.up();
    t.is("what's kept, wider than fits", [await v.run(shown), await v.kept("width")], [was, 900]);
    const { x, y } = await grip(v);
    await v.p.mouse.dblclick(x, y);
    await v.sees("the usual", shown, 356);
    t.is("kept", await v.kept("width"), 356);
  },

  "Its keys: left and right move it 16 px, Home and End go to its limits, Enter sets the usual; it says where it is": async (t) => {
    const v = await t.open("#bullpen/c4");
    await v.focus("#grip");
    const says = () => v.run(() => ["min", "now", "max"].map((k) => +document.getElementById("grip").getAttribute(`aria-value${k}`)));
    for (const [key, width] of [["ArrowRight", 372], ["ArrowLeft", 356], ["ArrowLeft", 340], ["Home", 260], ["ArrowLeft", 260], ["Enter", 356]]) {
      await v.key(key);
      t.is(`after ${key}`, [await v.run(shown), (await says())[1], await v.at()], [width, width, "grip"]);
    }
    await v.key("End");
    const [min, now, max] = await says();
    t.is("its limits", [min, now === max, await v.run(shown) === max, await v.run(() => document.getElementById("main").offsetWidth)], [260, true, true, 420]);
    await v.key("Control+ArrowLeft");
    t.is("with ctrl they aren't its", await v.run(shown), max);
  },

  "A window too small for the width kept shows what fits, and a bigger one has it back; a key at that limit doesn't lose it": async (t) => {
    const v = await t.open("#bullpen/c4", { storage: { width: "600" } });
    t.is("there when it's loaded", await v.run(shown), 600);
    await v.size(900, 700);
    t.is("what fits", await v.run(() => document.getElementById("main").offsetWidth), 420);
    await v.focus("#grip");
    await v.key("ArrowRight", "End");
    t.is("still kept", await v.kept("width"), 600);
    await v.size(1280, 820);
    t.is("back", await v.run(shown), 600);
  },

  "The width kept is there before anything is painted; one that isn't a width is the usual": async (t) => {
    const early = await t.open("#bullpen/c4", { storage: { width: "480" } });
    await early.p.addInitScript(() => new MutationObserver((_, seen) => {
      if (!document.body) return;
      window.early = getComputedStyle(document.documentElement).getPropertyValue("--side-w");
      seen.disconnect();
    }).observe(document, { childList: true, subtree: true }));
    await early.p.reload();
    await early.drawn();
    t.is("as the body begins", await early.run(() => window.early), "480px");
    for (const bad of ['"wide"', "12", "{", "null"]) t.is(`with ${bad} kept`, await (await t.open("#bullpen/c4", { storage: { width: bad } })).run(shown), 356);
  },

  "The list keeps its place while the width changes, and a chat at its end stays there": async (t) => {
    const v = await t.open("#bullpen/c1", { fleet: many() });
    await v.run(() => { document.getElementById("groups").scrollTop = 420 + document.querySelector(".statusrow").offsetHeight + 6; });
    await v.settle();
    const place = () => v.run(() => { const p = listPlace(); return [p.el.dataset.k, p.off]; });
    const [row, off] = await place();
    await v.focus("#grip");
    for (const key of ["Home", "End", "Enter"]) {
      await v.key(key);
      await v.settle();
      const [now, at] = await place();
      t.is(`the first row whole in the list, after ${key} (within a pixel: ${off}, ${at})`, [now, Math.abs(at - off) < 1.5], [row, true]);
      t.is(`the chat's end, after ${key}`, await v.atEnd(), true);
    }
  },

  "With the main part at its least, a ready task's buttons are all to be pressed, whatever its risk, also under its question": async (t) => {
    const f = fleet();
    for (const [i, level] of ["low", "medium", "high"].entries()) f.repos[0].tasks.push(ready(`BP-5${i}`, "Short", level, 5));
    const v = await t.open("#bullpen/BP-50", { fleet: f, storage: { width: "900" } });
    for (const id of ["BP-50", "BP-51", "BP-52", "BP-25"]) {
      await v.go(`#bullpen/${id}`);
      t.is(`${id}: the main part`, await v.run(() => document.getElementById("main").offsetWidth), 420);
      t.is(`${id}: covered`, await v.covered(".head a, .head button, #strip button"), []);
      t.is(`${id}: out of the main part`, await v.sideways(), []);
      await v.key("a");
      t.is(`${id}: covered by its question`, await v.covered("#strip button"), []);
      await v.key("Escape");
    }
  },
};
