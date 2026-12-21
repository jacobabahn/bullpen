"use strict"

const test = require("node:test")
const { after } = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const os = require("node:os")
const path = require("node:path")

const guiDir = path.resolve(__dirname, "..", "gui")
const repoRoot = path.resolve(__dirname, "..", "..")
const stageDirs = []
after(() => {
  for (const stage of stageDirs) fs.rmSync(stage, { recursive: true, force: true })
})

function loadTypescript() {
  try {
    return require("typescript")
  } catch {}
  for (const base of [path.join(repoRoot, "opencode-desktop"), repoRoot]) {
    try {
      return require(require.resolve("typescript", { paths: [base] }))
    } catch {}
  }
  throw new Error("m3-integration tests need the typescript package (opencode-desktop devDependency)")
}

function loadModules() {
  const ts = loadTypescript()
  const names = fs
    .readdirSync(guiDir)
    .filter((name) => /^review(?:-[A-Za-z0-9_-]+)?\.ts$/.test(name) || /^tools(?:-[A-Za-z0-9_-]+)?\.ts$/.test(name))
    .sort()
  const stage = fs.mkdtempSync(path.join(os.tmpdir(), "m3-integration-"))
  stageDirs.push(stage)
  for (const name of names) {
    const source = fs.readFileSync(path.join(guiDir, name), "utf8")
    const js = ts.transpileModule(source, {
      compilerOptions: {
        target: ts.ScriptTarget.ES2021,
        module: ts.ModuleKind.CommonJS,
        esModuleInterop: true,
      },
    }).outputText
    fs.writeFileSync(path.join(stage, name.replace(/\.ts$/, ".js")), js)
  }
  return { stage }
}

let cachedUi = null

function makeUi(records) {
  const node = (type, props, children) => ({
    type,
    props: props || {},
    children: Array.isArray(children) ? children.flat(Infinity).filter(Boolean) : [],
  })
  const ui = {
    col: (props, children) => node("col", props, children),
    row: (props, children) => node("row", props, children),
    box: (props, children) => node("box", props, children),
    frame: (props, children) => node("frame", props, children),
    text: (content, props) => ({ type: "text", text: String(content), props: props || {}, children: [] }),
    button: (props) => ({ type: "button", text: String((props && props.text) || ""), props: props || {}, children: [], onPress: props && props.onPress }),
    pill: (props) => ({ type: "pill", text: String((props && props.text) || ""), props: props || {}, children: [] }),
    badge: (props) => ({ type: "badge", text: String((props && props.text) || ""), props: props || {}, children: [] }),
    divider: (props) => node("divider", props, []),
    spacer: (props) => node("spacer", props, []),
    icon: (name, props) => ({ type: "icon", text: String(name), props: props || {}, children: [] }),
    loader: (props) => node("loader", props, []),
    diffView: (props) => {
      records.diffViews.push(props)
      return { type: "diffView", props: props || {}, children: [] }
    },
    hex: (value) => value,
    each: (items, key, version, build) => items.map((item, index) => build(item, index)),
  }
  ui.default = ui
  ui.__esModule = true
  return ui
}

function walk(input, fn) {
  for (const node of Array.isArray(input) ? input : [input]) {
    if (!node || typeof node !== "object") continue
    fn(node)
    if (node.children) walk(node.children, fn)
  }
}

function allText(tree) {
  const out = []
  walk(tree, (node) => {
    if (["text", "button", "pill", "badge"].includes(node.type)) out.push(node.text)
  })
  return out.join("\n")
}

function findButton(tree, key) {
  let found = null
  walk(tree, (node) => {
    if (!found && node.type === "button" && node.props && node.props.key === key) found = node
  })
  if (!found) {
    const keys = []
    walk(tree, (node) => { if (node.type === "button") keys.push(node.props && node.props.key) })
    throw new Error(`Button key ${key} not found; have ${JSON.stringify(keys)}`)
  }
  return found
}

function makeRuntime() {
  const pending = new Set()
  const handle = { cancel() {} }
  const task = {
    spawn(fn) {
      let result
      try {
        result = fn()
      } catch {
        result = undefined
      }
      if (result && typeof result.then === "function") {
        const tracked = Promise.resolve(result).catch(() => {})
        pending.add(tracked)
        tracked.then(() => pending.delete(tracked), () => pending.delete(tracked))
      }
      return handle
    },
    delay(seconds, fn) { return task.spawn(fn) },
    defer(fn) { return task.spawn(fn) },
    wait(seconds) { return Promise.resolve(seconds || 0) },
    cancel() {},
  }
  async function settle() {
    for (let i = 0; i < 80; i++) {
      await new Promise((resolve) => setImmediate(resolve))
      if (!pending.size) break
    }
  }
  return { task, settle }
}

