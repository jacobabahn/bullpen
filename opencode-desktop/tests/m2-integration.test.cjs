"use strict"

const { test, after } = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const os = require("node:os")
const path = require("node:path")

function loadTypescript() {
  try {
    return require("typescript")
  } catch {}
  return require("/tmp/opencode/bullpen-gui-BckXDw/node_modules/typescript")
}

const ts = loadTypescript()
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "bullpen-m2-int-"))
const gui = path.join(__dirname, "..", "gui")
const sharedCandidates = [path.join(gui, "shared.ts"), "/tmp/opencode/bullpen-gui-BckXDw/shared.ts"]
const shared = sharedCandidates.find((p) => fs.existsSync(p))
if (!shared) throw new Error("shared.ts not found in gui/ or scratch contract")

function compile(name, sourcePath) {
  const out = ts.transpileModule(fs.readFileSync(sourcePath, "utf8"), {
    fileName: name + ".ts",
    compilerOptions: {
      target: ts.ScriptTarget.ES2021,
      module: ts.ModuleKind.CommonJS,
      esModuleInterop: true,
      isolatedModules: true,
    },
  })
  fs.writeFileSync(path.join(scratch, name + ".js"), out.outputText)
}
compile("shared", shared)
for (const name of fs
  .readdirSync(gui)
  .filter((file) => /^chat(?:-.*)?\.ts$/.test(file))
  .sort()) {
  compile(name.replace(/\.ts$/, ""), path.join(gui, name))
}

function makeUi() {
  const normalize = (children) => {
    const out = []
    for (const child of children || []) {
      if (Array.isArray(child)) out.push(...normalize(child))
      else if (child != null) out.push(child)
    }
    return out
  }
  const make = (type, props, children) => ({ type, props: { ...(props || {}) }, children: normalize(children) })
  return {
    box: (props, children) => make("box", props, children),
    row: (props, children) => make("row", props, children),
    col: (props, children) => make("col", props, children),
    frame: (props, children) => make("frame", props, children),
    text: (content, props) => make("text", { ...(props || {}), content }, []),
    button: (props) => make("button", props, []),
    checkbox: (props) => make("checkbox", props, []),
    field: (props) => make("field", props, []),
    divider: (props) => make("divider", props, []),
    spacer: (props) => make("spacer", props, []),
  }
}

const mockUi = makeUi()
const Module = require("node:module")
const originalLoad = Module._load
Module._load = function (request, parent, isMain) {
  if (request === "@opencode/ui") return mockUi
  return originalLoad.call(this, request, parent, isMain)
}
const renderer = require(path.join(scratch, "chat-render.js"))
const chatModule = require(path.join(scratch, "chat.js"))
Module._load = originalLoad
const installChat = chatModule.installChat
assert.equal(typeof installChat, "function")
void renderer

after(() => {
  fs.rmSync(scratch, { recursive: true, force: true })
})

function makeEditor(initial = "") {
  let text = String(initial)
  let version = 0
  const listeners = new Set()
  const signal = {
    Connect(fn) {
      listeners.add(fn)
      return {
        Disconnect() {
          listeners.delete(fn)
        },
      }
    },
  }
  const fire = () => {
    version++
    for (const fn of Array.from(listeners)) fn(text)
  }
  const editor = {
    Text: () => text,
    SetText(value) {
      const next = String(value ?? "")
      if (next === text) return
      text = next
      fire()
    },
    Version: () => version,
    Focus() {},
    Blur() {},
    SelectAll() {},
    Focused: () => false,
    Selection: () => ({ start: 0, stop: 0 }),
    SelectionUtf16: () => ({ start: 0, stop: 0 }),
    SetSelection() {},
    SetSelectionUtf16: () => false,
    Insert(value) {
      text += String(value ?? "")
      fire()
    },
    Undo() {},
    Redo() {},
    Changed: signal,
    Submitted: { Connect: () => ({ Disconnect() {} }) },
    FocusChanged: { Connect: () => ({ Disconnect() {} }) },
    KeyPressed: { Connect: () => ({ Disconnect() {} }) },
    type(value) {
      text = String(value)
      fire()
    },
  }
  return editor
}

