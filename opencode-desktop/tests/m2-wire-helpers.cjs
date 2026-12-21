"use strict"

const fs = require("node:fs")
const os = require("node:os")
const path = require("node:path")

function loadTypescript() {
  try {
    return require("typescript")
  } catch (err) {
    return require("/tmp/opencode/bullpen-gui-BckXDw/node_modules/typescript")
  }
}

function loadWire() {
  const ts = loadTypescript()
  const guiDir = path.join(__dirname, "..", "gui")
  const sharedCandidates = [
    path.join(guiDir, "shared.ts"),
    "/tmp/opencode/bullpen-gui-BckXDw/shared.ts",
  ]
  const sharedSource = sharedCandidates.find((p) => fs.existsSync(p))
  if (!sharedSource) throw new Error("shared.ts not found in opencode-desktop/gui or the scratch contract")
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "bullpen-m2-"))
  function compile(fileName, source) {
    const out = ts.transpileModule(source, {
      fileName,
      compilerOptions: {
        target: ts.ScriptTarget.ES2021,
        module: ts.ModuleKind.CommonJS,
        isolatedModules: true,
      },
    })
    fs.writeFileSync(path.join(scratch, fileName.replace(/\.ts$/, ".js")), out.outputText)
  }
  compile("shared.ts", fs.readFileSync(sharedSource, "utf8"))
  const wireFiles = fs
    .readdirSync(guiDir)
    .filter((name) => /^chat-wire(?:-.*)?\.ts$/.test(name))
    .sort()
  for (const name of wireFiles) compile(name, fs.readFileSync(path.join(guiDir, name), "utf8"))
  const wire = require(path.join(scratch, "chat-wire.js"))
  return {
    wire,
    scratch,
    cleanup() {
      fs.rmSync(scratch, { recursive: true, force: true })
    },
  }
}

const tick = () => new Promise((resolve) => setImmediate(resolve))

function deferred() {
  let resolve, reject
  const promise = new Promise((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

const BP3 = { repo: "bullpen", id: "BP-3", who: "worker" }
const BP3R = { repo: "bullpen", id: "BP-3", who: "reviewer" }
const BP4 = { repo: "bullpen", id: "BP-4", who: "worker" }
const C1 = { repo: "bullpen", id: "c1", who: "worker" }

function taskItem(over = {}) {
  return {
    repo: "bullpen",
    id: "BP-3",
    who: "worker",
    kind: "task",
    root: "/repo",
    title: "Fix the thing",
    group: "active",
    status: "working",
    ...over,
  }
}

function coordItem(over = {}) {
  return {
    repo: "bullpen",
    id: "c1",
    who: "worker",
    kind: "coordinator",
    root: "/repo",
    title: "Coordinator",
    group: "active",
    status: "working",
    ...over,
  }
}

function defaultGet(p) {
  if (p.startsWith("/api/chat/")) {
    return Promise.resolve({
      agent: null,
      source: "recorded",
      why: null,
      items: [],
      cursor: 1,
      transcript: "t",
      more: false,
    })
  }
  return Promise.resolve(null)
}

function makeBridge({ current, items = [], get, post, selectEmits = true } = {}) {
  let cur = current
  let list = items
  const selFns = []
  const fleetFns = []
  const calls = { get: [], post: [], path: [], select: [], openWeb: [], refresh: 0 }

  const bridge = {
    items() {
      return list
    },
    current() {
      return cur
    },
    select(t) {
      calls.select.push(t)
      cur = t
      if (selectEmits) {
        for (const fn of selFns.slice()) fn(t)
      }
    },
    onSelection(fn) {
      selFns.push(fn)
      return () => {
        const i = selFns.indexOf(fn)
        if (i >= 0) selFns.splice(i, 1)
      }
    },
    onFleet(fn) {
      fleetFns.push(fn)
      return () => {
        const i = fleetFns.indexOf(fn)
        if (i >= 0) fleetFns.splice(i, 1)
      }
    },
    refresh() {
      calls.refresh++
      return Promise.resolve()
    },
    get(p) {
      calls.get.push(p)
      return bridge._get ? bridge._get(p) : defaultGet(p)
    },
    post(p, body) {
      calls.post.push({ path: p, body, json: JSON.stringify(body) })
      return bridge._post
        ? bridge._post(p, body)
        : Promise.resolve({ ok: true, said: "sent", error: "" })
    },
    path(kind, target) {
      calls.path.push({ kind, target })
      return "/api/" + kind + "/" + encodeURIComponent(target.repo) + "/" + encodeURIComponent(target.id)
    },
    openWeb(target) {
      calls.openWeb.push(target)
    },
    _get: get,
    _post: post,
    calls,
    selFns,
    fleetFns,
    _setCurrent(t) {
      cur = t
    },
    _emitSelection(t) {
      cur = t
      for (const fn of selFns.slice()) fn(t)
    },
    _setItems(next) {
      list = next
    },
    _emitFleet(next) {
      if (next !== undefined) list = next
      for (const fn of fleetFns.slice()) fn()
    },
  }
  return bridge
}


module.exports = { loadWire, tick, deferred, BP3, BP3R, BP4, C1, taskItem, coordItem, defaultGet, makeBridge }
