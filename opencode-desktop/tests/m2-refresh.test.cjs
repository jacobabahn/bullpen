// The open Chat kept up to date, and a coordinator's question reaching it: the real init.ts
// with all four modules, over a fake bullpen web behind the host's Http service.
"use strict"

const { test } = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")
const ts = require("typescript")

const GUI = path.join(__dirname, "..", "gui")
const ORIGIN = "https://box.tail1234.ts.net"
const BP1 = { repo: "alpha", id: "BP-1", who: "worker" }
const BP2 = { repo: "alpha", id: "BP-2", who: "worker" }

function flat(children, out = []) {
  for (const c of Array.isArray(children) ? children : [children]) {
    if (Array.isArray(c)) flat(c, out)
    else if (c && typeof c === "object") out.push(c)
  }
  return out
}
const ui = new Proxy({}, {
  get: (_, type) =>
    type === "text"
      ? (content, props) => ({ type, props: { ...props, content }, children: [] })
      : (props, children) => ({ type, props: props || {}, children: flat(children || []) }),
})

function loadInit(task) {
  const cache = new Map()
  const load = (name) => {
    if (cache.has(name)) return cache.get(name).exports
    const mod = { exports: {} }
    cache.set(name, mod)
    const js = ts.transpileModule(fs.readFileSync(path.join(GUI, name + ".ts"), "utf8"), {
      compilerOptions: { target: ts.ScriptTarget.ES2021, module: ts.ModuleKind.CommonJS, esModuleInterop: true },
    }).outputText
    const req = (spec) => {
      if (spec === "@opencode/ui") return { __esModule: true, default: ui }
      if (spec === "@opencode/plugin") return { __esModule: true, default: { defineWindow: (f) => f } }
      return load(spec.replace("./", ""))
    }
    new Function("require", "exports", "module", "task", js)(req, mod.exports, mod, task)
    return mod.exports
  }
  return load("init").default
}

function signal() {
  const fns = new Set()
  let version = 0
  return {
    Fire: (...a) => (version++, [...fns].forEach((f) => f(...a))),
    Version: () => version,
    Connect: (f) => (fns.add(f), { Disconnect: () => fns.delete(f) }),
  }
}

function editor() {
  const Changed = signal()
  let text = ""
  const set = (t) => { if (t !== text) { text = t; Changed.Fire(t) } }
  return { Text: () => text, SetText: set, Version: Changed.Version, Focus() {}, Changed }
}

const flush = async () => { for (let i = 0; i < 5; i++) await new Promise((r) => setImmediate(r)) }
function gate() {
  let open
  const until = new Promise((r) => (open = r))
  return { until, open }
}
const said = (id, text = id) => ({ id, kind: "said", at: 1, html: `<p>${text}</p>` })
const range = (from, to) => Array.from({ length: to - from }, (_, i) => said("m" + (from + i)))

function makeWeb() {
  const web = {
    tasks: { "BP-1": { status: "working" }, "BP-2": { status: "working" } },
    chats: { "BP-1": [said("a1", "first words")], "BP-2": [said("b1", "other chat")] },
    transcript: "t1",
    prompt: null,
    posts: [],
    gets: [],
    hold: null,
    fail: null,
    answer: () => ({ ok: true, said: "sent", error: "" }),
  }
  const group = (s) => (["needs", "stopped", "ready", "finished"].includes(s) ? "needs" : s === "done" ? "done" : "active")
  const route = (p, q) => {
    if (p === "/api/fleet") {
      const tasks = Object.entries(web.tasks).map(([id, t]) => ({
        group: group(t.status), confirm: null, task: { id, title: id + " title", coordinator: "c1", ...t },
      }))
      const coordinators = [{ id: "c1", word: "idle", group: "active", text: "", state: "idle" }]
      return { repos: [{ name: "alpha", root: "/srv/alpha", dir: "/state/alpha", coordinators, tasks }], chief: null }
    }
    const id = p.split("/").pop()
    if (p.startsWith("/api/prompt/")) return web.prompt
    if (p.startsWith("/api/diff/")) return { files: [], note: "", cut: false }
    const all = web.chats[id], before = q.get("before")
    const end = before ? all.findIndex((i) => i.id === before) : all.length
    const start = Math.max(0, end - 200)
    return { agent: null, source: "recorded", why: null, items: all.slice(start, end), cursor: all.length, transcript: web.transcript, more: start > 0 }
  }
  web.fetch = async (req) => {
    const url = new URL(req.url)
    if (req.method === "POST") {
      web.posts.push({ path: url.pathname, body: req.json })
      const out = web.answer(url.pathname, req.json)
      return "status" in out ? out : { ok: true, status: 200, json: out }
    }
    web.gets.push(url.pathname + url.search)
    const failed = web.fail && web.fail(url.pathname)
    const out = JSON.parse(JSON.stringify(route(url.pathname, url.searchParams)))
    if (web.hold) await web.hold(url.pathname)
    return failed || { ok: true, status: 200, json: out }
  }
  web.count = (kind) => web.gets.filter((p) => p.startsWith(`/api/${kind}/`)).length
  return web
}

