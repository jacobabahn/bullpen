// A newer page than the one that's open (update.js; docs/web.md, A newer page): the notice,
// its Reload, and what's here over a load.
"use strict";
const fs = require("fs"), { fileURLToPath } = require("url");
const { CHAT, fleet, iso } = require("./data.js");

const WORDS = "This page was updated.";
const WAITS = `${WORDS} A message is on its way: Reload waits for its answer.`;
const LOSES = `${WORDS} This browser keeps nothing over a reload: what's typed or wasn't sent would be lost. Press Reload again to reload anyway.`;
const NO = { ok: false, error: "BP-34's agent is at a prompt" };
/** The notice: its words and whether Reload can be pressed, or null. */
const notice = () => {
  const el = document.getElementById("update");
  return el.getClientRects().length ? [el.querySelector("span").textContent, !document.getElementById("reload").disabled] : null;
};
const heard = (v) => v.text("#heard-update");
const bubbles = () => [...document.querySelectorAll("[data-send]")].map((e) => [e.querySelector(".bubble").textContent, e.querySelector(".meta").textContent]);
const say = async (v, text) => {
  await v.p.fill("#say", text);
  await v.key("Enter");
};
const asks = () => {
  const f = fleet();
  Object.assign(f.repos[0].tasks[0].task, { ask: true, why: "Which folder?" });
  return f;
};
/** The server has another page. */
async function updated(v, version = "v2") {
  await v.run((x) => { stage.page = x; stage.send("page", { version: x }); }, version);
  await v.settle();
}
/** The page is loaded again, by `how`, and drawn. */
async function loaded(v, how) {
  await v.run(() => { window.before = true; });
  await how();
  await v.p.waitForFunction(() => !window.before && document.readyState === "complete" && typeof shown !== "undefined");
  await v.drawn();
}
/** Is it still the page it was (its `before` set), once a reload under way would have come? */
async function stayed(v) {
  await new Promise((go) => setTimeout(go, 500));
  return v.run(() => window.before === true);
}
const reload = (v) => loaded(v, () => v.click("#reload"));

