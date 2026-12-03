// The sidebar hidden and shown again: its buttons, [ and ⌘K's row, what's kept, the header's counts, and a phone.
"use strict";
const { counted } = require("./data.js");

const side = () => { const s = document.getElementById("side"), seen = getComputedStyle(s).visibility; return seen === "hidden" ? seen : [seen, s.offsetWidth]; };
const main = () => document.getElementById("main").offsetWidth;
const showBtn = () => { const b = document.querySelector("#main .show-side"); return b ? getComputedStyle(b).display !== "none" : null; };
const away = () => document.documentElement.classList.contains("side-away");
const slid = (v) => v.p.waitForFunction(() => !document.documentElement.classList.contains("side-sliding"));

module.exports = {
  "The sidebar's button hides it and the header's shows it again, the keyboard going from one to the other; the main part has the width meanwhile": async (t) => {
    const v = await t.open("#bullpen/c4");
    t.is("shown, with no button in the header", [await v.run(side), await v.run(showBtn)], [["visible", 356], false]);
    await v.focus("#hide-side");
    await v.key("Enter");
    await slid(v);
    t.is("hidden", [await v.run(side), await v.run(main), await v.run(showBtn), await v.kept("side-hidden")], ["hidden", 1280, true, true]);
    t.is("the keyboard on the header's button", await v.run(() => document.activeElement.matches("#main .show-side")), true);
    await v.key("Enter");
    await slid(v);
    t.is("shown again", [await v.run(side), await v.run(main), await v.run(showBtn), await v.kept("side-hidden")], [["visible", 356], 924, false, false]);
    t.is("the keyboard on the sidebar's button", await v.at(), "hide-side");
    await v.click("#hide-side");
    await slid(v);
    await v.click("#main .show-side");
    await slid(v);
    t.is("by a click too", [await v.run(side), await v.run(away)], [["visible", 356], false]);
  },

  "[ hides it and shows it again, as ⌘K's row does; Mission's columns take the width": async (t) => {
    const v = await t.open("#mission");
    await v.key("[");
    await slid(v);
    t.is("hidden by [", [await v.run(side), await v.run(main), await v.run(showBtn)], ["hidden", 1280, true]);
    t.is("Mission's columns, across it", await v.run(() => {
      const r = document.querySelector(".mgrid").getBoundingClientRect();
      return [r.left, r.right];
    }), [0, 1280]);
    await v.key("Control+k");
    await v.type("expand");
    t.is("⌘K's row says what it does", await v.text("#pal-list .pal-row.hl"), "[Show the sidebar");
    await v.key("Enter");
    await slid(v);
    t.is("shown by ⌘K, which closed", [await v.run(side), await v.top()], [["visible", 356], ""]);
    await v.key("Control+k");
    t.is("unsearched, it's there too", await v.run(() => [...document.querySelectorAll("#pal-list .pal-row .tt")].map((x) => x.textContent).includes("Hide the sidebar")), true);
    await v.key("Escape", "Control+k");
    for (const [q, side] of [["t", false], ["the", false], ["c", false], ["sidebar", false], ["collapse", true]]) {
      await v.key("ControlOrMeta+a", "Backspace");
      await v.type(q);
      t.is(`"${q}": the row highlighted is the sidebar's`, (await v.text("#pal-list .pal-row.hl")).startsWith("[Hide the sidebar"), side);
    }
    await v.key("Escape", "[", "[");
    await slid(v);
    t.is("[ again", await v.run(away), false);
  },

  "Hidden, the sidebar's letters and t do nothing; the list of keys has [": async (t) => {
    const v = await t.open("#bullpen/c4", { storage: { "side-hidden": "true" } });
    await v.key("j", "t");
    t.is("no highlight, no themes' menu", [await v.at(), await v.top()], ["page", ""]);
    await v.key("?");
    t.is("[ in the list", await v.run(() => [...document.querySelectorAll("#keylist dt")].some((x) => x.textContent === "[")), true);
  },

  "Hidden is kept, from the first paint, and shown again it has the width it had": async (t) => {
    const v = await t.open("#bullpen/c4", { storage: { width: "480", "side-hidden": "true" } });
    await v.p.addInitScript(() => new MutationObserver((_, seen) => {
      if (!document.body) return;
      window.early = document.documentElement.classList.contains("side-away");
      seen.disconnect();
    }).observe(document, { childList: true, subtree: true }));
    await v.p.reload();
    await v.drawn();
    t.is("as the body begins", await v.run(() => window.early), true);
    t.is("hidden", [await v.run(side), await v.run(main)], ["hidden", 1280]);
    await v.key("[");
    await slid(v);
    t.is("its width", [await v.run(side), await v.kept("width")], [["visible", 480], 480]);
  },

  "The header's button says what needs you and what stopped, amber and red, as they change": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: counted(2, 1, 3), storage: { "side-hidden": "true" } });
    const says = () => v.run(() => {
      const b = document.querySelector("#main .show-side");
      return [b.getAttribute("aria-label"), [...b.querySelectorAll(".chip")].map((c) => `${c.className} ${c.textContent}`)];
    });
    t.is("its counts", await says(), ["Show the sidebar: 2 need you, 1 stopped", ["chip amber 2", "chip red 1"]]);
    await v.snapshot(counted(0, 0, 3));
    t.is("nothing waits", await says(), ["Show the sidebar", []]);
    await v.go("#mission");
    await v.snapshot(counted(1, 0, 0));
    t.is("on Mission's header", await says(), ["Show the sidebar: 1 needs you", ["chip amber 1"]]);
  },

  "A phone is as it was: its list is a screen of its own, with no button to hide it, and [ does nothing": async (t) => {
    const v = await t.open("", { size: "phone", storage: { "side-hidden": "true" } });
    const hideBtn = () => getComputedStyle(document.getElementById("hide-side")).display;
    t.is("the list", [await v.run(side), await v.run(hideBtn)], [["visible", 390], "none"]);
    await v.go("#bullpen/c4");
    t.is("a chat: no button in its header", await v.run(showBtn), false);
    await v.key("[");
    t.is("[ keeps it", await v.kept("side-hidden"), true);
    await v.click(".head .back");
    await v.settle();
    t.is("the list again", await v.run(side), ["visible", 390]);
  },

  "With reduced motion it doesn't slide": async (t) => {
    const v = await t.open("#bullpen/c4");
    await v.p.emulateMedia({ reducedMotion: "no-preference" });
    const slides = (on) => v.run((x) => { hideCol(COLS.side, x); return document.getElementById("app").getAnimations().map((a) => a.transitionProperty); }, on);
    t.is("a slide, by default", await slides(true), ["grid-template-columns"]);
    await slid(v);
    t.is("and back", await slides(false), ["grid-template-columns"]);
    await slid(v);
    await v.p.emulateMedia({ reducedMotion: "reduce" });
    t.is("none", await slides(true), []);
  },
};
