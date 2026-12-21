"use strict"

const test = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")
const ts = require("typescript")

const VIEW_TS = path.join(__dirname, "..", "gui", "shell-view.ts")

function flattenChildren(value) {
  const out = []
  const add = (child) => {
    if (Array.isArray(child)) child.forEach(add)
    else if (child !== null && child !== undefined && child !== false) out.push(child)
  }
  add(value)
  return out
}

function makeUiMock() {
  const calls = []
  const element = (kind) => (props, children) => {
    const node = { kind, props: props || {}, children: flattenChildren(children) }
    calls.push({ kind, props: node.props, children: node.children })
    return node
  }
  const ui = {
    calls,
    hex(color) {
      calls.push({ kind: "hex", color })
      return { hex: color }
    },
    text(content, props) {
      const node = { kind: "text", content, props: props || {}, children: [] }
      calls.push({ kind: "text", content, props: node.props, children: [] })
      return node
    },
    box: element("box"),
    row: element("row"),
    col: element("col"),
    frame: element("frame"),
    spacer: element("spacer"),
    divider: element("divider"),
    icon: element("icon"),
    button: element("button"),
    badge: element("badge"),
    pill: element("pill"),
    collapsible: element("collapsible"),
    loader: element("loader"),
    metric: element("metric"),
    switch: element("switch"),
    checkbox: element("checkbox"),
    radio: element("radio"),
    field: element("field"),
    listbox: element("listbox"),
    option: element("option"),
    tooltip: element("tooltip"),
    virtualList: element("virtualList"),
  }
  ui.__esModule = true
  ui.default = ui
  return ui
}

function loadShellView() {
  const source = fs.readFileSync(VIEW_TS, "utf8")
  const compiled = ts.transpileModule(source, {
    fileName: "shell-view.ts",
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2021,
      esModuleInterop: true,
      moduleResolution: ts.ModuleResolutionKind.Node10,
    },
  }).outputText
  const ui = makeUiMock()
  const mod = { exports: {} }
  const requireMock = (name) => {
    if (name === "@opencode/ui") return ui
    if (name === "@opencode/plugin") return {}
    throw new Error(`unexpected runtime import: ${name}`)
  }
  new Function("require", "module", "exports", compiled)(requireMock, mod, mod.exports)
  return { api: mod.exports, ui }
}

function makeView() {
  return {
    dark: false,
    reducedMotion: false,
    Memo(key, version, build) {
      return build()
    },
    Handler(fn) {
      return fn
    },
  }
}

function task(over = {}) {
  return {
    kind: "task",
    repo: "repo-a",
    id: "BP-1",
    who: "worker",
    root: "/src/repo-a",
    worktree: "/wt/repo-a/BP-1",
    title: "Fix the thing",
    group: "active",
    status: "working",
    ...over,
  }
}

function coordinator(over = {}) {
  const value = {
    kind: "coordinator",
    repo: "repo-a",
    id: "c1",
    who: "worker",
    root: "/src/repo-a",
    title: "repo-a's coordinator",
    group: "active",
    status: "working",
    ...over,
  }
  if (!over.worktree) delete value.worktree
  if (!over.coordinator) delete value.coordinator
  return value
}

function countsOf(items) {
  const count = (pred) => items.filter(pred).length
  return {
    needs: count((item) => item.group === "needs"),
    active: count((item) => item.group === "active"),
    done: count((item) => item.group === "done"),
    ready: count((item) => item.group === "needs" && (item.status === "ready" || item.status === "finished")),
    stopped: count((item) => item.group === "needs" && item.status === "stopped"),
    running: count((item) => item.group === "active" && (item.status === "working" || item.status === "review")),
    blocked: count((item) => item.kind === "coordinator" && item.status === "blocked"),
    repos: new Set(items.map((item) => item.repo)).size,
  }
}

function makeState(over = {}) {
  const items = over.items || []
  return {
    configured: true,
    loading: false,
    error: "",
    items,
    sections: over.sections || [],
    current: undefined,
    openSections: {},
    notifications: false,
    counts: countsOf(items),
    ...over,
  }
}

function makeSection(key, repo, over = {}) {
  const coordinatorItem = over.coordinator
  const tasks = over.tasks || []
  const done = over.done || []
  const compatible = coordinatorItem && coordinatorItem.repo === repo ? coordinatorItem : null
  return {
    key,
    repo,
    root: `/src/${repo}`,
    coordinator: compatible ? coordinatorItem : coordinatorItem,
    tasks,
    done,
    quiet: !!over.quiet,
    needsCount:
      over.needsCount !== undefined
        ? over.needsCount
        : [...(compatible ? [compatible] : []), ...tasks].filter((item) => item && item.group === "needs").length,
    ...over,
  }
}

