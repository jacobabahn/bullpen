"use strict"

const test = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")

function findTypescript() {
  try {
    return require("typescript")
  } catch {}
  try {
    return require("/tmp/opencode/bullpen-gui-BckXDw/node_modules/typescript")
  } catch {}
  throw new Error("typescript is not available (install devDependency or keep the scratch copy)")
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
  const make = (type, props, children) => ({
    type,
    props: { ...(props || {}) },
    children: normalize(children),
  })
  return {
    box: (props, children) => make("box", props, children),
    row: (props, children) => make("row", props, children),
    col: (props, children) => make("col", props, children),
    frame: (props, children) => make("frame", props, children),
    text: (content, props) => make("text", { ...(props || {}), content }, []),
    button: (props) => make("button", props, []),
    checkbox: (props) => make("checkbox", props, []),
    field: (props) => {
      if (!props || !props.editor) throw new Error("ui.field requires an editor")
      return make("field", props, [])
    },
    divider: (props) => make("divider", props, []),
    spacer: (props) => make("spacer", props, []),
  }
}

const ts = findTypescript()
const os = require("node:os")
const guiDir = path.join(__dirname, "..", "gui")
const renderFiles = fs
  .readdirSync(guiDir)
  .filter((name) => /^chat-render(?:-.*)?\.ts$/.test(name))
  .sort()
const source = renderFiles.map((name) => fs.readFileSync(path.join(guiDir, name), "utf8")).join("\n")
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "bullpen-m2-render-"))
for (const name of renderFiles) {
  const out = ts.transpileModule(fs.readFileSync(path.join(guiDir, name), "utf8"), {
    fileName: name,
    compilerOptions: {
      target: ts.ScriptTarget.ES2021,
      module: ts.ModuleKind.CommonJS,
      esModuleInterop: true,
    },
  }).outputText
  fs.writeFileSync(path.join(scratch, name.replace(/\.ts$/, ".js")), out)
}
process.on("exit", () => fs.rmSync(scratch, { recursive: true, force: true }))

const mockUi = makeUi()
const runtimeImports = []
const moduleCache = new Map()
function loadCompiled(name) {
  if (moduleCache.has(name)) return moduleCache.get(name).exports
  const mod = { exports: {} }
  moduleCache.set(name, mod)
  const code = fs.readFileSync(path.join(scratch, name + ".js"), "utf8")
  new Function("require", "exports", "module", code)(
    (request) => {
      runtimeImports.push(request)
      if (request === "@opencode/ui") return mockUi
      if (request.startsWith("./")) return loadCompiled(request.slice(2).replace(/\.(ts|js)$/, ""))
      throw new Error("unexpected runtime import: " + request)
    },
    mod.exports,
    mod,
  )
  return mod.exports
}
const renderer = loadCompiled("chat-render")

const view = {
  dark: true,
  reducedMotion: false,
  Memo: (_key, _version, build) => build(),
  Handler: (fn) => fn,
}

function makeActions(overrides = {}) {
  const calls = []
  const actions = {}
  const names = [
    "refresh",
    "loadEarlier",
    "setDraft",
    "send",
    "sendReply",
    "sendNowAll",
    "answer",
    "choose",
    "submitSeveral",
    "retry",
    "edit",
    "sendQueuedNow",
    "select",
    "openReview",
    "openWeb",
  ]
  for (const name of names) {
    actions[name] = (...args) => {
      calls.push([name, ...args])
      const fn = overrides[name]
      if (fn) return fn(...args)
      return undefined
    }
  }
  return {
    actions,
    calls,
    callsTo: (name) => calls.filter((call) => call[0] === name),
  }
}

function makeItem(over = {}) {
  return {
    repo: "bullpen",
    id: "BP-1",
    who: "worker",
    kind: "task",
    root: "/tmp/repo",
    worktree: "/tmp/wt",
    title: "Fix the chat",
    group: "active",
    status: "working",
    ...over,
  }
}

function makeChat(over = {}) {
  return {
    key: "bullpen/BP-1/worker",
    status: "ok",
    items: [],
    more: false,
    source: "recorded",
    why: null,
    ...over,
  }
}

function makeState(over = {}) {
  return {
    target: { repo: "bullpen", id: "BP-1", who: "worker" },
    item: makeItem(),
    coordinator: false,
    writable: true,
    chat: makeChat(),
    prompt: null,
    promptLoading: false,
    promptError: "",
    promptSending: false,
    promptSentKey: "",
    promptRefused: "",
    chosen: [],
    sends: [],
    draft: "",
    ask: null,
    loading: false,
    error: "",
    ...over,
  }
}

function makeSend(over = {}) {
  return {
    id: 1,
    uid: "uid-1",
    kind: "tell",
    target: { repo: "bullpen", id: "BP-1", who: "worker" },
    text: "hello",
    raw: "hello",
    at: 1000,
    state: "waiting",
    why: "",
    said: "",
    again: false,
    ...over,
  }
}

