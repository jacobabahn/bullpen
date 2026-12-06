// Scroll bars where the system draws classic ones: a thumb only while its box scrolls by hand or the pointer is on its bar, nothing shifting.
"use strict";
const { withChief } = require("./data.js");

const CLASSIC = { bars: "classic" };
const BOXES = ["#groups", "#scroll", "#say"];

const LOOK = (selector) => {
  const e = document.querySelector(selector), s = getComputedStyle(e);
  return { thumb: s.scrollbarColor === "auto" ? "auto" : s.scrollbarColor.startsWith("rgba(0, 0, 0, 0) ") ? "clear" : "shown", width: e.clientWidth, bar: e.offsetWidth - e.clientWidth,
    scrolling: e.hasAttribute("data-scrolling"), onBar: e.hasAttribute("data-on-bar") };
};
const LOOK_THUMB = (selector) => {
  const c = getComputedStyle(document.querySelector(selector)).scrollbarColor;
  return c === "auto" ? "auto" : c.startsWith("rgba(0, 0, 0, 0) ") ? "clear" : "shown";
};
const thumbs = (v, selectors) => Promise.all(selectors.map((s) => v.run(LOOK, s).then((l) => `${s} ${l.thumb}`)));
const allClear = (selectors) => selectors.map((s) => `${s} clear`);

const barOf = (v, selector) => v.run((s) => {
  const e = document.querySelector(s), r = e.getBoundingClientRect();
  return { x: r.left + e.clientLeft + e.clientWidth + (r.right - r.left - e.clientLeft - e.clientWidth) / 2, y: r.top + r.height / 2 };
}, selector);
const middleOf = (v, selector) => v.run((s) => {
  const r = document.querySelector(s).getBoundingClientRect();
  return { x: r.left + r.width / 3, y: r.top + r.height / 2 };
}, selector);

