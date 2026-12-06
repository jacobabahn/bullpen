// The two columns and the left one's two modes: Fleet (the sidebar) and Chief (its chat), switched by the toggle, ] and ⌘K and kept; Chief mode's stack on the right, Status in both, the chief's jobs, two lanes, no chief, a phone, and no overflow.
"use strict";
const { withChief, iso, fleet } = require("./data.js");

const WIDE = { width: 1600, height: 900 };
const CHIEF = { mode: JSON.stringify("chief") };
const CHIEF_CHAT = [{ id: "c1", kind: "said", at: iso(5), html: "<p>THE CHIEF'S WORDS</p>" }];
const open = (t, hash, more = {}) => t.open(hash, { size: WIDE, fleet: withChief("idle"), ...more, storage: { ...CHIEF, ...more.storage }, stage: { chiefChat: CHIEF_CHAT, ...more.stage } });
const ASKED = "Count a paste's lines once, and say so in the docs";

function jobs() {
  const f = withChief("idle"), t = (id) => f.repos.flatMap((r) => r.tasks).find((x) => x.task.id === id).task;
  for (const id of ["BP-34", "BP-23", "BP-30"]) t(id).chief_job = { of: "c4", at: iso(30), asked: ASKED };
  t("OR-12").chief_job = { of: "chief", at: iso(10) };
  t("BP-38").by = "chief";
  return f;
}
const mode = () => [document.documentElement.classList.contains("chief-mode"), !!document.getElementById("chief"), document.getElementById("fleetnav").getClientRects().length > 0,
  [...document.querySelectorAll('#side .mode-tabs [aria-selected="true"]')].map((b) => b.dataset.tab)];
const IN_CHIEF = [true, true, false, ["chief"]], IN_FLEET = [false, false, true, ["fleet"]];
const streams = () => [...stage.streams].map((s) => (/(watch=[^&]*|chief=1)/.exec(s.url) || [, "none"])[1]).sort();
const asked = () => [...stage.streams].map((s) => (/[?&]panels=([^&]*)/.exec(s.url) || [])[1]).filter(Boolean).map(decodeURIComponent);