function makeHost(options = {}) {
  const panels = []
  const editors = []
  const toasts = []
  const layout = []
  let version = 0
  const ctx = {
    options: { inApp: false, notifications: false, ...options },
    services: {
      Layout: { OpenPanel: (id) => layout.push(id) },
      Toast: {
        Error: (msg) => toasts.push(["error", msg]),
        Info: (msg) => toasts.push(["info", msg]),
      },
    },
    CreateSignal: () => ({ Fire: () => version++, Version: () => version }),
    CreateEditor: (initial) => {
      const editor = makeEditor(initial || "")
      editors.push(editor)
      return editor
    },
    AddPanel: (spec) => {
      panels.push(spec)
      return { Withdraw() {} }
    },
    Disposing: { Connect: () => ({ Disconnect() {} }) },
  }
  return { ctx, panels, editors, toasts, layout }
}

const view = {
  dark: false,
  reducedMotion: true,
  Memo: (_key, _version, build) => build(),
  Handler: (fn) => fn,
}

function findAll(node, pred, out = []) {
  if (!node || typeof node !== "object") return out
  if (pred(node)) out.push(node)
  for (const child of node.children || []) findAll(child, pred, out)
  return out
}
function byKey(root, key) {
  return findAll(root, (node) => node.props && node.props.key === key)[0]
}
function nodeText(node) {
  if (!node || typeof node !== "object") return ""
  if (node.type === "text") return String(node.props.content ?? "")
  if (node.type === "button" || node.type === "checkbox") return String(node.props.text ?? "")
  let out = ""
  for (const child of node.children || []) out += nodeText(child)
  return out
}
const flush = async () => {
  for (let i = 0; i < 6; i++) await Promise.resolve()
  await new Promise((resolve) => setImmediate(resolve))
}
function deferred() {
  let resolve, reject
  const promise = new Promise((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

function makeItem(over = {}) {
  return {
    repo: "bullpen",
    id: "BP-1",
    who: "worker",
    kind: "task",
    root: "/repo",
    title: "Fix the chat",
    group: "active",
    status: "working",
    ...over,
  }
}

function makeBridge({ current, items = [], get, post }) {
  let cur = current
  let list = items
  let selectionFn
  let fleetFn
  const calls = { get: [], post: [], path: [], select: [], openWeb: [], refresh: 0 }
  const bridge = {
    items: () => list,
    current: () => cur,
    select(target) {
      calls.select.push(target)
      cur = target
    },
    onSelection(fn) {
      selectionFn = fn
    },
    onFleet(fn) {
      fleetFn = fn
    },
    async refresh() {
      calls.refresh++
    },
    get(p) {
      calls.get.push(p)
      return get ? Promise.resolve(get(p)) : Promise.resolve(null)
    },
    post(p, body) {
      calls.post.push({ path: p, body: JSON.parse(JSON.stringify(body)) })
      return post ? post(p, body) : Promise.resolve({ ok: true, said: "Sent", error: "" })
    },
    path(kind, target) {
      const p = "/api/" + kind + "/" + encodeURIComponent(target.repo) + "/" + encodeURIComponent(target.id)
      calls.path.push([kind, target, p])
      return p
    },
    openWeb(target) {
      calls.openWeb.push(target)
    },
    emitSelection(target) {
      cur = target
      if (selectionFn) selectionFn(target)
    },
    emitFleet(nextItems) {
      list = nextItems
      if (fleetFn) fleetFn()
    },
  }
  return { bridge, calls }
}

function chatPage(items, over = {}) {
  return {
    agent: { repo: "bullpen", id: "BP-1", who: "worker", title: "Fix", mode: null },
    source: "recorded",
    why: null,
    items,
    cursor: 42,
    transcript: "t",
    more: false,
    ...over,
  }
}

function promptCard(over = {}) {
  return {
    who: "worker",
    question: "Proceed?",
    options: [
      { key: "1", label: "Yes" },
      { key: "2", label: "No" },
    ],
    id: "p111",
    asked: ["Bash command", "rm -rf /tmp/x"],
    review: false,
    draft: false,
    several: false,
    checked: [],
    ...over,
  }
}

function mount(host, bridge) {
  installChat(host.ctx, bridge)
  assert.equal(host.panels.length, 1)
  const panel = host.panels[0]
  assert.equal(panel.id, "chat")
  assert.match(panel.title, /Chat/)
  const editor = host.editors[0]
  const render = () => panel.render(view, { sessionId: "ses", directory: "/repo", active: true, placement: "side", width: 400, height: 700 })
  return { panel, editor, render }
}

test("installChat wires panel, renders escaped chat, and answers the pinned prompt once", async () => {
  const BP1 = { repo: "bullpen", id: "BP-1", who: "worker" }
  let answerGate = deferred()
  const { bridge, calls } = makeBridge({
    current: BP1,
    items: [makeItem()],
    get: (p) =>
      p.startsWith("/api/chat/")
        ? chatPage([
            {
              id: "m1",
              at: 1000,
              kind: "said",
              html: '<p><strong>Hello</strong> &amp; &lt;script&gt;alert(1)&lt;/script&gt;</p><script>alert(2)</script><img src=x onerror=alert(3)>',
            },
            { id: "m2", at: 1100, kind: "error", text: "Boom" },
          ])
        : promptCard(),
    post: (p) => (p.endsWith("/answer") ? answerGate.promise : Promise.resolve({ ok: true, said: "Sent" })),
  })
  const host = makeHost()
  const { editor, render } = mount(host, bridge)
  await flush()

  assert.ok(calls.get.some((p) => p === "/api/chat/bullpen/BP-1?who=worker"))
  assert.ok(calls.get.includes("/api/prompt/bullpen/BP-1"))
  assert.ok(!calls.get.some((p) => p.startsWith("/api/prompt/") && p.includes("who=")))

  let tree = render()
  const txt = nodeText(tree)
  assert.match(txt, /Fix the chat/)
  assert.match(txt, /Hello & <script>alert\(1\)<\/script>/)
  assert.match(txt, /Proceed\?/)
  assert.match(txt, /Bash command/)
  assert.equal(findAll(tree, (n) => n.type === "markdown" || n.type === "rich").length, 0)
  assert.equal(findAll(tree, (n) => "html" in (n.props || {})).length, 0)

  const opt1 = byKey(tree, "prompt-card-option-1-0")
  assert.equal(opt1.props.disabled, false)
  const p1 = opt1.props.onPress()
  const p2 = byKey(render(), "prompt-card-option-1-0").props.onPress()
  await Promise.resolve()
  assert.equal(calls.post.length, 1)
  assert.equal(calls.post[0].path, "/api/act/bullpen/BP-1/answer")
  assert.deepEqual(calls.post[0].body, { key: "1", prompt: "p111" })
  answerGate.resolve({ ok: true, said: "Pressed", error: "" })
  await Promise.all([p1, p2])
  await flush()

  tree = render()
  assert.equal(byKey(tree, "prompt-card-option-1-0").props.disabled, true)
  assert.equal(byKey(tree, "prompt-card-option-1-0").props.pressed, true)
  assert.match(nodeText(tree), /Pressed 1 in its pane/)
  await byKey(tree, "prompt-card-option-1-0").props.onPress()
  assert.equal(calls.post.length, 1)

  await byKey(tree, "chat-review").props.onPress()
  assert.deepEqual(host.layout, ["review"])
  await byKey(tree, "chat-open-web").props.onPress()
  assert.deepEqual(calls.openWeb, [BP1])
  assert.equal(editor.Text(), "")
})

test("multi-answer prompt toggles choices and submits keys in option order", async () => {
  const BP1 = { repo: "bullpen", id: "BP-1", who: "worker" }
  const { bridge, calls } = makeBridge({
    current: BP1,
    items: [makeItem()],
    get: (p) =>
      p.startsWith("/api/chat/")
        ? chatPage([])
        : promptCard({
            id: "p222",
            question: "Pick many",
            several: true,
            checked: ["2"],
            options: [
              { key: "1", label: "Alpha" },
              { key: "2", label: "Beta" },
              { key: "3", label: "Gamma" },
            ],
          }),
  })
  const host = makeHost()
  const { render } = mount(host, bridge)
  await flush()
  let tree = render()
  assert.equal(byKey(tree, "prompt-card-check-2-1").props.checked, true)
  assert.equal(byKey(tree, "prompt-card-submit").props.disabled, false)

  await byKey(tree, "prompt-card-check-2-1").props.onChange()
  tree = render()
  assert.equal(byKey(tree, "prompt-card-submit").props.disabled, true)
  await byKey(tree, "prompt-card-submit").props.onPress()
  assert.equal(calls.post.length, 0)

  await byKey(render(), "prompt-card-check-3-2").props.onChange()
  await byKey(render(), "prompt-card-check-1-0").props.onChange()
  tree = render()
  assert.equal(byKey(tree, "prompt-card-submit").props.disabled, false)
  await byKey(tree, "prompt-card-submit").props.onPress()
  await flush()
  assert.equal(calls.post.length, 1)
  assert.deepEqual(calls.post[0], {
    path: "/api/act/bullpen/BP-1/answer",
    body: { key: "1,3", prompt: "p222" },
  })
  tree = render()
  assert.match(nodeText(tree), /Pressed 1,3 in its pane/)
})

test("selection switches keep per-target drafts, stale responses are ignored, fleet updates writability", async () => {
  const BP1 = { repo: "bullpen", id: "BP-1", who: "worker" }
  const BP2 = { repo: "bullpen", id: "BP-2", who: "worker" }
  const slowA = deferred()
  const slowPrompt = deferred()
  const { bridge, calls } = makeBridge({
    current: BP1,
    items: [makeItem(), makeItem({ id: "BP-2", title: "Second task" })],
    get: (p) => {
      if (p.startsWith("/api/chat/bullpen/BP-1")) return slowA.promise
      if (p.startsWith("/api/chat/bullpen/BP-2")) return chatPage([{ id: "b1", at: 2, kind: "you", text: "B chat" }])
      if (p === "/api/prompt/bullpen/BP-1") return slowPrompt.promise
      return null
    },
  })
  const host = makeHost()
  const { editor, render } = mount(host, bridge)
  editor.type("draft A")

  bridge.emitSelection(BP2)
  await flush()
  assert.equal(editor.Text(), "")
  editor.type("draft B")
  let tree = render()
  assert.match(nodeText(tree), /Second task/)
  assert.match(nodeText(tree), /B chat/)

  slowA.resolve(chatPage([{ id: "a1", at: 1, kind: "you", text: "A chat" }]))
  slowPrompt.resolve(promptCard({ who: "worker", question: "A prompt?" }))
  await flush()
  tree = render()
  assert.match(nodeText(tree), /B chat/)
  assert.doesNotMatch(nodeText(tree), /A chat/)
  assert.doesNotMatch(nodeText(tree), /A prompt\?/)

  bridge.emitSelection(BP1)
  await flush()
  assert.equal(editor.Text(), "draft A")
  assert.equal(calls.get.filter((p) => p.startsWith("/api/chat/bullpen/BP-1")).length, 2)

  bridge.emitFleet([makeItem({ group: "done", status: "closed" }), makeItem({ id: "BP-2" })])
  await flush()
  tree = render()
  assert.equal(byKey(tree, "chat-composer-field").props.disabled, true)
  assert.match(nodeText(tree), /It isn't running: there's nothing to type to\./)
  assert.equal(byKey(tree, "composer-send").props.disabled, true)
  await byKey(tree, "composer-send").props.onPress()
  assert.equal(calls.post.length, 0)
})

test("reviewer targets type to the worker, hide Send now on queued pane items, and reviewer prompt answers pin who", async () => {
  const BP1 = { repo: "bullpen", id: "BP-1", who: "worker" }
  let promptMode = "reviewer"
  const { bridge, calls } = makeBridge({
    current: BP1,
    items: [makeItem({ status: "review" })],
    get: (p) => {
      if (p.startsWith("/api/chat/") && p.includes("who=reviewer"))
        return chatPage(
          [
            { id: "q1", at: 10, kind: "queued", text: "queued in reviewer pane" },
            { id: "m1", at: 11, kind: "you", text: "reviewer chat" },
          ],
          { agent: { repo: "bullpen", id: "BP-1", who: "reviewer" } },
        )
      if (p.startsWith("/api/chat/")) return chatPage([])
      if (p === "/api/prompt/bullpen/BP-1")
        return promptMode === "reviewer"
          ? promptCard({ who: "reviewer", id: "pr9", options: [{ key: "1", label: "Allow review" }] })
          : null
      return null
    },
  })
  const host = makeHost()
  const { editor, render } = mount(host, bridge)
  await flush()
  let tree = render()
  assert.match(nodeText(tree), /Its reviewer is at a prompt: answer it in the reviewer's chat/)
  const openReviewer = byKey(tree, "prompt-mismatch-open")
  await openReviewer.props.onPress()
  await flush()
  assert.deepEqual(calls.get.filter((p) => p.startsWith("/api/chat/")).at(-1), "/api/chat/bullpen/BP-1?who=reviewer")
  tree = render()
  assert.match(nodeText(tree), /reviewer chat/)
  const queuedNow = findAll(
    tree,
    (n) => n.type === "button" && n.props.text === "Send now" && String(n.props.key || "").startsWith("chat-item-q1-"),
  )
  assert.equal(queuedNow.length, 0)
  assert.equal(byKey(tree, "composer-send-all-now").props.disabled, true)

  let field = byKey(tree, "chat-composer-field")
  assert.equal(field.props.placeholder, "Message BP-1's worker")
  assert.equal(field.props.disabled, true)
  assert.match(nodeText(tree), /Answer the card above first\./)
  const allow = byKey(render(), "prompt-card-option-1-0")
  await allow.props.onPress()
  await flush()
  const answer = calls.post.find((x) => x.path.endsWith("/answer"))
  assert.deepEqual(answer, { path: "/api/act/bullpen/BP-1/answer", body: { key: "1", prompt: "pr9" } })

  promptMode = "none"
  await byKey(render(), "chat-refresh").props.onPress()
  await flush()
  tree = render()
  field = byKey(tree, "chat-composer-field")
  assert.equal(field.props.placeholder, "Message BP-1's worker")
  assert.equal(field.props.disabled, false)
  editor.type("please address this\nin review")
  tree = render()
  await byKey(tree, "composer-send").props.onPress()
  await flush()
  const post = calls.post.find((x) => x.path.endsWith("/tell"))
  assert.ok(post, "expected tell post")
  assert.equal(post.path, "/api/act/bullpen/BP-1/tell")
  assert.equal(post.body.text, "please address this in review")
  assert.match(String(post.body.send), /^[A-Za-z0-9-]{8,64}$/)
  assert.equal(editor.Text(), "")
})

test("connection failures are readable, sends become unknown without auto-retry, and Retry keeps the send id", async () => {
  const BP1 = { repo: "bullpen", id: "BP-1", who: "worker" }
  let failChat = true
  let failTell = true
  const { bridge, calls } = makeBridge({
    current: BP1,
    items: [makeItem()],
    get: (p) => {
      if (p.startsWith("/api/chat/") && failChat) return Promise.reject(new Error("The server didn't answer."))
      if (p.startsWith("/api/chat/")) return chatPage([{ id: "m1", at: 1, kind: "you", text: "hello" }])
      return null
    },
    post: () => (failTell ? Promise.reject(new Error("connection dropped")) : Promise.resolve({ ok: true, said: "Sent" })),
  })
  const host = makeHost({ notifications: true })
  const { editor, render } = mount(host, bridge)
  await flush()
  let tree = render()
  assert.match(nodeText(tree), /This chat can't be read/)
  assert.match(nodeText(tree), /The server didn't answer/)

  failChat = false
  await byKey(tree, "chat-error-retry").props.onPress()
  await flush()
  tree = render()
  assert.match(nodeText(tree), /hello/)
  assert.equal(byKey(tree, "chat-error"), undefined)

  editor.type("maybe sent")
  await byKey(render(), "composer-send").props.onPress()
  await flush()
  assert.equal(calls.post.length, 1)
  const firstUid = calls.post[0].body.send
  assert.equal(calls.post[0].path, "/api/act/bullpen/BP-1/tell")
  tree = render()
  assert.match(nodeText(tree), /The server's answer didn't come, so it isn't known whether this was sent\. Retry sends it only if it wasn't\./)
  await flush()
  assert.equal(calls.post.length, 1)
  const retry = findAll(tree, (n) => n.type === "button" && n.props.text === "Retry")[0]
  assert.ok(retry)
  failTell = false
  await retry.props.onPress()
  await flush()
  assert.equal(calls.post.length, 2)
  assert.equal(calls.post[1].body.send, firstUid, "Retry of an unknown outcome keeps its id")
  tree = render()
  assert.match(nodeText(tree), /Sent/)

  let gate = deferred()
  const { bridge: b2, calls: c2 } = makeBridge({
    current: BP1,
    items: [makeItem()],
    get: (p) => (p.startsWith("/api/chat/") ? chatPage([]) : null),
    post: () => gate.promise,
  })
  const host2 = makeHost()
  const m2 = mount(host2, b2)
  await flush()
  m2.editor.type("fix me")
  const pending = byKey(m2.render(), "composer-send").props.onPress()
  await Promise.resolve()
  gate.resolve({ ok: false, error: "nothing was sent: refused" })
  await pending
  await flush()
  const tree2 = m2.render()
  const edit = findAll(tree2, (n) => n.type === "button" && n.props.text === "Edit")[0]
  assert.ok(edit)
  await edit.props.onPress()
  assert.equal(m2.editor.Text(), "fix me")
  assert.equal(c2.post.length, 1)
})

test("coordinator ask reply posts reply with the send id, and notifications honor the off default", async () => {
  const BP1 = { repo: "bullpen", id: "BP-1", who: "worker" }
  const item = makeItem({
    kind: "task",
    id: "BP-1",
    title: "Fix the chat",
    status: "needs",
    group: "needs",
    coordinator: "c1",
    ask: true,
    why: "Which branch should I use?",
  })
  const { bridge, calls } = makeBridge({
    current: BP1,
    items: [item],
    get: (p) => (p.startsWith("/api/chat/") ? chatPage([]) : null),
  })
  const host = makeHost()
  const { editor, render } = mount(host, bridge)
  await flush()
  let tree = render()
  assert.match(nodeText(tree), /Which branch should I use\?/)
  assert.match(nodeText(tree), /Goes to c1, not to BP-1's worker\./)
  assert.equal(byKey(tree, "chat-composer-field").props.placeholder, "Message BP-1's worker")
  editor.type("main")
  const reply = byKey(render(), "ask-card-reply")
  assert.equal(reply.props.disabled, false)
  await reply.props.onPress()
  await flush()
  assert.equal(calls.post.length, 1)
  assert.equal(calls.post[0].path, "/api/act/bullpen/BP-1/reply")
  assert.equal(calls.post[0].body.text, "main")
  assert.match(String(calls.post[0].body.send), /^[A-Za-z0-9-]{8,64}$/)
  assert.equal(host.toasts.length, 0)
})
