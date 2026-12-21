const { test, after } = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const os = require("node:os")
const path = require("node:path")

const guiDir = path.resolve(__dirname, "..", "gui")
const repoRoot = path.resolve(__dirname, "..", "..")

function loadTypescript() {
  try {
    return require("typescript")
  } catch {}
  for (const base of [path.join(repoRoot, "opencode-desktop"), repoRoot]) {
    try {
      return require(require.resolve("typescript", { paths: [base] }))
    } catch {}
  }
  throw new Error("m3-tools tests need the typescript package (opencode-desktop devDependency)")
}

const ts = loadTypescript()
const sourceFiles = fs
  .readdirSync(guiDir)
  .filter((name) => /^tools(?:-[A-Za-z0-9_-]+)?\.ts$/.test(name))
  .sort()

assert.ok(sourceFiles.includes("tools.ts"), "gui/tools.ts must exist")
const stage = fs.mkdtempSync(path.join(os.tmpdir(), "m3-tools-test-"))
after(() => {
  fs.rmSync(stage, { recursive: true, force: true })
})

for (const name of sourceFiles) {
  const source = fs.readFileSync(path.join(guiDir, name), "utf8")
  const output = ts.transpileModule(source, {
    compilerOptions: {
      target: ts.ScriptTarget.ES2021,
      module: ts.ModuleKind.CommonJS,
      esModuleInterop: false,
      sourceMap: false,
    },
  }).outputText
  fs.writeFileSync(path.join(stage, name.replace(/\.ts$/, ".js")), output)
}

const { installTools } = require(path.join(stage, "tools.js"))
assert.equal(typeof installTools, "function")

function task(repo, id, extra = {}) {
  return {
    repo,
    id,
    who: "worker",
    kind: "task",
    root: `/repos/${repo}`,
    title: `Task ${id}`,
    group: "active",
    status: "working",
    ...extra,
  }
}

function coordinator(repo, id, extra = {}) {
  return {
    repo,
    id,
    who: "worker",
    kind: "coordinator",
    root: `/repos/${repo}`,
    title: `Coordinator ${id}`,
    group: "needs",
    status: "blocked",
    ...extra,
  }
}