module.exports = {
  "Fleet mode, the first, is the sidebar beside what's picked; Chief mode the chief's chat beside Mission's stack": async (t) => {
    const v = await open(t, "#mission", { storage: { mode: null } });
    t.is("fleet: the sidebar, no chief", await v.run(mode), IN_FLEET);
    t.is("its Mission, the fleet", await v.run(() => [...document.getElementById("fleet").children].map((e) => e.dataset.m)), ["inbox", "repos"]);
    t.is("one stream, with the chief's asks and log", await v.run(streams), ["chief=1"]);
    const c = await open(t, "#mission");
    t.is("chief: its chat in the left column", [...await c.run(mode), await c.text("#chief .chief-h .n"), await c.text("#chief-col .say")], [...IN_CHIEF, "Chief", "THE CHIEF'S WORDS"]);
    t.is("Mission's stack: Status, the inbox, the chief's jobs, the rest", await c.run(() => [...document.getElementById("fleet").children].map((e) => e.dataset.m)),
      ["to-status", "inbox", "jobs", "others"]);
    t.is("the chief's stream hears the page", await c.run(streams), ["watch=chief"]);
    t.is("the left column's names", [await c.run(() => document.getElementById("hide-side").title), await c.run(() => document.getElementById("grip").getAttribute("aria-label"))],
      ["Hide the chief ([)", "The left column's width"]);
  },

  "The toggle, ] and ⌘K's row switch the mode, which is kept over a reload; the right column stays as it is": async (t) => {
    const v = await open(t, "#bullpen/BP-26", { storage: { mode: null } });
    await v.click('#side .mode-tabs [data-tab="chief"]');
    await v.sees("the toggle", mode, IN_CHIEF);
    t.is("kept, the chat still there", [await v.kept("mode"), await v.hash(), await v.text(".head-title")], ["chief", "#bullpen/BP-26", "web: the sidebar's rows say what they wait on"]);
    await v.key("]");
    await v.sees("]", mode, IN_FLEET);
    await v.key("Control+k");
    await v.type("switch");
    t.is("⌘K's row", await v.text("#pal-list .pal-row.hl"), "]Switch to Chief");
    await v.key("Enter");
    await v.sees("⌘K", mode, IN_CHIEF);
    await v.p.reload();
    await v.drawn();
    t.is("kept over a reload", [...await v.run(mode), await v.hash()], [...IN_CHIEF, "#bullpen/BP-26"]);
    await v.focus('#side .mode-tabs [data-tab="chief"]');
    await v.key("ArrowRight");
    await v.sees("the arrows go between them", () => [document.activeElement.dataset.tab, document.documentElement.classList.contains("chief-mode")], ["fleet", false]);
  },

  "In Chief mode a press pushes its chat in Mission's place, with Back; it acts there, and Esc, Back and the browser's back pop it, a reload deep in it too": async (t) => {
    const v = await open(t, "#mission", { fleet: jobs() });
    await v.click('.ib[data-m="ib bullpen/BP-26"] .ib-tx .t');
    await v.sees("its chat, and no list beside it", () => [location.hash, !!document.getElementById("fleet"), document.querySelector(".to-mission").textContent],
      ["#bullpen/BP-26", false, "Back11"]);
    t.is("Back says where it goes", await v.run(() => document.querySelector(".to-mission").getAttribute("aria-label")), "Back to Mission: 1 needs you, 1 stopped");
    await v.click('#strip [data-act="accept"]');
    await v.key("y");
    await v.sees("it acts", () => stage.posts, ["bullpen/BP-26/accept {}"]);
    await v.run(() => document.activeElement.blur());
    await v.key("Escape");
    await v.sees("Esc pops it", () => [location.hash, !!document.querySelector(".mission-h")], ["#mission", true]);
    await v.click("#fleet .statusrow");
    await v.sees("Status pushes", () => [location.hash, document.querySelectorAll(".panel").length], ["#status", 4]);
    await v.click(".to-mission");
    await v.sees("Back pops it", () => location.hash, "#mission");
    await v.click('.job .tline[data-m="t BP-34"]');
    await v.sees("a job's task pushes", () => location.hash, "#bullpen/BP-34");
    await v.p.reload();
    await v.drawn();
    t.is("a reload keeps it", [await v.hash(), await v.count(".head .to-mission"), await v.count("#chief")], ["#bullpen/BP-34", 1, 1]);
    await v.p.goBack();
    await v.sees("the browser's back", () => location.hash, "#mission");
    await v.key("]");
    await v.go("#bullpen/BP-26");
    await v.key("Escape");
    t.is("in Fleet mode there's no stack: Esc stays, and no Back", [await v.hash(), await v.count(".to-mission")], ["#bullpen/BP-26", 0]);
  },

  "The chief's old screen address, #mission/term, is Mission, opened or followed": async (t) => {
    const v = await open(t, "#mission/term");
    const home = () => [location.hash, !!document.querySelector(".mission-h"), document.querySelectorAll(".to-mission").length,
      [...stage.opened, ...stage.reads].some((u) => u.includes("mission/term"))];
    t.is("opened", await v.run(home), ["#mission", true, 0, false]);
    await v.go("#bullpen/BP-26");
    await v.run(() => { location.hash = "#mission/term"; });
    await v.sees("followed", home, ["#mission", true, 0, false]);
  },

  "Status is the panels and the chief's log: a row atop the sidebar in Fleet mode, the first of Mission's stack in Chief mode": async (t) => {
    const v = await open(t, "#bullpen/c4", { storage: { mode: null } });
    t.is("the sidebar's first row", await v.run(() => [...document.querySelectorAll("#groups > .homerow > a")].map((e) => e.dataset.m)), ["mission", "status"]);
    await v.click('#groups [data-m="status"]');
    await v.sees("fleet: the panels, asked for, and the log", () => [location.hash, document.querySelectorAll(".panel").length, !!document.querySelector('[data-m="chief-log"]')],
      ["#status", 4, true]);
    t.is("on the stream", await v.run(asked), ["limit,stats,backlog,health"]);
    t.is("its half marked, no Back", [await v.count('#groups [data-m="status"][aria-current="page"]'), await v.count(".to-mission")], [1, 0]);
    await v.go("#bullpen/c4");
    t.is("a chat's stream asks for none", await v.run(asked), []);
    const c = await open(t, "#mission");
    await c.click("#fleet .statusrow");
    await c.sees("chief: the panels, on the chief's stream", () => [document.querySelectorAll(".panel").length, [...stage.streams].map((s) => s.url.includes("watch=chief") && /panels=/.test(s.url))],
      [4, [true]]);
    await c.click('.pswitch[data-panel="health"]');
    await c.sees("a switch asks again", asked, ["limit,stats,backlog"]);
  },

  "Mission in Chief mode lists the chief's jobs still open, by job with its coordinator and the ask, and counts what else runs": async (t) => {
    const v = await open(t, "#mission", { fleet: jobs() });
    t.is("each job", await v.run(() => [...document.querySelectorAll(".job")].map((e) => [e.querySelector(".name").textContent, e.querySelector(".by").textContent,
      (e.querySelector(".asked") || {}).textContent || "", [...e.querySelectorAll(".tline .id")].map((x) => x.textContent)])),
    [["orchard", "Started by the chief", "", ["OR-12"]], ["bullpen", "Given to c4", `“${ASKED}”`, ["BP-23", "BP-34"]], ["bullpen", "On the chief's word", "", ["BP-38"]]]);
    t.is("the rest that runs", await v.text('[data-m="others"]'), "1 other task runsSee the fleet");
    await v.click('[data-m="others"] button');
    await v.sees("it goes to Fleet", mode, IN_FLEET);
    const none = await open(t, "#mission", { fleet: withChief("idle") });
    t.is("none", [await none.text('[data-m="jobs"] .calm-line'), await none.text('[data-m="others"]')], ["None running", "3 other tasks runSee the fleet"]);
  },

  "Two chats at once: the chief's and the one pushed each have their own stream and box, and a send in each goes to its own agent": async (t) => {
    const v = await open(t, "#bullpen/BP-34");
    t.is("two streams", await v.run(streams), ["watch=bullpen/BP-34/worker", "watch=chief"]);
    await v.send("working", { doing: "thinking", ms: 1000 }, "watch=chief");
    await v.sees("the chief works, in its own lane", () => [document.getElementById("chief-working").hidden, document.getElementById("working").hidden], [false, true]);
    await v.focus("#say");
    await v.type("to the worker");
    await v.key("Meta+Enter");
    await v.focus("#chief-say");
    await v.type("to the chief");
    await v.key("Enter");
    await v.sees("each to its own", () => stage.posts, ['bullpen/BP-34/tell {"text":"to the worker","now":true,"others":0}', 'chief/tell {"text":"to the chief"}']);
    await v.key("Escape");
    await v.key("i");
    t.is("i to the chat's box", await v.at(), "say");
    await v.key("Escape");
    await v.key("c");
    t.is("c to the chief's", await v.at(), "chief-say");
    await v.click('.chief-h [data-m="term"]');
    await v.sees("the chief's >_ is its own", () => [location.hash, !!document.getElementById("chief-screen"), !!document.getElementById("col")], ["#bullpen/BP-34", true, true]);
  },

  "c goes to the chief's box from Fleet mode, the left column shown; so does an ask about no task, whose card is in its chat": async (t) => {
    const v = await open(t, "#bullpen/c4", { storage: { mode: null, "side-hidden": "true" } });
    await v.key("c");
    await v.sees("Chief mode, shown, in its box", () => [document.documentElement.classList.contains("chief-mode"), document.documentElement.classList.contains("side-away"),
      document.activeElement.id], [true, false, "chief-say"]);
    const ask = { id: "A4", made: iso(5), act: "start", argv: ["--repo", "orchard", "c1"], command: "bullpen up", repo: "orchard", folder: "/src/orchard", task: "",
      coordinator: "c1", status: "", rule: "up", why: "", answer: null, void: null };
    const w = await open(t, "#mission", { storage: { mode: null }, fleet: withChief("idle", { asks: 1 }), stage: { asks: [ask] } });
    await w.click('.ib[data-m="ib ask A4"] .ib-tx');
    await w.sees("the ask's row", () => [document.documentElement.classList.contains("chief-mode"), location.hash, !!document.querySelector('#chief-col [data-m="ask A4"]')],
      [true, "#mission", true]);
  },

  "With no chief running Chief mode says so, with Start, and the right column works without it": async (t) => {
    const v = await open(t, "#mission", { fleet: fleet() });
    t.is("its note", [await v.text(".chief-none b"), await v.count(".ib")], ["No chief is running", 5]);
    await v.key("c");
    t.is("c to Start", await v.run(() => document.activeElement.dataset.chief), "start");
    await v.click('[data-chief="start"]');
    await v.sees("Start", () => stage.posts, ["chief/start {}"]);
    await v.click('.ib[data-m="ib bullpen/BP-28"] .ib-tx .t');
    await v.sees("a chat pushed", () => [location.hash, !!document.getElementById("col")], ["#bullpen/BP-28", true]);
  },

  "On a phone one column, with tabs: Chief and Fleet the left column in that mode, Inbox Mission; a chat's back goes up the stack": async (t) => {
    const v = await open(t, "", { size: "phone" });
    const showing = () => [location.hash, document.getElementById("side").getClientRects().length > 0, !!document.getElementById("chief") && document.getElementById("chief").getClientRects().length > 0,
      document.getElementById("main").getClientRects().length > 0];
    t.is("the chief", await v.run(showing), ["", true, true, false]);
    t.is("its tabs", await v.run(() => [...document.querySelectorAll("#side .mode-tabs .mtab")].map((b) => b.dataset.tab)), ["chief", "inbox", "fleet"]);
    await v.click('#side [data-tab="inbox"]');
    await v.sees("Inbox: Mission, with the tabs", () => [location.hash, document.querySelector(".mission-h .mode-tabs").getClientRects().length > 0], ["#mission", true]);
    t.is("nothing sideways on Mission", await v.sideways(), []);
    await v.click('.ib[data-m="ib bullpen/BP-26"] .ib-tx .t');
    await v.sees("a chat", () => location.hash, "#bullpen/BP-26");
    await v.click(".head .back");
    await v.sees("back up to Mission", () => location.hash, "#mission");
    await v.click('.mission-h [data-tab="fleet"]');
    await v.sees("Fleet: the list", () => [location.hash, document.getElementById("groups").getClientRects().length > 0, document.documentElement.classList.contains("chief-mode")],
      ["", true, false]);
    await v.click('#side [data-tab="chief"]');
    await v.sees("Chief again", showing, ["", true, true, false]);
    t.is("nothing sideways, 44 px to press", [await v.sideways(), await v.small(".mtab")], [[], []]);
  },

  "Nothing goes sideways at 1,100, 1,400 or 1,800 px, in either mode, on Mission, Status or a chat": async (t) => {
    const over = () => {
      const out = document.documentElement.scrollWidth > innerWidth ? ["the page"] : [];
      for (const id of ["side", "main", "fleet", "chief-scroll", "scroll"]) {
        const e = document.getElementById(id);
        if (e && e.scrollWidth > e.clientWidth + 1) out.push(id);
      }
      return out;
    };
    for (const width of [1100, 1400, 1800]) {
      for (const m of ["fleet", "chief"]) {
        const v = await open(t, "#mission", { size: { width, height: 800 }, fleet: jobs(), storage: { mode: JSON.stringify(m) } });
        for (const hash of ["#mission", "#status", "#bullpen/BP-25"]) {
          await v.go(hash);
          t.is(`${width} px, ${m}, ${hash}`, [await v.run(over), await v.sideways()], [[], []]);
        }
      }
    }
  },

  "Chief mode's text is at least 4.5:1, light and dark": async (t) => {
    for (const theme of ["light", "dark"]) {
      const v = await open(t, "#mission", { theme, fleet: jobs() });
      t.is(`${theme}: too faint`, await v.faint("#side .mode-tabs, .chief-h, #chief-col, .mission-h, #fleet"), []);
    }
  },
};