function makeFleet(status = "ready", group = "needs") {
  return {
    repos: [
      {
        name: "shop",
        root: "/home/me/shop",
        tasks: [
          {
            group,
            mark: "•",
            words: "Ready",
            task: {
              id: "BP-1",
              title: "Fix login",
              status,
              worktree: "/home/me/shop-bullpen/BP-1",
              risk: { level: "medium", why: "touches auth" },
              review: { verdict: "approved", kind: "full", round: 2 },
              diffstat: "1 file, +1 −1",
              local: true,
              branch: "bullpen/bp-1-fix-login",
            },
            confirm: {
              accept: status === "ready" || status === "finished" ? { ask: "Accept and merge?", risky: false } : null,
              drop: { ask: "Drop it?", risky: true },
              force: { ask: "Discard uncommitted changes?", risky: true },
            },
          },
        ],
      },
    ],
  }
}

async function boot() {
  const runtime = makeRuntime()
  const records = { diffViews: [], closedDocs: [], patches: [] }
  const ui = makeUi(records)
  cachedUi = ui
  const { stage } = loadModules()
  const mods = {}
  const req = (id) => {
    if (id === "@opencode/ui") return ui
    if (id.startsWith("./")) {
      const file = path.join(stage, id.slice(2) + ".js")
      if (!mods[file]) {
        const mod = { exports: {} }
        new Function("require", "exports", "module", "task", fs.readFileSync(file, "utf8"))(
          req,
          mod.exports,
          mod,
          runtime.task,
        )
        mods[file] = mod.exports
      }
      return mods[file]
    }
    throw new Error("Unexpected runtime import: " + id)
  }
  const { installReview } = req("./review")
  const { installTools } = req("./tools")

  let fleetStatus = "ready"
  let fleetGroup = "needs"
  const tasks = []
  const fleet = () => makeFleet(fleetStatus, fleetGroup)
  const diff = {
    files: [
      {
        path: "src/login.ts",
        added: 1,
        removed: 1,
        uncommitted: false,
        untracked: false,
        binary: false,
        hunks: [{ at: "@@ -1 +1 @@", lines: ["-const old = 1", "+const next = 2"] }],
      },
    ],
    note: "",
    cut: false,
  }
  let randomSeq = 0
  const state = {
    items: [
      {
        repo: "shop",
        id: "BP-1",
        who: "worker",
        kind: "task",
        root: "/home/me/shop",
        worktree: "/home/me/shop-bullpen/BP-1",
        title: "Fix login",
        group: "needs",
        status: "ready",
        coordinator: "c1",
        confirm: {
          accept: { ask: "Stale cached accept?", risky: true },
          drop: { ask: "Stale cached drop?", risky: true },
        },
      },
      {
        repo: "shop",
        id: "c1",
        who: "worker",
        kind: "coordinator",
        root: "/home/me/shop",
        title: "Coordinator",
        group: "active",
        status: "working",
      },
    ],
    current: { repo: "shop", id: "BP-1", who: "worker" },
    fleet: () => fleet(),
    diff: () => diff,
    posts: [],
    gets: [],
    opened: [],
    refreshes: 0,
    selection: [],
    fleetListeners: [],
    postHandler: async () => ({ ok: true, said: "Sent." }),
  }
  const bridge = {
    items: () => state.items,
    current: () => state.current,
    select(target) {
      state.current = target
      for (const fn of state.selection) fn(target)
    },
    onSelection(fn) { state.selection.push(fn) },
    onFleet(fn) { state.fleetListeners.push(fn) },
    async refresh() { state.refreshes++ },
    async get(requestPath) {
      state.gets.push(requestPath)
      if (requestPath === "/api/fleet") return state.fleet()
      if (requestPath.startsWith("/api/diff/")) return state.diff()
      throw new Error("Unexpected GET " + requestPath)
    },
    async post(requestPath, body) {
      state.posts.push({ path: requestPath, body })
      return state.postHandler(requestPath, body)
    },
    path(kind, target) {
      return `/api/${kind}/${encodeURIComponent(target.repo)}/${encodeURIComponent(target.id)}`
    },
    openWeb(target) { state.opened.push(target) },
  }

  const dialogs = []
  const action = { select: null, prompt: null, confirm: null }
  const dialogsService = {
    async SelectAsync(spec) {
      dialogs.push({ method: "select", spec })
      return action.select ? action.select(spec) : null
    },
    async PromptAsync(spec) {
      dialogs.push({ method: "prompt", spec })
      return action.prompt ? action.prompt(spec) : null
    },
    async ConfirmAsync(spec) {
      dialogs.push({ method: "confirm", spec })
      return action.confirm ? action.confirm(spec) : false
    },
  }
  const toasts = []
  const toastsService = {
    Info: (title, description) => toasts.push({ kind: "info", title, description }),
    Success: (title, description) => toasts.push({ kind: "success", title, description }),
    Error: (title, description) => toasts.push({ kind: "error", title, description }),
  }
  const commands = []
  const mentions = []
  const menuItems = []
  const panels = []
  const mcpTools = []
  const openDrafts = []
  const disposing = []
  const services = {
    Dialog: dialogsService,
    Toast: toastsService,
    Console: { Warn() {} },
    System: { RandomId: () => `req-${String(++randomSeq).padStart(6, "0")}-abcd` },
    Servers: {
      List: () => [{ key: "srv-1", name: "Dev box", state: "ready", isLocal: false, current: true }],
    },
    Layout: {
      OpenDraft(spec) { openDrafts.push(spec) },
    },
    Diff: {
      FromPatch(patch) {
        records.patches.push(patch)
        const paths = [...patch.matchAll(/^diff --git a\/.+ b\/(.+)$/gm)].map((m) => m[1])
        let open = true
        return {
          Files: () => paths.map((p) => ({ path: p })),
          Close() { if (open) { open = false; records.closedDocs.push(true) } },
        }
      },
    },
    Sessions: new Proxy({}, { get() { throw new Error("Session folders must not be read") } }),
    Composer: new Proxy({}, { get() { throw new Error("Composer folders must not be read") } }),
  }
  const ctx = {
    id: "bullpen-desktop",
    half: "window",
    contract: "1.22",
    options: { origin: "https://box.tail1234.ts.net:8444", serverKey: "srv-1" },
    services,
    Disposing: { Connect(fn) { disposing.push(fn) } },
    CreateSignal() {
      let version = 0
      return { Fire() { version++ }, Version: () => version }
    },
    AddPanel(spec) { panels.push(spec); return { Withdraw() {}, Refresh() {} } },
    AddCommand(spec) { commands.push(spec); return { Withdraw() {}, Refresh() {} } },
    AddMenuItem(spec) { menuItems.push(spec); return { Withdraw() {}, Refresh() {} } },
    AddMentionProvider(spec) { mentions.push(spec); return { Withdraw() {}, Refresh() {} } },
    AddMcpTool(spec) { mcpTools.push(spec); return { Withdraw() {} } },
  }

  installReview(ctx, bridge)
  installTools(ctx, bridge)
  await runtime.settle()

  function render() {
    assert.equal(panels.length, 1)
    const view = { dark: false, reducedMotion: false, Memo: (_k, _v, build) => build(), Handler: (fn) => fn }
    return panels[0].render(view, {
      sessionId: "ses_1",
      directory: "/work",
      active: true,
      placement: "side",
      width: 420,
      height: 800,
    })
  }

  return {
    state,
    bridge,
    ctx,
    render,
    commands,
    mentions,
    menuItems,
    panels,
    mcpTools,
    dialogs,
    toasts,
    action,
    openDrafts,
    records,
    disposing,
    runtime,
    setFleet(next) {
      fleetStatus = next.status
      fleetGroup = next.group
    },
  }
}

