// Draws each SVG of web/icons at its sizes in Chromium, and writes the PNGs and the ICO into web/src/page/ (make.py starts it).
"use strict";
const fs = require("fs"), path = require("path");
const { chromium } = require(process.env.BULLPEN_PLAYWRIGHT_CORE);

const PAGE = path.join(__dirname, "../src/page");
const MADE = [
  { from: "badge.svg", size: 32, to: "favicon-32.png" },
  { from: "apple-touch-icon.svg", size: 180, to: "apple-touch-icon.png" },
];
const ICO = { from: "badge.svg", sizes: [16, 32], to: "favicon.ico" };

async function draw(page, file, size) {
  const svg = fs.readFileSync(path.join(__dirname, file)).toString("base64");
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(`<body style="margin:0"><img src="data:image/svg+xml;base64,${svg}" width="${size}" height="${size}">`);
  await page.waitForFunction(() => document.images[0].complete);
  return page.screenshot({ omitBackground: true, clip: { x: 0, y: 0, width: size, height: size } });
}

function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let at = head.length;
  images.forEach(({ size, png }, i) => {
    const e = 6 + 16 * i;
    head.writeUInt8(size % 256, e);
    head.writeUInt8(size % 256, e + 1);
    head.writeUInt16LE(1, e + 4);
    head.writeUInt16LE(32, e + 6);
    head.writeUInt32LE(png.length, e + 8);
    head.writeUInt32LE(at, e + 12);
    at += png.length;
  });
  return Buffer.concat([head, ...images.map((i) => i.png)]);
}

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage({ deviceScaleFactor: 1 });
  for (const m of MADE) fs.writeFileSync(path.join(PAGE, m.to), await draw(page, m.from, m.size));
  const images = [];
  for (const size of ICO.sizes) images.push({ size, png: await draw(page, ICO.from, size) });
  fs.writeFileSync(path.join(PAGE, ICO.to), ico(images));
  await browser.close();
  for (const to of [...MADE.map((m) => m.to), ICO.to]) console.log(`web/src/page/${to}`);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
