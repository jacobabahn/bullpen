"use strict"
const test = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")
const ts = require("typescript")

const GUI = path.resolve(__dirname, "../gui")

function makeUi() {
  return new Proxy(
    {},
    {
      get(_, prop) {
        if (prop === "hex") return (c) => c
        return (...args) => ({ kind: String(prop), args })
      },
    },
  )
}

function createLoader(ui, task) {
  const cache = new Map()
  function loadModule(file) {
    const full = path.resolve(file)
    if (cache.has(full)) return cache.get(full).exports
    const source = fs.readFileSync(full, "utf8")
    const out = ts.transpileModule(source, {
      compilerOptions: { target: ts.ScriptTarget.ES2021, module: ts.ModuleKind.CommonJS, esModuleInterop: true },
    }).outputText
    const mod = { exports: {} }
    cache.set(full, mod)
    const req = (spec) => {
      if (spec === "@opencode/ui") return { __esModule: true, default: ui }
      if (spec === "@opencode/plugin") return { __esModule: true, default: { defineWindow: (f) => f } }
      if (spec.startsWith(".")) {
        const base = path.resolve(path.dirname(full), spec)
        for (const cand of [base, `${base}.ts`, `${base}.js`, `${base}.cjs`]) {
          if (fs.existsSync(cand) && fs.statSync(cand).isFile()) return loadModule(cand)
        }
      }
      throw new Error(`Unexpected require ${spec}`)
    }
    new Function("require", "exports", "module", "task", out)(req, mod.exports, mod, task)
    return mod.exports
  }
  return { load: (name) => loadModule(path.join(GUI, name)) }
}

function strings(value, out = []) {
  if (typeof value === "string") out.push(value)
  else if (Array.isArray(value)) for (const v of value) strings(v, out)
  else if (value && typeof value === "object") for (const v of Object.values(value)) strings(v, out)
  return out
}

function makeView() {
  return { dark: false, reducedMotion: false, Memo: (_, __, build) => build(), Handler: (fn) => fn }
}

function makeHost(options = {}) {
  const ui = makeUi()
  const spawned = []
  const delays = []
  const cancelled = []
  const task = options.task || {
    spawn: (fn) => {
      spawned.push(fn())
      return { cancel() {} }
    },
    delay: (sec, fn) => {
      const handle = { sec, fn, cancel() {} }
      delays.push(handle)
      return handle
    },
    cancel: (handle) => cancelled.push(handle),
  }
  const calls = {
    slots: [],
    panels: [],
    titlebars: [],
    commands: [],
    openedPanels: [],
    external: [],
    browser: [],
    notified: [],
    disposers: [],
    fetch: [],
  }
  let routed = options.routed ?? null
  let browserAvailable = options.browserAvailable ?? true
  let browserResult = options.browserResult
  let http =
    options.http ||
    ({
      FetchAsync: async () => ({ ok: true, status: 200, json: { repos: [] } }),
    })
  const services = {
    Http: {
      FetchAsync: async (request) => {
        calls.fetch.push(request)
        return http.FetchAsync(request)
      },
    },
    System: { OpenExternal: (url) => calls.external.push(url) },
    Browser: {
      Available: () => browserAvailable,
      OpenAsync: async (spec) => {
        calls.browser.push(spec)
        return browserResult !== undefined ? browserResult : { id: "tab" }
      },
    },
    Sessions: { Routed: () => routed },
    Layout: { OpenPanel: (id) => calls.openedPanels.push(id) },
    Notifications: { Notify: (spec) => calls.notified.push(spec) },
    ...(options.services || {}),
  }
  let version = 0
  const signal = { Fire() { version += 1 }, Version: () => version }
  const ctx = {
    options: options.options || {},
    services,
    CreateSignal: () => signal,
    AddSlot: (spec) => calls.slots.push(spec),
    AddPanel: (spec) => calls.panels.push(spec),
    AddTitlebarItem: (spec) => calls.titlebars.push(spec),
    AddCommand: (spec) => calls.commands.push(spec),
    Disposing: { Connect: (fn) => calls.disposers.push(fn) },
  }
  const loader = createLoader(ui, task)
  const mod = loader.load("shell.ts")
  const bridge = mod.installShell(ctx)
  async function settle() {
    for (let i = 0; i < spawned.length; i++) await spawned[i]
    await Promise.resolve()
  }
  async function flush() {
    await new Promise((resolve) => setImmediate(resolve))
    await Promise.resolve()
  }
  return {
    ui,
    task,
    mod,
    bridge,
    ctx,
    calls,
    spawned,
    delays,
    cancelled,
    settle,
    flush,
    setRouted: (value) => {
      routed = value
    },
    setBrowserAvailable: (value) => {
      browserAvailable = value
    },
    setBrowserResult: (value) => {
      browserResult = value
    },
    setHttp: (value) => {
      http = value
    },
    view: makeView(),
  }
}

