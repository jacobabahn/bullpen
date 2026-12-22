"use strict"

const test = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")
const ts = require("typescript")

const GUI_DIR = path.resolve(__dirname, "..", "gui")

function loadTsModule(filename) {
  const full = path.join(GUI_DIR, filename)
  const source = fs.readFileSync(full, "utf8")
  const js = ts.transpileModule(source, {
    fileName: full,
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2021,
      esModuleInterop: true,
    },
  }).outputText
  const module = { exports: {} }
  const shim = (id) => {
    if (id === "./shared") return {}
    throw new Error(`unexpected runtime require("${id}") in ${filename}`)
  }
  const run = new Function("exports", "require", "module", "__filename", "__dirname", js)
  run(module.exports, shim, module, full, GUI_DIR)
  return module.exports
}

const F = loadTsModule("shell-fleet.ts")

function deepFreeze(value) {
  if (value && typeof value === "object") {
    Object.freeze(value)
    for (const key of Object.keys(value)) deepFreeze(value[key])
  }
  return value
}

function makeFixture() {
  return {
    chief: { id: "chief", state: "idle" },
    extra: "ignored",
    repos: [
      {
        name: "bullpen",
        root: "/work/bullpen",
        dir: "/state/bullpen",
        origin: "https://evil.example",
        running: { now: 2, max: 3, queued: 1 },
        broken: ["BP-99.json", 123, null],
        coordinators: [
          { id: "c1", word: "working", state: "busy", text: "", group: "active", block: "pane-a" },
          {
            id: "c2",
            word: "blocked",
            state: "waiting",
            text: "Waiting on test results",
            group: "needs",
            block: "pane-b",
          },
        ],
        tasks: [
          {
            mark: "x",
            words: "words ignored",
            group: "needs",
            task: {
              id: "BP-1",
              title: "Fix parser",
              status: "needs",
              coordinator: "c1",
              worktree: ".worktrees/BP-1",
            },
            confirm: {
              accept: null,
              drop: { ask: "Drop BP-1?", risky: false },
              force: { ask: "Drop anyway?", risky: true },
            },
          },
          {
            group: "needs",
            task: { id: "BP-2", title: "", status: "ready", coordinator: "c1", worktree: "" },
            confirm: { accept: { ask: "Accept BP-2?", risky: true }, drop: null, force: null },
          },
          { group: "needs", task: { id: "BP-3", title: "Stopped task", status: "stopped", coordinator: "c1" } },
          { group: "needs", task: { id: "BP-4", title: "Finished task", status: "finished", coordinator: "c2" } },
          { group: "active", task: { id: "BP-5", title: "Working task", status: "working", coordinator: "c1" } },
          { group: "active", task: { id: "BP-6", title: "Review task", status: "review", coordinator: "c1" } },
          { group: "active", task: { id: "BP-7", title: "Queued task", status: "todo", coordinator: "c-missing" } },
          { group: "active", task: { id: "BP-11", title: "Triage task", status: "triage", coordinator: "c2" } },
          { group: "done", task: { id: "BP-8", title: "Done task", status: "done", coordinator: "c2" } },
          { group: "done", task: { id: "BP-9", title: "Dropped task", status: "dropped", coordinator: "c1" } },
          {
            group: "active",
            task: { id: "BP-1", title: "Duplicate BP-1", status: "working", coordinator: "c1" },
          },
        ],
      },
      {
        name: "shop",
        root: "/work/shop",
        dir: "/state/shop",
        running: { now: 1, max: 2, queued: 0 },
        coordinators: [{ id: "c1", word: "blocked", state: "blocked", text: "Picker prompt", group: "needs" }],
        tasks: [
          {
            group: "active",
            task: {
              id: "BP-1",
              title: "Shop task",
              status: "working",
              coordinator: "c1",
              worktree: ".worktrees/BP-1",
            },
          },
          {
            group: "needs",
            task: { id: "BP-2", title: "Shop ready", status: "finished", coordinator: "nope" },
            confirm: { accept: { ask: "Close it?", risky: false }, drop: null, force: null },
          },
          { group: "needs", task: { id: "BP-10", title: "Shop needs", status: "needs", coordinator: "c1" } },
        ],
      },
      {
        name: "loose",
        root: "/work/loose",
        dir: "/state/loose",
        running: { now: 1, max: 2 },
        coordinators: [],
        tasks: [
          { group: "active", task: { id: "LO-1", title: "Loose todo", status: "todo" } },
          { group: "done", task: { id: "LO-2", title: "Loose done", status: "done", coordinator: "" } },
        ],
      },
      {
        name: "oldmill",
        root: "/work/oldmill",
        dir: "/state/oldmill",
        coordinators: [{ id: "c6", word: "gone", state: "done", text: "Gone away", group: "active" }],
        tasks: [{ group: "active", task: { id: "OM-1", title: "Old todo", status: "todo", coordinator: "c6" } }],
      },
      {
        name: "millpond",
        root: "/work/millpond",
        dir: "/state/millpond",
        coordinators: [{ id: "c2", word: "gone", state: "done", text: "", group: "active" }],
        tasks: [{ group: "needs", task: { id: "MP-1", title: "Ready after gone", status: "ready", coordinator: "c2" } }],
      },
    ],
  }
}