function makeActions() {
  const calls = []
  const record = (name) => (...args) => {
    calls.push({ name, args })
  }
  return {
    calls,
    select: record("select"),
    openWeb: record("openWeb"),
    refresh: record("refresh"),
    next: record("next"),
    mission: record("mission"),
    openInbox: record("openInbox"),
    toggle: record("toggle"),
    named(name) {
      return calls.filter((call) => call.name === name)
    },
    clear() {
      calls.length = 0
    },
  }
}

function walk(node, visit) {
  if (!node) return
  if (Array.isArray(node)) {
    node.forEach((child) => walk(child, visit))
    return
  }
  visit(node)
  if (node.children) node.children.forEach((child) => walk(child, visit))
}

function allNodes(tree) {
  const out = []
  walk(tree, (node) => out.push(node))
  return out
}

function collectStrings(tree) {
  const out = []
  const add = (value) => {
    if (typeof value === "string") out.push(value)
    else if (typeof value === "number") out.push(String(value))
    else if (Array.isArray(value)) value.forEach(add)
    else if (value && typeof value === "object") {
      for (const child of Object.values(value)) {
        if (typeof child === "function") continue
        add(child)
      }
    }
  }
  walk(tree, (node) => {
    if (node.kind === "text") add(node.content)
    add(node.props)
  })
  return out
}

function nodeText(node) {
  const out = []
  const add = (value) => {
    if (value === null || value === undefined) return
    if (Array.isArray(value)) {
      value.forEach(add)
      return
    }
    if (typeof value === "string" || typeof value === "number") {
      out.push(String(value))
      return
    }
    if (typeof value !== "object") return
    if (value.kind === "text") out.push(String(value.content))
    if (value.kind === "badge" || value.kind === "button") {
      if (value.props && typeof value.props.text === "string") out.push(value.props.text)
    }
    if (value.children) add(value.children)
  }
  add(node)
  return out.join(" ")
}

function hasString(tree, expected) {
  const needle = String(expected)
  return collectStrings(tree).some((value) => value.includes(needle))
}

function findButtons(tree) {
  return allNodes(tree).filter((node) => node.kind === "button")
}

function buttonByText(tree, text) {
  const button = findButtons(tree).find((node) => node.props.text === text || node.props.label === text)
  assert.ok(button, `expected a button with text or label ${JSON.stringify(text)}`)
  return button
}

function rowsByPrefix(tree, prefix) {
  return allNodes(tree).filter(
    (node) =>
      node.kind === "frame" &&
      node.props &&
      typeof node.props.key === "string" &&
      node.props.key.startsWith(prefix) &&
      node.props.role === "button",
  )
}

const SEMANTIC_TOKENS = new Set([
  "bg-base",
  "bg-weak",
  "bg-strong",
  "surface-1",
  "surface-2",
  "surface-3",
  "surface-4",
  "surface-hover",
  "surface-press",
  "surface-selected",
  "surface-inverse",
  "text-strong",
  "text-base",
  "text-weak",
  "text-weaker",
  "text-muted",
  "text-faint",
  "text-chrome",
  "text-on-accent",
  "text-interactive",
  "icon-strong",
  "icon-base",
  "icon-weak",
  "icon-weaker",
  "icon-on-accent",
  "border-strong",
  "border-base",
  "border-weak",
  "border-focus",
  "accent",
  "accent-hover",
  "accent-subtle",
  "status-success",
  "status-warning",
  "status-danger",
  "status-info",
  "status-success-bg",
  "status-warning-bg",
  "status-danger-bg",
  "status-info-bg",
  "status-danger-strong",
])

function assertSemanticColors(tree, ui) {
  for (const node of allNodes(tree)) {
    if (node.kind === "hex") assert.fail("ui.hex must not be used")
    for (const key of ["color", "fill", "border", "hover", "press", "outline"]) {
      const value = node.props ? node.props[key] : undefined
      if (value === undefined) continue
      assert.equal(typeof value, "string", `${node.kind}.${key} should be a string`)
      assert.ok(!value.startsWith("#"), `${node.kind}.${key} must not be a hex color: ${value}`)
      assert.ok(SEMANTIC_TOKENS.has(value), `${node.kind}.${key} is not a semantic token: ${value}`)
    }
  }
  assert.equal(ui.calls.filter((call) => call.kind === "hex").length, 0, "ui.hex was called")
}

