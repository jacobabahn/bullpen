// Send now (steer.js; docs/web.md, Send now): a queued message's button, ⌘⏎ in the message
// box, and what each says.
"use strict";
const { CHAT, fleet, iso } = require("./data.js");

const DOES = "Send now cuts short what it's writing or reading; a command it's running goes on in the background.";
const WAITS = "Queued: it's taken in after the step it's on";
const queued = (id, text) => ({ id, kind: "queued", text, at: iso(0) });
const gone = (id) => ({ id, kind: "queued", gone: true });
/** The queued bubbles, as [words, what's said of it, its button or "", can it be pressed]. */
const bubbles = () => [...document.querySelectorAll("[data-queued]")].map((e) => {
  const b = e.querySelector("[data-now]");
  return [e.querySelector(".bubble").textContent, e.querySelector(".meta").textContent, b ? b.textContent : "", !!b && !b.disabled];
});
const heard = (v) => v.text("#heard-send");
const open = (t, at = "#bullpen/BP-34", more = {}) => t.open(at, { chat: [...CHAT, queued("q", "x  y")], ...more });
const says = async (v, text, key = "Enter") => {
  await v.p.fill("#say", text);
  await v.key(key);
};

module.exports = {
  "A queued message says so, what Send now does, and is sent now by its button, with nothing typed again; a coordinator's too": async (t) => {
    for (const [at, agent] of [["#bullpen/BP-34", "bullpen/BP-34"], ["#bullpen/c4", "bullpen/c4"]]) {
      const v = await open(t, at, { stage: { holding: "act", answer: { ok: true, said: "sent to it now" } } });
      t.is(`${at}: queued`, await v.run(bubbles), [["x  y", WAITS, "Send now", true]]);
      t.is("what it does", (await v.text("[data-queued]")).includes(DOES), true);
      await v.run(() => { for (const b of [1, 2]) document.querySelector("[data-now]").click(); });
      t.is("on its way", [await v.posts(), await v.run(bubbles)], [[`${agent}/now {"text":"x  y","others":0}`], [["x  y", WAITS, "Sending…", false]]]);
      await v.run(() => stage.release());
      await v.sees("heard", () => document.getElementById("heard-send").textContent, "Sent to it now.");
      t.is("posted once", (await v.posts()).length, 1);
      await v.send("chat", { items: [gone("q"), { id: "y", kind: "you", text: "x  y", at: iso(0) }] });
      t.is("taken in", await v.count("[data-queued]"), 0);
    }
  },

  "Several queued: each button says all of them go, and how many is sent with it; what's queued since isn't sent unasked": async (t) => {
    const v = await open(t, "#bullpen/BP-34", { chat: [...CHAT, queued("q", "one"), queued("r", "two"), queued("s", "three")] });
    t.is("each", (await v.run(bubbles)).map((b) => b[2]), Array(3).fill("Send all 3 now"));
    t.is("what it does is said once", (await v.text("#col")).split(DOES).length, 2);
    await v.click("[data-now=r]");
    t.is("posted", await v.posts(), ['bullpen/BP-34/now {"text":"two","others":2}']);
  },

  "One not sent now stays queued and says why, and can be pressed again; an answer that's lost says it isn't known": async (t) => {
    const why = "not sent now, so it's still queued for BP-34: it's at a prompt, which comes first";
    const v = await open(t, "#bullpen/BP-34", { stage: { answer: { ok: false, error: why } } });
    const said = `N${why.slice(1)}.`;
    await v.click("[data-now]");
    await v.sees("why", bubbles, [["x  y", said, "Send now", true]]);
    t.is("heard", await heard(v), said);
    await v.stage({ answer: null });
    await v.click("[data-now]");
    const lost = "The server's answer didn't come, so it isn't known whether it was sent now.";
    await v.sees("lost", bubbles, [["x  y", lost, "Send now", true]]);
    await v.stage({ answer: { ok: true, said: "queued for BP-34: its key was pressed, and it's still there" } });
    await v.click("[data-now]");
    await v.sees("pressed, still there", bubbles, [["x  y", "Queued for BP-34: its key was pressed, and it's still there.", "Send now", true]]);
    await v.settle();
    t.is("never by itself", (await v.posts()).length, 3);
  },

  "Pressed again when it isn't known, it's the same POST, by its ID; once it's answered, another": async (t) => {
    const v = await open(t, "#bullpen/BP-34", { stage: { answer: null } });
    const press = async (n, answer) => {
      await v.stage({ answer });
      await v.click("[data-now]");
      await v.sees(`press ${n}`, (c) => stage.ids.length === c && ![...steers.values()].some((s) => s.going), true, n);
    };
    await press(1, null);
    await press(2, 502);
    await press(3, { ok: false, error: "not sent now" });
    await press(4, { ok: false, error: "not sent now" });
    t.is("IDs", await v.run(() => stage.ids.map((x) => stage.ids.indexOf(x))), [0, 0, 0, 3]);
  },

  "A press with no answer in a minute isn't known, and what waited behind it goes": async (t) => {
    const v = await open(t, "#bullpen/BP-34", { clock: true, stage: { holding: "act" } });
    await v.click("[data-now]");
    await says(v, "next");
    await v.pass(59e3);
    t.is("not yet", [(await v.posts()).length, (await v.run(bubbles))[0][2]], [1, "Sending…"]);
    await v.pass(2e3);
    const lost = "The server's answer didn't come, so it isn't known whether it was sent now.";
    await v.sees("the message goes", () => stage.posts.slice(1), ['bullpen/BP-34/tell {"text":"next"}']);
    t.is("said", (await v.run(bubbles))[0].slice(0, 3), ["x  y", lost, "Send now"]);
  },

  "What's said of one that went isn't said of the next": async (t) => {
    const v = await open(t, "#bullpen/BP-34", { stage: { answer: { ok: false, error: "no" } } });
    await v.click("[data-now]");
    await v.sees("why", () => document.querySelector("[data-queued] .meta").textContent, "No.");
    await v.send("chat", { items: [gone("q"), queued("r", "x  y")] });
    t.is("another", await v.run(bubbles), [["x  y", WAITS, "Send now", true]]);
  },

  "A message sent meanwhile waits for the press, and a press for a message on its way": async (t) => {
    const v = await open(t, "#bullpen/BP-34", { stage: { holding: "act", answer: { ok: true, said: "sent to BP-34 now" } } });
    await v.click("[data-now]");
    await says(v, "next");
    t.is("the press alone", (await v.posts()).length, 1);
    await v.run(() => stage.one());
    await v.sees("then the message", () => stage.posts.slice(1), ['bullpen/BP-34/tell {"text":"next"}']);
    t.is("a press waits", await v.run(bubbles), [["x  y", WAITS, "Send now", false]]);
    await v.run(() => stage.release());
    await v.sees("and then can be made", bubbles, [["x  y", WAITS, "Send now", true]]);
  },

  "⌘⏎ and ctrl+⏎ in the box send now, ⏎ doesn't, and shift+⏎ is still a line": async (t) => {
    for (const at of ["#bullpen/BP-34", "#bullpen/c4", "#bullpen/BP-34/term", "#bullpen/BP-33/reviewer"]) {
      const v = await t.open(at, { stage: { answer: { ok: true, said: "sent to it, and taken in now" } } });
      const to = at.slice(1).split("/").slice(0, 2).join("/");
      for (const [key, more] of [["Meta+Enter", ',"now":true,"others":0'], ["Control+Enter", ',"now":true,"others":0'], ["Enter", ""]]) {
        await says(v, key, key);
        await v.sees(`${at} ${key}`, () => stage.posts.splice(0), [`${to}/tell {"text":"${key}"${more}}`]);
        await v.sees("answered", () => sends.some((s) => s.state !== "taken"), false);
      }
      await says(v, "a", "Shift+Enter");
      t.is("a line", [await v.run(() => document.getElementById("say").value), (await v.posts()).length], ["a\n", 0]);
    }
  },

  "⌘⏎ does nothing outside the box: not on a row, a button, a reply line, ⌘K or a question": async (t) => {
    const f = fleet();
    Object.assign(f.repos[0].tasks[0].task, { ask: true, why: "Which folder?" });
    const v = await t.open("#bullpen/BP-31", { fleet: f });
    for (const key of ["Meta+Enter", "Control+Enter"]) {
      await v.p.fill("[data-reply] input", "yes");
      await v.focus("[data-reply] input");
      await v.key(key);
      await v.focus("#groups [data-k]");
      await v.key(key);
      await v.focus("#help");
      await v.key(key);
      await v.run(() => document.activeElement.blur());
      await v.key(key, "Meta+k");
      await v.type("BP-26");
      await v.key(key);
      t.is(`${key} in ⌘K`, await v.run(() => [pal.on, location.hash]), [true, "#bullpen/BP-31"]);
      await v.key("Escape");
      t.is(key, [await v.posts(), await v.run(() => listEl.classList.contains("on")), await v.run(() => document.querySelector("[data-reply] input").value)], [[], false, "yes"]);
    }
    const w = await t.open("#bullpen/BP-26");
    await w.key("d");
    if (await w.run(() => !!act.confirm)) await w.key("Meta+Enter", "Control+Enter");
    t.is("a question", await w.posts(), []);
  },

  "One sent now that's still queued says why on its bubble, with Send now, and no Retry that would send it twice": async (t) => {
    const said = "queued for BP-34, not sent now: another message is queued in its pane, and it would go too";
    const v = await t.open("#bullpen/BP-34", { stage: { answer: { ok: true, said } } });
    await says(v, "x", "Meta+Enter");
    await v.sees("said", () => [...document.querySelectorAll("[data-send] .meta")].map((e) => e.textContent), [`Q${said.slice(1)}.`]);
    await v.send("chat", { items: [queued("p", "by hand"), queued("q", "x")] });
    t.is("its item", await v.run(bubbles), [["by hand", WAITS, "Send all 2 now", true], ["x", `Q${said.slice(1)}.`, "Send all 2 now", true]]);
    t.is("no Retry", [await v.count("[data-again]"), await v.count("[data-send]")], [0, 0]);
    t.is("nothing of theirs was sent", (await v.posts()).length, 1);
    await v.send("chat", { items: [gone("q"), gone("p")] });
    t.is("between", await v.run(() => document.querySelector("[data-send] .meta").textContent.startsWith("Queued")), false);
  },

  "⌘⏎ sends along what's queued from this page, and not what was queued by hand in the pane": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [...CHAT, queued("h", "by hand")], stage: { answer: { ok: true, said: "sent to BP-34" } } });
    await says(v, "one");
    await v.sees("sent", () => sends.at(-1).state, "taken");
    await v.send("chat", { items: [queued("q", "one")] });
    await says(v, "two", "Meta+Enter");
    t.is("the one from here", (await v.posts()).at(-1), 'bullpen/BP-34/tell {"text":"two","now":true,"others":1}');
    await v.sees("sent too", () => sends.at(-1).state, "taken");
    await v.send("chat", { items: [gone("q")] });
    await says(v, "three", "Meta+Enter");
    t.is("once it's taken in, none", (await v.posts()).at(-1), 'bullpen/BP-34/tell {"text":"three","now":true,"others":0}');
  },

  "Retry of one that wasn't sent now sends it now": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: { ok: false, error: "BP-34's agent is at a prompt" } } });
    await says(v, "x", "Meta+Enter");
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.click("[data-again=retry]");
    t.is("again", await v.posts(), Array(2).fill('bullpen/BP-34/tell {"text":"x","now":true,"others":0}'));
  },

  "In >_ what's queued is over the box, with Send now; in a reviewer's chat what's queued there has none": async (t) => {
    const v = await open(t, "#bullpen/BP-34/term");
    t.is(">_", [await v.run(bubbles), await v.count("#sends [data-now]")], [[["x  y", WAITS, "Send now", true]], 1]);
    await v.click("[data-now]");
    t.is("posted", await v.posts(), ['bullpen/BP-34/now {"text":"x  y","others":0}']);
    await v.send("chat", { items: [gone("q")] });
    t.is("taken in", await v.count("#sends [data-queued]"), 0);
    const w = await open(t, "#bullpen/BP-33/reviewer");
    t.is("a reviewer's", await w.run(bubbles), [["x  y", WAITS, "", false]]);
  },

  "Its button keeps the keyboard over a redraw, and leaves it on the bubble once pressed": async (t) => {
    const v = await open(t, "#bullpen/BP-34", { stage: { holding: "act" } });
    await v.focus("[data-now]");
    await v.send("chat", { items: [{ id: "m", kind: "said", html: "<p>x</p>" }] });
    t.is("redrawn", await v.run(() => document.activeElement.dataset.now), "q");
    await v.key("Enter");
    t.is("pressed", [await v.run(() => document.activeElement.dataset.queued), (await v.posts()).length], ["q", 1]);
  },

  "The box says what ⏎ and ⌘⏎ do while the agent works, and Send now is off for a closed task": async (t) => {
    const v = await open(t);
    const words = () => document.getElementById("hint").textContent;
    t.is("working", (await v.run(words)).endsWith("It's working: ⏎ queues it, ⌘⏎ (or ctrl+⏎) sends it now, cutting short what it writes or reads."), true);
    await v.task("BP-34", { status: "review" });
    t.is("not working", (await v.run(words)).includes("⌘⏎"), false);
    await v.task("BP-34", { status: "done" });
    await v.send("chat", { items: [{ id: "m", kind: "said", html: "<p>x</p>" }] });
    t.is("closed", await v.run(bubbles), [["x  y", WAITS, "Send now", false]]);
  },

  "On a phone Send now is at least 44 px, and nothing scrolls sideways": async (t) => {
    for (const size of ["phone", "narrow"]) {
      for (const at of ["#bullpen/BP-34", "#bullpen/BP-34/term"]) {
        const v = await open(t, at, { size, chat: [...CHAT, queued("q", "one"), queued("r", "a longer one, that wraps on a phone's screen, and then goes on")] });
        const small = () => [...document.querySelectorAll("[data-now]")].filter((b) => b.offsetHeight < 44 || b.offsetWidth < 44).length;
        t.is(`${size} ${at}`, [await v.run(small), await v.count("[data-now]"), await v.run(() => document.documentElement.scrollWidth <= innerWidth)], [0, 2, true]);
      }
    }
  },
};