function itemAt(model, repo, id, kind = "task") {
  const found = model.items.find((item) => item.repo === repo && item.id === id && item.kind === kind)
  assert.ok(found, `missing ${kind} ${repo}/${id}`)
  return found
}

function target(item) {
  return { repo: item.repo, id: item.id, who: item.who }
}

test("parseFleet rejects error payloads and malformed responses", () => {
  assert.throws(
    () => F.parseFleet({ repos: [], error: "state folder unreadable" }),
    (error) => error instanceof Error && error.message === "state folder unreadable",
  )
  for (const payload of [null, undefined, [], "nope", {}, { repos: null }, { repos: {} }, { repos: "x" }]) {
    assert.throws(
      () => F.parseFleet(payload),
      (error) => error instanceof Error && error.message === "Invalid fleet response",
    )
  }
  const empty = F.parseFleet({ repos: [], error: "" })
  assert.deepEqual(empty.items, [])
  assert.deepEqual(empty.sections, [])
  assert.deepEqual(empty.repos, [])
  assert.deepEqual(empty.counts, {
    needs: 0,
    active: 0,
    done: 0,
    ready: 0,
    stopped: 0,
    running: 0,
    blocked: 0,
    repos: 0,
  })
  assert.equal(F.parseFleet({ repos: [], error: 42 }).repos.length, 0)
})

test("parseFleet reads repo metadata tolerantly and only valid running/broken values", () => {
  const model = F.parseFleet({
    repos: [
      { name: "bare" },
      { name: "withdir", dir: "/state/withdir" },
      {
        name: "badrunning",
        root: "/work/bad",
        dir: "/state/bad",
        running: { now: 1, max: 2, queued: Number.NaN },
        broken: ["a", 2, null, "b"],
        coordinators: "not an array",
        tasks: null,
      },
      { name: "nullrunning", running: null },
      null,
      "nope",
    ],
  })
  assert.equal(model.repos.length, 4)
  assert.deepEqual(model.repos[0], { name: "bare", root: "", dir: "", broken: [] })
  assert.equal("running" in model.repos[0], false)
  assert.deepEqual(model.repos[1], { name: "withdir", root: "/state/withdir", dir: "/state/withdir", broken: [] })
  assert.deepEqual(model.repos[2], { name: "badrunning", root: "/work/bad", dir: "/state/bad", broken: ["a", "b"] })
  assert.equal("running" in model.repos[2], false)
  assert.equal("running" in model.repos[3], false)
  assert.equal(model.counts.repos, 4)
})

