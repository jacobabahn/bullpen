// Mission, the page's home: its address, its row and key, the header's top line, the
// inbox's order and its rows' actions, and the repositories' cards with a coordinator gone.
"use strict";
const { fleet, blocked, counted, task, repo } = require("./data.js");

const inboxIds = () => [...document.querySelectorAll(".ib")].map((e) => e.dataset.m.slice(3));
const ib = (k) => `.ib[data-m="ib ${k}"]`;
const PROMPT = { who: "worker", question: "Do you want to proceed?", options: [{ key: "1", label: "Yes" }, { key: "2", label: "No, and tell Claude what to do differently" }],
  id: "ab12", asked: ["Bash command"], review: false, draft: false };

module.exports = {
  "A page with no address opens on Mission; a phone's on the list; #mission opens it, and from a chat, m and ⌘K go there": async (t) => {
    const v = await t.open("");
    t.is("it opens", [await v.hash(), await v.count('#groups .mission-half[aria-current="page"]')], ["#mission", 1]);
    t.is("its header", await v.text(".head-title"), "Mission");
    t.is("nothing kept as the last opened", await v.kept("last"), null);
    const phone = await t.open("", { size: "phone" });
    t.is("a phone's list", [await phone.hash(), await phone.run(() => document.getElementById("app").classList.contains("list"))], ["", true]);
    t.is("with Mission's half first", await phone.run(() => document.querySelector("#groups > *").firstChild.dataset.m), "mission");
    const w = await t.open("#bullpen/BP-34");
    await w.key("m");
    await w.sees("m goes there", () => [location.hash, !!document.querySelector(".mission-h")], ["#mission", true]);
    await w.go("#bullpen/BP-34");
    await w.click("#groups .mission-half");
    await w.sees("so does its half", () => location.hash, "#mission");
    await w.run(() => history.back());
    await w.sees("Back goes to the chat", () => shown, "bullpen/BP-34/worker");
  },

  "Mission and Status share the sidebar's top row; Mission's half has chips for what needs you and stopped, and says the rest in its name": async (t) => {
    const v = await t.open("#bullpen/c4", { fleet: blocked() });
    const half = () => v.run(() => { const m = document.querySelector("#groups .mission-half");
      return [m.parentElement.children.length, [...m.querySelectorAll(".chip")].map((c) => `${c.classList[1]} ${c.textContent}`), m.getAttribute("aria-label")]; });
    t.is("its chips and name", await half(), [2, ["amber 2", "red 1"], "Mission: 2 need you, 1 stopped, 3 ready"]);
    t.is("one row", await v.run(() => { const [a, b] = document.querySelectorAll("#groups .home-half"); return [a.getBoundingClientRect().top === b.getBoundingClientRect().top,
      a.offsetWidth === b.offsetWidth]; }), [true, true]);
    await v.snapshot(counted(0, 0, 2));
    t.is("with only what's ready", await half(), [2, [], "Mission: Nothing needs you, 2 ready"]);
    await v.focus('#side [data-k="row /state/bullpen/c4"]');
    await v.key("ArrowUp");
    t.is("up from the first section", await v.at(), "status");
    await v.key("ArrowUp");
    t.is("and up again", await v.at(), "mission");
    await v.key("ArrowRight");
    t.is("right goes to Status's half", await v.at(), "status");
    await v.key("ArrowLeft");
    t.is("and left back", await v.at(), "mission");
    await v.key("Enter");
    await v.sees("Enter opens it, marked", () => [location.hash, document.querySelector('#groups [aria-current="page"]').dataset.k], ["#mission", "mission"]);
    await v.focus('#groups [data-k="status"]');
    await v.key("Enter");
    await v.sees("and Status's", () => [location.hash, [...document.querySelectorAll('#groups .sel')].map((e) => e.dataset.k)], ["#status", ["status"]]);
  },

  "At the sidebar's least width and on a phone, Mission's chips are whole and the top row doesn't overflow": async (t) => {
    const spills = () => {
      const row = document.querySelector(".homerow").getBoundingClientRect(), out = [];
      for (const e of document.querySelectorAll(".homerow *")) {
        const r = e.getBoundingClientRect();
        if (e.getClientRects().length && !e.closest(".name") && (r.right > row.right + 0.5 || r.left < row.left - 0.5)) out.push(e.className.baseVal ?? e.className);
      }
      for (const h of document.querySelectorAll(".home-half")) if (h.scrollWidth > h.clientWidth) out.push(h.dataset.k);
      for (const c of document.querySelectorAll(".mission-half .chip")) if (c.getBoundingClientRect().right > c.parentElement.getBoundingClientRect().right) out.push(c.textContent);
      return [out, [...document.querySelectorAll(".mission-half .chip")].map((c) => c.textContent)];
    };
    for (const [size, storage, amber, red] of [["wide", { width: "260" }, 15, 12], ["wide", { width: "260" }, 150, 120], ["phone", null, 150, 120]]) {
      const v = await t.open("", { size, storage, fleet: counted(amber, red, 3) });
      t.is(`${size} ${amber}/${red}: inside`, await v.run(spills), [[], [`${amber}`, `${red}`]]);
      await v.run(() => { const [a, r] = document.querySelectorAll(".mission-half .chip .num"); a.textContent = "1234"; r.textContent = "999"; });
      t.is(`${size}, four digits drawn: inside`, await v.run(spills), [[], ["1234", "999"]]);
    }
  },

  "The header's top line is mission control's, what waits on you in amber, with the time on its right": async (t) => {
    const v = await t.open("#mission", { fleet: blocked() });
    t.is("its words", await v.run(() => [...document.querySelectorAll(".mission-h .about > *")].map((e) => (e.matches(".warn") ? "!" : "") + e.textContent)),
      ["!1 coordinator blocked", "!2 need you", "3 ready", "3 of 11 running", "3 repos"]);
    t.is("the time", /\d\d:\d\d/.test(await v.text(".mission-h .time")), true);
    await v.snapshot(counted(0, 0, 0));
    t.is("with nothing open", await v.text(".mission-h .about"), "1 repo");
  },

  "The inbox: what needs you or stopped, then coordinators blocked at a prompt, then what's ready or finished, each the longest waiting first": async (t) => {
    const v = await t.open("#mission", { fleet: blocked() });
    t.is("its rows", await v.run(inboxIds), ["bullpen/BP-28", "bullpen/BP-31", "orchard/c1", "bullpen/BP-25", "bullpen/BP-26", "bullpen/BP-23"]);
    t.is("each with its repository before its ID", await v.text(`${ib("bullpen/BP-28")} .l1`), "bullpenBP-28Sort the board's marks by age within a group");
    t.is("a coordinator's says its prompt", [await v.text(`${ib("orchard/c1")} .t`), await v.text(`${ib("orchard/c1")} .d`)],
      ["c1 is blocked at a prompt", "Bash command: git push --force-with-lease"]);
    t.is("their washes", await v.run(() => [...document.querySelectorAll(".ib")].map((e) => e.className.replace("ib ", ""))),
      ["stopped", "wash", "coordrow wash", "ready", "ready", "finished"]);
    t.is("one waiting over 5 minutes has its pill", await v.count(`${ib("bullpen/BP-31")} .age.over`), 1);
    const quiet = await t.open("#mission", { fleet: counted(0, 0, 0) });
    t.is("nothing waits", await quiet.text(".calm-line"), "Nothing needs you");
  },

  "A row's buttons are the strip's: Accept and Close ask first and then run, Resume runs, Diff opens its drawer; a press elsewhere opens its chat": async (t) => {
    const v = await t.open("#mission", { fleet: blocked() });
    const buttons = () => Object.fromEntries([...document.querySelectorAll(".ib")].map((e) => [e.dataset.m.slice(3), [...e.querySelectorAll("[data-ib]")].map((b) => b.textContent)]));
    t.is("each row's", await v.run(buttons), { "bullpen/BP-28": ["Resume"], "bullpen/BP-31": [], "orchard/c1": [], "bullpen/BP-25": ["Diff", "Accept"],
      "bullpen/BP-26": ["Diff", "Accept"], "bullpen/BP-23": ["Close"] });
    await v.click(`${ib("bullpen/BP-28")} [data-ib="resume"]`);
    await v.sees("Resume", () => stage.posts, ["bullpen/BP-28/resume {}"]);
    await v.click(`${ib("bullpen/BP-26")} [data-ib="accept"]`);
    t.is("Accept asks", [await v.top(), await v.text("#confirm h4")], ["question", "BP-26: Accept and merge into main?"]);
    await v.key("y");
    await v.sees("and accepts", () => stage.posts.at(-1), "bullpen/BP-26/accept {}");
    await v.click(`${ib("bullpen/BP-23")} [data-ib="accept"]`);
    t.is("Close asks", await v.text("#confirm [data-confirm=yes]"), "Close");
    await v.click("#confirm [data-confirm=no]");
    t.is("Cancel runs nothing", (await v.posts()).length, 2);
    await v.click(`${ib("bullpen/BP-25")} [data-ib="diff"]`);
    await v.sees("Diff", () => document.querySelector("#drawer .drawer-h").textContent.startsWith("BP-25's change"), true);
    await v.key("Escape");
    t.is("Mission's still", [await v.hash(), await v.count("#drawer")], ["#mission", 0]);
    await v.click(`${ib("bullpen/BP-28")} .age`);
    await v.sees("a press on its row", () => location.hash, "#bullpen/BP-28");
  },

  "A row at a prompt has its options, pressed with the prompt's ID, and its prompt is read again after; a coordinator's too": async (t) => {
    const v = await t.open("#mission", { fleet: blocked(), stage: { prompts: { "bullpen/BP-31": PROMPT, "orchard/c1": { ...PROMPT, who: "coordinator", id: "cd34" } } } });
    await v.sees("its options", () => [...document.querySelectorAll('.ib[data-m="ib bullpen/BP-31"] .opt')].map((o) => o.textContent),
      ["1Yes", "2No, and tell Claude what to do differently"]);
    t.is("read once", await v.run(() => stage.promptReads.filter((k) => k === "bullpen/BP-31").length), 1);
    t.is("side by side, each as wide as its words", await v.run(() => { const [a, b] = document.querySelectorAll('.ib[data-m="ib bullpen/BP-31"] .opt');
      return [a.getBoundingClientRect().top === b.getBoundingClientRect().top, a.offsetHeight < 40]; }), [true, true]);
    await v.click(`${ib("bullpen/BP-31")} [data-inpress="1"]`);
    await v.sees("pressed", () => stage.posts, ['bullpen/BP-31/answer {"key":"1","prompt":"ab12"}']);
    await v.sees("and said", () => document.querySelector('.ib[data-m="ib bullpen/BP-31"] .said').textContent, "Pressed 1 in its pane.");
    await v.sees("read again", () => stage.promptReads.filter((k) => k === "bullpen/BP-31").length, 2);
    await v.click(`${ib("orchard/c1")} [data-inpress="2"]`);
    await v.sees("a coordinator's", () => stage.posts.at(-1), 'orchard/c1/answer {"key":"2","prompt":"cd34"}');
    await v.sees("and after No, a link to say what instead", () => document.querySelector('.ib[data-m="ib orchard/c1"] .said a').getAttribute("href"), "#orchard/c1");
    await v.stage({ answer: { ok: false, error: "the prompt changed: nothing was sent" }, prompts: { "bullpen/BP-31": { ...PROMPT, id: "ef56" } } });
    await v.task("BP-31", { since: new Date(Date.now() - 60e3).toISOString() });
    await v.sees("the new prompt's", () => document.querySelector('.ib[data-m="ib bullpen/BP-31"] .opt').disabled, false);
    await v.click(`${ib("bullpen/BP-31")} [data-inpress="1"]`);
    await v.sees("one refused is said", () => document.getElementById("toast").textContent, "BP-31: the prompt changed: nothing was sent");
  },

  "A task its coordinator asks about has a line to reply on, sent to the coordinator": async (t) => {
    const f = fleet();
    Object.assign(f.repos[0].tasks[0].task, { ask: true, why: "Which database?" });
    const v = await t.open("#mission", { fleet: f });
    t.is("no prompt read for it", await v.run(() => stage.promptReads.includes("bullpen/BP-31")), false);
    await v.click(`${ib("bullpen/BP-31")} input`);
    await v.type("Postgres");
    await v.key("Enter");
    await v.sees("sent", () => stage.posts, ['bullpen/BP-31/reply {"text":"Postgres"}']);
    await v.sees("and shown on its row", () => document.querySelector('.ib[data-m="ib bullpen/BP-31"] .answer .bubble').textContent, "Postgres");
    t.is("still Mission", await v.hash(), "#mission");
  },

  "A card for each repository, in the sidebar's order: its coordinators, how much of max_running it uses, and five of its tasks not in the inbox": async (t) => {
    const f = fleet();
    f.repos[0].running = { now: 3, max: 3, queued: 1 };
    f.repos[1].running = { now: 1, max: 3, queued: 0 };
    f.repos[0].tasks.push(task("BP-39", "todo", "Print the legend", "Not started. s starts it.", 50));
    f.repos[1].broken = ["OR-9.json: not JSON"];
    const v = await t.open("#mission", { fleet: f });
    t.is("in order", await v.run(() => [...document.querySelectorAll(".repo-c .name")].map((e) => e.textContent)), ["bullpen", "orchard", "lanternroom"]);
    const card = (n) => v.run((i) => { const c = document.querySelectorAll(".repo-c")[i];
      return [c.querySelector(".run") && c.querySelector(".run").className, c.querySelector(".run") && c.querySelector(".run").textContent,
        [...c.querySelectorAll(".co .w")].map((e) => e.textContent), [...c.querySelectorAll(".tline .id")].map((e) => e.textContent),
        c.querySelector(".tmore") && c.querySelector(".tmore").textContent]; }, n);
    t.is("bullpen's, full", await card(0), ["run full", "3 of 3 running · 1 queued", ["Working"], ["BP-33", "BP-34", "BP-37", "BP-35", "BP-38"], "and 1 more"]);
    t.is("orchard's", await card(1), ["run", "1 of 3 running", ["Idle"], ["OR-12"], null]);
    t.is("its task files that don't parse", await v.text(".repo-c:nth-child(2) .broken"), "1 task file doesn't parse: bullpen doctor says which");
    t.is("and more opens its coordinator's chat", await v.run(() => document.querySelector(".tmore").getAttribute("href")), "#bullpen/c4");
    t.is("a task's line says its words", await v.text('.tline[data-m="t BP-35"] .w'), "Started by itself (L4). Waits on BP-33 · 55m");
  },

  "A coordinator gone, or none, is said in amber with Start, which runs up in its repository": async (t) => {
    const f = fleet();
    f.repos.push(repo("saltmarsh", [], [task("SM-1", "todo", "Plant the west bank", "Not started. s starts it.", 4, { coordinator: "" })]));
    const v = await t.open("#mission", { fleet: f, stage: { answer: { ok: true, running: true, act: "1.4" } } });
    const lantern = '.repo-c[data-m="repo /state/lanternroom"]';
    t.is("gone", [await v.text(`${lantern} .co.gone .w`), await v.text(`${lantern} .co.gone button`)], ["Gone", "Start"]);
    t.is("in amber, as a blocked one", await v.run((s) => getComputedStyle(document.querySelector(s)).color, `${lantern} .co.gone .w`),
      await v.run(() => getComputedStyle(document.querySelector(".about .warn")).color));
    await v.click(`${lantern} [data-up]`);
    await v.sees("Start", () => stage.posts, ["lanternroom/c1/up {}"]);
    await v.sees("it's starting", () => document.querySelector('.repo-c[data-m="repo /state/lanternroom"] [data-up]').textContent, "Starting…");
    await v.send("done", { act: "1.4", repo: "lanternroom", task: "c1", action: "up", ok: true, said: "Coordinator and board started.", error: "", force: false });
    await v.sees("and said when it's done", () => document.getElementById("toast").textContent, "Coordinator and board started.");
    t.is("none", await v.text('.repo-c[data-m="repo /state/saltmarsh"] .co.gone .w'), "No coordinator");
    await v.click('.repo-c[data-m="repo /state/saltmarsh"] [data-up]');
    await v.sees("its first", () => stage.posts.at(-1), "saltmarsh/c1/up {}");
  },

  "In Fleet mode Mission is the fleet alone, with no chief; on a phone it's a screen of its own, whose tabs go back to the list": async (t) => {
    const v = await t.open("#mission", { size: { width: 1600, height: 900 } });
    t.is("no chief, the inbox and the repositories", [await v.count("#chief"), await v.run(() => [...document.getElementById("fleet").children].map((e) => e.dataset.m))],
      [0, ["inbox", "repos"]]);
    const phone = await t.open("#mission", { size: "phone", fleet: blocked() });
    t.is("a phone's", [await phone.run(() => document.getElementById("side").getClientRects().length), await phone.count(".ib")], [0, 6]);
    t.is("nothing sideways", await phone.sideways(), []);
    await phone.click('.mission-h [data-tab="fleet"]');
    await phone.sees("Fleet goes back to the list", () => document.getElementById("app").classList.contains("list"), true);
  },

  "Mission's styles are its own: a tour's code header keeps its line with no gap under it": async (t) => {
    const v = await t.open("#mission");
    t.is("a .fh outside Mission", await v.run(() => { const e = document.body.appendChild(Object.assign(document.createElement("div"), { className: "code" }));
      e.innerHTML = '<div class="fh">x</div>'; return getComputedStyle(e.firstChild).marginBottom; }), "0px");
  },

  "Mission's text is at least 4.5:1, light and dark": async (t) => {
    for (const theme of ["light", "dark"]) {
      const v = await t.open("#mission", { theme, fleet: blocked() });
      t.is(`${theme}: too faint`, await v.faint(".mission-h, #fleet, .chief, .homerow"), []);
    }
  },
};