const loaded = loadShellView()
const { api, ui } = loaded

test("exports the integration surface", () => {
  assert.equal(typeof api.sameTarget, "function")
  assert.equal(typeof api.statusLabel, "function")
  assert.equal(typeof api.renderSidebar, "function")
  assert.equal(typeof api.renderMission, "function")
  assert.equal(typeof api.renderTitlebar, "function")
  assert.equal(typeof api.needsCount, "function")
})

test("sameTarget compares repo, id and who only", () => {
  const a = { repo: "repo-a", id: "BP-1", who: "worker" }
  assert.equal(api.sameTarget(a, { ...a }), true)
  assert.equal(api.sameTarget(a, { ...a, repo: "repo-b" }), false)
  assert.equal(api.sameTarget(a, { ...a, id: "BP-2" }), false)
  assert.equal(api.sameTarget(a, { ...a, who: "reviewer" }), false)
  assert.equal(api.sameTarget(a, undefined), false)
  assert.equal(api.sameTarget(undefined, a), false)
  assert.equal(api.sameTarget(undefined, undefined), false)
})

test("statusLabel covers coordinator and task states", () => {
  const coord = (status) => api.statusLabel(coordinator({ status }))
  assert.equal(coord("blocked"), "Blocked at a prompt")
  assert.equal(coord("gone"), "Gone")
  assert.equal(coord("working"), "Working")
  assert.equal(coord("idle"), "Idle")
  assert.equal(coord("unknown"), "Not known")
  assert.equal(coord("mystery"), "Mystery")

  const taskStatus = (status) => api.statusLabel(task({ status }))
  assert.equal(taskStatus("needs"), "Needs you")
  assert.equal(taskStatus("stopped"), "Stopped")
  assert.equal(taskStatus("ready"), "Ready to accept")
  assert.equal(taskStatus("finished"), "Finished")
  assert.equal(taskStatus("review"), "In review")
  assert.equal(taskStatus("working"), "Working")
  assert.equal(taskStatus("triage"), "Coordinator on it")
  assert.equal(taskStatus("todo"), "Queued")
  assert.equal(taskStatus("done"), "Done")
  assert.equal(taskStatus("dropped"), "Dropped")
  assert.equal(taskStatus("waiting"), "Waiting")
  assert.equal(taskStatus(""), "Unknown")
})

test("needsCount counts items in the needs group", () => {
  const items = [
    task({ id: "BP-1", group: "needs", status: "needs" }),
    task({ id: "BP-2", group: "needs", status: "ready" }),
    coordinator({ id: "c1", group: "needs", status: "blocked" }),
    task({ id: "BP-3", group: "active", status: "working" }),
    task({ id: "BP-4", group: "done", status: "done" }),
  ]
  assert.equal(api.needsCount({ items }), 3)
  assert.equal(api.needsCount({ items: [] }), 0)
})

test("sidebar without config shows setup message, no rows and a disabled refresh", () => {
  const view = makeView()
  const actions = makeActions()
  const tree = api.renderSidebar(
    view,
    makeState({
      configured: false,
      items: [task({ id: "BP-1", group: "needs", status: "needs" })],
      sections: [makeSection("repo-a/c1", "repo-a", { tasks: [task({ id: "BP-1", group: "needs", status: "needs" })] })],
    }),
    actions,
  )
  assert.ok(tree)
  assert.ok(hasString(tree, "Bullpen"))
  assert.ok(hasString(tree, "Set the Bullpen HTTPS origin in plugin options"))
  assert.equal(rowsByPrefix(tree, "row:").length, 0)
  assert.equal(allNodes(tree).filter((node) => node.kind === "collapsible").length, 0)
  const refresh = buttonByText(tree, "Refresh")
  assert.equal(refresh.props.disabled, true)
  assert.ok(tree.props.role === "region")
  assert.equal(tree.props.label, "Bullpen")
})

test("sidebar shows configured error message in an alert and keeps refresh available", () => {
  const view = makeView()
  const actions = makeActions()
  const tree = api.renderSidebar(
    view,
    makeState({ configured: true, error: "Could not reach https://bullpen.example" }),
    actions,
  )
  assert.ok(hasString(tree, "Could not reach https://bullpen.example"))
  const alert = allNodes(tree).find((node) => node.props && node.props.role === "alert")
  assert.ok(alert, "expected an alert container")
  const refresh = buttonByText(tree, "Refresh")
  assert.equal(refresh.props.disabled, false)
  assert.ok(refresh.props.onPress)
  refresh.props.onPress(undefined)
  assert.equal(actions.named("refresh").length, 1)
})

