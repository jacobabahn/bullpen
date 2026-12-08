// What the checks share: the page, loaded from file:// with the server stood in for (fetch
// and EventSource), what a check does to it and asks of it, and how it says what's wrong.
"use strict";
const fs = require("fs"), path = require("path");
const { NOW, CHAT, fleet, panels } = require("./data.js");

const PATIENCE = 6000; // how long a condition is waited for

// The sizes a page is opened at: `size` is one of these, or {width, height}.
const PHONE = { isMobile: true, hasTouch: true, userAgent: "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)" };
const SIZES = {
  wide: { viewport: { width: 1280, height: 820 } },
  small: { viewport: { width: 776, height: 700 } }, // the main part at its least, 420
  phone: { viewport: { width: 390, height: 664 }, ...PHONE },
  narrow: { viewport: { width: 320, height: 664 }, ...PHONE },
  tablet: { ...PHONE, viewport: { width: 1024, height: 800 } },
};

/** The page's own files in a folder, index.html's absolute paths made relative for file://,
 * with a stand-in for the stylesheet the server makes. Its address. */
function pageFolder(src, to) {
  for (const f of fs.readdirSync(src)) fs.copyFileSync(path.join(src, f), path.join(to, f));
  const index = path.join(to, "index.html");
  fs.writeFileSync(index, fs.readFileSync(index, "utf8").replace(/(href|src)="\//g, '$1="./').replace("{{version}}", "v1"));
  fs.writeFileSync(path.join(to, "screen.css"), ".term{background:#121513}.screen{color:#d8ded9}");
  return `file://${index}`;
}

/** In the page, before its scripts: the server's part. `stage` is what a check changes and
 * reads: the snapshot, the chat, what each route answers, and what was asked of it. */
function standIn({ fleet: first, chat, mission, storage, refuse, now }) {
  const Real = Date; // not Playwright's clock: it keeps what a timer or a frame throws to itself
  if (now) {
    window.Date = class extends Real {
      constructor(...at) { super(...(at.length ? at : [now])); }
      static now() { return now; }
    };
  }
  for (const name of refuse ? ["localStorage", "sessionStorage"] : []) Object.defineProperty(window, name, { get() { throw new Error("refused"); } });
  for (const [k, v] of Object.entries(storage || {})) if (localStorage.getItem(k) === null) localStorage.setItem(k, v);
  const stage = window.stage = {
    fleet: first, chat, mission, more: false, source: "recorded",
    chiefChat: null,
    posts: [], // each action posted, as "bullpen/BP-3/accept {}"; any other POST by its path after /api/, as "later/orchard/L7/keep {}"
    ids: [], // the ID each message was posted with, in order
    answer: { ok: true, said: "" }, // what an action answers; a number, that status with no body; null, nothing: the request is lost
    behind: 0, // how far the server's clock is behind the page's, in ms
    chatStatus: 200, // what reading a chat answers
    holding: "", held: [], // "act" or "chat": its answers wait for release()
    tour: { state: "ready", steps: [{ n: 1, title: "One", html: "<p>The first step</p>" }] },
    diff: { files: [{ path: "a.rs", added: 1, removed: 0, hunks: [{ at: "@@", lines: ["+added"] }] }] },
    stepCode: {}, // a tour step's code, by its number: else the diff's
    toured: [], // each read of the tour ("tour") or a step's code ("step 2")
    screen: { lines: [...Array(60).keys()].map((i) => `line ${i}`).concat("THE LAST LINE"), prompt: null, error: null },
    reads: [], // each chat read, by its address
    prompts: {},
    promptReads: [],
    asks: [], log: { entries: [], more: false },
    earlierLog: { entries: [], more: false }, logReads: [],

    opened: [], // each stream opened, by its address
    streams: new Set(), // the ones open now
    page: "v1", // the version of the page the server has: the one it's loaded with
    run: "1", // the server's run, the first part of an event's id
    send(name, data, to = "") { for (const s of stage.streams) if (s.url.includes(to)) s.say(name, data); },
    snapshot(f) { stage.fleet = f; stage.send("fleet", f); },
    reconnecting() { for (const s of stage.streams) s.onerror(); },
    release() { stage.holding = ""; for (const go of stage.held.splice(0)) go(); },
    one() { stage.held.shift()(); }, // the first held is answered, the rest wait
  };
  const wait = (what) => (stage.holding === what ? new Promise((go) => stage.held.push(go)) : Promise.resolve());
  const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { "Content-Type": "application/json",
    Date: new Real(Date.now() - stage.behind).toUTCString() } });
  window.fetch = async (url, o) => {
    const u = String(url), at = u.split("?")[0];
    if (at.startsWith("/api/fleet")) return json(stage.fleet);
    if (o && o.method === "POST") {
      const { send, ...body } = JSON.parse(o.body || "{}");
      stage.posts.push(`${at.slice(at.startsWith("/api/act/") ? "/api/act/".length : "/api/".length)} ${JSON.stringify(body)}`);
      if (send) stage.ids.push(send);
      await wait("act");
      if (stage.answer === null) throw new TypeError("Failed to fetch");
      if (typeof stage.answer === "number") return new Response("", { status: stage.answer });
      return json(stage.answer);
    }
    if (at.startsWith("/api/chat/")) {
      stage.reads.push(u);
      await wait("chat");
      if (stage.chatStatus !== 200) return json(stage.chatStatus === 404 ? null : { error: "No." }, stage.chatStatus);
      if (u.includes("before=")) return json({ items: stage.earlier, more: false });
      const items = at === "/api/chat/chief" && stage.chiefChat ? stage.chiefChat : stage.chat;
      return json({ agent: { title: "", who: "worker" }, source: stage.source, items, cursor: 70, transcript: "t", more: stage.more });
    }
    if (at.startsWith("/api/diff/")) return json(stage.diff);
    if (at.startsWith("/api/chief/log")) {
      stage.logReads.push(u);
      return json(stage.earlierLog);
    }
    if (at.startsWith("/api/prompt/")) {
      const k = at.slice("/api/prompt/".length).split("/").map(decodeURIComponent).join("/");
      stage.promptReads.push(k);
      return json(stage.prompts[k] ?? null);
    }
    if (at.startsWith("/api/tour/")) {
      const n = (/step=(\d+)/.exec(u) || [])[1];
      stage.toured.push(n ? `step ${n}` : "tour");
      return json(n ? (stage.stepCode[n] || { change: stage.diff }) : stage.tour);
    }
    throw new Error(`no stand-in for ${u}`);
  };
  window.EventSource = class extends EventTarget {
    constructor(url) {
      super();
      this.readyState = 0;
      this.url = url;
      stage.opened.push(url);
      stage.streams.add(this);
      setTimeout(() => {
        if (this.readyState === 2) return;
        this.readyState = 1;
        this.onopen();
        this.say("page", { version: stage.page });
        this.say("fleet", stage.fleet);
        const named = /[?&]panels=([^&]*)/.exec(url);
        if (named) this.say("mission", Object.fromEntries(decodeURIComponent(named[1]).split(",").map((k) => [k, stage.mission[k]])));
        if (url.includes("watch=chief")) {
          this.say("asks", stage.asks);
          this.say("chief-log", stage.log);
        }
        if (url.includes("screen=1")) this.say("screen", { at: new Date().toISOString(), ...stage.screen });
      }, 0);
    }
    say(name, data) { this.dispatchEvent(new MessageEvent(name, { data: JSON.stringify(data), lastEventId: `${stage.run}.1` })); }
    close() {
      this.readyState = 2;
      stage.streams.delete(this);
    }
  };
  Object.assign(window.EventSource, { OPEN: 1, CLOSED: 2 });
}