module.exports = {
  "With classic scroll bars a box's thumb is clear at rest, and its bar keeps its room: the sidebar, a chat, the message box past its most, Mission and the chief's chat": async (t) => {
    const v = await t.open("#bullpen/c4", CLASSIC);
    await v.p.fill("#say", "A line\n".repeat(20));
    t.is("the page knows its bars are classic", await v.run(() => [document.documentElement.classList.contains("classic-bars"), getComputedStyle(document.documentElement).getPropertyValue("--bar")]), [true, "15px"]);
    t.is("each box's thumb", await thumbs(v, BOXES), allClear(BOXES));
    t.is("the chat's bar has its room", (await v.run(LOOK, "#scroll")).bar, 15);
    const m = await t.open("#mission", { ...CLASSIC, size: { width: 1600, height: 900 }, fleet: withChief("idle"), storage: { mode: JSON.stringify("chief") } });
    t.is("Mission's", await thumbs(m, ["#fleet", "#chief-scroll"]), allClear(["#fleet", "#chief-scroll"]));
  },

  "A wheel over a box shows its thumb, and only its, without moving anything; it's clear again a second after it stops": async (t) => {
    const v = await t.open("#bullpen/c4", CLASSIC);
    const before = await v.run(LOOK, "#scroll"), at = await middleOf(v, "#scroll");
    await v.p.mouse.move(at.x, at.y);
    await v.p.mouse.wheel(0, -200);
    await v.sees("the chat is marked scrolling", (s) => document.querySelector(s).hasAttribute("data-scrolling"), true, "#scroll");
    t.is("the thumbs", await thumbs(v, BOXES), ["#groups clear", "#scroll shown", "#say clear"]);
    t.is("the chat's width", (await v.run(LOOK, "#scroll")).width, before.width);
    const shown = Date.now();
    await v.sees("the chat's thumb, a while after", LOOK_THUMB, "clear", "#scroll");
    t.is("it was shown for about a second", Date.now() - shown >= 900, true);
    t.is("the chat's width after", (await v.run(LOOK, "#scroll")).width, before.width);
    await v.p.fill("#say", "A line\n".repeat(20));
    const box = await middleOf(v, "#say");
    await v.p.mouse.move(box.x, box.y);
    await v.p.mouse.wheel(0, -40);
    await v.sees("the message box past its most, by a wheel", (s) => document.querySelector(s).hasAttribute("data-scrolling"), true, "#say");
    t.is("the thumbs then", await thumbs(v, BOXES), ["#groups clear", "#scroll clear", "#say shown"]);
  },

  "Keys that scroll the chat show its thumb": async (t) => {
    const v = await t.open("#bullpen/c4", CLASSIC);
    const bar = await barOf(v, "#scroll");
    await v.p.mouse.click(bar.x - 30, bar.y);
    await v.sees("the chat is at rest", (s) => document.querySelector(s).hasAttribute("data-scrolling"), false, "#scroll");
    await v.key("PageUp");
    await v.sees("the chat is marked scrolling", (s) => document.querySelector(s).hasAttribute("data-scrolling"), true, "#scroll");
  },

  "A scroll the page makes itself, not the person, shows no thumb": async (t) => {
    const v = await t.open("#bullpen/c4", CLASSIC);
    t.is("the chat moved", await v.run(() => { const s = document.getElementById("scroll"), was = s.scrollTop; s.scrollTop = 0; return was > 0; }), true);
    await v.settle();
    t.is("the chat", (await v.run(LOOK, "#scroll")).thumb, "clear");
  },

  "Typing in the message box while the chat follows what comes, or a click on a row that opens a chat, shows the chat no thumb": async (t) => {
    const v = await t.open("#bullpen/BP-34", CLASSIC);
    await v.focus("#say");
    await v.type("x");
    const was = await v.run(() => document.getElementById("scroll").scrollTop);
    await v.send("chat", { items: [{ id: "m1", kind: "said", html: "<p>More of it, on a line.</p>".repeat(8) }] });
    await v.sees("the chat followed", (w) => document.getElementById("scroll").scrollTop > w, true, was);
    await v.settle();
    t.is("the chat, followed while typing", await v.run(LOOK, "#scroll").then((l) => [l.thumb, l.scrolling]), ["clear", false]);
    await v.row("BP-28");
    await v.go("#bullpen/BP-28");
    await v.sees("the chat opened at its end", () => document.getElementById("scroll").scrollTop > 0, true);
    await v.settle();
    t.is("the chat, opened from a row", await v.run(LOOK, "#scroll").then((l) => [l.thumb, l.scrolling]), ["clear", false]);
  },

  "The pointer on a box's bar shows its thumb, a drag on it scrolls, and off the bar it's clear again": async (t) => {
    const v = await t.open("#bullpen/c4", CLASSIC);
    const bar = await barOf(v, "#scroll");
    await v.p.mouse.move(bar.x, bar.y);
    const on = await v.run(LOOK, "#scroll");
    t.is("on the chat's bar", [on.thumb, on.onBar, on.scrolling], ["shown", true, false]);
    t.is("the sidebar's and the message box's", await thumbs(v, ["#groups", "#say"]), allClear(["#groups", "#say"]));
    const from = await v.run(() => document.getElementById("scroll").scrollTop);
    const top = await v.run(() => { const r = document.getElementById("scroll").getBoundingClientRect(); return r.top; });
    await v.p.mouse.move(bar.x, top + 8);
    await v.p.mouse.down();
    await v.p.mouse.move(bar.x, top + 60, { steps: 4 });
    await v.p.mouse.up();
    t.is("the drag scrolled it", (await v.run(() => document.getElementById("scroll").scrollTop)) !== from, true);
    const inside = await middleOf(v, "#scroll");
    await v.p.mouse.move(inside.x, inside.y);
    t.is("off the bar", (await v.run(LOOK, "#scroll")).onBar, false);
    await v.sees("the chat's thumb, off its bar", LOOK_THUMB, "clear", "#scroll");
  },

  "The thumb fades out, unless motion is reduced, and comes at once": async (t) => {
    const fades = (s) => { const c = getComputedStyle(document.querySelector(s)); return [c.transitionProperty, c.transitionDuration]; };
    const still = await t.open("#bullpen/c4", CLASSIC);
    t.is("reduced", (await still.run(fades, "#scroll"))[1], "0s");
    const v = await t.open("#bullpen/c4", { ...CLASSIC, motion: "no-preference" });
    t.is("at rest", await v.run(fades, "#scroll"), ["scrollbar-color", "0.3s"]);
    await v.run(() => document.getElementById("scroll").setAttribute("data-scrolling", ""));
    t.is("shown", await v.run(fades, "#scroll"), ["scrollbar-color", "0s"]);
  },

  "Without classic bars (overlay ones, or a phone's) the page leaves them as they are": async (t) => {
    for (const [where, o] of [["overlay bars", {}], ["a phone", { ...CLASSIC, size: "phone" }]]) {
      const v = await t.open("#bullpen/c4", o);
      t.is(`${where}: the page's root`, await v.run(() => document.documentElement.classList.contains("classic-bars")), false);
      t.is(`${where}: the chat's thumb`, (await v.run(LOOK, "#scroll")).thumb, "auto");
    }
  },
};