test("sidebar loading state disables refresh and shows loading text", () => {
  const view = makeView()
  const actions = makeActions()
  const tree = api.renderSidebar(view, makeState({ loading: true, items: [], sections: [] }), actions)
  assert.ok(hasString(tree, "Loading…"))
  const refresh = buttonByText(tree, "Refresh")
  assert.equal(refresh.props.disabled, true)
  assert.equal(refresh.props.loading, true)
})

test("sidebar empty calm state says nothing needs you", () => {
  const view = makeView()
  const actions = makeActions()
  const tree = api.renderSidebar(view, makeState({ items: [], sections: [] }), actions)
  assert.ok(hasString(tree, "Nothing needs you"))
  assert.equal(rowsByPrefix(tree, "row:").length, 0)
  const next = buttonByText(tree, "Next needing you")
  assert.equal(next.props.disabled, true)
})

test("sidebar buttons call mission, openInbox, next and refresh actions", () => {
  const view = makeView()
  const actions = makeActions()
  const need = task({ id: "BP-9", group: "needs", status: "needs" })
  const tree = api.renderSidebar(
    view,
    makeState({ items: [need], sections: [makeSection("repo-a/c1", "repo-a", { tasks: [need] })] }),
    actions,
  )
  buttonByText(tree, "Mission").props.onPress(undefined)
  buttonByText(tree, "Inbox").props.onPress(undefined)
  const next = buttonByText(tree, "Next needing you")
  assert.equal(next.props.disabled, false)
  next.props.onPress(undefined)
  buttonByText(tree, "Refresh").props.onPress(undefined)
  assert.equal(actions.named("mission").length, 1)
  assert.equal(actions.named("openInbox").length, 1)
  assert.equal(actions.named("next").length, 1)
  assert.equal(actions.named("refresh").length, 1)
})

test("sidebar sections use controlled collapsible open state and toggle handler", () => {
  const view = makeView()
  const actions = makeActions()
  const coord = coordinator({ id: "c1", group: "active", status: "working" })
  const taskItem = task({ id: "BP-2", group: "active", status: "working", coordinator: "c1" })
  const sec = makeSection("repo-a/c1", "repo-a", { coordinator: coord, tasks: [taskItem] })
  const state = makeState({ items: [coord, taskItem], sections: [sec] })

  const tree = api.renderSidebar(view, state, actions)
  const collapsibles = allNodes(tree).filter((node) => node.kind === "collapsible")
  assert.equal(collapsibles.length, 1)
  assert.equal(collapsibles[0].props.open, true)
  assert.ok(collapsibles[0].props.title.includes("repo-a"))
  assert.ok(
    collapsibles[0].props.title.includes("c1") || collapsibles[0].props.title.includes(coord.title),
    "section title names the coordinator",
  )

  actions.clear()
  collapsibles[0].props.onToggle({ open: false })
  assert.deepEqual(actions.named("toggle")[0].args, ["repo-a/c1", false])
  collapsibles[0].props.onToggle(undefined)
  assert.deepEqual(actions.named("toggle")[1].args, ["repo-a/c1", false])

  const closedTree = api.renderSidebar(
    view,
    makeState({ ...state, openSections: { "repo-a/c1": false } }),
    actions,
  )
  const closed = allNodes(closedTree).find((node) => node.kind === "collapsible")
  assert.equal(closed.props.open, false)
  actions.clear()
  closed.props.onToggle({ open: true })
  assert.deepEqual(actions.named("toggle")[0].args, ["repo-a/c1", true])
  closed.props.onToggle(undefined)
  assert.deepEqual(actions.named("toggle")[1].args, ["repo-a/c1", true])
})

