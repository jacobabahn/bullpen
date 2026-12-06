// The sidebar and the chief's column on either side of the main part: the order each arrangement draws in, ⌘K's rows that move them, kept over a reload, their edges, keys and buttons on their side, the drawer, and a phone.
"use strict";
const { withChief } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const at = (where) => Object.fromEntries(Object.entries(where).map(([k, v]) => [k, JSON.stringify(v)]));
const order = (ids) => ids.map((id) => [id, document.getElementById(id)]).filter(([, el]) => el && el.getClientRects().length && getComputedStyle(el).visibility !== "hidden")
  .sort((a, b) => a[1].getBoundingClientRect().left - b[1].getBoundingClientRect().left).map(([id]) => id);
const widths = () => ["side", "chief"].map((id) => document.getElementById(id).offsetWidth);
const roots = () => ["side-right", "chief-left"].filter((c) => document.documentElement.classList.contains(c));
const slid = (v) => v.p.waitForFunction(() => !/-sliding/.test(document.documentElement.className));
const rows = () => [...document.querySelectorAll("#pal-list .pal-row .tt")].map((x) => x.textContent);

function facing() {
  const r = (id) => document.getElementById(id).getBoundingClientRect(), root = document.documentElement.classList;
  const on = (grip, x) => r(grip).left <= x && x <= r(grip).right;
  return [on("grip", root.contains("side-right") ? r("side").left : r("side").right), on("chief-grip", root.contains("chief-left") ? r("chief").right : r("chief").left)];
}

async function drag(v, id, by) {
  const { x, y } = await v.run((g) => { const r = document.getElementById(g).getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + 300 }; }, id);
  await v.p.mouse.move(x, y);
  await v.p.mouse.down();
  await v.p.mouse.move(x + by / 2, y);
  await v.p.mouse.move(x + by, y);
  await v.p.mouse.up();
}

