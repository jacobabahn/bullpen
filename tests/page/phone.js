// The page on a phone (720 px wide or less, touch): the list as a screen of its own, sizes
// to press, and nothing wider than the phone.
"use strict";
const { CHAT, fleet, blocked, many, counted, iso } = require("./data.js");

const asking = { who: "worker", id: "p1", question: "Do you want to proceed?", asked: ["Bash command", "rm -r " + "build/cache/".repeat(20)],
  options: [{ key: "1", label: "Yes" }, { key: "2", label: "No" }] };

// Each rule, and its check.
module.exports = {
  "A phone opens on the list, which fills it; a row opens its chat, and back goes to where the list was, the row outlined": async (t) => {
    const v = await t.open("", { size: "phone", fleet: many() });
    t.is("the list", [await v.hash(), await v.run(() => document.getElementById("side").offsetWidth), await v.run(() => document.getElementById("main").offsetWidth)],
      ["", 390, 0]);
    await v.run(() => { document.getElementById("groups").scrollTop = 300; });
    await v.settle();
    const { id, hash, x, y } = await v.run(() => { // one that's in sight, so that a tap needn't scroll to it
      const box = document.getElementById("groups").getBoundingClientRect(),
        row = [...document.querySelectorAll("#groups .nest a.row")].find((e) => e.getBoundingClientRect().top > box.top + 150);
      return { id: row.querySelector(".id").textContent, hash: row.hash, x: 150, y: row.getBoundingClientRect().top + 12 };
    });
    await v.p.touchscreen.tap(x, y);
    await v.sees("its chat fills it", () => [location.hash, document.getElementById("side").offsetWidth, document.getElementById("main").offsetWidth], [hash, 0, 390]);
    await v.p.tap(".back");
    await v.sees("back", () => [location.hash, document.getElementById("groups").scrollTop, document.querySelector("#groups .was .id").textContent], ["", 300, id]);
  },

  "The list's rows and buttons are 44 px or more, it doesn't scroll sideways, and there's no list of keys": async (t) => {
    for (const size of ["phone", "narrow"]) {
      const v = await t.open("", { size, fleet: blocked() });
      for (const s of ['[data-side="done"]', '[data-side="quiet"]']) await v.p.tap(`#side ${s}`);
      t.is(`${size}: small`, await v.small("#side a.row, #side a.home-half, #side button:not(.beyond)"), []);
      t.is(`${size}: sideways`, [await v.sideways(), await v.run(() => { const g = document.getElementById("groups"); return g.scrollWidth <= g.clientWidth; })],
        [[], true]);
      t.is(`${size}: the keys' button`, await v.run(() => document.getElementById("help").getClientRects().length), 0);
    }
  },

  "The counts' presses don't overlap when they wrap, and the list's top stays where it is": async (t) => {
    for (const [counts, width] of [[[15, 13, 16], 360], [[2, 1, 3], 390], [[1, 1, 1], 320]]) {
      const v = await t.open("", { size: "phone", fleet: counted(...counts) });
      await v.size(width, 664);
      t.is(`${counts} at ${width}`, await v.run(async () => {
        const box = document.getElementById("groups"), tops = new Set(), others = [];
        for (let y = 0; y <= box.scrollHeight; y += 150) {
          box.scrollTop = y;
          await new Promise((go) => requestAnimationFrame(() => requestAnimationFrame(go)));
          tops.add(box.getBoundingClientRect().top);
          for (const c of document.querySelectorAll(".count")) {
            const r = c.querySelector(".chip").getBoundingClientRect();
            for (const [x, at] of [[r.left + 3, r.top + r.height / 2], [r.right - 3, r.top + r.height / 2], [r.left + r.width / 2, r.top + 1],
              [r.left + r.width / 2, r.bottom - 1]]) {
              const hit = document.elementFromPoint(x, at);
              if (!hit || hit.closest(".count") !== c) others.push(c.dataset.kind);
            }
          }
        }
        return [tops.size, others.slice(0, 3)];
      }), [1, []]);
    }
  },

  "A thread fits: nothing sideways, covered, too small to press or cut, the strip's decision the widest button, and room for the chat": async (t) => {
    for (const size of ["phone", "narrow"]) {
      const v = await t.open("#bullpen/c4", { size, theme: size === "phone" ? "dark" : "light" });
      for (const hash of ["#bullpen/BP-25", "#bullpen/BP-26/reviewer/term", "#bullpen/BP-28", "#bullpen/BP-23", "#bullpen/BP-35", "#bullpen/BP-33", "#bullpen/BP-31"]) {
        await v.go(hash);
        const at = `${hash}, ${size}`, buttons = ".head a, .head button, #strip a, #strip button";
        t.is(`${at}: sideways`, await v.sideways(), []);
        t.is(`${at}: covered`, await v.covered(buttons), []);
        t.is(`${at}: small`, await v.small(".head a, .head button, #strip button"), []);
        t.is(`${at}: too faint`, await v.faint(".head, #strip"), []);
        t.is(`${at}: the rest`, await v.run(() => {
          const go = document.querySelector("#strip .go"), all = [...document.querySelectorAll("#strip .btn")];
          return { widest: !go || all.every((b) => b === go || b.offsetWidth < go.offsetWidth),
            cut: all.filter((b) => { const s = b.querySelector("span"); return s.scrollWidth > s.clientWidth + 1; }).length,
            room: (document.getElementById("scroll") || document.getElementById("term")).clientHeight >= 200 };
        }), { widest: true, cut: 0, room: true });
        t.is(`${at}: at its end`, await v.atEnd(), true);
      }
    }
  },

  "Worker/Reviewer is a row of its own under the header, the strip's words one line and its buttons the next": async (t) => {
    const v = await t.open("#bullpen/BP-26", { size: "phone" });
    t.is("in rows", await v.run(() => {
      const box = (s) => document.querySelector(s).getBoundingClientRect();
      return [box(".seg").top >= box(".head-title").bottom, box(".seg").width >= 390 - 24, box(".strip-acts").top >= box(".strip-words").bottom,
        box(".strip-words").height < 30];
    }), [true, true, true, true]);
  },

  "What a button says while its action runs fits at 320 px": async (t) => {
    const v = await t.open("#bullpen/BP-26", { size: "narrow" });
    for (const action of ["tour", "accept", "drop"]) {
      await v.run((a) => { act.running.set("bullpen/BP-26", { action: a, id: "1", early: [] }); drawHead(); }, action);
      t.is(action, [await v.sideways(), await v.run(() => [...document.querySelectorAll("#strip .btn")].some((b) => b.scrollWidth > b.clientWidth + 1 || b.getBoundingClientRect().right > 320))], [[], false]);
    }
  },

  "With the keyboard up the strip, the box and some chat are still there, and nothing's under another": async (t) => {
    for (const [width, height, room] of [[390, 380, 66], [390, 330, 66], [320, 330, 66], [320, 480, 66]]) {
      const v = await t.open("#bullpen/BP-26", { size: "phone" });
      await v.size(width, height);
      await v.focus("#say");
      t.is(`${width} by ${height}`, await v.run((least) => {
        const box = (s) => document.querySelector(s).getBoundingClientRect(),
          words = [...document.querySelectorAll(".strip-words > *")].map((e) => e.getBoundingClientRect().right);
        const oneRow = box(".strip-acts").top < box(".strip-words").bottom;
        return { room: document.getElementById("scroll").clientHeight >= least, in: box(".composer").bottom <= innerHeight && box(".head").top === 0,
          meet: oneRow && Math.max(...words) > box(".strip-acts").left, wide: document.documentElement.scrollWidth > innerWidth };
      }, room), { room: true, in: true, meet: false, wide: false });
    }
  },

  "The ⋯ menu opens whole, with 44 px items, and without Open in Rex; a press outside closes it": async (t) => {
    const v = await t.open("#bullpen/BP-26", { size: "narrow" });
    await v.p.tap("#more");
    t.is("open", [await v.small("#menu button"), await v.covered("#menu button"),
      await v.run(() => { const r = document.getElementById("menu").getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; })], [[], [], true]);
    await v.p.touchscreen.tap(150, 350);
    t.is("closed", await v.top(), "");
    await v.p.tap("#more");
    await v.p.tap("#menu [data-act=drop]");
    t.is("Drop asks", [await v.top(), await v.covered("#confirm button"), await v.sideways()], ["question", [], []]);
    for (const hash of ["#bullpen/BP-34", "#bullpen/c4"]) {
      await v.go(hash);
      t.is(`no ⋯ in ${hash}`, await v.count("#more"), 0);
    }
  },

  "A card's options are 50 px or more, and it, code, a table and the screen scroll in their own boxes": async (t) => {
    const wide = "wide ".repeat(60).trim();
    const v = await t.open("#bullpen/BP-31", { size: "narrow",
      chat: [...CHAT, { id: "w", kind: "said", at: iso(1),
      html: `<pre><code>${wide.replace(/ /g, "_")}</code></pre><table><tr>${"<td>a_rather_long_cell</td>".repeat(12)}</tr></table>` }] });
    await v.send("prompt", asking);
    t.is("the card", [await v.run(() => [...document.querySelectorAll(".opt")].every((e) => e.offsetHeight >= 50)), await v.sideways(),
      await v.run(() => { const s = document.getElementById("scroll"); return s.scrollWidth <= s.clientWidth; })], [true, [], true]);
    await v.go("#bullpen/BP-31/term");
    await v.send("screen", { lines: ["M".repeat(200)] });
    t.is("the screen", [await v.sideways(), await v.run(() => { const b = document.getElementById("term"); return [b.scrollWidth > b.clientWidth,
      parseFloat(getComputedStyle(document.getElementById("screen")).fontSize)]; })], [[], [true, 11]]);
  },

  "What's typed into is 16 px on any touch screen, and a drawer takes the whole phone": async (t) => {
    const v = await t.open("#bullpen/BP-31", { size: "phone",
      fleet: (() => { const f = fleet(); Object.assign(f.repos[0].tasks[0].task, { ask: true, why: "Which?" }); return f; })() });
    t.is("the box, a reply's line and ⌘K's", await v.run(() => ["#say", "[data-reply] input",
      "#pal-in"].map((s) => parseFloat(getComputedStyle(document.querySelector(s)).fontSize))), [16, 16, 16]);
    await v.go("#bullpen/BP-26");
    await v.p.tap("#strip [data-act=diff]");
    await v.sees("a drawer", () => { const r = document.getElementById("drawer").getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; }, [0, 0, 390, 664]);
  },
};