test("selecting a row passes the exact item and selected state distinguishes repo and who", () => {
  const view = makeView()
  const actions = makeActions()
  const aWorker = task({ repo: "repo-a", id: "BP-1", who: "worker", title: "Repo A worker" })
  const bWorker = task({ repo: "repo-b", id: "BP-1", who: "worker", root: "/src/repo-b", worktree: "/wt/repo-b/BP-1", title: "Repo B worker" })
  const aReviewer = task({ repo: "repo-a", id: "BP-1", who: "reviewer", title: "Repo A reviewer" })
  const sections = [
    makeSection("repo-a/c1", "repo-a", { tasks: [aWorker, aReviewer] }),
    makeSection("repo-b/c1", "repo-b", { tasks: [bWorker] }),
  ]
  const state = makeState({
    items: [aWorker, aReviewer, bWorker],
    sections,
    current: { repo: "repo-a", id: "BP-1", who: "worker" },
  })
  const tree = api.renderSidebar(view, state, actions)
  const rows = rowsByPrefix(tree, "row:")
  assert.equal(rows.length, 3)
  const keys = rows.map((row) => row.props.key)
  assert.equal(new Set(keys).size, 3)
  for (const item of [aWorker, bWorker, aReviewer]) {
    assert.ok(keys.some((key) => key.includes(item.repo) && key.includes(item.id) && key.includes(item.who)))
  }
  const selected = rows.filter((row) => row.props.selected === true)
  assert.equal(selected.length, 1)
  assert.ok(selected[0].props.key.includes("repo-a/BP-1/worker"))

  const city = rows.find((row) => row.props.key.includes("repo-b/BP-1/worker"))
  assert.ok(city)
  assert.equal(city.props.selected, false)
  city.props.onPress(undefined)
  assert.equal(actions.named("select").length, 1)
  assert.deepEqual(actions.named("select")[0].args[0], bWorker)
})

test("task rows show repo/id/title/status/coordinator and accessible help including worktree and root", () => {
  const view = makeView()
  const actions = makeActions()
  const item = task({
    repo: "repo-a",
    id: "BP-7",
    who: "reviewer",
    title: "Review the patch",
    root: "/src/repo-a",
    worktree: "/wt/repo-a/BP-7",
    group: "needs",
    status: "needs",
    coordinator: "c9",
  })
  const sec = makeSection("repo-a/c1", "repo-a", { tasks: [item], needsCount: 1 })
  const tree = api.renderSidebar(view, makeState({ items: [item], sections: [sec] }), actions)
  const row = rowsByPrefix(tree, "row:")[0]
  assert.ok(row)
  assert.equal(row.props.role, "button")
  assert.equal(row.props.focusable, true)
  assert.ok(row.props.label.includes("repo-a"))
  assert.ok(row.props.label.includes("BP-7"))
  assert.ok(row.props.label.includes("Review the patch"))
  assert.ok(row.props.label.includes("Needs you"))
  assert.ok(row.props.label.includes("reviewer"))
  assert.ok(row.props.help.includes("repo-a/BP-7"))
  assert.ok(row.props.help.includes("Needs you"))
  assert.ok(row.props.help.includes("/wt/repo-a/BP-7"))
  assert.ok(row.props.help.includes("/src/repo-a"))
  const visible = nodeText(row)
  assert.ok(visible.includes("BP-7"))
  assert.ok(visible.includes("Review the patch"))
  assert.ok(visible.includes("Needs you"))
  assert.ok(visible.includes("c9"))
})

test("status styling uses semantic warning, danger, success and weak colors", () => {
  const view = makeView()
  const actions = makeActions()
  const items = [
    task({ id: "BP-1", group: "needs", status: "needs", title: "Needs" }),
    task({ id: "BP-2", group: "needs", status: "stopped", title: "Stopped" }),
    task({ id: "BP-3", group: "needs", status: "ready", title: "Ready" }),
    task({ id: "BP-4", group: "needs", status: "finished", title: "Finished" }),
    task({ id: "BP-5", group: "active", status: "working", title: "Working" }),
  ]
  const sec = makeSection("repo-a/c1", "repo-a", { tasks: items })
  const tree = api.renderSidebar(view, makeState({ items, sections: [sec] }), actions)
  const rows = rowsByPrefix(tree, "row:")
  const byId = (id) => rows.find((row) => nodeText(row).includes(id))
  assert.equal(byId("BP-1").props.color, "status-warning")
  assert.equal(byId("BP-2").props.color, "status-danger")
  assert.equal(byId("BP-3").props.color, "status-success")
  assert.equal(byId("BP-4").props.color, "status-success")
  assert.equal(byId("BP-5").props.color, "text-weak")
  const badgeFor = (id) => allNodes(byId(id)).find((node) => node.kind === "badge")
  assert.equal(badgeFor("BP-1").props.variant, "warning")
  assert.equal(badgeFor("BP-2").props.variant, "danger")
  assert.equal(badgeFor("BP-3").props.variant, "success")
  assert.equal(badgeFor("BP-5").props.variant, "subtle")
})