async function open(web, target = BP1) {
  const timers = []
  const task = {
    spawn: (f) => void f(),
    delay: (_, f) => { const h = { f }; timers.push(h); return h },
    cancel: (h) => { const i = timers.indexOf(h); if (i >= 0) timers.splice(i, 1) },
    wait: async () => 0,
  }
  const host = { panels: {}, slots: [], signals: [], panelState: "visible", Disposing: signal() }
  const ctx = {
    options: { origin: ORIGIN },
    services: {
      Http: { FetchAsync: web.fetch },
      Sessions: { Routed: () => ({ id: "ses" }) },
      Layout: { OpenPanel() {}, PanelState: () => host.panelState, Narrow: () => false },
    },
    CreateSignal: () => { const s = signal(); host.signals.push(s); return s },
    CreateEditor: () => (host.editor = editor()),
    AddPanel: (p) => { host.panels[p.id] = p },
    AddSlot: (s) => host.slots.push(s),
    AddTitlebarItem() {}, AddCommand() {}, AddMentionProvider() {}, AddMenuItem() {},
    Disposing: host.Disposing,
  }
  loadInit(task)(ctx)
  await flush()
  const view = { Memo: (_k, _v, build) => build(), Handler: (f) => f }
  const all = (n, out = []) => { if (n) { out.push(n); n.children.forEach((c) => all(c, out)) } return out }
  host.chat = () => all(host.panels.chat.render(view))
  host.key = (key) => host.chat().find((n) => n.props.key === key)
  host.words = () => host.chat().map((n) => n.props.content || n.props.text || "").join("\n")
  host.press = async (key) => { await host.key(key).props.onPress(); await flush() }
  host.select = async (t) => {
    const row = all(host.slots[0].render(view)).find((n) => n.props.key === `row:${t.repo}/${t.id}/worker/task`)
    row.props.onPress()
    await flush()
  }
  host.tick = async () => { timers.shift().f(); await flush() }
  host.timers = timers
  const chatSignal = host.signals[1]
  host.version = () => chatSignal.Version()
  await host.select(target)
  web.gets.length = 0
  return host
}

test("a coordinator's question in the fleet shows its Reply card, and Reply answers it", async () => {
  const web = makeWeb()
  const host = await open(web)
  assert.ok(!host.key("ask-card"))

  web.tasks["BP-1"] = { status: "needs", ask: true, why: "Use SQLite or Postgres?" }
  await host.tick()
  assert.match(host.words(), /c1 asks about BP-1/)
  assert.match(host.words(), /Use SQLite or Postgres\?/)
  assert.equal(web.count("prompt"), 0, "a question isn't a prompt: none is read")

  host.editor.SetText("SQLite")
  await host.press("ask-card-reply")
  assert.equal(web.posts.length, 1)
  assert.equal(web.posts[0].path, "/api/act/alpha/BP-1/reply")
  assert.equal(web.posts[0].body.text, "SQLite")

  web.tasks["BP-1"] = { status: "working", why: null }
  await host.tick()
  assert.ok(!host.key("ask-card"))
  web.tasks["BP-1"] = { status: "stopped", ask: true, why: "Its pane is gone" }
  await host.tick()
  assert.ok(!host.key("ask-card"), "ignore a leftover question once the task is stopped")
})