class Said extends Error {
  get said() { return true; }
}
const show = (v) => (v === undefined ? "undefined" : JSON.stringify(v));
/** Say a fact that isn't as it should be. */
function wrong(what, was, expected) {
  throw new Said(`${what}\nexpected ${show(expected)}\nwas      ${show(was)}`);
}

/** A check that fails on the page as it is, for a fault that's known (`where`, its backlog
 * entry): it says so and fails no run. Take this off it with the fix. */
const known = (where, check) => Object.assign(check, { known: where });

/** One check: the pages it opens, and what it finds wrong. */
class Check {
  constructor(browsers, url) {
    Object.assign(this, { browsers, url, errors: [], contexts: [] });
  }
  async close() {
    await Promise.all(this.contexts.map((c) => c.close().catch(() => {})));
  }

  /** What was found is what's expected, else the check fails. */
  is(what, was, expected) {
    if (show(was) !== show(expected)) wrong(what, was, expected);
  }

  /** The page, at an address ("#bullpen/BP-26"), once it's drawn. `clock`: its time is the
   * check's to move (View.pass), else Date stands still and timers run. */
  async open(hash = "", { size = "wide", theme = "light", fleet: f = fleet(), chat = CHAT, mission = panels(), storage = null, refuse = false, clock = false, stage = null,
    bars = "none", motion = "reduce" } = {}) {
    const opt = SIZES[size] || { viewport: size }, browser = await this.browsers[bars]();
    const context = await browser.newContext({ ...opt, colorScheme: theme, timezoneId: "America/Los_Angeles", locale: "en-US", reducedMotion: motion });
    this.contexts.push(context);
    const p = await context.newPage();
    p.setDefaultTimeout(PATIENCE);
    p.on("pageerror", (e) => this.errors.push(e.message));
    if (clock) await p.clock.install({ time: NOW });
    await p.addInitScript(standIn, { fleet: f, chat, mission, storage, refuse, now: clock ? 0 : NOW });
    if (stage) await p.addInitScript((s) => Object.assign(window.stage, s), stage);
    await p.goto(this.url + hash);
    const view = new View(p);
    await view.drawn();
    return view;
  }
}