test("parseFleet parses the real-shape fleet fixture without mutating the input", () => {
  const fixture = deepFreeze(makeFixture())
  const before = JSON.stringify(fixture)
  const model = F.parseFleet(fixture)
  assert.equal(JSON.stringify(fixture), before)

  assert.deepEqual(model.repos, [
    {
      name: "bullpen",
      root: "/work/bullpen",
      dir: "/state/bullpen",
      running: { now: 2, max: 3, queued: 1 },
      broken: ["BP-99.json"],
    },
    {
      name: "shop",
      root: "/work/shop",
      dir: "/state/shop",
      running: { now: 1, max: 2, queued: 0 },
      broken: [],
    },
    { name: "loose", root: "/work/loose", dir: "/state/loose", broken: [] },
    { name: "oldmill", root: "/work/oldmill", dir: "/state/oldmill", broken: [] },
    { name: "millpond", root: "/work/millpond", dir: "/state/millpond", broken: [] },
  ])
  assert.equal("running" in model.repos[2], false)

  assert.equal(model.items.length, 22)
  assert.deepEqual(
    model.items.map((item) => `${item.kind}:${item.repo}:${item.id}:${item.who}`),
    [
      "coordinator:bullpen:c1:worker",
      "coordinator:bullpen:c2:worker",
      "task:bullpen:BP-1:worker",
      "task:bullpen:BP-2:worker",
      "task:bullpen:BP-3:worker",
      "task:bullpen:BP-4:worker",
      "task:bullpen:BP-5:worker",
      "task:bullpen:BP-6:worker",
      "task:bullpen:BP-7:worker",
      "task:bullpen:BP-11:worker",
      "task:bullpen:BP-8:worker",
      "task:bullpen:BP-9:worker",
      "coordinator:shop:c1:worker",
      "task:shop:BP-1:worker",
      "task:shop:BP-2:worker",
      "task:shop:BP-10:worker",
      "task:loose:LO-1:worker",
      "task:loose:LO-2:worker",
      "coordinator:oldmill:c6:worker",
      "task:oldmill:OM-1:worker",
      "coordinator:millpond:c2:worker",
      "task:millpond:MP-1:worker",
    ],
  )

  const bp1s = model.items.filter((item) => item.id === "BP-1" && item.kind === "task")
  assert.deepEqual(
    bp1s.map((item) => `${item.repo}:${item.title}`),
    ["bullpen:Fix parser", "shop:Shop task"],
  )
  const c1s = model.items.filter((item) => item.kind === "coordinator" && item.id === "c1")
  assert.deepEqual(
    c1s.map((item) => item.repo),
    ["bullpen", "shop"],
  )
  for (const item of model.items) {
    assert.equal("origin" in item, false)
    assert.equal(item.who, "worker")
  }

  const bullpenC1 = itemAt(model, "bullpen", "c1", "coordinator")
  assert.deepEqual(bullpenC1, {
    kind: "coordinator",
    repo: "bullpen",
    id: "c1",
    who: "worker",
    root: "/work/bullpen",
    title: "Coordinator",
    group: "active",
    status: "working",
  })
  assert.equal("worktree" in bullpenC1, false)
  assert.equal("confirm" in bullpenC1, false)
  assert.equal("coordinator" in bullpenC1, false)

  const bullpenC2 = itemAt(model, "bullpen", "c2", "coordinator")
  assert.deepEqual(bullpenC2, {
    kind: "coordinator",
    repo: "bullpen",
    id: "c2",
    who: "worker",
    root: "/work/bullpen",
    title: "Waiting on test results",
    group: "needs",
    status: "blocked",
    atPrompt: true,
  })

  const bp1 = model.items.find((item) => item.kind === "task" && item.repo === "bullpen" && item.id === "BP-1")
  assert.deepEqual(bp1, {
    kind: "task",
    repo: "bullpen",
    id: "BP-1",
    who: "worker",
    root: "/work/bullpen",
    worktree: ".worktrees/BP-1",
    title: "Fix parser",
    group: "needs",
    status: "needs",
    coordinator: "c1",
    confirm: {
      accept: null,
      drop: { ask: "Drop BP-1?", risky: false },
      force: { ask: "Drop anyway?", risky: true },
    },
  })

  const bp2 = itemAt(model, "bullpen", "BP-2")
  assert.equal(bp2.title, "BP-2")
  assert.equal("worktree" in bp2, false)
  assert.deepEqual(bp2.confirm, {
    accept: { ask: "Accept BP-2?", risky: true },
    drop: null,
    force: null,
  })

  assert.deepEqual(model.counts, {
    needs: 9,
    active: 10,
    done: 3,
    ready: 4,
    stopped: 1,
    running: 3,
    blocked: 2,
    repos: 5,
  })
})

