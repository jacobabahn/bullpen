// verify-bullpen's browser: opens the run's bullpen web in headless Chromium, does each step in order, and keeps what it read (DOM text, the API's JSON) in the evidence folder. Run by `sandbox.py browser RUN -- STEPS`.
"use strict";
const fs = require("fs"), path = require("path");

const USAGE = `steps, each one argument:
  goto:HASH              open the page at #HASH (#proj/BP-1, #mission; "" for the first view)
  click:SELECTOR         click it (CSS, or Playwright's role=button[name="Drop"])
  fill:SELECTOR=TEXT     type TEXT into it
  press:KEY              press a key (Enter, Escape, j...)
  wait:SELECTOR          wait until it shows
  gone:SELECTOR          wait until it's gone
  waittext:SELECTOR=TEXT wait until its text has TEXT
  text:NAME=SELECTOR     keep its text as evidence/NAME.txt, and print it
  fetch:NAME=PATH        GET PATH as the page does, keep the JSON as evidence/NAME.json`;
const TIMEOUT = 15000;

function split(arg) {
  const at = arg.indexOf(":");
  if (at < 0) throw new Error(`a step is KIND:WHAT, not ${JSON.stringify(arg)}\n${USAGE}`);
  return [arg.slice(0, at), arg.slice(at + 1)];
}

function pair(what) {
  const at = what.indexOf("=");
  if (at < 0) throw new Error(`${JSON.stringify(what)} needs an =`);
  return [what.slice(0, at), what.slice(at + 1)];
}

async function step(page, url, evidence, arg) {
  const [kind, what] = split(arg);
  if (kind === "goto") {
    await page.goto(url + (what ? `#${what.replace(/^#/, "")}` : ""), { waitUntil: "load" });
    return page.waitForFunction(() => document.querySelector("main") && document.body.innerText.trim().length > 0, null, { timeout: TIMEOUT });
  }
  if (kind === "click") return page.locator(what).first().click({ timeout: TIMEOUT });
  if (kind === "press") return page.keyboard.press(what);
  if (kind === "wait") return page.locator(what).first().waitFor({ state: "visible", timeout: TIMEOUT });
  if (kind === "gone") return page.locator(what).first().waitFor({ state: "hidden", timeout: TIMEOUT });
  const [a, b] = pair(what);
  if (kind === "fill") return page.locator(a).first().fill(b, { timeout: TIMEOUT });
  if (kind === "waittext") {
    return page.waitForFunction(([sel, text]) => [...document.querySelectorAll(sel)].some((el) => el.innerText.includes(text)),
      [a, b], { timeout: TIMEOUT });
  }
  if (kind === "text") {
    const text = await page.locator(b).first().innerText({ timeout: TIMEOUT });
    fs.writeFileSync(path.join(evidence, `${a}.txt`), text + "\n");
    return text;
  }
  if (kind === "fetch") {
    const body = await page.evaluate(async (p) => (await fetch(p, { headers: { Accept: "application/json" } })).json(), b);
    fs.writeFileSync(path.join(evidence, `${a}.json`), JSON.stringify(body, null, 2) + "\n");
    return `${JSON.stringify(body).length} bytes of JSON`;
  }
  throw new Error(`no step ${kind}\n${USAGE}`);
}

async function main() {
  const [url, evidence, ...steps] = process.argv.slice(2);
  if (!steps.length) {
    console.log(USAGE);
    return 2;
  }
  const { chromium } = require(process.env.BULLPEN_PLAYWRIGHT_CORE);
  const browser = await chromium.launch();
  const log = path.join(evidence, "browser.jsonl");
  const errors = [];
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    for (const arg of steps) {
      const at = new Date().toISOString();
      try {
        const said = await step(page, url, evidence, arg);
        fs.appendFileSync(log, JSON.stringify({ at, step: arg, ok: true, said: typeof said === "string" ? said : undefined }) + "\n");
        console.log(`ok   ${arg}${typeof said === "string" ? `\n${said}` : ""}`);
      } catch (e) {
        fs.appendFileSync(log, JSON.stringify({ at, step: arg, ok: false, error: String(e.message || e), errors }) + "\n");
        console.log(`FAIL ${arg}\n${e.message || e}`);
        if (errors.length) console.log(`the page's errors:\n${errors.join("\n")}`);
        return 1;
      }
    }
    if (errors.length) console.log(`the page's errors:\n${errors.join("\n")}`);
    return 0;
  } finally {
    await browser.close();
  }
}

main().then((code) => process.exit(code), (e) => {
  console.error(e);
  process.exit(1);
});
