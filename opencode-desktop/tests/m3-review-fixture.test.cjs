"use strict"

const test = require("node:test")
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
  throw new Error("m3-review tests need the typescript package (opencode-desktop devDependency)")
}

function flatten(input, out = []) {
  if (input == null || input === false) return out
  if (Array.isArray(input)) {
    for (const item of input) flatten(item, out)
  } else if (typeof input === "object") {
    out.push(input)
  }
  return out
}

function loadReview(ui, task) {
  const ts = loadTypescript()
  const names = fs
    .readdirSync(guiDir)
    .filter((name) => /^review(?:-[A-Za-z0-9_-]+)?\.ts$/.test(name))
    .sort()
  assert.ok(names.includes("review.ts"), "gui/review.ts must exist")
  const stage = fs.mkdtempSync(path.join(os.tmpdir(), "m3-review-test-"))
  try {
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
    const cache = new Map()
    const loadJs = (file) => {
      if (cache.has(file)) return cache.get(file).exports
      const mod = { exports: {} }
      cache.set(file, mod)
      const req = (id) => {
        if (id === "@opencode/ui") return ui
        if (id.startsWith("./")) {
          const target = path.join(stage, id.slice(2) + ".js")
          if (!fs.existsSync(target)) throw new Error("Unexpected runtime import in review module: " + id)
          return loadJs(target)
        }
        throw new Error("Unexpected runtime import in review module: " + id)
      }
      const code = fs.readFileSync(file, "utf8")
      new Function("require", "exports", "module", "task", code)(req, mod.exports, mod, task)
      return mod.exports
    }
    return loadJs(path.join(stage, "review.js"))
  } finally {
    fs.rmSync(stage, { recursive: true, force: true })
  }
}

