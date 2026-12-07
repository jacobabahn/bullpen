// The chief (docs/prd/mission-web.md, M7): its column beside the fleet, and beside a chat (a
// drawer from the right under 1,100 px of main part, on Mission only), its chat with what it
// did, from its log, between what it said, a card for each of its asks, its asks in the inbox,
// and its log under the repositories. Its chat is a lane of its own (lanes.js), with the
// composer, working line and >_ every chat has. Hold, Start and each answer to an ask are the
// person's own `bullpen chief` commands, run by the server (web/src/chief.rs). Its column is
// beside a chat (chiefBeside) when the chief runs, it isn't hidden, and the main part is
// CHIEF_COLUMN wide (mission.css's; narrower, Mission's chief is a drawer); there, its view
// (chat or >_) is its own, where on Mission the address says which. c (toChief) goes to its
// message box wherever its column can be. withLog puts what it did between its chat's items.
"use strict";

const chief = {
  asks: [],
  log: [],
  earlier: [],
  more: false,
  drawer: false,
  folded: !!kept("chief-log-folded"),
  session: undefined,
  view: "chat",
};
const ASK_VERB = { accept: "Accept", close: "Close", drop: "Drop", start: "Start", resume: "Resume", answer: "Answer", reply: "Reply", limit: "Clear the limit" };
const LOG_VERB = { accept: "Accepted", close: "Closed", drop: "Dropped", start: "Started", resume: "Resumed", answer: "Answered", reply: "Replied to", say: "Said to", limit: "Cleared the limit" };
DOING.yes = "Doing it…";
const FOR = "The chief is an agent of its own for every repository: it answers questions across them, and passes the work to each one's coordinator.";

const chiefNow = () => (fleet && !fleet.error && fleet.chief) || null;

function chiefRow() {
  const c = chiefNow();
  if (!c) return null;
  const st = c.state || "unknown";
  return { kind: "chief", repo: "", id: "chief", title: "Chief", status: st, mark: `c-${st}`,
    group: st === "gone" ? "done" : st === "blocked" ? "needs" : "active" };
}

function chiefSays(c) {
  if (!c) return "Not running";
  const out = [COORD[c.state] || upper(c.state || "")];
  if (c.hold) out.push(c.hold.by === "brake" ? "on hold: too many acts at once" : "on hold");
  if (c.asks) out.push(`asks you ${c.asks}`);
  return out.join(" · ");
}

function startChief(big) {
  const busy = runningOn({ repo: "", id: "chief" });
  return h("button", { class: big ? "btn primary" : "btn small", type: "button", "data-chief": "start", disabled: !!busy || !live,
    title: "bullpen chief up: starts the chief in a pane of its own" }, busy ? [mark("working"), h("span", {}, DOING.start)] : big ? "Start the chief" : "Start");
}

function holdBtn(c) {
  const held = !!c.hold, busy = ["hold", "release"].includes(runningOn({ repo: "", id: "chief" }));
  const by = held && c.hold.by === "brake" ? "the brake" : "you";
  return h("button", { class: held ? "btn small holdbtn held" : "btn small holdbtn", type: "button", "data-chief": held ? "release" : "hold", disabled: busy || !live,
    title: held ? `On hold since ${clock(c.hold.since)}, by ${by}: Release lets it act again` : "Stop every act of the chief's at once" },
    held ? "Release" : [h("span", { class: "bar" }), "Hold"]);
}

function chiefHead() {
  const c = chiefNow(), sel = lanes.chief.sel, term = !!sel && sel.view === "term";
  return h("div", { class: "chief-h" }, mark(c ? markFor(chiefRow()) : "c-unknown"),
    h("div", { class: "tt" }, h("div", { class: "n" }, "Chief"), h("div", { class: c && c.hold ? "s held" : "s" }, chiefSays(c))),
    c && c.state === "gone" ? startChief(false) : "",
    c ? holdBtn(c) : "",
    c ? h("button", { class: "btn ghost icon-btn", type: "button", "data-m": "term", "aria-pressed": String(term), "aria-label": "Its pane's screen",
      title: term ? "Back to the chat" : "Its pane's screen" }, h("span", { class: "mono" }, ">_")) : "",
    h("button", { class: "btn ghost icon-btn chief-shut", type: "button", "data-chief": "shut", "aria-label": "Close the chief's drawer", title: "Close (esc)" }, "✕"),
    hideColBtn(COLS.chief));
}