test("parseFleet derives coordinator groups, statuses, and titles", () => {
  const model = F.parseFleet({
    repos: [
      {
        name: "r",
        root: "/r",
        coordinators: [
          { id: "c1", word: "blocked", text: "", group: "needs" },
          { id: "c2", word: "blocked", text: "Prompt text" },
          { id: "c3", state: "blocked" },
          { id: "c4", word: "idle", state: "ignored", text: "Idle text" },
          { id: "c5" },
          { id: "c6", word: "gone", group: "bogus", text: "   " },
          { id: "c7", word: "blocked", group: "active", text: "Override" },
        ],
        tasks: [],
      },
    ],
  })
  const byId = Object.fromEntries(model.items.map((item) => [item.id, item]))
  assert.deepEqual(
    [byId.c1.group, byId.c1.status, byId.c1.title],
    ["needs", "blocked", "Coordinator"],
  )
  assert.deepEqual([byId.c2.group, byId.c2.status, byId.c2.title], ["needs", "blocked", "Prompt text"])
  assert.deepEqual([byId.c3.group, byId.c3.status, byId.c3.title], ["needs", "blocked", "Coordinator"])
  assert.deepEqual([byId.c4.group, byId.c4.status, byId.c4.title], ["active", "idle", "Idle text"])
  assert.deepEqual([byId.c5.group, byId.c5.status, byId.c5.title], ["active", "unknown", "Coordinator"])
  assert.deepEqual([byId.c6.group, byId.c6.status, byId.c6.title], ["active", "gone", "Coordinator"])
  assert.deepEqual([byId.c7.group, byId.c7.status, byId.c7.title], ["active", "blocked", "Override"])
})

test("parseFleet normalizes task groups, confirmations, worktrees, and coordinators", () => {
  const model = F.parseFleet({
    repos: [
      {
        name: "r",
        root: "/r",
        dir: "/d",
        tasks: [
          {
            group: "needs",
            task: {
              id: "T-1",
              title: "",
              status: "needs",
              worktree: ".wt/T-1",
              coordinator: "c1",
            },
            confirm: {
              accept: null,
              drop: { ask: "Drop it?", risky: false },
              force: { ask: "Force?", risky: true },
            },
          },
          {
            group: "bogus",
            task: { id: "T-2", status: "stopped", worktree: "   ", coordinator: "   " },
            confirm: { accept: { ask: "Accept?", risky: true } },
          },
          { task: { id: "T-3", status: "dropped" } },
          {
            group: "weird",
            task: {
              id: "T-4",
              status: "working",
              title: "Work",
              worktree: "/wt/T-4",
              coordinator: "c2",
              confirm: { drop: null },
            },
            confirm: { drop: null },
          },
          { task: { id: "T-5", status: "finished", title: "Fin" } },
          { task: { id: "T-6", status: "done" } },
          { task: { id: "T-7", status: "ready" } },
          {
            task: {
              id: "T-8",
              status: "needs",
              confirm: { accept: { ask: "Task confirm", risky: false } },
            },
          },
          {
            entry: true,
            task: {
              id: "T-9",
              status: "needs",
              confirm: { accept: { ask: "Task confirm", risky: false } },
            },
            confirm: { drop: null },
          },
          { group: "needs" },
          null,
        ],
      },
    ],
  })
  const byId = Object.fromEntries(model.items.map((item) => [item.id, item]))
  assert.deepEqual(byId["T-1"], {
    kind: "task",
    repo: "r",
    id: "T-1",
    who: "worker",
    root: "/r",
    title: "T-1",
    group: "needs",
    status: "needs",
    worktree: ".wt/T-1",
    coordinator: "c1",
    confirm: {
      accept: null,
      drop: { ask: "Drop it?", risky: false },
      force: { ask: "Force?", risky: true },
    },
  })
  assert.deepEqual(byId["T-2"], {
    kind: "task",
    repo: "r",
    id: "T-2",
    who: "worker",
    root: "/r",
    title: "T-2",
    group: "needs",
    status: "stopped",
    confirm: { accept: { ask: "Accept?", risky: true } },
  })
  assert.equal("worktree" in byId["T-2"], false)
  assert.equal("coordinator" in byId["T-2"], false)
  assert.equal(byId["T-3"].group, "done")
  assert.equal(byId["T-4"].group, "active")
  assert.equal(byId["T-4"].worktree, "/wt/T-4")
  assert.equal(byId["T-4"].coordinator, "c2")
  assert.deepEqual(byId["T-4"].confirm, { drop: null })
  assert.equal(byId["T-5"].group, "needs")
  assert.equal(byId["T-6"].group, "done")
  assert.equal(byId["T-7"].group, "needs")
  assert.deepEqual(byId["T-8"].confirm, { accept: { ask: "Task confirm", risky: false } })
  assert.deepEqual(byId["T-9"].confirm, { drop: null })
  assert.equal("T-10" in byId, false)
  assert.equal(model.items.length, 9)
})

