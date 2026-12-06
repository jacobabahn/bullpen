// What's sent from the page (sends.js; docs/web.md, Typing): its bubble at once, its turn, its
// chat's own item in its place, and what's left of one that wasn't sent.
"use strict";
const { NOW, CHAT, fleet, iso } = require("./data.js");

const LOST = "The server's answer didn't come, so it isn't known whether this was sent. Retry sends it only if it wasn't.";
const NO = { ok: false, error: "BP-34's agent is at a prompt" };
/** The bubbles of what's sent, as [words, state's words, "away", "unsent" or ""]. */
const bubbles = () => [...document.querySelectorAll("[data-send]")].map((e) => [e.querySelector(".bubble").textContent,
  e.querySelector(".meta").textContent, e.matches(".queued") ? "away" : e.matches(".unsent") ? "unsent" : ""]);
const box = () => { const ta = document.getElementById("say"); return [ta.value, ta.disabled, document.activeElement === ta]; };
const mine = (text) => [...document.querySelectorAll("#col .me .bubble")].filter((e) => e.textContent === text).length;
const heard = (v) => v.text("#heard-send");
const you = (id, text, kind = "you") => ({ id, kind, text, at: iso(0) });
const at = new Date(NOW).toLocaleTimeString("en-US", { hour: "2-digit", minute: "2-digit", timeZone: "America/Los_Angeles" });
const says = async (v, ...texts) => {
  for (const text of texts) {
    await v.p.fill("#say", text);
    await v.key("Enter");
  }
};
const asks = (why = "Which folder?") => {
  const f = fleet();
  Object.assign(f.repos[0].tasks[0].task, { ask: true, why });
  return f;
};
const held = (more = {}) => ({ stage: { holding: "act", ...more } });
/** What the page shows just after what `fn` does, in the same task: before any answer or frame. */
const sentBy = (v, how) => v.run(([x, b, m]) => {
  const ta = document.getElementById("say");
  ta.focus();
  ta.value = "hello";
  ta.dispatchEvent(new Event("input", { bubbles: true }));
  if (x === "Enter") ta.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
  else document.getElementById("send").click();
  const s = document.getElementById("scroll");
  return [eval(`(${b})()`), eval(`(${m})()`), document.getElementById("send").disabled, s.scrollHeight - s.scrollTop - s.clientHeight < 2];
}, [how, String(bubbles), String(box)]);

