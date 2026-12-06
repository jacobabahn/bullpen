// Mission's fleet laid out by its own width: the repositories' cards a grid of one to three columns; beside a wide chief, beside one of the usual width, either side, the sidebar hidden or not; the fleet alone in a narrower window; the full-width fleet in a wide one and a phone as they were.
"use strict";
const { withChief, blocked, fleet, repo, coord, LONG } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const PROMPT = { who: "worker", question: "Do you want to proceed?", id: "ab12", asked: ["Bash command"], review: false, draft: false,
  options: [{ key: "1", label: "Yes" }, { key: "2", label: "Yes, and don't ask again for git commands in this repository" }, { key: "3", label: "No, and tell Claude what to do differently" }] };

function busy() {
  const f = withChief("idle", {}, blocked());
  Object.assign(f.repos[0], { running: { now: 3, max: 3, queued: 1 }, root: "/home/someone/dev/a-rather-long-repository-folder" });
  f.repos[0].tasks.find((x) => x.task.id === "BP-34").task.title = LONG;
  f.repos[1].running = { now: 1, max: 3, queued: 0 };
  return f;
}
const open = (t, storage, size = WIDE) => t.open("#mission", { size, fleet: busy(), storage, stage: { prompts: { "bullpen/BP-31": PROMPT, "orchard/c1": { ...PROMPT, id: "cd34" } } } });

const OVER_OR_COVERED = () => {
  const box = (e) => e.getBoundingClientRect(), shown = (e) => e.getClientRects().length > 0;
  const fleet = document.getElementById("fleet"), f = box(fleet), pad = parseFloat(getComputedStyle(fleet).paddingLeft);
  const out = [], name = (e) => `${e.closest("[data-m]") ? e.closest("[data-m]").dataset.m : ""} ${e.className.baseVal ?? e.className}`;
  for (const e of fleet.querySelectorAll(".block *")) {
    const r = box(e), panel = e.closest(".panel");
    const [left, right] = panel ? [box(panel).left, box(panel).right] : [f.left + pad, f.right - pad];
    if (shown(e) && !e.closest(".inbox-b > .fh") && (r.left < left - 0.5 || r.right > right + 0.5)) out.push(`over the edge: ${name(e)}`);
  }
  for (const e of [fleet, ...fleet.querySelectorAll(".inbox, .repos, .panels, .panel, .repo-c, .ib")]) if (e.scrollWidth > e.clientWidth + 1) out.push(`scrolls sideways: ${name(e)}`);
  const hit = (a, b) => { const x = box(a), y = box(b); return x.left < y.right - 0.5 && y.left < x.right - 0.5 && x.top < y.bottom - 0.5 && y.top < x.bottom - 0.5; };
  for (const row of fleet.querySelectorAll(".ib, .ib .l1, .ib .acts, .repo-h, .tline, .co, .bline, .bk .ask, .panel-h")) {
    const kids = [...row.children].filter((k) => shown(k) && box(k).width);
    kids.forEach((a, i) => kids.slice(i + 1).forEach((b) => hit(a, b) && out.push(`covers: ${name(a)} and ${name(b)}`)));
  }
  return out;
};

const SHAPE = () => {
  const box = (e) => e.getBoundingClientRect(), all = (s) => [...document.querySelectorAll(s)];
  const lines = (e) => Math.round(e.offsetHeight / parseFloat(getComputedStyle(e).lineHeight));
  const panels = all(".panel");
  return {
    fleet: document.getElementById("fleet").offsetWidth,
    acts: [...new Set(all(".ib").map((r) => (box(r.querySelector(".acts")).top >= box(r.querySelector(".ib-tx")).bottom - 1 ? "under" : "beside")))],
    titleLines: Math.max(...all(".ib .t").map(lines)),
    status: [...new Set(all(".repo-c.spans .tline").map((l) => (box(l.querySelector(".w")).top >= box(l.querySelector(".t")).bottom - 1 ? "under" : "beside")))],
    panelsToARow: panels.filter((p) => Math.round(box(p).top) === Math.round(box(panels[0]).top)).length,
  };
};