test("coordinator blocked headers show state and needs counts; quiet sections are bounded and labelled", () => {
  const view = makeView()
  const actions = makeActions()
  const blocked = coordinator({ id: "c1", group: "needs", status: "blocked", title: "Lead coordinator" })
  const needsTask = task({ id: "BP-2", group: "needs", status: "needs", coordinator: "c1" })
  const activeTask = task({ id: "BP-3", group: "active", status: "working", coordinator: "c1" })
  const sec = makeSection("repo-a/c1", "repo-a", {
    coordinator: blocked,
    tasks: [needsTask, activeTask],
    needsCount: 2,
  })
  const gone = coordinator({ id: "c2", group: "active", status: "gone", title: "Gone coordinator" })
  const quietSec = makeSection("repo-a/c2", "repo-a", { coordinator: gone, tasks: [], done: [], quiet: true })
  const tree = api.renderSidebar(
    view,
    makeState({ items: [blocked, needsTask, activeTask, gone], sections: [sec, quietSec] }),
    actions,
  )
  const collapsibles = allNodes(tree).filter((node) => node.kind === "collapsible")
  assert.equal(collapsibles.length, 2)
  assert.ok(collapsibles[0].props.badge.includes("Blocked at a prompt"))
  assert.ok(collapsibles[0].props.badge.includes("2 need you"))
  assert.ok(collapsibles[0].props.title.includes("repo-a"))
  assert.ok(collapsibles[0].props.title.includes("Lead coordinator") || collapsibles[0].props.title.includes("c1"))
  assert.ok(collapsibles[1].props.badge.includes("Gone"))
  assert.ok(collapsibles[1].props.badge.includes("Quiet"))
  assert.ok(hasString(collapsibles[1], "Quiet"))
})

test("sidebar list rendering is bounded for large task and done fixtures", () => {
  const view = makeView()
  const actions = makeActions()

  const manyTasks = Array.from({ length: 250 }, (_, index) =>
    task({ id: `BP-${index + 1}`, group: "active", status: "working", title: `Task ${index + 1}` }),
  )
  const taskSection = makeSection("repo-a/c1", "repo-a", { tasks: manyTasks })
  const taskTree = api.renderSidebar(
    view,
    makeState({ items: manyTasks, sections: [taskSection] }),
    actions,
  )
  assert.equal(rowsByPrefix(taskTree, "row:").length, 200)
  assert.ok(hasString(taskTree, "and 50 more"))

  const manyDone = Array.from({ length: 250 }, (_, index) =>
    task({ id: `BP-done-${index + 1}`, group: "done", status: "done", title: `Done ${index + 1}` }),
  )
  const doneSection = makeSection("repo-b/c1", "repo-b", { tasks: [], done: manyDone })
  const doneTree = api.renderSidebar(
    view,
    makeState({ items: manyDone, sections: [doneSection] }),
    actions,
  )
  assert.equal(rowsByPrefix(doneTree, "done-row:").length, 200)
  assert.equal(rowsByPrefix(doneTree, "row:").length, 0)
  assert.ok(hasString(doneTree, "Done (250)"))
  assert.ok(hasString(doneTree, "and 50 more"))
})

test("mission shows missing config and error/loading states with controls", () => {
  const view = makeView()
  const actions = makeActions()
  const missing = api.renderMission(view, makeState({ configured: false }), actions)
  assert.ok(hasString(missing, "Set the Bullpen HTTPS origin in plugin options"))
  assert.equal(findButtons(missing).find((b) => b.props.text === "Refresh").props.disabled, true)
  assert.equal(findButtons(missing).find((b) => b.props.text === "Next needing you").props.disabled, true)

  const errored = api.renderMission(view, makeState({ error: "Timeout contacting Bullpen" }), actions)
  assert.ok(hasString(errored, "Timeout contacting Bullpen"))
  assert.ok(allNodes(errored).some((node) => node.props && node.props.role === "alert"))
  const refresh = findButtons(errored).find((b) => b.props.text === "Refresh")
  assert.equal(refresh.props.disabled, false)
  refresh.props.onPress(undefined)
  assert.equal(actions.named("refresh").length, 1)

  const loading = api.renderMission(view, makeState({ loading: true }), actions)
  assert.ok(hasString(loading, "Loading…"))
})

