// A chat beside the chief: a row on Mission opens its chat in the fleet's place with the chief's
// column where it was, each of the two with its own stream, box, cards, strip and keys; back to
// the fleet by Mission, esc and m; a reload, both sides, and widths where the chief isn't a column.
"use strict";
const { withChief, iso, CHAT } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const CHIEF_CHAT = [{ id: "c1", kind: "said", at: iso(5), html: "<p>THE CHIEF'S WORDS</p>" }];
const PROMPT = { who: "worker", id: "p1", question: "Do you want to proceed?", asked: ["Bash command", "rm -r build/cache"], review: false, draft: false,
  options: [{ key: "1", label: "Yes" }, { key: "2", label: "No" }] };
const open = (t, hash, more = {}) => t.open(hash, { size: WIDE, fleet: withChief("idle"), stage: { chiefChat: CHIEF_CHAT }, ...more });
/** The chief's element as it was (marked), its column's box, and the main part's other side. */
const mark = () => { document.getElementById("chief").dataset.was = "1"; };
const same = () => document.getElementById("chief").dataset.was === "1";
const sides = () => [document.getElementById("chief"), document.querySelector(".mgrid > .lead") || document.getElementById("fleet")]
  .map((el) => { const r = el.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.right)]; });
const beside = (v, hash) => v.sees(`${hash} beside the chief`, () => [location.hash, !!document.querySelector(".mgrid.two > .lead"), !!document.getElementById("chief-col")],
  [hash, true, true]);

