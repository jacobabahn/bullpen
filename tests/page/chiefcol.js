// The chief's column on Mission: its width (dragged, its keys, kept, clamped), hidden and shown again (its buttons, ] and ⌘K's row), the asks on the header's button, kept over a reload, under 1,100 px and on a phone.
"use strict";
const { withChief, blocked, iso } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const shown = () => document.getElementById("chief").offsetWidth;
const fleetW = () => document.getElementById("fleet").offsetWidth;
const away = () => [document.documentElement.classList.contains("chief-away"), getComputedStyle(document.getElementById("chief")).visibility];
const showBtn = () => { const b = document.querySelector("#main .show-chief"); return b ? getComputedStyle(b).display !== "none" : null; };
const slid = (v) => v.p.waitForFunction(() => !document.documentElement.classList.contains("chief-sliding"));
const grip = (v) => v.run(() => { const r = document.getElementById("chief-grip").getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + 300 }; });
async function drag(v, by, letGo = true) {
  const { x, y } = await grip(v);
  await v.p.mouse.move(x, y);
  await v.p.mouse.down();
  await v.p.mouse.move(x + by / 2, y);
  await v.p.mouse.move(x + by, y);
  if (letGo) await v.p.mouse.up();
}
const lit = () => ["grip", "chief-grip"].map((id) => getComputedStyle(document.getElementById(id), "::before").backgroundColor !== "rgba(0, 0, 0, 0)");

