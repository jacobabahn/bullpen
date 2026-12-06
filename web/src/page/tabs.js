// Mission on a phone (docs/prd/mission-web.md, decision 20 and M8): three tabs under its header,
// Inbox (the inbox, then the repositories), Chief (its chat, the whole screen) and Panels (the
// panels that are on, then the chief's log), and the Panels menu in the header's ⋯. Wider than a
// phone neither is drawn: the fleet and the chief's column are side by side, or it's a drawer.
"use strict";

const TABS = [
  { key: "inbox", name: "Inbox" },
  { key: "chief", name: "Chief" },
  { key: "panels", name: "Panels" },
];
const mtab = {
  on: TABS.some((t) => t.key === kept("mission-tab")) ? kept("mission-tab") : "inbox",
  scrolled: {},
};

function tabsEl() {
  return h("div", { class: "mtabs", role: "tablist", "aria-label": "Mission", "data-m": "tabs" }, TABS.map((t) => {
    const on = t.key === mtab.on;
    return h("button", { class: "mtab", type: "button", role: "tab", id: `tab-${t.key}`, "aria-selected": String(on), tabindex: on ? "0" : "-1",
      "aria-controls": t.key === "chief" ? "chief" : "fleet", "data-tab": t.key, "data-m": `tab ${t.key}` }, tabWords(t));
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

function panelsMenu() {
  const on = panelsOn();
  return h("div", { class: "more pmenu", "data-m": "pmenu" },
    h("button", { class: "btn ghost icon-btn", type: "button", id: "more", "data-m": "more-btn", title: "Panels", "aria-label": "Panels", "aria-haspopup": "menu",
      "aria-expanded": String(menuOn), "aria-controls": "menu" }, svg(ICON.more)),
    h("div", { class: "menu", id: "menu", role: "menu", "aria-label": "Panels", hidden: !menuOn }, PANELS.map((p) =>
      h("button", { class: "btn", type: "button", role: "menuitemcheckbox", "aria-checked": String(on.includes(p)), tabindex: "-1", "data-panel": p.key,
        "data-m": `pm ${p.key}` }, h("span", { class: "pbox" }), p.name))));
}

function showTab(key) {
  const grid = document.querySelector(".mgrid"), fleetEl = $("fleet");
  if (fleetEl && mtab.on !== "chief") mtab.scrolled[mtab.on] = fleetEl.scrollTop;
  mtab.on = key;
  keep("mission-tab", key);
  if (!grid) return;
  grid.dataset.shows = key;
  drawMission();
  if (key === "chief") {
    const s = my(lanes.chief, "scroll") || my(lanes.chief, "term");
    if (s) s.scrollTop = s.scrollHeight;
  } else if (fleetEl) fleetEl.scrollTop = mtab.scrolled[key] || 0;
}

const tabbed = () => onMission() && onPhone();

function tabKey(e) {
  const tab = e.target.closest('[role="tab"]');
  const i = tab ? TABS.findIndex((t) => t.key === tab.dataset.tab) : -1, n = TABS.length;
  const to = { ArrowRight: (i + 1) % n, ArrowLeft: (i + n - 1) % n, Home: 0, End: n - 1 }[e.key];
  if (i < 0 || to === undefined) return;
  e.preventDefault();
  showTab(TABS[to].key);
  $(`tab-${TABS[to].key}`).focus();
}

document.addEventListener("click", (e) => {
  const tab = e.target.closest(".mtabs [data-tab]");
  if (tab) return showTab(tab.dataset.tab);
  const ask = e.target.closest(".askrow");
  if (ask && ask.dataset.open === MISSION && !e.target.closest("button, input, form") && (tabbed() || colAway(COLS.chief))) {
    e.preventDefault();
    if (tabbed()) showTab("chief");
    else hideCol(COLS.chief, false);
  }
});
document.addEventListener("keydown", tabKey);
