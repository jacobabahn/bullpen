// The chief on Mission: its column (a drawer under 1,100 px), its chat, Start and Hold, the
// cards of its asks and their lines in the inbox, and its log, newest first.
"use strict";
const { withChief, iso, CHAT } = require("./data.js");

const ask = (id, more = {}) => ({ id, made: iso(5), act: "accept", argv: ["BP-26"], command: "bullpen accept BP-26", repo: "bullpen", folder: "/src/bullpen",
  task: "BP-26", coordinator: "", status: "ready", rule: "accept-high", why: "it's ready, and approved", answer: null, void: null, ...more });
const START = { act: "start", argv: ["BP-38"], command: "bullpen start BP-38", task: "BP-38", status: "todo", rule: "start-full", why: "" };
const entry = (at, minutes, more = {}) => ({ time: iso(minutes), act: "say", repo: "bullpen", coordinator: "c4",
  command: "bullpen say --repo /src/bullpen 'Look at BP-31'", outcome: "done", at, ...more });
const LOG = { more: true, entries: [entry(300, 10, { act: "accept", task: "BP-23", coordinator: undefined, command: "bullpen accept BP-23" }),
  entry(200, 30), entry(100, 50, { outcome: "refused", said: "the chief is on hold" })] };
const WIDE = { width: 1600, height: 900 };
const buttons = (sel) => [...document.querySelectorAll(`${sel} button`)].map((b) => b.textContent);