const SALTMARSH = "/home/someone/dev/a-rather-long-repository-folder-for-the-saltmarsh";
function gridded() {
  const f = withChief("idle", {}, fleet());
  f.repos[0].running = { now: 3, max: 3, queued: 1 };
  f.repos.push(Object.assign(repo("saltmarsh", [coord("c1", "idle", 40, "b5")], []), { root: SALTMARSH, running: { now: 0, max: 2, queued: 0 } }));
  return f;
}
const GRID = () => {
  const box = (e) => e.getBoundingClientRect(), whole = box(document.querySelector(".repos")).width;
  const card = (name) => document.querySelector(`.repo-c[aria-label="${name}"]`), wide = (name) => Math.abs(box(card(name)).width - whole) < 1;
  const dir = card("saltmarsh").querySelector(".dir"), h = card("saltmarsh").querySelector(".repo-h");
  const clipped = [...document.querySelectorAll(".repo-c .tline .t")].filter((e) => e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1);
  return {
    columns: getComputedStyle(document.querySelector(".repos")).gridTemplateColumns.split(" ").length,
    order: [...document.querySelectorAll(".repo-c")].map((e) => e.getAttribute("aria-label")),
    spans: ["bullpen", "orchard", "saltmarsh"].filter(wide),
    clipped: clipped.map((e) => e.closest("[data-m]").dataset.m),
    folder: [dir.title, dir.textContent, dir.scrollWidth > dir.clientWidth, box(dir).top < box(h.querySelector(".name")).bottom],
    runs: box(h.querySelector(".run")).top >= box(h.querySelector(".name")).bottom - 1 ? "under the name" : "beside it",
  };
};

const ARRANGEMENTS = [["the chief on the right", {}], ["the chief on the left, the sidebar hidden", { "chief-at": '"left"', "side-hidden": "true" }]];