module.exports = {
  "Dragging its left edge sets its width, from 320 to what leaves the fleet 560, and keeps it": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    t.is("the usual", [await v.run(shown), await v.run(fleetW)], [430, 814]);
    await drag(v, -120);
    await v.sees("120 wider", shown, 550);
    t.is("kept", await v.kept("chief-width"), 550);
    t.is("the sidebar's as it was", [await v.run(() => document.getElementById("side").offsetWidth), await v.kept("width")], [356, null]);
    await drag(v, 600);
    await v.sees("the least", shown, 320);
    await drag(v, -1200);
    await v.sees("the fleet at its least", fleetW, 560);
  },

  "With the sidebar hidden its edge is still there to drag, and a drag lights only the edge dragged": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: { "side-hidden": "true" } });
    t.is("the sidebar's edge away, the chief's there", await v.run(() => ["grip", "chief-grip"].map((id) => getComputedStyle(document.getElementById(id)).display)), ["none", "block"]);
    await drag(v, -100);
    await v.sees("100 wider", shown, 530);
    await v.p.mouse.move(0, 0);
    await v.key("[");
    await drag(v, -40, false);
    t.is("only the chief's edge lit, while it's dragged", await v.run(lit), [false, true]);
    await v.p.mouse.up();
    await v.p.mouse.move(800, 400);
    t.is("and neither after, the mouse away", await v.run(lit), [false, false]);
  },

  "Its edge's keys: left widens it 16 px and right narrows it, Home and End are its limits, Enter the usual; it says where it is": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    await v.focus("#chief-grip");
    const says = () => v.run(() => ["min", "now", "max"].map((k) => +document.getElementById("chief-grip").getAttribute(`aria-value${k}`)));
    t.is("its limits, before a key", await says(), [320, 430, 684]);
    for (const [key, width] of [["ArrowLeft", 446], ["ArrowRight", 430], ["ArrowRight", 414], ["Home", 320], ["End", 684], ["Enter", 430]]) {
      await v.key(key);
      t.is(`after ${key}`, [await v.run(shown), (await says())[1], await v.at()], [width, width, "chief-grip"]);
    }
  },

  "A window too small for the width kept shows what fits, and a bigger one has it back": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: { "chief-width": "600" } });
    t.is("there when it's loaded", await v.run(shown), 600);
    await v.size(1500, 900);
    t.is("what fits", [await v.run(fleetW), await v.kept("chief-width")], [560, 600]);
    await v.size(1600, 900);
    t.is("back", await v.run(shown), 600);
  },

  "Its button hides it and the header's shows it again, the keyboard going from one to the other; the fleet has the width meanwhile": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    t.is("shown, with no button in the header", [await v.run(away), await v.run(showBtn)], [[false, "visible"], false]);
    await v.focus("#hide-chief");
    await v.key("Enter");
    await slid(v);
    t.is("hidden", [await v.run(away), await v.run(fleetW), await v.run(showBtn), await v.kept("chief-hidden")], [[true, "hidden"], 1244, true, true]);
    t.is("the keyboard on the header's button", await v.at(), "show-chief");
    t.is("no edge to drag", await v.run(() => getComputedStyle(document.getElementById("chief-grip")).display), "none");
    await v.key("Enter");
    await slid(v);
    t.is("shown again", [await v.run(away), await v.run(shown), await v.run(showBtn), await v.kept("chief-hidden")], [[false, "visible"], 430, false, false]);
    t.is("the keyboard on its button", await v.at(), "hide-chief");
    await v.click("#hide-chief");
    await slid(v);
    await v.click("#main .show-chief");
    await slid(v);
    t.is("by a click too", await v.run(away), [false, "visible"]);
  },

  "] hides it and shows it again, as ⌘K's row does, found by a search past its first word; c shows it for its box": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    await v.key("]");
    await slid(v);
    t.is("hidden by ]", [await v.run(away), await v.run(showBtn)], [[true, "hidden"], true]);
    t.is("the sidebar's as it was", await v.run(() => document.documentElement.classList.contains("side-away")), false);
    await v.key("]");
    await slid(v);
    t.is("shown by ]", await v.run(away), [false, "visible"]);
    for (const q of ["hide the chief", "hide the", "the chief", "chief", "collapse"]) {
      await v.key("Control+k");
      await v.type(q);
      t.is(`"${q}": ⌘K has its row`, await v.run(() => [...document.querySelectorAll("#pal-list .pal-row .tt")].map((x) => x.textContent).includes("Hide the chief")), true);
      await v.key("Escape");
    }
    await v.key("Control+k");
    await v.type("the");
    t.is(`"the" alone finds neither column`, await v.run(() => [...document.querySelectorAll("#pal-list .pal-row .tt")].some((x) => /the (chief|sidebar)$/.test(x.textContent))), false);
    await v.key("ControlOrMeta+a", "Backspace");
    await v.type("hide the chief");
    t.is("the row highlighted", await v.text("#pal-list .pal-row.hl"), "]Hide the chief");
    await v.key("Enter");
    await slid(v);
    t.is("hidden by ⌘K, which closed", [await v.run(away), await v.top()], [[true, "hidden"], ""]);
    await v.key("Control+k");
    await v.type("show the chief");
    t.is("then its row shows it", await v.text("#pal-list .pal-row.hl"), "]Show the chief");
    await v.key("Escape", "c");
    await slid(v);
    t.is("c shows it, and goes to its box", [await v.run(away), await v.at()], [[false, "visible"], "chief-say"]);
    await v.key("Control+k");
    await v.type("hide the sidebar");
    t.is("the sidebar's row, past its first word too", await v.text("#pal-list .pal-row.hl"), "[Hide the sidebar");
  },

  "The header's button says how many asks wait, amber, as they change; ? lists ]": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 2 }), storage: { "chief-hidden": "true" } });
    const says = () => v.run(() => {
      const b = document.querySelector("#main .show-chief");
      return [b.getAttribute("aria-label"), [...b.querySelectorAll(".chip")].map((c) => `${c.className} ${c.textContent}`)];
    });
    t.is("its count", await says(), ["Show the chief: it asks you 2", ["chip amber 2"]]);
    await v.snapshot(withChief("idle"));
    t.is("none waits", await says(), ["Show the chief", []]);
    await v.key("?");
    t.is("] in the list", await v.run(() => [...document.querySelectorAll("#keylist dt")].some((x) => x.textContent === "]")), true);
  },

  "A press on an inbox row of an ask about no task shows it, where its card is": async (t) => {
    const ask = { id: "A3", made: iso(5), act: "answer", argv: ["--coordinator", "c4", "1"], command: "bullpen answer --coordinator c4 1", repo: "bullpen",
      folder: "/src/bullpen", task: "", coordinator: "c4", status: "", rule: "prompt-runs", why: "", answer: null, void: null };
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 1 }, blocked()), stage: { asks: [ask] }, storage: { "chief-hidden": "true" } });
    await v.click('.askrow[data-m="ib ask A3"] .d');
    await slid(v);
    t.is("shown, with its card", [await v.run(away), await v.run(() => document.querySelector('#chief [data-m="ask A3"]').getClientRects().length > 0)],
      [[false, "visible"], true]);
  },

  "Hidden is kept, from the first paint, and shown again it has the width it had": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: { "chief-width": "520", "chief-hidden": "true" } });
    await v.p.addInitScript(() => new MutationObserver((_, seen) => {
      if (!document.body) return;
      window.early = [document.documentElement.classList.contains("chief-away"), getComputedStyle(document.documentElement).getPropertyValue("--chief-w")];
      seen.disconnect();
    }).observe(document, { childList: true, subtree: true }));
    await v.p.reload();
    await v.drawn();
    t.is("as the body begins", await v.run(() => window.early), [true, "520px"]);
    t.is("hidden", [await v.run(away), await v.run(fleetW)], [[true, "hidden"], 1244]);
    await v.key("]");
    await slid(v);
    t.is("its width", [await v.run(shown), await v.kept("chief-width")], [520, 520]);
  },

  "Where it's a drawer, and off Mission, ] and ⌘K's row aren't there, and the Chief button opens the drawer": async (t) => {
    const v = await t.open("#mission", { fleet: withChief("idle"), storage: { "chief-hidden": "true" } });
    t.is("a drawer: no button to show it, nor to hide it", [await v.run(showBtn), await v.run(() => getComputedStyle(document.getElementById("hide-chief")).display)], [false, "none"]);
    await v.key("]");
    t.is("] keeps it", await v.kept("chief-hidden"), true);
    await v.key("Control+k");
    await v.type("chief");
    t.is("no row", await v.run(() => [...document.querySelectorAll("#pal-list .pal-row .tt")].some((x) => x.textContent.endsWith("the chief"))), false);
    await v.key("Escape");
    await v.click(".chief-btn");
    t.is("the drawer", await v.run(() => getComputedStyle(document.getElementById("chief")).visibility), "visible");
    await v.go("#bullpen/c4");
    await v.key("]");
    t.is("off Mission, ] keeps it", await v.kept("chief-hidden"), true);
  },

  "A phone is as it was: the Chief tab shows it, with no button to hide it, and ] does nothing": async (t) => {
    const v = await t.open("#mission", { size: "phone", fleet: withChief("idle"), storage: { "chief-hidden": "true" } });
    await v.click("#tab-chief");
    t.is("its column, the whole screen", [await v.run(() => getComputedStyle(document.getElementById("chief")).visibility), await v.run(shown)], ["visible", 390]);
    t.is("no button to hide it", await v.run(() => getComputedStyle(document.getElementById("hide-chief")).display), "none");
    await v.key("]");
    t.is("] keeps it", await v.kept("chief-hidden"), true);
  },

  "It slides, but not with reduced motion": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    await v.p.emulateMedia({ reducedMotion: "no-preference" });
    const slides = (on) => v.run((x) => { hideCol(COLS.chief, x); return document.querySelector(".mgrid").getAnimations().map((a) => a.transitionProperty); }, on);
    t.is("a slide, by default", await slides(true), ["grid-template-columns"]);
    await slid(v);
    t.is("and back", await slides(false), ["grid-template-columns"]);
    await slid(v);
    await v.p.emulateMedia({ reducedMotion: "reduce" });
    t.is("none", await slides(true), []);
  },
};