test("sectionKey is stable and distinguishes repositories and coordinators", () => {
  assert.equal(F.sectionKey("bullpen", "c1"), "bullpen/c1")
  assert.equal(F.sectionKey("bullpen", ""), "bullpen/")
  assert.equal(F.sectionKey("bullpen"), "bullpen/")
  assert.equal(F.sectionKey("bullpen", "c1"), F.sectionKey("bullpen", "c1"))
  assert.notEqual(F.sectionKey("bullpen", "c1"), F.sectionKey("shop", "c1"))
  assert.notEqual(F.sectionKey("bullpen", "c1"), F.sectionKey("bullpen", "c2"))
})

test("parseFleet builds coordinator sections, task ordering, quiet, and needs counts", () => {
  const model = F.parseFleet(makeFixture())
  assert.deepEqual(
    model.sections.map((section) => section.key),
    [
      "bullpen/c1",
      "bullpen/c2",
      "shop/c1",
      "loose/",
      "oldmill/c6",
      "millpond/c2",
    ],
  )
  const byKey = Object.fromEntries(model.sections.map((section) => [section.key, section]))

  const bc1 = byKey["bullpen/c1"]
  assert.equal(bc1.repo, "bullpen")
  assert.equal(bc1.root, "/work/bullpen")
  assert.equal(bc1.coordinator.id, "c1")
  assert.deepEqual(
    bc1.tasks.map((item) => item.id),
    ["BP-1", "BP-3", "BP-2", "BP-6", "BP-5", "BP-7"],
  )
  assert.deepEqual(bc1.done.map((item) => item.id), ["BP-9"])
  assert.equal(bc1.quiet, false)
  assert.equal(bc1.needsCount, 3)

  const bc2 = byKey["bullpen/c2"]
  assert.equal(bc2.coordinator.id, "c2")
  assert.deepEqual(bc2.tasks.map((item) => item.id), ["BP-4", "BP-11"])
  assert.deepEqual(bc2.done.map((item) => item.id), ["BP-8"])
  assert.equal(bc2.quiet, false)
  assert.equal(bc2.needsCount, 2)

  const shop = byKey["shop/c1"]
  assert.equal(shop.coordinator.repo, "shop")
  assert.deepEqual(shop.tasks.map((item) => item.id), ["BP-10", "BP-2", "BP-1"])
  assert.deepEqual(shop.done, [])
  assert.equal(shop.quiet, false)
  assert.equal(shop.needsCount, 3)

  const loose = byKey["loose/"]
  assert.equal(loose.repo, "loose")
  assert.equal(loose.root, "/work/loose")
  assert.equal(loose.coordinator, undefined)
  assert.equal("coordinator" in loose, false)
  assert.deepEqual(loose.tasks.map((item) => item.id), ["LO-1"])
  assert.deepEqual(loose.done.map((item) => item.id), ["LO-2"])
  assert.equal(loose.quiet, false)
  assert.equal(loose.needsCount, 0)

  const oldmill = byKey["oldmill/c6"]
  assert.equal(oldmill.coordinator.id, "c6")
  assert.deepEqual(oldmill.tasks.map((item) => item.id), ["OM-1"])
  assert.equal(oldmill.quiet, true)
  assert.equal(oldmill.needsCount, 0)

  const millpond = byKey["millpond/c2"]
  assert.equal(millpond.coordinator.id, "c2")
  assert.deepEqual(millpond.tasks.map((item) => item.id), ["MP-1"])
  assert.equal(millpond.quiet, false)
  assert.equal(millpond.needsCount, 1)
})

test("task ordering is stable within rank and done keeps server order", () => {
  const model = F.parseFleet({
    repos: [
      {
        name: "r",
        root: "/r",
        coordinators: [{ id: "c1", word: "working", group: "active" }],
        tasks: [
          { group: "done", task: { id: "D-1", status: "done", coordinator: "c1" } },
          { group: "needs", task: { id: "T-A", status: "needs", coordinator: "c1" } },
          { group: "needs", task: { id: "T-B", status: "stopped", coordinator: "c1" } },
          { group: "needs", task: { id: "T-C", status: "needs", coordinator: "c1" } },
          { group: "active", task: { id: "T-D", status: "working", coordinator: "c1" } },
          { group: "active", task: { id: "T-E", status: "review", coordinator: "c1" } },
          { group: "needs", task: { id: "T-F", status: "ready", coordinator: "c1" } },
          { group: "needs", task: { id: "T-G", status: "finished", coordinator: "c1" } },
          { group: "active", task: { id: "T-H", status: "triage", coordinator: "c1" } },
          { group: "active", task: { id: "T-I", status: "todo", coordinator: "c1" } },
          { group: "active", task: { id: "T-J", status: "mystery", coordinator: "c1" } },
          { group: "done", task: { id: "D-2", status: "dropped", coordinator: "c1" } },
          { task: { id: "D-3", status: "done", coordinator: "c1" } },
        ],
      },
    ],
  })
  const section = model.sections[0]
  assert.deepEqual(
    section.tasks.map((item) => item.id),
    ["T-A", "T-C", "T-B", "T-F", "T-G", "T-E", "T-D", "T-H", "T-I", "T-J"],
  )
  assert.deepEqual(section.done.map((item) => item.id), ["D-1", "D-2", "D-3"])
})

