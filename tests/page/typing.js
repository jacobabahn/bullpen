// A chat at its end stays there while its message box is typed in, grows and shrinks, and as a message is sent and its reply comes: the chief's, in its column and its drawer, and a task's beside it; one scrolled up stays where it was.
"use strict";
const { withChief, iso, CHAT } = require("./data.js");

const COLUMN = { width: 1600, height: 900 }, DRAWER = { width: 1440, height: 850 };
const BARS = ["classic", "none"];
const END = (pre) => {
  const s = document.getElementById(`${pre}scroll`);
  return s.scrollHeight > s.clientHeight && s.scrollHeight - s.scrollTop - s.clientHeight < 2;
};
const TOP = (pre) => Math.round(document.getElementById(`${pre}scroll`).scrollTop);
const open = (t, hash, size, bars, chiefChat = CHAT) => t.open(hash, { size, bars, fleet: withChief("working"), stage: { chiefChat } });
const SAYS = Array.from({ length: 12 }, (_, i) => `Line ${i + 1} of what c1 says, long enough to wrap.`).join(" ");
const toChief = (i) => ({ id: `q${i}`, kind: "news", at: iso(30 - i), text: `news from 1 repository since 7:00 PM:\norchard: c1 sent the chief: ${SAYS}` });
const QUOTED = [...CHAT.slice(0, -1), ...[1, 2, 3, 4].map(toChief), CHAT.at(-1)];
const PLACES = [["#mission", COLUMN, "its column on Mission"], ["#bullpen/BP-26", COLUMN, "its column beside a task"], ["#mission", DRAWER, "its drawer"]];

async function send(v) {
  await v.focus("#chief-say");
  await v.type("What's waiting?");
  await v.key("Enter");
  await v.sees("sent", () => stage.posts.length, 1);
}
async function hear(v, seen) {
  await v.send("chat", { items: [{ id: "y1", kind: "you", at: iso(0), text: "What's waiting?" }] }, "watch=chief");
  await seen("its item came");
  await v.send("working", { doing: "thinking", ms: 1000 }, "watch=chief");
  await seen("it works");
  await v.send("chat", { items: [{ id: "r1", kind: "said", at: iso(0), html: "<p>A reply, on a line of its own.</p>".repeat(6) }] }, "watch=chief");
  await seen("its reply came");
  await v.send("working", false, "watch=chief");
  await seen("its turn ended");
}

async function typeGrowAndEmpty(v, pre, seen) {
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
        const v = await open(t, hash, COLUMN, bars);
        await typeGrowAndEmpty(v, "chief-", atEnd(t, v, "chief-", `${bars} bars, ${hash}`));
      }
    }
  },

  "The chief's drawer opens with its chat at its end, and typing keeps it there; opened again, it's there again": async (t) => {
    for (const bars of BARS) {
      const v = await open(t, "#mission", DRAWER, bars);
      t.is(`${bars} bars: a drawer`, await v.run(() => asDrawer()), true);
      await v.click(".chief-btn");
      await typeGrowAndEmpty(v, "chief-", atEnd(t, v, "chief-", `${bars} bars, by its button`));
      await v.click(".chief-shut");
      await v.sees(`${bars} bars: shut`, () => chief.drawer, false);
      await v.key("c");
      await typeGrowAndEmpty(v, "chief-", atEnd(t, v, "chief-", `${bars} bars, by c`));
    }
  },

  "Typing in a task's box beside the chief keeps its chat at its end": async (t) => {
    for (const bars of BARS) {
      const v = await open(t, "#bullpen/BP-26", COLUMN, bars);
      await typeGrowAndEmpty(v, "", atEnd(t, v, "", `${bars} bars`));
      t.is(`${bars} bars: the chief's, at its end too`, await v.run(END, "chief-"), true);
    }
  },

  "The chief's chat, with coordinators' messages to it, opens at its end and stays there as a message is sent and its reply comes, in its column and its drawer": async (t) => {
    for (const [hash, size, where] of PLACES) {
      const v = await open(t, hash, size, "none", QUOTED);
      if (size === DRAWER) await v.click(".chief-btn");
      await v.sees(`${where}: its quotes cut to 4 lines, with more`, () => document.querySelectorAll("#chief-col .quote.long").length, 4);
      const seen = async (step) => {
        await v.settle();
        t.is(`${where}: ${step}: at its end`, await v.run(END, "chief-"), true);
      };
      await seen("opened");
      await send(v);
      await seen("sent");
      await hear(v, seen);
    }
  },

  "The chief's chat scrolled up a little after a message is sent stays where it was as its reply comes": async (t) => {
    for (const [hash, size, where] of PLACES) {
      const v = await open(t, hash, size, "none", QUOTED);
      if (size === DRAWER) await v.click(".chief-btn");
      await send(v);
      const was = await v.run(() => { const s = document.getElementById("chief-scroll"); s.scrollTop = s.scrollHeight - s.clientHeight - 100; return Math.round(s.scrollTop); });
      await hear(v, async (step) => {
        await v.settle();
        t.is(`${where}: ${step}: where it was, 100 px from its end`, await v.run(TOP, "chief-"), was);
      });
    }
  },

  "A chat scrolled up stays where it was as its box grows and shrinks": async (t) => {
    for (const bars of BARS) {
      for (const [hash, pre, size] of [["#mission", "chief-", COLUMN], ["#mission", "chief-", DRAWER], ["#bullpen/BP-26", "", COLUMN], ["#bullpen/BP-26", "chief-", COLUMN]]) {
        const v = await open(t, hash, size, bars);
        if (size === DRAWER) await v.click(".chief-btn");
        await v.run((p) => { document.getElementById(`${p}scroll`).scrollTop = 40; }, pre);
        await typeGrowAndEmpty(v, pre, async (step) => {
          await v.settle();
          t.is(`${bars} bars, ${hash} ${pre || "the task's"}${size === DRAWER ? " drawer" : ""}: ${step}: where it was`, await v.run(TOP, pre), 40);
        });
      }
    }
  },
};