// Each rule, and its check.
module.exports = {
  "The notice comes with another version than the page was served with, at the first event of a stream or a later one's, and not with its own": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    await v.settle();
    t.is("its own", [await v.run(notice), await heard(v)], [null, ""]);
    await v.run(() => { stage.page = "v2"; window.dispatchEvent(new Event("online")); }); // the stream, opened again
    await v.sees("another's", notice, [WORDS, true]);
    const w = await t.open("#bullpen/BP-34", { stage: { page: "v2" } });
    await w.sees("at once", notice, [WORDS, true]);
    await w.send("page", null);
    await w.send("page", {});
    await w.settle();
    t.is("an event with none", await w.run(notice), [WORDS, true]);
  },

  "It's on every view, takes no focus, covers nothing to press, and isn't small, faint or out of the page": async (t) => {
    for (const size of ["wide", "small", "phone", "narrow", { width: 700, height: 420 }]) {
      for (const hash of ["", "#bullpen/BP-26", "#bullpen/BP-26/term", "#bullpen/c4"]) {
        const what = `${JSON.stringify(size)} ${hash}`;
        const v = await t.open(hash, { size });
        if (hash) await v.focus("#say");
        const on = await v.at();
        await updated(v);
        t.is(`${what}: there`, await v.run(notice), [WORDS, true]);
        t.is(`${what}: the keyboard`, await v.at(), on);
        t.is(`${what}: covered`, await v.covered("#update button, #composer button:not(:disabled), #strip button, .head a, .head button"), []);
        t.is(`${what}: over what's else`, await v.run(() => {
          const r = document.getElementById("update").getBoundingClientRect();
          return [".head", "#dock", "#scroll", "#term", "#groups"].filter((s) => {
            const e = document.querySelector(s), b = e && e.getClientRects().length && e.getBoundingClientRect();
            return b && b.left < r.right - 0.5 && b.right > r.left + 0.5 && b.top < r.bottom - 0.5 && b.bottom > r.top + 0.5;
          });
        }), []);
        t.is(`${what}: out of the page`, [await v.sideways(), await v.run(() => {
          const r = document.getElementById("update").getBoundingClientRect();
          return r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight;
        })], [[], true]);
        if (typeof size === "string" && !["wide", "small"].includes(size)) t.is(`${what}: small`, await v.small("#update button"), []);
        t.is(`${what}: faint`, await v.faint("#update"), []);
      }
    }
  },

  "It covers no question, card or drawer's button, and a chat at its end stays there": async (t) => {
    for (const size of ["wide", "phone"]) {
      const v = await t.open("#bullpen/BP-26", { size });
      await updated(v);
      t.is(`${size}: at its end`, await v.atEnd(), true);
      await v.click("[data-act=accept]");
      await v.sees("asked", () => !!document.getElementById("confirm"), true);
      t.is(`${size}: the question`, await v.covered("#confirm button, #update button"), []);
      await v.click("[data-confirm=no]");
      await v.click("[data-act=diff]");
      await v.sees("the drawer", () => !!document.getElementById("drawer"), true);
      t.is(`${size}: the drawer`, await v.covered("#drawer [data-close], #update button"), []);
      const w = await t.open("#bullpen/BP-31", { size, fleet: asks() });
      await updated(w);
      t.is(`${size}: a card`, await w.covered(".reply button, #update button"), []);
    }
  },

  "A screen reader hears it once for a version, whatever is redrawn or opened again": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    await v.run(() => {
      window.says = [];
      new MutationObserver(() => { const x = document.getElementById("heard-update").textContent; if (x) window.says.push(x); })
        .observe(document.getElementById("heard-update"), { childList: true, characterData: true, subtree: true });
    });
    await updated(v);
    await updated(v);
    await v.run(() => { stage.reconnecting(); window.dispatchEvent(new Event("online")); });
    await v.go("#bullpen/BP-26");
    await say(v, "hello");
    await v.sees("sent", () => sends.map((s) => s.state), ["taken"]);
    t.is("once", await v.run(() => window.says), ["This page was updated. Reload shows the new one."]);
  },

  "Put away it stays away for that version, over a dropped stream; another version's comes; the page's own again takes it away": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    await updated(v);
    await v.focus("#say");
    await v.type("half");
    await v.click("#update-away");
    t.is("away, and the cursor is where it was", [await v.run(notice), await v.at()], [null, "say"]);
    await v.run(() => { stage.reconnecting(); window.dispatchEvent(new Event("online")); });
    await v.settle();
    await updated(v);
    t.is("the same again", await v.run(notice), null);
    await updated(v, "v3");
    t.is("another", await v.run(notice), [WORDS, true]);
    await updated(v, "v2");
    t.is("back to the one put away", await v.run(notice), null);
    await updated(v, "v3");
    await updated(v, "v1");
    t.is("the server has this page again", [await v.run(notice), await heard(v)], [null, ""]);
  },

  "The page never reloads by itself, whatever it hears": async (t) => {
    const v = await t.open("#bullpen/BP-34", { clock: true });
    await v.run(() => { window.before = true; });
    await updated(v);
    await v.run(() => { stage.reconnecting(); window.dispatchEvent(new Event("online")); });
    await updated(v, "v3");
    await v.pass(30 * 60e3);
    t.is("the same page", await stayed(v), true);
  },

  "Reload leaves the chat shown, what's typed in the box and in reply lines, and it's the server's page then": async (t) => {
    for (const hash of ["#bullpen/BP-34", "#bullpen/BP-34/term", "#bullpen/BP-33/reviewer", "#bullpen/c4"]) {
      const v = await t.open("#bullpen/BP-31", { fleet: asks() });
      await v.focus("[data-reply] input");
      await v.type("the old one");
      await v.go(hash);
      await v.p.fill("#say", "two\nlines");
      await updated(v);
      await reload(v);
      t.is(`${hash}: there`, [await v.hash(), await v.run(() => document.getElementById("say").value)], [hash, "two\nlines"]);
      t.is(`${hash}: Send, the box as tall, and no notice`, [await v.run(() => document.getElementById("send").disabled), await v.run(() => document.getElementById("say").offsetHeight > 40), await v.run(notice)], [false, true, null]);
      t.is(`${hash}: nothing is kept in the tab now, nor sent`, [await v.run(() => sessionStorage.length), await v.posts()], [0, []]);
      await v.go("#bullpen/BP-31");
      await v.sees(`${hash}: the reply's line`, () => document.querySelector("[data-reply] input").value, "the old one");
      await v.go("#bullpen/BP-26");
      t.is(`${hash}: not in another chat's box`, await v.run(() => document.getElementById("say").value), "");
    }
    const list = await t.open("", { size: "phone" });
    await updated(list);
    await reload(list);
    t.is("a phone's list", [await list.hash(), await list.run(notice)], ["", null]);
  },

  "Reload leaves messages refused, in any chat, with why, Retry and Edit; nothing is posted until one is pressed": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: NO } });
    await say(v, "one");
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.go("#orchard/OR-12");
    await say(v, "two");
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await updated(v);
    await reload(v);
    const why = "Not sent: BP-34's agent is at a prompt.";
    t.is("there", [await v.run(bubbles), await v.count("[data-again]")], [[["two", why]], 2]);
    await v.go("#bullpen/BP-34");
    await v.sees("and in the other chat", bubbles, [["one", why]]);
    t.is("nothing is posted", await v.posts(), []);
    await v.run(() => { stage.answer = { ok: true, said: "sent to BP-34" }; });
    await v.click("[data-again=retry]");
    await v.sees("Retry", () => stage.posts, ['bullpen/BP-34/tell {"text":"one"}']);
    await v.run(() => { stage.answer = { ok: false, error: "no" }; });
    await say(v, "three");
    await v.sees("its own number", () => new Set(sends.map((s) => s.n)).size, 3);
    await v.click(".unsent [data-again=edit]");
    t.is("Edit", await v.run(() => document.getElementById("say").value), "three");
  },

  "Reload leaves one sent that its chat hasn't got yet, and its item takes its place after": async (t) => {
    const v = await t.open("#bullpen/BP-34", { chat: [...CHAT, { id: "old", kind: "you", text: "yes", at: iso(9) }] });
    await say(v, "yes");
    await v.sees("sent", () => sends.map((s) => s.state), ["taken"]);
    await updated(v);
    await reload(v);
    t.is("its bubble, not the old one's", (await v.run(bubbles)).map((b) => b[0]), ["yes"]);
    await v.send("chat", { items: [{ id: "y", kind: "you", text: "yes", at: iso(0) }] });
    await v.sees("its item", () => document.querySelectorAll("[data-send]").length, 0);
    t.is("not sent again", await v.posts(), []);
  },

  "Reload leaves a reply that was sent on its card, while its question is asked; not asked any more, it goes": async (t) => {
    const v = await t.open("#bullpen/BP-31", { fleet: asks() });
    await v.focus("[data-reply] input");
    await v.type("src");
    await v.key("Enter");
    await v.sees("sent", () => sends.map((s) => s.state), ["taken"]);
    await updated(v);
    await reload(v);
    await v.sees("on its card", () => [...document.querySelectorAll(".card [data-send] .bubble")].map((e) => e.textContent), ["src"]);
    t.is("once, not posted again", [await v.count("[data-send]"), await v.posts()], [1, []]);
    for (const status of ["working", "done"]) {
      const w = await t.open("#bullpen/BP-31", { fleet: asks() });
      await w.focus("[data-reply] input");
      await w.type("src");
      await w.key("Enter");
      await w.sees("sent", () => sends.map((s) => s.state), ["taken"]);
      const gone = fleet();
      Object.assign(gone.repos[0].tasks[0].task, { status });
      gone.repos[0].tasks[0].group = status === "done" ? "done" : "active";
      await w.p.addInitScript(() => { window.stage.fleet = { repos: [], error: "not read" }; });
      await loaded(w, () => w.p.reload());
      t.is(`${status}: not known yet`, [await w.run(() => lanes.main.chat.state), await w.count("[data-send]")], ["ok", 1]);
      await w.snapshot(gone);
      await w.sees(`${status}: gone`, () => [lanes.main.chat.state, document.querySelectorAll("[data-send]").length], ["ok", 0]);
    }
  },

  "On a phone with a notch its room is left once: over the notice, not again by the header or a drawer under it": async (t) => {
    const css = (v) => fs.readFileSync(fileURLToPath(new URL("app.css", v.p.url())), "utf8").replace(/env\(safe-area-inset-top\)/g, "59px");
    const v = await t.open("#bullpen/BP-26", { size: "phone" });
    await v.p.addStyleTag({ content: css(v) });
    const tops = () => [".update", ".head", ".drawer-h"].map((s) => { const e = document.querySelector(s); return e && e.getClientRects().length ? parseFloat(getComputedStyle(e).paddingTop) : null; });
    t.is("without it", await v.run(tops), [null, 59, null]);
    await updated(v);
    await v.click("[data-act=diff]");
    await v.sees("with it, and a drawer", tops, [63, 0, 8]);
    await v.click("#update-away");
    await v.sees("put away", tops, [null, 59, 67]);
  },

  "Reload waits while a message is on its way, and says so, and can be pressed once it's answered": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { holding: "act" } });
    await updated(v);
    await v.focus("#reload");
    await v.run(() => { sendFrom(route(), "tell", "one"); sendFrom(route(), "tell", "two"); });
    await v.sees("on its way", notice, [WAITS, false]);
    t.is("the keyboard isn't left on it", await v.at(), "page");
    await v.run(() => { window.before = true; document.getElementById("reload").click(); });
    await v.settle();
    await v.run(() => stage.one());
    await v.sees("the one after it", () => stage.posts.length, 2);
    await v.settle();
    t.is("still", await v.run(notice), [WAITS, false]);
    await v.go("#bullpen/BP-26");
    t.is("whatever chat is shown", await v.run(notice), [WAITS, false]);
    await v.run(() => stage.release());
    await v.sees("answered", notice, [WORDS, true]);
    t.is("it didn't reload by itself", await stayed(v), true);
  },

  "One whose fate isn't known is said before Reload is pressed, is there after it as it was, and isn't sent again; its item still settles it": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: null } });
    await say(v, "x");
    await v.sees("not known", () => sends.map((s) => s.state), ["unknown"]);
    await updated(v);
    t.is("said", await v.run(notice), [`${WORDS} It isn't known whether a message was sent: it stays as it is, and isn't sent again.`, true]);
    await reload(v);
    t.is("there", [await v.run(bubbles), await v.posts()], [[["x", "The server's answer didn't come, so it isn't known whether this was sent. Retry sends it only if it wasn't."]], []]);
    await v.run(() => { stage.page = "v2"; stage.send("page", { version: "v2" }); });
    await v.send("chat", { items: [{ id: "y", kind: "you", text: "x", at: iso(0) }] });
    await v.sees("its item", () => document.querySelectorAll("[data-send]").length, 0);
    await v.sees("nothing to say", notice, [WORDS, true]);
  },

  "Reload waits for a server that isn't there, and says so": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    await updated(v);
    await v.run(() => stage.reconnecting());
    await v.sees("dropped", notice, [`${WORDS} Reconnecting: Reload waits for the server.`, false]);
    await v.run(() => window.dispatchEvent(new Event("online")));
    await v.sees("back", notice, [WORDS, true]);
  },

  "The browser's own reload keeps the same; what was on its way isn't known, what waited behind it wasn't sent, and neither is posted": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { holding: "act" } });
    await say(v, "one");
    await say(v, "two");
    await v.type("half");
    await loaded(v, () => v.p.reload());
    await v.sees("there", bubbles, [["one", "The page was loaded again before the server's answer came, so it isn't known whether this was sent. Retry sends it only if it wasn't."],
      ["two", "Not sent: the one before it wasn't, or may not have been."]]);
    await v.settle();
    t.is("the box, and nothing posted", [await v.run(() => document.getElementById("say").value), await v.posts()], ["half", []]);
    await v.p.fill("#say", "");
    await v.click(".unsent [data-again=edit]");
    await loaded(v, () => v.p.reload());
    t.is("again, as it's left then", [(await v.run(bubbles)).map((b) => b[0]), await v.run(() => document.getElementById("say").value)], [["two"], "one"]);
  },

  "Another tab has its own: none of what's typed or sent in this one, and its own notice": async (t) => {
    const v = await t.open("#bullpen/BP-34", { stage: { answer: NO } });
    await say(v, "one");
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.type("half");
    await updated(v);
    const p = await v.p.context().newPage();
    await p.goto(await v.run(() => location.href)); // without the stand-in: no fleet, and only what a tab keeps
    t.is("what it keeps", await p.evaluate(() => [sends.length, document.getElementById("say").value, document.getElementById("update").hidden]), [0, "", true]);
    await p.close();
    await reload(v);
    t.is("this one's", [(await v.run(bubbles)).map((b) => b[0]), await v.run(() => document.getElementById("say").value)], [["one"], "half"]);
  },

  "What the version before kept is here after its Reload: the box's words, a reply's line, a message refused": async (t) => {
    const v = await t.open("#bullpen/BP-31", { fleet: asks(), stage: { answer: NO } });
    await v.focus("[data-reply] input");
    await v.type("the old one");
    await v.go("#bullpen/BP-34");
    await say(v, "one");
    await v.sees("refused", () => document.querySelectorAll(".unsent").length, 1);
    await v.p.fill("#say", "half");
    await v.run(() => window.addEventListener("pagehide", () => sessionStorage.setItem("over a load",
      JSON.stringify({ v: 1, key: keyOf(route()), typed: $("say").value, drafts: draftsNow(), sends: sends.map(asLeft) }))));
    await loaded(v, () => v.p.reload());
    t.is("the box and the message", [await v.run(() => $("say").value), (await v.run(bubbles)).map((b) => b[0]), await v.posts()], ["half", ["one"], []]);
    await v.go("#bullpen/BP-31");
    await v.sees("the reply's line", () => document.querySelector("[data-reply] input").value, "the old one");
  },

  "What another page's version kept, or isn't whole, is left out, and the page starts": async (t) => {
    for (const kept of ["{", "null", '{"v":2}', '{"v":1,"typed":[]}', '{"v":3,"key":null,"typed":"","drafts":[7],"sends":[null,{"n":1,"state":"going"},{"n":2,"state":"refused"}]}',
      '{"v":1,"key":null,"typed":"","drafts":[7],"sends":[null,{"n":1,"state":"going"},{"n":2,"state":"refused"}]}']) {
      const v = await t.open("#bullpen/BP-34");
      await v.run((k) => { window.addEventListener("pagehide", () => sessionStorage.setItem("over a load", k)); }, kept);
      await loaded(v, () => v.p.reload());
      t.is(kept, [await v.run(() => sends.length), await v.posts(), await v.run(() => sessionStorage.length)], [0, [], 0]);
    }
  },

  "With the browser's storage refused, Reload says what it would lose and doesn't until it's pressed again, unless there's nothing to lose": async (t) => {
    const v = await t.open("#bullpen/BP-34", { refuse: true });
    await v.p.fill("#say", "half");
    await updated(v);
    await v.run(() => { window.before = true; });
    await v.click("#reload");
    await v.settle();
    t.is("said", [await v.run(notice), await stayed(v), await v.run(() => document.getElementById("say").value)],
      [[LOSES, true], true, "half"]);
    t.is("heard", await heard(v), LOSES.slice(WORDS.length + 1));
    await v.run(() => { window.was = document.querySelector("#heard-update span"); });
    await v.p.fill("#say", "");
    await v.sees("cleared: nothing to say", notice, [WORDS, true]);
    await v.p.fill("#say", "again");
    await v.run(() => { // the button moves as the words come: both on it all the same
      for (const detail of [1, 2]) document.getElementById("reload").dispatchEvent(new MouseEvent("click", { detail, bubbles: true }));
    });
    await v.settle();
    t.is("said again, and a double-click isn't an answer", [await v.run(notice), await stayed(v)], [[LOSES, true], true]);
    t.is("heard again", [await heard(v), await v.run(() => document.querySelector("#heard-update span") !== window.was)], [LOSES.slice(WORDS.length + 1), true]);
    await reload(v);
    t.is("pressed again", await v.run(notice), null);
    const w = await t.open("#bullpen/BP-31", { refuse: true, fleet: asks() });
    await w.focus("[data-reply] input");
    await w.type("  ");
    await updated(w);
    await reload(w);
    await w.focus("[data-reply] input");
    await w.type("half");
    await updated(w);
    await w.click("#reload");
    await w.sees("a reply's line", notice, [LOSES, true]);
    await w.task("BP-31", { status: "working", ask: false });
    await w.sees("its question went, and its line", notice, [WORDS, true]);
    await reload(w);
    t.is("nothing to lose", await w.run(notice), null);
  },
};