test("M3 review and tools install together in one plugin window without cross-milestone runtime imports", async () => {
  const app = await boot()
  assert.equal(app.panels.length, 1)
  assert.equal(app.panels[0].id, "review")
  assert.equal(app.mcpTools.length, 0, "no privileged MCP tools")
  assert.equal(app.mentions.length, 1)
  assert.equal(app.mentions[0].prefix, "bp:")
  assert.equal(app.menuItems.length, 1)
  assert.equal(app.menuItems[0].menu, "session.message")
  assert.equal(app.menuItems[0].title, "Draft Bullpen task")
  assert.ok(app.commands.some((cmd) => /worktree/i.test(cmd.id + " " + cmd.title)))
  assert.equal(app.state.posts.length, 0, "install must not send anything")
  assert.equal(app.dialogs.length, 0, "install must not prompt")

  const provider = app.mentions[0]
  assert.equal(provider.query("bp:BP-1", {}).length, 1)
  assert.equal(provider.query("bp:BP-1", {})[0].text, "Bullpen task shop/BP-1")
  assert.ok(provider.query("bp:c1", {}).some((match) => match.text === "Bullpen coordinator shop/c1"))

  const tree = app.render()
  const visible = allText(tree)
  assert.match(visible, /shop · BP-1/)
  assert.match(visible, /Fix login/)
  assert.match(visible, /Ready/)
  assert.match(visible, /Medium risk/)
  assert.match(visible, /touches auth/)
  assert.match(visible, /Review: approved · full review · round 2/)
  assert.doesNotMatch(visible, /Stale cached/)
  assert.equal(app.records.diffViews.length, 1)
  assert.match(app.records.patches[0], /diff --git a\/src\/login\.ts b\/src\/login\.ts/)
  assert.deepEqual(app.state.gets, ["/api/fleet", "/api/diff/shop/BP-1"])
  assert.equal(app.state.posts.length, 0)
})