module.exports = {
  "Each arrangement draws in its order, each edge facing the main part; the default is the sidebar on the left and the chief on the right": async (t) => {
    for (const [where, want] of [[{}, ["side", "fleet", "chief"]], [{ "side-at": "right" }, ["fleet", "chief", "side"]],
      [{ "chief-at": "left" }, ["side", "chief", "fleet"]], [{ "side-at": "right", "chief-at": "left" }, ["chief", "fleet", "side"]]]) {
      const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: at(where) });
      const name = JSON.stringify(where);
      t.is(`${name}: its order`, await v.run(order, ["side", "fleet", "chief"]), want);
      t.is(`${name}: the widths`, await v.run(widths), [356, 430]);
      t.is(`${name}: the edges`, await v.run(facing), [true, true]);
      t.is(`${name}: no button to show either`, await v.run(() => [...document.querySelectorAll("#main .show-col")].map((b) => getComputedStyle(b).display)), ["none", "none"]);
      await v.go("#bullpen/c4");
      t.is(`${name}: in a chat`, await v.run(order, ["side", "main"]), where["side-at"] ? ["main", "side"] : ["side", "main"]);
    }
  },

  "⌘K's rows move each column to the other side, found when searched; the side is kept, from the first paint": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    t.is("the default", [await v.run(roots), await v.kept("side-at"), await v.kept("chief-at")], [[], null, null]);
    await v.key("Control+k");
    t.is("unsearched, no row moves one", (await v.run(rows)).some((x) => x.startsWith("Move")), false);
    await v.type("move the sidebar");
    t.is("the sidebar's row", await v.text("#pal-list .pal-row.hl"), "Move the sidebar to the right");
    await v.key("Enter");
    t.is("on the right, ⌘K closed", [await v.run(order, ["side", "main"]), await v.kept("side-at"), await v.top()], [["main", "side"], "right", ""]);
    for (const [q, found] of [["move right", false], ["move left", true], ["chief left", true], ["sidebar", false], ["chief", true], ["move", true], ["the", false]]) {
      await v.key("Control+k");
      await v.type(q);
      t.is(`"${q}" finds the chief's row`, (await v.run(rows)).includes("Move the chief to the left"), found);
      await v.key("Escape");
    }
    await v.key("Control+k");
    await v.type("chief left");
    await v.key("Enter");
    t.is("the chief on the left", [await v.run(order, ["side", "main"]), await v.run(order, ["fleet", "chief"]), await v.kept("chief-at")], [["main", "side"], ["chief", "fleet"], "left"]);
    await v.p.addInitScript(() => new MutationObserver((_, seen) => {
      if (!document.body) return;
      window.early = ["side-right", "chief-left"].filter((c) => document.documentElement.classList.contains(c));
      seen.disconnect();
    }).observe(document, { childList: true, subtree: true }));
    await v.p.reload();
    await v.drawn();
    t.is("as the body begins", await v.run(() => window.early), ["side-right", "chief-left"]);
    t.is("after a reload", await v.run(order, ["side", "fleet", "chief"]), ["chief", "fleet", "side"]);
    await v.key("Control+k");
    await v.type("move the sidebar");
    t.is("and back", await v.text("#pal-list .pal-row.hl"), "Move the sidebar to the left");
    await v.key("Enter");
    t.is("on the left again", [await v.run(order, ["side", "fleet", "chief"]), await v.kept("side-at")], [["side", "chief", "fleet"], "left"]);
  },

  "Moved, each edge is dragged and keyed toward its main part, and the width is kept": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: at({ "side-at": "right", "chief-at": "left" }) });
    await drag(v, "grip", -100);
    await v.sees("the sidebar 100 wider, dragged left", widths, [456, 430]);
    await drag(v, "chief-grip", 60);
    await v.sees("the chief 60 wider, dragged right", widths, [456, 490]);
    t.is("kept", [await v.kept("width"), await v.kept("chief-width")], [456, 490]);
    await v.focus("#grip");
    await v.key("ArrowLeft");
    t.is("the sidebar's ← widens it", await v.run(widths), [472, 490]);
    await v.key("ArrowRight", "ArrowRight");
    t.is("and → narrows it", await v.run(widths), [440, 490]);
    await v.focus("#chief-grip");
    await v.key("ArrowRight");
    t.is("the chief's → widens it", await v.run(widths), [440, 506]);
    await v.key("ArrowLeft", "ArrowLeft");
    t.is("and ← narrows it", await v.run(widths), [440, 474]);
    t.is("the edges still face it", await v.run(facing), [true, true]);
  },

  "Moved, each hides and shows on its side: its button where the column is, the header's at the main part's edge it went from, and kept": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: at({ "side-at": "right", "chief-at": "left" }) });
    const firsts = () => [document.querySelector(".side-top").firstElementChild, document.querySelector(".chief-h").firstElementChild]
      .map((el) => [...el.parentElement.children].filter((x) => x.getClientRects().length).sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left)[0].id);
    t.is("the hide buttons, at their headers' left", await v.run(firsts), ["hide-side", "hide-chief"]);
    t.is("their icons turned round", await v.run(() => ["hide-side", "hide-chief"].map((id) => getComputedStyle(document.querySelector(`#${id} svg`)).transform)),
      ["matrix(-1, 0, 0, 1, 0, 0)", "matrix(-1, 0, 0, 1, 0, 0)"]);
    await v.key("[");
    await slid(v);
    await v.key("]");
    await slid(v);
    t.is("both hidden, the fleet across the page", [await v.run(roots), await v.run(() => document.getElementById("fleet").offsetWidth), await v.kept("side-hidden"), await v.kept("chief-hidden")],
      [["side-right", "chief-left"], 1600, true, true]);
    const ends = () => {
      const all = [...document.querySelectorAll(".mission-h > *")].filter((x) => x.getClientRects().length).sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left);
      return [all[0].dataset.m, all.at(-1).dataset.m];
    };
    t.is("the header's buttons: the chief's first, the sidebar's last", await v.run(ends), ["show-chief", "show-side"]);
    await v.click("#main .show-side");
    await slid(v);
    await v.click("#main .show-chief");
    await slid(v);
    t.is("shown again, on their sides", [await v.run(order, ["side", "fleet", "chief"]), await v.run(widths)], [["chief", "fleet", "side"], [356, 430]]);
  },

  "Hidden on the right, the sidebar leaves nothing past the window: the page doesn't scroll sideways, in a chat or on Mission": async (t) => {
    const wide = () => [document.scrollingElement.scrollWidth, innerWidth, document.scrollingElement.scrollLeft, document.getElementById("main").getBoundingClientRect().left];
    const v = await t.open("#bullpen/c4", { size: WIDE, fleet: withChief("idle"), storage: at({ "side-at": "right", "side-hidden": true }) });
    t.is("a chat", await v.run(wide), [1600, 1600, 0, 0]);
    await v.go("#mission");
    t.is("Mission", await v.run(wide), [1600, 1600, 0, 0]);
    await v.go("#bullpen/c4");
    t.is("a chat again", await v.run(wide), [1600, 1600, 0, 0]);
  },

  "Both on one side, the sidebar is the outer one, and its header button too": async (t) => {
    for (const [where, want, ends] of [[{ "chief-at": "left" }, ["side", "chief", "fleet"], ["show-side", "show-chief"]],
      [{ "side-at": "right" }, ["fleet", "chief", "side"], ["show-chief", "show-side"]]]) {
      const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: at(where) });
      t.is(`${JSON.stringify(where)}: the order`, await v.run(order, ["side", "fleet", "chief"]), want);
      await v.key("[");
      await slid(v);
      await v.key("]");
      await slid(v);
      const buttons = await v.run(() => [...document.querySelectorAll(".mission-h .show-col")].sort((a, b) => a.getBoundingClientRect().left - b.getBoundingClientRect().left).map((b) => b.dataset.m));
      t.is(`${JSON.stringify(where)}: the header's buttons`, buttons, ends);
    }
  },

  "Under 1,100 px the chief's drawer comes from its side, and ⌘K has no row to move it; off Mission neither": async (t) => {
    const v = await t.open("#mission", { fleet: withChief("idle"), storage: at({ "chief-at": "left" }) });
    await v.click(".chief-btn");
    t.is("from the left", await v.run(() => document.getElementById("chief").getBoundingClientRect().left - document.getElementById("main").getBoundingClientRect().left), 0);
    await v.key("Escape", "Control+k");
    await v.type("move");
    t.is("only the sidebar's row", (await v.run(rows)).filter((x) => x.startsWith("Move")), ["Move the sidebar to the right"]);
    await v.key("Escape");
    await v.go("#bullpen/c4");
    await v.key("Control+k");
    await v.type("move");
    t.is("off Mission too", (await v.run(rows)).filter((x) => x.startsWith("Move")), ["Move the sidebar to the right"]);
  },

  "A phone is as it was, whatever side is kept: the list is a screen of its own, the chief a tab, and ⌘K moves neither": async (t) => {
    const v = await t.open("", { size: "phone", fleet: withChief("idle"), storage: at({ "side-at": "right", "chief-at": "left" }) });
    t.is("the list, the whole screen", await v.run(() => { const r = document.getElementById("side").getBoundingClientRect(); return [r.left, r.width]; }), [0, 390]);
    t.is("its top as it was", await v.run(() => getComputedStyle(document.getElementById("hide-side")).display), "none");
    await v.go("#mission");
    await v.click("#tab-chief");
    t.is("the chief's tab, the whole screen", await v.run(() => { const r = document.getElementById("chief").getBoundingClientRect(); return [r.left, r.width]; }), [0, 390]);
    await v.key("Control+k");
    await v.type("move");
    t.is("no row", (await v.run(rows)).some((x) => x.startsWith("Move")), false);
  },
};
