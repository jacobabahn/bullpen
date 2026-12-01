// The working line at the chat's end (working.js; docs/web.md, The working line): when it's
// there, what it says, and what it leaves as it is.
"use strict";
const { NOW, CHAT, iso } = require("./data.js");

const on = (more = {}) => ({ ms: 42000, doing: null, tool: null, ...more });
/** The line's parts, or null when it isn't there. */
const line = () => {
  const el = document.getElementById("working");
  return el && !el.hidden && el.getClientRects().length ? [...el.querySelectorAll("span")].map((e) => e.textContent) : null;
};
const heard = (v) => v.text("#heard-working");
const tools = (more) => ({ id: "t2", kind: "tools", at: iso(5), summary: "Ran a command", ms: 60000, calls: [], ...more });
const says = async (v, text) => {
  await v.p.fill("#say", text);
  await v.key("Enter");
};
/** Keep what a screen reader is told of it, as window.told. */
const tells = (v) => v.run(() => {
  window.told = [];
  new MutationObserver(() => window.told.push(document.getElementById("heard-working").textContent)).observe(document.getElementById("heard-working"), { subtree: true, childList: true, characterData: true });
});
const JUST = ["On its way…", "", ""];
const WORKS = ["Working", "42 s", ""];

module.exports = {
  "A working agent's chat ends with the line, for a worker, a reviewer and a coordinator: after its last item, gone when it ends": async (t) => {
    for (const at of ["#bullpen/BP-34", "#bullpen/BP-33/reviewer", "#bullpen/c4"]) {
      const v = await t.open(at);
      t.is(`${at}: nothing is known yet`, await v.run(line), null);
      await v.send("working", null);
      t.is("idle", await v.run(line), null);
      await v.send("working", on());
      t.is("working", await v.run(line), WORKS);
      t.is(`${at}: under the last item, with nothing after it, in sight`, await v.run(() => {
        const el = document.getElementById("working"), last = document.getElementById("col").lastElementChild.getBoundingClientRect(), box = el.getBoundingClientRect();
        return [el.parentElement.lastElementChild === el, box.top >= last.bottom, box.top - last.bottom < 40, box.bottom <= document.getElementById("scroll").getBoundingClientRect().bottom + 1];
      }), [true, true, true, true]);
      await v.send("working", null);
      t.is("over", await v.run(line), null);
    }
  },

  "It says how long the turn has run, counted on, and what it does when that's known; what isn't is left out": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    for (const [said, expected] of [
      [on({ doing: "thinking" }), ["Working", "42 s", "Thinking"]],
      [on({ ms: 448000, doing: "compacting" }), ["Working", "7 min 28 s", "Compacting the conversation"]],
      [on({ ms: null }), ["Working", "", ""]],
      [on({ doing: "something new" }), WORKS],
      [on({ tool: { text: "Reading a.txt", at: NOW } }), ["Working", "42 s", "Reading a.txt"]],
      [on(), WORKS],
    ]) {
      await v.send("working", said);
      t.is(JSON.stringify(said), await v.run(line), expected);
    }
    await v.pass(3000);
    t.is("counted on", /^4[45] s$/.test((await v.run(line))[1]), true); // drawn each second
  },

  "A tool is said until the chat has it: not while its own line says it, nor once anything later is there; compacting always is": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    const reads = on({ tool: { text: "Reading a.txt", at: NOW - 60000 } });
    const does = async (what, expected) => t.is(what, (await v.run(line))[2], expected);
    await v.send("working", reads);
    await does("nothing in the chat has it", "Reading a.txt");
    await v.send("chat", { items: [tools({ doing: "Reading a.txt", at: iso(1), ms: 0 })] });
    await does("its own line runs", "");
    await v.send("working", on({ doing: "thinking" }));
    await does("nor thinking, beside a tool", "");
    await v.send("working", on({ doing: "compacting" }));
    await does("compacting", "Compacting the conversation");
    await v.send("working", reads);
    await v.send("chat", { items: [tools({ doing: null, at: iso(1), ms: 5000 })] });
    await does("it ended, later than it was said", "");
    await v.send("working", on({ tool: { text: "Writing b.txt", at: NOW } }));
    await does("the next one", "Writing b.txt");
    await v.send("chat", { items: [{ id: "s2", kind: "said", at: iso(-1), html: "<p>Done.</p>" }] });
    await does("words came since", "");
    t.is("it's still working", (await v.run(line))[0], "Working");
  },

  "With no transcript, a tool isn't said, as it may be over": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [], stage: { source: "none" } });
    await v.send("working", on({ tool: { text: "Reading a.txt", at: NOW } }));
    t.is("working", await v.run(line), WORKS);
  },

  "A message that's typed has the line as its mark goes, in one drawing, and it becomes the agent's; its own item changes nothing": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { holding: "act", answer: { ok: true, said: "sent to BP-34" } } });
    await v.run(() => {
      window.drawn = [];
      const look = () => {
        const b = document.querySelector("[data-send] .meta"), el = document.getElementById("working");
        const now = `${b ? b.textContent.replace(/^\d.*/, "time") : "no bubble"} | ${el.hidden ? "" : el.querySelector(".w-is").textContent}`;
        if (window.drawn.at(-1) !== now) window.drawn.push(now);
        requestAnimationFrame(look);
      };
      look();
    });
    await says(v, "hello");
    await v.settle();
    t.is("on its way", await v.run(line), null);
    await v.run(() => stage.release());
    await v.sees("typed", line, JUST);
    await v.settle();
    await v.send("chat", { items: [{ id: "y", kind: "you", text: "hello", at: iso(0) }] });
    t.is("its item is there", await v.run(line), JUST);
    await v.settle();
    await v.send("working", on({ ms: 300 }));
    t.is("it works", await v.run(line), ["Working", "0 s", ""]);
    await v.settle();
    t.is("what each frame had: never neither", await v.run(() => window.drawn.slice(1)), ["On its way… | ", "time | On its way…", "no bubble | On its way…", "no bubble | Working"]);
  },

  "Its item may come before its answer: the line is there by then": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { holding: "act", answer: { ok: true, said: "sent to BP-34" } } });
    await says(v, "hello");
    await v.send("chat", { items: [{ id: "y", kind: "you", text: "hello", at: iso(0) }] });
    t.is("no bubble, the line", [await v.count("[data-send]"), await v.run(line)], [0, JUST]);
    const q = await t.open("#bullpen/BP-34", { stage: { holding: "act" } });
    await says(q, "hello");
    await q.send("chat", { items: [{ id: "q", kind: "queued", text: "hello", at: iso(0) }] });
    t.is("queued: it hasn't been taken in", [await q.count("[data-queued]"), await q.run(line)], [1, null]);
  },

  "One that's never heard worked on (a slash command), was refused, waits, or isn't known to be sent leaves no line; nor one sent from a reviewer's chat": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true, stage: { answer: { ok: true, said: "sent to BP-34" } } });
    await says(v, "/context");
    await v.sees("at first", line, JUST);
    await v.pass(2500);
    t.is("not worked on", await v.run(line), null);
    for (const answer of [{ ok: false, error: "BP-34's agent is at a prompt" }, { ok: true, said: "queued for BP-34, not sent now: it's compacting" }, null]) {
      const w = await t.open("#bullpen/BP-34", { stage: { answer } });
      await says(w, "hello");
      await w.sees("answered", () => sends.some((s) => ["refused", "unknown", "taken"].includes(s.state)), true);
      t.is(JSON.stringify(answer), await w.run(line), null);
    }
    const r = await t.open("#bullpen/BP-33/reviewer", { stage: { answer: { ok: true, said: "sent to BP-33" } } });
    await says(r, "hello");
    await r.sees("answered", () => sends[0] && sends[0].state, "taken");
    t.is("it went to the worker", await r.run(line), null);
  },

  "One whose turn was heard to end has none, before its answer and after; one still queued as a turn ends has it": async (t) => {
    const sent = { ok: true, said: "sent to BP-34" }, item = (kind) => ({ items: [{ id: "y", kind, text: "hello", at: iso(0) }] });
    const v = await t.open("#bullpen/BP-34", { stage: { answer: sent } });
    await v.send("working", on());
    await says(v, "hello");
    await v.sees("answered", () => sends[0] && sends[0].state, "taken");
    await v.send("chat", item("you"));
    await v.send("working", false);
    t.is("taken into the turn it worked in", await v.run(line), null);
    const w = await t.open("#bullpen/BP-34", { stage: { holding: "act", answer: sent } });
    await says(w, "hello");
    await w.send("chat", item("you"));
    t.is("its item came first", await w.run(line), JUST);
    await w.send("working", on());
    await w.send("working", false);
    t.is("over, not answered yet", await w.run(line), null);
    await w.run(() => stage.release());
    await w.sees("answered", () => sends.length, 0);
    t.is("answered", await w.run(line), null);
    const q = await t.open("#bullpen/BP-34", { stage: { answer: sent } });
    await q.send("working", on());
    await says(q, "hello");
    await q.sees("answered", () => sends[0] && sends[0].state, "taken");
    await q.send("chat", item("queued"));
    await q.send("working", false);
    t.is("queued: the next turn is its own", await q.run(line), JUST);
  },

  "A prompt's card has its place; another agent's doesn't, and it's back once the prompt is answered": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    const prompt = (who) => ({ who, question: "Do you want to proceed?", options: [{ key: "1", label: "Yes" }], id: "p", asked: [], review: false });
    await v.send("working", on());
    await v.send("prompt", prompt("worker"));
    t.is("its own", await v.run(line), null);
    await v.send("prompt", prompt("reviewer"));
    t.is("its reviewer's", await v.run(line), WORKS);
    await v.send("prompt", prompt("worker"));
    await v.send("prompt", null);
    t.is("answered", await v.run(line), WORKS);
  },

  "A stream that's down or quiet shows none, and one that's back shows none until it's heard; so does another chat, and >_ and back": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await v.send("working", on());
    await v.run(() => stage.reconnecting());
    t.is("down", await v.run(line), null);
    await v.run(() => { for (const s of stage.streams) s.onopen(); });
    t.is("back", [await v.run(() => live), await v.run(line)], [true, null]);
    await v.send("working", on());
    t.is("heard", await v.run(line), WORKS);
    await v.pass(21000);
    t.is("quiet for 20 s", await v.run(line), null);
    await v.send("ping", {});
    await v.pass(1000);
    t.is("it was only quiet", (await v.run(line))[0], "Working");
    await v.go("#bullpen/BP-34/term");
    t.is("the screen has none", await v.count("#working"), 0);
    await v.go("#bullpen/BP-34");
    t.is("back from the screen", await v.run(line), null);
    await v.send("working", on());
    await v.go("#bullpen/c4");
    t.is("another chat", await v.run(line), null);
  },

  "At its end the chat stays there as the line comes and goes; scrolled up, nothing moves; each second changes its time alone": async (t) => {
    const v = await t.open("#bullpen/BP-26", { clock: true });
    for (const w of [on(), null]) {
      await v.send("working", w);
      t.is("at its end", await v.atEnd(), true);
    }
    await v.run(() => { document.getElementById("scroll").scrollTop = 100; });
    const top = () => [document.getElementById("scroll").scrollTop, document.querySelector("#col .msg").getBoundingClientRect().top];
    const was = await v.run(top);
    for (const w of [on(), null, on()]) {
      await v.send("working", w);
      t.is("scrolled up", await v.run(top), was);
    }
    await v.run(() => {
      window.changed = [];
      const where = (n) => (n.nodeType === 3 ? n.parentElement : n).className;
      new MutationObserver((all) => window.changed.push(...all.map((m) => where(m.target)))).observe(document.getElementById("main"), { subtree: true, childList: true, characterData: true, attributes: true });
    });
    const high = () => document.getElementById("working").offsetHeight, h = await v.run(high);
    await v.pass(20000);
    t.is("its time alone", await v.run(() => [...new Set(window.changed)]), ["w-for num"]);
    t.is("as tall", [await v.run(high), await v.run(top)], [h, was]);
  },

  "A screen reader hears once that it works, not each second, and again for the next turn": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await tells(v);
    await v.send("working", on());
    await v.pass(5000);
    await v.send("working", on({ doing: "thinking" }));
    t.is("once", [await v.run(() => window.told), await heard(v)], [["Working"], "Working"]);
    t.is("the line isn't live itself", await v.count("#working[aria-live], #working [aria-live], #working[role=status]"), 0);
    await v.send("working", false);
    await v.send("working", on());
    t.is("the next turn", await v.run(() => window.told), ["Working", "", "Working"]);
  },

  "Nor again in one turn, over a stream that dropped or a prompt, whichever of the prompt and the line's end comes first; another chat's is heard": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await tells(v);
    const told = () => v.run(() => window.told.filter(Boolean).length);
    const prompt = { who: "worker", question: "Do you want to proceed?", options: [{ key: "1", label: "Yes" }], id: "p", asked: [], review: false };
    await v.send("working", on());
    await v.run(() => stage.reconnecting());
    t.is("down: nothing's left there", [await v.run(line), await heard(v)], [null, ""]);
    await v.run(() => { for (const s of stage.streams) s.onopen(); });
    await v.send("working", on());
    t.is("the stream dropped", [await v.run(line), await told()], [WORKS, 1]);
    await v.pass(21000);
    await v.send("ping", {});
    await v.pass(1000);
    t.is("it was quiet", [(await v.run(line))[0], await told()], ["Working", 1]);
    const atPrompt = async (first) => {
      for (const name of [first, first === "working" ? "prompt" : "working"]) await v.send(name, name === "prompt" ? prompt : null);
      t.is(`at a prompt, ${first} first`, await v.run(line), null);
    };
    for (const first of ["working", "prompt"]) {
      await atPrompt(first);
      await v.send("prompt", null);
      await v.send("working", on());
      t.is("answered", [await v.run(line), await told()], [WORKS, 1]);
    }
    await v.send("working", null);
    await v.send("working", on());
    t.is("it wasn't known for a moment", [await v.run(line), await told()], [WORKS, 1]);
    let n = 1;
    for (const first of ["working", "prompt"]) {
      await atPrompt("working");
      for (const name of [first, first === "working" ? "prompt" : "working"]) await v.send(name, name === "prompt" ? null : false);
      await v.send("working", on());
      t.is(`denied, its ${first} first: the next turn`, await told(), ++n);
    }
    await v.run(() => stage.reconnecting());
    await v.run(() => { for (const s of stage.streams) s.onopen(); });
    await v.send("working", false);
    await v.send("working", on());
    t.is("back once it had ended", await told(), ++n);
    await v.go("#bullpen/c4");
    await v.send("working", on());
    t.is("another chat", await told(), ++n);
  },

  "Its mark is still with reduced motion, its words can be read, and on a phone it's one line that fits, whatever the tool": async (t) => {
    for (const size of ["wide", "small", "phone", "narrow"]) {
      const v = await t.open("#bullpen/BP-34", { size });
      await v.send("working", on({ ms: 5025000, tool: { text: "Reading <b>a/very</b>/long/path/".repeat(9), at: NOW } }));
      t.is(`${size}: one line, inside`, await v.run(() => {
        const el = document.getElementById("working"), main = document.getElementById("main").getBoundingClientRect(), r = el.getBoundingClientRect();
        return [el.offsetHeight < 50, r.left >= main.left, [...el.children].every((e) => e.getBoundingClientRect().right <= main.right - 12), el.querySelector("b")];
      }), [true, true, true, null]);
      t.is("sideways", [await v.sideways(), await v.run(() => { const s = document.getElementById("scroll"); return s.scrollWidth <= s.clientWidth; })], [[], true]);
      t.is("too faint", await v.faint("#working"), []);
      t.is("still", await v.run(() => document.getElementById("working").getAnimations({ subtree: true }).length), 0);
    }
  },
};
