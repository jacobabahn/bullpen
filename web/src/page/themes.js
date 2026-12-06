// The page's colours: the theme and its side (light, dark, or the system's), both kept in
// this browser, and the menu they're picked from (the button at the sidebar's top, or t).
// Not deferred, as width.js isn't: it runs before there's anything to paint, so the page is
// never drawn in one theme and then another. It sets data-colours and data-theme on the
// page; the colours themselves are themes.css's, one block for each theme's side.
"use strict";

const THEMES = [
  ["bullpen", "Bullpen"],
  ["catppuccin", "Catppuccin"],
  ["gruvbox", "Gruvbox"],
  ["rosepine", "Rosé Pine"],
  ["solarized", "Solarized"],
  ["tokyonight", "Tokyo Night"],
  ["contrast", "High contrast"],
];
const SIDES = [["light", "Light"], ["dark", "Dark"], ["system", "System"]];
const SYSTEM_DARK = matchMedia("(prefers-color-scheme: dark)");

// ---------- what's chosen ----------
const look = {
  theme: oneKept("colours", THEMES) || "bullpen",
  side: oneKept("theme", SIDES.slice(0, 2)) || "system",
};

/** What's kept under a name, when it's one of these; else null (none kept, or storage refused). */
function oneKept(name, these) {
  try {
    const v = localStorage.getItem(name);
    return these.some(([key]) => key === v) ? v : null;
  } catch (e) { return null; }
}

/** The side shown: the one chosen, or the system's now. */
const sideNow = () => (look.side === "system" ? (SYSTEM_DARK.matches ? "dark" : "light") : look.side);

/** Put the theme and its side on the page, and on the picker's swatches. */
function putLook() {
  const side = sideNow();
  Object.assign(document.documentElement.dataset, { colours: look.theme, theme: side });
  document.querySelector('meta[name="color-scheme"]').content = side; // the blank page before the styles are in
  for (const el of document.querySelectorAll(".sw")) el.dataset.theme = side;
  for (const b of document.querySelectorAll("#themes button")) b.setAttribute("aria-checked", String(look[b.dataset.look] === b.dataset.v));
}

putLook();
SYSTEM_DARK.addEventListener("change", putLook);

/** Choose a theme, or a side: at once, and kept. System is kept as none. */
function chooseLook(what, v) {
  look[what] = v;
  putLook();
  const name = what === "theme" ? "colours" : "theme";
  try {
    if (v === "system") localStorage.removeItem(name);
    else localStorage.setItem(name, v);
  } catch (e) { /* kept for this visit only */ }
}

// ---------- the menu ----------
let themesFrom = null; // where the keyboard was when it opened
const themesOn = () => !!$("themes") && !$("themes").hidden;
const themesShown = () => $("theme").getClientRects().length > 0 && !colAway(COLS.side); // not a phone's chat, nor the sidebar hidden

function themesEl() {
  const item = (what, v, kids, cls) => h("button", { class: cls, type: "button", role: "menuitemradio", tabindex: "-1", "data-look": what, "data-v": v }, kids);
  return h("div", { class: "themes", id: "themes", role: "menu", tabindex: "-1", "aria-label": "Theme", hidden: true },
    h("div", { class: "modes", role: "group", "aria-label": "Light or dark" }, SIDES.map(([v, name]) => item("side", v, name))),
    h("div", { role: "group", "aria-label": "Colours" }, THEMES.map(([v, name]) => item("theme", v, [
      h("span", { class: "tick", "aria-hidden": "true" }, "✓"), h("span", {}, name),
      h("span", { class: "sw", "aria-hidden": "true", "data-colours": v }, ["ink", "accent", "amber", "green", "red"].map((c) => h("i", { class: c }))),
    ], "pick"))));
}

/** Open the menu, on the theme shown, or close it: back to where the keyboard was, unless
 * it has gone elsewhere (`back`). Whether there's a menu to open. */
function openThemes(on, back = true) {
  if (on === themesOn()) return on;
  if (on && !themesShown()) return false;
  if (on) themesFrom = placeNow();
  $("themes").hidden = !on;
  $("theme").setAttribute("aria-expanded", String(on));
  if (on) $("themes").querySelector('.pick[aria-checked="true"]').focus();
  else {
    letGo($("themes"));
    if (act.confirm) unread(); // it may have changed under the menu
    if (back) themesFrom();
  }
  return true;
}

/** A key in the menu: the arrows go through a group, and up and down from one to the
 * other. Whether it was one of its. */
function themesKey(e) {
  const at = document.activeElement.closest("#themes button");
  const [modes, picks] = [".modes button", ".pick"].map((s) => [...$("themes").querySelectorAll(s)]);
  if (e.key === "Tab") return void themesTab();
  if (e.key === "Home" || e.key === "End") return goItem(e.key === "Home" ? modes[0] : picks[picks.length - 1]);
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
  if (!step) return false;
  const upDown = e.key === "ArrowDown" || e.key === "ArrowUp";
  const mode = modes.find((b) => b.getAttribute("aria-checked") === "true");
  if (!at) return goItem(step > 0 ? modes[0] : picks[picks.length - 1]);
  if (modes.includes(at)) return goItem(upDown ? picks[step > 0 ? 0 : picks.length - 1] : modes[(modes.indexOf(at) + step + modes.length) % modes.length]);
  return upDown ? goItem(picks[picks.indexOf(at) + step] || mode) : true;
}
function goItem(el) {
  el.focus();
  return true;
}
/** Tab leaves the menu, from the button it's under. */
function themesTab() {
  themesFrom = () => $("theme").focus();
  openThemes(false);
}

document.addEventListener("DOMContentLoaded", () => {
  const b = $("theme");
  b.after(themesEl());
  putLook();
  b.addEventListener("click", () => {
    if (themesOn()) return openThemes(false);
    b.focus(); // Safari doesn't, on a press
    openThemes(true);
  });
  const menu = $("themes");
  menu.addEventListener("click", (e) => {
    const item = e.target.closest("button");
    if (!item) return;
    item.focus();
    chooseLook(item.dataset.look, item.dataset.v);
  });
  // a press or the keyboard going anywhere else closes it
  const outside = (el) => el && !menu.contains(el) && !b.contains(el);
  document.addEventListener("pointerdown", (e) => outside(e.target) && openThemes(false, false));
  document.addEventListener("focusin", (e) => outside(e.target) && openThemes(false, false));
  window.addEventListener("resize", () => themesShown() || openThemes(false, false));
  window.addEventListener("hashchange", () => openThemes(false, false)); // a phone's list goes
});