/** A page that's open. */
class View {
  constructor(p) {
    this.p = p;
  }
  run(fn, arg) { return this.p.evaluate(fn, arg); }

  // ---------- waiting ----------
  /** Until a page just loaded has drawn its snapshot and its chat. */
  async drawn() {
    await this.p.waitForFunction(() => fleet && live && shown === keyOf(route())
      && lanesOn().every((L) => L.chat && (L.chat.state !== "loading" || stage.holding === "chat")));
    await this.settle();
  }
  /** Until what's on its way (an address, an answer, a frame) has come: for a check that
   * something doesn't happen. */
  settle() {
    return this.run(() => new Promise((go) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(go, 0)))));
  }
  /** Until what `fn` finds in the page is what's expected, else the check fails. */
  async sees(what, fn, expected, arg) {
    const until = Date.now() + PATIENCE;
    for (;;) {
      const was = await this.run(fn, arg).catch((e) => e.message.split("\n")[0]); // what it looks in may not be there yet
      if (show(was) === show(expected)) return;
      if (Date.now() > until) wrong(what, was, expected);
      await this.settle();
    }
  }
  /** Until the list's row for what's open is all in sight, below its section's header. */
  seesRow(what) {
    return this.sees(what, () => {
      const el = document.querySelector('#groups [aria-current="page"]'), box = document.getElementById("groups").getBoundingClientRect();
      if (!el) return false;
      const r = el.getBoundingClientRect(), head = el.closest(".nest") ? el.closest(".sect").firstChild.offsetHeight : 0;
      return r.top >= box.top + head - 1 && r.bottom <= box.bottom + 1;
    }, true);
  }
  /** Move the page's time on (opened with `clock`). */
  pass(ms) { return this.p.clock.runFor(ms); }

  // ---------- doing ----------
  async key(...keys) {
    for (const k of keys) await this.p.keyboard.press(k);
  }
  type(text) { return this.p.keyboard.type(text); }
  /** Press, at once: no test of whether it can be (`covered` is that one). */
  async click(selector, opt) {
    await this.p.locator(selector).first().click({ noWaitAfter: true, ...opt });
  }
  focus(selector) { return this.p.focus(selector); }
  hover(selector) { return this.p.hover(selector); }
  away() { return this.p.mouse.move(this.p.viewportSize().width - 2, this.p.viewportSize().height - 2); }
  /** Press the row of a task (or, with none, its section's header). */
  row(id, dir = "/state/bullpen/c4") { return this.click(rowOf(id, dir)); }
  go(hash) {
    return this.run((x) => { location.hash = x; }, hash).then(() => this.sees(`the address ${hash} is drawn`,
      () => shown === keyOf(route()) && (!route() || (onMission() ? lanes.chief : lanes.main).sel.view === route().view), true));
  }
  async size(width, height) {
    await this.p.setViewportSize({ width, height });
    await this.settle();
  }
  // the server's part
  async snapshot(f) {
    await this.run((x) => stage.snapshot(x), f);
    await this.settle();
  }
  send(name, data, to) { return this.run(([n, d, w]) => stage.send(n, d, w), [name, data, to]); }
  /** A snapshot in which a task is another status, or has other fields. */
  async task(id, change, f) {
    const now = f || await this.run(() => stage.fleet);
    const t = now.repos.flatMap((r) => r.tasks).find((x) => x.task.id === id);
    Object.assign(t.task, change);
    if (change.status) t.group = { needs: "needs", stopped: "needs", ready: "needs", finished: "needs", done: "done", dropped: "done" }[change.status] || "active";
    await this.snapshot(now);
    return now;
  }
  stage(set) { return this.run((s) => { Object.assign(stage, s); }, set); }

  // ---------- asking ----------
  posts() { return this.run(() => stage.posts); }
  hash() { return this.run(() => location.hash); }
  /** What's on top of the page (keys.js, onTop), "" for none. */
  top() { return this.run(() => onTop()); }
  /** Where the keyboard is: "page", or an element by what it's known by. */
  at() { return this.run(AT); }
  kept(name) { return this.run((n) => JSON.parse(localStorage.getItem(n)), name); }
  text(selector) { return this.run((s) => { const el = document.querySelector(s); return el && el.textContent; }, selector); }
  count(selector) { return this.p.locator(selector).count(); }
  /** The chat, or the screen, is at its end. */
  atEnd() { return this.run(AT_END); }
  /** Of the controls a selector finds, those a press in the middle of wouldn't reach. */
  covered(selector) { return this.run(COVERED, selector); }
  /** Of what a selector finds, those smaller than 44 px one way. */
  small(selector) {
    return this.run((s) => [...document.querySelectorAll(s)].filter((e) => e.getClientRects().length).map((e) => [e.dataset.k || e.textContent.trim() || e.className,
      Math.round(e.offsetWidth), Math.round(e.offsetHeight)]).filter((x) => x[1] < 44 || x[2] < 44), selector);
  }
  /** What makes the page scroll sideways, or leaves the main part. */
  sideways() {
    return this.run(() => {
      const main = document.getElementById("main").getBoundingClientRect(),
        out = document.documentElement.scrollWidth > innerWidth ? [`the page is ${document.documentElement.scrollWidth} wide`] : [];
      if (!main.width) return out;
      for (const e of document.querySelectorAll(".head *, #strip *, .composer *, .card *")) {
        const r = e.getBoundingClientRect();
        if (e.getClientRects().length && !e.closest(".about, .strip-words, svg, pre") && (r.right > main.right + 0.5 || r.left < main.left - 0.5)) out.push(e.className || e.tagName);
      }
      for (const e of document.querySelectorAll(".strip-words > *")) if (e.getBoundingClientRect().right > e.parentElement.getBoundingClientRect().right + 1) out.push(`the strip's ${e.textContent}`);
      return out;
    });
  }
  /** Text under a selector that's too faint: under 4.5:1 on what's behind it. */
  faint(selector) { return this.run(FAINT, selector); }
}

