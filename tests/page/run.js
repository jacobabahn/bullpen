// Runs the page's checks: every area's, side by side in one Chromium, and says which fail
// (run.py starts it).
"use strict";
const fs = require("fs"), os = require("os"), path = require("path");
const { Check, pageFolder } = require("./lib.js");

const SHARED = ["run.js", "lib.js", "data.js"];
const AREAS = fs.readdirSync(__dirname).filter((f) => f.endsWith(".js") && !SHARED.includes(f)).map((f) => f.slice(0, -3)).sort();
const AT_ONCE = Math.max(2, Math.min(8, os.cpus().length)); // pages open at a time
const LONGEST = 40000; // a check that takes longer is stuck

function args(argv) {
  const out = { areas: [], page: path.join(__dirname, "../../web/src/page"), word: "", slowest: 0 };
  for (let i = 0; i < argv.length; i++) {
    const takes = { "--page": "page", "-k": "word", "--slowest": "slowest" }[argv[i]];
    if (takes) {
      if (argv[i + 1] === undefined) fail(`${argv[i]} needs a value`);
      out[takes] = argv[++i];
    } else if (AREAS.includes(argv[i])) out.areas.push(argv[i]);
    else fail(`There's no area ${argv[i]}: they are ${AREAS.join(", ")}`);
  }
  if (!out.areas.length) out.areas = AREAS;
  return out;
}
function fail(why) {
  console.error(why);
  process.exit(2);
}

/** One check: null when it holds, else what's wrong. */
async function run(one, browsers, url) {
  const t = new Check(browsers, url);
  let timer;
  const stuck = new Promise((_, no) => { timer = setTimeout(() => no(new Error(`it took over ${LONGEST / 1000} s`)), LONGEST); });
  try {
    await Promise.race([one.check(t), stuck]);
    t.is("errors the page threw", t.errors, []);
    return null;
  } catch (e) {
    const threw = t.errors.length && !e.said ? `\nThe page threw: ${t.errors.join("; ")}` : "";
    return (e.said ? e.message : e.stack) + threw;
  } finally {
    clearTimeout(timer);
    await t.close();
  }
}

async function main() {
  const { areas, page, word, slowest } = args(process.argv.slice(2));
  const all = areas.flatMap((area) => Object.entries(require(`./${area}.js`)).map(([rule, check]) => ({ area, rule, check })))
    .filter((one) => one.rule.toLowerCase().includes(word.toLowerCase()));
  if (!all.length) fail(`No rule has "${word}"`);
  const from = Date.now();
  const { chromium } = require(process.env.BULLPEN_PLAYWRIGHT_CORE);
  let browser, classic;
  try {
    browser = await chromium.launch();
  } catch (e) {
    console.log(e.message.split("\n").find((l) => l.trim()));
    process.exit(77);
  }
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "bullpen-page-"));
  const bad = [], known = [], queue = all.slice();
  const browsers = { none: async () => browser, classic: () => (classic ||= chromium.launch({ ignoreDefaultArgs: ["--hide-scrollbars"] })) };
  try {
    const url = pageFolder(page, folder);
    await Promise.all(Array.from({ length: AT_ONCE }, async () => {
      for (let one; (one = queue.shift());) {
        const began = Date.now(), why = await run(one, browsers, url);
        one.took = Date.now() - began;
        if (one.check.known) known.push(`${why ? "Known" : "Fixed, so take off its mark"} (${one.check.known}): ${one.area}: ${one.rule}`);
        else if (why) bad.push({ ...one, why });
        process.stdout.write(!why ? "." : one.check.known ? "k" : "F");
      }
    }));
  } finally {
    await browser.close();
    if (classic) await (await classic).close();
    fs.rmSync(folder, { recursive: true, force: true });
  }
  console.log();
  for (const { area, rule, why } of bad) console.log(`\nFAIL ${area}: ${rule}\n${why.replace(/^/gm, "  ")}`);
  if (known.length) console.log(`\n${known.join("\n")}`);
  for (const { area, rule, took } of all.sort((a, b) => b.took - a.took).slice(0, +slowest)) console.log(`${(took / 1000).toFixed(1).padStart(6)} s  ${area}: ${rule}`);
  console.log(`\n${all.length - known.length - bad.length} of ${all.length - known.length} checks hold (${areas.join(", ")}), ${((Date.now() - from) / 1000).toFixed(1)} s`);
  process.exit(bad.length ? 1 : 0);
}

main();
