// Mission on a phone: its three tabs (Inbox, Chief, Panels), kept, with their keys and counts;
// the chief's chat with its box at the bottom; the Panels menu in ⋯; sizes and contrast.
"use strict";
const { withChief, blocked, iso } = require("./data.js");

const ask = (id, more = {}) => ({ id, made: iso(5), act: "answer", argv: ["--coordinator", "c4", "1"], command: "bullpen answer --coordinator c4 1", repo: "bullpen",
  folder: "/src/bullpen", task: "", coordinator: "c4", status: "", rule: "prompt-runs", why: "", answer: null, void: null, ...more });
const seen = (sel) => [...document.querySelectorAll(sel)].filter((e) => e.getClientRects().length).map((e) => e.dataset.m || e.id);
const SHOWN = "#fleet > .block, #chief";
const tabs = () => [...document.querySelectorAll(".mtab")].map((b) => [b.textContent, b.getAttribute("aria-selected")]);
const asked = () => { const m = /[?&]panels=([^&]*)/.exec(stage.opened.at(-1)); return m && m[1]; };

module.exports = {
  "On a phone Mission is three tabs under its header: Inbox (the inbox and repositories), Chief (its chat) and Panels (the panels and the log)": async (t) => {
    const v = await t.open("#mission", { size: "phone", fleet: withChief("idle") });
    t.is("the tabs, Inbox first", await v.run(tabs), [["Inbox5", "true"], ["Chief", "false"], ["Panels", "false"]]);
    t.is("under the header", await v.run(() => document.querySelector(".mtabs").getBoundingClientRect().top >= document.querySelector(".head-main").getBoundingClientRect().bottom), true);
    t.is("Inbox", await v.run(seen, SHOWN), ["inbox", "repos"]);
    t.is("no Chief button: it's a tab", await v.run(() => document.querySelector(".chief-btn").getClientRects().length), 0);
    await v.click("#tab-chief");
    t.is("Chief", await v.run(seen, SHOWN), ["chief"]);
    t.is("the chat as wide as the phone, no ✕, at its end", await v.run(() => [document.getElementById("chief").offsetWidth,
      document.querySelector(".chief-shut").getClientRects().length]), [390, 0]);
    await v.sees("at its end", () => { const b = document.getElementById("chief-scroll"); return b.scrollHeight - b.scrollTop - b.clientHeight < 2; }, true);
    t.is("its box at the bottom, above the home indicator's room", await v.run(() => {
      const d = document.querySelector(".chief .dock"), say = document.getElementById("chief-say").getBoundingClientRect();
      return [Math.round(d.getBoundingClientRect().bottom), say.bottom < innerHeight - 10, parseFloat(getComputedStyle(d).paddingBottom) >= 14];
    }), [664, true, true]);
    await v.click("#tab-panels");
    t.is("Panels", await v.run(seen, SHOWN), ["panels", "chief-log"]);
    t.is("stacked, without the switches", await v.run(() => {
      const tops = [...document.querySelectorAll(".panel")].map((e) => e.getBoundingClientRect().top);
      return [tops.length, tops.every((x, i) => !i || x > tops[i - 1]), document.querySelector(".switches").getClientRects().length];
    }), [4, true, 0]);
    t.is("kept", await v.kept("mission-tab"), "panels");
    const again = await t.open("#mission", { size: "phone", storage: { "mission-tab": '"panels"' } });
    t.is("a page opened later is on it", await again.run(seen, SHOWN), ["panels"]);
    const wide = await t.open("#mission", { size: { width: 1600, height: 900 }, storage: { "mission-tab": '"panels"' } });
    t.is("wider, no tabs and no ⋯, and everything", [await wide.run(seen, ".mtabs, .pmenu"), await wide.run(seen, SHOWN)], [[], ["inbox", "repos", "panels", "chief"]]);
  },

  "Each one keeps where it was scrolled to; the arrows go between them; the Chief tab has its asks' count; c and an ask about no task go to it": async (t) => {
    const v = await t.open("#mission", { size: "phone", fleet: withChief("idle", { asks: 1 }, blocked()), stage: { asks: [ask("A3")] } });
    t.is("the counts", await v.run(tabs), [["Inbox7", "true"], ["Chief1", "false"], ["Panels", "false"]]);
    await v.run(() => { document.getElementById("fleet").scrollTop = 200; });
    await v.click("#tab-panels");
    t.is("Panels from its top", await v.run(() => document.getElementById("fleet").scrollTop), 0);
    await v.click("#tab-inbox");
    t.is("Inbox where it was", await v.run(() => document.getElementById("fleet").scrollTop), 200);
    await v.focus("#tab-inbox");
    await v.key("ArrowRight");
    t.is("→", [await v.run(tabs), await v.at()], [[["Inbox7", "false"], ["Chief1", "true"], ["Panels", "false"]], "tab chief"]);
    await v.key("ArrowRight", "ArrowRight");
    t.is("round to the first", [await v.run(seen, SHOWN), await v.at()], [["inbox", "repos"], "tab inbox"]);
    await v.key("ArrowLeft");
    t.is("← to the last", await v.at(), "tab panels");
    await v.run(() => document.activeElement.blur());
    await v.key("c");
    await v.sees("c: Chief, the cursor in its box", () => [document.querySelector(".mtab[aria-selected=true]").dataset.tab, document.activeElement.id], ["chief", "chief-say"]);
    await v.click("#tab-inbox");
    await v.click('.askrow[data-m="ib ask A3"] .d');
    await v.sees("an ask about no task opens Chief, where its card is", () => [location.hash,
      document.querySelector('#chief [data-m="ask A3"]').getClientRects().length > 0], ["#mission", true]);
  },

  "The Panels menu is in ⋯: a panel switched there is kept and asked for, or not, and the menu stays open until esc": async (t) => {
    const v = await t.open("#mission", { size: "phone", storage: { "mission-tab": '"panels"' } });
    t.is("⋯ is there", await v.run(seen, ".mission-h #more"), ["more-btn"]);
    await v.click("#more");
    const items = () => [...document.querySelectorAll('#menu [role="menuitemcheckbox"]')].map((b) => [b.textContent, b.getAttribute("aria-checked")]);
    await v.sees("its items, all on", items, [["Usage limit", "true"], ["Health", "true"], ["Throughput", "true"], ["Backlogs and PRs", "true"]]);
    t.is("the keyboard on the first", await v.at(), "pm limit");
    t.is("44 px to press", await v.small("#menu button, #more, .mtab"), []);
    await v.key("ArrowDown", "ArrowDown", "Enter");
    await v.sees("Throughput off", () => [...document.querySelectorAll(".panel")].map((e) => e.dataset.m), ["panel limit", "panel health", "panel backlog"]);
    t.is("its item says so, the menu stays", [await v.run(items), await v.top(), await v.at()],
      [[["Usage limit", "true"], ["Health", "true"], ["Throughput", "false"], ["Backlogs and PRs", "true"]], "menu", "pm stats"]);
    t.is("kept, and not asked for", [await v.kept("panels-off"), await v.run(asked)], [["stats"], "limit,health,backlog"]);
    for (const k of ["limit", "backlog", "health"]) await v.click(`#menu [data-panel="${k}"]`);
    await v.sees("all off: a line says ⋯", () => document.querySelector(".panels-b .calm-line").innerText, "Every panel is off: ⋯ shows it again.");
    t.is("nothing asked for", await v.run(asked), null);
    await v.click('#menu [data-panel="stats"]');
    await v.sees("on again, asked for", asked, "stats");
    await v.key("Escape");
    t.is("esc closes it, back to ⋯", [await v.top(), await v.at()], ["", "more-btn"]);
  },

  "Nothing goes sideways on any tab, at 390 and 320 px, and everything there is 44 px to press": async (t) => {
    for (const size of ["phone", "narrow"]) {
      const v = await t.open("#mission", { size, fleet: withChief("idle", { asks: 1 }, blocked()), stage: { asks: [ask("A3")] } });
      for (const tab of ["inbox", "chief", "panels"]) {
        await v.click(`#tab-${tab}`);
        t.is(`${size} ${tab}: sideways`, [await v.sideways(), await v.run(() => [...document.querySelectorAll("#fleet, #chief, .mtabs")]
          .filter((e) => e.getClientRects().length && e.scrollWidth > e.clientWidth + 1).map((e) => e.id || e.className))], [[], []]);
        t.is(`${size} ${tab}: small`, await v.small(".mtab, .mission-h .back, #more, .chief-h .btn, #fleet .btn"), []);
      }
    }
  },

  "The tabs' text is at least 4.5:1, light and dark": async (t) => {
    for (const theme of ["light", "dark"]) {
      const v = await t.open("#mission", { size: "phone", theme, fleet: withChief("idle", { asks: 1 }) });
      t.is(`${theme}: too faint`, await v.faint(".mtabs"), []);
    }
  },
};
