// The page's keys (docs/web.md, Keys): what each does and to what, when letters do nothing,
// and where the keyboard goes afterwards. The sidebar's n is sidebar.js's, the ⋯ menu's
// keys header.js's, the width's width.js's.
"use strict";
const { fleet, blocked, task, repo } = require("./data.js");
const { rowOf, foldOf } = require("./lib.js");

const ACCEPT = "bullpen/BP-26/accept {}";
const asked = (v) => v.run(() => { const h = document.querySelector("#confirm h4"); return h && h.textContent; });
/** A needs task whose coordinator asks, in the chat: a card with a reply line. */
const asks = () => {
  const f = fleet();
  f.repos[0].tasks[0].task.ask = true;
  f.repos[0].tasks[0].task.why = "Which folder?";
  return f;
};
const riskier = (v, id = "BP-26") => v.task(id, { risk: { level: "high", why: "changes how accept merges" } });

// Each rule, and its check.
module.exports = {
  // ---------- the sidebar ----------
  "j and k highlight from the row that's open, skip a closed section's rows and open nothing; Enter opens": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    const walk = [];
    for (const k of ["j", "k", "k"]) {
      await v.key(k);
      walk.push((await v.at()).split(" ").pop());
    }
    t.is("the highlight", walk, ["BP-37", "BP-34", "BP-33"]);
    t.is("what's open", await v.hash(), "#bullpen/BP-34");
    await v.snapshot(fleet());
    t.is("after a redraw", await v.at(), "row /state/bullpen/c4 BP-33");
    await v.key("Enter");
    await v.sees("Enter opens it", () => location.hash, "#bullpen/BP-33");
    const w = await t.open("#bullpen/c4");
    await w.click(foldOf());
    await w.focus(rowOf(""));
    await w.key("j");
    t.is("past a closed section", await w.at(), "row /state/orchard/c1");
  },

  "h and l close and open its section: h goes from a task to its header first, l from an open header to its first task": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    const open = () => v.run((s) => document.querySelector(s).getAttribute("aria-expanded"), foldOf());
    for (const [key, at, is] of [["h", "row /state/bullpen/c4", "true"], ["h", "row /state/bullpen/c4", "false"], ["l", "row /state/bullpen/c4", "true"],
      ["l", "row /state/bullpen/c4 BP-31", "true"]]) {
      await v.key(key);
      t.is(`after ${key}`, [await v.at(), await open()], [at, is]);
    }
  },

  "In the list the arrows are j k h l, and Home and End its first and last; a row gone to isn't under its header": async (t) => {
    const v = await t.open("#bullpen/c4");
    await v.key("ArrowDown");
    t.is("not in the list, they aren't its", await v.at(), "page");
    await v.focus(rowOf(""));
    for (const [key, at] of [["ArrowDown", "row /state/bullpen/c4 BP-31"], ["ArrowUp", "row /state/bullpen/c4"], ["End", "quiet "], ["Home", "mission"], ["ArrowDown", "status"], ["ArrowDown", "row /state/bullpen/c4"],
      ["ArrowRight", "row /state/bullpen/c4 BP-31"], ["ArrowLeft", "row /state/bullpen/c4"]]) {
      await v.key(key);
      t.is(`after ${key}`, await v.at(), at);
    }
    await v.focus(foldOf());
    await v.key("ArrowDown");
    t.is("down from a section's arrow", await v.at(), "row /state/bullpen/c4 BP-31");
    const f = blocked(); // a tall header, with its prompt
    f.repos[1].tasks.push(task("OR-13", "todo", "Weigh the crates", "Not started. s starts it.", 5, { coordinator: "c1" }));
    const w = await t.open("", { fleet: f, size: { width: 1280, height: 330 } });
    await w.focus(rowOf("OR-13", "/state/orchard/c1"));
    await w.run((s) => { // the row over it mostly under the header
      const g = document.getElementById("groups");
      g.scrollTop += document.querySelector(s).getBoundingClientRect().top - g.getBoundingClientRect().top - 70;
    }, rowOf("OR-12", "/state/orchard/c1"));
    await w.key("ArrowUp");
    t.is("gone to", await w.at(), "row /state/orchard/c1 OR-12");
    t.is("below its header", await w.run(() => { const el = document.activeElement; return el.getBoundingClientRect().top >= el.closest(".sect").firstChild.getBoundingClientRect().bottom - 1; }), true);
  },

  "The arrows, j and k stop at a header with no coordinator, its arrow, and go on into it": async (t) => {
    const f = fleet();
    f.repos.push(repo("saltmarsh", [], [task("SM-1", "working", "Plant the west bank", "Planting", 4)]));
    for (const [down, up] of [["ArrowDown", "ArrowUp"], ["j", "k"]]) {
      const v = await t.open("", { fleet: f });
      await v.focus(rowOf("OR-12", "/state/orchard/c1"));
      const walk = [];
      for (const k of [down, down, up, up]) {
        await v.key(k);
        walk.push(await v.at());
      }
      t.is(`${down} and ${up}`, walk, ["fold /state/saltmarsh/", "row /state/saltmarsh/ SM-1", "fold /state/saltmarsh/", "row /state/orchard/c1 OR-12"]);
    }
  },

  // ---------- the open task's letters ----------
  "A letter does what the open task's button does, and nothing when it isn't there": async (t) => {
    for (const [id, keys] of [["BP-26", "advg"], ["BP-23", "adv"], ["BP-28", "dvr"], ["BP-35", "ds"], ["BP-33", "vg"], ["BP-34", ""], ["BP-31", ""], ["BP-30", ""]]) {
      const v = await t.open(`#bullpen/${id}`);
      for (const k of "advgsr") {
        const before = (await v.posts()).length;
        await v.key(k);
        await v.settle();
        const did = [await v.top(), (await v.posts()).length - before];
        // g's tour keeps its place (tour --at) as it opens, which marks it toured: that's all it posts
        t.is(`${k} on ${id}`, did, !keys.includes(k) ? ["", 0] : "ad".includes(k) ? ["question", 0] : k === "v" ? ["drawer", 0] : k === "g" ? ["drawer", 1] : ["", 1]);
        await v.key("Escape");
      }
    }
  },

  "A letter is for the task that's open, never the row highlighted": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.focus(rowOf("BP-25"));
    await v.key("a");
    t.is("what it asks", await asked(v), "BP-26: Accept and merge into main?");
  },

  "While the page is Reconnecting no letter acts, and y waits for it to pass": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("a");
    await v.run(() => stage.reconnecting());
    await v.key("y");
    t.is("y", [await v.top(), await v.posts()], ["question", []]);
    await v.key("Escape", "a", "d", "v", "g");
    t.is("the letters", [await v.top(), await v.posts()], ["", []]);
    await v.snapshot(fleet());
    await v.key("a", "y");
    t.is("once it's back", await v.posts(), [ACCEPT]);
  },

  "i puts the cursor in the message box, Esc takes it out, and a letter typed there is typed": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("i");
    t.is("i", await v.at(), "say");
    await v.type("adjny?");
    t.is("typed", [await v.p.inputValue("#say"), await v.top(), await v.hash()], ["adjny?", "", "#bullpen/BP-26"]);
    await v.key("Escape");
    t.is("Esc", await v.at(), "page");
  },

  "? lists the keys and takes them away, the sidebar's ? too; the rest of the page takes nothing meanwhile": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("?");
    t.is("the list, the page inert", [await v.top(), await v.run(() => document.getElementById("app").inert)], ["list", true]);
    await v.key("a", "j", "n", "v");
    t.is("letters under it", [await v.top(), await v.hash()], ["list", "#bullpen/BP-26"]);
    await v.key("?");
    t.is("away again", [await v.top(), await v.run(() => document.getElementById("app").inert)], ["", false]);
    await v.click("#help");
    t.is("by its button", await v.top(), "list");
  },

  "Each button's tooltip has its key, and the list of keys has every one": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    t.is("the tooltips", await v.run(() => Object.fromEntries([...document.querySelectorAll("#strip [data-act], #menu [data-act]")].map((e) => [e.dataset.act,
      [e.title, e.getAttribute("aria-keyshortcuts")]]))),
      { drop: ["Key: d", "d"], diff: ["Key: v", "v"], tour: ["Key: g", "g"], accept: ["Key: a", "a"] });
    t.is("not listed", await v.run(() => [...Object.keys(ACT_KEYS),
      ...Object.keys(SIDE_KEYS)].filter((k) => !KEYS.some(([, keys]) => keys.some(([ks]) => ks.split(" ").includes(k))))), []);
  },

  // ---------- the question ----------
  "Accept takes two keys: a only asks, y says yes, once; under a question only y, Esc and ? work": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("a");
    t.is("a", [await asked(v), await v.posts()], ["BP-26: Accept and merge into main?", []]);
    await v.key("a", "d", "v", "j", "n", "i");
    t.is("other letters", [await asked(v), await v.at(), await v.hash()], ["BP-26: Accept and merge into main?", "question yes", "#bullpen/BP-26"]);
    await v.key("y", "y");
    await v.sees("y, twice", () => stage.posts, [ACCEPT]);
    const w = await t.open("#bullpen/BP-26");
    await w.key("a", "Escape", "y");
    t.is("Esc, then y", [await w.top(), await w.posts()], ["", []]);
  },

  "The question is the task's it names: it closes when another is opened, or when that one isn't as it was": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("a");
    await v.go("#bullpen/BP-25");
    t.is("another is opened", await v.top(), "");
    await v.key("a");
    await v.task("BP-25", { status: "working" });
    t.is("it isn't ready now", await v.top(), "");
    await v.key("y");
    t.is("y then", await v.posts(), []);
  },

  "A question that changes takes no y, Enter or Space for a second, by when the key went down": async (t) => {
    for (const key of ["y", "Enter", "Space"]) {
      const v = await t.open("#bullpen/BP-26", { clock: true });
      await v.key("a");
      await riskier(v);
      await v.pass(600);
      await v.key(key);
      t.is(`${key} too soon`, [await v.top(), await v.posts()], ["question", []]);
      await v.pass(600);
      await v.key(key);
      await v.sees(`${key} a second after`, () => stage.posts, [ACCEPT]);
    }
    const held = await t.open("#bullpen/BP-26", { clock: true });
    await held.key("a");
    await held.p.keyboard.down("Space");
    await riskier(held);
    await held.pass(1300);
    await held.p.keyboard.up("Space");
    await held.settle();
    t.is("a Space held over the change", [await held.top(), await held.posts()], ["question", []]);
  },

  "A question changed in the review's verdict alone takes no y for a second; one that ⌘K or the list was over neither": async (t) => {
    const v = await t.open("#bullpen/BP-26", { clock: true });
    await v.key("a");
    await v.pass(2000);
    await v.task("BP-26", { review: { kind: "full", round: 1, verdict: "changes" } });
    await v.key("y");
    t.is("another verdict", [await v.top(), await v.posts()], ["question", []]);
    for (const over of [["Control+k", "Escape"], ["?", "Escape"]]) {
      await v.pass(1500);
      await v.key(...over, "y");
      t.is(`after ${over}`, [await v.top(), await v.posts()], ["question", []]);
    }
    await v.pass(1500);
    await v.key("y");
    await v.sees("then y", () => stage.posts, [ACCEPT]);
  },

  "Drop anyway has no key: y doesn't answer it, Cancel has the focus when it opens, and it's pressed by a click or Tab": async (t) => {
    const refused = async () => {
      const v = await t.open("#bullpen/BP-28", { stage: { answer: { ok: true, running: true, act: "1.7" } } });
      await v.key("d", "y");
      await v.sees("the drop is running", () => [stage.posts, (act.running.get("bullpen/BP-28") || {}).id], [["bullpen/BP-28/drop {}"], "1.7"]);
      return v;
    };
    const done = { act: "1.7", repo: "bullpen", task: "BP-28", action: "drop", ok: false, error: "uncommitted changes", force: true };
    const v = await refused();
    await v.send("done", done);
    t.is("it asks, on Cancel", [await asked(v), await v.at()], ["BP-28: Discard uncommitted changes?", "question no"]);
    await v.key("y");
    t.is("y", [await v.top(), (await v.posts()).length], ["question", 1]);
    await v.key("Enter");
    t.is("Enter is Cancel", [await v.top(), (await v.posts()).length], ["", 1]);
    const w = await refused();
    await w.key("i");
    await w.send("done", done);
    t.is("what's typed in keeps the cursor", [await w.top(), await w.at()], ["question", "say"]);
    await w.click("#confirm [data-confirm=yes]");
    t.is("a click", (await w.posts())[1], 'bullpen/BP-28/drop {"force":true}');
  },

  // ---------- when letters do nothing ----------
  "A held key does nothing after its first press, but for j, k and the arrows": async (t) => {
    const hold = async (v, key, n = 4) => {
      for (let i = 0; i < n; i++) await v.p.keyboard.down(key);
      await v.p.keyboard.up(key);
      await v.settle();
    };
    const v = await t.open("#bullpen/BP-26");
    await hold(v, "j", 3);
    t.is("a held j goes on", await v.at(), "row /state/bullpen/c4 BP-34");
    await v.focus("#strip [data-act=accept]");
    await hold(v, "Enter");
    t.is("a held Enter on Accept only asks", [await v.top(), await v.posts()], ["question", []]);
    await v.key("Escape");
    await v.focus("#more");
    await hold(v, "Enter");
    t.is("on ⋯ it only opens the menu", await v.top(), "menu");
    await v.key("Escape");
    await hold(v, "?");
    t.is("a held ? opens the list", await v.top(), "list");
    await v.key("Escape");
    const was = await v.hash();
    await hold(v, "n");
    await v.sees("a held n goes to one", (h) => location.hash !== h, true, was);
    t.is("the next only", await v.hash(), "#bullpen/BP-23");
  },

  "Letters do nothing with ctrl, alt or ⌘ held, while composing, in a text field, or while ⌘K is open": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    for (const held of ["Control", "Alt", "Meta"]) {
      await v.key(`${held}+a`);
      t.is(`${held} and a`, await v.top(), "");
    }
    await v.run(() => {
      for (const how of [{ isComposing: true }, { keyCode: 229 }]) document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "a", bubbles: true, ...how }));
    });
    t.is("while composing", await v.top(), "");
    await v.key("i");
    await v.run(() => document.getElementById("say").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, isComposing: true })));
    t.is("Enter that ends a composition sends nothing", await v.posts(), []);
    await v.key("Control+k");
    await v.type("dya");
    t.is("in ⌘K", [await v.top(), await v.p.inputValue("#pal-in"), await v.posts()], ["jump", "dya", []]);
  },

  "In a drawer only Esc and ? work": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("v", "a", "d", "j", "n", "g", "y");
    await v.settle();
    t.is("the rest", [await v.top(), await v.hash(), await v.posts(), await v.run(() => act.drawer.kind)], ["drawer", "#bullpen/BP-26", [], "diff"]);
    await v.key("?");
    t.is("?", await v.top(), "list");
  },

  "Esc closes one thing a press, the one on top first": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.key("v", "?", "Control+k");
    const tops = [await v.top()];
    for (let i = 0; i < 3; i++) {
      await v.key("Escape");
      tops.push(await v.top());
    }
    t.is("⌘K closes the list it's over; then what's under it", tops, ["jump", "drawer", "", ""]);
    const w = await t.open("#bullpen/BP-26");
    await w.key("v");
    await w.click("#strip [data-act=accept]", { force: true }).catch(() => {});
    await w.run(() => { if (!act.confirm) choose("accept"); });
    t.is("a question over a drawer", await w.top(), "question");
    await w.key("Escape");
    t.is("the question first", await w.top(), "drawer");
  },

  // ---------- typing on ----------
  "What's typed on after a message's Enter goes in the box, which keeps the cursor: none of it is letters, on its way, sent or refused": async (t) => {
    for (const answer of [{ ok: true, said: "" }, { ok: false, error: "It's at a prompt" }, null]) {
      const v = await t.open("#bullpen/BP-26", { stage: { holding: "act", answer } });
      await v.key("i");
      await v.type("hello");
      await v.key("Enter");
      await v.type("ayn");
      t.is("on its way", [await v.at(), await v.p.inputValue("#say"), await v.top(), await v.posts(), await v.hash()],
        ["say", "ayn", "", ['bullpen/BP-26/tell {"text":"hello"}'], "#bullpen/BP-26"]);
      await v.run(() => stage.release());
      await v.sees("answered", () => sends.some((s) => s.state === "going"), false);
      await v.type("dy");
      t.is("answered", [await v.at(), await v.p.inputValue("#say"), await v.top(), (await v.posts()).length], ["say", "ayndy", "", 1]);
    }
  },

  "An answer moves the cursor of no one who has gone elsewhere meanwhile": async (t) => {
    for (const [how, goes] of [["a click", (v) => v.click("#more")], ["Esc", (v) => v.key("Escape")], ["j", (v) => v.key("Escape", "j")]]) {
      for (const answer of [{ ok: true, said: "" }, { ok: false, error: "No." }]) {
        const v = await t.open("#bullpen/BP-26", { stage: { holding: "act", answer } });
        await v.key("i");
        await v.type("hello");
        await v.key("Enter");
        await goes(v);
        const there = await v.at();
        t.is(`${how} leaves the box`, there === "say", false);
        await v.run(() => stage.release());
        await v.sees(`answered, after ${how}`, () => sends.some((s) => s.state === "going"), false);
        await v.settle();
        t.is(`the keyboard stays where ${how} put it`, await v.at(), there);
      }
    }
  },

  "What's typed on while a message is sent isn't letters, also once Drop anyway asks meanwhile": async (t) => {
    const v = await t.open("#bullpen/BP-28", { stage: { answer: { ok: true, running: true, act: "1.7" } } });
    await v.key("d", "y");
    await v.sees("the drop is running", () => (act.running.get("bullpen/BP-28") || {}).id, "1.7");
    await v.stage({ holding: "act" });
    await v.key("i");
    await v.type("hello");
    await v.key("Enter");
    await v.type("wait");
    await v.send("done", { act: "1.7", repo: "bullpen", task: "BP-28", action: "drop", ok: false, error: "uncommitted changes", force: true });
    await v.type(" and also my row");
    await v.key("Enter");
    await v.settle();
    t.is("what was done", [await v.posts(), await v.hash(), await v.at(), await v.top()],
      [["bullpen/BP-28/drop {}", 'bullpen/BP-28/tell {"text":"hello"}'], "#bullpen/BP-28", "say", "question"]);
  },

  "A press that isn't a key's own (a screen reader's) is judged by itself, however a key went down before the question changed": async (t) => {
    const v = await t.open("#bullpen/BP-26", { clock: true });
    await v.key("a", "Tab", "Shift+Tab");
    await riskier(v);
    await v.pass(5000);
    await v.run(() => document.querySelector("#confirm [data-confirm=yes]").click());
    await v.settle();
    t.is("pressed 5 seconds after", await v.posts(), [ACCEPT]);
  },

  "A Space held over a change says nothing, though another key goes down meanwhile": async (t) => {
    const v = await t.open("#bullpen/BP-26", { clock: true });
    await v.key("a");
    await v.p.keyboard.down("Space");
    await riskier(v);
    await v.pass(1300);
    await v.key("Shift");
    await v.p.keyboard.up("Space");
    await v.settle();
    t.is("posted", await v.posts(), []);
  },

  "What's typed on after a reply's Enter goes in its line, which keeps the cursor; once its card goes, none of it is letters for half a second": async (t) => {
    const reply = async (stage) => {
      const v = await t.open("#bullpen/BP-31", { fleet: asks(), clock: true, stage });
      await v.focus("[data-reply] input");
      await v.type("yes");
      await v.key("Enter");
      return v;
    };
    const sent = 'bullpen/BP-31/reply {"text":"yes"}';
    const line = () => [document.activeElement.name, document.activeElement.value];
    let v = await reply({ holding: "act" });
    await v.key("n", "a", "y");
    t.is("on its way", [await v.run(line), await v.hash(), await v.top(), await v.posts()], [["answer", "nay"], "#bullpen/BP-31", "", [sent]]);
    v = await reply({});
    await v.task("BP-31", { ask: false });
    t.is("its card went", [await v.count("[data-reply]"), await v.at()], [0, "page"]);
    await v.key("n");
    t.is("just after", await v.hash(), "#bullpen/BP-31");
    await v.pass(2500);
    await v.key("n");
    await v.sees("after a pause n works", () => location.hash, "#bullpen/BP-25");
    v = await reply({ answer: { ok: false, error: "No." } });
    await v.sees("refused", () => document.querySelectorAll(".card .unsent").length, 1);
    t.is("the line still has the cursor", await v.run(line), ["answer", ""]);
  },

  "When a text field goes from under what's typed into it, what's typed on isn't letters until a pause of 2 seconds": async (t) => {
    const v = await t.open("#bullpen/BP-31", { fleet: asks(), clock: true });
    await v.focus("[data-reply] input");
    await v.type("the o");
    await v.task("BP-31", { ask: false }); // answered elsewhere, and its chat says so
    await v.send("chat", { items: [{ id: "more", kind: "coordinator", text: "The old one." }] });
    t.is("the line went", [await v.count("[data-reply]"), await v.at()], [0, "page"]);
    await v.key("n");
    await v.pass(1500);
    await v.key("n");
    t.is("typed on", await v.hash(), "#bullpen/BP-31");
    await v.pass(2200);
    await v.key("n");
    await v.sees("after a pause", () => location.hash, "#bullpen/BP-25");
  },

  // ---------- afterwards ----------
  "Afterwards the keyboard is back where it was: a row, a task's button, or the page, never the message box": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    for (const [from, at] of [[rowOf("BP-34"), "row /state/bullpen/c4 BP-34"], ["#strip [data-act=tour]", "tour"], ["#say", "page"]]) {
      for (const [open, close] of [["a", "Escape"], ["v", "Escape"], ["?", "Escape"], ["Control+k", "Escape"]]) {
        await v.focus(from);
        if (from === "#say") await v.key("Escape");
        await v.key(open);
        await v.settle();
        await v.key(close);
        t.is(`${open} from ${from}, closed`, await v.at(), at);
      }
    }
    await v.focus("#say");
    await v.click("#strip [data-act=accept]");
    await v.key("Escape");
    t.is("from the box, by a click: not the box", (await v.at()) === "say", false);
    await v.focus("#say");
    await v.click("#more");
    await v.key("Escape");
    t.is("from the box, by ⋯", await v.at(), "more-btn");
  },

  "A drawer has the keyboard when it opens, and again after ⌘K, the list, a redraw or going to >_, so the arrows scroll it": async (t) => {
    const long = { files: [{ path: "a.rs", added: 200, removed: 0, hunks: [{ at: "@@", lines: Array(200).fill("+added") }] }] };
    const v = await t.open("#bullpen/BP-26", { stage: { diff: long } });
    await v.key("v");
    await v.sees("its diff is there", () => document.querySelectorAll("#drawer .l").length, 200);
    t.is("opened", await v.at(), "drawer-b");
    for (const over of ["Control+k", "?"]) {
      await v.key(over);
      await v.run(() => drawDrawer());
      await v.key("Escape");
      t.is(`after ${over}`, await v.at(), "drawer-b");
    }
    await v.go("#bullpen/BP-26/term");
    t.is("in >_", [await v.top(), await v.at()], ["drawer", "drawer-b"]);
    await v.key("ArrowDown");
    await v.sees("the arrows scroll it", () => document.querySelector(".drawer-b").scrollTop > 0, true);
  },

  "⌘K finds by ID, title or repository, its first row Mission and the next the next that needs you; Enter goes to the row picked": async (t) => {
    const v = await t.open("#bullpen/BP-34");
    await v.key("Control+k");
    t.is("its first rows", await v.run(() => [...document.querySelectorAll(".pal-row .tt")].slice(0, 2).map((e) => e.textContent.split(":")[0])),
      ["Mission", "The next that needs you"]);
    await v.key("Enter");
    await v.sees("Enter goes to Mission", () => location.hash, "#mission");
    await v.key("Control+k");
    await v.p.fill("#pal-in", "miss");
    t.is("found by its name", await v.text(".pal-row .tt"), "Mission: the whole fleet");
    for (const [q, id] of [["BP-33", "BP-33"], ["harvest", "OR-12"], ["lanternroom", "c1"]]) {
      await v.p.fill("#pal-in", q);
      t.is(`for ${q}`, await v.text(".pal-row .id"), id);
    }
    t.is("by a repository: its tasks too", await v.count(".pal-row"), 2);
    await v.p.fill("#pal-in", "BP-3");
    await v.key("ArrowDown", "Enter");
    const second = await v.run(() => rows.filter((r) => /BP-3/.test(r.id)).map((r) => r.id)[1]);
    await v.sees("the second", () => location.hash, `#bullpen/${second}`);
  },
};