function makeEditor(initial = "") {
  let text = String(initial)
  const calls = { setText: [] }
  return {
    calls,
    Text() {
      return text
    },
    SetText(value) {
      text = String(value)
      calls.setText.push(text)
    },
    Version() {
      return 1
    },
    Focus() {},
    Blur() {},
    SelectAll() {},
  }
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

function textNodes(root) {
  return findAll(root, (node) => node.type === "text")
}

test("no target, loading, error, empty and title-source states", async () => {
  const { actions, callsTo } = makeActions()
  let tree = renderer.renderChat(view, makeState({ target: undefined, item: undefined, chat: null }), actions)
  assert.match(nodeText(tree), /Pick a task or coordinator in Bullpen\./)
  assert.equal(byKey(tree, "chat-composer-field"), undefined)
  await byKey(tree, "chat-empty-open").props.onPress()
  assert.equal(callsTo("openWeb").length, 1)

  tree = renderer.renderChat(view, makeState({ chat: makeChat({ status: "loading" }) }), actions)
  assert.match(nodeText(tree), /Reading its chat…/)

  tree = renderer.renderChat(view, makeState({ chat: null }), actions)
  assert.match(nodeText(tree), /Reading its chat…/)

  const a2 = makeActions()
  tree = renderer.renderChat(
    view,
    makeState({ chat: makeChat({ status: "error", error: "Server said no" }) }),
    a2.actions,
  )
  assert.match(nodeText(tree), /This chat can't be read/)
  assert.match(nodeText(tree), /Server said no/)
  await byKey(tree, "chat-error-retry").props.onPress()
  assert.equal(a2.callsTo("refresh").length, 1)

  tree = renderer.renderChat(
    view,
    makeState({ chat: makeChat({ source: "none", why: "No transcript yet" }) }),
    actions,
  )
  assert.match(nodeText(tree), /No chat to show/)
  assert.match(nodeText(tree), /No transcript yet/)

  tree = renderer.renderChat(view, makeState({ chat: makeChat({ source: "recorded" }) }), actions)
  assert.match(nodeText(tree), /No chat to show/)
  assert.match(nodeText(tree), /Nothing has been said yet\./)

  tree = renderer.renderChat(
    view,
    makeState({
      chat: makeChat({
        source: "title",
        items: [{ id: "i1", at: 0, kind: "you", text: "hello" }],
      }),
    }),
    actions,
  )
  assert.match(nodeText(tree), /Found by its title, so this may be an earlier conversation\./)
  assert.match(nodeText(tree), /hello/)
})

test("long history is bounded and earlier pagination is guarded", async () => {
  const items = Array.from({ length: 250 }, (_, i) => ({
    id: "m" + i,
    at: 0,
    kind: "said",
    text: "Message " + i,
  }))
  const { actions } = makeActions()
  const tree = renderer.renderChat(view, makeState({ chat: makeChat({ items }) }), actions)
  const txt = nodeText(tree)
  assert.match(txt, /Showing the latest 200 of 250 items\./)
  assert.ok(!txt.includes("Message 0"))
  assert.ok(txt.includes("Message 249"))
  const messageNodes = findAll(
    tree,
    (node) => node.type === "text" && /^Message \d+$/.test(String(node.props.content)),
  )
  assert.equal(messageNodes.length, renderer.MAX_RENDERED_ITEMS)
  assert.equal(renderer.MAX_RENDERED_ITEMS, 200)
  const scroll = byKey(tree, "chat-scroll")
  assert.equal(scroll.props.scrollY, true)
  assert.equal(scroll.props.stickBottom, true)
  assert.equal(scroll.props.grow, 1)

  const a2 = makeActions()
  let tree2 = renderer.renderChat(
    view,
    makeState({
      chat: makeChat({
        items: [{ id: "i1", at: 0, kind: "said", text: "hi" }],
        more: true,
        loadingEarlier: false,
        earlierError: "Couldn't load earlier",
      }),
    }),
    a2.actions,
  )
  const earlier = byKey(tree2, "chat-earlier")
  assert.equal(earlier.props.disabled, false)
  await earlier.props.onPress()
  assert.equal(a2.callsTo("loadEarlier").length, 1)
  assert.match(nodeText(tree2), /Couldn't load earlier/)

  tree2 = renderer.renderChat(
    view,
    makeState({ chat: makeChat({ more: true, loadingEarlier: true }) }),
    a2.actions,
  )
  assert.equal(byKey(tree2, "chat-earlier").props.disabled, true)
  await byKey(tree2, "chat-earlier").props.onPress()
  assert.equal(a2.callsTo("loadEarlier").length, 1)

  tree2 = renderer.renderChat(
    view,
    makeState({ chat: makeChat({ refreshing: true, stale: true }) }),
    a2.actions,
  )
  assert.match(nodeText(tree2), /Refreshing…/)
  assert.match(nodeText(tree2), /This chat may be out of date\./)
})

test("mixed agent fixture stays plain text and bounds tool calls", async () => {
  const calls = Array.from({ length: 60 }, (_, i) => ({
    name: i === 0 ? "Read" : "Bash",
    what: "step " + i,
    state: i % 3 === 0 ? "done" : i % 3 === 1 ? "failed" : "running",
    error: i === 1 ? "bad call" : undefined,
    tail: i === 2 ? "tail output" : undefined,
  }))
  const saidItem = {
    id: "said-1",
    at: 1000,
    kind: "said",
    text: "Safe <img src=x onerror=alert(1)> & done",
    html: "<b>bad html</b><script>nope()</script>",
  }
  const queuedItem = { id: "q1", at: 1000, kind: "queued", text: "queued words" }
  const items = [
    { id: "b1", at: 1000, kind: "brief", text: "", file: "brief.md" },
    {
      id: "you-1",
      at: 1000,
      kind: "you",
      text: "<script>alert(1)</script>\nline two",
    },
    { id: "coord-1", at: 1000, kind: "coordinator", text: "coordinator words" },
    { id: "chief-1", at: 1000, kind: "chief", text: "chief words" },
    { id: "log-1", at: 1000, kind: "logged", text: "logged words" },
    { id: "news-1", at: 1000, kind: "news", text: "news words" },
    saidItem,
    {
      id: "tools-1",
      at: 2000,
      kind: "tools",
      summary: "Ran 60 tools",
      doing: "Running Bash",
      ms: 2000,
      calls,
    },
    {
      id: "q-pending",
      at: 1000,
      kind: "question",
      text: "",
      questions: [
        {
          question: "Pick one",
          header: "Which",
          multiSelect: true,
          options: [
            { label: "A", description: "aa" },
            { label: "B", description: "" },
          ],
        },
      ],
    },
    {
      id: "q-done",
      at: 1000,
      kind: "question",
      text: "",
      questions: [{ question: "Pick one", header: "Which", multiSelect: false, options: [{ label: "A", description: "" }] }],
      answers: { "Pick one": "A" },
    },
    queuedItem,
    { id: "worked-1", at: 1000, kind: "worked", text: "Worked 2 steps" },
    { id: "compacted-1", at: 1000, kind: "compacted", text: "Compacted the conversation" },
    { id: "interrupted-1", at: 1000, kind: "interrupted", text: "Interrupted" },
    { id: "error-1", at: 1000, kind: "error", text: "Boom" },
    { id: "future-1", at: 1000, kind: "future-thing", text: "future text" },
  ]
  const { actions, callsTo } = makeActions()
  const tree = renderer.renderChat(view, makeState({ chat: makeChat({ items }) }), actions)
  const txt = nodeText(tree)

  assert.match(txt, /Started from its brief/)
  assert.match(txt, /brief\.md/)
  assert.equal(
    findAll(tree, (n) => n.type === "text" && n.props.content === "<script>alert(1)</script>").length,
    1,
  )
  assert.equal(findAll(tree, (n) => n.type === "text" && n.props.content === "line two").length, 1)
  assert.ok(txt.includes("Safe <img src=x onerror=alert(1)> & done"))
  assert.ok(!txt.includes("bad html"))
  assert.ok(!txt.includes("nope()"))
  assert.match(txt, /Coordinator/)
  assert.match(txt, /The chief/)
  assert.match(txt, /Logged/)
  assert.match(txt, /News/)
  assert.match(txt, /Agent/)

  assert.match(txt, /Running Bash/)
  assert.match(txt, /Ran 60 tools/)
  assert.match(txt, /2s/)
  assert.match(txt, /✓ done/)
  assert.match(txt, /✗ failed/)
  assert.match(txt, /… running/)
  assert.match(txt, /bad call/)
  assert.match(txt, /tail output/)
  assert.match(txt, /… 10 more calls not shown/)
  const callNodes = findAll(
    tree,
    (n) => n.props && typeof n.props.key === "string" && /^chat-item-tools-1-\d+-call-\d+$/.test(n.props.key),
  )
  assert.equal(callNodes.length, 50)

  assert.match(txt, /Several can be chosen here: answer this one in its pane\./)
  assert.match(txt, /Which/)
  assert.match(txt, /Pick one/)
  assert.match(txt, /1\. A — aa/)
  assert.match(txt, /Question answered/)
  assert.match(txt, /Answer:/)
  assert.match(txt, /Worked 2 steps/)
  assert.match(txt, /Compacted the conversation/)
  assert.match(txt, /Interrupted/)
  assert.match(txt, /Boom/)
  assert.match(txt, /future text/)

  assert.equal(findAll(tree, (n) => n.type === "markdown" || n.type === "rich").length, 0)
  assert.equal(
    findAll(tree, (n) => {
      const p = n.props || {}
      return "innerHTML" in p || "dangerouslySetInnerHTML" in p || "html" in p
    }).length,
    0,
  )
  for (const node of findAll(tree, (n) => n.type === "markdown" || n.type === "rich")) {
    assert.fail("unexpected rich/markdown node: " + node.type)
  }

  const standalone = renderer.renderChatItem(saidItem)
  assert.equal(findAll(standalone, (n) => n.type === "markdown" || n.type === "rich").length, 0)
  assert.match(nodeText(standalone), /Safe <img src=x onerror=alert\(1\)> & done/)

  const queuedButtons = findAll(
    tree,
    (n) =>
      n.type === "button" &&
      n.props.text === "Send now" &&
      typeof n.props.key === "string" &&
      n.props.key.startsWith("chat-item-q1-"),
  )
  assert.equal(queuedButtons.length, 1)
  assert.equal(queuedButtons[0].props.disabled, false)
  await queuedButtons[0].props.onPress()
  assert.deepEqual(callsTo("sendQueuedNow"), [["sendQueuedNow", queuedItem]])

  const closedTree = renderer.renderChat(
    view,
    makeState({ writable: false, chat: makeChat({ items: [queuedItem] }) }),
    actions,
  )
  const closedQueued = findAll(
    closedTree,
    (n) =>
      n.type === "button" &&
      n.props.text === "Send now" &&
      typeof n.props.key === "string" &&
      n.props.key.startsWith("chat-item-q1-"),
  )[0]
  assert.equal(closedQueued.props.disabled, true)
  await closedQueued.props.onPress()
  assert.equal(callsTo("sendQueuedNow").length, 1)
})

test("renderChatItem is pure and tolerates malformed items", () => {
  const malformed = [
    { id: "b1", at: 0, kind: "brief" },
    { id: "b2", at: 0, kind: "question" },
    { id: "b3", at: 0, kind: "question", questions: [null, {}, { question: "Q", options: [null, { label: "only" }] }] },
    { id: "b4", at: 0, kind: "tools", calls: [null, {}] },
    { id: "b5", at: 0, kind: "future", text: "future text" },
    {},
    null,
    undefined,
  ]
  for (const item of malformed) {
    let node
    assert.doesNotThrow(() => {
      node = renderer.renderChatItem(item)
    })
    assert.ok(node && typeof node === "object")
  }
  assert.match(nodeText(renderer.renderChatItem({ id: "b5", at: 0, kind: "future", text: "future text" })), /future text/)
  assert.match(nodeText(renderer.renderChatItem(malformed[2])), /Question 1/)
  assert.match(nodeText(renderer.renderChatItem(malformed[2])), /Its question isn't available here\.|Question 1/)
})

test("single-option prompt answers by key and guards sending, refusal and draft", async () => {
  const prompt = {
    who: "worker",
    question: "Run command?",
    options: [
      { key: "1", label: "Yes" },
      { key: "2", label: "No" },
    ],
    id: "p1",
    asked: ["Bash command", "rm -rf /tmp/x"],
    review: false,
    draft: false,
    several: false,
    checked: [],
  }
  const { actions, callsTo } = makeActions()
  const editor = makeEditor("")
  let tree = renderer.renderChat(view, makeState({ prompt }), actions, editor)
  const txt = nodeText(tree)
  assert.match(txt, /BP-1 needs your answer/)
  assert.match(txt, /Bash command/)
  assert.match(txt, /rm -rf \/tmp\/x/)
  assert.match(txt, /Run command\?/)
  const opt1 = byKey(tree, "prompt-card-option-1-0")
  const opt2 = byKey(tree, "prompt-card-option-2-1")
  assert.equal(opt1.props.text, "1  Yes")
  assert.equal(opt2.props.text, "2  No")
  assert.equal(opt1.props.disabled, false)
  await opt1.props.onPress()
  assert.deepEqual(callsTo("answer"), [["answer", "1"]])
  assert.equal(byKey(tree, "chat-composer-field").props.disabled, true)
  assert.match(nodeText(tree), /Answer the card above first\./)

  tree = renderer.renderChat(view, makeState({ prompt, promptSending: true }), actions, editor)
  assert.equal(byKey(tree, "prompt-card-option-1-0").props.disabled, true)
  assert.match(nodeText(tree), /Pressing the option in its pane…/)
  await byKey(tree, "prompt-card-option-1-0").props.onPress()
  assert.equal(callsTo("answer").length, 1)

  tree = renderer.renderChat(view, makeState({ prompt, promptSentKey: "1" }), actions, editor)
  assert.equal(byKey(tree, "prompt-card-option-1-0").props.disabled, true)
  assert.equal(byKey(tree, "prompt-card-option-1-0").props.pressed, true)
  assert.match(nodeText(tree), /Pressed 1 in its pane/)
  await byKey(tree, "prompt-card-option-2-1").props.onPress()
  assert.equal(callsTo("answer").length, 1)

  tree = renderer.renderChat(view, makeState({ prompt, promptRefused: "Prompt changed" }), actions, editor)
  assert.match(nodeText(tree), /Prompt changed\. This is the prompt there now\./)

  tree = renderer.renderChat(view, makeState({ prompt: { ...prompt, draft: true } }), actions, editor)
  assert.match(nodeText(tree), /Tell it what to do instead/)
  assert.equal(byKey(tree, "chat-composer-field").props.placeholder, "Tell it what to do instead")

  tree = renderer.renderChat(view, makeState({ prompt: null, promptLoading: true, promptError: "Prompt read failed" }), actions)
  assert.match(nodeText(tree), /Checking its prompt…/)
  assert.match(nodeText(tree), /Prompt read failed/)
})

test("multi-answer prompt checks keys, gates Submit and commits with Submit", async () => {
  const prompt = {
    who: "worker",
    question: "Pick many",
    options: [
      { key: "1", label: "Alpha" },
      { key: "2", label: "Beta" },
      { key: "3", label: "Gamma" },
    ],
    id: "p2",
    asked: [],
    review: false,
    draft: false,
    several: true,
    checked: ["2"],
  }
  const { actions, callsTo } = makeActions()
  let tree = renderer.renderChat(view, makeState({ prompt, chosen: [] }), actions)
  let checks = findAll(tree, (n) => n.type === "checkbox")
  assert.equal(checks.length, 3)
  assert.equal(checks[0].props.checked, false)
  assert.equal(byKey(tree, "prompt-card-submit").props.disabled, true)
  assert.match(nodeText(tree), /Check one or more, then Submit\./)
  await checks[1].props.onChange({ kind: "change", checked: true })
  assert.deepEqual(callsTo("choose"), [["choose", "2"]])
  await byKey(tree, "prompt-card-submit").props.onPress()
  assert.equal(callsTo("submitSeveral").length, 0)

  tree = renderer.renderChat(view, makeState({ prompt, chosen: ["1", "3"] }), actions)
  checks = findAll(tree, (n) => n.type === "checkbox")
  assert.equal(checks.length, 3)
  assert.equal(checks[0].props.checked, true)
  assert.equal(checks[1].props.checked, false)
  assert.equal(checks[2].props.checked, true)
  assert.equal(byKey(tree, "prompt-card-submit").props.disabled, false)
  assert.match(nodeText(tree), /Those checked here are checked in its pane, then submitted\./)
  await byKey(tree, "prompt-card-submit").props.onPress()
  assert.equal(callsTo("submitSeveral").length, 1)

  tree = renderer.renderChat(view, makeState({ prompt, chosen: ["1"], promptSending: true }), actions)
  assert.equal(byKey(tree, "prompt-card-submit").props.disabled, true)
  assert.ok(findAll(tree, (n) => n.type === "checkbox").every((c) => c.props.disabled === true))
  await byKey(tree, "prompt-card-submit").props.onPress()
  assert.equal(callsTo("submitSeveral").length, 1)
})

test("review prompt buttons answer and mismatched prompt points at the other chat", async () => {
  const reviewPrompt = {
    who: "worker",
    question: "Review your answers",
    options: [
      { key: "1", label: "Submit answers" },
      { key: "2", label: "Cancel" },
    ],
    id: "p3",
    asked: [],
    review: true,
    draft: false,
    several: false,
    checked: [],
  }
  const { actions, callsTo } = makeActions()
  let tree = renderer.renderChat(view, makeState({ prompt: reviewPrompt }), actions)
  assert.equal(findAll(tree, (n) => n.type === "checkbox").length, 0)
  const cancel = byKey(tree, "prompt-card-review-2-1")
  assert.equal(cancel.props.text, "Cancel")
  await cancel.props.onPress()
  assert.deepEqual(callsTo("answer"), [["answer", "2"]])
  assert.match(nodeText(tree), /As its pane asks/)

  const a2 = makeActions()
  const mismatchPrompt = {
    who: "reviewer",
    question: "Allow?",
    options: [{ key: "1", label: "Yes" }],
    id: "p4",
    asked: [],
    review: false,
    draft: false,
    several: false,
    checked: [],
  }
  tree = renderer.renderChat(
    view,
    makeState({ target: { repo: "bullpen", id: "BP-1", who: "worker" }, prompt: mismatchPrompt }),
    a2.actions,
    makeEditor(""),
  )
  assert.match(nodeText(tree), /Its reviewer is at a prompt: answer it in the reviewer's chat/)
  const open = byKey(tree, "prompt-mismatch-open")
  assert.equal(open.props.text, "Open the reviewer's chat")
  await open.props.onPress()
  assert.deepEqual(a2.callsTo("select"), [["select", { repo: "bullpen", id: "BP-1", who: "reviewer" }]])
  assert.equal(byKey(tree, "prompt-card-option-1-0"), undefined)
  assert.equal(byKey(tree, "chat-composer-field").props.disabled, false)
  assert.equal(byKey(tree, "chat-composer-field").props.placeholder, "Message BP-1's worker")
})

test("composer honors reviewer, closed/absent, unwritable and coordinator modes", async () => {
  let { actions, callsTo } = makeActions()
  const editor = makeEditor("")
  let tree = renderer.renderChat(
    view,
    makeState({
      target: { repo: "bullpen", id: "BP-1", who: "reviewer" },
      item: makeItem({ who: "reviewer" }),
    }),
    actions,
    editor,
  )
  let field = byKey(tree, "chat-composer-field")
  assert.equal(field.props.placeholder, "Message BP-1's worker")
  assert.equal(field.props.disabled, false)
  assert.match(nodeText(tree), /Goes to its worker/)
  const workerBtn = byKey(tree, "chat-who-worker")
  const reviewerBtn = byKey(tree, "chat-who-reviewer")
  assert.equal(workerBtn.props.pressed, false)
  assert.equal(workerBtn.props.disabled, false)
  assert.equal(reviewerBtn.props.pressed, true)
  assert.equal(reviewerBtn.props.disabled, true)
  await workerBtn.props.onPress()
  assert.deepEqual(callsTo("select"), [["select", { repo: "bullpen", id: "BP-1", who: "worker" }]])
  await reviewerBtn.props.onPress()
  assert.equal(callsTo("select").length, 1)

  tree = renderer.renderChat(view, makeState({ item: makeItem({ group: "done", status: "closed" }) }), actions, editor)
  field = byKey(tree, "chat-composer-field")
  assert.equal(field.props.disabled, true)
  assert.match(nodeText(tree), /It isn't running: there's nothing to type to\./)
  assert.equal(byKey(tree, "composer-send").props.disabled, true)
  assert.equal(byKey(tree, "composer-send-now").props.disabled, true)

  tree = renderer.renderChat(view, makeState({ item: undefined }), actions, editor)
  assert.equal(byKey(tree, "chat-composer-field").props.disabled, true)
  assert.match(nodeText(tree), /It isn't running: there's nothing to type to\./)

  tree = renderer.renderChat(view, makeState({ writable: false, draft: "hello" }), actions, editor)
  assert.equal(byKey(tree, "chat-composer-field").props.disabled, true)
  assert.match(nodeText(tree), /It isn't running: there's nothing to type to\./)

  const a2 = makeActions()
  const coordItem = makeItem({ kind: "coordinator", id: "c1", who: "worker", title: "", status: "working" })
  const coordTarget = { repo: "bullpen", id: "c1", who: "worker" }
  tree = renderer.renderChat(
    view,
    makeState({ coordinator: true, item: coordItem, target: coordTarget }),
    a2.actions,
    editor,
  )
  const txt = nodeText(tree)
  assert.match(txt, /Coordinator/)
  assert.ok(!txt.includes("Reviewer"))
  assert.equal(byKey(tree, "chat-who-worker"), undefined)
  assert.equal(byKey(tree, "chat-who-reviewer"), undefined)
  assert.equal(byKey(tree, "chat-composer-field").props.placeholder, "Message c1, bullpen's coordinator")
  assert.equal(renderer.chatTitle(makeState({ item: coordItem, target: coordTarget, coordinator: true })), "c1")
  assert.equal(renderer.chatTitle(makeState()), "Fix the chat")
  assert.equal(renderer.chatTitle(makeState({ item: undefined })), "BP-1")
  assert.equal(renderer.chatTitle(makeState({ target: undefined, item: undefined })), "Chat")
})

test("composer sends editor text, draft fallback, Send now, submit and Send all now", async () => {
  const editor = makeEditor("Hello team")
  const { actions, callsTo } = makeActions()
  let tree = renderer.renderChat(view, makeState({ draft: "" }), actions, editor)
  const field = byKey(tree, "chat-composer-field")
  assert.equal(field.props.editor, editor)
  assert.equal(field.props.disabled, false)
  assert.equal(byKey(tree, "composer-send").props.disabled, false)
  await byKey(tree, "composer-send").props.onPress()
  assert.deepEqual(callsTo("send"), [["send", "Hello team"]])
  await byKey(tree, "composer-send-now").props.onPress()
  assert.deepEqual(callsTo("send")[1], ["send", "Hello team", { now: true }])
  await field.props.onSubmit({ kind: "submit", text: "Typed text" })
  assert.deepEqual(callsTo("send")[2], ["send", "Typed text"])

  editor.SetText("")
  tree = renderer.renderChat(view, makeState({ draft: "stale" }), actions, editor)
  assert.equal(byKey(tree, "composer-send").props.disabled, true)
  assert.equal(byKey(tree, "composer-send-now").props.disabled, true)
  await byKey(tree, "composer-send").props.onPress()
  assert.equal(callsTo("send").length, 3)

  const a2 = makeActions()
  tree = renderer.renderChat(view, makeState({ draft: "Draft text" }), a2.actions)
  assert.equal(byKey(tree, "chat-composer-field"), undefined)
  assert.match(nodeText(tree), /Draft text/)
  assert.equal(byKey(tree, "composer-send").props.disabled, false)
  await byKey(tree, "composer-send").props.onPress()
  assert.deepEqual(a2.callsTo("send"), [["send", "Draft text"]])

  tree = renderer.renderChat(view, makeState({ error: "Connection refused" }), a2.actions)
  assert.match(nodeText(tree), /Connection refused/)

  tree = renderer.renderChat(view, makeState({ item: makeItem({ status: "idle" }) }), a2.actions)
  assert.match(nodeText(tree), /⌘⏎ sends/)
  tree = renderer.renderChat(view, makeState({ item: makeItem({ status: "working" }) }), a2.actions)
  assert.match(nodeText(tree), /Send now takes it in at once/)

  const queued = { id: "q1", at: 0, kind: "queued", text: "waiting in queue" }
  tree = renderer.renderChat(view, makeState({ chat: makeChat({ items: [queued] }) }), a2.actions)
  const sendAll = byKey(tree, "composer-send-all-now")
  assert.equal(sendAll.props.disabled, false)
  await sendAll.props.onPress()
  assert.equal(a2.callsTo("sendNowAll").length, 1)

  tree = renderer.renderChat(
    view,
    makeState({ writable: false, chat: makeChat({ items: [queued] }) }),
    a2.actions,
  )
  assert.equal(byKey(tree, "composer-send-all-now").props.disabled, true)

  tree = renderer.renderChat(view, makeState(), a2.actions)
  assert.equal(byKey(tree, "composer-send-all-now").props.disabled, true)
})

test("coordinator ask card replies with draft and failed sends retry/edit", async () => {
  const editor = makeEditor("")
  const ask = { why: "Which branch should I use?" }
  const item = makeItem({ coordinator: "c1" })
  const { actions, callsTo } = makeActions()
  let tree = renderer.renderChat(view, makeState({ item, ask, draft: "" }), actions, editor)
  let txt = nodeText(tree)
  assert.ok(txt.includes("Which branch should I use?"))
  assert.ok(txt.includes("Reply to the coordinator"))
  assert.ok(txt.includes("Goes to c1, not to BP-1's worker."))
  assert.equal(byKey(tree, "ask-card-reply").props.disabled, true)

  tree = renderer.renderChat(view, makeState({ item, ask, draft: "main" }), actions, editor)
  const reply = byKey(tree, "ask-card-reply")
  assert.equal(reply.props.disabled, false)
  await reply.props.onPress()
  assert.equal(callsTo("sendReply").length, 1)

  tree = renderer.renderChat(
    view,
    makeState({ item, ask, draft: "main", writable: false }),
    actions,
    editor,
  )
  assert.equal(byKey(tree, "ask-card-reply").props.disabled, true)

  const same = { repo: "bullpen", id: "BP-1", who: "worker" }
  const other = { repo: "other", id: "BP-2", who: "worker" }
  const sends = [
    makeSend({ id: 1, state: "waiting", text: "Waiting words", target: same }),
    makeSend({ id: 2, state: "going", text: "Going words", target: same }),
    makeSend({ id: 3, state: "refused", text: "Failed words", why: "It wasn't sent: refused", target: same }),
    makeSend({ id: 4, state: "unknown", text: "Maybe words", why: "No answer came", target: same }),
    makeSend({ id: 5, state: "taken", text: "Landed words", itemId: "item-9", target: same }),
    makeSend({ id: 6, state: "taken", text: "Taken words", said: "sent", target: same }),
    makeSend({ id: 7, state: "taken", text: "Landed flag words", landed: true, target: same }),
    makeSend({ id: 8, state: "waiting", text: "Other repo words", target: other }),
  ]
  const a2 = makeActions({ edit: (id) => (id === 3 ? "edited raw" : null) })
  tree = renderer.renderChat(
    view,
    makeState({
      target: { repo: "bullpen", id: "BP-1", who: "reviewer" },
      item: makeItem({ who: "reviewer" }),
      sends,
      draft: "",
    }),
    a2.actions,
    editor,
  )
  txt = nodeText(tree)
  assert.ok(txt.includes("Waiting words"))
  assert.ok(txt.includes("Waiting: it goes after the one before it"))
  assert.ok(txt.includes("Going words"))
  assert.ok(txt.includes("On its way…"))
  assert.ok(txt.includes("Failed words"))
  assert.ok(txt.includes("It wasn't sent: refused"))
  assert.ok(txt.includes("Maybe words"))
  assert.ok(txt.includes("No answer came"))
  assert.ok(txt.includes("Taken words"))
  assert.ok(txt.includes("Sent."))
  assert.ok(!txt.includes("Landed words"))
  assert.ok(!txt.includes("Landed flag words"))
  assert.ok(!txt.includes("Other repo words"))

  const retries = findAll(tree, (n) => n.type === "button" && n.props.text === "Retry")
  const edits = findAll(tree, (n) => n.type === "button" && n.props.text === "Edit")
  assert.equal(retries.length, 2)
  assert.equal(edits.length, 2)
  assert.equal(a2.callsTo("retry").length, 0)
  assert.equal(a2.callsTo("edit").length, 0)
  await retries[0].props.onPress()
  assert.deepEqual(a2.callsTo("retry"), [["retry", 3]])
  assert.ok(txt.includes("Retry sends it again; Edit puts its words back in the box."))
  editor.SetText("typed since")
  await edits[0].props.onPress()
  assert.deepEqual(a2.callsTo("edit"), [["edit", 3]])
  assert.deepEqual(a2.callsTo("setDraft"), [["setDraft", "edited raw\ntyped since"]])
  assert.equal(editor.Text(), "edited raw\ntyped since")

  const a3 = makeActions({ edit: () => null })
  tree = renderer.renderChat(view, makeState({ sends: [sends[2]] }), a3.actions, editor)
  await findAll(tree, (n) => n.type === "button" && n.props.text === "Edit")[0].props.onPress()
  assert.equal(a3.callsTo("edit").length, 1)
  assert.equal(a3.callsTo("setDraft").length, 0)
})

test("header actions, Worker/Reviewer toggle and loading/stale indicators", async () => {
  const { actions, callsTo } = makeActions()
  let tree = renderer.renderChat(
    view,
    makeState({
      loading: true,
      chat: makeChat({ refreshing: true, stale: true }),
    }),
    actions,
  )
  const txt = nodeText(tree)
  assert.match(txt, /Fix the chat/)
  assert.match(txt, /bullpen\/BP-1/)
  assert.match(txt, /Worker/)
  assert.match(txt, /Status: working/)
  assert.match(txt, /Loading…/)
  assert.match(txt, /Refreshing…/)
  assert.match(txt, /This chat may be out of date\./)
  assert.equal(byKey(tree, "chat-refresh").props.disabled, true)
  await byKey(tree, "chat-refresh").props.onPress()
  assert.equal(callsTo("refresh").length, 0)
  await byKey(tree, "chat-review").props.onPress()
  await byKey(tree, "chat-open-web").props.onPress()
  assert.equal(callsTo("openReview").length, 1)
  assert.equal(callsTo("openWeb").length, 1)

  const reviewer = byKey(tree, "chat-who-reviewer")
  assert.equal(reviewer.props.pressed, false)
  assert.equal(reviewer.props.disabled, false)
  await reviewer.props.onPress()
  assert.deepEqual(callsTo("select"), [["select", { repo: "bullpen", id: "BP-1", who: "reviewer" }]])
  const worker = byKey(tree, "chat-who-worker")
  assert.equal(worker.props.pressed, true)
  assert.equal(worker.props.disabled, true)
  await worker.props.onPress()
  assert.equal(callsTo("select").length, 1)

  const a2 = makeActions()
  tree = renderer.renderChat(view, makeState({ loading: false, chat: makeChat() }), a2.actions)
  assert.equal(byKey(tree, "chat-refresh").props.disabled, false)
  await byKey(tree, "chat-refresh").props.onPress()
  assert.equal(a2.callsTo("refresh").length, 1)

  tree = renderer.renderChat(view, makeState({ chat: makeChat({ status: "loading" }) }), a2.actions)
  assert.equal(byKey(tree, "chat-refresh").props.disabled, true)
})

test("module only imports @opencode/ui and local render helpers at runtime and exports pure functions", () => {
  assert.ok(runtimeImports.includes("@opencode/ui"))
  assert.ok(runtimeImports.length >= 2)
  for (const name of runtimeImports) {
    assert.ok(
      name === "@opencode/ui" || /^\.\/chat-render-[a-z]+$/.test(name),
      "unexpected runtime import: " + name,
    )
    assert.ok(!/^\.\/(chat-wire|shared)$/.test(name))
  }
  assert.equal(typeof renderer.renderChat, "function")
  assert.equal(typeof renderer.renderChatItem, "function")
  assert.equal(typeof renderer.chatTitle, "function")
  assert.equal(typeof renderer.expectedPromptWho, "function")
  assert.equal(typeof renderer.visibleSends, "function")
  assert.equal(renderer.MAX_RENDERED_ITEMS, 200)
  for (const banned of ["fetch(", "setTimeout", "setInterval", "document.", "window."]) {
    assert.ok(!source.includes(banned), "source must not contain " + banned)
  }
  assert.deepEqual(textNodes(renderer.renderChat(view, makeState(), makeActions().actions)), textNodes(renderer.renderChat(view, makeState(), makeActions().actions)))
})