function makeUi(records) {
  const node = (type, props, children) => ({
    type,
    props: props || {},
    children: flatten(children),
  })
  const textNode = (type, props) => ({
    type,
    text: String((props && (props.text !== undefined ? props.text : props.label)) || ""),
    props: props || {},
    children: [],
  })
  const ui = {
    col: (props, children) => node("col", props, children),
    row: (props, children) => node("row", props, children),
    box: (props, children) => node("box", props, children),
    frame: (props, children) => node("frame", props, children),
    text: (content, props) => ({ type: "text", text: String(content), props: props || {}, children: [] }),
    button: (props) => ({ ...textNode("button", props), onPress: props && props.onPress }),
    pill: (props) => textNode("pill", props),
    badge: (props) => textNode("badge", props),
    divider: (props) => ({ type: "divider", props: props || {}, children: [] }),
    spacer: (props) => ({ type: "spacer", props: props || {}, children: [] }),
    icon: (name, props) => ({ type: "icon", text: String(name), props: props || {}, children: [] }),
    loader: (props) => ({ type: "loader", props: props || {}, children: [] }),
    diffView: (props) => {
      records.diffViewCalls.push(props)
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

function findButton(tree, label) {
  let found = null
  walk(tree, (node) => {
    if (!found && node.type === "button" && node.text === label) found = node
  })
  if (!found) {
    const labels = []
    walk(tree, (node) => { if (node.type === "button") labels.push(node.text) })
    throw new Error(`Button "${label}" not found; buttons: ${JSON.stringify(labels)}`)
  }
  return found
}

function findButtonKey(tree, key) {
  let found = null
  walk(tree, (node) => {
    if (!found && node.type === "button" && node.props && node.props.key === key) found = node
  })
  if (!found) {
    const keys = []
    walk(tree, (node) => { if (node.type === "button") keys.push(node.props && node.props.key) })
    throw new Error(`Button key "${key}" not found; keys: ${JSON.stringify(keys)}`)
  }
  return found
}

function buttonLabels(tree) {
  const labels = []
  walk(tree, (node) => { if (node.type === "button") labels.push(node.text) })
  return labels
}

function findAlert(tree) {
  let found = null
  walk(tree, (node) => {
    if (!found && node.props && node.props.role === "alert") found = node
  })
  return found
}

function makeTaskMock() {
  const pending = new Set()
  const waits = []
  const handle = { cancel() {} }
  const task = {
    signal: { aborted: false },
    spawn(fn) {
      let result
      try {
        result = fn()
      } catch (error) {
        result = Promise.reject(error)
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
    wait(seconds) {
      waits.push(seconds)
      return Promise.resolve(seconds || 0)
    },
    cancel() {},
  }
  async function settle() {
    for (let i = 0; i < 25; i++) {
      await new Promise((resolve) => setImmediate(resolve))
      if (!pending.size) break
    }
  }
  return { task, settle, pending, waits }
}

function makeContext(services) {
  let panel = null
  let version = 0
  const ctx = {
    id: "bullpen",
    half: "window",
    contract: "1.22",
    options: {},
    services: services || {},
    GetService(name) { return (services || {})[name] },
    CreateSignal() {
      return {
        Fire() { version++ },
        Version() { return version },
      }
    },
    AddPanel(spec) {
      panel = spec
      return { Withdraw() {}, Refresh() {} }
    },
    AddCommand() { return { Withdraw() {}, Refresh() {} } },
    AddSetting() { return { Withdraw() {}, Refresh() {} } },
    AddMenuItem() { return { Withdraw() {}, Refresh() {} } },
    AddLinkHandler() { return { Withdraw() {}, Refresh() {} } },
  }
  function render() {
    if (!panel) throw new Error("Panel was not registered")
    const view = {
      dark: false,
      reducedMotion: false,
      Memo(key, memoVersion, build) { return build() },
      Handler(fn) { return fn },
    }
    return panel.render(view, {
      sessionId: "ses_1",
      directory: "/work",
      active: true,
      placement: "side",
      width: 420,
      height: 800,
    })
  }
  return { ctx, render, get panel() { return panel } }
}

function makeBridge(options) {
  const state = {
    items: options.items || [],
    current: options.current,
    selection: [],
    fleet: [],
    gets: [],
    posts: [],
    opened: [],
    refreshes: 0,
    getHandler: options.getHandler,
    postHandler: options.postHandler,
  }
  const bridge = {
    items: () => state.items,
    current: () => state.current,
    select(target) {
      state.current = target
      for (const listener of state.selection) listener(target)
    },
    onSelection(fn) { state.selection.push(fn) },
    onFleet(fn) { state.fleet.push(fn) },
    async refresh() { state.refreshes++ },
    async get(path) {
      state.gets.push(path)
      if (!state.getHandler) throw new Error("Unexpected GET " + path)
      return state.getHandler(path)
    },
    async post(path, json) {
      state.posts.push({ path, json })
      if (!state.postHandler) throw new Error("Unexpected POST " + path)
      return state.postHandler(path, json)
    },
    path(kind, target) {
      if (!["chat", "prompt", "diff", "act"].includes(kind)) throw new Error("Unexpected path kind " + kind)
      return `/api/${kind}/${encodeURIComponent(target.repo)}/${encodeURIComponent(target.id)}`
    },
    openWeb(target) { state.opened.push(target) },
  }
  function setItems(items, opts = {}) {
    state.items = items
    if ("current" in opts) state.current = opts.current
    if (opts.emit !== false) for (const listener of state.fleet) listener()
  }
  function emitFleet() { for (const listener of state.fleet) listener() }
  return { bridge, state, setItems, emitFleet }
}

function item(overrides = {}) {
  return {
    repo: "repo",
    id: "BP-1",
    who: "worker",
    kind: "task",
    root: "/repos/repo",
    worktree: "/wt/BP-1",
    title: "Task title",
    group: "needs",
    status: "ready",
    ...overrides,
  }
}

function freshFleet(overrides = {}) {
  const task = {
    id: overrides.id || "BP-1",
    title: overrides.title || "Task title",
    status: overrides.status || "ready",
    worktree: overrides.worktree || "/wt/BP-1",
    risk: overrides.risk !== undefined ? overrides.risk : { level: "medium", why: "touches review" },
    review: overrides.review !== undefined ? overrides.review : { verdict: "approved", kind: "full", round: 1 },
    diffstat: overrides.diffstat !== undefined ? overrides.diffstat : "1 file, +1 −0",
    pr: overrides.pr,
    local: overrides.local,
    branch: overrides.branch,
    base: overrides.base,
    why: overrides.why,
  }
  const confirm = overrides.confirm !== undefined
    ? overrides.confirm
    : {
        accept: { ask: "Accept and merge?", risky: false },
        drop: { ask: "Drop it?", risky: true },
        force: { ask: "Discard uncommitted changes?", risky: true },
      }
  const present = overrides.presentIds || [task.id]
  const tasks = present.includes(task.id)
    ? [{ group: overrides.group || "needs", mark: "•", task, confirm }]
    : []
  return {
    repos: [{ name: overrides.repo || "repo", root: "/repos/repo", tasks }],
  }
}

function diffPayload(overrides = {}) {
  return {
    files: [
      {
        path: "a.txt",
        added: 1,
        removed: 1,
        uncommitted: false,
        untracked: false,
        binary: false,
        hunks: [{ at: "@@ -1 +1 @@", lines: ["-old", "+new", " same"] }],
      },
    ],
    note: "",
    cut: false,
    ...overrides,
  }
}

function makeRouter(state) {
  return async (path) => {
    if (path === "/api/fleet") {
      if (typeof state.fleet === "function") return state.fleet()
      return state.fleet
    }
    if (path.startsWith("/api/diff/")) {
      if (typeof state.diff === "function") return state.diff(path)
      return state.diff
    }
    throw new Error("Unexpected GET " + path)
  }
}

async function boot(options = {}) {
  const selected = options.current !== undefined ? options.current : (options.items || [item()])[0]
  const taskMock = makeTaskMock()
  const records = { diffViewCalls: [] }
  const ui = makeUi(records)
  const mod = loadReview(ui, taskMock.task)
  const data = {
    fleet: options.fleet !== undefined ? options.fleet : freshFleet(),
    diff: options.diff !== undefined ? options.diff : diffPayload(),
    onFleetRead: options.onFleetRead,
    onDiffRead: options.onDiffRead,
  }
  const getHandler = options.getHandler || (async (path) => {
    if (path === "/api/fleet") {
      if (data.onFleetRead) await data.onFleetRead()
    } else if (path.startsWith("/api/diff/")) {
      if (data.onDiffRead) await data.onDiffRead(path)
    }
    return makeRouter(data)(path)
  })
  const mock = makeBridge({
    items: options.items || [item()],
    current: selected,
    getHandler,
    postHandler: options.postHandler,
  })
  const context = makeContext(options.services)
  mod.installReview(context.ctx, mock.bridge)
  await taskMock.settle()
  return {
    ...mock,
    ...context,
    ...{ data },
    records,
    taskCtx: taskMock,
    mod,
    settle: taskMock.settle,
    render: context.render,
  }
}

function deferred() {
  let resolve, reject
  const promise = new Promise((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}


module.exports = {
  test, assert, fs, os, path, loadTypescript, loadReview, makeUi, walk, allText, findButton, findButtonKey,
  buttonLabels, findAlert, makeTaskMock, makeContext, makeBridge, item, freshFleet, diffPayload, makeRouter, boot,
  deferred,
}
