// A coordinator's Handoff, from its chat and where a usage limit holds it (docs/web.md).
"use strict";
const { fleet, iso, panels } = require("./data.js");

const SLOW = { answer: { ok: true, running: true, act: "2.1" } };
const HO = { agent: "claude", other: "agy", back: null, last: null, limit: null };
const FABLE = { scope: "fable", name: "Fable's limit", resets: iso(-60), text: "You've hit your Fable limit" };
const handing = (more = {}) => {
  const f = fleet();
  f.repos[0].coordinators[0].handoff = { ...HO, ...more };
  f.repos[2].coordinators[0].handoff = { ...HO };
  return f;
};
const texts = (s) => [...document.querySelectorAll(s)].map((e) => e.textContent);
const pressed = () => [...document.querySelectorAll("#strip [data-ho-flag]")].map((b) => `${b.dataset.hoFlag} ${b.getAttribute("aria-pressed")}`);

module.exports = {
  "A coordinator can switch to Codex and return to its saved thread": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: handing(), stage: SLOW });
    await v.click("#more");
    await v.click("#menu [data-act=handoff]");
    await v.click('#strip [data-ho="codex"]');
    await v.sees("to Codex", () => stage.posts, ['bullpen/c4/handoff {"agent":"codex","fresh":false,"cold":false}']);
    const w = await t.open("#bullpen/c4", { fleet: handing({ back: "codex" }), stage: SLOW });
    await w.click("#more");
    await w.click("#menu [data-act=handoff]");
    t.is("previous agent", await w.text('#strip [data-ho="back"]'), "Back to Codex");
  },

  "A coordinator's ⋯ has Hand off…, which opens the choice in the strip; to the other agent, or anew with its own, each posts once": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: handing(), stage: SLOW });
    t.is("no strip till it's asked", await v.count("#strip .strip"), 0);
    await v.click("#more");
    t.is("the menu", await v.run(texts, "#menu [role=menuitem]"), ["Open in Rex", "Hand off…"]);
    await v.click("#menu [data-act=handoff]");
    await v.sees("the choice", () => [...document.querySelectorAll("#strip .strip-words > *, #strip button")].map((e) => e.textContent),
      ["Hand c4 off", "Claude Code now", "New conversation", "Cold", "Cancel", "Claude Code, anew", "To Codex", "To Antigravity"]);
    t.is("the menu closed, the keyboard on To", [await v.run(() => document.getElementById("menu").hidden), await v.run(() => document.activeElement.dataset.ho)],
      [true, "agy"]);
    t.is("both switches off", await v.run(pressed), ["fresh false", "cold false"]);
    await v.click("#strip [data-ho-cancel]");
    await v.sees("Cancel: gone, nothing sent", () => [document.querySelectorAll("#strip .strip").length, stage.posts], [0, []]);

    await v.click("#more");
    await v.click("#menu [data-act=handoff]");
    await v.click('#strip [data-ho="agy"]');
    await v.sees("to the other agent", () => stage.posts, ['bullpen/c4/handoff {"agent":"agy","fresh":false,"cold":false}']);
    await v.sees("it says it's handing off", () => document.querySelector("#strip .said").textContent, "Handing off…");
    await v.send("done", { act: "2.1", repo: "bullpen", task: "c4", action: "handoff", ok: true, said: "c4: handed off", error: "", force: false });
    await v.sees("and what it said, when it's done", () => [document.getElementById("toast").textContent, document.querySelectorAll("#strip .strip").length],
      ["c4: handed off", 0]);

    const w = await t.open("#bullpen/c4", { fleet: handing(), stage: SLOW });
    await w.click("#more");
    await w.click("#menu [data-act=handoff]");
    await w.click('#strip [data-ho-flag="cold"]');
    await w.sees("Cold switched on", pressed, ["fresh false", "cold true"]);
    await w.click('#strip [data-ho="claude"]');
    await w.sees("anew with its own agent: always fresh", () => stage.posts, ['bullpen/c4/handoff {"agent":"claude","fresh":true,"cold":true}']);
  },

  "Back to the agent the last handoff came from, with New conversation and Cold; a gone coordinator, or a task, has no Hand off": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: handing({ agent: "agy", other: "claude", back: "claude", last: { from: "claude", to: "agy" } }), stage: SLOW });
    await v.click("#more");
    await v.click("#menu [data-act=handoff]");
    await v.sees("Back", () => [...document.querySelectorAll("#strip [data-ho]")].map((b) => b.textContent), ["Antigravity, anew", "To Codex", "Back to Claude Code"]);
    await v.click('#strip [data-ho-flag="fresh"]');
    await v.click('#strip [data-ho-flag="cold"]');
    await v.click('#strip [data-ho="back"]');
    await v.sees("posts back", () => stage.posts, ['bullpen/c4/handoff {"agent":"back","fresh":true,"cold":true}']);

    const gone = await t.open("#lanternroom/c1", { fleet: handing() });
    t.is("a gone coordinator's", await gone.count("#menu [data-act=handoff]"), 0);
    const task = await t.open("#bullpen/BP-34", { fleet: handing() });
    t.is("a task's", await task.count("#menu [data-act=handoff]"), 0);
  },

  "A coordinator a limit holds: its strip says so, Cold on; Mission's card says it in amber with a cold handoff, asked first in its line": async (t) => {
    const f = handing({ limit: FABLE });
    const v = await t.open("#bullpen/c4", { fleet: f, stage: SLOW });
    await v.sees("its strip, by itself", () => document.querySelector("#strip .strip").className, "strip handoff limited");
    t.is("what it says", (await v.text("#strip .strip-words")).replace(/resets .*?Claude/, "resets …Claude"), "At Fable's limit, resets …Claude Code now: a handoff goes on without it");
    t.is("Cold on, no Cancel", [await v.run(pressed), await v.count("#strip [data-ho-cancel]")], [["fresh false", "cold true"], 0]);
    await v.click('#strip [data-ho="agy"]');
    await v.sees("a cold handoff", () => stage.posts, ['bullpen/c4/handoff {"agent":"agy","fresh":false,"cold":true}']);

    const m = await t.open("#mission", { fleet: f, stage: SLOW });
    const co = '.co[data-m="co c4"]';
    t.is("its card's line", [await m.run((s) => document.querySelector(s).className, co), /^At Fable's limit, resets .* \(Claude Code\)$/.test(await m.text(`${co} .w`))],
      ["co working limited", true]);
    t.is("in amber, as a blocked one", await m.run((s) => getComputedStyle(document.querySelector(s)).color, `${co} .w`),
      await m.run(() => getComputedStyle(document.querySelector(".fleet .co.gone .w")).color));
    t.is("its button", await m.text(`${co} [data-ho-quick]`), "Hand off to Antigravity");
    await m.click(`${co} [data-ho-quick]`);
    await m.sees("asked first", () => [...document.querySelectorAll('.co[data-m="co c4"] .ho-quick > *')].map((e) => e.textContent),
      ["Hand c4 off to Antigravity, cold?", "Hand off", "Cancel"]);
    await m.click(`${co} [data-ho-quick=cancel]`);
    await m.sees("Cancel", () => document.querySelector('.co[data-m="co c4"] [data-ho-quick]').textContent, "Hand off to Antigravity");
    await m.click(`${co} [data-ho-quick]`);
    await m.click(`${co} [data-ho-quick=yes]`);
    await m.sees("yes: a cold handoff to the other agent", () => stage.posts, ['bullpen/c4/handoff {"agent":"agy","cold":true}']);
    await m.sees("and it's handing off", () => document.querySelector('.co[data-m="co c4"] .ho-quick').textContent, "Handing off…");
    f.repos[0].coordinators[0].handoff = { ...HO, agent: "agy", other: "claude", back: "claude" };
    await m.snapshot(f);
    await m.send("done", { act: "2.1", repo: "bullpen", task: "c4", action: "handoff", ok: true, said: "c4: handed off", error: "", force: false });
    await m.sees("handed off, the line is as it was", () => [document.querySelector('.co[data-m="co c4"]').className, document.querySelectorAll('.co[data-m="co c4"] button').length],
      ["co working", 0]);
  },

  "With another coordinator of its repository running, bullpen handoff refuses: the strip, the card and the panel say why, with nothing to press": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: handing({ others: ["c5"] }), stage: SLOW });
    await v.click("#more");
    await v.click("#menu [data-act=handoff]");
    await v.sees("the strip says why", () => document.querySelector('#strip [data-m="ho others"]').textContent,
      "c5 runs too: a handoff swaps bullpen's only running coordinator");
    t.is("with only Cancel, which has the keyboard", [await v.count("#strip [data-ho], #strip [data-ho-flag]"), await v.run(() => "hoCancel" in document.activeElement.dataset)],
      [0, true]);

    const f = handing({ others: ["c5", "c6"], limit: FABLE });
    const m = await t.open("#mission", { fleet: f, stage: SLOW });
    await m.send("mission", { limit: { ...panels().limit, limited: true, limits: [{ scope: "fable", name: "Fable's limit", at: iso(10), resets: null, text: "" }] } });
    await m.sees("its card", () => [document.querySelector('.co[data-m="co c4"] .ho-quick').textContent,
      document.querySelector('.co[data-m="co c4"] .ho-quick .said').title], ["c5, c6 run too: no handoff", "c5, c6 run too: a handoff swaps bullpen's only running coordinator"]);
    await m.sees("and the panel", () => document.querySelector('[data-m="held bullpen/c4"] .ho-quick').textContent, "c5, c6 run too: no handoff");
    t.is("nothing to press", await m.count("[data-ho-quick]"), 0);
    t.is("nothing sent", await m.run(() => stage.posts), []);
  },

  "The Usage limit panel: a coordinator a limit holds has a line under it, or by itself when it's only its pane that says so, with a cold handoff": async (t) => {
    const f = handing({ limit: FABLE });
    const v = await t.open("#mission", { fleet: f, stage: SLOW });
    const at = iso(10), resets = iso(-60);
    await v.send("mission", { limit: { ...panels().limit, limited: true, limits: [{ scope: "global", name: "the usage limit", at, resets, text: "" },
      { scope: "fable", name: "Fable's limit", at, resets: null, text: "" }] } });
    const lines = () => [...document.querySelectorAll('.panel[data-m="panel limit"] .lim')].map((e) => e.dataset.m);
    await v.sees("under its limit", lines, ["limit global", "limit fable", "held bullpen/c4"]);
    t.is("its words", await v.text('[data-m="held bullpen/c4"] .tt'), "c4 in bullpen (Claude Code) is held by Fable's limit.");
    await v.click('[data-m="held bullpen/c4"] [data-ho-quick]');
    await v.sees("asked first", () => document.querySelector('[data-m="held bullpen/c4"] .q').textContent, "Hand c4 off to Antigravity, cold?");
    t.is("there, not on its card", await v.count('.co[data-m="co c4"] .q'), 0);
    await v.click('[data-m="held bullpen/c4"] [data-ho-quick=yes]');
    await v.sees("a cold handoff", () => stage.posts, ['bullpen/c4/handoff {"agent":"agy","cold":true}']);

    const g = handing({ limit: { scope: "global", name: "the usage limit", text: "You've hit your limit · resets 3pm", screen: true } });
    const w = await t.open("#mission", { fleet: g });
    await w.send("mission", { limit: panels().limit });
    await w.sees("its pane says so: at the limit, with no limit in force", () => [...document.querySelectorAll('.panel[data-m="panel limit"] .big, .panel[data-m="panel limit"] .lim .tt')].map((e) => e.textContent),
      ["At the limit", "c4 in bullpen (Claude Code) stopped at the usage limit: its pane says so."]);
    t.is("its card", await w.text('.co[data-m="co c4"] .w'), "At the usage limit: its pane says so (Claude Code)");
  },
};