const rowOf = (id, dir = "/state/bullpen/c4") => `#side [data-k="row ${dir}${id ? ` ${id}` : ""}"]`;
const foldOf = (dir = "/state/bullpen/c4") => `#side [data-k="fold ${dir}"]`;

// ---------- run in the page ----------
const AT = () => {
  const el = document.activeElement, d = el.dataset;
  return el === document.body ? "page" : d.confirm ? `question ${d.confirm}` : d.act || d.k || d.m || el.id || el.name || el.className;
};
const AT_END = () => {
  const box = document.getElementById("scroll") || document.getElementById("term");
  return box.scrollHeight - box.scrollTop - box.clientHeight < 2;
};
const COVERED = (selector) => [...document.querySelectorAll(selector)].filter((e) => e.getClientRects().length).filter((e) => {
  const r = e.getBoundingClientRect();
  return ![0.2, 0.5, 0.8].every((x) => {
    const hit = document.elementFromPoint(r.left + r.width * x, r.top + r.height / 2);
    return hit && hit.closest("a, button") === e;
  });
}).map((e) => e.textContent.trim() || e.className);
const FAINT = (selector) => {
  const nums = (c) => (c.match(/[\d.]+/g) || []).map(Number);
  const light = (c) => {
    const [r, g, b] = c.map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const solid = (c) => { const x = nums(c); return x.length && (x.length < 4 || x[3] === 1) ? x.slice(0, 3) : null; };
  const behind = (el) => {
    for (let e = el; e; e = e.parentElement) {
      const c = (e.matches(".sect-h") && solid(getComputedStyle(e, "::before").backgroundColor)) || solid(getComputedStyle(e).backgroundColor);
      if (c) return c;
    }
    return [255, 255, 255];
  };
  const out = [];
  for (const root of document.querySelectorAll(selector)) {
    for (const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT); walk.nextNode();) {
      const el = walk.currentNode.parentElement;
      if (!walk.currentNode.data.trim() || !el.getClientRects().length || getComputedStyle(el).visibility !== "visible" || el.closest(":disabled")) continue;
      const a = light(nums(getComputedStyle(el).color).slice(0, 3)), b = light(behind(el));
      const ratio = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
      if (ratio < 4.5) out.push(`${walk.currentNode.data.trim().slice(0, 24)} ${ratio.toFixed(2)}`);
    }
  }
  return out;
};

module.exports = { Check, known, pageFolder, rowOf, foldOf };
