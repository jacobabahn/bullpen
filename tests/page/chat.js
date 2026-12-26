// A thread's chat and what's typed and pressed in it: its items, reading it and its stream,
// the cards that ask, the composer, the Diff and Tour drawers, and the pane's screen (>_).
"use strict";
const { NOW, CHAT, fleet, iso, withChief } = require("./data.js");
const { known } = require("./lib.js");

const PROMPT = { who: "worker", id: "p1", question: "Do you want to proceed?", asked: ["Bash command", "rm -r build/cache", "Clear it"], review: false, draft: false,
  options: [{ key: "1", label: "Yes" }, { key: "2", label: "No, and tell Claude what to do differently" }] };
const QUESTIONS = { id: "q", kind: "question", at: iso(5), questions: [
  { header: "Folder", question: "Which folder?", options: [{ label: "The old", description: "Keep it" }, { label: "The new" }] },
  { header: "Tests", question: "Which tests?", multiSelect: true, options: [{ label: "Unit" }, { label: "Browser" }] }] };
const asks = () => {
  const f = fleet();
  Object.assign(f.repos[0].tasks[0].task, { ask: true, why: "Which folder?" });
  return f;
};
const items = (...more) => [...CHAT, ...more];
const TESTS = { id: "q2", kind: "question", at: iso(5), questions: [
  { header: "Tests", question: "Which tests?", multiSelect: true, options: [{ label: "Unit" }, { label: "Browser" }, { label: "Lint" }] }] };
const SEVERAL = { ...PROMPT, id: "m1", question: "Which tests?", asked: [], several: true, checked: [],
  options: [{ key: "1", label: "Unit" }, { key: "2", label: "Browser" }, { key: "3", label: "Lint" }] };
const AGY = { reset: true, agent: { title: "", who: "worker", agy: true }, cursor: 5, transcript: "u", source: "recorded" };

async function agyAsks(t, prompt, opt = {}) {
  const v = await t.open("#bullpen/BP-31", { chat: items(TESTS), ...opt });
  await v.send("chat", { ...AGY, items: items(TESTS) });
  await v.send("prompt", prompt);
  return v;
}
const checks = () => [...document.querySelectorAll(".card .opts .opt")].map((e) => (e.disabled ? "disabled " : "") + e.getAttribute("aria-pressed"));
const submit = () => {
  const b = [...document.querySelectorAll(".card .card-f button")].find((e) => e.textContent === "Submit");
  return b ? (b.disabled ? "disabled" : "enabled") : "none";
};
const severalCard = () => [[...document.querySelectorAll(".card .opts .opt")].map((e) => (e.disabled ? "disabled " : "") + e.getAttribute("aria-pressed")),
  document.querySelector(".card .card-f .btn").disabled ? "disabled" : "enabled", document.querySelector(".card .card-f span").textContent,
  (document.querySelector(".card .bad") || {}).textContent];
const hint = (v) => v.run(() => my(laneNow(), "hint").textContent);
const WIDE = { width: 1600, height: 900 };

/** The brief's pill is as it should be. */
const LONG_BRIEF = "BP-256.a-rather-long-brief-file-name-that-goes-on-and-on-for-longer-than-any.full.md", YEAR = iso(60 * 24 * 300);
async function pill(t, size, file, at) {
  const v = await t.open("#bullpen/BP-26", { size, chat: [{ id: "0", kind: "brief", at, file }, ...CHAT.slice(1)] });
  t.is(`${file} of ${at}, ${size}`, await v.run(() => {
    const el = document.querySelector(".brief"), kids = [...el.children], box = el.getBoundingClientRect();
    return { tall: el.offsetHeight > 37, cut: kids.filter((x) => x.scrollWidth > x.clientWidth + 1 && !x.matches(".file, svg")).length,
      out: box.right > innerWidth || kids.some((x) => x.getBoundingClientRect().right > box.right), icon: kids[0].getBoundingClientRect().width };
  }), { tall: false, cut: 0, out: false, icon: 14 });
}

