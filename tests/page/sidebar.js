// The sidebar: its sections and rows, what's open and closed, its counts, and what a
// snapshot leaves as it was. (What a page with no address opens is mission.js's.)
"use strict";
const { NOW, fleet, blocked, many, counted, task, coord, repo } = require("./data.js");
const { rowOf, foldOf } = require("./lib.js");

const isOpen = (dir = "/state/bullpen/c4") => [(s) => document.querySelector(s).getAttribute("aria-expanded") === "true", foldOf(dir)];
const ids = () => [...document.querySelectorAll("#groups .nest a.row .id")].map((e) => e.textContent);
const ink = (name) => {
  const e = document.body.appendChild(document.createElement("i"));
  e.style.color = `var(${name})`;
  const c = getComputedStyle(e).color;
  e.remove();
  return c;
};
const opened = async (t, what, v, expected, dir) => {
  const [fn, sel] = isOpen(dir);
  await v.sees(what, fn, expected, sel);
};
// Each rule, and its check.
module.exports = {
  // ---------- what's in it ----------
  "Every coordinator and task is a row, once, also one with no coordinator listed": async (t) => {
    const f = fleet();
    f.repos[0].tasks[0].task.coordinator = "c99";
    f.repos.push(repo("saltmarsh", [], [task("SM-1", "working", "Plant the west bank", "Planting", 4, { coordinator: "c1" })]));
    const v = await t.open("", { fleet: f });
    await v.click('#side [data-side="quiet"]');
    for (let n = 0; n < 9 && await v.count('#groups [aria-expanded="false"]'); n++) await v.click('#groups [aria-expanded="false"]');
    const rows = await v.run(() => [...document.querySelectorAll("#groups a.row")].map((a) => a.getAttribute("href")).sort());
    t.is("the rows' addresses", rows, f.repos.flatMap((r) => [...r.coordinators.map((c) => `#${r.name}/${c.id}`),
      ...r.tasks.map((x) => `#${r.name}/${x.task.id}`)]).sort());
    t.is("the one not listed is under the repository's first", (await v.run(ids))[0], "BP-31");
  },

  "A section's tasks: what needs you, stopped, then ready or finished (the longest waiting first), in review, working, with the coordinator, queued": async (t) => {
    const v = await t.open();
    t.is("the first section's rows", (await v.run(ids)).slice(0, 10), ["BP-31", "BP-28", "BP-25", "BP-26", "BP-23", "BP-33", "BP-34", "BP-37", "BP-35", "BP-38"]);
  },

  "A row says the board's words without its keys, its local branch's name or what its mark says (the board's sentences, core/src/words.rs)": async (t) => {
    const v = await t.open();
    for (const [status, line, words, level, why] of [
      ["stopped", "Its agent exited. r resumes it.", "Its agent exited"],
      ["stopped", "Its agent exited. r resumes it. Model: opus.", "Its agent exited. Model: opus"],
      ["stopped", "Started by itself (L8). Its agent exited. r resumes it.", "Started by itself (L8). Its agent exited"],
      ["needs", "Stopped mid-task, probably with a question. p shows its screen. Model: opus.", "Stopped mid-task, probably with a question. Model: opus"],
      ["needs", "Reviewer stopped at the usage limit, reset time unknown. ⏎ opens it.", "Reviewer stopped at the usage limit, reset time unknown"],
      ["needs", "Usage limit, reset time unknown. t tells it to continue. From the backlog.", "Usage limit, reset time unknown. From the backlog"],
      ["needs", "Started by itself (L4). Needs you (permission): Bash command: ls", "Started by itself (L4). Permission: Bash command: ls"],
      ["needs", "A question about a token. a token is needed.", "A question about a token. a token is needed"],
      ["finished", "Finished, branch to be kept: Ported the parser! a closes it, keeping the branch. Model: opus.",
        "Finished, branch to be kept: Ported the parser! Model: opus"],
      ["todo", "Not started. s starts it. Model: opus.", "Not started. Model: opus"],
      ["ready", "Local branch bullpen/bp-26-v1.2-x, approved by full review. Low risk: words only.", "Low risk: words only · Approved by full review", "low",
        "words only"],
      ["ready", "Local branch bullpen/bp-26-x, approved by full review. Rebased onto main. Medium risk: renames a.rs. And b.rs. Model: opus.",
        "Medium risk: renames a.rs. And b.rs · Approved by full review. Rebased onto main. Model: opus", "medium", "renames a.rs. And b.rs"],
      ["ready", "Started by itself (L4). Local branch bullpen/bp-2, approved by light review. Low risk.", "Low risk · Started by itself (L4). Approved by light review",
        "low", ""],
      ["ready", "Local branch bullpen/bp-2. Review still asks for changes.", "Review still asks for changes"],
      ["ready", "PR #41, approved by full review. High risk: changes how accept merges. Auto-accepts once its checks pass.",
        "High risk: changes how accept merges · PR #41, approved by full review. Auto-accepts once its checks pass", "high", "changes how accept merges"],
    ]) {
      t.is(`"${line}"`, await v.run(([s, l, lv, w]) => {
        const r = { status: s, line: l, risk: lv, task: { risk: lv && { level: lv, why: w } } };
        return lv ? riskWords(r, rowWords(r)).filter(Boolean).join(" · ") : rowWords(r);
      }, [status, line, level, why]), words);
    }
  },

  "What needs you, stopped, is ready or finished has its words under its title, wrapped and not cut; a queued one what it waits on; the rest none": async (t) => {
    const f = fleet();
    f.repos[0].tasks[0].words = "Needs you (permission): Bash command: rm -r build/cache and what was in it, then build it again";
    const v = await t.open("", { fleet: f });
    const lines = await v.run(() => Object.fromEntries([...document.querySelectorAll("#groups .nest a.row")].slice(0, 9).map((r) => {
      const d = r.querySelector(".d");
      return [r.querySelector(".id").textContent, d ? `${getComputedStyle(d).whiteSpace}, ${d.scrollWidth <= d.clientWidth + 1 ? "whole" : "cut"}` : "none"];
    })));
    for (const [id, has] of [["BP-31", "normal, whole"], ["BP-28", "normal, whole"], ["BP-26", "normal, whole"], ["BP-23", "normal, whole"], ["BP-35", "normal, whole"],
      ["BP-33", "none"], ["BP-34", "none"]]) t.is(`${id}'s words`, lines[id], has);
    t.is("BP-35 says what it waits on", (await v.text(`${rowOf("BP-35")} .d`)).includes("Waits on BP-33"), true);
    t.is("BP-26's are whole", await v.run((s) => { const d = document.querySelector(s); return d.scrollHeight <= d.clientHeight; }, `${rowOf("BP-26")} .d`), true);
  },

  "What needs you says so in amber, its words and age, also a blocked coordinator's header, which says its prompt; what stopped in red, also while it's open; no row has a wash or an edge bar": async (t) => {
    const v = await t.open("#bullpen/BP-28", { fleet: blocked() });
    const [amber, red] = [await v.run(ink, "--amber-ink"), await v.run(ink, "--red-ink")];
    const colors = (s) => v.run((x) => [".d", ".age"].map((p) => getComputedStyle(document.querySelector(`${x} ${p}`)).color), s);
    t.is("a row that needs you", await colors(rowOf("BP-31")), [amber, amber]);
    t.is("a stopped one, open", await colors(rowOf("BP-28")), [red, red]);
    const head = `${rowOf("", "/state/orchard/c1")}`;
    t.is("a blocked coordinator's header is amber too", await v.run((s) => [document.querySelector(s).closest(".sect-h").matches(".wash"),
      getComputedStyle(document.querySelector(`${s} .asks`)).color, getComputedStyle(document.querySelector(s).closest(".sect-h").querySelector(".age")).color], head),
    [true, amber, amber]);
    t.is("and says its prompt", (await v.text(`${head} .asks`)), "Bash command: git push --force-with-lease");
    t.is("no washes or bars", await v.run(() => [...document.querySelectorAll("#groups a.row:not(.sel)")].filter((a) => getComputedStyle(a).backgroundColor !== "rgba(0, 0, 0, 0)"
      || getComputedStyle(a, "::after").content !== "none" || getComputedStyle(a.closest(".sect").querySelector(".sect-h"), "::after").content !== "none").map((a) => a.dataset.k)), []);
  },

  "One that has needed you over 5 minutes says so in its age's tooltip": async (t) => {
    const f = fleet();
    f.repos[0].tasks.push(task("BP-40", "needs", "Ask about the folder", "Needs you (question): which?", 4));
    const v = await t.open("", { fleet: f });
    t.is("12 minutes", await v.count(`${rowOf("BP-31")} .age.over[title="Waiting over 5 minutes"]`), 1);
    t.is("4 minutes", await v.count(`${rowOf("BP-40")} .age.over`), 0);
    t.is("41 minutes stopped", await v.count(`${rowOf("BP-28")} .age.over`), 0);
  },

  "A task's mark, ID, title and age are one line, the title cut with an ellipsis, its words under them, in from the mark as the ID": async (t) => {
    for (const size of ["wide", "phone"]) {
      const v = await t.open("", { size });
      t.is(`${size}: BP-25's`, await v.run((s) => {
        const row = document.querySelector(s), box = (p) => row.querySelector(p).getBoundingClientRect(), [id, title, age, d] = [".id", ".t", ".age", ".d"].map(box);
        const st = getComputedStyle(row.querySelector(".t")), line = parseFloat(st.lineHeight);
        return { oneLine: [id, age].every((b) => b.top < title.bottom && b.bottom > title.top) && id.right <= title.left && title.right <= age.left && Math.round(title.height) === Math.round(line),
          cut: [st.whiteSpace, st.textOverflow, row.querySelector(".t").scrollWidth > row.querySelector(".t").clientWidth], under: d.top >= title.bottom - 1 && Math.abs(d.left - id.left) < 1 };
      }, rowOf("BP-25")), { oneLine: true, cut: ["nowrap", "ellipsis", true], under: true });
    }
  },

  "The row shown is lifted, as Mission's and a coordinator's: the raised colour with a soft shadow, whatever it says; a hover on a fine pointer has the press's tint": async (t) => {
    for (const [hash, s] of [["#bullpen/BP-31", rowOf("BP-31")], ["#bullpen/BP-28", rowOf("BP-28")], ["#bullpen/BP-26", rowOf("BP-26")], ["#mission", "#groups .missionrow"]]) {
      const v = await t.open(hash, { fleet: blocked() });
      t.is(hash, await v.run((x) => { const st = getComputedStyle(document.querySelector(x)); return [st.backgroundColor, st.boxShadow.includes("0px 1px 2px")]; }, s),
        [await v.run(ink, "--raised"), true]);
    }
    const v = await t.open("#bullpen/c4");
    t.is("a coordinator's header", await v.run((s) => { const st = getComputedStyle(document.querySelector(s).closest(".sect-h"), "::before"); return [st.backgroundColor, st.boxShadow.includes("0px 1px 2px")]; },
      rowOf("")), [await v.run(ink, "--raised"), true]);
    await v.p.hover(rowOf("BP-33"));
    t.is("a hover", await v.run((s) => getComputedStyle(document.querySelector(s)).backgroundColor, rowOf("BP-33")), await v.run(ink, "--press"));
  },

  "Done's rows are quiet, their titles in the second ink and not bold; its line's arrow is in line with the IDs": async (t) => {
    const v = await t.open("");
    await v.click('#side [data-k="done /state/bullpen/c4"]');
    t.is("BP-30's title", await v.run((s) => { const st = getComputedStyle(document.querySelector(`${s} .t`)); return [st.color, st.fontWeight]; }, rowOf("BP-30")),
      [await v.run(ink, "--ink-2"), "400"]);
    t.is("the arrow under the IDs", await v.run((s) => Math.round(document.querySelector('#side [data-k="done /state/bullpen/c4"] .chev').getBoundingClientRect().left)
      === Math.round(document.querySelector(`${s} .id`).getBoundingClientRect().left), rowOf("BP-30")), true);
  },

  "The marks of a section's rows are one column": async (t) => {
    const v = await t.open();
    t.is("their left edges", await v.run(() => new Set([...document.querySelectorAll("#groups .nest a.row .mk svg")].map((e) => Math.round(e.getBoundingClientRect().left))).size), 1);
  },

  "A coordinator in another's pane says whose; one whose state isn't known has the dotted ring": async (t) => {
    const f = fleet();
    Object.assign(f.repos[1].coordinators[0], { block: "b1" });
    Object.assign(f.repos[0].coordinators[0], { word: "unknown" });
    const v = await t.open("", { fleet: f });
    t.is("its line", (await v.text(`${rowOf("", "/state/orchard/c1")} .d`)).startsWith("Same pane as bullpen's c4"), true);
    t.is("the ring", await v.count(`${rowOf("")} .mk circle[stroke-dasharray]`), 1);
  },

  "The tab's title counts what needs you or stopped, or else what's ready": async (t) => {
    const v = await t.open("", { fleet: blocked() });
    t.is("with some that need you", await v.p.title(), "3 need you · bullpen");
    await v.snapshot(counted(0, 0, 2));
    t.is("with only ready ones", await v.p.title(), "2 ready · bullpen");
    await v.snapshot(counted(0, 0, 0));
    t.is("with none", await v.p.title(), "bullpen");
  },

  "The sidebar's text is at least 4.5:1, light and dark": async (t) => {
    for (const theme of ["light", "dark"]) {
      const v = await t.open("#bullpen/BP-28", { theme, fleet: blocked() });
      await v.click('#side [data-side="quiet"]');
      await v.click('#side [data-side="done"]');
      t.is(`too faint in ${theme}`, await v.faint("#side"), []);
      await v.click(foldOf());
      t.is(`too faint in ${theme}, closed`, await v.faint("#side"), []);
    }
  },

  // ---------- open and closed ----------
  "A section closed stays closed over a reload and says what it hides; it opens when something in it starts to need you": async (t) => {
    const v = await t.open("#orchard/c1");
    await v.click(foldOf());
    await opened(t, "it closes", v, false);
    t.is("its header's counts", await v.run((s) => [...document.querySelectorAll(`${s} .chip`)].map((e) => e.textContent), foldOf()), ["1", "1", "✓3"]);
    await v.p.reload();
    await v.drawn();
    await opened(t, "closed over a reload", v, false);
    await v.task("BP-33", { status: "ready" });
    await opened(t, "closed when one is ready", v, false);
    await v.task("BP-34", { status: "needs", since: new Date(NOW).toISOString() });
    await opened(t, "open when one needs you", v, true);
  },

  "A coordinator that blocks again opens its closed section, though no snapshot said it was free meanwhile": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: blocked(8) });
    await v.click(foldOf("/state/orchard/c1"));
    await v.snapshot(blocked(8));
    await opened(t, "the same prompt", v, false, "/state/orchard/c1");
    await v.snapshot(blocked(1));
    await opened(t, "another", v, true, "/state/orchard/c1");
  },

  "Done and Quiet are closed lines with their counts, and kept open; alt and the arrow is every section": async (t) => {
    const v = await t.open();
    t.is("closed to begin with", [(await v.run(ids)).includes("BP-30"), await v.count(rowOf("", "/state/lanternroom/c1"))], [false, 0]);
    await v.click('#side [data-side="done"]');
    await v.click('#side [data-side="quiet"]');
    await v.p.reload();
    await v.drawn();
    t.is("open over a reload", [(await v.run(ids)).includes("BP-30"), await v.count(rowOf("", "/state/lanternroom/c1"))], [true, 1]);
    await v.click(foldOf(), { modifiers: ["Alt"] });
    await opened(t, "the one pressed", v, false);
    await opened(t, "and the other", v, false, "/state/orchard/c1");
  },

  "With storage refused, or what's in it spoilt, the sidebar is drawn and opens and closes": async (t) => {
    for (const how of [{ refuse: true }, { storage: { side: "[1,", last: "7", width: '"x"' } }]) {
      const v = await t.open("", how);
      t.is("drawn", (await v.run(ids)).includes("BP-31"), true);
      await v.click(foldOf());
      await opened(t, "closes", v, false);
    }
  },

  "A closed section has no bar: its counts are filled chips, amber, red and green, so what it hides shows; open, they're plain": async (t) => {
    const v = await t.open("#orchard/c1", { fleet: counted(1, 1, 1) });
    const look = () => v.run((s) => { const h = document.querySelector(s).closest(".sect-h");
      return [getComputedStyle(h, "::after").content, ...[...h.querySelectorAll(".chip")].map((c) => getComputedStyle(c).backgroundColor)]; }, foldOf());
    const plain = "rgba(0, 0, 0, 0)";
    t.is("open", await look(), ["none", plain, plain, plain]);
    await v.click(foldOf());
    t.is("closed", await look(), ["none", ...await Promise.all(["--amber-fill", "--red-fill", "--green-fill"].map((n) => v.run((x) => {
      const e = document.body.appendChild(document.createElement("i"));
      e.style.backgroundColor = `var(${x})`;
      const c = getComputedStyle(e).backgroundColor;
      e.remove();
      return c;
    }, n)))]);
  },

  "A section's arrow is in Tab's order, and keeps the keyboard when it's pressed": async (t) => {
    const v = await t.open();
    await v.focus(rowOf(""));
    await v.key("Tab");
    t.is("Tab from its header", await v.at(), "fold /state/bullpen/c4");
    await v.key("Enter");
    await opened(t, "pressed", v, false);
    t.is("the keyboard", await v.at(), "fold /state/bullpen/c4");
  },

  "A section's header stays at the top while its tasks scroll under it, and a count has an arrow the way what it counts is out of sight": async (t) => {
    const v = await t.open("", { size: { width: 1280, height: 420 } });
    const way = () => document.querySelector('#counts [data-kind="amber"] .way').textContent;
    t.is("in sight", await v.run(way), "");
    await v.run(() => { const g = document.getElementById("groups"); g.scrollTop = 400; });
    await v.sees("scrolled past", way, "↑");
    t.is("the header", await v.run((s) => Math.abs(document.querySelector(s).closest(".sect-h").getBoundingClientRect().top - document.getElementById("groups").getBoundingClientRect().top) < 2, foldOf()), true);
    const w = await t.open("", { fleet: many(), size: { width: 1280, height: 420 } });
    await w.sees("below", () => document.querySelector('#counts [data-kind="green"] .way').textContent, "↓");
  },

  // ---------- going to a row ----------
  "n, ⌘K and the counts go into a closed section, and show the row": async (t) => {
    const palette = (id) => async (v) => {
      await v.key("Control+k");
      await v.type(id);
      await v.key("Enter");
    };
    for (const [how, does, to] of [["n", (v) => v.key("n"), "BP-28"], ["⌘K", palette("BP-34"), "BP-34"],
      ["the amber count", (v) => v.click('#counts [data-kind="amber"]'), "BP-31"],
      ["the red count", (v) => v.click('#counts [data-kind="red"]'), "BP-28"], ["the green count", (v) => v.click('#counts [data-kind="green"]'), "BP-25"]]) {
      const v = await t.open("#orchard/c1");
      await v.click(foldOf());
      await does(v);
      await v.sees(`${how}: the address`, () => location.hash, `#bullpen/${to}`);
      await opened(t, `${how}: its section`, v, true);
      await v.seesRow(`${how}: its row in sight`);
    }
    const v = await t.open("#bullpen/BP-28");
    await v.click(foldOf());
    await v.click('#counts [data-kind="red"]');
    await opened(t, "to the one that's open, its section closed since", v, true);
    await v.seesRow("that one in sight");
  },

  "n takes what needs you or stopped (the longest waiting first), then what's ready or finished, then a blocked coordinator, and round again": async (t) => {
    const v = await t.open("#bullpen/BP-34", { fleet: blocked() });
    for (const id of ["BP-28", "BP-31", "BP-25", "BP-26", "BP-23", "orchard/c1", "BP-28"]) {
      await v.key("n");
      await v.sees("n's next", () => location.hash, id.includes("/") ? `#${id}` : `#bullpen/${id}`);
    }
  },

  "n brings a row into sight, below its section's header, and doesn't move the list for one that is": async (t) => {
    const v = await t.open("#bullpen/c1", { fleet: many() });
    for (let i = 0; i < 12; i++) {
      const was = await v.hash();
      await v.key("n");
      await v.sees("n goes on", (h) => location.hash !== h && shown === keyOf(route()), true, was);
      await v.seesRow(`${await v.hash()} in sight`);
    }
    const near = await t.open("#bullpen/BP-25", { size: { width: 1280, height: 420 } });
    const top = () => document.getElementById("groups").scrollTop;
    const was = await near.run((s) => { // the row that's open half out of sight, the next one in it
      const row = document.querySelector(s), box = document.getElementById("groups");
      box.scrollTop += row.getBoundingClientRect().top - row.closest(".sect").firstChild.getBoundingClientRect().bottom + 20;
      return box.scrollTop;
    }, rowOf("BP-25"));
    await near.settle();
    await near.key("n");
    await near.sees("its neighbour", () => shown, "bullpen/BP-26/worker");
    t.is("the list stays", await near.run(top), was);
  },

  "The counts stay one line, and the list's top where it is, whatever their arrows": async (t) => {
    for (const [counts, width] of [[[2, 1, 3], 356], [[12, 3, 10], 356], [[15, 13, 16], 356], [[2, 1, 3], 290], [[1, 1, 1], 260]]) {
      const v = await t.open("", { fleet: counted(...counts), size: { width: 1280, height: 700 }, storage: { width: `${width}` } });
      t.is(`one line, with ${counts} at ${width}`, await v.run(() => new Set([...document.querySelectorAll(".count")].map((c) => c.getBoundingClientRect().top)).size),
        1);
      const tops = await v.run(async () => {
        const box = document.getElementById("groups"), out = new Set();
        for (let y = 0; y <= box.scrollHeight; y += 90) {
          box.scrollTop = y;
          await new Promise((go) => requestAnimationFrame(() => requestAnimationFrame(go)));
          out.add(box.getBoundingClientRect().top);
        }
        return out.size;
      });
      t.is(`the list's tops, with ${counts} at ${width}`, tops, 1);
    }
  },

  // ---------- what a snapshot leaves ----------
  "A snapshot keeps the list's scroll, the keyboard's place and the elements": async (t) => {
    let v = await t.open("#bullpen/c1", { fleet: many() });
    await v.run(() => { document.getElementById("groups").scrollTop = 200; });
    await v.snapshot(many());
    t.is("its scroll", await v.run(() => document.getElementById("groups").scrollTop), 200);
    v = await t.open();
    await v.focus(rowOf("BP-34"));
    await v.run(() => { window.was = document.activeElement; });
    await v.task("BP-34", { status: "needs" });
    t.is("the keyboard on the row that moved", [await v.at(), await v.run(() => document.activeElement === window.was)], ["row /state/bullpen/c4 BP-34", true]);
    const f = fleet();
    f.repos[0].tasks = f.repos[0].tasks.filter((x) => x.task.id !== "BP-34");
    await v.snapshot(f);
    t.is("its section's header, when its row goes", await v.at(), "row /state/bullpen/c4");
  },

  "A list patched from one snapshot to another is as one drawn fresh": async (t) => {
    const plain = () => {
      const c = document.getElementById("side").cloneNode(true);
      for (const e of c.querySelectorAll("*")) {
        const all = [...e.attributes].sort((a, b) => (a.name < b.name ? -1 : 1));
        for (const a of all) e.removeAttribute(a.name);
        for (const a of all) e.setAttribute(a.name, a.value);
      }
      return c.querySelector("#counts").innerHTML + c.querySelector("#groups").innerHTML;
    };
    const states = { fleet: fleet(), many: many(), blocked: blocked(), none: { repos: [repo("bullpen", [coord("c4", "idle", 3, "b1")], [])] },
      counted: counted(3, 1, 2) };
    const fresh = {};
    for (const name of Object.keys(states)) fresh[name] = await (await t.open("", { size: "phone", fleet: states[name] })).run(plain);
    const v = await t.open("", { size: "phone" });
    for (const name of ["many", "blocked", "fleet", "blocked", "none", "fleet", "counted", "many", "fleet"]) {
      await v.snapshot(states[name]);
      t.is(`to ${name}`, await v.run(plain), fresh[name]);
    }
  },

  "The page says when it's reconnecting, and when bullpen's state can't be read": async (t) => {
    const v = await t.open();
    t.is("live", await v.text("#live-words"), "");
    await v.run(() => stage.reconnecting());
    t.is("dropped", await v.text("#live-words"), "Reconnecting…");
    await v.snapshot({ repos: [], error: "no such folder" });
    t.is("an error", (await v.text("#groups")).includes("no such folder"), true);
  },
};