function chiefEl() {
  const c = chiefNow();
  const body = c ? chatBody(lanes.chief) : [h("div", { class: "chief-none" }, h("b", {}, "No chief is running"), FOR, h("div", {}, startChief(true)))];
  return h("aside", { class: chief.drawer ? "chief on" : "chief", id: "chief", "aria-label": "The chief", "data-has": c ? "chief" : "none" }, chiefHead(), body);
}

function chiefBtn() {
  const c = chiefNow();
  return h("button", { class: "btn chief-btn", type: "button", "data-chief": "drawer", "aria-expanded": String(chief.drawer), "aria-controls": "chief", title: "The chief (c)" },
    mark(c ? markFor(chiefRow()) : "c-unknown"), h("span", {}, "Chief"), c && c.asks ? h("span", { class: "n-asks" }, String(c.asks)) : "");
}

function drawChief() {
  const el = $("chief");
  if (!el) return;
  const has = chiefNow() ? "chief" : "none";
  if (has === "none" && el.dataset.has === has) return patch(el, chiefEl());
  if (el.dataset.has !== has) {
    el.replaceWith(chiefEl());
    return drawLane(lanes.chief);
  }
  patch(el.querySelector(".chief-h"), chiefHead());
  el.classList.toggle("on", chief.drawer);
}

function chiefDrawer(on) {
  chief.drawer = on;
  drawMission();
  if (on) {
    toItsEnd(lanes.chief);
    toBox(lanes.chief) || ($("chief").querySelector("button:not(:disabled)") || $("chief")).focus();
  } else if ($("chief").contains(document.activeElement)) document.querySelector(".chief-btn").focus();
}
function showChiefBtn() {
  const asks = (chiefNow() || {}).asks || 0;
  return showColBtn(COLS.chief, asks ? [["amber", asks, `it asks you ${asks}`]] : []);
}
const asDrawer = () => { const b = document.querySelector(".chief-btn"); return !!b && b.getClientRects().length > 0; };

function toChief() {
  if (!onMission() && !COLS.chief.can()) return false;
  if (tabbed()) showTab("chief");
  else if (asDrawer() && !chief.drawer) chiefDrawer(true);
  else if (colAway(COLS.chief)) hideCol(COLS.chief, false);
  if (!toBox(lanes.chief) && $("chief")) {
    const b = $("chief").querySelector('[data-chief="start"]');
    if (b && !b.disabled) b.focus();
  }
  return true;
}

function chiefBeside() {
  return chiefCould() && !COLS.chief.hidden;
}
function chiefCould() {
  const c = chiefNow();
  return !!route() && !onMission() && !!c && c.state !== "gone" && columnFits();
}
const CHIEF_COLUMN = 1100;
const columnFits = () => !phoneWide() && $("main").clientWidth >= CHIEF_COLUMN;

function chiefFleet() {
  const c = chiefNow(), s = (c && c.chat && c.chat.session) || null, was = chief.session;
  chief.session = s;
  if (was !== undefined && was !== s && lanes.chief.sel) {
    lanes.chief.chat = null;
    openChat(lanes.chief);
  }
}