function taskEntry(id, { title, status, group, worktree, coordinator, confirm, text } = {}) {
  return {
    group,
    task: { id, title: title ?? id, status, ...(coordinator ? { coordinator } : {}), ...(worktree ? { worktree } : {}), ...(text ? { text } : {}) },
    ...(confirm ? { confirm } : {}),
  }
}

function fixture() {
  return {
    repos: [
      {
        name: "alpha",
        root: "/srv/alpha",
        dir: "/state/alpha",
        coordinators: [{ id: "c1", word: "blocked", group: "needs", text: "Which branch?", state: "blocked" }],
        tasks: [
          taskEntry("BP-1", {
            title: "Alpha one",
            status: "ready",
            group: "needs",
            worktree: "/work/BP-1",
            coordinator: "c1",
            confirm: { accept: { ask: "Accept and merge?", risky: true }, drop: { ask: "Drop it?", risky: true }, force: null },
          }),
          taskEntry("BP-2", { title: "Alpha working", status: "working", group: "active", worktree: "/work/BP-2", coordinator: "c1" }),
          taskEntry("BP-3", { title: "Alpha done", status: "done", group: "done", coordinator: "c1" }),
        ],
      },
      {
        name: "beta",
        root: "/srv/beta",
        dir: "/state/beta",
        coordinators: [],
        tasks: [
          taskEntry("BP-1", { title: "Beta one", status: "stopped", group: "needs" }),
          taskEntry("BP-4", { title: "Beta queued", status: "todo", group: "active" }),
        ],
      },
    ],
  }
}

test("missing origin shows an unavailable state and makes no request", async () => {
  const host = makeHost({ options: {} })
  await host.settle()
  await host.bridge.refresh()
  assert.equal(host.calls.fetch.length, 0)
  assert.deepEqual(host.bridge.items(), [])
  assert.equal(host.bridge.current(), undefined)
  host.bridge.openWeb()
  assert.deepEqual(host.calls.external, [])
  const slot = host.calls.slots[0]
  assert.equal(slot.at, "sidebar.section")
  const tree = slot.render(host.view)
  assert.ok(strings(tree).some((s) => /origin/i.test(s)))
})

test("invalid origin is rejected before any request", async () => {
  const host = makeHost({ options: { origin: "https://box.tail.ts.net@evil.example" } })
  await host.settle()
  await host.bridge.refresh()
  assert.equal(host.calls.fetch.length, 0)
  const tree = host.calls.slots[0].render(host.view)
  assert.ok(strings(tree).some((s) => /origin/i.test(s)))
})

