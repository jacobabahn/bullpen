// The left column's two modes (docs/web.md, The two modes): Chief, the chief's chat, and
// Fleet, the sidebar. The toggle at the column's top, ] and ⌘K's row switch them; the mode is
// kept in this browser, and width.js reads it before the first paint. On a phone the toggle
// is three tabs, Chief, Inbox and Fleet, over the list and over Mission: Inbox is Mission, and
// the other two the left column in that mode; a tab goes to its screen.
"use strict";

const MODES = [{ key: "chief", name: "Chief" }, { key: "fleet", name: "Fleet" }];
const chiefMode = () => mode === "chief";
const otherMode = () => MODES.find((m) => m.key !== mode);

function setMode(to) {
  if (to === mode) return;
  mode = to;
  keep("mode", to);
  document.documentElement.classList.toggle("chief-mode", to === "chief");
  drawHideSide();
  picked();
  drawSide();
}

function pickTab(key) {
  if (key === "inbox") return void (location.hash = MISSION);
  setMode(key);
  if (phoneWide() && location.hash.length > 1) location.hash = "";
}
function switchMode() {
  pickTab(otherMode().key);
  return true;
}
const tabOn = () => (phoneWide() && onMission() ? "inbox" : mode);

function modesEl() {
  const tabs = phoneWide() ? [MODES[0], { key: "inbox", name: "Inbox" }, MODES[1]] : MODES;
  return h("div", { class: "mode-tabs", role: "tablist", "aria-label": "The left column", "data-m": "modes" }, tabs.map((t) => {
    const on = t.key === tabOn();
    return h("button", { class: "mtab", type: "button", role: "tab", "aria-selected": String(on), tabindex: on ? "0" : "-1", "data-tab": t.key,
      "data-m": `tab ${t.key}`, title: t.key === "inbox" ? "Mission: the inbox" : `${t.name} in the left column (])`, "aria-keyshortcuts": t.key === "inbox" ? false : "]" },
    tabWords(t));
  }));
}

function tabWords(t) {
  if (t.key === "chief") {
    const c = chiefNow();
    return [mark(c ? markFor(chiefRow()) : "c-unknown"), h("span", {}, t.name), c && c.asks ? h("span", { class: "n-asks", title: "Its asks that wait" }, String(c.asks)) : ""];
  }
  const n = t.key === "inbox" && fleet && !fleet.error ? inboxOf(rows).length + askRows(inboxOf(rows)).length : 0;
  return [h("span", {}, t.name), n ? h("span", { class: "n-in num", title: "In the inbox" }, String(n)) : ""];
}

function drawModes() {
  for (const el of document.querySelectorAll(".mode-tabs")) patch(el, modesEl());
}

function tabKey(e) {
  const tab = e.target.closest('.mode-tabs [role="tab"]');
  const all = tab ? [...tab.parentElement.children] : [], i = all.indexOf(tab), n = all.length;
  const to = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 }[e.key];
  if (i < 0 || to === undefined) return;
  e.preventDefault();
  const key = all[to].dataset.tab;
  pickTab(key);
  const again = [...document.querySelectorAll(`.mode-tabs [data-tab="${key}"]`)].find((b) => b.getClientRects().length);
  if (again) again.focus();
}

document.addEventListener("click", (e) => {
  const tab = e.target.closest(".mode-tabs [data-tab]");
  if (tab) return pickTab(tab.dataset.tab);
  const to = e.target.closest("[data-mode]");
  if (to) return setMode(to.dataset.mode);
  const ask = e.target.closest(".askrow");
  if (ask && ask.dataset.open === MISSION && !e.target.closest("button, input, form")) {
    e.preventDefault();
    toChief();
  }
});
document.addEventListener("keydown", tabKey);
window.addEventListener("resize", drawModes);
