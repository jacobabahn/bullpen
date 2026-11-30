// The page's colours: the theme and its side, what's kept of them, and the menu they're
// picked from. The themes' tokens are measured by tests/test_web_themes.py.
"use strict";
const { blocked } = require("./data.js");

const look = () => [document.documentElement.dataset.colours, document.documentElement.dataset.theme];
const focused = () => document.activeElement.dataset.v;

// Each rule, and its check.
module.exports = {
  "With nothing kept, what isn't a theme kept, or storage refused, it's Bullpen and the system's side, as that changes": async (t) => {
    for (const how of [{}, { storage: { colours: "nope", theme: "x" } }, { refuse: true }]) {
      const v = await t.open("#bullpen/c4", { theme: "dark", ...how });
      t.is(JSON.stringify(how), await v.run(look), ["bullpen", "dark"]);
      await v.p.emulateMedia({ colorScheme: "light" });
      await v.sees("the system's changes", look, ["bullpen", "light"]);
    }
  },

  "A theme or a side pressed applies at once, the menu stays open, and both are kept, apart; System is kept as none": async (t) => {
    const v = await t.open("#bullpen/c4");
    await v.click("#theme");
    await v.click('#themes [data-v="gruvbox"]');
    await v.click('#themes [data-v="dark"]');
    const kept = () => v.run(() => [localStorage.getItem("colours"), localStorage.getItem("theme")]);
    t.is("pressed", [await v.run(look), await v.top(), await kept()], [["gruvbox", "dark"], "themes", ["gruvbox", "dark"]]);
    await v.p.reload();
    await v.drawn();
    t.is("over a reload", await v.run(look), ["gruvbox", "dark"]);
    await v.click("#theme");
    await v.click('#themes [data-v="system"]');
    t.is("System", [await v.run(look), await kept()], [["gruvbox", "light"], ["gruvbox", null]]);
    const w = await t.open("#bullpen/c4", { refuse: true });
    await w.click("#theme");
    await w.click('#themes [data-v="solarized"]');
    t.is("storage refused: for the visit", await w.run(look), ["solarized", "light"]);
  },

  "The theme kept is there before anything is painted": async (t) => {
    const v = await t.open("#bullpen/c4", { storage: { colours: "tokyonight", theme: "dark" } });
    await v.p.addInitScript(() => new MutationObserver((_, seen) => {
      if (!document.body) return;
      window.early = [document.documentElement.dataset.colours, document.documentElement.dataset.theme];
      seen.disconnect();
    }).observe(document, { childList: true, subtree: true }));
    await v.p.reload();
    await v.drawn();
    t.is("as the body begins", await v.run(() => window.early), ["tokyonight", "dark"]);
  },

  "t opens the menu on the theme shown; the arrows, Home and End move in it, Enter chooses, letters do nothing, Esc goes back": async (t) => {
    const v = await t.open("#bullpen/BP-26");
    await v.focus("#strip [data-act=tour]");
    await v.key("t");
    const walk = [await v.run(focused)];
    for (const k of ["ArrowDown", "ArrowUp", "ArrowUp", "ArrowRight", "End", "Home"]) {
      await v.key(k);
      walk.push(await v.run(focused));
    }
    t.is("the keyboard's way", walk, ["bullpen", "catppuccin", "bullpen", "system", "light", "contrast", "light"]);
    await v.key("a", "d", "j", "n", "y", "t", "End", "Enter");
    t.is("Enter, after letters", [await v.run(look), await v.top(), await v.hash(), await v.posts()], [["contrast", "light"], "themes", "#bullpen/BP-26", []]);
    await v.key("Alt+ArrowDown");
    t.is("alt and an arrow moves no section", await v.kept("order"), null);
    await v.key("Escape");
    t.is("Esc", [await v.top(), await v.at()], ["", "tour"]);
  },

  "A press outside, Tab, its button or ⌘K closes the menu": async (t) => {
    const v = await t.open("#bullpen/c4");
    for (const [how, does, top, at] of [["a press outside", () => v.p.mouse.click(800, 300), ""], ["Tab", () => v.key("Tab"), ""],
      ["its button", () => v.click("#theme"), "", "theme"], ["⌘K", () => v.key("Control+k"), "jump"]]) {
      await v.click("#theme");
      t.is(`open, before ${how}`, await v.top(), "themes");
      await does();
      t.is(how, await v.top(), top);
      if (at) t.is(`the keyboard after ${how}`, await v.at(), at);
      if (top) await v.key("Escape");
    }
  },

  "A question the menu was over takes no y for a second": async (t) => {
    const v = await t.open("#bullpen/BP-26", { clock: true });
    await v.key("a");
    await v.pass(1500);
    await v.click("#theme");
    await v.key("Escape", "y");
    t.is("y at once", [await v.top(), await v.posts()], ["question", []]);
    await v.pass(1500);
    await v.key("y");
    await v.sees("then", () => stage.posts, ["bullpen/BP-26/accept {}"]);
  },

  "In every theme and side the sidebar, the header, the strip and a question are 4.5:1, and what's off in all but Bullpen has a dashed edge": async (t) => {
    const v = await t.open("#bullpen/BP-26", { fleet: blocked() });
    for (const theme of await v.run(() => THEMES.map(([k]) => k).filter((k) => k !== "bullpen"))) {
      for (const side of ["light", "dark"]) {
        await v.run(([a, b]) => { chooseLook("theme", a); chooseLook("side", b); }, [theme, side]);
        await v.key("a");
        t.is(`${theme} ${side}: too faint`, await v.faint("#side, .head, #strip, #confirm"), []);
        await v.key("Escape");
        t.is(`${theme} ${side}: off`, await v.run(() => {
          const b = document.querySelector("#strip .btn");
          b.disabled = true;
          const said = getComputedStyle(b).outlineStyle;
          b.disabled = false;
          return said;
        }), "dashed");
      }
    }
  },

  "On a phone the menu is all on the screen, upright and on its side, with 44 px to press, and t does nothing in a chat": async (t) => {
    for (const size of [[390, 664], [320, 568], [700, 330]]) {
      const v = await t.open("", { size: "phone" });
      await v.size(...size);
      await v.p.tap("#theme");
      t.is(`${size}`, [await v.run(() => { const r = document.getElementById("themes").getBoundingClientRect(); return r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }), await v.small("#themes button")], [true, []]);
    }
    const v = await t.open("#bullpen/BP-26", { size: "phone" });
    await v.key("t");
    t.is("in a chat", await v.top(), "");
  },
};