module.exports = {
  "With no chief its column says so, and Start the chief runs bullpen chief up; once one runs, its chat is read": async (t) => {
    const v = await t.open("#mission", { size: WIDE });
    t.is("its note", await v.text(".chief-none b"), "No chief is running");
    t.is("no chat drawn", await v.count(".chief #chief-col"), 0);
    t.is("the stream watches it", await v.run(() => stage.opened.at(-1).includes("watch=chief")), true);
    t.is("no log", await v.count('[data-m="chief-log"]'), 0);
    await v.click('[data-chief="start"]');
    await v.sees("Start", () => stage.posts, ["chief/start {}"]);
    await v.snapshot(withChief("working"));
    await v.sees("its chat", () => [!!document.querySelector(".chief #chief-col .say"), stage.reads.at(-1)], [true, "/api/chat/chief?"]);
    t.is("the inbox as it was", await v.count(".ib"), 5);
    await v.snapshot(withChief("gone"));
    t.is("gone, it has Start, and its box is off", [await v.run(buttons, ".chief-h"), await v.run(() => document.getElementById("chief-say").disabled)],
      [["Start", "Hold", ">_", "✕", ""], true]);
  },

  "Its chat is any agent's: its box types to it, >_ is its screen, and what it did, from its log, is between what it said": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), stage: { log: LOG } });
    t.is("its header", [await v.text(".chief-h .n"), await v.text(".chief-h .s")], ["Chief", "Idle"]);
    t.is("its box", await v.run(() => document.getElementById("chief-say").placeholder), "Ask the chief");
    await v.sees("what it did, each where it did it", () => [...document.querySelectorAll("#chief-col .did")].map((e) => [e.dataset.m, e.previousElementSibling.textContent.slice(0, 8)]),
      [["logged 100", "What's l"], ["logged 200", "Part 11."], ["logged 300", "THE LAST"]]);
    t.is("with its words, its link and what came of it", await v.run(() => { const e = document.querySelector('[data-m="logged 300"]');
      return [e.querySelector(".v").textContent, e.querySelector("a").getAttribute("href"), e.querySelector(".res").textContent]; }),
      ["Accepted bullpen BP-23 Find out why the frost alarm fired twice", "#bullpen/BP-23", "done"]);
    await v.focus("#chief-say");
    await v.type("What's waiting?");
    await v.key("Enter");
    await v.sees("sent to it", () => stage.posts, ['chief/tell {"text":"What\'s waiting?"}']);
    await v.click('.chief-h [data-m="term"]');
    await v.sees("its screen", () => [location.hash, document.querySelector(".chief .term-bar span:nth-child(2)").textContent, stage.opened.at(-1).includes("screen=1")],
      ["#mission/term", "Live from Rex: the chief's pane", true]);
    t.is("Mission's still there", await v.count(".mission-h"), 1);
    await v.click('.chief-h [data-m="term"]');
    await v.sees("and back", () => [location.hash, !!document.querySelector(".chief #chief-col")], ["#mission", true]);
  },

  "An ask's card says what the chief wants to do and why; its Accept asks first and then runs chief yes as you, and Not now says no": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 2 }), stage: { asks: [ask("A3"), ask("A4", START)] } });
    await v.sees("its card", () => document.querySelector('.chief [data-m="ask A3"] .q').textContent, "Accept bullpen BP-26: web: the sidebar's rows say what they wait on?");
    t.is("why, and its rule", [await v.text('.chief [data-m="ask A3"] .why'), await v.text('.chief [data-m="ask A3"] .src')], ["it's ready, and approved", "A3 · accept-high"]);
    t.is("its buttons", await v.run(buttons, '.chief [data-m="ask A3"] .row-b'), ["Accept", "Diff", "Not now"]);
    await v.click('.chief [data-ask="A3"][data-say="yes"]');
    t.is("it asks first", [await v.top(), await v.text("#confirm h4")], ["question", "BP-26: Accept and merge into main?"]);
    await v.key("y");
    await v.sees("then runs chief yes", () => stage.posts, ["chief/asks/A3/yes {}"]);
    await v.click('.chief [data-ask="A4"][data-say="yes"]');
    await v.sees("a start runs at once", () => stage.posts.at(-1), "chief/asks/A4/yes {}");
    await v.click('.chief [data-ask="A3"][data-say="no"]');
    await v.sees("Not now", () => stage.posts.at(-1), "chief/asks/A3/no {}");
    t.is("Mission's row and top line say it", [(await v.text(".missionrow .d b")).endsWith("the chief asks 2"), (await v.text(".mission-h .about")).includes("the chief asks 2")], [true, true]);
  },

  "An ask to clear a usage limit names the limit, and its button clears it": async (t) => {
    const clear = ask("A5", { act: "limit", argv: ["--clear", "fable"], command: "bullpen limit --clear fable", task: "", status: "", rule: "clear-limit" });
    const all = ask("A6", { act: "limit", argv: ["--clear"], command: "bullpen limit --clear", task: "", status: "", rule: "clear-limit" });
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 2 }), stage: { asks: [clear, all] } });
    await v.sees("its card", () => [...document.querySelectorAll('.chief [data-m^="ask A"] .q')].map((e) => e.textContent),
      ["Clear Fable's limit?", "Clear every usage limit?"]);
    t.is("its button", await v.text('.chief [data-ask="A5"][data-say="yes"]'), "Clear it");
    await v.click('.chief [data-ask="A5"][data-say="yes"]');
    await v.sees("it runs chief yes", () => stage.posts, ["chief/asks/A5/yes {}"]);
  },

  "Only an ask that runs the strip's own command asks with the strip's question; another's card is the question, its button named for what it runs": async (t) => {
    const keep = (id, task, status) => ask(id, { act: "close", argv: [task, "--keep-branch"], command: `bullpen close ${task} --keep-branch`, task, status, rule: "keep-branch" });
    const press = ask("A10", { act: "answer", argv: ["BP-31", "1", "--prompt", "ab12"], command: "bullpen answer BP-31 1 --prompt ab12", task: "BP-31", status: "needs", rule: "prompt-runs" });
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 3 }), stage: { asks: [keep("A8", "BP-34", "working"), keep("A9", "BP-26", "ready"), press] } });
    await v.sees("a keep-branch ask's card", () => [document.querySelector('.chief [data-m="ask A8"] .q').textContent, document.querySelector('.chief [data-ask="A8"][data-say="yes"]').textContent],
      ["Close bullpen BP-34 and keep its branch: Count a paste's lines once?", "Close, keep its branch"]);
    await v.click('.chief [data-ask="A8"][data-say="yes"]');
    await v.sees("runs at once, on a working task", () => [onTop(), stage.posts], ["", ["chief/asks/A8/yes {}"]]);
    t.is("on a ready task, its own button on the row's line", await v.run(buttons, '[data-m="askline A9"]'), ["Close, keep its branch", "Not now"]);
    await v.click('.ib[data-m="ib bullpen/BP-26"] [data-ib="accept"]');
    t.is("and the row's Accept is the strip's, asked in the row", await v.text('.ib[data-m="ib bullpen/BP-26"] #confirm .ask'), "Accept and merge into main?");
    await v.key("y");
    await v.sees("which accepts, not the ask", () => stage.posts.at(-1), "bullpen/BP-26/accept {}");
    t.is("an answer's button is its option", [await v.text('.chief [data-ask="A10"][data-say="yes"]'), await v.text('.chief [data-m="ask A10"] .q')],
      ["Press 1", "Press 1 at bullpen BP-31's prompt: Retry the watcher's reads when the state folder moves?"]);
    await v.click('.chief [data-ask="A10"][data-say="yes"]');
    await v.sees("pressed at once", () => stage.posts.at(-1), "chief/asks/A10/yes {}");
  },

  "A drop --force ask says so, and asks first with the strip's Drop anyway question; only its yes answers the ask": async (t) => {
    const force = ask("A11", { act: "drop", argv: ["BP-34", "--force"], command: "bullpen drop BP-34 --force", task: "BP-34", status: "working", rule: "drop" });
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 1 }), stage: { asks: [force] } });
    await v.sees("its card names it", () => [document.querySelector('.chief [data-m="ask A11"] .q').textContent, document.querySelector('.chief [data-ask="A11"][data-say="yes"]').textContent],
      ["Drop bullpen BP-34 anyway, its uncommitted changes too: Count a paste's lines once?", "Drop anyway"]);
    await v.click('.chief [data-ask="A11"][data-say="yes"]');
    t.is("the risky question", [await v.top(), await v.text("#confirm h4"), await v.text("#confirm [data-confirm=yes]"), await v.run(() => document.getElementById("confirm").classList.contains("risky"))],
      ["question", "BP-34: Discard uncommitted changes?", "Drop anyway", true]);
    t.is("nothing posted yet", await v.posts(), []);
    await v.click("#confirm [data-confirm=no]");
    t.is("Cancel runs nothing", await v.posts(), []);
    await v.click('.chief [data-ask="A11"][data-say="yes"]');
    await v.click("#confirm [data-confirm=yes]");
    await v.sees("its yes answers the ask", () => stage.posts, ["chief/asks/A11/yes {}"]);
  },

  "A void ask says why, and has nothing to run: only Not now": async (t) => {
    const why = "BP-26 was ready when the chief asked, and is working now";
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 1 }), stage: { asks: [ask("A5", { void: why })] } });
    await v.sees("why it's void", () => document.querySelector('.chief [data-m="ask A5"] .bad').textContent, `It's void: ${why}.`);
    t.is("its buttons", await v.run(buttons, '.chief [data-m="ask A5"] .row-b'), ["Not now"]);
    t.is("its inbox line", [await v.run(buttons, '[data-m="askline A5"]'), (await v.text('[data-m="askline A5"] .tt')).endsWith(`it's void: ${why}`)], [["Not now"], true]);
    await v.click('[data-m="askline A5"] [data-say="no"]');
    await v.sees("Not now", () => stage.posts, ["chief/asks/A5/no {}"]);
  },

  "In the inbox an ask is a line on its task's row, whose own Accept answers it; one whose task isn't there is a row of its own": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle", { asks: 2 }), stage: { asks: [ask("A3"), ask("A4", START)] } });
    await v.sees("its line", () => document.querySelector('.ib[data-m="ib bullpen/BP-26"] .askline').textContent,
      "The chief asksto accept it: it's ready, and approved (accept-high)Not now");
    await v.click('.ib[data-m="ib bullpen/BP-26"] [data-ib="accept"]');
    await v.key("y");
    await v.sees("the row's Accept answers it", () => stage.posts, ["chief/asks/A3/yes {}"]);
    t.is("a row of its own", [await v.text('.ib[data-m="ib ask A4"] .t'), await v.run(buttons, '.ib[data-m="ib ask A4"]')], ["Print two to a page", ["Start", "Not now"]]);
    t.is("first in the inbox", await v.run(() => document.querySelector(".ib").dataset.m), "ib ask A4");
    await v.click('.ib[data-m="ib ask A4"] [data-say="yes"]');
    await v.sees("its Start", () => stage.posts.at(-1), "chief/asks/A4/yes {}");
    t.is("still Mission", await v.hash(), "#mission");
  },

  "Hold stops every act of the chief's, and Release lets them go again; the header says it's held": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("working") });
    await v.click('[data-chief="hold"]');
    await v.sees("Hold", () => stage.posts, ["chief/hold {}"]);
    await v.snapshot(withChief("working", { hold: { since: iso(1), by: "person", why: "" } }));
    t.is("held", [await v.text(".chief-h .s"), await v.text(".holdbtn")], ["Working · on hold", "Release"]);
    await v.click('[data-chief="release"]');
    await v.sees("Release", () => stage.posts.at(-1), "chief/release {}");
    await v.snapshot(withChief("working", { hold: { since: iso(1), by: "brake", why: "" } }));
    t.is("held by the brake", await v.text(".chief-h .s"), "Working · on hold: too many acts at once");
  },

  "The chief's log is under the panels, newest first; Earlier reads those before, a newer one goes first, and folded it stays so": async (t) => {
    const earlier = { entries: [entry(50, 70, { act: "drop", task: "BP-38", coordinator: undefined, outcome: "asked", ask: "A1" })], more: false };
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), stage: { log: LOG, earlierLog: earlier } });
    const order = () => [...document.querySelectorAll(".clg")].map((e) => e.dataset.m);
    await v.sees("newest first", order, ["lg 300", "lg 200", "lg 100"]);
    t.is("last in the fleet's column", await v.run(() => document.getElementById("fleet").lastElementChild.dataset.m), "chief-log");
    t.is("each in words", await v.run(() => [...document.querySelectorAll(".clg")].map((e) => [...e.children].slice(2).map((c) => c.textContent))),
      [["Accepted", "bullpen BP-23", "done"], ["Said to", "bullpen c4", "done"], ["Say refused", "bullpen c4: the chief is on hold", "refused"]]);
    await v.click('[data-chief="earlier"]');
    await v.sees("Earlier", order, ["lg 300", "lg 200", "lg 100", "lg 50"]);
    t.is("from the oldest shown", await v.run(() => stage.logReads), ["/api/chief/log?before=100"]);
    t.is("an ask answered", await v.run(() => [...document.querySelector('[data-m="lg 50"]').children].slice(2).map((c) => c.textContent)), ["Asked you", "bullpen BP-38to drop it", "answered"]);
    t.is("and no more", await v.count('[data-chief="earlier"]'), 0);
    await v.send("chief-log", { entries: [entry(400, 1), ...LOG.entries], more: true });
    await v.sees("a newer one first", order, ["lg 400", "lg 300", "lg 200", "lg 100", "lg 50"]);
    await v.click('[data-chief="fold"]');
    t.is("folded", [await v.count(".clg"), await v.kept("chief-log-folded")], [0, true]);
    const again = await t.open("#mission", { size: WIDE, fleet: withChief("idle"), storage: { "chief-log-folded": "true" }, stage: { log: LOG } });
    t.is("and kept so", [await again.count(".clg"), await again.run(() => document.querySelector('[data-chief="fold"]').getAttribute("aria-expanded"))], [0, "false"]);
  },

  "Under 1,100 px the chief is a drawer from the header's Chief button; c opens it with the cursor in its box, and esc closes it": async (t) => {
    const v = await t.open("#mission", { size: { width: 1000, height: 760 }, fleet: withChief("idle", { asks: 1 }), stage: { asks: [ask("A3")] } });
    const seen = () => document.getElementById("chief").getClientRects().length > 0;
    t.is("shut, with the button", [await v.run(seen), await v.text(".chief-btn")], [false, "Chief1"]);
    await v.key("c");
    await v.sees("c opens it", () => [document.getElementById("chief").getClientRects().length > 0, document.activeElement.id], [true, "chief-say"]);
    await v.key("Escape", "Escape");
    await v.sees("esc, out of the box and then shut", seen, false);
    await v.click(".chief-btn");
    await v.sees("its button", seen, true);
    await v.click(".chief-shut");
    await v.sees("and its ✕", seen, false);
    const wide = await t.open("#mission", { size: WIDE, fleet: withChief("idle") });
    t.is("beside the fleet when there's room", [await wide.run(seen), await wide.run(() => document.querySelector(".chief-btn").getClientRects().length)], [true, 0]);
    await wide.key("c");
    t.is("c to its box", await wide.at(), "chief-say");
  },

  "A message to the chief shows once, and two its Antigravity took in as one, a line each, show once too, here and on a page opened since": async (t) => {
    const v = await t.open("#mission", { size: WIDE, fleet: withChief("working") });
    const shown = () => [document.querySelectorAll("#chief-col .me .bubble").length, document.querySelectorAll("#chief-col [data-send]").length];
    const tell = async (...texts) => {
      for (const text of texts) {
        await v.focus("#chief-say");
        await v.type(text);
        await v.key("Enter");
      }
      await v.sees(`${texts.length} sent`, () => sends.filter((s) => s.state === "taken").length, texts.length);
    };
    const was = (await v.run(shown))[0];
    const item = (id, text) => ({ id, kind: "you", text, at: iso(0) });
    await tell("start with those");
    await v.send("chat", { items: [item("s38", "start with those")] }, "watch=chief");
    await v.sees("one", shown, [was + 1, 0]);
    await tell("hide the scrollbars", "in the web app");
    await v.sees("two bubbles", shown, [was + 3, 2]);
    await v.send("chat", { items: [item("s52", "hide the scrollbars\nin the web app")] }, "watch=chief");
    await v.sees("taken in as one", shown, [was + 2, 0]);
    const chiefChat = [...CHAT, item("s38", "start with those"), item("s52", "hide the scrollbars\nin the web app")];
    const w = await t.open("#mission", { size: WIDE, fleet: withChief("working"), stage: { chiefChat } });
    t.is("a page opened since", await w.run(shown), [was + 2, 0]);
  },

  "In a coordinator's chat, a message from the chief is the chief's": async (t) => {
    const v = await t.open("#bullpen/c4", { chat: [...CHAT, { id: "ch", kind: "chief", at: iso(20), text: "Start BP-38 next" }] });
    t.is("its bubble", await v.text("#col .chief-says .bubble"), "The chiefStart BP-38 next");
  },
};