const askAim = (id) => ({ repo: "", id, ask: true });
const askTask = (a) => rows.find((r) => r.kind === "task" && r.repo === a.repo && r.id === a.task);
const asksOn = (r) => chief.asks.filter((a) => r.kind === "task" && a.repo === r.repo && a.task === r.id);
const flags = (a) => (a.argv || []).filter((x) => x.startsWith("--") && x !== "--prompt");
function askKey(a) {
  const words = (a.argv || []).filter((x, i, all) => !x.startsWith("--") && !/^--(prompt|coordinator|repo)$/.test(all[i - 1] || ""));
  return words.at(-1) || "";
}
const limitOf = (a) => ({ "": "every usage limit", global: "the usage limit" })[askKey(a)] || `${upper(askKey(a))}'s limit`;
function verbOf(a) {
  if (a.act === "limit") return "Clear it";
  if (a.act === "answer" && askKey(a)) return `Press ${askKey(a)}`;
  if (a.act === "close" && flags(a).includes("--keep-branch")) return "Close, keep its branch";
  if (a.act === "start" && flags(a).includes("--force")) return "Start anyway";
  if (a.act === "drop" && flags(a).includes("--force")) return "Drop anyway";
  return ASK_VERB[a.act] || upper(a.act || "");
}
function doing(a, it) {
  if (a.act === "limit") return `clear ${limitOf(a)}`;
  if (a.act === "answer" && askKey(a)) return `press ${askKey(a)} at ${it === "it" ? "its" : `${it}'s`} prompt`;
  if (a.act === "close" && flags(a).includes("--keep-branch")) return `close ${it} and keep its branch`;
  if (a.act === "start" && flags(a).includes("--force")) return `start ${it} anyway`;
  if (a.act === "drop" && flags(a).includes("--force")) return `drop ${it} anyway, its uncommitted changes too`;
  return `${(ASK_VERB[a.act] || a.act || "").toLowerCase()} ${it}`;
}
function stripAsks(a, r) {
  if (!r || a.void) return "";
  if (a.act === "drop" && flags(a).join(" ") === "--force") return "force";
  if (flags(a).length) return "";
  if ((a.act === "accept" && ["ready", "finished"].includes(r.status)) || (a.act === "close" && r.status === "finished")) return "accept";
  return a.act === "drop" ? "drop" : "";
}

function heardAsks(e) {
  let a;
  try { a = JSON.parse(e.data); } catch (err) { return; }
  chief.asks = Array.isArray(a) ? a : [];
  drawItems(lanes.chief, false);
  drawMission();
}

function askWords(a) {
  return `to ${doing(a, a.task ? "it" : [a.repo, a.coordinator].filter(Boolean).join(" "))}${a.why ? `: ${a.why}` : ""} (${a.rule})`;
}

function askBtn(a, small = true) {
  const busy = runningOn(askAim(a.id));
  return h("button", { class: `btn ${small ? "small " : ""}${a.act === "drop" ? "red" : "go"}`, type: "button", "data-ask": a.id, "data-say": "yes", disabled: !!busy || !live,
    title: a.command }, busy ? [mark("working"), h("span", {}, DOING.yes)] : verbOf(a));
}
const notNow = (a) => h("button", { class: "btn small ghost", type: "button", "data-ask": a.id, "data-say": "no", disabled: !!runningOn(askAim(a.id)) || !live,
  title: "Tells the chief no" }, "Not now");

function chiefAskCard(a) {
  const r = askTask(a), on = [a.repo, a.task || a.coordinator].filter(Boolean).join(" ");
  return h("section", { class: a.void ? "card msg ask void" : "card msg ask", "aria-label": `The chief asks you (${a.id})`, "data-m": `ask ${a.id}` },
    h("div", { class: "card-h" }, mark("needs"), h("span", {}, "The chief asks you"), h("span", { class: "src" }, `${a.id} · ${a.rule}`)),
    h("div", { class: "card-b" },
      h("div", { class: "q" }, `${upper(doing(a, on))}${r ? `: ${r.title}` : ""}?`),
      a.why ? h("p", { class: "why" }, a.why) : "",
      a.void ? h("p", { class: "bad" }, `It's void: ${a.void}.`) : "",
      h("div", { class: "row-b" }, a.void ? "" : askBtn(a),
        stripAsks(a, r) === "accept" ? h("button", { class: "btn small", type: "button", "data-ib": "diff", "data-key": keyOfTask(r), disabled: !live }, "Diff") : "",
        notNow(a))),
    h("div", { class: "card-f" }, a.void ? h("span", {}, "Not now tells the chief: there's nothing left to run.")
      : h("span", {}, `${verbOf(a)} runs `, h("code", {}, a.command), " as you; Not now tells the chief no.")));
}