test("nextNeeding follows inbox rank order, wraps, and matches full targets", () => {
  const model = F.parseFleet(makeFixture())
  const before = model.items.map((item) => `${item.repo}/${item.id}/${item.who}`)
  const order = model.items
  const needs = []
  const expected = [
    ["bullpen", "BP-1", "worker"],
    ["bullpen", "BP-3", "worker"],
    ["shop", "BP-10", "worker"],
    ["bullpen", "BP-2", "worker"],
    ["millpond", "MP-1", "worker"],
    ["bullpen", "BP-4", "worker"],
    ["shop", "BP-2", "worker"],
    ["bullpen", "c2", "worker"],
    ["shop", "c1", "worker"],
  ]
  let current
  for (let i = 0; i < expected.length; i += 1) {
    const [repo, id, who] = expected[i]
    const next = F.nextNeeding(model.items, current)
    assert.ok(next)
    needs.push([next.repo, next.id, next.who])
    current = { repo, id, who }
    assert.deepEqual(needs[needs.length - 1], expected[i])
  }
  assert.equal(F.nextNeeding(model.items), model.items.find((i) => i.repo === "bullpen" && i.id === "BP-1" && i.kind === "task"))
  assert.deepEqual(needs, expected)
  const last = needs[needs.length - 1]
  const wrapped = F.nextNeeding(model.items, { repo: last[0], id: last[1], who: last[2] })
  assert.deepEqual([wrapped.repo, wrapped.id, wrapped.who], expected[0])
  assert.deepEqual(
    model.items.map((item) => `${item.repo}/${item.id}/${item.who}`),
    before,
  )
  assert.equal(order.length, before.length)

  const afterBullpenBp2 = F.nextNeeding(model.items, { repo: "bullpen", id: "BP-2", who: "worker" })
  assert.deepEqual([afterBullpenBp2.repo, afterBullpenBp2.id], ["millpond", "MP-1"])
  const afterShopBp2 = F.nextNeeding(model.items, { repo: "shop", id: "BP-2", who: "worker" })
  assert.deepEqual([afterShopBp2.repo, afterShopBp2.id], ["bullpen", "c2"])

  const afterReviewer = F.nextNeeding(model.items, { repo: "bullpen", id: "BP-1", who: "reviewer" })
  assert.deepEqual([afterReviewer.repo, afterReviewer.id, afterReviewer.who], ["bullpen", "BP-3", "worker"])

  for (const currentTarget of [
    { repo: "bullpen", id: "BP-5", who: "worker" },
    { repo: "bullpen", id: "BP-8", who: "worker" },
    { repo: "shop", id: "BP-1", who: "worker" },
    { repo: "missing", id: "BP-1", who: "worker" },
  ]) {
    const next = F.nextNeeding(model.items, currentTarget)
    assert.deepEqual([next.repo, next.id, next.who], expected[0])
  }
})

