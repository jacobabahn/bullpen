// A chat at its end stays there while its message box is typed in, grows and shrinks: the chief's, in its column and its drawer, and a task's beside it; one scrolled up stays where it was.
"use strict";
const { withChief, CHAT } = require("./data.js");

const WIDE = { width: 1600, height: 900 }, LAPTOP = { width: 1440, height: 850 }; // the chief a column; a drawer
const BARS = ["classic", "none"];
const END = (pre) => {
  const s = document.getElementById(`${pre}scroll`);
  return s.scrollHeight > s.clientHeight && s.scrollHeight - s.scrollTop - s.clientHeight < 2;
};
const TOP = (pre) => Math.round(document.getElementById(`${pre}scroll`).scrollTop);
const open = (t, hash, size, bars) => t.open(hash, { size, bars, fleet: withChief("working"), stage: { chiefChat: CHAT } });

/** Type letters, two line breaks that grow the box, and delete back to empty; `seen` after each. */
async function typeInto(v, pre, seen) {
  await v.focus(`#${pre}say`);
  await seen("before a key");
  await v.type("Keep the chat");
  await seen("letters");
  await v.key("Shift+Enter", "Shift+Enter");
  await v.type("at its end");
  await seen("two more lines");
  for (let i = 0; i < 12; i++) await v.key("Backspace");
  await seen("deleted back to its first line");
  await v.key("ControlOrMeta+a", "Backspace");
  await seen("empty");
}

const atEnd = (t, v, pre, where) => async (step) => {
  await v.settle();
  t.is(`${where}: ${step}, the box ${await v.run((p) => document.getElementById(`${p}say`).offsetHeight, pre)} px: at its end`, await v.run(END, pre), true);
};

module.exports = {
  "Typing in the chief's column keeps its chat at its end, on Mission and beside a task's chat": async (t) => {
    for (const bars of BARS) {
      for (const hash of ["#mission", "#bullpen/BP-26"]) {
        const v = await open(t, hash, WIDE, bars);
        await typeInto(v, "chief-", atEnd(t, v, "chief-", `${bars} bars, ${hash}`));
      }
    }
  },

  "The chief's drawer opens with its chat at its end, and typing keeps it there; opened again, it's there again": async (t) => {
    for (const bars of BARS) {
      const v = await open(t, "#mission", LAPTOP, bars);
      t.is(`${bars} bars: a drawer`, await v.run(() => asDrawer()), true);
      await v.click(".chief-btn");
      await typeInto(v, "chief-", atEnd(t, v, "chief-", `${bars} bars, by its button`));
      await v.click(".chief-shut");
      await v.sees(`${bars} bars: shut`, () => chief.drawer, false);
      await v.key("c");
      await typeInto(v, "chief-", atEnd(t, v, "chief-", `${bars} bars, by c`));
    }
  },

  "Typing in a task's box beside the chief keeps its chat at its end": async (t) => {
    for (const bars of BARS) {
      const v = await open(t, "#bullpen/BP-26", WIDE, bars);
      await typeInto(v, "", atEnd(t, v, "", `${bars} bars`));
      t.is(`${bars} bars: the chief's, at its end too`, await v.run(END, "chief-"), true);
    }
  },

  "A chat scrolled up stays where it was as its box grows and shrinks": async (t) => {
    for (const bars of BARS) {
      for (const [hash, pre, size] of [["#mission", "chief-", WIDE], ["#mission", "chief-", LAPTOP], ["#bullpen/BP-26", "", WIDE], ["#bullpen/BP-26", "chief-", WIDE]]) {
        const v = await open(t, hash, size, bars);
        if (size === LAPTOP) await v.click(".chief-btn");
        await v.run((p) => { document.getElementById(`${p}scroll`).scrollTop = 40; }, pre);
        await typeInto(v, pre, async (step) => {
          await v.settle();
          t.is(`${bars} bars, ${hash} ${pre || "the task's"}${size === LAPTOP ? " drawer" : ""}: ${step}: where it was`, await v.run(TOP, pre), 40);
        });
      }
    }
  },
};