// Each rule, and its check.
module.exports = {
  // ---------- items ----------
  "Everything but what the server escaped goes in as text": async (t) => {
    const bad = "<img src=x onerror=\"window.ran=1\"><b>bold</b>";
    const v = await t.open("#bullpen/BP-34", { chat: [
      { id: "1", kind: "you", at: iso(9), text: bad }, { id: "2", kind: "news", at: iso(9), text: bad }, { id: "3", kind: "said", at: iso(9), text: bad },
      { id: "4", kind: "error", text: bad }, { id: "5", kind: "tools", summary: bad, calls: [{ name: bad, what: bad, state: "failed", error: bad, tail: bad }] },
      { id: "6", kind: "queued", text: bad }, { id: "7", kind: "coordinator", at: iso(8), text: bad }, { id: "8", kind: "brief", file: bad, at: iso(9) },
      { id: "9", kind: "said", html: "<p><b>the server's</b></p>" }] });
    await v.send("prompt", { ...PROMPT, question: bad, asked: [bad, bad], options: [{ key: "1", label: bad }] });
    await v.click(".tools > button");
    t.is("elements in the column", await v.run(() => [document.querySelectorAll("#col img").length, [...document.querySelectorAll("#col b")].map((e) => e.textContent),
      window.ran]), [0, ["the server's"], undefined]);
    t.is("its text is there", await v.run((x) => document.getElementById("col").textContent.split(x).length > 8, bad), true);
  },

  "A chat event's items go in by their ID: a changed one in its place, a new one at the end, a queued one that's gone away": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [{ id: "a", kind: "said", html: "<p>one</p>" }, { id: "q", kind: "queued", text: "wait" },
      { id: "b", kind: "said", html: "<p>two</p>" }] });
    await v.send("chat", { items: [{ id: "a", kind: "said", html: "<p>ONE</p>" }, { id: "q", kind: "queued", gone: true },
      { id: "c", kind: "said", html: "<p>three</p>" }], cursor: 90, transcript: "t" });
    t.is("the column", await v.run(() => [...document.querySelectorAll("#col > *")].map((e) => e.textContent)), ["ONE", "two", "three"]);
    await v.send("chat", { reset: true, items: [{ id: "z", kind: "said", html: "<p>anew</p>" }], cursor: 5, transcript: "u", source: "title" });
    t.is("a reset draws it anew", await v.run(() => [...document.querySelectorAll("#col > *")].map((e) => e.textContent)),
      ["anew", "Found by its title, so this may be an earlier conversation."]);
  },

  "A chat at its end stays there as more comes, one scrolled up stays where it is": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    t.is("opened", await v.atEnd(), true);
    const more = (id) => v.send("chat", { items: [{ id, kind: "said", html: "<p>More of it, on a line.</p>".repeat(8) }] });
    await more("m1");
    t.is("at its end", await v.atEnd(), true);
    await v.run(() => { document.getElementById("scroll").scrollTop = 40; });
    await more("m2");
    t.is("scrolled up", await v.run(() => document.getElementById("scroll").scrollTop), 40);
  },

  "A run of tool calls opens on a click, and stays open over a redraw": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    const open = () => [getComputedStyle(document.querySelector(".tools .calls")).display !== "none",
      document.querySelector(".tools > button").getAttribute("aria-expanded")];
    t.is("closed", await v.run(open), [false, "false"]);
    const tails = () => [...document.querySelectorAll(".tools .call .out")].map((e) => e.textContent);
    const update = (tail) => v.send("chat", { items: [{ id: "tools", kind: "tools", calls: [{ name: "Bash", tail }] }] });
    t.is("no hidden calls drawn", await v.count(".tools .call"), 0);
    await update("first");
    await v.click(".tools > button");
    t.is("open", await v.run(open), [true, "true"]);
    t.is("latest output", await v.run(tails), ["first"]);
    await v.click(".tools > button");
    await v.click(".tools > button");
    t.is("only once on reopening", await v.run(tails), ["first"]);
    await update("second");
    t.is("over a redraw", await v.run(open), [true, "true"]);
    t.is("updated while open", await v.run(tails), ["second"]);
  },

  "Earlier puts the items before in front, and the place stays": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { more: true,
      earlier: [{ id: "e1", kind: "said", html: "<p>Earlier still.</p>".repeat(20) }, { id: "brief", kind: "brief" }] } });
    const before = await v.run(() => {
      document.getElementById("scroll").scrollTop = 0;
      return document.querySelector("#col .brief").getBoundingClientRect().top;
    });
    await v.run(() => document.getElementById("earlier").click());
    await v.sees("there, once each, with no more to ask for",
      () => [document.querySelectorAll("#col .brief").length, document.querySelector("#col").textContent.startsWith("Earlier still."),
      !!document.getElementById("earlier")], [1, true, false]);
    const moved = await v.run(() => document.querySelector("#col .brief").getBoundingClientRect().top) - before;
    t.is(`what was first is where it was (it moved ${moved} px)`, Math.abs(moved) <= 1, true);
  },

  "The brief's pill is one line, and only its file's name is cut": async (t) => {
    for (const size of ["wide", "phone", "narrow"]) {
      for (const [file, at] of [["BP-26.full.md", iso(25)], [LONG_BRIEF, size === "narrow" ? iso(25) : YEAR]]) await pill(t, size, file, at);
    }
  },

  "The brief's pill holds its date at 320 px too": known("L47", (t) => pill(t, "narrow", "BP-26.full.md", YEAR)),

  "A paste is folded to its line count, and the dividers and an error (in red) are lines of their own": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [
      { id: "1", kind: "you", at: iso(9), parts: [{ text: "See " }, { pasted: "first\nsecond\nthird", lines: 3 }] },
        { id: "2", kind: "you", at: iso(9), parts: [{ pasted: "one", lines: 1 }] },
      { id: "3", kind: "worked", text: "Worked for 4 min 38 s" }, { id: "4", kind: "compacted", text: "Conversation compacted" },
        { id: "5", kind: "interrupted", text: "Interrupted" },
      { id: "6", kind: "error", text: "API error" }] });
    t.is("the pastes", await v.run(() => [...document.querySelectorAll(".paste b")].map((e) => e.textContent)), ["Pasted text, 3 lines", "Pasted text, 1 line"]);
    t.is("the rest of a paste isn't there", (await v.text("#col")).includes("second"), false);
    t.is("the dividers", await v.run(() => [...document.querySelectorAll("#col .sysline")].map((e) => e.textContent)),
      ["Worked for 4 min 38 s", "Conversation compacted", "Interrupted"]);
    t.is("the error", [await v.text("#col .errline"), await v.run(() => { const [r, g,
      b] = getComputedStyle(document.querySelector(".errline")).color.match(/\d+/g).map(Number); return r > 2 * g && r > 2 * b; })], ["API error", true]);
  },

  "A task named in bullpen's news is a link to it": async (t) => {
    const v = await t.open("#bullpen/c4", { chat: [{ id: "n", kind: "news", at: iso(3), task: "BP-33", text: "BP-33 is in review\nmore" }] });
    await v.click("#col .news a");
    await v.sees("opened", () => location.hash, "#bullpen/BP-33");
  },

  // ---------- reading it ----------
  "A chat that isn't served, or isn't there, says so": async (t) => {
    for (const [how, says] of [[{ chatStatus: 404 }, "Chat isn't served yet"], [{ source: "none", chat: [] }, "No chat to show"],
      [{ chatStatus: 500 }, "This chat can't be readNo."]]) {
      const v = await t.open("#bullpen/BP-34", { stage: how });
      t.is(JSON.stringify(how), (await v.text("#col")).startsWith(says), true);
    }
  },

  "The stream goes on from where the chat was read to; >_ opens it with the screen, and the snapshot's stream is there while a chat is being read": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { holding: "chat" } });
    t.is("a stream before the chat", await v.run(() => [stage.opened.length, stage.streams.size]), [1, 1]);
    await v.run(() => stage.release());
    await v.sees("then the chat's, and only that", () => [stage.opened.at(-1).split("?")[1].split("&").slice(0, 4), stage.streams.size],
      [["watch=bullpen/BP-34/worker", "cursor=70", "transcript=t", "source=recorded"], 1]);
    await v.go("#bullpen/BP-34/term");
    await v.sees(">_", () => [stage.opened.at(-1).includes("&screen=1&cursor=70"), stage.streams.size, stage.reads.length], [true, 1, 1]);
  },

  "A chat the server doesn't answer for is read again every 3 seconds, no sooner, its error shown meanwhile": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true, stage: { chatStatus: 502 } });
    await v.sees("its error", () => lanes.main.chat.state, "error");
    await v.pass(2500);
    t.is("not yet", await v.run(() => stage.reads.length), 1);
    await v.stage({ holding: "chat" });
    await v.pass(700);
    t.is("read again", await v.run(() => stage.reads.length), 2);
    await v.send("prompt", null);
    t.is("the error stays while it's read", (await v.text("#col")).startsWith("This chat can't be read"), true);
    await v.stage({ chatStatus: 200 });
    await v.run(() => stage.release());
    await v.sees("there", () => document.getElementById("col").textContent.includes("THE LAST WORDS"), true);
    await v.pass(4000);
    t.is("and read no more", await v.run(() => stage.reads.length), 2);
  },

  "A chat the stream brought while it couldn't be read stays, and isn't read again": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true, stage: { chatStatus: 502 } });
    await v.sees("its error", () => lanes.main.chat.state, "error");
    await v.send("chat", { reset: true, items: CHAT, cursor: 5, transcript: "t", source: "recorded" });
    await v.pass(4000);
    t.is("read once, shown", await v.run(() => [stage.reads.length, lanes.main.chat.state, document.getElementById("col").textContent.includes("THE LAST WORDS")]), [1, "ok", true]);
  },

  "A stream quiet for 40 seconds, or one the server refused, is opened again from the last event heard": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await v.sees("its stream", () => stage.opened.length, 2);
    await v.pass(39000);
    t.is("a ping 39 seconds on", await v.run(() => stage.opened.length), 2);
    await v.send("ping", {});
    await v.pass(39000);
    t.is("heard, so kept", await v.run(() => stage.opened.length), 2);
    await v.pass(12000);
    t.is("then opened again", await v.run(() => [stage.opened.length, stage.opened.at(-1).endsWith("&last=1.1")]), [3, true]);
    await v.run(() => { const s = [...stage.streams][0]; s.close(); s.onerror(); });
    await v.pass(3100);
    t.is("refused: 3 seconds after", await v.run(() => stage.opened.length), 4);
  },

  "The stream is opened again when the page is seen after 5 seconds hidden, sooner only if it had dropped, and when it's back online": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await v.sees("its stream", () => stage.opened.length, 2);
    const hide = async (ms) => {
      const say = (hidden) => v.run((x) => {
        Object.defineProperty(document, "hidden", { configurable: true, get: () => x });
        document.dispatchEvent(new Event("visibilitychange"));
      }, hidden);
      await say(true);
      await v.pass(ms);
      await say(false);
    };
    const opened = (n, what) => v.run(() => stage.opened.length).then((was) => t.is(what, was, n));
    await hide(4000);
    await opened(2, "hidden 4 seconds");
    await hide(5500);
    await opened(3, "hidden 5.5 seconds");
    await v.pass(100);
    await v.run(() => { [...stage.streams][0].readyState = 0; });
    await hide(1000);
    await opened(4, "hidden a second, dropped");
    await v.run(() => window.dispatchEvent(new Event("online")));
    await opened(5, "back online");
  },

  // ---------- the cards ----------
  "A permission prompt is a card: a press posts its key with the prompt's ID, once, and the card goes with the prompt": async (t) => {
    const v = await t.open("#bullpen/BP-31", { stage: { holding: "act" } });
    await v.send("prompt", PROMPT);
    t.is("its words", await v.run(() => [document.querySelector(".card .q").textContent, document.querySelector(".card .card-cmd code").textContent,
      document.querySelector(".card [data-view=term]").getAttribute("href")]), [PROMPT.question, "rm -r build/cache", "#bullpen/BP-31/term"]);
    t.is("nothing's typed into it", (await hint(v)).includes("Answer the card above first"), true);
    await v.click(".card .opt");
    t.is("the options while it's sent", await v.run(() => [...document.querySelectorAll(".card .opt")].every((e) => e.disabled)), true);
    await v.run(() => { document.querySelector(".card .opt").click(); stage.release(); });
    await v.sees("posted", () => stage.posts, ['bullpen/BP-31/answer {"key":"1","prompt":"p1"}']);
    await v.send("prompt", null);
    t.is("gone", await v.count(".card"), 0);
  },

  "A prompt's Bash command is a terminal's band, $ and the command with what it's for under it; a ⚠ line is a red band right under it; another kind's lines have no $": async (t) => {
    const v = await t.open("#bullpen/BP-31");
    const band = () => {
      const run = document.querySelector(".card .card-run"), warn = [...document.querySelectorAll(".card .card-warn")];
      return { what: document.querySelector(".card .card-step").textContent, $: [...run.querySelectorAll(".ps")].map((e) => e.textContent),
        command: run.querySelector("code").textContent, desc: (run.querySelector(".card-desc") || {}).textContent, warn: warn.map((e) => e.textContent),
        under: warn.map((e) => e.previousElementSibling.className), next: run.nextElementSibling.className };
    };
    await v.send("prompt", { ...PROMPT, asked: ["Bash command", "rm -rf ../BP-28/target", "~/.cache/screens", "Clear the old build", "⚠ rm -rf reaches outside the working directory"] });
    t.is("a risky one", await v.run(band), { what: "Bash command", $: ["$"], command: "rm -rf ../BP-28/target\n~/.cache/screens", desc: "Clear the old build",
      warn: ["rm -rf reaches outside the working directory"], under: ["card-cmd bash"], next: "q" });
    await v.send("prompt", { ...PROMPT, id: "p2" });
    t.is("no ⚠, no red band", [await v.count(".card .card-warn"), await v.text(".card .card-desc")], [0, "Clear it"]);
    await v.send("prompt", { ...PROMPT, id: "p3", asked: ["Edit file", "web/src/page/cards.js", "Rename a card"] });
    t.is("another kind", await v.run(band), { what: "Edit file", $: [], command: "web/src/page/cards.js\nRename a card", desc: undefined, warn: [], under: [], next: "q" });
  },

  "A refused press is said with the prompt there now; one answered after its prompt went is a toast, not the next prompt's": async (t) => {
    const no = { answer: { ok: false, error: "The prompt changed: nothing was sent" } };
    let v = await t.open("#bullpen/BP-31", { stage: no });
    await v.send("prompt", PROMPT);
    await v.click(".card .opt");
    await v.sees("on the card", () => document.querySelector(".card .bad") && document.querySelector(".card .bad").textContent,
      "The prompt changed. This is the prompt there now.");
    v = await t.open("#bullpen/BP-31", { stage: { ...no, holding: "act" } });
    await v.send("prompt", PROMPT);
    await v.click(".card .opt");
    await v.send("prompt", null);
    await v.send("prompt", { ...PROMPT, id: "p2" });
    await v.run(() => stage.release());
    await v.sees("a toast", () => [document.getElementById("toast").textContent, document.querySelectorAll(".card .bad").length],
      ["The prompt changed: nothing was sent", 0]);
  },

  "After “No, and tell Claude what to do differently” the composer asks what to do instead": async (t) => {
    const v = await t.open("#bullpen/BP-31");
    await v.send("prompt", PROMPT);
    await v.click(".card .opt:nth-child(2)");
    await v.sees("its placeholder", () => document.getElementById("say").placeholder, "Tell it what to do instead");
  },

  "A prompt of the task's other agent is a line to that chat, with nothing to press": async (t) => {
    const v = await t.open("#bullpen/BP-33");
    await v.send("prompt", { ...PROMPT, who: "reviewer" });
    t.is("the line", [await v.count(".card"), await v.run(() => document.querySelector(".warnline a").getAttribute("href"))], [0, "#bullpen/BP-33/reviewer"]);
  },

  "An AskUserQuestion's options are pressed for the question on the screen only; several to choose from stay the pane's; then its review": async (t) => {
    const v = await t.open("#bullpen/BP-31", { chat: items(QUESTIONS) });
    const can = () => [...document.querySelectorAll(".card [data-press]:not(:disabled)")].map((e) => [e.dataset.press, e.dataset.prompt]);
    t.is("before its screen shows it", await v.run(can), []);
    await v.send("prompt", { ...PROMPT, id: "s1", question: "Which folder?", asked: [],
      options: [{ key: "1", label: "The old" }, { key: "2", label: "The new" }, { key: "3", label: "Type something" }] });
    t.is("the first", [await v.run(can), await v.count(".card")], [[["1", "s1"], ["2", "s1"]], 1]);
    await v.send("prompt", { ...PROMPT, id: "s2", question: "Which tests?", asked: [], options: [{ key: "1", label: "Unit" }, { key: "2", label: "Browser" }] });
    t.is("several", [await v.run(can), (await v.text(".card")).includes("answer this one in its pane")], [[], true]);
    await v.send("prompt", { ...PROMPT, id: "s3", question: "Ready?", review: true, options: [{ key: "1", label: "Submit answers" }, { key: "2", label: "Cancel" }] });
    t.is("its review", await v.run(can), [["1", "s3"], ["2", "s3"]]);
    await v.send("prompt", null);
    await v.send("chat", { items: [{ ...QUESTIONS, answers: { "Which folder?": "The new", "Which tests?": "Unit, Browser" } }] });
    t.is("answered, a line a question", [await v.run(can), await v.run(() => [...document.querySelectorAll(".card .card-done div")].map((e) => e.textContent))],
      [[], ["FolderThe new", "TestsUnit, Browser"]]);
  },

  "An Antigravity agent's ask_question is called that, and one with several answers waits for its pane to show it, as Claude Code's does": async (t) => {
    const one = { ...QUESTIONS, questions: [QUESTIONS.questions[1]] };
    const v = await t.open("#bullpen/BP-31", { chat: items(one) });
    const said = () => [document.querySelector(".card .card-step").title, document.querySelector(".card .card-f").textContent];
    t.is("Claude Code's", await v.run(said), ["AskUserQuestion, from the transcript", "Waiting for its pane to show the question…"]);
    await v.send("chat", { ...AGY, items: items(one) });
    t.is("Antigravity's", await v.run(said), ["ask_question, from the transcript", "Waiting for its pane to show the question…"]);
  },

  "An OpenCode agent's question says it's from its session, and one with several answers has its options to check, as Antigravity's has": async (t) => {
    const one = { ...QUESTIONS, questions: [QUESTIONS.questions[1]] };
    const v = await t.open("#bullpen/BP-31", { chat: items(one) });
    const OPENCODE = { ...AGY, agent: { title: "", who: "worker", opencode: true } };
    await v.send("chat", { ...OPENCODE, items: items(one) });
    t.is("its session's", await v.run(() => document.querySelector(".card .card-step").title), "question, from its session");
    await v.send("chat", { ...OPENCODE, items: items(TESTS) });
    await v.send("prompt", { ...SEVERAL, checked: ["2"] });
    t.is("to check", [await v.run(checks), await v.run(submit)], [["false", "true", "false"], "enabled"]);
  },

  "An Antigravity question where several may be chosen has its options to check, as its pane has them checked, and nothing is sent by checking": async (t) => {
    const v = await agyAsks(t, { ...SEVERAL, checked: ["2"] });
    t.is("as its pane has them", [await v.run(checks), await v.count(".card [data-press]:not(.btn)")], [["false", "true", "false"], 0]);
    t.is("nothing says to answer it in its pane", (await v.text(".card")).includes("answer this one in its pane"), false);
    await v.click(".card .opt:nth-child(3)");
    await v.click(".card .opt:nth-child(2)");
    t.is("checked and unchecked", [await v.run(checks), await v.posts()], [["false", "false", "true"], []]);
  },

  "Submit sends the options checked, by their keys in the options' order, with the prompt's ID": async (t) => {
    const v = await agyAsks(t, SEVERAL);
    await v.click(".card .opt:nth-child(3)");
    await v.click(".card .opt:nth-child(1)");
    await v.click(".card .card-f .btn");
    await v.sees("posted", () => stage.posts, ['bullpen/BP-31/answer {"key":"1,3","prompt":"m1"}']);
  },

  "Submit with nothing checked can't be pressed": async (t) => {
    const v = await agyAsks(t, SEVERAL);
    t.is("none checked", await v.run(submit), "disabled");
    await v.click(".card .opt:nth-child(2)");
    t.is("one", await v.run(submit), "enabled");
    await v.click(".card .opt:nth-child(2)");
    t.is("none again", await v.run(submit), "disabled");
    await v.click(".card .card-f .btn", { force: true });
    t.is("nothing sent", await v.posts(), []);
  },

  "What's checked on the card is kept for its prompt as its pane's screen is read again, and another prompt starts from its own": async (t) => {
    const v = await agyAsks(t, SEVERAL);
    await v.click(".card .opt:nth-child(1)");
    await v.send("prompt", { ...SEVERAL, checked: ["3"], draft: true });
    t.is("the same prompt", await v.run(checks), ["true", "false", "false"]);
    await v.send("prompt", { ...SEVERAL, id: "m2", checked: ["3"] });
    t.is("another", await v.run(checks), ["false", "false", "true"]);
  },

  "Submitted, the options and Submit wait while it's sent and say so; refused, the card says why and they can be pressed again": async (t) => {
    let v = await agyAsks(t, { ...SEVERAL, checked: ["1", "2"] }, { stage: { holding: "act" } });
    await v.click(".card .card-f .btn");
    await v.sees("while it's sent", severalCard,
      [["disabled true", "disabled true", "disabled false"], "disabled", "Pressing 1,2 in its pane…", undefined]);
    await v.run(() => stage.release());
    await v.sees("sent", severalCard,
      [["disabled true", "disabled true", "disabled false"], "disabled", "Pressed 1,2 in its pane: the chat goes on when it does.", undefined]);
    v = await agyAsks(t, { ...SEVERAL, checked: ["1"] }, { stage: { answer: { ok: false, error: "The prompt changed: nothing was sent" } } });
    await v.click(".card .card-f .btn");
    await v.sees("refused", severalCard,
      [["true", "false", "false"], "enabled", "Those checked here are checked in its pane, then submitted.", "The prompt changed. The card shows what's there now."]);
  },

  "An option where several may be chosen is checked from the keyboard, which stays on it, and Submit is reached by Tab": async (t) => {
    const v = await agyAsks(t, SEVERAL);
    await v.focus(".card .opt:nth-child(2)");
    await v.key("Space");
    t.is("checked, the keyboard still there", [await v.run(checks), await v.run(() => document.activeElement.dataset.choose)], [["false", "true", "false"], "2"]);
    await v.key("Enter");
    t.is("unchecked by Enter", await v.run(checks), ["false", "false", "false"]);
    await v.key("Space", "Tab", "Tab");
    t.is("on Submit", await v.run(() => document.activeElement.textContent), "Submit");
    await v.key("Enter");
    await v.sees("posted", () => stage.posts, ['bullpen/BP-31/answer {"key":"2","prompt":"m1"}']);
  },

  "Claude Code's question where several may be chosen stays its pane's, whatever its prompt says": async (t) => {
    const v = await t.open("#bullpen/BP-31", { chat: items(TESTS) });
    await v.send("prompt", { ...SEVERAL, checked: ["1"] });
    t.is("nothing to press", [await v.count(".card .opt:not(:disabled)"), await v.run(submit), (await v.text(".card")).includes("answer this one in its pane")],
      [0, "none", true]);
  },

  "A coordinator's question has a line whose reply goes to it, once; what's typed there outlives a redraw, and goes with its card": async (t) => {
    const v = await t.open("#bullpen/BP-31", { fleet: asks() });
    await v.focus("[data-reply] input");
    await v.type("the new one");
    await v.send("chat", { items: [{ id: "m", kind: "said", html: "<p>x</p>" }] });
    t.is("over a redraw", await v.run(() => [document.activeElement.name, document.activeElement.value]), ["answer", "the new one"]);
    await v.key("Enter", "Enter");
    await v.sees("sent, to the coordinator", () => [stage.posts, document.querySelector(".card .msg .meta").textContent],
      [['bullpen/BP-31/reply {"text":"the new one"}'], "Sent"]);
    await v.task("BP-31", { status: "working", ask: false });
    t.is("its card goes with the snapshot that says it's answered", [await v.count(".card"), await v.count("#col [data-send]")], [0, 0]);
  },

  // ---------- the composer ----------
  "Enter sends, on one line, and Shift+Enter is a new line": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    t.is("nothing to send", await v.run(() => document.getElementById("send").disabled), true);
    await v.focus("#say");
    await v.type("one");
    await v.key("Shift+Enter");
    await v.type("two");
    t.is("not sent yet", await v.posts(), []);
    await v.key("Enter");
    await v.sees("sent", () => [stage.posts, document.getElementById("say").value], [['bullpen/BP-34/tell {"text":"one two"}'], ""]);
  },

  "The chat stays at its end as the hint under the message box grows and shrinks; scrolled up, it stays where it is": async (t) => {
    for (const size of ["wide", "small", "phone"]) {
      const v = await t.open("#bullpen/BP-26", { size }), high = () => document.getElementById("hint").offsetHeight;
      const hint = (text) => v.run((x) => { lanes.main.hint = x && { text: x }; drawHint(lanes.main); }, text);
      const was = await v.run(high);
      await hint("A longer hint. ".repeat(30));
      t.is(`${size}: it grew, and the end is in sight`, [await v.run(high) > was, await v.atEnd()], [true, true]);
      await hint(null);
      t.is(`${size}: it shrank`, [await v.run(high), await v.atEnd()], [was, true]);
      await v.run(() => { document.getElementById("scroll").scrollTop = 20; });
      await hint("A longer hint. ".repeat(30));
      t.is(`${size}: scrolled up`, await v.run(() => document.getElementById("scroll").scrollTop), 20);
    }
  },

  "A coordinator's composer says to it, and a reviewer's chat's goes to the worker, and says so": async (t) => {
    for (const [hash, post, says] of [["#bullpen/c4", "bullpen/c4/tell", "⏎ queues · ⌘⏎ sends now"], ["#bullpen/BP-33/reviewer", "bullpen/BP-33/tell", "⏎ sends to its worker"]]) {
      const v = await t.open(hash);
      t.is(`${hash}: under the box`, await hint(v), says);
      await v.p.fill("#say", "hello");
      await v.key("Enter");
      await v.sees(`${hash}: posted`, () => stage.posts, [`${post} {"text":"hello"}`]);
    }
  },

  "Under the box on a desktop, the keys alone on one line, with the agent working and without": async (t) => {
    const fleet = withChief("idle");
    for (const [hash, says] of [["#bullpen/BP-34", "⏎ queues · ⌘⏎ sends now"], ["#bullpen/BP-26", "⏎ sends"], ["#mission", "⏎ sends · c chief"]]) {
      const v = await t.open(hash, { size: hash === "#mission" ? WIDE : "small", fleet });
      t.is(hash, [await hint(v), await v.run(() => my(laneNow(), "hint").getClientRects().length)], [says, 1]);
    }
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("working") });
    t.is("the chief working", [await hint(v), await v.run(() => my(laneNow(), "hint").offsetHeight < 32)], ["⏎ queues · ⌘⏎ sends now · c chief", true]);
  },

  "On a phone no keys are under a composer; what came of a send, a warning, and why the box won't take one are": async (t) => {
    const seen = () => { const e = my(laneNow(), "hint"); return e.getClientRects().length ? e.textContent : ""; };
    const said = (v, x) => v.run((y) => { laneNow().hint = y; drawHint(laneNow()); }, x);
    for (const hash of ["#bullpen/BP-34", "#bullpen/BP-26", "#bullpen/c4", "#bullpen/BP-33/reviewer", "#mission"]) {
      const v = await t.open(hash, { size: "phone", fleet: withChief("working") });
      if (hash === "#mission") await v.click("#tab-chief");
      t.is(`${hash}: no keys`, [await v.run(seen), await v.count(".composer textarea")], ["", 1]);
      await said(v, { text: "Sent to it." });
      t.is(`${hash}: what came of it`, await v.run(seen), "Sent to it.");
      await said(v, { text: "Not sent: its input has words.", warn: true });
      t.is(`${hash}: a warning`, await v.run(seen), "Not sent: its input has words.");
    }
    const v = await t.open("#bullpen/BP-30", { size: "phone" });
    t.is("closed", await v.run(seen), "It isn't running: there's nothing to type to.");
    await v.go("#bullpen/BP-31");
    await v.send("prompt", PROMPT);
    await v.sees("a prompt", seen, "Answer the card above first.");
  },

  "There's nothing to type to in a closed task, or one that isn't there": async (t) => {
    const v = await t.open("#bullpen/BP-30");
    for (const hash of ["#bullpen/BP-30", "#bullpen/BP-99"]) {
      await v.go(hash);
      t.is(hash, await v.run(() => [document.getElementById("say").disabled, document.getElementById("hint").textContent]),
        [true, "It isn't running: there's nothing to type to."]);
    }
  },

  // ---------- the drawers ----------
  "Diff opens its files and hunks in a drawer, and the tour its first step's code; closed, the keyboard's back on the button": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.click("#strip [data-act=diff]");
    await v.sees("the diff", () => [...document.querySelectorAll("#drawer .l")].map((e) => [e.textContent, e.className]), [["+added", "l add"]]);
    await v.click("#drawer [data-close]");
    t.is("closed", [await v.top(), await v.at()], ["", "diff"]);
    await v.click("#strip [data-act=tour]");
    await v.sees("its first step's code", () => [...document.querySelectorAll("#drawer .ln:not(.hh)")].map((e) => e.textContent), ["+added"]);
    t.is("only its place posted", await v.posts(), ['bullpen/BP-26/place {"step":1}']);
  },

  "A tour of older code says so, and a diff that's cut that it is": async (t) => {
    const v = await t.open("#bullpen/BP-26", { stage: { tour: { state: "stale", why: "a.rs changed", steps: [{ n: 1, title: "One", html: "" }] },
      diff: { files: [], note: "Nothing yet.", cut: true } } });
    await v.key("g");
    await v.sees("the tour", () => document.querySelector("#drawer .warnline") && document.querySelector("#drawer .warnline").textContent,
      "This tour is of older code: a.rs changed.");
    await v.key("Escape", "v");
    await v.sees("the diff", () => [...document.querySelectorAll("#drawer p.dim:not(.foot)")].map((e) => e.textContent),
      ["Nothing yet.", "It's long: the rest is cut. bullpen diff shows it whole."]);
  },

  "With no tour, or a failed one, Tour starts writing it, and shows it once the task says it's written": async (t) => {
    for (const state of ["none", "failed"]) {
      const v = await t.open("#bullpen/BP-33", { stage: { tour: { state }, answer: { ok: true, running: true, act: "1.9" } } });
      await v.click("#strip [data-act=tour]");
      await v.sees(`${state}: started, once`, () => stage.posts, ["bullpen/BP-33/tour {}"]);
      t.is(`${state}: says so`, [(await v.text("#drawer")).includes("A tour is being written"), (await v.text("#strip")).includes("Writing a tour…")], [true, true]);
      await v.stage({ tour: { state: "ready", steps: [{ n: 1, title: "The first", html: "" }] } });
      await v.task("BP-33", { tour: { state: "ready" } });
      await v.sees(`${state}: written`, () => document.querySelector("#drawer .tour-note h3") && document.querySelector("#drawer .tour-note h3").textContent, "The first");
    }
  },

  // ---------- >_ ----------
  ">_ shows the screen's lines at their end, fitted to 13 px at most and 9 at least, and its prompt's keys, pressed as a card's are": async (t) => {
    const v = await t.open("#bullpen/BP-31/term");
    await v.sees("its lines", () => document.getElementById("screen").textContent.endsWith("THE LAST LINE"), true);
    t.is("at its end", await v.atEnd(), true);
    const px = () => v.run(() => parseFloat(getComputedStyle(document.getElementById("screen")).fontSize));
    const usual = await px();
    t.is(`80 columns, at ${usual} px`, usual > 11 && usual <= 13, true);
    await v.size(1900, 820);
    t.is("80 columns with room for more", await px(), 13);
    await v.size(1280, 820);
    await v.send("screen", { lines: ["M".repeat(400)], prompt: { question: "?", id: "p", options: [["1", "Yes"], ["2", "No"]] }, at: new Date(NOW).toISOString() });
    t.is("400 columns", await px(), 9);
    t.is("the page isn't wider for it", await v.sideways(), []);
    t.is("its keys, and no card", [await v.run(() => [...document.querySelectorAll("#keys .key")].map((e) => e.textContent)), await v.count(".card")],
      [["1Yes", "2No"], 0]);
    await v.click("#keys .key:nth-child(2)");
    await v.sees("pressed", () => stage.posts, ['bullpen/BP-31/answer {"key":"2","prompt":"p"}']);
    await v.send("screen", { lines: [], error: "BP-31's agent isn't running" });
    t.is("an error", [await v.text("#screen"), await v.run(() => document.getElementById("keys").hidden)],
      ["Its screen can't be read: BP-31's agent isn't running", true]);
  },
};