test("mission inbox orders needs and stopped, then ready and finished, then blocked coordinators", () => {
  const view = makeView()
  const actions = makeActions()
  const blockedCoord = coordinator({ id: "c1", group: "needs", status: "blocked" })
  const ready = task({ repo: "repo-a", id: "BP-ready", group: "needs", status: "ready" })
  const needs = task({ repo: "repo-b", id: "BP-needs", group: "needs", status: "needs" })
  const finished = task({ repo: "repo-b", id: "BP-finished", group: "needs", status: "finished" })
  const stopped = task({ repo: "repo-a", id: "BP-stopped", group: "needs", status: "stopped" })
  const active = task({ repo: "repo-a", id: "BP-active", group: "active", status: "working", coordinator: "c1" })
  const items = [blockedCoord, ready, needs, finished, stopped, active]
  const sections = [
    makeSection("repo-a/c1", "repo-a", {
      coordinator: blockedCoord,
      tasks: [stopped, ready, active],
      done: [task({ repo: "repo-a", id: "BP-done", group: "done", status: "done" })],
    }),
  ]
  const state = makeState({ items, sections })
  const tree = api.renderMission(view, state, actions)
  assert.ok(hasString(tree, "Mission"))
  assert.ok(hasString(tree, "Inbox"))
  assert.ok(hasString(tree, "Repositories"))
  assert.ok(hasString(tree, "needs"))
  assert.ok(hasString(tree, "2 repositories"))
  assert.ok(hasString(tree, "Done (1)"))

  const inboxRows = rowsByPrefix(tree, "inbox:")
  const order = inboxRows.map((row) => nodeText(row))
  assert.equal(inboxRows.length, 5)
  assert.ok(order[0].includes("BP-needs"))
  assert.ok(order[1].includes("BP-stopped"))
  assert.ok(order[2].includes("BP-ready"))
  assert.ok(order[3].includes("BP-finished"))
  assert.ok(order[4].includes("c1"))
  for (const row of inboxRows) {
    assert.ok(row.props.label.includes("·"))
    assert.ok(row.props.help)
    assert.equal(row.props.role, "button")
  }
  assert.ok(nodeText(inboxRows[0]).includes("repo-b"))

  actions.clear()
  inboxRows[0].props.onPress(undefined)
  assert.equal(actions.named("select").length, 1)
  assert.deepEqual(actions.named("select")[0].args[0], needs)

  const missionWeb = findButtons(tree).find((button) => /Mission web/i.test(`${button.props.text || ""} ${button.props.label || ""}`))
  assert.ok(missionWeb)
  missionWeb.props.onPress(undefined)
  assert.equal(actions.named("mission").length, 1)
  const next = findButtons(tree).find((button) => button.props.text === "Next needing you")
  assert.equal(next.props.disabled, false)
  next.props.onPress(undefined)
  assert.equal(actions.named("next").length, 1)
})

test("mission inbox orders same-rank needs oldest waiting first", () => {
  const view = makeView()
  const actions = makeActions()
  const newer = task({ id: "BP-new", group: "needs", status: "needs" })
  const older = task({ id: "BP-old", group: "needs", status: "needs" })
  Object.defineProperty(newer, "__bullpenWaitMs", { value: 2000, enumerable: false })
  Object.defineProperty(older, "__bullpenWaitMs", { value: 1000, enumerable: false })
  const tree = api.renderMission(view, makeState({ items: [newer, older], sections: [] }), actions)
  const rows = rowsByPrefix(tree, "inbox:").map((row) => nodeText(row))
  assert.equal(rows.length, 2)
  assert.ok(rows[0].includes("BP-old"))
  assert.ok(rows[1].includes("BP-new"))
})

test("mission shows active tasks and done counts in repository sections", () => {
  const view = makeView()
  const actions = makeActions()
  const coord = coordinator({ id: "c1", group: "active", status: "working" })
  const active = task({ repo: "repo-a", id: "BP-5", group: "active", status: "working", title: "Active task", coordinator: "c1" })
  const done = task({ repo: "repo-a", id: "BP-6", group: "done", status: "done", title: "Done task", coordinator: "c1" })
  const sec = makeSection("repo-a/c1", "repo-a", { coordinator: coord, tasks: [active], done: [done] })
  const tree = api.renderMission(view, makeState({ items: [coord, active, done], sections: [sec] }), actions)
  const cards = rowsByPrefix(tree, "card-row:")
  assert.ok(cards.length >= 2)
  const activeRow = cards.find((row) => nodeText(row).includes("Active task"))
  assert.ok(activeRow)
  actions.clear()
  activeRow.props.onPress(undefined)
  assert.deepEqual(actions.named("select")[0].args[0], active)
  assert.ok(hasString(tree, "Done (1)"))
  const collapsible = allNodes(tree).find((node) => node.kind === "collapsible")
  assert.ok(collapsible)
  assert.ok(collapsible.props.title.includes("repo-a"))
  assert.equal(collapsible.props.open, true)
  collapsible.props.onToggle({ open: false })
  assert.deepEqual(actions.named("toggle")[0].args, ["repo-a/c1", false])
})