test("waiting timestamps order needs oldest-first in sections and nextNeeding", () => {
  const model = F.parseFleet({
    repos: [
      {
        name: "r",
        root: "/r",
        coordinators: [
          { id: "c1", word: "blocked", group: "needs", at: 200 },
          { id: "c2", word: "blocked", group: "needs", at: 100 },
        ],
        tasks: [
          { group: "needs", task: { id: "T-NEW", status: "needs", coordinator: "c1", since: "2026-12-20T12:00:00Z" } },
          { group: "needs", task: { id: "T-OLD", status: "needs", coordinator: "c1", updated: "2026-12-19T12:00:00Z" } },
          { group: "needs", task: { id: "T-STOP", status: "stopped", coordinator: "c1", since: "2026-12-18T12:00:00Z" } },
          { group: "needs", task: { id: "T-READY-NEW", status: "ready", coordinator: "c1", since: "2026-12-20T12:00:00Z" } },
          { group: "needs", task: { id: "T-READY-OLD", status: "ready", coordinator: "c1", since: "2026-12-19T00:00:00Z" } },
        ],
      },
    ],
  })
  const section = model.sections.find((s) => s.key === "r/c1")
  assert.deepEqual(
    section.tasks.map((item) => item.id),
    ["T-OLD", "T-NEW", "T-STOP", "T-READY-OLD", "T-READY-NEW"],
  )
  const order = []
  let current
  for (let i = 0; i < 7; i += 1) {
    const next = F.nextNeeding(model.items, current)
    assert.ok(next)
    order.push(`${next.kind}:${next.id}`)
    current = next
  }
  assert.deepEqual(order, [
    "task:T-STOP",
    "task:T-OLD",
    "task:T-NEW",
    "task:T-READY-OLD",
    "task:T-READY-NEW",
    "coordinator:c2",
    "coordinator:c1",
  ])
  assert.equal(Object.keys(model.items.find((i) => i.id === "T-OLD")).includes("__bullpenWaitMs"), false)
  assert.equal(F.waitOf(model.items.find((i) => i.id === "T-OLD")), Date.parse("2026-12-19T12:00:00Z"))
})

test("repositories with no coordinators or tasks still have a section", () => {
  const model = F.parseFleet({ repos: [{ name: "bare", root: "/bare" }] })
  assert.deepEqual(model.sections, [
    { key: "bare/", repo: "bare", root: "/bare", tasks: [], done: [], quiet: false, needsCount: 0 },
  ])
})

test("nextNeeding ranks coordinator blocked and other needs after tasks", () => {
  const make = (kind, id, status, group = "needs") => ({
    kind,
    repo: "r",
    id,
    who: "worker",
    root: "/r",
    title: id,
    group,
    status,
  })
  const items = [
    make("coordinator", "other-coord", "needs"),
    make("task", "other-task", "weird"),
    make("coordinator", "blocked-coord", "blocked"),
    make("task", "finished-task", "finished"),
    make("task", "ready-task", "ready"),
    make("task", "needs-task", "needs"),
    make("task", "stopped-task", "stopped"),
    make("task", "active-task", "working", "active"),
  ]
  const order = []
  let current
  for (let i = 0; i < 6; i += 1) {
    const next = F.nextNeeding(items, current)
    assert.ok(next)
    order.push(next.id)
    current = target(next)
  }
  assert.deepEqual(order, [
    "needs-task",
    "stopped-task",
    "ready-task",
    "finished-task",
    "blocked-coord",
    "other-coord",
  ])
  assert.equal(F.nextNeeding([]), undefined)
  assert.equal(F.nextNeeding([items[7]]), undefined)
})

test("notificationKey is stable and changes with target/status fields", () => {
  const base = {
    kind: "task",
    repo: "bullpen",
    id: "BP-1",
    who: "worker",
    root: "/r",
    title: "T",
    group: "needs",
    status: "needs",
  }
  assert.equal(F.notificationKey(base), "bullpen:bullpen:BP-1:worker:needs")
  assert.equal(F.notificationKey({ ...base }), F.notificationKey(base))
  assert.notEqual(F.notificationKey({ ...base, repo: "shop" }), F.notificationKey(base))
  assert.notEqual(F.notificationKey({ ...base, id: "BP-2" }), F.notificationKey(base))
  assert.notEqual(F.notificationKey({ ...base, who: "reviewer" }), F.notificationKey(base))
  assert.notEqual(F.notificationKey({ ...base, status: "ready" }), F.notificationKey(base))
})

