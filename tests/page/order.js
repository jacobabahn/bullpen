// The order of the sidebar's sections: moved by dragging a header or with alt and an arrow,
// kept in the browser, and the way back.
"use strict";
const { fleet, many, coord, repo, task } = require("./data.js");
const { known, rowOf, foldOf } = require("./lib.js");

/** A snapshot of repositories a, b, c, each with one coordinator and a task; those in `gone` in Quiet. */
const abc = (gone = "", names = "abc") => ({ repos: [...names].map((n) => repo(n, [coord("c1", gone.includes(n) ? "gone" : "working", 5, n)],
  gone.includes(n) ? [] : [task(`${n}-1`, "working", "Count a paste's lines once", "Running the tests", 5, { coordinator: "c1" })])) });
/** The repositories of the sections, as shown, without Quiet's. */
const shown = () => [...document.querySelectorAll("#groups > .sect:not(.quiet)")].map((e) => e.getAttribute("aria-label").split(" ")[0]).join(" ");
const head = (name) => rowOf("", `/state/${name}/c1`);
/** Take a section's header by the mouse and go to a height over another's, without letting go. */
async function carryTo(v, from, to, at = 0.2) {
  const box = (s) => v.run((x) => { const r = document.querySelector(x).closest(".sect-h").getBoundingClientRect(); return { x: r.left + 90, y: r.top, h: r.height }; },
    s);
  const a = await box(head(from)), b = await box(head(to));
  await v.p.mouse.move(a.x, a.y + a.h / 2);
  await v.p.mouse.down();
  await v.p.mouse.move(a.x, a.y + a.h / 2 + 8);
  await v.p.mouse.move(b.x, b.y + b.h * at);
  await v.sees("it's carried", () => !!document.querySelector(".carry"), true);
  await v.settle();
}

