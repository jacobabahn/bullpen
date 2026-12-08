// The page's icons (docs/web.md, Icons): its links, each one loading at its size, and the SVG's tiles on a light and a dark tab.
"use strict";
const fs = require("fs"), path = require("path"), { fileURLToPath } = require("url");

const readableCopy = (t, name) => `data:image/svg+xml;base64,${fs.readFileSync(path.join(path.dirname(fileURLToPath(t.url)), name)).toString("base64")}`;

const linkedIconsLoaded = () => Promise.all([...document.querySelectorAll('link[rel~="icon"], link[rel="apple-touch-icon"]')].map(async (l) => {
  const img = new Image();
  img.src = l.href;
  try {
    await img.decode();
    return [l.rel, l.getAttribute("href"), img.naturalWidth, img.naturalHeight];
  } catch (e) {
    return [l.rel, l.getAttribute("href"), String(e)];
  }
}));

const tileColours = async (href) => {
  const img = new Image(16, 16);
  img.src = href;
  await img.decode();
  const c = document.createElement("canvas");
  c.width = c.height = 16;
  const g = c.getContext("2d");
  g.drawImage(img, 0, 0, 16, 16);
  return [[3, 3], [12, 3], [3, 12], [12, 12]].map(([x, y]) => "#" + [...g.getImageData(x, y, 1, 1).data.slice(0, 3)].map((n) => n.toString(16).padStart(2, "0")).join(""));
};

module.exports = {
  "The page links its SVG icon, a 32 px PNG and the 180 px Home Screen icon, and each loads; /favicon.ico is there too, at 32": async (t) => {
    const v = await t.open("#bullpen/c4");
    t.is("the links", await v.run(linkedIconsLoaded), [
      ["icon", "./favicon.svg", 16, 16],
      ["icon", "./favicon-32.png", 32, 32],
      ["apple-touch-icon", "./apple-touch-icon.png", 180, 180],
    ]);
    t.is("the ICO browsers ask for", await v.run(async () => {
      const img = new Image();
      img.src = "./favicon.ico";
      await img.decode();
      return [img.naturalWidth, img.naturalHeight];
    }), [32, 32]);
  },

  "The SVG's tiles are the page's ink on a light tab and light on a dark one, the last amber in both": async (t) => {
    for (const [theme, ink, amber] of [["light", "#1b211e", "#e2a83c"], ["dark", "#e5eae6", "#eaa83a"]]) {
      const v = await t.open("#bullpen/c4", { theme });
      t.is(theme, await v.run(tileColours, readableCopy(t, "favicon.svg")), [ink, ink, ink, amber]);
    }
  },
};