test("collectNotifications returns new needs, rememberable keys, titles, and bodies", () => {
  const model = F.parseFleet(makeFixture())
  const itemsBefore = JSON.stringify(model.items)
  const previous = new Set()
  const first = F.collectNotifications(previous, model.items)
  assert.equal(previous.size, 0)
  assert.equal(JSON.stringify(model.items), itemsBefore)
  assert.equal(first.keys.size, 9)
  assert.equal(first.notifications.length, 9)
  assert.deepEqual(
    first.notifications.map((note) => note.id),
    model.items
      .filter((item) => item.group === "needs")
      .map((item) => F.notificationKey(item)),
  )
  assert.deepEqual([...first.keys], first.notifications.map((note) => note.id))

  const byId = Object.fromEntries(first.notifications.map((note) => [note.id, note]))
  const coordBlocked = byId["bullpen:bullpen:c2:worker:blocked"]
  assert.equal(coordBlocked.title, "Bullpen: bullpen c2")
  assert.equal(coordBlocked.body, "Coordinator blocked at a prompt · Waiting on test results")
  assert.equal(coordBlocked.item, itemAt(model, "bullpen", "c2", "coordinator"))

  const coordShop = byId["bullpen:shop:c1:worker:blocked"]
  assert.equal(coordShop.title, "Bullpen: shop c1")
  assert.equal(coordShop.body, "Coordinator blocked at a prompt · Picker prompt")

  const bp1 = byId["bullpen:bullpen:BP-1:worker:needs"]
  assert.equal(bp1.title, "Bullpen: bullpen BP-1")
  assert.equal(bp1.body, "Needs you · Fix parser")
  assert.equal(bp1.item, model.items.find((i) => i.kind === "task" && i.repo === "bullpen" && i.id === "BP-1"))

  assert.equal(byId["bullpen:bullpen:BP-3:worker:stopped"].body, "Stopped · Stopped task")
  assert.equal(byId["bullpen:bullpen:BP-2:worker:ready"].body, "Ready to accept · BP-2")
  assert.equal(byId["bullpen:bullpen:BP-4:worker:finished"].body, "Finished · Finished task")
  assert.equal(byId["bullpen:millpond:MP-1:worker:ready"].body, "Ready to accept · Ready after gone")
  assert.equal(byId["bullpen:shop:BP-2:worker:finished"].body, "Finished · Shop ready")
  assert.equal(byId["bullpen:shop:BP-10:worker:needs"].body, "Needs you · Shop needs")

  const second = F.collectNotifications(first.keys, model.items)
  assert.equal(second.notifications.length, 0)
  assert.deepEqual([...second.keys], [...first.keys])
  assert.equal(first.keys.size, 9)

  const reducedItems = model.items.filter(
    (item) => item.group !== "needs" || (item.repo === "bullpen" && item.id === "BP-1" && item.kind === "task"),
  )
  const reduced = F.collectNotifications(first.keys, reducedItems)
  assert.equal(reduced.notifications.length, 0)
  assert.deepEqual([...reduced.keys], ["bullpen:bullpen:BP-1:worker:needs"])

  const returning = F.collectNotifications(reduced.keys, model.items)
  assert.equal(returning.notifications.length, 8)
  assert.equal(
    returning.notifications.some((note) => note.id === "bullpen:bullpen:BP-1:worker:needs"),
    false,
  )
  assert.equal(returning.keys.size, 9)
})

test("collectNotifications keys by status and formats raw/coordinator fallback bodies", () => {
  const make = (overrides) => ({
    kind: "task",
    repo: "r",
    id: "T-1",
    who: "worker",
    root: "/r",
    title: "Task title",
    group: "needs",
    status: "needs",
    ...overrides,
  })
  const needs = make({})
  const ready = make({ status: "ready" })
  const first = F.collectNotifications(new Set(), [needs])
  assert.equal(first.notifications.length, 1)
  const changed = F.collectNotifications(first.keys, [needs, ready])
  assert.equal(changed.notifications.length, 1)
  assert.equal(changed.notifications[0].id, F.notificationKey(ready))
  assert.equal(changed.notifications[0].body, "Ready to accept · Task title")
  const repeat = F.collectNotifications(changed.keys, [needs, ready])
  assert.equal(repeat.notifications.length, 0)
  assert.equal(repeat.keys.size, 2)

  const items = [
    make({ id: "T-2", status: "custom", title: "Mystery" }),
    make({
      kind: "coordinator",
      id: "c1",
      title: "Coordinator",
      status: "blocked",
    }),
    make({
      kind: "coordinator",
      id: "c2",
      title: "Other text",
      status: "needs",
    }),
  ]
  const notes = F.collectNotifications(new Set(), items).notifications
  const byId = Object.fromEntries(notes.map((note) => [note.id, note]))
  assert.equal(byId["bullpen:r:T-2:worker:custom"].body, "custom · Mystery")
  assert.equal(byId["bullpen:r:c1:worker:blocked"].body, "Coordinator blocked at a prompt")
  assert.equal(byId["bullpen:r:c2:worker:needs"].body, "Coordinator needs you · Other text")
})