test("refresh groups fleet data, preserves roots/worktrees/confirm and duplicate task numbers", async () => {
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net:8444/" },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: fixture() }) },
  })
  let fleetEvents = 0
  host.bridge.onFleet(() => {
    fleetEvents += 1
  })
  await host.settle()
  assert.equal(host.calls.fetch.length, 1)
  assert.equal(host.calls.fetch[0].url, "https://box.tail1234.ts.net:8444/api/fleet")
  assert.equal(host.calls.fetch[0].timeout, 8)
  assert.equal(fleetEvents, 1)

  const items = host.bridge.items()
  const alphaOne = items.find((i) => i.repo === "alpha" && i.id === "BP-1")
  const betaOne = items.find((i) => i.repo === "beta" && i.id === "BP-1")
  assert.ok(alphaOne && betaOne)
  assert.notEqual(alphaOne, betaOne)
  assert.equal(alphaOne.kind, "task")
  assert.equal(alphaOne.root, "/srv/alpha")
  assert.equal(alphaOne.worktree, "/work/BP-1")
  assert.equal(alphaOne.coordinator, "c1")
  assert.equal(alphaOne.group, "needs")
  assert.deepEqual(alphaOne.confirm, {
    accept: { ask: "Accept and merge?", risky: true },
    drop: { ask: "Drop it?", risky: true },
    force: null,
  })
  assert.equal(betaOne.root, "/srv/beta")
  assert.equal(betaOne.worktree, undefined)
  assert.equal(betaOne.status, "stopped")
  const c1 = items.find((i) => i.kind === "coordinator" && i.id === "c1")
  assert.ok(c1)
  assert.equal(c1.group, "needs")
  assert.equal(c1.root, "/srv/alpha")
  assert.equal(c1.title, "Which branch?")

  const title = host.calls.titlebars[0].show()
  assert.ok(title)
  assert.equal(title.label, "3")
  assert.match(title.title, /3/)
  const mission = host.calls.panels.find((p) => p.id === "mission")
  assert.ok(mission)
  assert.ok(strings(mission.render(host.view)).some((s) => s.includes("Alpha one")))
})

test("selection routes to web without a session, chat with a routed session, and keeps repos/roles distinct", async () => {
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net:8444" },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: fixture() }) },
  })
  await host.settle()
  const items = host.bridge.items()
  const alphaOne = items.find((i) => i.repo === "alpha" && i.id === "BP-1")
  const betaOne = items.find((i) => i.repo === "beta" && i.id === "BP-1")
  const seen = []
  host.bridge.onSelection((t) => seen.push(t))

  host.bridge.select(alphaOne)
  assert.deepEqual(host.bridge.current(), { repo: "alpha", id: "BP-1", who: "worker" })
  assert.equal(seen.length, 1)
  assert.deepEqual(seen[0], { repo: "alpha", id: "BP-1", who: "worker" })
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net:8444/#alpha/BP-1")
  assert.deepEqual(host.calls.openedPanels, [])

  host.bridge.select(betaOne)
  assert.deepEqual(host.bridge.current(), { repo: "beta", id: "BP-1", who: "worker" })
  assert.equal(seen.length, 2)
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net:8444/#beta/BP-1")

  host.bridge.select({ repo: "alpha", id: "BP-1", who: "reviewer" })
  assert.deepEqual(host.bridge.current(), { repo: "alpha", id: "BP-1", who: "reviewer" })
  assert.equal(seen.length, 3)
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net:8444/#alpha/BP-1/reviewer")

  host.setRouted({ id: "ses_1" })
  host.bridge.select({ repo: "alpha", id: "BP-2", who: "worker" })
  assert.deepEqual(host.calls.openedPanels, ["chat"])
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net:8444/#alpha/BP-1/reviewer")

  host.bridge.openWeb()
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net:8444/#mission")
  host.bridge.openWeb({ repo: "two words", id: "BP/9?x", who: "worker" })
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net:8444/#two%20words/BP%2F9%3Fx")
})

test("in-app browser is opt-in and falls back to external when unavailable, null, failing or session-less", async () => {
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net", inApp: true },
    routed: { id: "ses_9" },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: { repos: [] } }) },
  })
  await host.settle()
  host.bridge.openWeb()
  await host.flush()
  assert.equal(host.calls.browser.length, 1)
  assert.deepEqual(host.calls.browser[0], { sessionId: "ses_9", url: "https://box.tail1234.ts.net/#mission" })
  assert.deepEqual(host.calls.external, [])

  host.setBrowserResult(null)
  host.bridge.openWeb({ repo: "alpha", id: "BP-1", who: "worker" })
  await host.flush()
  assert.equal(host.calls.browser.length, 2)
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net/#alpha/BP-1")

  host.setBrowserAvailable(false)
  host.bridge.openWeb({ repo: "alpha", id: "BP-1", who: "worker" })
  await host.flush()
  assert.equal(host.calls.browser.length, 2)
  assert.equal(host.calls.external.length, 2)

  host.setBrowserAvailable(true)
  host.setBrowserResult({ id: "ok" })
  host.setRouted(null)
  host.bridge.openWeb({ repo: "alpha", id: "BP-1", who: "worker" })
  await host.flush()
  assert.equal(host.calls.browser.length, 2)
  assert.equal(host.calls.external.length, 3)

  host.setRouted({ id: "ses_9" })
  host.services = host.ctx.services
  host.ctx.services.Browser.OpenAsync = async () => {
    throw new Error("engine failed")
  }
  host.bridge.openWeb()
  await host.flush()
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net/#mission")
})