// Each rule, and its check.
module.exports = {
  "A message shows in the frame it's sent in, marked as on its way, at the end and scrolled to; the box is empty, enabled and has the cursor": async (t) => {
    for (const size of ["wide", "phone"]) {
      for (const how of ["Enter", "Send"]) {
        const v = await t.open("#bullpen/BP-34", { size, ...held() });
        await v.run(() => { document.getElementById("scroll").scrollTop = 0; });
        t.is(`${how}, ${size}`, await sentBy(v, how), [[["hello", "On its way…", "away"]], ["", false, true], true, true]);
        t.is("after the chat's last item", await v.run(() => document.getElementById("col").lastElementChild.matches("[data-send]")), true);
        await v.run(() => stage.release());
        await v.sees("taken in: no mark", bubbles, [["hello", at, ""]]);
      }
    }
  },

  "A press of Send leaves the keyboard in the box": async (t) => {
    const v = await t.open("#bullpen/BP-34", held());
    await v.focus("#say");
    await v.type("hello");
    await v.run(() => { window.outs = 0; document.getElementById("say").addEventListener("blur", () => { window.outs++; }); });
    await v.click("#send");
    t.is("sent, never out of it", [await v.run(box), await v.run(() => window.outs), (await v.posts()).length], [["", false, true], 0, 1]);
    await v.type("more");
    await v.key("Tab");
    t.is("on Send, by Tab", await v.at(), "send");
    await v.key("Enter");
    t.is("back in the box", await v.run(box), ["", false, true]);
  },

  "Its chat's own item takes the bubble's place, whether it comes before the answer or after, and while it only waits there": async (t) => {
    const only = async (v, what, n) => t.is(what, [await v.run(mine, "x  y"), await v.run(mine, "x y"), await v.count("[data-send]")], n);
    for (const first of ["the answer", "the item"]) {
      const v = await t.open("#bullpen/BP-34", held());
      await says(v, "x  y");
      const answer = async () => { await v.run(() => stage.release()); await v.sees("answered", () => sends.some((s) => s.state === "going"), false); };
      if (first === "the answer") await answer();
      await only(v, `${first} first, before its item`, [1, 0, 1]);
      await v.send("chat", { items: [you("q", "x  y", "queued")] });
      await only(v, `${first} first, waiting there`, [1, 0, 0]);
      if (first === "the item") await answer();
      await v.send("chat", { items: [{ id: "q", kind: "queued", gone: true }] }); // taken in: its message is read a moment later
      await only(v, `${first} first, between`, [1, 0, 1]);
      await v.send("chat", { items: [you("y", "x  y")] });
      await only(v, `${first} first, taken in`, [1, 0, 0]);
    }
  },

  "A queued message taken back in the pane goes in 3 seconds; one the chat never has (a slash command) in 5 minutes, or with a later one's item": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await says(v, "x");
    await v.send("chat", { items: [you("q", "x", "queued")] });
    await v.send("chat", { items: [{ id: "q", kind: "queued", gone: true }] });
    t.is("just gone", await v.count("[data-send]"), 1);
    await v.pass(3200);
    await v.sees("taken back", () => document.querySelectorAll("[data-send]").length, 0);
    await says(v, "/compact");
    await v.sees("sent", () => sends.at(-1).state, "taken");
    await v.pass(4 * 60e3);
    t.is("4 minutes on", await v.count("[data-send]"), 1);
    await v.pass(2 * 60e3);
    await v.sees("6 minutes on", () => document.querySelectorAll("[data-send]").length, 0);
    await says(v, "/compact", "next");
    await v.sees("both sent", () => sends.map((s) => s.state), ["taken", "taken"]);
    await v.send("chat", { items: [{ ...you("n", "next"), at: new Date(NOW + 10 * 60e3).toISOString() }] });
    await v.sees("a later one's item", () => document.querySelectorAll("[data-send]").length, 0);
  },

  "The same words sent twice are two, through every order of their items": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [...CHAT, you("old", "yes")] });
    const n = async (what, items, bub) => t.is(what, [await v.run(mine, "yes"), await v.count("[data-send]")], [items, bub]);
    await says(v, "yes", "yes");
    await v.sees("both sent", () => sends.map((s) => s.state), ["taken", "taken"]);
    await n("sent", 3, 2);
    await v.send("chat", { items: [you("q1", "yes", "queued")] });
    await n("one waits there", 3, 1);
    await v.send("chat", { items: [{ id: "q1", kind: "queued", gone: true }, you("y1", "yes")] });
    await n("one taken in", 3, 1);
    await v.send("chat", { items: [you("y2", "yes")] });
    await n("both taken in", 3, 0);
  },

  "Messages taken in as one item, a line each, are each its own, the same words too; a line of one from before isn't": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [...CHAT, you("old", "in the web app\nlater")] });
    const was = await v.count("#col .me .bubble");
    const shown = async (what, items, bub) => t.is(what, [await v.count("#col .me .bubble") - was, await v.count("[data-send]")], [items, bub]);
    await says(v, "hide the scrollbars", "in the web app");
    await v.sees("both sent", () => sends.map((s) => s.state), ["taken", "taken"]);
    await shown("sent", 2, 2);
    await v.send("chat", { items: [you("m", "hide the scrollbars\nin the web app")] });
    await shown("taken in as one", 1, 0);
    await says(v, "in the web app");
    await v.sees("one sent", () => sends.map((s) => s.state), ["taken"]);
    await shown("its words are a line of two items from before", 2, 1);
    await v.send("chat", { items: [you("p", "typed in the pane\nin the web app")] });
    await shown("taken in with a line typed in the pane", 2, 0);
    await says(v, "yes", "yes");
    await v.sees("the same words sent twice", () => sends.map((s) => s.state), ["taken", "taken"]);
    await v.send("chat", { items: [you("y", "yes\nfine")] });
    await shown("a line is one message's", 4, 1);
    await v.send("chat", { items: [you("y2", "yes\nyes")] });
    await shown("the other, with the same words twice", 4, 0);
  },

  "An item from before, that Earlier brings or that's there once a chat is read, isn't the message just sent": async (t) => {
    const v = await t.open("#bullpen/BP-34", { ...held(), stage: { holding: "act", more: true, earlier: [{ ...you("e", "yes"), at: iso(90) }] } });
    await says(v, "yes");
    await v.run(() => document.getElementById("earlier").click());
    await v.sees("earlier came", () => lanes.main.chat.items[0].id, "e");
    t.is("still a bubble", await v.count("[data-send]"), 1);
    const w = await t.open("#bullpen/BP-34", { chat: [...CHAT, { ...you("old", "yes"), at: iso(9) }], stage: { holding: "chat" } });
    await says(w, "yes");
    t.is("sent while its chat is read", [await w.count("[data-send]"), await w.posts()], [1, ['bullpen/BP-34/tell {"text":"yes"}']]);
    await w.run(() => stage.release());
    await w.sees("read", () => lanes.main.chat.state, "ok");
    t.is("both", await w.run(mine, "yes"), 2);
  },

  "Its item is known by the server's clock, whatever the browser's says, when it's sent while its chat is read": async (t) => {
    for (const behind of [-600e3, 10e3, 600e3]) {
      const server = (ms) => new Date(NOW - behind + ms).toISOString();
      const v = await t.open("#bullpen/BP-34", { chat: [...CHAT, { ...you("old", "yes"), at: server(-60e3) }], stage: { behind, holding: "chat" } });
      await says(v, "yes");
      await v.run((c) => { stage.chat = c; }, [...CHAT, { ...you("old", "yes"), at: server(-60e3) }, { ...you("y", "yes"), at: server(0) }]);
      await v.run(() => stage.release());
      await v.sees("read", () => [lanes.main.chat.state, sends.length], ["ok", 0]);
      t.is(`${behind} ms behind: the old one, and the one sent`, [await v.run(mine, "yes"), await v.count("[data-send]")], [2, 0]);
    }
  },

  "Its item is known as one of the clocks is put right while the page is open, and a slow answer is no such thing": async (t) => {
    for (const by of [20e3, -20e3]) {
      const v = await t.open("#bullpen/BP-34");
      await v.run((ms) => { const was = Date.now(); Date.now = () => was + ms; stage.behind = ms; }, by); // the server's clock stays
      await v.stage({ holding: "chat", chat: [...CHAT, { ...you("old", "yes"), at: iso(1) }] });
      await v.go("#bullpen/BP-33");
      await says(v, "yes");
      await v.run((c) => { stage.chat = c; }, [...CHAT, { ...you("old", "yes"), at: iso(1) }, { ...you("y", "yes"), at: iso(0) }]);
      await v.run(() => stage.release());
      await v.sees(`${by} ms: read`, () => [lanes.main.chat.state, sends.length], ["ok", 0]);
      t.is("the old one, and the one sent", [await v.run(mine, "yes"), await v.count("[data-send]")], [2, 0]);
    }
    const v = await t.open("#bullpen/BP-34");
    const was = await v.run(() => ahead);
    await v.run(() => noteClock({ headers: new Map([["Date", new Date(Date.now() - 12e3).toUTCString()]]) }, Date.now() - 12e3));
    t.is("slow", await v.run(() => ahead), was);
  },

  "An item goes to a message known to be sent before one of which it isn't known": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: null } });
    await says(v, "yes");
    await v.sees("not known", () => sends.map((s) => s.state), ["unknown"]);
    await v.stage({ answer: { ok: true, said: "" } });
    await says(v, "yes");
    await v.sees("sent again", () => sends.map((s) => s.state), ["unknown", "taken"]);
    await v.send("chat", { items: [you("y1", "yes")] });
    t.is("one item: the first still isn't known", (await v.run(bubbles)).map((b) => b[2]), ["unsent"]);
    await v.send("chat", { items: [you("y2", "yes")] });
    t.is("two: both were sent", [await v.run(mine, "yes"), await v.count("[data-send]")], [2, 0]);
  },

  "Messages to an agent go one at a time, in order, what waits as bubbles; another agent's doesn't wait": async (t) => {
    const v = await t.open("#bullpen/BP-34", held());
    await says(v, "one", "two", "three");
    const waiting = "Waiting: it goes after the one before it";
    t.is("the first goes", [await v.posts(), await v.run(bubbles)], [['bullpen/BP-34/tell {"text":"one"}'],
      [["one", "On its way…", "away"], ["two", waiting, "away"], ["three", waiting, "away"]]]);
    await v.run(() => stage.one());
    await v.sees("then the second", () => stage.posts.slice(1), ['bullpen/BP-34/tell {"text":"two"}']);
    await v.go("#orchard/OR-12");
    await says(v, "other");
    t.is("another's", (await v.posts()).slice(2), ['orchard/OR-12/tell {"text":"other"}']);
    await v.run(() => stage.release());
    await v.sees("then the third, its chat shown or not", () => stage.posts.slice(3), ['bullpen/BP-34/tell {"text":"three"}']);
  },

  "One refused says why on its bubble, and keeps what's typed since; those behind it stay unsent; Retry sends it, as the person presses": async (t) => {
    const v = await t.open("#bullpen/BP-34", held({ answer: NO }));
    await says(v, "one", "two");
    await v.type("typed since");
    await v.run(() => stage.release());
    const behind = "Not sent: the one before it wasn't, or may not have been.";
    await v.sees("refused", bubbles, [["one", "Not sent: BP-34's agent is at a prompt.", "unsent"], ["two", behind, "unsent"]]);
    t.is("the box", await v.run(box), ["typed since", false, true]);
    t.is("a screen reader hears it, once", await heard(v), "Not sent: BP-34's agent is at a prompt. The one behind it wasn't sent either.");
    await v.settle();
    t.is("nor by a toast", await v.text("#toast"), "");
    t.is("nothing more is posted", (await v.posts()).length, 1);
    await v.stage({ answer: { ok: true, said: "sent to BP-34" } });
    await v.click("[data-again=retry]");
    await v.sees("again, last now", bubbles, [["two", behind, "unsent"], ["one", at, ""]]);
    t.is("once", (await v.posts()).length, 2);
    t.is("heard", await heard(v), "Sent to BP-34.");
  },

  "Edit puts the words back in the box, line breaks and all, before what's typed since, and takes the bubble away": async (t) => {
    const v = await t.open("#bullpen/BP-34", held({ answer: NO }));
    await v.focus("#say");
    await v.type("a");
    await v.key("Shift+Enter");
    await v.type("b");
    await v.key("Enter");
    await v.type("since");
    await v.run(() => stage.release());
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.click("[data-again=edit]");
    t.is("back", [await v.run(box), await v.count("[data-send]"), await v.run(() => document.getElementById("send").disabled)], [["a\nb\nsince", false, true], 0, false]);
    await v.type("!");
    t.is("the cursor is after them", (await v.run(box))[0], "a\nb!\nsince");
  },

  "An answer that's lost says it isn't known, is never sent again by itself, and its item settles it": async (t) => {
    for (const answer of [null, 502]) {
      const v = await t.open("#bullpen/BP-34", { clock: true, ...held({ answer }) });
      await says(v, "x", "behind");
      await v.run(() => stage.release());
      const unknown = LOST;
      await v.sees(`${answer}: said`, () => [...document.querySelectorAll("[data-send] .meta")].map((e) => e.textContent),
        [unknown, "Not sent: the one before it wasn't, or may not have been."]);
      t.is("heard", (await heard(v)).startsWith(unknown), true);
      await v.run(() => { stage.reconnecting(); window.dispatchEvent(new Event("online")); });
      await v.pass(5 * 60e3);
      t.is("posted once", (await v.posts()).length, 1);
      await v.send("chat", { items: [{ ...you("y", "x"), at: new Date(NOW + 5 * 60e3).toISOString() }] });
      t.is("its item came: it was sent", [await v.run(mine, "x"), await v.run(bubbles).then((b) => b.map((x) => x[0]))], [1, ["behind"]]);
    }
    const w = await t.open("#bullpen/BP-34", { clock: true, ...held() });
    await says(w, "x");
    await w.pass(61e3);
    await w.sees("no answer in a minute", () => sends[0].state, "unknown");
    await w.run(() => stage.release());
    await w.sees("one that comes after all", () => sends[0].state, "taken");
  },

  "Each message is posted with an ID: Retry of one whose answer never came keeps it, whatever it's in the way of, and of one refused has a new one": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: null } });
    const ids = () => v.run(() => stage.ids.map((x) => stage.ids.indexOf(x)));
    const retry = async (n, answer) => {
      await v.stage({ answer });
      await v.click("[data-again=retry]");
      await v.sees(`retry ${n} answered`, (c) => stage.ids.length === c && !sends.some((s) => ["waiting", "going"].includes(s.state)), true, n);
    };
    await says(v, "x");
    await v.sees("lost", () => sends.map((s) => s.state), ["unknown"]);
    t.is("its ID", await v.run(() => /^[A-Za-z0-9-]{8,64}$/.test(stage.ids[0])), true);
    await retry(2, 502);
    await retry(3, 403); // its own answer isn't in it: the first may have been sent
    t.is("not known still", (await v.run(bubbles)).map((b) => b.slice(1)), [[LOST, "unsent"]]);
    await retry(4, NO);
    t.is("the same ID, each time", [await ids(), (await v.run(bubbles))[0][1]], [[0, 0, 0, 0], "Not sent: BP-34's agent is at a prompt."]);
    await retry(5, { ok: true, said: "sent to BP-34" });
    t.is("a new one, once it's refused", await ids(), [0, 0, 0, 0, 4]);

    const w = await t.open("#bullpen/BP-34", held({ answer: null }));
    await says(w, "one");
    await w.run(() => stage.one());
    await w.sees("lost", () => sends.map((s) => s.state), ["unknown"]);
    await says(w, "two");
    await w.click("[data-again=retry]");
    await w.run(() => { stage.holding = ""; });
    await w.run(() => stage.one());
    await w.sees("the Retry behind one that's lost isn't said not to be sent", bubbles, [["two", LOST, "unsent"], ["one", LOST, "unsent"]]);
  },

  "A message's item that came before its Retry is still its own": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true, stage: { answer: null, holding: "chat" } });
    await says(v, "x");
    await v.sees("lost", () => sends.map((s) => s.state), ["unknown"]);
    await v.pass(10 * 60e3);
    await v.stage({ answer: { ok: true, said: "sent to BP-34" }, chat: [...CHAT, you("y", "x")] });
    await v.click("[data-again=retry]");
    await v.sees("sent", () => sends.map((s) => s.state), ["taken"]);
    await v.run(() => stage.release());
    await v.sees("once", () => [lanes.main.chat.state, [...document.querySelectorAll("#col .me .bubble")].filter((e) => e.textContent === "x").length, sends.length], ["ok", 1, 0]);
  },

  "One that may have been typed says so and why, and its Retry types it again, with another ID; its item settles it": async (t) => {
    const maybe = { ok: false, unknown: true, error: "couldn't press Enter in BP-34's pane" };
    const v = await t.open("#bullpen/BP-34", { stage: { answer: maybe } });
    await says(v, "x");
    const words = "It may have been sent all the same: couldn't press Enter in BP-34's pane. Look in its pane first: Retry sends it again.";
    await v.sees("said", bubbles, [["x", words, "unsent"]]);
    await v.click("[data-again=retry]");
    await v.sees("posted again", () => stage.ids.length, 2);
    t.is("another ID", await v.run(() => stage.ids[0] === stage.ids[1]), false);
    await v.sees("not known again", () => sends.map((s) => s.state), ["unknown"]);
    await v.send("chat", { items: [you("y", "x")] });
    await v.sees("its item", () => [...document.querySelectorAll("[data-send]")].length, 0);
  },

  "A message taken as a paste is known as its own, with its spaces at the paste's ends gone or words typed around it, queued or not": async (t) => {
    const long = "some words that go on and on";
    for (const parts of [[{ pasted: long, lines: 1 }], [{ text: "some words" }, { pasted: "that go on\n and on", lines: 2 }],
      [{ text: "Typed before" }, { pasted: long, lines: 1 }, { text: "and after" }]]) {
      for (const kind of ["you", "queued"]) {
        const v = await t.open("#bullpen/BP-34");
        await says(v, long);
        await v.sees("sent", () => sends.map((s) => s.state), ["taken"]);
        await v.send("chat", { items: [{ ...you("y", "<pasted_content>", kind), parts }] });
        t.is(`${kind}, ${parts.length} parts`, [await v.count("[data-send]"), await v.count("#col .me .paste")], [0, 1]);
      }
    }
    const v = await t.open("#bullpen/BP-34");
    await says(v, long);
    await v.send("chat", { items: [{ ...you("y", "x"), parts: [{ text: long }, { pasted: "another paste", lines: 1 }] }] });
    t.is("other words with a paste aren't it", await v.count("[data-send]"), 1);
  },

  "A failure in a chat that isn't shown is said at once, and is there with its Retry when that chat is gone to": async (t) => {
    const v = await t.open("#bullpen/BP-34", held({ answer: NO }));
    await says(v, "one");
    await v.go("#bullpen/BP-26");
    await v.run(() => stage.release());
    await v.sees("said", () => document.getElementById("toast").textContent, "BP-34: Not sent: BP-34's agent is at a prompt.");
    t.is("not in this chat, nor said twice", [await v.count("[data-send]"), await heard(v)], [0, ""]);
    await v.run(() => { for (const s of sends) s.at -= 60 * 60e3; });
    await v.go("#bullpen/BP-34");
    await v.sees("there", bubbles, [["one", "Not sent: BP-34's agent is at a prompt.", "unsent"]]);
    t.is("to press", await v.count("[data-again]"), 2);
    const w = await t.open("#bullpen/BP-34", held());
    await says(w, "two");
    await w.go("#bullpen/BP-26");
    await w.go("#bullpen/BP-34");
    t.is("one still on its way is there too", (await w.run(bubbles)).map((b) => b[2]), ["away"]);
  },

  "In >_ what's on its way or wasn't sent is over the box; the box goes on, and what's sent is said under it": async (t) => {
    const v = await t.open("#bullpen/BP-34/term", held({ answer: NO }));
    await says(v, "one");
    t.is("on its way", [await v.run(bubbles), await v.run(box)], [[["one", "On its way…", "away"]], ["", false, true]]);
    await v.run(() => stage.release());
    await v.sees("refused", () => document.querySelectorAll("#sends .unsent").length, 1);
    await v.go("#bullpen/BP-34");
    t.is("in the chat as well", await v.count("#col .unsent"), 1);
    await v.go("#bullpen/BP-34/term");
    await v.stage({ answer: { ok: true, said: "sent to BP-34" } });
    await v.click("[data-again=retry]");
    await v.sees("sent", () => [document.querySelectorAll("[data-send]").length, document.getElementById("hint").textContent], [0, "Sent to BP-34."]);
    await v.stage({ answer: null });
    await says(v, "two");
    await v.sees("not known", () => document.querySelectorAll("#sends .unsent").length, 1);
    await v.send("chat", { items: [you("y", "two")] });
    await v.sees("its item came", () => document.querySelectorAll("[data-send]").length, 0);
  },

  "A message from a reviewer's chat shows there and in its worker's, and its item in the worker's takes both": async (t) => {
    const v = await t.open("#bullpen/BP-33/reviewer");
    await says(v, "hello");
    await v.sees("sent", bubbles, [["hello", "Sent to its worker", ""]]);
    await v.go("#bullpen/BP-33");
    await v.sees("in its worker's", bubbles, [["hello", "Sent to its worker", ""]]);
    await v.go("#bullpen/BP-33/reviewer");
    await v.stage({ chat: [...CHAT, you("y", "hello")] });
    await v.go("#bullpen/BP-33");
    await v.sees("read", () => [lanes.main.chat.state, document.querySelectorAll("[data-send]").length], ["ok", 0]);
    t.is("once", await v.run(mine, "hello"), 1);
  },

  "One sent from a reviewer's chat that its worker's never has goes there too in 5 minutes, and a reply when its card goes": async (t) => {
    const v = await t.open("#bullpen/BP-33/reviewer", { clock: true });
    await says(v, "/compact");
    await v.sees("sent", () => sends[0].state, "taken");
    await v.go("#bullpen/BP-33");
    t.is("there", await v.count("[data-send]"), 1);
    await v.pass(5 * 60e3 + 500);
    await v.sees("5 minutes on", () => document.querySelectorAll("[data-send]").length, 0);
    await v.go("#bullpen/BP-33/reviewer");
    await says(v, "/compact");
    await v.sees("sent again", () => sends[0].state, "taken");
    await v.pass(5 * 60e3 + 500);
    await v.sees("and in the reviewer's", () => document.querySelectorAll("[data-send]").length, 0);
    const f = asks();
    f.repos[0].tasks[0].task.review = { kind: "full", round: 1, verdict: "" };
    const w = await t.open("#bullpen/BP-31/reviewer", { fleet: f });
    await w.focus("[data-reply] input");
    await w.type("yes");
    await w.key("Enter");
    await w.sees("sent", () => sends[0].state, "taken");
    await w.go("#bullpen/BP-31");
    await w.sees("on its card", () => document.querySelectorAll(".card [data-send]").length, 1);
    await w.task("BP-31", { status: "working", ask: false });
    t.is("its card went", await w.count("[data-send]"), 0);
  },

  "A suggested message isn't back in the box a message has emptied, nor taken by Tab, on its way or refused; Retry puts one away too": async (t) => {
    const v = await t.open("#bullpen/BP-34", held({ answer: NO }));
    await v.send("suggestion", "run the tests");
    const faint = () => !document.getElementById("suggest").hidden;
    t.is("suggested", await v.run(faint), true);
    await says(v, "one");
    t.is("on its way", await v.run(faint), false);
    await v.run(() => stage.release());
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.key("Tab");
    t.is("refused, and Tab", [await v.run(faint), (await v.run(box))[0]], [false, ""]);
    await v.send("suggestion", "commit it");
    t.is("another", await v.run(faint), true);
    await v.stage({ holding: "act" });
    await v.click("[data-again=retry]");
    t.is("Retry", await v.run(faint), false);
  },

  "A coordinator's that's typed once its input is empty keeps its mark, and says so": async (t) => {
    const v = await t.open("#bullpen/c4", { stage: { answer: { ok: true, said: "something is half-typed in c4 in bullpen's input: this is typed once it's empty" } } });
    await says(v, "hello");
    const words = "Something is half-typed in c4 in bullpen's input: this is typed once it's empty.";
    await v.sees("waiting", bubbles, [["hello", words, "away"]]);
    t.is("heard", await heard(v), words);
    await v.send("chat", { items: [you("y", "hello")] });
    t.is("typed", [await v.run(mine, "hello"), await v.count("[data-send]")], [1, 0]);
  },

  "One a coordinator's input waits with goes an hour on, or 5 seconds after a later one's item, if its chat never has it": async (t) => {
    const waiting = { ok: true, said: "something is half-typed in c4 in bullpen's input: this is typed once it's empty" };
    const v = await t.open("#bullpen/c4", { clock: true, stage: { answer: waiting } });
    const left = () => document.querySelectorAll("[data-send]").length;
    await says(v, "/compact");
    await v.sees("waiting", () => sends[0].state, "taken");
    await v.pass(50 * 60e3);
    t.is("50 minutes on", await v.run(left), 1);
    await v.pass(11 * 60e3);
    await v.sees("61 minutes on", left, 0);
    await says(v, "/compact");
    await v.sees("waiting again", () => sends[0].state, "taken");
    await v.stage({ answer: { ok: true, said: "typed to c4 in bullpen" } });
    await says(v, "next");
    await v.sees("a later one is sent", () => sends.map((s) => s.state), ["taken", "taken"]);
    await v.send("chat", { items: [{ ...you("n", "next"), at: new Date(NOW + 62 * 60e3).toISOString() }] });
    t.is("its item: the one before may be about to come", await v.run(left), 1);
    await v.pass(5500);
    await v.sees("it isn't", () => [document.querySelectorAll("[data-send]").length, sends.length], [0, 0]);
  },

  "Edit is there as the box is: off with its task closed, on once it isn't, with no event but the snapshot's": async (t) => {
    const v = await t.open("#bullpen/BP-34", held({ answer: NO }));
    await says(v, "one");
    await v.task("BP-34", { status: "done" });
    await v.run(() => stage.release());
    const edit = () => [document.querySelector("[data-again=edit]").disabled, document.getElementById("say").disabled];
    await v.sees("closed", () => !!document.querySelector("[data-again=edit]"), true);
    t.is("closed", await v.run(edit), [true, true]);
    await v.task("BP-34", { status: "working" });
    t.is("working again", await v.run(edit), [false, false]);
    await v.task("BP-34", { status: "done" });
    t.is("closed again", await v.run(edit), [true, true]);
  },

  "A reply to a coordinator's question shows on its card at once, its line empty with the cursor; refused, it has why, Retry and Edit": async (t) => {
    const v = await t.open("#bullpen/BP-31", { fleet: asks(), ...held({ answer: { ok: false, error: "c4 isn't running" } }) });
    const card = () => [...document.querySelectorAll(".card [data-send]")].map((e) => [e.querySelector(".bubble").textContent, e.querySelector(".meta").textContent]);
    const line = () => [document.activeElement.name, document.activeElement.value, document.activeElement.disabled];
    await v.focus("[data-reply] input");
    await v.type("the old");
    await v.key("Enter");
    t.is("at once", [await v.run(card), await v.run(line)], [[["the old", "On its way…"]], ["answer", "", false]]);
    await v.type("since");
    await v.run(() => stage.release());
    await v.sees("refused", card, [["the old", "Not sent: c4 isn't running."]]);
    t.is("heard, and what's typed since", [await heard(v), await v.run(line)], ["Not sent: c4 isn't running.", ["answer", "since", false]]);
    await v.click("[data-again=edit]");
    t.is("edited", [await v.run(card), await v.run(line)], [[], ["answer", "the old since", false]]);
    await v.key("Enter");
    await v.sees("refused again", card, [["the old since", "Not sent: c4 isn't running."]]);
    await v.snapshot(asks("Another question?"));
    await v.send("chat", { items: [{ id: "m", kind: "said", html: "<p>x</p>" }] });
    t.is("its question has gone: it's in the chat", [await v.run(card), await v.count("#col > .unsent")], [[], 1]);
  },

  "A refused reply's Edit is off in >_, however it's come to, and on in the chat": async (t) => {
    const v = await t.open("#bullpen/BP-31", { fleet: asks(), stage: { answer: { ok: false, error: "c4 isn't running" } } });
    await v.focus("[data-reply] input");
    await v.type("the old");
    await v.key("Enter");
    const edit = () => [...document.querySelectorAll("[data-again=edit]")].map((e) => !e.disabled);
    await v.sees("refused", edit, [true]);
    for (const n of [1, 2]) {
      await v.go("#bullpen/BP-31/worker/term");
      t.is(`in >_, from the chat (${n})`, await v.run(edit), [false]);
      await v.go("#bullpen/BP-31");
      t.is("in the chat", [await v.run(edit), await v.count(".card [data-send]")], [[true], 1]);
    }
  },

  "A button of a bubble keeps the keyboard over a redraw, Retry leaves it on its bubble, and a letter typed on there is a letter only then": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: NO } });
    await says(v, "one");
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.focus("[data-again=retry]");
    await v.send("chat", { items: [{ id: "m", kind: "said", html: "<p>x</p>" }] });
    t.is("over a redraw", await v.run(() => document.activeElement.dataset.again), "retry");
    await v.stage({ holding: "act" });
    await v.key("Enter");
    t.is("pressed", [await v.run(() => document.activeElement.dataset.send !== undefined), (await v.posts()).length], [true, 2]);
  },

  "Nothing of it leaves the page, or is too small or too faint, at 320 px": async (t) => {
    const v = await t.open("#bullpen/BP-34", { size: "narrow", stage: { answer: { ok: false, error: "something is half-typed in BP-34's pane: nothing was sent (it would have gone with it)" } } });
    await says(v, "w".repeat(200));
    await v.sees("refused", () => document.querySelector(".unsent .meta").textContent,
      "Something is half-typed in BP-34's pane: nothing was sent (it would have gone with it).");
    t.is("out of it", await v.sideways(), []);
    t.is("small", await v.small(".unsent-b .btn"), []);
    t.is("faint", await v.faint(".unsent"), []);
    const w = await t.open("#bullpen/BP-34", { theme: "dark", stage: { answer: NO } });
    await says(w, "one");
    await w.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    t.is("faint, dark", await w.faint(".unsent"), []);
  },
};