function makeHost(opts = {}) {
  const state = {
    items: opts.items ? opts.items.slice() : [],
    servers: opts.servers ? opts.servers.slice() : [],
    itemsError: false,
  }
  const calls = {
    mentions: [],
    menuItems: [],
    commands: [],
    dialogs: [],
    toasts: [],
    posts: [],
    openDrafts: [],
    consoleWarn: [],
    currentCalls: 0,
  }
  const handlers = { fleet: [], selection: [] }
  const actions = { select: null, prompt: null, confirm: null }
  const failures = { openDraft: null, serversList: null }
  const pluginOptions = opts.pluginOptions || { origin: "https://box.tail1234.ts.net:8444" }

  const bridge = {
    items() {
      if (state.itemsError) throw new Error("fleet unavailable")
      return state.items.slice()
    },
    current() {
      calls.currentCalls++
      return undefined
    },
    select() {
      throw new Error("bridge.select must not be called by tools")
    },
    onSelection(fn) {
      handlers.selection.push(fn)
    },
    onFleet(fn) {
      handlers.fleet.push(fn)
    },
    async refresh() {},
    async get() {
      throw new Error("bridge.get must not be called by tools")
    },
    async post(postPath, body) {
      calls.posts.push({ path: postPath, body })
      if (opts.post) return opts.post(postPath, body)
      return { ok: true, said: "typed to coordinator" }
    },
    path(kind, target) {
      return `/api/${kind}/${encodeURIComponent(target.repo)}/${encodeURIComponent(target.id)}`
    },
    openWeb() {
      throw new Error("bridge.openWeb must not be called by tools")
    },
  }

  const services = {}
  if (opts.dialog !== false) {
    services.Dialog = {
      async SelectAsync(spec) {
        calls.dialogs.push({ method: "select", spec })
        return actions.select ? actions.select(spec) : null
      },
      async PromptAsync(spec) {
        calls.dialogs.push({ method: "prompt", spec })
        return actions.prompt ? actions.prompt(spec) : null
      },
      async ConfirmAsync(spec) {
        calls.dialogs.push({ method: "confirm", spec })
        return actions.confirm ? actions.confirm(spec) : false
      },
    }
  }
  if (opts.toast !== false) {
    services.Toast = {
      Info(title, description) {
        calls.toasts.push({ kind: "info", title, description })
      },
      Success(title, description) {
        calls.toasts.push({ kind: "success", title, description })
      },
      Error(title, description) {
        calls.toasts.push({ kind: "error", title, description })
      },
    }
  }
  services.Console = {
    Warn(message) {
      calls.consoleWarn.push(message)
    },
  }
  if (opts.layout !== false) {
    services.Layout = {
      OpenDraft(spec) {
        calls.openDrafts.push(spec)
        if (failures.openDraft) failures.openDraft(spec)
      },
    }
  }
  if (opts.serversService !== false) {
    services.Servers = {
      List() {
        if (failures.serversList) failures.serversList()
        if (state.serversError) throw new Error("servers unavailable")
        return state.servers.slice()
      },
    }
  }
  if (opts.sessionsTrap !== false) {
    services.Sessions = new Proxy(
      {},
      {
        get() {
          throw new Error("Sessions must not be read to map a folder")
        },
      },
    )
    services.Composer = new Proxy(
      {},
      {
        get() {
          throw new Error("Composer must not be read to map a folder")
        },
      },
    )
  }

  const ctx = {
    id: "bullpen-desktop",
    half: "window",
    contract: "1.22",
    options: pluginOptions,
    services,
    AddMentionProvider(spec) {
      calls.mentions.push(spec)
    },
    AddMenuItem(spec) {
      calls.menuItems.push(spec)
    },
    AddCommand(spec) {
      calls.commands.push(spec)
    },
  }

  installTools(ctx, bridge)

  return {
    ctx,
    bridge,
    calls,
    actions,
    failures,
    state,
    handlers,
    setItems(next) {
      if (next === "throw") {
        state.itemsError = true
        return
      }
      state.itemsError = false
      state.items = Array.isArray(next) ? next.slice() : []
    },
    setServers(next) {
      state.servers = Array.isArray(next) ? next.slice() : []
    },
    emitFleet() {
      for (const fn of handlers.fleet) fn()
    },
    emitSelection(target) {
      for (const fn of handlers.selection) fn(target)
    },
    mentionProvider() {
      assert.equal(calls.mentions.length, 1)
      return calls.mentions[0]
    },
    menuItem() {
      assert.equal(calls.menuItems.length, 1)
      return calls.menuItems[0]
    },
    command() {
      assert.equal(calls.commands.length, 1)
      return calls.commands[0]
    },
    assertNoRawUrls() {
      for (const toast of calls.toasts) {
        const shown = `${toast.title || ""} ${toast.description || ""}`
        assert.ok(!/https?:\/\//i.test(shown), `raw URL shown in toast: ${shown}`)
      }
    },
  }
}

const UNSAFE_DISPLAY = /[\u0000-\u001f\u007f-\u009f\u2028\u2029\u202a-\u202e\u2066-\u2069]/

test("mentions are synchronous, cached, refreshed on fleet and selection, and bounded/safe", () => {
  const items = [
    task("alpha", "BP-2", { title: "Fix login" }),
    task("beta", "BP-2", { title: "Check API", status: "ready", group: "needs" }),
    task("alpha", "BP-2", { title: "Duplicate alpha row" }),
    task("alpha", "BP-3", { title: "Closed secret", group: "done", status: "done" }),
    coordinator("alpha", "c1", { title: "Alpha coordinator", status: "working" }),
    task("bad\nrepo\u0007", "BP-9", {
      title: `Line1\nLine2 \u202e https://evil.test/x ${"x".repeat(400)}`,
      status: "work\u0000ing",
    }),
  ]
  for (let i = 10; i < 35; i++) {
    items.push(task("many", `T-${i}`, { title: `Many task ${i}` }))
  }

  const host = makeHost({ items })
  const provider = host.mentionProvider()
  assert.equal(provider.prefix, "bp:")
  assert.equal(provider.label, "Bullpen")
  assert.equal(host.handlers.fleet.length, 1)
  assert.equal(host.handlers.selection.length, 1)

  const matches = provider.query("bp:BP-2", {})
  assert.ok(Array.isArray(matches), "mention query must be synchronous")
  assert.deepEqual(
    matches.map((m) => m.label).sort(),
    ["alpha · BP-2", "beta · BP-2"],
  )
  assert.deepEqual(matches.map((m) => m.text).sort(), ["Bullpen task alpha/BP-2", "Bullpen task beta/BP-2"])
  assert.equal(provider.query("closed").length, 0)
  assert.equal(provider.query("bp:c1")[0].text, "Bullpen coordinator alpha/c1")
  assert.equal(provider.query("").length, 12)
  assert.equal(provider.query("many").length, 12)

  for (const item of provider.query("bp:")) {
    assert.ok(!UNSAFE_DISPLAY.test(item.label), "label has unsafe characters")
    assert.ok(!UNSAFE_DISPLAY.test(item.description || ""), "description has unsafe characters")
    assert.ok(!UNSAFE_DISPLAY.test(item.text || ""), "text has unsafe characters")
    assert.ok(Array.from(item.label).length <= 100)
    assert.ok(Array.from(item.description || "").length <= 140)
    assert.ok(Array.from(item.text || "").length <= 140)
    assert.ok(!/https?:\/\//i.test(item.label + (item.description || "") + (item.text || "")))
  }
  const bad = provider.query("BP-9")
  assert.equal(bad.length, 1)
  assert.equal(bad[0].label, "bad repo · BP-9")

  host.setItems([task("gamma", "BP-7", { title: "Fresh item" })])
  host.emitFleet()
  assert.equal(provider.query("BP-7").length, 1)
  assert.equal(provider.query("BP-2").length, 0)

  host.setItems("throw")
  host.emitSelection(undefined)
  assert.equal(provider.query("").length, 0)

  host.setItems([task("delta", "BP-8", { title: "After error" })])
  host.emitFleet()
  assert.equal(provider.query("BP-8").length, 1)
})

test("Draft Bullpen task menu selects repo/coordinator, edits preview and confirms a request message", async () => {
  const host = makeHost({
    items: [
      coordinator("shop two", "c1", { title: "First" }),
      coordinator("shop two", "c2", { title: "Second" }),
      coordinator("other", "c3", { title: "Other" }),
    ],
    pluginOptions: { origin: "https://keep.example.ts.net:8444" },
  })
  assert.equal(host.calls.posts.length, 0)
  assert.equal(host.calls.dialogs.length, 0)
  assert.equal(host.calls.openDrafts.length, 0)

  const menu = host.menuItem()
  assert.equal(menu.menu, "session.message")
  assert.equal(menu.title, "Draft Bullpen task")
  const context = {
    sessionId: "ses_1",
    messageId: "msg_1",
    role: "user",
    text: "Fix login\nredirect  with   spacing",
  }
  assert.equal(menu.when("msg_1", context), true)
  assert.equal(menu.enabled("msg_1", context), true)
  assert.equal(menu.when("msg_1", { ...context, text: " \n\t " }), false)
  assert.equal(menu.enabled("msg_1", { ...context, text: " \n\t " }), false)
  assert.equal(menu.when("msg_1", undefined), false)

  let promptSpec
  let confirmSpec
  host.actions.select = (spec) => {
    if (spec.title === "Draft Bullpen task") {
      assert.equal(spec.options.length, 2)
      const option = spec.options.find((o) => o.label === "shop two")
      assert.ok(option)
      return option.value
    }
    if (spec.title === "Choose coordinator") {
      assert.ok(spec.options.some((o) => o.label === "shop two/c2"))
      return spec.options.find((o) => o.label === "shop two/c2").value
    }
    throw new Error(`unexpected select dialog: ${spec.title}`)
  }
  host.actions.prompt = (spec) => {
    promptSpec = spec
    assert.match(spec.initial, /shop two/)
    assert.match(spec.initial, /Fix login redirect with spacing/)
    assert.ok(!/https?:\/\//i.test(spec.body))
    return "  Please add the login redirect task.  "
  }
  host.actions.confirm = (spec) => {
    confirmSpec = spec
    return true
  }

  await menu.run("msg_1", context)

  assert.deepEqual(
    host.calls.dialogs.map((d) => d.method),
    ["select", "select", "prompt", "confirm"],
  )
  assert.ok(promptSpec)
  assert.match(promptSpec.body, /request/i)
  assert.match(promptSpec.body, /does not create/i)
  assert.match(promptSpec.body, /message/i)
  assert.ok(confirmSpec)
  assert.match(confirmSpec.body, /request message/i)
  assert.match(confirmSpec.body, /does not create/i)
  assert.match(confirmSpec.body, /no shell/i)
  assert.match(confirmSpec.body, /shop two/)
  assert.match(confirmSpec.body, /c2/)
  assert.match(confirmSpec.body, /Please add the login redirect task/)
  assert.ok(!/https?:\/\//i.test(confirmSpec.body))

  assert.equal(host.calls.posts.length, 1)
  assert.equal(host.calls.posts.length, 1)
  assert.equal(host.calls.posts[0].path, "/api/act/shop%20two/c2/tell")
  assert.deepEqual(Object.keys(host.calls.posts[0].body).sort(), ["send", "text"])
  assert.equal(host.calls.posts[0].body.text, "Please add the login redirect task.")
  assert.match(host.calls.posts[0].body.send, /^[A-Za-z0-9-]{8,64}$/)
  assert.equal(host.calls.currentCalls, 0)
  assert.equal(host.ctx.options.origin, "https://keep.example.ts.net:8444")
  assert.equal(host.calls.toasts.filter((t) => t.kind === "success").length, 1)
  assert.equal(host.calls.toasts.filter((t) => t.kind === "error").length, 0)
  host.assertNoRawUrls()
})

test("Draft Bullpen task skips selectors for a single repo/coordinator", async () => {
  const host = makeHost({
    items: [coordinator("only", "c1")],
  })
  host.actions.prompt = () => "Create it"
  host.actions.confirm = () => true
  const menu = host.menuItem()
  await menu.run("msg_1", { sessionId: "s", messageId: "m", role: "user", text: "Do the thing" })
  await menu.run("msg_2", { sessionId: "s", messageId: "m2", role: "user", text: "Do the other thing" })
  assert.deepEqual(
    host.calls.dialogs.map((d) => d.method),
    ["prompt", "confirm", "prompt", "confirm"],
  )
  assert.equal(host.calls.posts.length, 2)
  for (const post of host.calls.posts) assert.equal(post.path, "/api/act/only/c1/tell")
  assert.notEqual(host.calls.posts[0].body.send, host.calls.posts[1].body.send, "each confirmation has its own send ID")
  assert.equal(host.calls.posts[0].path, "/api/act/only/c1/tell")
  assert.equal(host.calls.posts[0].body.text, "Create it")
  assert.match(host.calls.posts[0].body.send, /^[A-Za-z0-9-]{8,64}$/)
})

test("Draft Bullpen task handles cancellations, stale state and failures without retrying", async (t) => {
  await t.test("cancelled selections and dialogs never post", async () => {
    const host = makeHost({ items: [coordinator("a", "c1"), coordinator("b", "c2")] })
    host.actions.select = () => null
    await host.menuItem().run("m", { text: "hello" })
    assert.equal(host.calls.posts.length, 0)
    assert.equal(host.calls.dialogs.length, 1)

    const host2 = makeHost({ items: [coordinator("a", "c1")] })
    host2.actions.prompt = () => null
    await host2.menuItem().run("m", { text: "hello" })
    assert.equal(host2.calls.posts.length, 0)
    assert.deepEqual(host2.calls.dialogs.map((d) => d.method), ["prompt"])

    const host3 = makeHost({ items: [coordinator("a", "c1")] })
    host3.actions.prompt = () => "draft"
    host3.actions.confirm = () => false
    await host3.menuItem().run("m", { text: "hello" })
    assert.equal(host3.calls.posts.length, 0)
    assert.deepEqual(host3.calls.dialogs.map((d) => d.method), ["prompt", "confirm"])
  })

  await t.test("stale coordinator before confirmation stops the flow", async () => {
    const host = makeHost({ items: [coordinator("a", "c1")] })
    host.actions.prompt = () => {
      host.setItems([])
      return "draft"
    }
    host.actions.confirm = () => {
      throw new Error("confirm should not be reached")
    }
    await host.menuItem().run("m", { text: "hello" })
    assert.equal(host.calls.posts.length, 0)
    assert.deepEqual(host.calls.dialogs.map((d) => d.method), ["prompt"])
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("stale coordinator after confirmation does not post", async () => {
    const host = makeHost({ items: [coordinator("a", "c1")] })
    host.actions.prompt = () => "draft"
    host.actions.confirm = () => {
      host.setItems([])
      return true
    }
    await host.menuItem().run("m", { text: "hello" })
    assert.equal(host.calls.posts.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("no repositories or no coordinator gives a quiet error", async () => {
    const empty = makeHost({ items: [] })
    await empty.menuItem().run("m", { text: "hello" })
    assert.equal(empty.calls.dialogs.length, 0)
    assert.equal(empty.calls.posts.length, 0)
    assert.equal(empty.calls.toasts.filter((x) => x.kind === "error").length, 1)

    const noCoord = makeHost({ items: [task("a", "BP-1")] })
    await noCoord.menuItem().run("m", { text: "hello" })
    assert.equal(noCoord.calls.dialogs.length, 0)
    assert.equal(noCoord.calls.posts.length, 0)
    assert.equal(noCoord.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("invalid selection, empty edit and oversized edit refuse cleanly", async () => {
    const invalid = makeHost({ items: [coordinator("a", "c1"), coordinator("b", "c2")] })
    invalid.actions.select = () => "nonsense"
    await invalid.menuItem().run("m", { text: "hello" })
    assert.equal(invalid.calls.posts.length, 0)

    const empty = makeHost({ items: [coordinator("a", "c1")] })
    empty.actions.prompt = () => "   \n "
    await empty.menuItem().run("m", { text: "hello" })
    assert.equal(empty.calls.posts.length, 0)
    assert.equal(empty.calls.dialogs.length, 1)

    const long = makeHost({ items: [coordinator("a", "c1")] })
    long.actions.prompt = () => "x".repeat(2001)
    await long.menuItem().run("m", { text: "hello" })
    assert.equal(long.calls.posts.length, 0)
    assert.equal(long.calls.dialogs.length, 1)
  })

  await t.test("post transport error, payload refusal, unknown outcome and mismatched payload", async () => {
    const cases = [
      {
        post: async () => {
          throw new Error("POST failed at https://box.tail1234.ts.net:8444/api/act/a/c1")
        },
      },
      { post: async () => ({ ok: false, error: "busy at https://box.tail1234.ts.net:8444" }) },
      { post: async () => ({ ok: false, unknown: true, error: "connection dropped" }) },
      { post: async () => ({ ok: true, error: "ok but refused https://box.tail1234.ts.net:8444" }) },
      { post: async () => ({ ok: true, unknown: true }) },
      { post: async () => ({}) },
    ]
    for (const entry of cases) {
      const host = makeHost({ items: [coordinator("a", "c1")], post: entry.post })
      host.actions.prompt = () => "draft message"
      host.actions.confirm = () => true
      await host.menuItem().run("m", { text: "hello" })
      const payload = host.calls.posts[0]
      assert.equal(payload.path, "/api/act/a/c1/tell")
      assert.equal(payload.body.text, "draft message")
      assert.match(payload.body.send, /^[A-Za-z0-9-]{8,64}$/)
      assert.equal(host.calls.toasts.filter((x) => x.kind === "success").length, 0)
      assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
      host.assertNoRawUrls()
    }
  })

  await t.test("a second menu run while a dialog is open is ignored", async () => {
    const host = makeHost({ items: [coordinator("a", "c1")] })
    let release
    host.actions.prompt = () =>
      new Promise((resolve) => {
        release = resolve
      })
    host.actions.confirm = () => true
    const first = host.menuItem().run("m", { text: "hello" })
    assert.equal(typeof release, "function")
    const second = host.menuItem().run("m", { text: "hello again" })
    await Promise.resolve()
    assert.equal(host.calls.dialogs.filter((d) => d.method === "prompt").length, 1)
    assert.ok(host.calls.toasts.some((x) => x.kind === "info"))
    release("Only one draft")
    await Promise.all([first, second])
    assert.equal(host.calls.posts.length, 1)
  })
})

const READY_SERVER = { key: "box-1", name: "Linux box", state: "ready" }

test("Open Worktree Draft uses OpenDraft only with configured matching serverKey and selected absolute worktree", async () => {
  const host = makeHost({
    items: [
      task("shop", "BP-1", {
        root: "/home/me/shop",
        worktree: "/home/me/shop-bullpen/BP-1",
        title: "Fix login",
      }),
      task("other", "BP-2", {
        root: "/home/me/other",
        worktree: "/home/me/other-bullpen/BP-2",
        title: "Other task",
      }),
    ],
    servers: [READY_SERVER],
    pluginOptions: {
      origin: "https://keep.example.ts.net:8444",
      serverKey: "box-1",
    },
  })
  assert.equal(host.calls.openDrafts.length, 0)
  assert.equal(host.calls.dialogs.length, 0)
  const command = host.command()
  assert.match(command.id, /worktree/i)
  assert.match(command.title, /worktree/i)

  host.actions.select = (spec) => {
    assert.equal(spec.options.length, 2)
    assert.ok(spec.options.some((o) => o.label === "other · BP-2"))
    assert.match(spec.body, /Linux box/)
    assert.ok(!/https?:\/\//i.test(spec.body))
    return spec.options.find((o) => o.label === "shop · BP-1").value
  }

  await command.run()
  assert.deepEqual(host.calls.openDrafts, [
    { serverKey: "box-1", directory: "/home/me/shop-bullpen/BP-1" },
  ])
  assert.equal(host.calls.currentCalls, 0)
  assert.equal(host.calls.toasts.filter((t) => t.kind === "success").length, 1)
  assert.equal(host.ctx.options.origin, "https://keep.example.ts.net:8444")
  host.assertNoRawUrls()
})

test("Open Worktree Draft refuses missing, unknown or unready servers without reading session folders", async (t) => {
  const item = task("shop", "BP-1", {
    root: "/home/me/shop",
    worktree: "/home/me/shop-bullpen/BP-1",
  })

  await t.test("missing serverKey", async () => {
    const host = makeHost({ items: [item], servers: [READY_SERVER], pluginOptions: { origin: "https://x.test" } })
    await host.command().run()
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.dialogs.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
    host.assertNoRawUrls()
  })

  await t.test("configured key not listed, including a URL-like key", async () => {
    const host = makeHost({
      items: [item],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "https://box.tail1234.ts.net:8444" },
    })
    await host.command().run()
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.dialogs.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
    host.assertNoRawUrls()
    for (const toast of host.calls.toasts) {
      assert.ok(!String(toast.description || toast.title).includes("box.tail1234.ts.net"))
    }
  })

  await t.test("configured server is listed but not ready", async () => {
    const host = makeHost({
      items: [item],
      servers: [{ ...READY_SERVER, state: "starting" }],
      pluginOptions: { serverKey: "box-1" },
    })
    await host.command().run()
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.dialogs.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)

    const missingState = makeHost({
      items: [item],
      servers: [{ key: "box-1", name: "Linux box" }],
      pluginOptions: { serverKey: "box-1" },
    })
    await missingState.command().run()
    assert.equal(missingState.calls.openDrafts.length, 0)
    assert.equal(missingState.calls.dialogs.length, 0)
    assert.equal(missingState.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("missing servers service or list failure", async () => {
    const noService = makeHost({
      items: [item],
      serversService: false,
      pluginOptions: { serverKey: "box-1" },
    })
    await noService.command().run()
    assert.equal(noService.calls.openDrafts.length, 0)

    const broken = makeHost({
      items: [item],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    broken.failures.serversList = () => {
      throw new Error("servers failed")
    }
    await broken.command().run()
    assert.equal(broken.calls.openDrafts.length, 0)
    assert.equal(broken.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("invalid paths are never offered or opened", async () => {
    const invalidItems = [
      task("rel", "BP-1", { root: "/home/me/rel", worktree: "rel-bullpen/BP-1" }),
      task("dotdot", "BP-2", { root: "/home/me/dotdot", worktree: "/home/me/dotdot-bullpen/../evil" }),
      task("ctrl", "BP-3", { root: "/home/me/ctrl", worktree: "/home/me/ctrl-bullpen/BP\n-3" }),
      task("root", "BP-4", { root: "/home/me/root", worktree: "/" }),
      task("same", "BP-5", { root: "/home/me/same", worktree: "/home/me/same" }),
      task("inside", "BP-6", { root: "/home/me/inside", worktree: "/home/me/inside/sub" }),
      task("ancestor", "BP-10", { root: "/home/me/shop", worktree: "/home/me" }),
      task("badroot", "BP-11", { root: "relative/shop", worktree: "/home/me/badroot-bullpen/BP-11" }),
      task("noroot", "BP-12", { root: undefined, worktree: "/home/me/noroot-bullpen/BP-12" }),
      task("slash", "BP-7", { root: "/home/me/slash", worktree: "//server/share" }),
      task("empty", "BP-8", { root: "/home/me/empty", worktree: "" }),
      task("missing", "BP-9", { root: "/home/me/missing" }),
    ]
    const host = makeHost({ items: invalidItems, servers: [READY_SERVER], pluginOptions: { serverKey: "box-1" } })
    await host.command().run()
    assert.equal(host.calls.dialogs.length, 0)
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("session-folder-only match is not a worktree and is ignored", async () => {
    const host = makeHost({
      items: [task("shop", "BP-1", { root: "/home/me/shop", worktree: undefined })],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    await host.command().run()
    assert.equal(host.calls.dialogs.length, 0)
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })
})

test("Draft Bullpen task keeps remote URL-like fleet strings out of displayed dialog text", async () => {
  const repo = "repo https://evil.test/r"
  const host = makeHost({
    items: [
      coordinator(repo, "c1", { title: "Coordinator https://evil.test/c" }),
      coordinator(repo, "c2", { title: "Other https://evil.test/o" }),
    ],
  })
  const checkSpec = (spec) => {
    const visible = {
      title: spec.title,
      body: spec.body,
      initial: spec.initial,
      options: (spec.options || []).map((option) => ({
        label: option.label,
        description: option.description,
      })),
    }
    assert.ok(!/https?:\/\//i.test(JSON.stringify(visible)), `raw URL displayed: ${JSON.stringify(visible)}`)
  }
  host.actions.select = (spec) => {
    checkSpec(spec)
    assert.equal(spec.options.length, 2)
    assert.ok(spec.options.every((option) => /Bullpen web/.test(option.label)))
    return spec.options[0].value
  }
  host.actions.prompt = (spec) => {
    checkSpec(spec)
    return "draft message"
  }
  host.actions.confirm = (spec) => {
    checkSpec(spec)
    return true
  }
  await host.menuItem().run("m", { text: "Add a task for the redirect fix" })
  assert.equal(host.calls.posts.length, 1)
  assert.equal(host.calls.posts[0].path, `/api/act/${encodeURIComponent(repo)}/c1/tell`)
  host.assertNoRawUrls()
})

test("Open Worktree Draft handles cancel, stale worktree/server, and broken layout", async (t) => {
  const worktreeItem = task("shop", "BP-1", {
    root: "/home/me/shop",
    worktree: "/home/me/shop-bullpen/BP-1",
  })

  await t.test("cancelled selection opens nothing", async () => {
    const host = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    host.actions.select = () => null
    await host.command().run()
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "success").length, 0)
  })

  await t.test("invalid selection value opens nothing", async () => {
    const host = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    host.actions.select = () => "bad:value"
    await host.command().run()
    assert.equal(host.calls.openDrafts.length, 0)
    assert.equal(host.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("stale removed or changed worktree opens nothing", async () => {
    const removed = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    removed.actions.select = (spec) => {
      removed.setItems([])
      return spec.options[0].value
    }
    await removed.command().run()
    assert.equal(removed.calls.openDrafts.length, 0)
    assert.equal(removed.calls.toasts.filter((x) => x.kind === "error").length, 1)

    const changed = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    changed.actions.select = (spec) => {
      changed.setItems([{ ...worktreeItem, worktree: "/home/me/shop-bullpen/BP-9" }])
      return spec.options[0].value
    }
    await changed.command().run()
    assert.equal(changed.calls.openDrafts.length, 0)
    assert.equal(changed.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("server removed or changed state after selection opens nothing", async () => {
    const removed = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    removed.actions.select = (spec) => {
      removed.setServers([])
      return spec.options[0].value
    }
    await removed.command().run()
    assert.equal(removed.calls.openDrafts.length, 0)
    assert.equal(removed.calls.toasts.filter((x) => x.kind === "error").length, 1)

    const unready = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    unready.actions.select = (spec) => {
      unready.setServers([{ ...READY_SERVER, state: "failed" }])
      return spec.options[0].value
    }
    await unready.command().run()
    assert.equal(unready.calls.openDrafts.length, 0)
    assert.equal(unready.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })

  await t.test("unavailable dialog/layout and thrown errors are caught", async () => {
    const noDialog = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      dialog: false,
      pluginOptions: { serverKey: "box-1" },
    })
    await noDialog.command().run()
    assert.equal(noDialog.calls.openDrafts.length, 0)
    assert.equal(noDialog.calls.toasts.filter((x) => x.kind === "error").length, 1)

    const noLayout = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      layout: false,
      pluginOptions: { serverKey: "box-1" },
    })
    noLayout.actions.select = (spec) => spec.options[0].value
    await noLayout.command().run()
    assert.equal(noLayout.calls.openDrafts.length, 0)
    assert.equal(noLayout.calls.toasts.filter((x) => x.kind === "error").length, 1)

    const thrown = makeHost({
      items: [worktreeItem],
      servers: [READY_SERVER],
      pluginOptions: { serverKey: "box-1" },
    })
    thrown.actions.select = (spec) => spec.options[0].value
    thrown.failures.openDraft = () => {
      throw new Error("layout failed")
    }
    await thrown.command().run()
    assert.equal(thrown.calls.openDrafts.length, 1)
    assert.equal(thrown.calls.toasts.filter((x) => x.kind === "error").length, 1)
  })
})

test("tools sources use type-only shared imports and no forbidden runtime APIs", () => {
  for (const name of sourceFiles) {
    const source = fs.readFileSync(path.join(guiDir, name), "utf8")
    const imports = [...source.matchAll(/import\s+(type\s+)?[\s\S]*?from\s+["']([^"']+)["']/g)]
    for (const match of imports) {
      const isType = !!match[1]
      const from = match[2]
      if (from === "./shared") {
        assert.equal(isType, true, `${name} must import ./shared type-only`)
      } else {
        assert.match(from, /^\.\/tools-[a-z0-9-]+$/, `${name} imports outside tools modules: ${from}`)
        assert.equal(isType, false, `${name} runtime import cannot be type-only: ${from}`)
      }
    }
    assert.ok(!/\brequire\s*\(/.test(source), `${name} calls require`)
    assert.ok(
      !/\b(?:process|Buffer|document|window|fetch|setTimeout|setInterval|XMLHttpRequest)\b/.test(source),
      `${name} uses a forbidden runtime global`,
    )
    assert.ok(
      !/from\s+["'](?:react|node:|@opencode|@rune)/.test(source),
      `${name} imports outside the tools modules`,
    )
  }
  for (const name of fs.readdirSync(stage).filter((entry) => entry.endsWith(".js"))) {
    const output = fs.readFileSync(path.join(stage, name), "utf8")
    for (const match of output.matchAll(/require\(["']([^"']+)["']\)/g)) {
      assert.notEqual(match[1], "./shared", `${name} must not require shared at runtime`)
      assert.match(match[1], /^\.\/tools-[a-z0-9-]+$/, `${name} runtime requires ${match[1]}`)
    }
  }
})