test("external is the default even when inApp is not set and a session is routed", async () => {
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net" },
    routed: { id: "ses_9" },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: { repos: [] } }) },
  })
  await host.settle()
  host.bridge.openWeb()
  await host.flush()
  assert.equal(host.calls.browser.length, 0)
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net/#mission")
})

test("refresh is single-flight, applies only current responses and does not reject on failures", async () => {
  let resolver
  let fetchCount = 0
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net" },
    http: {
      FetchAsync: () => {
        fetchCount += 1
        return new Promise((resolve) => {
          resolver = resolve
        })
      },
    },
  })
  const initial = host.spawned[0]
  const again = host.bridge.refresh()
  assert.equal(again, initial)
  assert.equal(fetchCount, 1)
  resolver({ ok: true, status: 200, json: fixture() })
  await initial
  assert.equal(host.bridge.items().length, 6)

  assert.deepEqual(host.delays.map((d) => d.sec), [5])
  host.setHttp({ FetchAsync: async () => ({ ok: false, status: 500, json: { error: "boom" } }) })
  await host.bridge.refresh()
  assert.equal(fetchCount, 1)
  assert.equal(host.calls.fetch.length, 2)
  assert.deepEqual(host.bridge.items(), [])
  const text = strings(host.calls.slots[0].render(host.view))
  assert.ok(text.some((s) => /boom|500/.test(s)))

  host.setHttp({ FetchAsync: async () => ({ ok: true, status: 200, json: { repos: [] } }) })
  await host.bridge.refresh()
  assert.deepEqual(host.bridge.items(), [])
  assert.equal(host.calls.fetch.length, 3)
})

test("stale responses and refreshes after disposal are ignored", async () => {
  let resolver
  let events = 0
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net" },
    http: {
      FetchAsync: () =>
        new Promise((resolve) => {
          resolver = resolve
        }),
    },
  })
  host.bridge.onFleet(() => {
    events += 1
  })
  const pending = host.spawned[0]
  host.calls.disposers.forEach((fn) => fn())
  resolver({ ok: true, status: 200, json: fixture() })
  await pending
  assert.deepEqual(host.bridge.items(), [])
  assert.equal(events, 0)
  const before = host.calls.fetch.length
  await host.bridge.refresh()
  assert.equal(host.calls.fetch.length, before)
  host.bridge.select({ repo: "alpha", id: "BP-1", who: "worker" })
  assert.equal(host.bridge.current(), undefined)
  host.bridge.openWeb()
  assert.deepEqual(host.calls.external, [])
})

test("polling backoff is bounded after failures and resets on success", async () => {
  const responses = [
    { ok: false, status: 500, json: { error: "no" } },
    { ok: false, status: 0, error: "offline" },
    { ok: false, status: 500, json: { error: "no" } },
    { ok: false, status: 500, json: { error: "no" } },
    { ok: false, status: 500, json: { error: "no" } },
    { ok: false, status: 500, json: { error: "no" } },
    { ok: true, status: 200, json: { repos: [] } },
  ]
  let i = 0
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net" },
    http: {
      FetchAsync: async () => responses[Math.min(i++, responses.length - 1)],
    },
  })
  await host.settle()
  assert.deepEqual(host.delays.map((d) => d.sec), [5])
  for (const expected of [10, 20, 40, 60, 60, 5]) {
    host.delays.at(-1).fn()
    await host.flush()
    assert.equal(host.delays.at(-1).sec, expected)
  }
})