module.exports = {
  "A row on Mission opens its chat in the fleet's place, the chief's column staying as it is; so do a card's task, the sidebar and ⌘K": async (t) => {
    const v = await open(t, "#mission");
    const fleetAt = (await v.run(sides))[1];
    await v.run(mark);
    await v.focus("#chief-say");
    await v.type("half typed");
    await v.click('.ib[data-m="ib bullpen/BP-26"] .ib-tx .t');
    await beside(v, "#bullpen/BP-26");
    t.is("the same chief, what's typed in it, and the chat where the fleet was", [await v.run(same), await v.p.inputValue("#chief-say"), (await v.run(sides))[1]],
      [true, "half typed", fleetAt]);
    t.is("its header and its own box", [await v.text(".mgrid > .head .head-title"), await v.run(() => document.getElementById("say").placeholder)],
      ["web: the sidebar's rows say what they wait on", "Message BP-26's worker"]);
    t.is("its chat read, and the chief's not again", await v.run(() => stage.reads.filter((u) => u.startsWith("/api/chat/chief")).length), 1);
    for (const [how, press] of [["a card's task", '.tline[data-m="t BP-34"]'], ["the sidebar", '#side [data-k="row /state/bullpen/c4 BP-33"]']]) {
      await v.go("#mission");
      await v.click(press);
      await v.sees(`${how}: beside`, () => [!!document.querySelector(".mgrid.two > .lead"), same()], [true, true]);
    }
    await v.key("Control+k");
    await v.type("OR-12");
    await v.key("Enter");
    await beside(v, "#orchard/OR-12");
    t.is("still the same chief", await v.run(same), true);
  },

  "Each has its own stream and box: Enter and ⌘Enter send to its own agent, and what's heard for one is in it alone": async (t) => {
    const v = await open(t, "#bullpen/BP-34");
    await beside(v, "#bullpen/BP-34");
    t.is("two streams", await v.run(() => [...stage.streams].map((s) => /watch=([^&]*)/.exec(s.url)[1]).sort()), ["bullpen/BP-34/worker", "chief"]);
    t.is("each chat its own", [(await v.text("#col")).includes("THE LAST"), await v.text("#chief-col .say")], [true, "THE CHIEF'S WORDS"]);
    await v.send("working", { doing: "thinking", ms: 1000 }, "watch=chief");
    await v.send("suggestion", "run the tests", "watch=bullpen");
    await v.sees("the chief works, the worker's box has its suggestion", () => [document.getElementById("chief-working").hidden, document.getElementById("working").hidden,
      document.getElementById("suggest").textContent, document.getElementById("chief-suggest").hidden], [false, true, "run the tests", true]);
    t.is("a screen reader hears whose", await v.text("#heard-working"), "The chief is working");
    await v.focus("#say");
    await v.type("to the worker");
    await v.key("Meta+Enter");
    await v.focus("#chief-say");
    await v.type("to the chief");
    await v.key("Enter");
    await v.sees("each to its own", () => stage.posts, ['bullpen/BP-34/tell {"text":"to the worker","now":true,"others":0}', 'chief/tell {"text":"to the chief"}']);
  },

  "A prompt card in the chat answers its own agent, and the strip and the letters act on its own task": async (t) => {
    const v = await open(t, "#bullpen/BP-31");
    await beside(v, "#bullpen/BP-31");
    await v.send("prompt", PROMPT, "watch=bullpen");
    await v.sees("its card, in its chat only", () => [document.querySelectorAll("#col .card .opt").length, document.querySelectorAll("#chief-col .card").length], [2, 0]);
    await v.click('#col .opt[data-press="1"]');
    await v.sees("pressed in its pane", () => stage.posts, ['bullpen/BP-31/answer {"key":"1","prompt":"p1"}']);
    await v.go("#bullpen/BP-26");
    await v.click('#strip [data-act="accept"]');
    t.is("the strip asks of its own task", await v.text("#confirm h4"), "BP-26: Accept and merge into main?");
    await v.key("y");
    await v.sees("and accepts it", () => stage.posts.at(-1), "bullpen/BP-26/accept {}");
    await v.focus("#chief-say");
    await v.key("Escape");
    await v.key("v");
    await v.sees("v: its diff, over the chat and not the chief", () => {
      const d = document.getElementById("drawer");
      return d && [d.getAttribute("aria-label"), d.getBoundingClientRect().right <= document.getElementById("chief").getBoundingClientRect().left];
    }, ["BP-26's change", true]);
  },

  "Back to the fleet by Mission in the header, with what needs you on it, by esc and by m; c and i go to either box": async (t) => {
    const v = await open(t, "#bullpen/BP-26");
    await beside(v, "#bullpen/BP-26");
    t.is("Mission says what needs you", [await v.text(".to-mission"), await v.run(() => document.querySelector(".to-mission").getAttribute("aria-label"))],
      ["Mission11", "Back to Mission: 1 needs you, 1 stopped"]);
    await v.run(mark);
    await v.click(".to-mission");
    await v.sees("Mission, the same chief", () => [location.hash, !!document.getElementById("fleet"), same()], ["#mission", true, true]);
    for (const key of ["Escape", "m"]) {
      await v.go("#bullpen/BP-26");
      await v.key("c");
      t.is(`${key}: c to the chief's box`, await v.at(), "chief-say");
      await v.key("Escape");
      await v.key("i");
      t.is(`${key}: i to the chat's`, await v.at(), "say");
      await v.key("Escape");
      await v.key(key);
      await v.sees(`${key}: Mission`, () => [location.hash, same()], ["#mission", true]);
    }
  },

  "A reload keeps the chat beside the chief, and what's typed in each box": async (t) => {
    const v = await open(t, "#bullpen/BP-26");
    await beside(v, "#bullpen/BP-26");
    await v.p.fill("#say", "for the worker");
    await v.p.fill("#chief-say", "for the chief");
    await v.p.reload();
    await v.drawn();
    await beside(v, "#bullpen/BP-26");
    t.is("both boxes", [await v.p.inputValue("#say"), await v.p.inputValue("#chief-say")], ["for the worker", "for the chief"]);
    await v.p.goBack();
    await v.sees("back goes where it was", () => location.hash, "");
  },

  "On either side: the chief on its side, the chat on the other, its handle between them": async (t) => {
    for (const at of ["right", "left"]) {
      const v = await open(t, "#bullpen/BP-26", { storage: { "chief-at": JSON.stringify(at) } });
      await beside(v, "#bullpen/BP-26");
      const [chief, chat] = await v.run(sides);
      t.is(`${at}: where they are`, at === "right" ? chat[1] <= chief[0] : chief[1] <= chat[0], true);
      t.is(`${at}: the chief's usual width, the handle on its inner edge`, [chief[1] - chief[0], await v.run(() => {
        const g = document.getElementById("chief-grip").getBoundingClientRect(), c = document.getElementById("chief").getBoundingClientRect();
        return Math.abs((g.left + g.right) / 2 - (document.documentElement.classList.contains("chief-left") ? c.right : c.left)) < 8;
      })], [430, true]);
    }
  },

  "Hidden, the chief isn't beside a chat, and ] puts it there; one not running, or a main part under 1,100 px, has the chat alone; a phone is unchanged": async (t) => {
    const alone = (v) => v.run(() => [!!document.getElementById("chief"), !!document.querySelector(".to-mission"), [...stage.streams].length]);
    const v = await open(t, "#bullpen/BP-26", { storage: { "chief-hidden": "true" } });
    t.is("hidden: alone, one stream", await alone(v), [false, false, 1]);
    await v.key("]");
    await beside(v, "#bullpen/BP-26");
    await v.key("]");
    await v.sees("hidden again", () => [!!document.getElementById("chief"), document.querySelector(".mgrid").offsetWidth === document.getElementById("main").offsetWidth], [false, true]);
    const gone = await open(t, "#bullpen/BP-26", { fleet: withChief("gone") });
    t.is("not running", await alone(gone), [false, false, 1]);
    const narrow = await open(t, "#bullpen/BP-26", { size: { width: 1400, height: 900 } });
    t.is("a main part of 1,044 px", await alone(narrow), [false, false, 1]);
    await narrow.key("]");
    t.is("] does nothing there", await alone(narrow), [false, false, 1]);
    await narrow.go("#mission");
    t.is("Mission's chief is a drawer there", await narrow.run(() => getComputedStyle(document.querySelector(".chief-btn")).display !== "none"), true);
    await narrow.size(1600, 900);
    await narrow.go("#bullpen/BP-26");
    await beside(narrow, "#bullpen/BP-26");
    await narrow.size(1400, 900);
    await narrow.sees("narrower: alone again", () => !!document.getElementById("chief"), false);
    const phone = await open(t, "#bullpen/BP-26", { size: "phone" });
    t.is("a phone", await alone(phone), [false, false, 1]);
  },

  "The chief's >_ beside a chat is its own, and keeps the chat's address": async (t) => {
    const v = await open(t, "#bullpen/BP-26");
    await beside(v, "#bullpen/BP-26");
    await v.click('.chief-h [data-m="term"]');
    await v.sees("its screen, beside the chat", () => [location.hash, !!document.getElementById("chief-screen"), !!document.getElementById("col"),
      [...stage.streams].some((s) => s.url.includes("watch=chief") && s.url.includes("screen=1"))], ["#bullpen/BP-26", true, true, true]);
    await v.click('.chief-h [data-m="term"]');
    await v.sees("and its chat again", () => [!!document.getElementById("chief-col"), !!document.getElementById("chief-screen")], [true, false]);
  },
};