test("M3 tools draft task requires explicit confirmation and labels the request before posting", async () => {
  const app = await boot()
  const menu = app.menuItems[0]
  const context = { sessionId: "ses_1", messageId: "msg_1", role: "user", text: "Add rate limiting to login" }
  assert.equal(menu.when("msg_1", context), true)
  app.action.prompt = (spec) => {
    assert.match(spec.body, /this is a chat message/i)
    assert.match(spec.body, /nothing is sent until you confirm/i)
    return "Please add a task for login rate limiting"
  }
  app.action.confirm = (spec) => {
    assert.match(spec.body, /Send this request message to coordinator c1 in shop/i)
    assert.match(spec.body, /does not create the task directly/i)
    return false
  }
  await menu.run("msg_1", context)
  assert.equal(app.state.posts.length, 0, "cancelling the confirmation sends nothing")
  assert.equal(app.state.gets.filter((p) => p.startsWith("/api/act/")).length, 0)
})

test("M3 draft task confirmation posts tell with dedup ID, then review accept reconciles observed state", async () => {
  const app = await boot()
  const menu = app.menuItems[0]
  app.action.prompt = () => "Please add a task for login rate limiting"
  app.action.confirm = () => true
  await menu.run("msg_1", { sessionId: "ses_1", messageId: "msg_1", role: "user", text: "Add rate limiting" })
  assert.equal(app.state.posts.length, 1)
  assert.equal(app.state.posts[0].path, "/api/act/shop/c1/tell")
  assert.equal(app.state.posts[0].body.text, "Please add a task for login rate limiting")
  assert.match(app.state.posts[0].body.send, /^[A-Za-z0-9-]{8,64}$/)
  assert.ok(app.toasts.some((toast) => toast.kind === "success" && toast.title === "Task request submitted"))

  let tree = app.render()
  await findButton(tree, "act-accept").onPress()
  tree = app.render()
  assert.match(allText(tree), /Accept and merge\?/)
  assert.doesNotMatch(allText(tree), /Stale cached/)
  assert.equal(app.state.posts.length, 1)

  app.state.postHandler = async (requestPath, body) => {
    assert.equal(requestPath, "/api/act/shop/BP-1/accept")
    assert.deepEqual(body, {})
    app.setFleet({ status: "done", group: "done" })
    return { ok: true, running: true, act: "act-1" }
  }
  await findButton(tree, "confirm-yes").onPress()
  await app.runtime.settle()
  tree = app.render()
  assert.match(allText(tree), /Accepted BP-1: status done\./)
  assert.equal(app.state.posts.length, 2)
  assert.equal(app.state.posts[1].path, "/api/act/shop/BP-1/accept")
  assert.deepEqual(app.state.posts[1].body, {})
  assert.ok(!/force/i.test(JSON.stringify(app.state.posts[1].body)))
  assert.equal(app.toasts.filter((toast) => toast.kind === "error").length, 0)
})

test("M3 open worktree draft opens only the confirmed listed server worktree and disposes native diff", async () => {
  const app = await boot()
  const command = app.commands.find((cmd) => /worktree/i.test(cmd.id + " " + cmd.title))
  app.action.select = (spec) => {
    assert.equal(spec.options.length, 1)
    assert.match(spec.options[0].description, /\/home\/me\/shop-bullpen\/BP-1/)
    return spec.options[0].value
  }
  await command.run()
  assert.deepEqual(app.openDrafts, [{ serverKey: "srv-1", directory: "/home/me/shop-bullpen/BP-1" }])
  assert.ok(app.toasts.some((toast) => toast.kind === "success" && toast.title === "Opened worktree draft"))
  assert.equal(app.state.opened.length, 0)
  assert.equal(app.state.posts.length, 0)

  assert.equal(app.records.closedDocs.length, 0)
  for (const fn of app.disposing) fn()
  assert.ok(app.records.closedDocs.length >= 1)
})
