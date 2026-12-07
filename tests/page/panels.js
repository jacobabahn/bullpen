// Mission's panels: their switches and ✕, kept in the browser, a panel that's off never
// asked for, each panel drawn from the server's data (data.js), Keep and Drop on a backlog
// item that asks, Clear on a usage limit, Check now.
"use strict";
const { iso, panels } = require("./data.js");

const names = () => [...document.querySelectorAll(".panel h4")].map((e) => e.textContent);
const asked = () => { const m = /[?&]panels=([^&]*)/.exec(stage.opened.at(-1)); return m ? decodeURIComponent(m[1]) : null; };
const panel = (key) => `.panel[data-m="panel ${key}"]`;
const texts = (s) => [...document.querySelectorAll(s)].map((e) => e.textContent);

module.exports = {
  "All four are on to begin with; one switched off, by its switch or its ✕, is kept in this browser and never asked for again": async (t) => {
    const v = await t.open("#mission");
    t.is("the switches", await v.run(() => [...document.querySelectorAll(".pswitch")].map((b) => [b.textContent, b.getAttribute("aria-pressed")])),
      [["Usage limit", "true"], ["Health", "true"], ["Throughput", "true"], ["Backlogs and PRs", "true"]]);
    t.is("the panels", await v.run(names), ["Usage limit", "Health", "Throughput", "Backlogs and PRs"]);
    t.is("the stream asks for them", await v.run(asked), "limit,health,stats,backlog");
    await v.click(`${panel("stats")} [data-hide]`);
    await v.sees("its ✕ hides it", names, ["Usage limit", "Health", "Backlogs and PRs"]);
    t.is("its switch is off", await v.run(() => document.querySelector('.pswitch[data-panel="stats"]').getAttribute("aria-pressed")), "false");
    t.is("the stream asks for the rest", await v.run(asked), "limit,health,backlog");
    await v.click('.pswitch[data-panel="health"]');
    await v.sees("so does its switch", names, ["Usage limit", "Backlogs and PRs"]);
    t.is("kept", await v.kept("panels-off"), ["stats", "health"]);

    const w = await t.open("#mission", { storage: { "panels-off": '["stats","health"]' } });
    t.is("a page opened later has them off", await w.run(names), ["Usage limit", "Backlogs and PRs"]);
    t.is("and never asks for them", await w.run(() => stage.opened.filter((u) => /stats|health/.test(u))), []);
    await w.click('.pswitch[data-panel="limit"]');
    await w.click('.pswitch[data-panel="backlog"]');
    await w.sees("all off: a line says so", () => document.querySelector(".panels-b .calm-line").innerText, "Every panel is off: a switch above shows it again.");
    t.is("and nothing is asked for", await w.run(asked), null);
    await w.click('.pswitch[data-panel="stats"]');
    await w.sees("on again, it's asked for and drawn", () => [/[?&]panels=([^&]*)/.exec(stage.opened.at(-1))[1],
      document.querySelector('.panel[data-m="panel stats"] .big').textContent], ["stats", "20"]);
    t.is("kept", await w.kept("panels-off"), ["health", "limit", "backlog"]);
    await w.go("#bullpen/BP-34");
    await w.sees("a chat's stream asks for none", () => stage.opened.at(-1).includes("watch=") && !stage.opened.at(-1).includes("panels="), true);
  },

  "A panel's data comes again as the server sends it, and one not yet sent says it's being read": async (t) => {
    const v = await t.open("#mission", { mission: {} });
    t.is("not yet sent", await v.text(`${panel("limit")} .panel-b`), "Reading…");
    await v.send("mission", { limit: { ...panels().limit, limited: true, last: { at: iso(10), resets: null, text: "" } } });
    await v.sees("sent", () => document.querySelector('.panel[data-m="panel limit"] .big').textContent, "At the limit");
  },

  "Usage limit: Clear, with when the last one was hit and reset, or At the limit with the tasks waiting for it; and the agents running now": async (t) => {
    const v = await t.open("#mission");
    t.is("clear", [await v.text(`${panel("limit")} .big`), await v.text(`${panel("limit")} .pdim`)],
      ["Clear", "No agent is at the limit. The last one was hit Jun 9, 08:30 AM, and reset at Jun 9, 09:30 AM."]);
    t.is("the last one's line on hover", await v.run(() => document.querySelector('.panel[data-m="panel limit"] .pdim').title),
      "You've hit your limit · resets 3pm");
    t.is("what runs now", await v.text(`${panel("limit")} dd`), "3 workers · 1 reviewer · 1 coordinator");
    const at = iso(10), resets = iso(-60);
    await v.send("mission", { limit: { limited: true, last: { at, resets, text: "You've hit your limit" },
      limits: [{ scope: "global", name: "the usage limit", at, resets, text: "You've hit your limit" },
        { scope: "fable", name: "Fable's limit", at, resets: null, text: "You've hit your Fable limit" }],
      waiting: [{ repo: "bullpen", id: "BP-28", title: "Sort the board's marks" }, { repo: "orchard", id: "OR-12", title: "Export" }],
      agents: { workers: 0, reviewers: 0, coordinators: 2, chief: 1 } } });
    await v.sees("at the limit, each in force a line", () => [...document.querySelectorAll('.panel[data-m="panel limit"] .big, .panel[data-m="panel limit"] .pdim')].map((e) => e.textContent),
      ["At the limit", "The usage limit: an agent hit it 10:20 AM. It resets at 11:30 AM.",
        "Fable's limit: an agent hit it 10:20 AM. No reset time is known, so starts wait 5 hours."]);
    t.is("each with its Clear", await v.run(texts, '.panel[data-m="panel limit"] .lim button'), ["Clear", "Clear"]);
    t.is("in amber", await v.run(() => document.querySelector('.panel[data-m="panel limit"] .big').className), "big amber");
    t.is("the tasks waiting, each opening its chat", await v.run(() => [...document.querySelectorAll('.panel[data-m="panel limit"] dd')].map((e) => e.textContent)),
      ["2 coordinators · the chief", "bullpen BP-28, orchard OR-12"]);
    t.is("links", await v.run(() => [...document.querySelectorAll('.panel[data-m="panel limit"] dd a')].map((a) => a.getAttribute("href"))), ["#bullpen/BP-28", "#orchard/OR-12"]);
    await v.send("mission", { limit: { limited: false, last: null, waiting: [], agents: { workers: 0, reviewers: 0, coordinators: 0, chief: 0 } } });
    await v.sees("none ever hit, nothing running", texts, ["No agent has hit the limit.", "No agent"], '.panel[data-m="panel limit"] .pdim, .panel[data-m="panel limit"] dd');
  },

  "Clear on a limit in force asks first, then runs limit --clear; Cancel runs nothing": async (t) => {
    const at = iso(10);
    const limit = { ...panels().limit, limited: true, limits: [{ scope: "fable", name: "Fable's limit", at, resets: iso(-60), text: "" }] };
    const v = await t.open("#mission", { mission: { limit }, stage: { answer: { ok: true, said: "cleared Fable's limit: continued 1 agent (the news names them)", error: "" } } });
    const line = '.lim[data-m="limit fable"]';
    await v.click(`${line} [data-limit="ask"]`);
    t.is("Clear asks", await v.run(() => [...document.querySelector('.lim[data-m="limit fable"]').querySelectorAll(".q, button")].map((e) => e.textContent)),
      ["Clear it?", "Clear", "Cancel"]);
    t.is("and runs nothing yet", (await v.posts()).length, 0);
    await v.click(`${line} [data-limit="cancel"]`);
    t.is("Cancel", [await v.text(`${line} button`), (await v.posts()).length], ["Clear", 0]);
    await v.click(`${line} [data-limit="ask"]`);
    await v.click(`${line} [data-limit="clear"]`);
    await v.sees("Clear", () => stage.posts, ["limit/fable/clear {}"]);
    await v.sees("said", () => document.getElementById("toast").textContent, "cleared Fable's limit: continued 1 agent (the news names them)");
  },

  "Throughput: the tasks closed in 7 days, a bar a day, the median, where the time went, rounds and trips, and each repository's in the sidebar's order": async (t) => {
    const v = await t.open("#mission");
    t.is("closed", await v.text(`${panel("stats")} .closed-n`), "20 closed: 17 accepted, 1 closed, 2 dropped · median 3 h 10 min from added to closed");
    t.is("a bar a day, as tall as its count", await v.run(() => [...document.querySelectorAll('.panel[data-m="panel stats"] .bars rect')].map((r) => [r.getAttribute("height"), r.getAttribute("class")])),
      [["22", "on"], ["30", "on"], ["7", "on"], ["2", "none"], ["7", "on"], ["52", "on"], ["30", "on"]]);
    t.is("its days", await v.run(texts, '.panel[data-m="panel stats"] .days span'), ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"]);
    t.is("where the time went", await v.run(texts, '.panel[data-m="panel stats"] .legend span'),
      ["working 41%", "review 18%", "waiting for you 27%", "coordinator 4%", "stalled 6%", "queued 4%"]);
    t.is("its shares", await v.run(() => [...document.querySelectorAll('.panel[data-m="panel stats"] .share rect')].map((r) => r.getAttribute("width"))),
      ["41%", "18%", "27%", "4%", "6%", "4%"]);
    t.is("rounds and trips", await v.text(`${panel("stats")} .per`), "1.3 review rounds · 0.4 trips back per task");
    t.is("each repository", await v.run(() => [...document.querySelectorAll('.panel[data-m="panel stats"] tr')].map((r) => [...r.cells].map((c) => c.textContent))),
      [["bullpen", "14 closed", "median 2 h 40 min"], ["orchard", "6 closed", "median 4 h 10 min"], ["lanternroom", "LR-9.json doesn't parse"]]);
    t.is("a press opens nothing", await v.count(`${panel("stats")} a`), 0);
    await v.send("mission", { stats: { days: [], count: 0, median: null, shares: {}, rounds_per_task: null, trips_per_task: null, repos: [] } });
    await v.sees("none closed", () => [document.querySelector('.panel[data-m="panel stats"] .closed-n').textContent,
      document.querySelectorAll('.panel[data-m="panel stats"] .share, .panel[data-m="panel stats"] .per').length], ["0 closed", 0]);
  },

  "Backlogs and PRs: each repository's backlog, the items that ask, the next, and its tasks' PRs with their checks and feedback": async (t) => {
    const v = await t.open("#mission");
    t.is("in the sidebar's order", await v.run(() => [...document.querySelectorAll(".bk > .rn")].map((e) => e.textContent)), ["bullpen", "orchard", "lanternroom"]);
    t.is("orchard's words", await v.text('.bk[data-m="bk orchard"] > .pdim'), "9 on the backlog · 2 ask for a yes · 1 issue to judge");
    t.is("its PR", await v.run(() => [...document.querySelectorAll('.bk[data-m="bk orchard"] .pr > *')].map((e) => e.textContent)),
      ["OR-12 Export the season's harvest as a spreadsheet", "checks pass", "1 new comment"]);
    t.is("named as its forge names it", await v.run(() => document.querySelector('.bk[data-m="bk orchard"] .pr').firstChild.textContent), "PR #16");
    t.is("opening its task's chat", await v.run(() => document.querySelector('.bk[data-m="bk orchard"] .pr').getAttribute("href")), "#orchard/OR-12");
    t.is("its items that ask, with Keep and Drop", await v.run(() => [...document.querySelectorAll('.bk[data-m="bk orchard"] .ask')].map((e) =>
      [e.querySelector(".tt").textContent, ...[...e.querySelectorAll("button")].map((b) => b.textContent)])),
    [["L7 Board flickers on resize (#12)", "Keep", "Drop"], ["L8 Sort the export by date", "Keep", "Drop"]]);
    t.is("and the next", await v.text('.bk[data-m="bk orchard"] .bline:last-child'), "NextL5 Price history per item");
    t.is("bullpen's failing checks", await v.text('.bk[data-m="bk bullpen"] .pr .bad'), "checks fail");
    t.is("an empty backlog", await v.text('.bk[data-m="bk lanternroom"]'), "lanternroom 0 on the backlog");
    const many = panels().backlog;
    many.repos[0].asks = 14;
    await v.send("mission", { backlog: many });
    await v.sees("past the first ten that ask", () => [...document.querySelectorAll('.bk[data-m="bk orchard"] .bline')].map((e) => e.textContent).includes(
      "and 12 more that ask: bullpen later lists them"), true);
  },

  "Keep runs later --keep on the item; Drop asks first, then runs later --drop, and Cancel runs nothing; once done the item goes": async (t) => {
    const v = await t.open("#mission", { stage: { answer: { ok: true, said: "L7 is on the list: Board flickers on resize", error: "" } } });
    const ask = (id) => `.ask[data-m="ask orchard/${id}"]`;
    await v.click(`${ask("L7")} [data-later="keep"]`);
    await v.sees("Keep", () => stage.posts, ["later/orchard/L7/keep {}"]);
    await v.sees("said", () => document.getElementById("toast").textContent, "L7 is on the list: Board flickers on resize");
    await v.sees("and it goes", () => document.querySelectorAll('.ask[data-m="ask orchard/L7"]').length, 0);
    await v.click(`${ask("L8")} [data-later="ask"]`);
    t.is("Drop asks", await v.run(() => [...document.querySelector('.ask[data-m="ask orchard/L8"]').querySelectorAll(".q, button")].map((e) => e.textContent)),
      ["Drop it?", "Drop", "Cancel"]);
    t.is("and runs nothing yet", (await v.posts()).length, 1);
    await v.click(`${ask("L8")} [data-later="cancel"]`);
    t.is("Cancel", [await v.text(`${ask("L8")} button`), (await v.posts()).length], ["Keep", 1]);
    await v.stage({ answer: { ok: false, said: "", error: "L8 is a task already (OR-14): see to it there" } });
    await v.click(`${ask("L8")} [data-later="ask"]`);
    await v.click(`${ask("L8")} [data-later="drop"]`);
    await v.sees("Drop", () => stage.posts.at(-1), "later/orchard/L8/drop {}");
    await v.sees("one refused is said", () => document.getElementById("toast").textContent, "L8: L8 is a task already (OR-14): see to it there");
    t.is("and the item stays", await v.text(`${ask("L8")} button`), "Keep");
    const listed = panels().backlog;
    listed.repos[0].asking = listed.repos[0].asking.slice(1);
    await v.send("mission", { backlog: listed });
    await v.sees("the panel without L7", () => document.querySelectorAll('.ask[data-m="ask orchard/L7"]').length, 0);
    await v.send("mission", { backlog: panels().backlog });
    await v.sees("asking again, it's back", () => document.querySelectorAll('.ask[data-m="ask orchard/L7"]').length, 1);
  },

  "Health: what's wrong, a line each, fails first, its repository named and a task's or coordinator's opening its chat; else All well; Check now runs doctor": async (t) => {
    const v = await t.open("#mission");
    t.is("its lines", await v.run(() => [...document.querySelectorAll(".hline")].map((e) => [e.querySelector(".dot").className, e.textContent, e.getAttribute("href")])), [
      ["dot red", "bullpen BP-28's worker is gone", "#bullpen/BP-28"],
      ["dot red", "lanternroom c1 is gone", "#lanternroom/c1"],
      ["dot amber", "bullpen 3 of 3 running, 1 queued", null],
      ["dot amber", "watcher: not running. bullpen up starts it", null],
    ]);
    t.is("when doctor ran", await v.text(`${panel("health")} .panel-h .pdim`), "doctor 6m ago");
    await v.click(`${panel("health")} [data-check]`);
    await v.sees("Check now", () => stage.posts, ["mission/check {}"]);
    await v.send("mission", { health: { lines: [], doctor: { at: null, running: true, error: null } } });
    await v.sees("doctor runs", () => [document.querySelector('.panel[data-m="panel health"] .panel-h .pdim').textContent,
      document.querySelector('.panel[data-m="panel health"] [data-check]').disabled], ["doctor runs now…", true]);
    t.is("all well", await v.text(`${panel("health")} .big`), "All well");
    await v.send("mission", { health: { lines: [], doctor: { at: iso(0), running: false, error: "bullpen doctor said no JSON" } } });
    await v.sees("doctor that couldn't run is said", () => document.querySelector('.panel[data-m="panel health"] .hline').textContent, "doctor couldn't run: bullpen doctor said no JSON");
  },

  "The panels are paired by height, Usage limit and Health, then Throughput and Backlogs and PRs, each row's bottoms level; a lone last one spans its row; one to a row on a phone": async (t) => {
    const rows = () => {
      const out = [], whole = document.querySelector(".panels").getBoundingClientRect().width;
      for (const p of document.querySelectorAll(".panel")) {
        const r = p.getBoundingClientRect(), top = Math.round(r.top);
        let row = out.find((x) => x.top === top);
        if (!row) out.push(row = { top, keys: [], bottoms: [], full: false });
        row.keys.push(p.dataset.m.split(" ")[1]);
        row.bottoms.push(Math.round(r.bottom));
        row.full = Math.abs(r.width - whole) < 1;
      }
      return out.map((x) => [x.keys, new Set(x.bottoms).size === 1 ? "level" : "uneven", x.full ? "spans" : "paired"]);
    };
    const cases = [
      [[], [[["limit", "health"], "level", "paired"], [["stats", "backlog"], "level", "paired"]]],
      [["health"], [[["limit", "stats"], "level", "paired"], [["backlog"], "level", "spans"]]],
      [["stats", "health"], [[["limit", "backlog"], "level", "paired"]]],
      [["limit", "health", "backlog"], [[["stats"], "level", "spans"]]],
    ];
    for (const [off, expected] of cases) {
      const v = await t.open("#mission", { size: { width: 1600, height: 900 }, storage: { "panels-off": JSON.stringify(off) } });
      await v.sees(`${off.length} off: their rows`, rows, expected);
      t.is(`${off.length} off: nothing runs over`, await v.run(() => [...document.querySelectorAll(".panels, .panel, #fleet")].filter((e) => e.scrollWidth > e.clientWidth + 1)
        .map((e) => e.dataset.m || e.className)), []);
    }
    const phone = await t.open("#mission", { size: "phone" });
    await phone.click("#tab-panels");
    await phone.sees("a phone's, one to a row, in the same order", rows,
      [[["limit"], "level", "spans"], [["health"], "level", "spans"], [["stats"], "level", "spans"], [["backlog"], "level", "spans"]]);
    t.is("nothing sideways", await phone.sideways(), []);
    t.is("✕ big enough to press", await phone.small(".panel-h .btn"), []);
  },

  "A long line wraps inside its panel: a backlog that can't be read, a PR's title, a health line": async (t) => {
    const long = "backlog.json doesn't parse: expected value at line 1 column 1 in /home/someone/.local/state/bullpen/repos/a-rather-long-repository-name/backlog.json";
    const data = panels();
    data.backlog.repos[2].error = long;
    data.health.lines.push({ level: "warn", kind: "doctor", repo: null, id: null, text: `web: ${long}` });
    for (const size of ["wide", "phone"]) {
      const v = await t.open("#mission", { size, mission: data, storage: { "mission-tab": '"panels"' } });
      t.is(`${size}: the error wraps`, await v.run(() => { const e = document.querySelector('.bk[data-m="bk lanternroom"] .note');
        return [e.textContent.length > 100, e.getClientRects().length && e.offsetHeight > 30, getComputedStyle(e).whiteSpace]; }), [true, true, "normal"]);
      t.is(`${size}: no panel runs over`, await v.run(() => [...document.querySelectorAll(".panel, #fleet")].filter((e) => e.scrollWidth > e.clientWidth + 1)
        .map((e) => e.dataset.m || e.id)), []);
    }
  },

  "The panels' text is at least 4.5:1, light and dark": async (t) => {
    for (const theme of ["light", "dark"]) {
      const v = await t.open("#mission", { theme });
      await v.click('.ask[data-m="ask orchard/L8"] [data-later="ask"]');
      t.is(`${theme}: too faint`, await v.faint(".panels-b"), []);
    }
  },
};