test("notifications are opt-in, deduplicated and selecting a notification navigates", async () => {
  let payload = fixture()
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net", notifications: true },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: payload }) },
  })
  await host.settle()
  assert.equal(host.calls.notified.length, 3)
  const ids = host.calls.notified.map((n) => n.id)
  assert.equal(new Set(ids).size, 3)
  const first = host.calls.notified[0]
  assert.match(first.title, /BP-1|c1/)
  assert.ok(first.body)
  await host.bridge.refresh()
  assert.equal(host.calls.notified.length, 3)

  payload = fixture()
  payload.repos[1].tasks.push(taskEntry("BP-5", { title: "Beta five", status: "ready", group: "needs" }))
  await host.bridge.refresh()
  assert.equal(host.calls.notified.length, 4)
  const added = host.calls.notified.at(-1)
  assert.match(added.id, /beta.*BP-5/)

  added.onClick()
  assert.deepEqual(host.bridge.current(), { repo: "beta", id: "BP-5", who: "worker" })
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net/#beta/BP-5")

  const quiet = makeHost({
    options: { origin: "https://box.tail1234.ts.net" },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: fixture() }) },
  })
  await quiet.settle()
  assert.equal(quiet.calls.notified.length, 0)
})

test("commands cover Mission, native inbox, next needing you and refresh; titlebar follows needs", async () => {
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net" },
    http: { FetchAsync: async () => ({ ok: true, status: 200, json: fixture() }) },
  })
  await host.settle()
  const command = (id) => host.calls.commands.find((c) => c.id === id)
  assert.ok(command("mission"))
  assert.ok(command("inbox"))
  assert.ok(command("next"))
  assert.ok(command("refresh"))

  command("mission").run()
  assert.equal(host.calls.external.at(-1), "https://box.tail1234.ts.net/#mission")
  command("inbox").run()
  assert.deepEqual(host.calls.openedPanels, ["mission"])

  const title = host.calls.titlebars[0]
  assert.equal(title.show().label, "3")
  title.run()
  assert.deepEqual(host.bridge.current(), { repo: "beta", id: "BP-1", who: "worker" })
  command("next").run()
  assert.deepEqual(host.bridge.current(), { repo: "alpha", id: "BP-1", who: "worker" })
  command("next").run()
  assert.deepEqual(host.bridge.current(), { repo: "alpha", id: "c1", who: "worker" })
  command("next").run()
  assert.deepEqual(host.bridge.current(), { repo: "beta", id: "BP-1", who: "worker" })

  const before = host.calls.fetch.length
  command("refresh").run()
  await host.flush()
  assert.equal(host.calls.fetch.length, before + 1)
})

test("bridge get/post/path delegate to the restricted transport without retrying writes", async () => {
  const requests = []
  let failPost = false
  const host = makeHost({
    options: { origin: "https://box.tail1234.ts.net:8444" },
    http: {
      FetchAsync: async (request) => {
        requests.push(request)
        if (request.method === "POST") {
          if (failPost) return { ok: false, status: 0, error: "offline" }
          return { ok: true, status: 200, json: { ok: false, error: "not done" } }
        }
        return { ok: true, status: 200, json: { ok: true } }
      },
    },
  })
  await host.settle()
  requests.length = 0
  const value = await host.bridge.get("/api/chat/two%20words/BP-1?who=worker")
  assert.deepEqual(value, { ok: true })
  assert.equal(requests[0].url, "https://box.tail1234.ts.net:8444/api/chat/two%20words/BP-1?who=worker")

  const result = await host.bridge.post("/api/act/two%20words/BP-1/tell", { text: "hi" })
  assert.deepEqual(result, { ok: false, error: "not done" })
  const post = requests[1]
  assert.equal(post.method, "POST")
  assert.equal(post.url, "https://box.tail1234.ts.net:8444/api/act/two%20words/BP-1/tell")
  assert.equal(post.headers.Origin, "https://box.tail1234.ts.net:8444")
  assert.equal(post.headers["X-Bullpen"], "1")
  assert.equal(post.headers["Content-Type"], "application/json")
  assert.deepEqual(post.json, { text: "hi" })
  assert.equal(host.bridge.path("chat", { repo: "a b", id: "BP/1", who: "reviewer" }), "/api/chat/a%20b/BP%2F1")

  failPost = true
  const count = requests.length
  await assert.rejects(() => host.bridge.post("/api/act/a/BP-1/accept", {}))
  assert.equal(requests.length, count + 1)
  await assert.rejects(() => host.bridge.get("https://evil.example/api/fleet"))
  await assert.rejects(() => host.bridge.get("/api/../../etc/passwd"))
})