function askLines(r) {
  return asksOn(r).map((a) => h("div", { class: a.void ? "askline void" : "askline", "data-m": `askline ${a.id}` },
    h("b", {}, "The chief asks"), h("span", { class: "tt", title: askWords(a) }, a.void ? `${askWords(a)}; it's void: ${a.void}` : askWords(a)),
    a.void || ownAnswer(r, a) ? "" : askBtn(a), notNow(a)));
}
const ownAnswer = (r, a) => stripAsks(a, r) === "accept";

function askRows(list) {
  const there = new Set(list.map(keyOfTask));
  return chief.asks.filter((a) => !a.task || !there.has(`${a.repo}/${a.task}`)).map((a) => {
    const r = askTask(a), to = r ? hashOf(r.repo, r.id, "worker") : MISSION;
    return h("div", { class: "ib wash askrow", "data-m": `ib ask ${a.id}`, "data-open": to },
      h("span", { class: "mk" }, mark("needs")),
      h("a", { class: "ib-tx", href: to },
        h("span", { class: "l1" }, h("span", { class: "repo" }, a.repo), a.task ? h("span", { class: "id" }, a.task) : "",
          h("span", { class: "t" }, r ? r.title : a.coordinator || a.command)),
        h("span", { class: "d" }, `The chief asks ${askWords(a)}${a.void ? `; it's void: ${a.void}` : ""}`)),
      h("div", { class: "acts" }, a.void ? "" : askBtn(a), notNow(a)));
  });
}

function answerAsk(id, say) {
  const a = chief.asks.find((x) => x.id === id), r = a && askTask(a);
  if (!a) return;
  if (say === "yes" && stripAsks(a, r) === "force") {
    askFirst("drop", aimOf(r), { force: true, ask: id });
    return drawConfirm();
  }
  if (say === "yes" && stripAsks(a, r)) {
    askFirst(stripAsks(a, r), aimOf(r), { ask: id });
    return drawConfirm();
  }
  run(say, undefined, askAim(id));
}

function heardLog(e) {
  let page;
  try { page = JSON.parse(e.data); } catch (err) { return; }
  chief.log = (page && page.entries) || [];
  if (!chief.earlier.length) chief.more = !!(page && page.more);
  const last = chief.log.at(-1);
  chief.earlier = last ? chief.earlier.filter((x) => x.at < last.at) : [];
  drawItems(lanes.chief, false);
  drawMission();
}

async function readEarlierLog() {
  const all = [...chief.log, ...chief.earlier], last = all.at(-1);
  if (!last) return;
  const out = await read(`/api/chief/log?before=${last.at}`);
  if (!out.ok) return toast(out.error, true);
  chief.earlier = [...chief.earlier, ...(out.body.entries || []).filter((x) => x.at < last.at)];
  chief.more = !!out.body.more;
  drawMission();
}

function logWords(e) {
  const on = [e.repo, e.task || e.coordinator].filter(Boolean).join(" ");
  const verb = LOG_VERB[e.act] || upper(e.act || "");
  if (e.outcome === "asked") {
    const waits = chief.asks.some((a) => a.id === e.ask);
    return { ic: "?", verb: "Asked you", what: on, more: `to ${(ASK_VERB[e.act] || e.act || "").toLowerCase()} it${e.said ? ` (${e.said})` : ""}`,
      res: waits ? ["wait", "waiting"] : ["no", "answered"], cls: "asked" };
  }
  const yes = e.yes ? ", as you said" : "";
  if (e.outcome === "done") return { ic: e.act === "say" ? "→" : "✓", verb, what: on, more: yes, res: ["ok", "done"], cls: "" };
  if (e.outcome === "failed") return { ic: "!", verb: `${upper(e.act || "")} failed`, what: on, more: e.said ? `: ${e.said}` : "", res: ["bad", "failed"], cls: "failed" };
  return { ic: "✕", verb: `${upper(e.act || "")} refused`, what: on, more: e.said ? `: ${e.said}` : "", res: ["no", e.outcome || ""], cls: "refused" };
}

function logRow(e) {
  const w = logWords(e);
  return h("div", { class: `clg ${w.cls}`, "data-m": `lg ${e.at}`, title: [e.command, e.why && `Why: ${e.why}`].filter(Boolean).join("\n") || false },
    h("span", { class: "at num" }, clock(e.time)), h("span", { class: "ic" }, w.ic), h("span", { class: "v" }, w.verb),
    h("span", { class: "what" }, h("b", {}, w.what), w.more), h("span", { class: `res ${w.res[0]}` }, w.res[1]));
}

function logEl() {
  const all = [...chief.log, ...chief.earlier];
  if (!all.length && !chiefNow()) return "";
  return h("section", { class: "block", "aria-label": "The chief's log", "data-m": "chief-log" },
    h("div", { class: "fh" }, h("button", { class: "fold-h", type: "button", "data-chief": "fold", "aria-expanded": String(!chief.folded) }, svg(ICON.chev), h("h3", {}, "The chief's log")),
      h("span", { class: "sub" }, "everything it did or asked, newest first")),
    chief.folded ? "" : all.length ? h("div", { class: "clog" }, all.map(logRow)) : h("div", { class: "calm-line" }, "It hasn't done anything yet"),
    !chief.folded && chief.more ? h("button", { class: "btn small earlier-log", type: "button", "data-chief": "earlier" }, "Earlier") : "");
}

function withLog(chat) {
  const items = chat.items, from = chat.more && items.length ? stamp(items[0].at) : 0;
  const done = [...chief.log, ...chief.earlier].filter((e) => stamp(e.time) >= from).reverse()
    .map((e) => ({ id: `log ${e.at}`, kind: "logged", at: e.time, entry: e }));
  const out = [...items];
  for (const d of done) {
    const at = out.findIndex((i) => stamp(i.at) > stamp(d.at));
    out.splice(at < 0 ? out.length : at, 0, d);
  }
  return out;
}

function loggedItem(item) {
  const e = item.entry, w = logWords(e);
  const r = e.task && rows.find((x) => x.kind === "task" && x.repo === e.repo && x.id === e.task);
  const to = r ? hashOf(r.repo, r.id, "worker") : e.coordinator && rows.some((x) => x.repo === e.repo && x.id === e.coordinator) ? hashOf(e.repo, e.coordinator, "worker") : "";
  return h("div", { class: `did msg ${w.cls}`, "data-m": `logged ${e.at}` }, h("span", { class: `ic ${w.res[0]}` }, w.ic),
    h("span", { class: "v" }, h("b", {}, w.verb), " ", to ? h("a", { href: to }, w.what) : w.what, r ? ` ${r.title}` : "", w.more),
    h("span", { class: `res ${w.res[0]}` }, w.res[1]),
    e.command || e.why ? h("span", { class: "q" }, e.why ? `${e.why} · ` : "", h("code", {}, e.command || "")) : "");
}

document.addEventListener("click", (e) => {
  const b = e.target.closest("[data-chief]");
  if (b && !b.disabled) {
    const does = b.dataset.chief;
    if (does === "drawer") return chiefDrawer(!chief.drawer);
    if (does === "shut") return chiefDrawer(false);
    if (does === "earlier") return void readEarlierLog();
    if (does === "fold") {
      chief.folded = !chief.folded;
      keep("chief-log-folded", chief.folded);
      return drawMission();
    }
    return void run(does, undefined, { repo: "", id: "chief" });
  }
  const ask = e.target.closest("[data-ask]");
  if (ask && !ask.disabled) answerAsk(ask.dataset.ask, ask.dataset.say);
});