module.exports = {
  "Beside a wide chief the fleet is laid out by its own width: a row's age and buttons under its text, a title on two lines at most, a task's words under its title, one panel to a row": async (t) => {
    for (const [arranged, storage] of ARRANGEMENTS) {
      const v = await open(t, { "chief-width": "1200", ...storage });
      await v.sees(`${arranged}: its prompts`, () => document.querySelectorAll(".ib .opt").length, 6);
      t.is(`${arranged}: laid out`, await v.run(SHAPE), { fleet: 560, acts: ["under"], titleLines: 2, status: ["under"], panelsToARow: 1 });
      t.is(`${arranged}: the long title's two lines end in an ellipsis`, await v.run(() => { const e = document.querySelector('.ib[data-m="ib bullpen/BP-25"] .t');
        return [e.scrollHeight > e.clientHeight, getComputedStyle(e).textOverflow]; }), [true, "ellipsis"]);
      t.is(`${arranged}: nothing over an edge or covered`, await v.run(OVER_OR_COVERED), []);
      t.is(`${arranged}: nothing sideways`, await v.sideways(), []);
    }
  },

  "Beside a chief of the usual width the fleet keeps its rows on a line and its panels two to a row, and a PR's checks go under its title before squeezing it; the fleet alone in a narrower window goes by its width too": async (t) => {
    for (const [arranged, storage] of ARRANGEMENTS) {
      const v = await open(t, storage);
      await v.sees(`${arranged}: its prompts`, () => document.querySelectorAll(".ib .opt").length, 6);
      const shape = await v.run(SHAPE);
      t.is(`${arranged}: laid out`, { ...shape, fleet: shape.fleet > 560 }, { fleet: true, acts: ["beside"], titleLines: 1, status: ["beside"], panelsToARow: 2 });
      t.is(`${arranged}: nothing over an edge or covered`, await v.run(OVER_OR_COVERED), []);
      t.is(`${arranged}: the PR's title keeps 10 em`, await v.run(() => [...document.querySelectorAll(".bline.pr .tt")].every((e) => e.offsetWidth >= 10 * 12.8)), true);
    }
    const narrow = await open(t, {}, "small");
    t.is("a window too small for the chief's column: the fleet alone, as narrow", await narrow.run(SHAPE),
      { fleet: 420, acts: ["under"], titleLines: 2, status: ["under"], panelsToARow: 1 });
    t.is("nothing over an edge or covered", await narrow.run(OVER_OR_COVERED), []);
    const drawer = await open(t, {}, { width: 1000, height: 900 });
    t.is("a 1,000 px window, the chief a drawer: one panel to a row, the rows on a line", await drawer.run(SHAPE),
      { fleet: 644, acts: ["beside"], titleLines: 1, status: ["beside"], panelsToARow: 1 });
    t.is("nothing over its edge or covered", await drawer.run(OVER_OR_COVERED), []);
  },

  "The repositories' cards are a grid of three columns, two or one by the fleet's width, in their order; one listing three tasks or more spans its row with its titles whole, and a smaller one takes a cell, its folder shortened beside its name with the whole path in its tooltip, how much it runs under its name, on a phone too": async (t) => {
    const cases = [
      ["the fleet alone, 1,244 px", { "chief-hidden": "true" }, 3, ["bullpen"]],
      ["beside the chief, 814 px", {}, 2, ["bullpen"]],
      ["beside a wide chief, 560 px", { "chief-width": "1200" }, 1, ["bullpen", "orchard", "saltmarsh"]],
    ];
    for (const [where, storage, columns, spans] of cases) {
      const v = await t.open("#mission", { size: WIDE, fleet: gridded(), storage });
      t.is(`${where}: its grid`, await v.run(GRID), { columns, order: ["bullpen", "orchard", "saltmarsh", "lanternroom"], spans, clipped: [],
        folder: [SALTMARSH, "~/dev/a-rather-long-repository-folder-for-the-saltmarsh", true, true], runs: "under the name" });
      t.is(`${where}: nothing over an edge, covered or sideways`, await v.run(OVER_OR_COVERED), []);
    }
    const phone = await t.open("#mission", { size: "phone", fleet: gridded(), storage: { "mission-tab": '"inbox"' } });
    const { clipped, ...grid } = await phone.run(GRID);
    t.is("a phone: one column, the long folder shortened beside the name, how much it runs under it", grid, { columns: 1,
      order: ["bullpen", "orchard", "saltmarsh", "lanternroom"], spans: ["bullpen", "orchard", "saltmarsh"],
      folder: [SALTMARSH, "~/dev/a-rather-long-repository-folder-for-the-saltmarsh", true, true], runs: "under the name" });
    t.is("a phone: every card inside the fleet", await phone.run(() => [...document.querySelectorAll(".repo-c")]
      .filter((c) => c.getBoundingClientRect().right > document.getElementById("fleet").getBoundingClientRect().right).map((c) => c.getAttribute("aria-label"))), []);
    t.is("a phone: nothing over an edge, covered or sideways", await phone.run(OVER_OR_COVERED), []);
    t.is("a phone: the page not sideways", await phone.sideways(), []);
  },

  "The full-width fleet in a wide window and a phone's are as they were": async (t) => {
    const v = await open(t, { "chief-hidden": "true" });
    await v.sees("its prompts", () => document.querySelectorAll(".ib .opt").length, 6);
    t.is("the whole width", await v.run(SHAPE), { fleet: 1244, acts: ["beside"], titleLines: 1, status: ["beside"], panelsToARow: 2 });
    t.is("its panels as wide", await v.run(() => document.querySelector(".panel").offsetWidth), 595);
    t.is("nothing over an edge or covered", await v.run(OVER_OR_COVERED), []);
    const phone = await open(t, {}, "phone");
    t.is("a phone's titles wrap as far as they need", await phone.run(() => [...document.querySelectorAll(".ib .t")].map((e) => getComputedStyle(e).webkitLineClamp)
      .every((c) => c === "none")), true);
    t.is("its task lines", await phone.run(() => getComputedStyle(document.querySelector(".tline")).gridTemplateColumns.split(" ")[1]), "48px");
    t.is("nothing sideways", await phone.sideways(), []);
  },
};