test("new messages and prompts come to the open chat by themselves, keeping the draft and what's checked", async () => {
  const web = makeWeb()
  const host = await open(web)
  host.editor.SetText("half a thought")
  web.chats["BP-1"].push(said("a2", "second words"))
  await host.tick()
  assert.match(host.words(), /first words[\s\S]*second words/)
  assert.equal(web.count("prompt"), 0, "no prompt is read while it isn't at one")

  web.tasks["BP-1"] = { status: "needs", stop: { kind: "prompt", by: "worker" } }
  const options = [{ key: "1", label: "A" }, { key: "2", label: "B" }]
  web.prompt = { who: "worker", question: "Which?", options, id: "aa", asked: [], several: true, checked: [] }
  await host.tick()
  assert.match(host.words(), /Which\?/)
  await host.key("prompt-card-check-2-1").props.onChange()
  await host.tick()
  assert.equal(host.key("prompt-card-check-2-1").props.checked, true)
  assert.equal(host.editor.Text(), "half a thought")

  web.prompt = null
  web.tasks["BP-1"] = { status: "working" }
  await host.tick()
  assert.doesNotMatch(host.words(), /Which\?/)
  const reads = web.count("prompt")
  await host.tick()
  assert.equal(web.count("prompt"), reads, "gone: it isn't read any more")
})

test("a press on a card another prompt has replaced answers neither", async () => {
  const web = makeWeb()
  web.tasks["BP-1"] = { status: "needs", stop: { kind: "prompt" } }
  const card = (id, question) => ({ who: "worker", question, options: [{ key: "1", label: "Yes" }], id, asked: [] })
  web.prompt = card("aa", "Run ls?")
  const host = await open(web)
  const old = host.key("prompt-card-option-1-0")
  web.prompt = card("bb", "Run rm?")
  await host.tick()
  await old.props.onPress()
  assert.deepEqual(web.posts, [])
  assert.match(host.words(), /The prompt changed: nothing was pressed/)
  await host.press("prompt-card-option-1-0")
  assert.deepEqual(web.posts, [{ path: "/api/act/alpha/BP-1/answer", body: { key: "1", prompt: "bb" } }])
})

test("an unchanged chat isn't drawn again, a hidden one isn't read, and an idle one is read seldom", async () => {
  const web = makeWeb()
  const host = await open(web)
  const drawn = host.version()
  await host.tick()
  await host.tick()
  assert.equal(web.count("chat"), 2)
  assert.equal(host.version(), drawn)

  host.panelState = "listed"
  web.chats["BP-1"].push(said("a2", "while hidden"))
  await host.tick()
  assert.equal(web.count("chat"), 2)
  host.panelState = "visible"
  host.panels.chat.onFocus()
  await flush()
  assert.match(host.words(), /while hidden/)

  web.tasks["BP-1"] = { status: "ready" }
  await host.tick()
  web.gets.length = 0
  for (let i = 0; i < 6; i++) await host.tick()
  assert.equal(web.count("chat"), 1)

  web.tasks["BP-1"] = { status: "done" }
  web.chats["BP-1"].push(said("a3", "last words"))
  await host.tick()
  assert.match(host.words(), /last words/)
  web.gets.length = 0
  for (let i = 0; i < 12; i++) await host.tick()
  assert.equal(web.count("chat"), 0, "closed and read since: nothing more comes")
})

test("a slow read isn't doubled, and is dropped on a switch and at the end", async () => {
  const web = makeWeb()
  const host = await open(web)
  let g = gate()
  web.hold = (p) => (p === "/api/chat/alpha/BP-1" ? g.until : null)
  web.chats["BP-1"].push(said("a2", "late words"))
  await host.tick()
  await host.tick()
  await host.tick()
  assert.equal(web.count("chat"), 1)

  await host.select(BP2)
  g.open()
  await flush()
  assert.match(host.words(), /other chat/)
  assert.doesNotMatch(host.words(), /late words/)

  g = gate()
  web.hold = (p) => (p.startsWith("/api/chat/") ? g.until : null)
  web.chats["BP-2"].push(said("b2", "too late"))
  await host.tick()
  const drawn = host.version()
  host.Disposing.Fire("disable")
  g.open()
  await flush()
  assert.equal(host.version(), drawn)
  assert.equal(host.timers.length, 0)
})