test("mission bounded inbox caps rows and reports the remainder", () => {
  const view = makeView()
  const actions = makeActions()
  const items = Array.from({ length: 230 }, (_, index) =>
    task({ id: `BP-${index + 1}`, repo: "repo-a", group: "needs", status: "needs" }),
  )
  const tree = api.renderMission(view, makeState({ items, sections: [] }), actions)
  assert.equal(rowsByPrefix(tree, "inbox:").length, 200)
  assert.ok(hasString(tree, "and 30 more"))
})

test("titlebar shows the needs count when configured and hides when unconfigured", () => {
  assert.equal(api.renderTitlebar(makeState({ configured: false })), null)

  const needs = [
    task({ id: "BP-1", group: "needs", status: "needs" }),
    task({ id: "BP-2", group: "needs", status: "ready" }),
    coordinator({ id: "c1", group: "needs", status: "blocked" }),
  ]
  const three = api.renderTitlebar(makeState({ items: needs }))
  assert.equal(three.label, "3")
  assert.equal(three.title, "Bullpen: 3 items need attention")
  assert.equal(three.icon, "notifications")

  const one = api.renderTitlebar(
    makeState({ items: [task({ id: "BP-1", group: "needs", status: "stopped" })] }),
  )
  assert.equal(one.label, "1")
  assert.equal(one.title, "Bullpen: 1 item needs attention")

  const zero = api.renderTitlebar(makeState({ items: [] }))
  assert.equal(zero.label, "0")
  assert.equal(zero.title, "Bullpen: nothing needs attention")
})

test("summaries tally amber, red and green without double counting", () => {
  const view = makeView()
  const actions = makeActions()
  const items = [
    task({ id: "BP-1", group: "needs", status: "needs" }),
    task({ id: "BP-2", group: "needs", status: "stopped" }),
    task({ id: "BP-3", group: "needs", status: "ready" }),
    task({ id: "BP-4", group: "needs", status: "finished" }),
    coordinator({ id: "c1", group: "needs", status: "blocked" }),
    task({ id: "BP-5", group: "active", status: "working" }),
  ]
  const state = makeState({ items, sections: [] })
  const sidebar = api.renderSidebar(view, state, actions)
  const mission = api.renderMission(view, state, actions)
  for (const tree of [sidebar, mission]) {
    const summary = collectStrings(tree).find((s) => s.includes("need you") && s.includes("stopped"))
    assert.ok(summary, "summary present")
    assert.equal(summary, "2 need you · 1 stopped · 2 ready · 1 running · 1 repo")
  }
})

test("all rendered props use semantic tokens rather than hex colors", () => {
  const view = makeView()
  const actions = makeActions()
  const coord = coordinator({ id: "c1", group: "needs", status: "blocked" })
  const need = task({ id: "BP-1", group: "needs", status: "needs" })
  const active = task({ id: "BP-2", group: "active", status: "working" })
  const ready = task({ id: "BP-3", group: "needs", status: "ready" })
  const sec = makeSection("repo-a/c1", "repo-a", { coordinator: coord, tasks: [need, active, ready] })
  const state = makeState({ items: [coord, need, active, ready], sections: [sec] })

  const sidebar = api.renderSidebar(view, state, actions)
  const mission = api.renderMission(view, state, actions)
  const unconfigured = api.renderSidebar(view, makeState({ configured: false }), actions)
  for (const tree of [sidebar, mission, unconfigured]) {
    assertSemanticColors(tree, ui)
  }
  assert.ok(!JSON.stringify(sidebar).match(/#[0-9a-fA-F]{3,8}/), "sidebar tree has no hex color")
  assert.ok(!JSON.stringify(mission).match(/#[0-9a-fA-F]{3,8}/), "mission tree has no hex color")
})

test("sidebar and mission do not mutate state or inputs", () => {
  const view = makeView()
  const actions = makeActions()
  const items = [task({ id: "BP-1", group: "needs", status: "needs" })]
  const sections = [makeSection("repo-a/c1", "repo-a", { tasks: items })]
  const state = makeState({ items, sections, openSections: { "repo-a/c1": false } })
  const snapshot = JSON.stringify(state)
  const itemsRef = state.items
  const sectionsRef = state.sections
  api.renderSidebar(view, state, actions)
  api.renderMission(view, state, actions)
  assert.equal(JSON.stringify(state), snapshot)
  assert.equal(state.items, itemsRef)
  assert.equal(state.sections, sectionsRef)
  assert.equal(state.openSections["repo-a/c1"], false)
})