// Each rule, and its check.
module.exports = {
  "Alt and an arrow move a section one place: its header keeps the keyboard, its place is said, and it's kept in the browser": async (t) => {
    const v = await t.open("", { fleet: abc() });
    await v.focus(head("a"));
    for (const [key, order] of [["ArrowDown", "b a c"], ["ArrowDown", "b c a"], ["ArrowDown", "b c a"], ["ArrowUp", "b a c"]]) {
      await v.key(`Alt+${key}`);
      t.is(`after alt and ${key}`, [await v.run(shown), await v.at()], [order, "row /state/a/c1"]);
    }
    t.is("said", await v.text(".hear[role=status]"), "a c1, 2 of 3");
    await v.p.reload();
    await v.drawn();
    t.is("over a reload", await v.run(shown), "b a c");
    await v.focus(rowOf("a-1", "/state/a/c1"));
    await v.key("Alt+ArrowUp");
    t.is("on a task it's nothing", await v.run(shown), "b a c");
  },

  "Default order, at the list's end, is there only when the order differs, and goes back to the server's": async (t) => {
    const v = await t.open("", { fleet: abc() });
    t.is("to begin with", await v.count(".order-back"), 0);
    await v.focus(head("a"));
    await v.key("Alt+ArrowDown");
    t.is("moved", [await v.count(".order-back"), await v.run(() => document.getElementById("groups").lastElementChild.matches(".order-back"))], [1, true]);
    await v.key("Alt+ArrowUp");
    t.is("moved back by hand", [await v.count(".order-back"), await v.kept("order")], [0, []]);
    await v.key("Alt+ArrowDown");
    await v.click(".order-back");
    t.is("pressed", [await v.run(shown), await v.count(".order-back"), await v.kept("order")], ["a b c", 0, []]);
  },

  "A move undone by hand is undone with something in Quiet too": async (t) => {
    const v = await t.open("", { fleet: abc("b") });
    await v.focus(head("a"));
    await v.key("Alt+ArrowDown", "Alt+ArrowUp");
    t.is("kept", await v.kept("order"), []);
    await v.snapshot(abc());
    t.is("once it lives again", [await v.run(shown), await v.count(".order-back")], ["a b c", 0]);
  },

  "From Default order up goes to the last row, and down, j and the sideways arrows stay": async (t) => {
    const v = await t.open("", { fleet: abc() });
    await v.focus(head("a"));
    await v.key("Alt+ArrowDown", "End");
    t.is("End", await v.at(), "order");
    await v.key("ArrowDown", "j", "l", "h");
    t.is("down and sideways", await v.at(), "order");
    for (const k of ["ArrowUp", "k"]) {
      await v.focus(".order-back");
      await v.key(k);
      t.is(k, await v.at(), "row /state/c/c1 c-1");
    }
  },

  "A redraw doesn't put the keyboard on Default order when the last section goes": known("L49", async (t) => {
    for (const next of [abc("", "bc"), abc("a")]) {
      const v = await t.open("", { fleet: abc() });
      await v.focus(head("a"));
      await v.key("Alt+ArrowDown", "Alt+ArrowDown");
      await v.focus(head("c"));
      await v.key("Alt+ArrowUp");
      await v.focus(head("a"));
      t.is("the last", await v.run(shown), "c b a");
      await v.snapshot(next);
      t.is("the keyboard", (await v.at()) === "order", false);
    }
  }),

  "A section dragged by its header goes where the line is; a press, or one on its arrow, is still that": async (t) => {
    const v = await t.open("", { fleet: abc() });
    await carryTo(v, "c", "a");
    t.is("the line, and its tasks hidden", await v.run(() => [document.querySelector(".carry-line").hidden, document.querySelector(".sect.carried .nest").offsetHeight]),
      [false, 0]);
    await v.p.mouse.up();
    await v.sees("let go", shown, "c a b");
    t.is("nothing left of the drag, nor opened", [await v.count(".carry, .carry-line, .carried"), await v.hash()], [0, "#mission"]);
    await v.row("", "/state/b/c1");
    await v.sees("a press opens its chat", () => location.hash, "#b/c1");
    const box = await v.p.locator(foldOf("/state/b/c1")).boundingBox();
    await v.p.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await v.p.mouse.down();
    await v.p.mouse.move(box.x + box.width / 2, box.y - 90);
    await v.settle();
    t.is("from its arrow there's no drag", await v.count(".carry"), 0);
    await v.p.mouse.up();
  },

  "A drag starts after 5 px, so a press is still a press; a touch is never one": async (t) => {
    const v = await t.open("", { fleet: abc() });
    const { x, y } = await v.run((s) => { const r = document.querySelector(s).getBoundingClientRect(); return { x: r.left + 60, y: r.top + r.height / 2 }; }, head("b"));
    await v.p.mouse.move(x, y);
    await v.p.mouse.down();
    await v.p.mouse.move(x, y + 4);
    await v.settle();
    t.is("4 px", await v.count(".carry"), 0);
    await v.p.mouse.up();
    await v.sees("let go there, its chat opens", () => location.hash, "#b/c1");
    await v.p.mouse.down();
    await v.p.mouse.move(x, y + 10);
    await v.settle();
    t.is("6 px", await v.count(".carry"), 1);
    await v.key("Escape");
    await v.p.mouse.up();
    await v.run(([s, px, py]) => { // a finger's pointer, the same way
      const say = (kind, to) => document.querySelector(s).dispatchEvent(new PointerEvent(kind,
        { pointerType: "touch", pointerId: 7, isPrimary: true, button: 0, buttons: 1, clientX: px, clientY: to, bubbles: true }));
      say("pointerdown", py);
      say("pointermove", py + 40);
    }, [head("b"), x, y]);
    await v.settle();
    t.is("a touch, 40 px", await v.count(".carry"), 0);
  },

  "Of the coordinators that went, the latest 50 have their places kept": async (t) => {
    const gone = [...Array(51).keys()].map((i) => [`/state/gone${i}/c1`, 1000 + i]);
    const v = await t.open("", { fleet: abc(), storage: { order: JSON.stringify(gone) } });
    await v.focus(head("a"));
    await v.key("Alt+ArrowDown");
    const kept = (await v.kept("order")).map(([k]) => k).filter((k) => k.includes("gone"));
    t.is("how many, and the one that went first", [kept.length, kept.includes("/state/gone0/c1"), kept.includes("/state/gone50/c1")], [50, false, true]);
  },

  "Esc, or letting go outside the list, puts a dragged section back; Esc is the drag's alone": async (t) => {
    const v = await t.open("#a/c1", { fleet: abc() });
    await v.focus("#say");
    await carryTo(v, "c", "a");
    await v.key("Escape");
    t.is("Esc", [await v.count(".carry"), await v.run(shown), await v.at()], [0, "a b c", "say"]);
    await v.p.mouse.up();
    await carryTo(v, "c", "a");
    await v.p.mouse.move(800, 300);
    await v.p.mouse.up();
    t.is("outside", [await v.count(".carry"), await v.run(shown), await v.kept("order")], [0, "a b c", null]);
  },

  "What a snapshot changes during a drag is drawn once it's let go; a section that goes ends its drag": async (t) => {
    const v = await t.open("", { fleet: abc() });
    await carryTo(v, "c", "a");
    await v.snapshot(abc("", "abcd"));
    t.is("meanwhile", await v.run(shown), "a b c");
    await v.p.mouse.up();
    await v.sees("let go", shown, "c a b d");
    await carryTo(v, "c", "b");
    await v.snapshot(abc("", "abd"));
    t.is("it went", [await v.count(".carry"), await v.run(shown)], [0, "a b d"]);
    await v.p.mouse.up();
  },

  "A section let go while the list scrolls by itself lands, with nothing thrown": async (t) => {
    const v = await t.open("", { fleet: many(), size: { width: 1280, height: 500 } });
    const { x, y, end } = await v.run(() => {
      const r = document.querySelector("#groups .sect-h").getBoundingClientRect(), box = document.getElementById("groups").getBoundingClientRect();
      return { x: r.left + 90, y: r.top + 20, end: box.bottom - 15 };
    });
    await v.p.mouse.move(x, y);
    await v.p.mouse.down();
    await v.p.mouse.move(x, y + 60);
    await v.p.mouse.move(x, end);
    await v.sees("it scrolls", () => document.getElementById("groups").scrollTop > 60, true);
    await v.p.mouse.up();
    await v.sees("it's dropped, lower", () => [!!document.querySelector(".carry"), document.querySelector("#groups > .sect").getAttribute("aria-label") === "bullpen c1"],
      [false, false]);
    await v.settle(); // a frame it left would throw now (run.js)
  },

  "A new coordinator goes last, one that comes back has its place, and a repository's only one keeps it whatever its number": async (t) => {
    const v = await t.open("", { fleet: abc() });
    await v.focus(head("c"));
    await v.key("Alt+ArrowUp", "Alt+ArrowUp");
    await v.snapshot(abc("", "dabc"));
    t.is("a new one", await v.run(shown), "c a b d");
    await v.snapshot(abc("", "dab"));
    await v.snapshot(abc("", "dabc"));
    t.is("one back", await v.run(shown), "c a b d");
    const f = abc("", "dabc");
    f.repos[3].coordinators[0].id = "c7";
    f.repos[3].tasks[0].task.coordinator = "c7";
    await v.snapshot(f);
    t.is("another number", await v.run(shown), "c a b d");
  },

  "Mission's repositories are in the order shown; with storage refused a move lasts for the visit": async (t) => {
    const v = await t.open("", { fleet: abc(), storage: { order: JSON.stringify([["/state/b/c1", 1], ["/state/a/c1", 1]]) } });
    const cards = () => [...document.querySelectorAll(".repo-c .name")].map((e) => e.textContent).join(" ");
    t.is("Mission's cards", [await v.hash(), await v.run(shown), await v.run(cards)], ["#mission", "b a c", "b a c"]);
    const w = await t.open("", { fleet: abc(), refuse: true });
    await w.focus(head("a"));
    await w.key("Alt+ArrowDown");
    t.is("refused", await w.run(shown), "b a c");
    const x = await t.open("", { fleet: abc(), storage: { order: '[["x"],3,["/state/c/c1",1],["/state/c/c1",2]]' } });
    t.is("what isn't an order in it", await x.run(shown), "c a b");
  },

  "The sections' arrows are one column, each in the middle of its box": async (t) => {
    const v = await t.open("", { fleet: fleet() });
    await v.click(foldOf());
    t.is("their places", await v.run(() => {
      const at = [...document.querySelectorAll(".sect-h .fold")].map((b) => {
        const c = b.querySelector(".chev").getBoundingClientRect(), r = b.getBoundingClientRect();
        return [Math.round(c.left + c.width / 2), Math.abs(c.top + c.height / 2 - r.top - r.height / 2) < 1];
      });
      return [new Set(at.map((a) => a[0])).size, at.every((a) => a[1])];
    }), [1, true]);
  },
};