test("earlier items asked for are shown, and stay as new ones come; another transcript starts anew", async () => {
  const web = makeWeb()
  web.chats["BP-1"] = range(0, 450)
  const host = await open(web)
  const rows = () => host.chat().map((n) => n.props.key).filter((k) => /^chat-item-m\d+-0$/.test(k))
  assert.equal(rows().length, 200)
  await host.press("chat-earlier")
  assert.equal(rows().length, 400)
  const before = rows()

  web.chats["BP-1"].push(...range(450, 453))
  await host.tick()
  assert.deepEqual(rows(), [...before, "chat-item-m450-0", "chat-item-m451-0", "chat-item-m452-0"])
  await host.press("chat-earlier")
  assert.equal(rows().length, 453)
  assert.ok(!host.key("chat-earlier"))

  await host.tick()
  assert.equal(rows().length, 453)

  web.transcript = "t2"
  web.chats["BP-1"] = [said("m900")]
  await host.tick()
  assert.deepEqual(rows(), ["chat-item-m900-0"])
})

test("at five pages Earlier gives way to web, including after a new message", async () => {
  const web = makeWeb()
  web.chats["BP-1"] = range(0, 1050)
  const host = await open(web)
  for (let page = 2; page <= 5; page++) await host.press("chat-earlier")
  assert.ok(host.key("chat-item-m50-0"))
  assert.ok(!host.key("chat-earlier"))
  assert.ok(host.key("chat-history-web"))
  web.chats["BP-1"].push(said("m1050"))
  await host.tick()
  assert.ok(!host.key("chat-item-m50-0"))
  assert.ok(host.key("chat-item-m1050-0"))
  assert.ok(host.key("chat-history-web"))
})

test("Earlier pressed while a quiet read is on its way keeps what Earlier brings", async () => {
  const web = makeWeb()
  web.chats["BP-1"] = range(0, 300)
  const host = await open(web)
  const g = gate()
  let held = true
  web.hold = (p) => (held && p.startsWith("/api/chat/") ? ((held = false), g.until) : null)
  await host.tick()
  assert.equal(web.count("chat"), 1)
  await host.press("chat-earlier")
  g.open()
  await flush()
  assert.ok(host.key("chat-item-m0-0") && host.key("chat-item-m299-0"))
})

test("a failed quiet read keeps the chat, says it may be old, and mends itself", async () => {
  const web = makeWeb()
  const host = await open(web)
  web.fail = (p) => (p.startsWith("/api/chat/") ? { ok: false, status: 0, error: "timed out" } : null)
  await host.tick()
  assert.match(host.words(), /first words/)
  assert.match(host.words(), /may be out of date/)
  const drawn = host.version()
  await host.tick()
  assert.equal(host.version(), drawn)
  web.fail = null
  await host.tick()
  assert.doesNotMatch(host.words(), /may be out of date/)
})

test("a sent message's bubble gives way to the chat's own item without a refresh", async () => {
  const web = makeWeb()
  const host = await open(web)
  host.editor.SetText("please rebase")
  await host.press("composer-send")
  assert.ok(host.chat().some((n) => /^send-1-0$/.test(n.props.key)))
  web.chats["BP-1"].push({ id: "u1", kind: "you", at: 2, text: "please rebase" })
  await host.tick()
  assert.ok(host.key("chat-item-u1-0"))
  assert.ok(!host.key("send-1-0"))
  assert.equal(web.posts.length, 1)
})

test("a lost send retried into a bare 403 keeps its ID, so it can't be typed twice", async () => {
  const web = makeWeb()
  const host = await open(web)
  const answers = [{ ok: false, status: 0, error: "timed out" }, { ok: false, status: 403, text: "" }, { ok: true, said: "sent", error: "" }]
  web.answer = () => answers.shift()
  host.editor.SetText("ship it")
  await host.press("composer-send")
  const retry = () => host.chat().find((n) => /^send-1-.*-retry$/.test(n.props.key)).props.onPress()
  await retry()
  await flush()
  await retry()
  await flush()
  assert.equal(web.posts.length, 3)
  assert.equal(new Set(web.posts.map((p) => p.body.send)).size, 1)
})
