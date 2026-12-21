"use strict"

const { test, after } = require("node:test")
const assert = require("node:assert/strict")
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

const ts = loadTypescript()
const wireSource = path.join(__dirname, "..", "gui", "chat-wire.ts")
const sharedCandidates = [
  path.join(__dirname, "..", "gui", "shared.ts"),
  "/tmp/opencode/bullpen-gui-BckXDw/shared.ts",
]
const sharedSource = sharedCandidates.find((p) => fs.existsSync(p))
if (!sharedSource) throw new Error("shared.ts not found in opencode-desktop/gui or the scratch contract")

const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "bullpen-m2-"))
function compile(name, source) {
  const out = ts.transpileModule(source, {
    fileName: name + ".ts",
    compilerOptions: {
      target: ts.ScriptTarget.ES2021,
      module: ts.ModuleKind.CommonJS,
      isolatedModules: true,
    },
  })
  fs.writeFileSync(path.join(scratch, name + ".cjs"), out.outputText)
}
compile("shared", fs.readFileSync(sharedSource, "utf8"))
compile("chat-wire", fs.readFileSync(wireSource, "utf8"))
const wire = require(path.join(scratch, "chat-wire.cjs"))

after(() => {
  fs.rmSync(scratch, { recursive: true, force: true })
})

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

test("wire paths use bridge.path with who/before query encoding per route", async () => {
  const repo = "my repo"
  const id = "BP 3"
  const target = { repo, id, who: "reviewer" }
  const item = taskItem({ repo, id, who: "reviewer" })
  const bridge = makeBridge({ current: target, items: [item] })
  bridge._get = (p) => {
    if (p.startsWith("/api/chat/")) {
      return Promise.resolve({
        source: "recorded",
        why: null,
        more: true,
        items: [{ id: "first/ id", kind: "you", text: "hi", at: 5 }],
        cursor: 1,
        transcript: "t",
      })
    }
    return Promise.resolve(null)
  }
  const c = wire.createChatController(bridge)
  await tick()
  assert.equal(bridge.calls.get[0], "/api/chat/my%20repo/BP%203?who=reviewer")
  assert.equal(bridge.calls.get[1], "/api/prompt/my%20repo/BP%203")
  assert.equal(bridge.calls.path.some((x) => x.kind === "prompt" && !x.target.who), false)
  await c.actions.loadEarlier()
  assert.equal(bridge.calls.get.at(-1), "/api/chat/my%20repo/BP%203?who=reviewer&before=first%2F%20id")
  c.dispose()

  const b2 = makeBridge({ current: C1, items: [coordItem()] })
  b2._get = (p) => {
    if (p.startsWith("/api/chat/")) {
      return Promise.resolve({
        source: "recorded",
        why: null,
        more: true,
        items: [{ id: "x/y", kind: "you", text: "hi", at: 1 }],
        cursor: 1,
        transcript: "t",
      })
    }
    return Promise.resolve(null)
  }
  const c2 = wire.createChatController(b2)
  await tick()
  assert.equal(b2.calls.get[0], "/api/chat/bullpen/c1")
  assert.equal(b2.calls.get[1], "/api/prompt/bullpen/c1")
  await c2.actions.loadEarlier()
  assert.equal(b2.calls.get.at(-1), "/api/chat/bullpen/c1?before=x%2Fy")
  c2.dispose()
})

test("htmlToText strips tags/scripts/images address and decodes entities", () => {
  const out = wire.htmlToText(
    '<h2>Heading</h2><p>Hello &amp; &lt;b&gt; &#39;x&#39; &quot;q&quot; a&nbsp;b</p>' +
      '<script>alert("bad")</script>' +
      '<img src="https://evil.example/x.png" alt="Alt text">' +
      '<a href="https://example.com/a?b=1&amp;c=2">link</a> ' +
      '<a href="javascript:alert(1)">badlink</a> <a href="/rel">rel</a>',
  )
  assert.equal(/<h2|<script|<img|<a\s/i.test(out), false)
  assert.equal(out.includes("alert(\"bad\")"), false)
  assert.equal(out.includes("src="), false)
  assert.equal(out.includes("evil.example"), false)
  assert.equal(out.includes("javascript:"), false)
  assert.ok(out.includes("**Heading**"))
  assert.ok(out.includes("Hello & <b> 'x' \"q\" a b"))
  assert.ok(out.includes("Alt text"))
  assert.ok(out.includes("link (https://example.com/a?b=1&c=2)"))
  assert.ok(out.includes("badlink"))
  assert.ok(out.includes("rel"))
  assert.equal(wire.htmlToText("<p>one</p><p>two</p>"), "one\n\ntwo")
  assert.equal(wire.htmlToText("<p>a<br>b</p>"), "a\nb")
  assert.equal(wire.htmlToText("<script>x()</script>ok"), "ok")
  assert.equal(wire.htmlToText(null), "")
})

test("parseChat and parsePrompt normalize malformed shapes safely", () => {
  const empty = wire.parseChat(null)
  assert.deepEqual(empty, {
    agent: null,
    source: "none",
    why: null,
    items: [],
    cursor: null,
    transcript: null,
    more: false,
  })
  const junk = wire.parseChat({ source: 7, items: "nope", more: "yes" })
  assert.equal(junk.source, "none")
  assert.deepEqual(junk.items, [])
  assert.equal(junk.more, false)
  assert.deepEqual(wire.parseChat([]).items, [])

  const page = wire.parseChat({
    agent: { repo: "r", id: "t", who: "worker", agy: true, junk: "x" },
    source: "recorded",
    why: null,
    more: true,
    cursor: 12,
    transcript: "t",
    items: [
      {
        id: "s1",
        kind: "said",
        at: "2026-01-02T03:04:05Z",
        html: "<p>Hi <em>there</em></p><script>x()</script>",
        text: "SHOULD NOT WIN",
      },
      {
        id: "q1",
        kind: "question",
        at: 123,
        questions: [
          {
            question: "Q?",
            header: "H",
            multiSelect: true,
            options: [{ label: "A", description: "B", extra: "drop" }],
            junk: 1,
          },
        ],
        answers: { "Q?": "A", ignored: 4 },
      },
      {
        id: "t1",
        kind: "tools",
        at: 124,
        summary: "Used tools",
        doing: "Running x",
        ms: 40,
        calls: [{ name: "Bash", what: "ls", state: "done", tail: "ok", error: null, secret: "x" }],
      },
      { id: "u1", kind: "mystery", at: "bad", html: "<b>only html</b>" },
      { id: "g1", kind: "queued", at: 125, text: "gone", gone: true },
      { id: "bad" },
      { kind: "you", text: "no id" },
    ],
  })
  assert.equal(page.items.length, 4)
  assert.equal(page.agent.agy, true)
  assert.equal("junk" in page.agent, false)
  const s = page.items[0]
  assert.equal(s.kind, "said")
  assert.equal(s.text, "Hi there")
  assert.equal("html" in s, false)
  assert.equal(typeof s.at, "number")
  assert.ok(s.at > 0)
  const q = page.items[1]
  assert.deepEqual(q.questions, [
    { question: "Q?", header: "H", multiSelect: true, options: [{ label: "A", description: "B" }] },
  ])
  assert.deepEqual(q.answers, { "Q?": "A" })
  const t = page.items[2]
  assert.equal(t.summary, "Used tools")
  assert.equal(t.ms, 40)
  assert.equal(t.calls.length, 1)
  assert.equal(t.calls[0].name, "Bash")
  assert.equal("secret" in t.calls[0], false)
  const u = page.items[3]
  assert.equal(u.kind, "mystery")
  assert.equal(u.text, "only html")
  assert.equal(u.at, 0)

  assert.equal(wire.parsePrompt(null), null)
  assert.equal(wire.parsePrompt({}), null)
  assert.equal(wire.parsePrompt({ id: "x" }), null)
  assert.equal(wire.parsePrompt({ id: "  ", question: "Q" }), null)
  assert.equal(wire.parsePrompt("x"), null)
  const p = wire.parsePrompt({
    who: "worker",
    question: "Q?",
    options: [
      { key: "1", label: "Yes" },
      { key: "1", label: "Dup" },
      { key: 2, label: "Bad" },
      { key: "2", label: "No" },
    ],
    id: "a1b2",
    asked: ["Bash", 5],
    review: true,
    draft: false,
    several: true,
    checked: ["2", "9", "2"],
  })
  assert.equal(p.id, "a1b2")
  assert.equal(p.who, "worker")
  assert.deepEqual(p.options, [
    { key: "1", label: "Yes" },
    { key: "2", label: "No" },
  ])
  assert.deepEqual(p.asked, ["Bash"])
  assert.equal(p.review, true)
  assert.equal(p.draft, false)
  assert.equal(p.several, true)
  assert.deepEqual(p.checked, ["2", "9"])
})

test("selection switch ignores stale responses and preserves per-target drafts", async () => {
  const pendingA = { chat: deferred(), prompt: deferred() }
  let phase = "A1"
  const bridge = makeBridge({
    current: BP3,
    items: [taskItem(), taskItem({ id: "BP-4", title: "Other" })],
  })
  bridge._get = (p) => {
    const isChat = p.startsWith("/api/chat/")
    if (phase === "A1" && p.includes("/BP-3")) {
      return isChat ? pendingA.chat.promise : pendingA.prompt.promise
    }
    if (p.includes("/BP-4")) {
      return Promise.resolve(
        isChat
          ? {
              source: "recorded",
              why: null,
              more: false,
              items: [{ id: "b1", kind: "you", text: "B chat", at: 1 }],
              cursor: 1,
              transcript: "t",
            }
          : null,
      )
    }
    return Promise.resolve(
      isChat
        ? {
            source: "recorded",
            why: null,
            more: false,
            items: [{ id: "a2", kind: "you", text: "A fresh", at: 2 }],
            cursor: 2,
            transcript: "t",
          }
        : null,
    )
  }
  const c = wire.createChatController(bridge)
  c.actions.setDraft("draft A")
  assert.equal(c.getState().draft, "draft A")

  c.actions.select(BP4)
  await tick()
  let st = c.getState()
  assert.equal(st.target.id, "BP-4")
  assert.equal(st.chat.status, "ok")
  assert.equal(st.chat.items[0].id, "b1")
  assert.equal(st.draft, "")
  c.actions.setDraft("draft B")
  assert.equal(c.getState().draft, "draft B")

  phase = "A2"
  c.actions.select(BP3)
  await tick()
  st = c.getState()
  assert.equal(st.target.id, "BP-3")
  assert.equal(st.chat.items[0].id, "a2")
  assert.equal(st.draft, "draft A")

  pendingA.chat.resolve({
    source: "title",
    why: "stale",
    more: true,
    items: [{ id: "stale", kind: "you", text: "STALE", at: 0 }],
    cursor: 99,
    transcript: "old",
  })
  pendingA.prompt.reject(new Error("stale prompt failed"))
  await tick()
  st = c.getState()
  assert.equal(st.chat.items[0].id, "a2")
  assert.equal(st.chat.source, "recorded")
  assert.equal(st.promptError, "")
  assert.equal(st.draft, "draft A")

  c.actions.select(BP4)
  await tick()
  assert.equal(c.getState().draft, "draft B")
  c.dispose()
})

test("prompt answer pins id, guards duplicate clicks and ignores stale prompt replies", async () => {
  let promptRaw = {
    who: "worker",
    question: "Proceed?",
    options: [
      { key: "1", label: "Yes" },
      { key: "2", label: "No" },
    ],
    id: "aa11",
    asked: ["Bash command"],
    review: false,
    draft: false,
    several: false,
    checked: [],
  }
  let answerDeferred = deferred()
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: [], cursor: 0, transcript: "t" })
      : Promise.resolve(promptRaw)
  bridge._post = (p, body) => {
    assert.ok(p.endsWith("/answer"))
    return answerDeferred.promise
  }
  const notes = []
  const c = wire.createChatController(bridge, { notify: (m, bad) => notes.push({ m, bad }) })
  await tick()
  let st = c.getState()
  assert.equal(st.prompt.id, "aa11")
  assert.equal(st.promptLoading, false)
  assert.equal(st.promptError, "")

  await c.actions.answer("9")
  assert.equal(bridge.calls.post.length, 0)
  assert.ok(c.getState().promptRefused)

  const p1 = c.actions.answer("1")
  const p2 = c.actions.answer("2")
  assert.equal(c.getState().promptSending, true)
  assert.equal(bridge.calls.post.length, 1)
  assert.deepEqual(bridge.calls.post[0].body, { key: "1", prompt: "aa11" })
  assert.equal(bridge.calls.post[0].path, "/api/act/bullpen/BP-3/answer")
  answerDeferred.resolve({ ok: true, said: "pressed", error: "" })
  await Promise.all([p1, p2])
  st = c.getState()
  assert.equal(st.promptSending, false)
  assert.equal(st.promptSentKey, "1")
  assert.equal(st.promptRefused, "")
  assert.equal(st.prompt.id, "aa11")
  await c.actions.answer("1")
  assert.equal(bridge.calls.post.length, 1)

  promptRaw = { ...promptRaw, id: "bb22", question: "Second?" }
  await c.actions.refresh()
  assert.equal(c.getState().prompt.id, "bb22")
  assert.equal(c.getState().promptSentKey, "")
  const staleAnswer = deferred()
  bridge._post = () => staleAnswer.promise
  const p3 = c.actions.answer("1")
  assert.equal(bridge.calls.post.length, 2)
  promptRaw = {
    ...promptRaw,
    id: "cc33",
    question: "Third?",
    options: [{ key: "1", label: "OK" }],
  }
  await c.actions.refresh()
  assert.equal(c.getState().prompt.id, "cc33")
  assert.equal(c.getState().promptSending, false)
  staleAnswer.reject(new Error("refused: wrong prompt"))
  await p3
  st = c.getState()
  assert.equal(st.prompt.id, "cc33")
  assert.equal(st.promptRefused, "")
  assert.equal(st.promptSentKey, "")
  assert.equal(notes.length, 0)
  c.dispose()
})

test("several prompt toggles chosen options, orders submit keys, and review answers use option key", async () => {
  let promptRaw = {
    who: "worker",
    question: "Pick",
    options: [
      { key: "1", label: "A" },
      { key: "2", label: "B" },
      { key: "3", label: "C" },
    ],
    id: "dd44",
    asked: [],
    review: false,
    draft: false,
    several: true,
    checked: ["2", "3", "9"],
  }
  const posts = []
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: [], cursor: 0, transcript: "t" })
      : Promise.resolve(promptRaw)
  bridge._post = (p, body) => {
    const d = deferred()
    posts.push({ p, body, d })
    return d.promise
  }
  const c = wire.createChatController(bridge)
  await tick()
  assert.deepEqual(c.getState().chosen, ["2", "3"])
  c.actions.choose("9")
  assert.deepEqual(c.getState().chosen, ["2", "3"])
  c.actions.choose("1")
  assert.deepEqual(c.getState().chosen, ["1", "2", "3"])
  c.actions.choose("2")
  assert.deepEqual(c.getState().chosen, ["1", "3"])
  const sub = c.actions.submitSeveral()
  assert.equal(posts.length, 1)
  assert.deepEqual(posts[0].body, { key: "1,3", prompt: "dd44" })
  posts[0].d.resolve({ ok: true, said: "", error: "" })
  await sub
  assert.equal(c.getState().promptSentKey, "1,3")

  promptRaw = { ...promptRaw, id: "ee55", checked: [] }
  await c.actions.refresh()
  assert.deepEqual(c.getState().chosen, [])
  await c.actions.submitSeveral()
  assert.equal(posts.length, 1)
  assert.ok(c.getState().promptRefused)

  promptRaw = {
    who: "worker",
    question: "Review your answers",
    options: [
      { key: "1", label: "Submit answers" },
      { key: "2", label: "Cancel" },
    ],
    id: "ff66",
    asked: [],
    review: true,
    draft: false,
    several: false,
    checked: [],
  }
  await c.actions.refresh()
  const rev = c.actions.answer("1")
  assert.equal(posts.length, 2)
  assert.deepEqual(posts[1].body, { key: "1", prompt: "ff66" })
  posts[1].d.resolve({ ok: true, said: "", error: "" })
  await rev
  assert.equal(c.getState().promptSentKey, "1")
  c.dispose()
})

test("send queue posts sequentially per agent, independently per target, with real bodies", async () => {
  const postCalls = []
  const deferreds = []
  const bridge = makeBridge({
    current: BP3,
    items: [taskItem(), taskItem({ id: "BP-4" }), coordItem()],
  })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: [], cursor: 0, transcript: "t" })
      : Promise.resolve(null)
  bridge._post = (p, body) => {
    const d = deferred()
    postCalls.push({ p, body })
    deferreds.push(d)
    return d.promise
  }
  const c = wire.createChatController(bridge)
  await tick()

  c.actions.setDraft("hello\nworld")
  const p1 = c.actions.send(c.getState().draft)
  assert.equal(c.getState().draft, "")
  const p2 = c.actions.send("second")
  assert.equal(postCalls.length, 1)
  assert.equal(postCalls[0].p, "/api/act/bullpen/BP-3/tell")
  assert.equal(postCalls[0].body.text, "hello world")
  assert.match(postCalls[0].body.send, /^[A-Za-z0-9-]{8,64}$/)
  assert.equal("now" in postCalls[0].body, false)
  assert.equal("others" in postCalls[0].body, false)
  const uid1 = postCalls[0].body.send

  c.actions.select(BP4)
  await tick()
  const p3 = c.actions.send("other target")
  assert.equal(postCalls.length, 2)
  assert.equal(postCalls[1].p, "/api/act/bullpen/BP-4/tell")
  assert.equal(postCalls[1].body.text, "other target")
  assert.equal(postCalls.some((x) => x.body.text === "second"), false)

  deferreds[0].resolve({ ok: true, said: "sent", error: "" })
  await p1
  await tick()
  assert.equal(postCalls.length, 3)
  assert.equal(postCalls[2].p, "/api/act/bullpen/BP-3/tell")
  assert.equal(postCalls[2].body.text, "second")
  assert.notEqual(postCalls[2].body.send, uid1)
  deferreds[1].resolve({ ok: true, said: "sent", error: "" })
  deferreds[2].resolve({ ok: true, said: "sent", error: "" })
  await Promise.all([p2, p3])
  assert.equal(c.getState().sends.every((s) => s.state === "taken"), true)

  const beforeEmpty = postCalls.length
  await c.actions.send("  \n\n ")
  assert.equal(postCalls.length, beforeEmpty)

  c.actions.select(C1)
  await tick()
  const pC = c.actions.send("hi coordinator")
  const idxC = postCalls.length - 1
  assert.equal(postCalls[idxC].p, "/api/act/bullpen/c1/tell")
  assert.equal(postCalls[idxC].body.text, "hi coordinator")
  deferreds[idxC].resolve({ ok: true, said: "sent", error: "" })
  await pC

  c.actions.select(BP4)
  await tick()
  const pNow = c.actions.send("right now", { now: true })
  const idxN = postCalls.length - 1
  assert.equal(postCalls[idxN].p, "/api/act/bullpen/BP-4/tell")
  assert.equal(postCalls[idxN].body.text, "right now")
  assert.equal(postCalls[idxN].body.now, true)
  assert.equal(postCalls[idxN].body.others, 0)
  deferreds[idxN].resolve({ ok: true, said: "sent", error: "" })
  await pNow
  c.dispose()
})

test("send refuses when not writable or blocked by prompt; ask and reply use drafts", async () => {
  let promptRaw = {
    who: "worker",
    question: "Proceed?",
    options: [
      { key: "1", label: "Yes" },
      { key: "2", label: "No" },
    ],
    id: "aa11",
    asked: [],
    review: false,
    draft: false,
    several: false,
    checked: [],
  }
  const notes = []
  const bridge = makeBridge({ current: BP3, items: [taskItem({ group: "done", status: "closed" })] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: [], cursor: 0, transcript: "t" })
      : Promise.resolve(promptRaw)
  bridge._post = () => Promise.resolve({ ok: true, said: "sent", error: "" })
  const c = wire.createChatController(bridge, { notify: (m, bad) => notes.push({ m, bad }) })
  await tick()
  assert.equal(c.getState().writable, false)
  c.actions.setDraft("keep me")
  await c.actions.send("keep me")
  assert.equal(bridge.calls.post.length, 0)
  assert.ok(c.getState().error)
  assert.equal(c.getState().draft, "keep me")
  assert.ok(notes.length > 0 && notes[0].bad === true)

  bridge._setItems([taskItem()])
  bridge._emitFleet()
  assert.equal(c.getState().writable, true)
  assert.equal(c.getState().prompt.who, "worker")
  await c.actions.send("blocked")
  assert.equal(bridge.calls.post.length, 0)
  assert.equal(c.getState().error, "Answer the card above first.")
  assert.equal(c.getState().draft, "keep me")

  bridge._setItems([taskItem({ who: "reviewer" })])
  bridge._emitSelection(BP3R)
  await tick()
  let st = c.getState()
  assert.equal(st.target.who, "reviewer")
  assert.equal(st.prompt.who, "worker")
  const sent = c.actions.send("to worker")
  await tick()
  assert.equal(bridge.calls.post.length, 1)
  assert.equal(bridge.calls.post[0].path, "/api/act/bullpen/BP-3/tell")
  await sent

  bridge._setItems([taskItem({ who: "reviewer", ask: true, why: "Which branch?" })])
  bridge._emitFleet()
  assert.deepEqual(c.getState().ask, { why: "Which branch?" })
  c.actions.setDraft("main")
  const pr = c.actions.sendReply()
  await pr
  assert.equal(bridge.calls.post.length, 2)
  assert.equal(bridge.calls.post[1].path, "/api/act/bullpen/BP-3/reply")
  assert.equal(bridge.calls.post[1].body.text, "main")
  assert.match(bridge.calls.post[1].body.send, /^[A-Za-z0-9-]{8,64}$/)
  assert.equal(c.getState().draft, "")

  bridge._setItems([taskItem({ who: "reviewer", task: { ask: true, why: "Nested why" } })])
  bridge._emitFleet()
  assert.deepEqual(c.getState().ask, { why: "Nested why" })

  bridge._setItems([])
  bridge._emitFleet()
  st = c.getState()
  assert.equal(st.writable, false)
  assert.equal(st.item, undefined)
  assert.equal(st.ask, null)
  await c.actions.send("gone")
  assert.equal(bridge.calls.post.length, 2)
  c.dispose()
})

test("send payload outcomes, retry IDs and waiting-behind refusal", async () => {
  const posts = []
  const deferreds = []
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: [], cursor: 0, transcript: "t" })
      : Promise.resolve(null)
  bridge._post = (p, body) => {
    const d = deferred()
    posts.push({ p, body })
    deferreds.push(d)
    return d.promise
  }
  const notes = []
  const c = wire.createChatController(bridge, { notify: (m, bad) => notes.push({ m, bad }) })
  await tick()

  const p1 = c.actions.send("ok send")
  deferreds[0].resolve({ ok: true, said: "typed it", error: "" })
  await p1
  let rec = c.getState().sends[0]
  assert.equal(rec.state, "taken")
  assert.equal(rec.said, "typed it")
  assert.equal(rec.why, "")
  assert.equal(c.actions.edit(rec.id), null)

  const p2 = c.actions.send("will fail")
  const p3 = c.actions.send("behind")
  assert.equal(posts.length, 2)
  deferreds[1].resolve({ ok: false, error: "task is busy nothing was sent" })
  await Promise.all([p2, p3])
  let st = c.getState()
  assert.equal(posts.length, 2)
  const r2 = st.sends.find((s) => s.text === "will fail")
  const r3 = st.sends.find((s) => s.text === "behind")
  assert.equal(r2.state, "refused")
  assert.match(r2.why, /Not sent|nothing was sent/i)
  assert.equal(r3.state, "refused")
  assert.equal(r3.why, wire.BEHIND)
  const uid2 = r2.uid

  const retry2 = c.actions.retry(r2.id)
  assert.equal(posts.length, 3)
  assert.equal(posts[2].body.text, "will fail")
  assert.notEqual(posts[2].body.send, uid2)
  assert.equal(c.getState().sends.find((s) => s.id === r2.id).state, "going")
  assert.equal(c.actions.edit(r2.id), null)
  assert.equal(c.actions.edit(r3.id), "behind")
  assert.equal(c.getState().sends.some((s) => s.id === r3.id), false)
  deferreds[2].resolve({ ok: true, said: "sent", error: "" })
  await retry2
  rec = c.getState().sends.find((s) => s.id === r2.id)
  assert.equal(rec.state, "taken")

  const p4 = c.actions.send("maybe typed")
  const idx4 = posts.length - 1
  deferreds[idx4].resolve({ ok: false, unknown: true, error: "typed then failed." })
  await p4
  let r4 = c.getState().sends.find((s) => s.text === "maybe typed")
  assert.equal(r4.state, "unknown")
  assert.equal(r4.maybe, true)
  assert.equal(r4.again, false)
  assert.match(r4.why, /may have been sent/i)
  const uid4 = r4.uid

  const retry4 = c.actions.retry(r4.id)
  const idx5 = posts.length - 1
  assert.notEqual(posts[idx5].body.send, uid4)
  assert.equal(c.getState().sends.find((s) => s.id === r4.id).again, false)
  deferreds[idx5].resolve({ ok: true, said: "sent", error: "" })
  await retry4
  r4 = c.getState().sends.find((s) => s.id === r4.id)
  assert.equal(r4.state, "taken")

  bridge._post = () =>
    Promise.reject(new Error("Bullpen request failed (HTTP 409): BP-3 is busy: its tell is still running"))
  await c.actions.send("conflict")
  const rc = c.getState().sends.find((s) => s.text === "conflict")
  assert.equal(rc.state, "refused")
  assert.match(rc.why, /Not sent: BP-3 is busy/)
  const uidConflict = rc.uid
  bridge._post = () => Promise.reject(new Error("Bullpen request failed (HTTP 502): bad gateway"))
  await c.actions.send("gateway")
  const rg = c.getState().sends.find((s) => s.text === "gateway")
  assert.equal(rg.state, "unknown")
  assert.equal(rg.why, wire.LOST)
  assert.equal(rg.maybe, false)
  bridge._post = () => Promise.reject(new Error("Invalid Bullpen API path: /api/act/bullpen/BP-3/now"))
  await c.actions.send("bad path")
  const rb = c.getState().sends.find((s) => s.text === "bad path")
  assert.equal(rb.state, "refused")
  assert.match(rb.why, /Invalid Bullpen API path/)
  const postCountBeforeRetry = posts.length
  bridge._post = (p, body) => {
    posts.push({ p, body })
    const d = deferred()
    deferreds.push(d)
    return d.promise
  }
  const retryConflict = c.actions.retry(rc.id)
  assert.equal(posts.length, postCountBeforeRetry + 1)
  assert.notEqual(posts[posts.length - 1].body.send, uidConflict)
  deferreds[deferreds.length - 1].resolve({ ok: true, said: "sent", error: "" })
  await retryConflict

  bridge._post = () => Promise.reject(new Error("Failed to fetch"))
  await c.actions.send("thrown")
  const r5 = c.getState().sends.find((s) => s.text === "thrown")
  assert.equal(r5.state, "unknown")
  assert.equal(r5.why, wire.LOST)
  const uid5 = r5.uid
  const retryPosts = []
  bridge._post = (p, body) => {
    retryPosts.push({ p, body })
    return Promise.resolve({ ok: true, said: "sent", error: "" })
  }
  await c.actions.retry(r5.id)
  assert.equal(retryPosts[0].body.send, uid5)
  assert.equal(c.getState().sends.find((s) => s.id === r5.id).state, "taken")

  bridge._post = () => Promise.reject(new Error("down"))
  await c.actions.send("failed edit")
  const re = c.getState().sends.find((s) => s.text === "failed edit")
  assert.equal(re.state, "unknown")
  assert.equal(c.actions.edit(re.id), "failed edit")
  assert.equal(c.getState().sends.some((s) => s.id === re.id), false)

  const pU1 = c.actions.send("unknown first")
  const pU2 = c.actions.send("waiting behind unknown")
  await Promise.all([pU1, pU2])
  const u1 = c.getState().sends.find((s) => s.text === "unknown first")
  const u2 = c.getState().sends.find((s) => s.text === "waiting behind unknown")
  assert.equal(u1.state, "unknown")
  assert.equal(u2.state, "refused")
  assert.equal(u2.why, wire.BEHIND)
  assert.equal(bridge.calls.post.filter((x) => x.body.text === "waiting behind unknown").length, 0)
  c.dispose()
})

test("composer Send now counts queued messages sent from this page in others", async () => {
  const sent = []
  let items = []
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items, cursor: 1, transcript: "t" })
      : Promise.resolve(null)
  bridge._post = (p, body) => {
    sent.push({ p, body })
    return Promise.resolve({ ok: true, said: "sent", error: "" })
  }
  const c = wire.createChatController(bridge)
  await tick()
  await c.actions.send("one queued")
  assert.equal(sent[0].body.now, undefined)
  items = [{ id: "q1", kind: "queued", text: "one queued", at: 12 }]
  await c.actions.refresh()
  const q = c.getState().sends.find((s) => s.text === "one queued")
  assert.equal(q.itemId, "q1")
  await c.actions.send("two now", { now: true })
  assert.equal(sent[1].p, "/api/act/bullpen/BP-3/tell")
  assert.equal(sent[1].body.now, true)
  assert.equal(sent[1].body.others, 1)
  const now = c.getState().sends.find((s) => s.text === "two now")
  assert.equal(now.state, "taken")
  assert.equal(now.landed, undefined)
  assert.equal(now.maybe, false)

  const before = sent.length
  await c.actions.sendReply()
  assert.equal(sent.length, before)
  c.dispose()
})

test("a send timeout becomes unknown with LOST and ignores a late answer", async () => {
  const scheduled = []
  const schedule = (fn, ms) => {
    const entry = { fn, ms, cancelled: false }
    scheduled.push(entry)
    return () => {
      entry.cancelled = true
    }
  }
  const posts = []
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: [], cursor: 0, transcript: "t" })
      : Promise.resolve(null)
  bridge._post = () => {
    const d = deferred()
    posts.push(d)
    return d.promise
  }
  const c = wire.createChatController(bridge, { schedule, timeoutMs: 1234, notify: () => {} })
  await tick()

  const p = c.actions.send("slow")
  await tick()
  assert.equal(c.getState().sends[0].state, "going")
  assert.equal(scheduled.length, 1)
  assert.equal(scheduled[0].ms, 1234)
  assert.equal(scheduled[0].cancelled, false)
  scheduled[0].fn()
  await p
  let rec = c.getState().sends[0]
  assert.equal(rec.state, "unknown")
  assert.equal(rec.why, wire.LOST)
  assert.equal(rec.maybe, false)
  const uid = rec.uid

  posts[0].resolve({ ok: true, said: "late", error: "" })
  await tick()
  await tick()
  rec = c.getState().sends[0]
  assert.equal(rec.state, "unknown")
  assert.equal(rec.said, "")

  const p2 = c.actions.retry(rec.id)
  await tick()
  assert.equal(scheduled.length, 2)
  assert.equal(c.getState().sends[0].state, "going")
  assert.equal(c.getState().sends[0].uid, uid)
  posts[1].resolve({ ok: true, said: "sent", error: "" })
  await p2
  assert.equal(c.getState().sends[0].state, "taken")
  assert.equal(scheduled[1].cancelled, true)
  c.dispose()
})

test("sendQueuedNow and sendNowAll use /now with the visible queued count on the same queue", async () => {
  const queued = [
    { id: "q1", kind: "queued", text: "one", at: 11 },
    { id: "q2", kind: "queued", text: "two", at: 12 },
    { id: "q3", kind: "queued", text: "three", at: 13 },
  ]
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: queued, cursor: 1, transcript: "t" })
      : Promise.resolve(null)
  const posts = []
  bridge._post = (p, body) => {
    const d = deferred()
    posts.push({ p, body, d })
    return d.promise
  }
  const c = wire.createChatController(bridge)
  await tick()
  const q2 = c.getState().chat.items.find((i) => i.id === "q2")

  const pTell = c.actions.send("hello")
  const pNow = c.actions.sendQueuedNow(q2)
  assert.equal(posts.length, 1)
  posts[0].d.resolve({ ok: true, said: "sent", error: "" })
  await pTell
  await tick()
  assert.equal(posts.length, 2)
  assert.equal(posts[1].p, "/api/act/bullpen/BP-3/now")
  assert.equal(posts[1].body.text, "two")
  assert.equal(posts[1].body.others, 2)
  assert.match(posts[1].body.send, /^[A-Za-z0-9-]{8,64}$/)
  assert.equal("now" in posts[1].body, false)
  posts[1].d.resolve({ ok: true, said: "sent to BP-3 now", error: "" })
  await pNow
  const tookOne = c.getState().sends.find((s) => s.text === "two")
  assert.equal(tookOne.state, "taken")
  assert.equal(tookOne.landed, true)
  assert.equal(wire.visibleSends(c.getState().sends).includes(tookOne), false)

  const pAll = c.actions.sendNowAll()
  const i = posts.length - 1
  assert.equal(posts[i].p, "/api/act/bullpen/BP-3/now")
  assert.equal(posts[i].body.text, "three")
  assert.equal(posts[i].body.others, 2)
  posts[i].d.resolve({ ok: true, said: "sent now", error: "" })
  await pAll
  const tookAll = c.getState().sends.find((s) => s.text === "three")
  assert.equal(tookAll.landed, true)

  bridge._setItems([taskItem({ who: "reviewer" })])
  bridge._emitSelection(BP3R)
  await tick()
  const before = posts.length
  await c.actions.sendQueuedNow({ id: "q1", kind: "queued", text: "one", at: 11 })
  assert.equal(posts.length, before)
  assert.ok(c.getState().error)
  c.dispose()
})

test("reconcile matches items newer than beforeIds once, in order, and updates landed", async () => {
  let chatItems = [{ id: "old", kind: "you", text: "same", at: 1 }]
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: chatItems, cursor: 1, transcript: "t" })
      : Promise.resolve(null)
  bridge._post = () => Promise.resolve({ ok: true, said: "sent", error: "" })
  const c = wire.createChatController(bridge)
  await tick()
  await c.actions.send("same")
  let rec = c.getState().sends[0]
  assert.equal(rec.state, "taken")
  assert.equal(rec.itemId, undefined)
  chatItems = [
    { id: "old", kind: "you", text: "same", at: 1 },
    { id: "new1", kind: "you", text: "same", at: 2 },
  ]
  await c.actions.refresh()
  rec = c.getState().sends[0]
  assert.equal(rec.itemId, "new1")
  assert.equal(rec.landed, true)
  assert.equal(wire.visibleSends(c.getState().sends).length, 0)
  c.dispose()

  let items2 = []
  const b2 = makeBridge({ current: BP3, items: [taskItem()] })
  b2._get = (p) =>
    p.startsWith("/api/chat/")
      ? Promise.resolve({ source: "recorded", why: null, more: false, items: items2, cursor: 1, transcript: "t" })
      : Promise.resolve(null)
  b2._post = () => Promise.resolve({ ok: true, said: "sent", error: "" })
  const c2 = wire.createChatController(b2)
  await tick()
  await c2.actions.send("twice")
  await c2.actions.send("twice")
  let sends = c2.getState().sends
  assert.equal(sends.length, 2)
  assert.equal(sends[0].itemId, undefined)
  items2 = [
    { id: "m1", kind: "you", text: "twice", at: 10 },
    { id: "m2", kind: "you", text: "twice", at: 11 },
  ]
  await c2.actions.refresh()
  sends = c2.getState().sends
  assert.equal(sends[0].itemId, "m1")
  assert.equal(sends[1].itemId, "m2")
  assert.equal(sends[0].landed, true)
  assert.equal(sends[1].landed, true)

  items2 = []
  await c2.actions.refresh()
  await c2.actions.send("later")
  items2 = [{ id: "q1", kind: "queued", text: "later", at: 12 }]
  await c2.actions.refresh()
  let r = c2.getState().sends.find((s) => s.text === "later")
  assert.equal(r.itemId, "q1")
  assert.equal(r.landed, false)
  assert.equal(wire.visibleSends(c2.getState().sends).includes(r), false)
  items2 = [{ id: "q1", kind: "you", text: "later", at: 12 }]
  await c2.actions.refresh()
  r = c2.getState().sends.find((s) => s.text === "later")
  assert.equal(r.landed, true)
  assert.equal(wire.visibleSends(c2.getState().sends).includes(r), false)

  items2 = []
  await c2.actions.refresh()
  b2._post = () => Promise.reject(new Error("lost"))
  await c2.actions.send("proven")
  let rp = c2.getState().sends.find((s) => s.text === "proven")
  assert.equal(rp.state, "unknown")
  items2 = [{ id: "p1", kind: "you", text: "proven", at: 20 }]
  await c2.actions.refresh()
  rp = c2.getState().sends.find((s) => s.text === "proven")
  assert.equal(rp.state, "taken")
  assert.equal(rp.why, "")
  assert.equal(rp.itemId, "p1")
  assert.equal(rp.landed, true)
  c2.dispose()
})

test("loadEarlier prepends unique non-gone items and handles 404 and stale targets", async () => {
  const initialItems = [
    { id: "i2", kind: "you", text: "two", at: 2 },
    { id: "i3", kind: "you", text: "three", at: 3 },
  ]
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  let earlierMode = "ok"
  bridge._get = (p) => {
    if (p.startsWith("/api/chat/")) {
      if (p.includes("before=")) {
        if (earlierMode === "404") return Promise.reject(new Error("404 not found"))
        return Promise.resolve({
          source: "recorded",
          why: null,
          more: false,
          items: [
            { id: "i1", kind: "you", text: "one", at: 1 },
            { id: "i2", kind: "you", text: "two", at: 2 },
            { id: "qgone", kind: "queued", text: "gone", at: 0, gone: true },
          ],
          cursor: 1,
          transcript: "t",
        })
      }
      return Promise.resolve({
        source: "recorded",
        why: null,
        more: true,
        items: initialItems,
        cursor: 3,
        transcript: "t",
      })
    }
    return Promise.resolve(null)
  }
  const c = wire.createChatController(bridge)
  await tick()
  assert.equal(c.getState().chat.more, true)
  await c.actions.loadEarlier()
  let st = c.getState()
  assert.deepEqual(st.chat.items.map((i) => i.id), ["i1", "i2", "i3"])
  assert.equal(st.chat.more, false)
  assert.equal(st.chat.loadingEarlier, false)
  assert.ok(bridge.calls.get.some((p) => p.includes("/api/chat/bullpen/BP-3?who=worker&before=i2")))

  await c.actions.refresh()
  assert.equal(c.getState().chat.more, true)
  earlierMode = "404"
  await c.actions.loadEarlier()
  st = c.getState()
  assert.deepEqual(st.chat.items.map((i) => i.id), ["i2", "i3"])
  assert.equal(st.chat.more, false)
  assert.equal(st.chat.loadingEarlier, false)
  assert.ok(st.chat.earlierError)
  c.dispose()

  const earlierD = deferred()
  const b2 = makeBridge({ current: BP3, items: [taskItem(), taskItem({ id: "BP-4" })] })
  b2._get = (p) => {
    if (p.includes("/BP-3") && p.includes("before=")) return earlierD.promise
    if (p.includes("/BP-3")) {
      return Promise.resolve({
        source: "recorded",
        why: null,
        more: true,
        items: [{ id: "b3", kind: "you", text: "B3", at: 3 }],
        cursor: 1,
        transcript: "t",
      })
    }
    if (p.includes("/BP-4")) {
      return Promise.resolve({
        source: "recorded",
        why: null,
        more: false,
        items: [{ id: "b4", kind: "you", text: "B4", at: 4 }],
        cursor: 2,
        transcript: "t",
      })
    }
    return Promise.resolve(null)
  }
  const c2 = wire.createChatController(b2)
  await tick()
  const earlierP = c2.actions.loadEarlier()
  c2.actions.select(BP4)
  await tick()
  assert.equal(c2.getState().chat.items[0].id, "b4")
  earlierD.resolve({
    source: "recorded",
    why: null,
    more: false,
    items: [{ id: "old", kind: "you", text: "OLD", at: 1 }],
    cursor: 0,
    transcript: "t",
  })
  await earlierP
  await tick()
  assert.deepEqual(c2.getState().chat.items.map((i) => i.id), ["b4"])
  assert.equal(c2.getState().chat.earlierError, undefined)
  c2.dispose()
})

test("chat load errors are readable and refresh failure keeps items marked stale", async () => {
  let fail = true
  const bridge = makeBridge({ current: BP3, items: [taskItem({ id: "BP-3" })] })
  bridge._get = (p) => {
    if (p.startsWith("/api/chat/")) {
      if (fail) return Promise.reject(new Error("404 no task or coordinator BP-3 in bullpen"))
      return Promise.resolve({
        source: "recorded",
        why: null,
        more: false,
        items: [{ id: "x", kind: "you", text: "kept", at: 1 }],
        cursor: 1,
        transcript: "t",
      })
    }
    return Promise.resolve(null)
  }
  const c = wire.createChatController(bridge)
  await tick()
  let st = c.getState()
  assert.equal(st.chat.status, "error")
  assert.match(st.chat.error, /no task or coordinator|isn't there/)
  assert.equal(st.loading, false)

  fail = false
  await c.actions.refresh()
  assert.equal(c.getState().chat.status, "ok")
  assert.deepEqual(c.getState().chat.items.map((i) => i.id), ["x"])

  fail = true
  await c.actions.refresh()
  st = c.getState()
  assert.equal(st.chat.status, "ok")
  assert.equal(st.chat.stale, true)
  assert.deepEqual(st.chat.items.map((i) => i.id), ["x"])
  assert.ok(st.chat.error)
  assert.equal(st.chat.refreshing, false)

  const d = deferred()
  bridge._get = (p) => (p.startsWith("/api/chat/") ? d.promise : Promise.resolve(null))
  const rp = c.actions.refresh()
  assert.equal(c.getState().chat.refreshing, true)
  assert.equal(c.getState().chat.status, "ok")
  d.resolve({
    source: "recorded",
    why: null,
    more: false,
    items: [{ id: "y", kind: "you", text: "new", at: 2 }],
    cursor: 2,
    transcript: "t",
  })
  await rp
  assert.equal(c.getState().chat.refreshing, false)
  assert.equal(c.getState().chat.stale, false)
  assert.deepEqual(c.getState().chat.items.map((i) => i.id), ["y"])
  c.dispose()

  const b2 = makeBridge({ current: BP3, items: [taskItem()] })
  b2._get = (p) => (p.startsWith("/api/chat/") ? Promise.reject(new Error("Failed to fetch")) : Promise.resolve(null))
  const c2 = wire.createChatController(b2)
  await tick()
  assert.equal(c2.getState().chat.status, "error")
  assert.match(c2.getState().chat.error, /didn't answer.*bullpen web/)
  c2.dispose()
})

test("selection listeners, fleet metadata, ask, navigation and disposal", async () => {
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  bridge._get = (p) => defaultGet(p)
  let changes = 0
  const c = wire.createChatController(bridge)
  const unsub = c.subscribe(() => {
    changes++
  })
  await tick()
  assert.ok(changes > 0)
  let st = c.getState()
  assert.equal(st.coordinator, false)
  assert.equal(st.writable, true)
  assert.equal(st.target.id, "BP-3")

  bridge._setItems([taskItem({ group: "done" })])
  bridge._emitFleet()
  assert.equal(c.getState().writable, false)
  bridge._setItems([taskItem({ status: "closed" })])
  bridge._emitFleet()
  assert.equal(c.getState().writable, false)

  bridge._setItems([taskItem({ ask: true, why: "Top why" })])
  bridge._emitFleet()
  assert.deepEqual(c.getState().ask, { why: "Top why" })
  bridge._setItems([taskItem({ task: { ask: true, why: "Nested why" } })])
  bridge._emitFleet()
  assert.deepEqual(c.getState().ask, { why: "Nested why" })

  bridge._setItems([])
  bridge._emitFleet()
  st = c.getState()
  assert.equal(st.item, undefined)
  assert.equal(st.writable, false)
  assert.equal(st.ask, null)

  bridge._emitSelection(C1)
  await tick()
  st = c.getState()
  assert.equal(st.coordinator, true)
  assert.equal(st.writable, false)
  assert.equal(bridge.calls.get.includes("/api/chat/bullpen/c1"), true)
  assert.equal(bridge.calls.get.includes("/api/prompt/bullpen/c1"), true)

  c.actions.openWeb()
  assert.deepEqual(bridge.calls.openWeb[0], C1)
  const reviews = []
  bridge.openPanel = (id) => reviews.push(id)
  c.actions.openReview()
  assert.deepEqual(reviews, ["review"])

  const before = changes
  unsub()
  bridge._setItems([coordItem()])
  bridge._emitFleet()
  assert.equal(changes, before)

  c.dispose()
  bridge._emitSelection(BP3)
  await tick()
  assert.equal(c.getState().target.id, "c1")
  c.dispose()
})

test("prompt load failures set promptError and refresh recovers", async () => {
  const bridge = makeBridge({ current: BP3, items: [taskItem()] })
  let promptMode = "error"
  const prompt = {
    who: "worker",
    question: "Ok?",
    options: [{ key: "1", label: "Yes" }],
    id: "ab12",
    asked: [],
    review: false,
    draft: false,
    several: false,
    checked: [],
  }
  bridge._get = (p) => {
    if (p.startsWith("/api/chat/")) return defaultGet(p)
    if (promptMode === "error") return Promise.reject(new Error("Failed to fetch"))
    return Promise.resolve(prompt)
  }
  const c = wire.createChatController(bridge)
  await tick()
  let st = c.getState()
  assert.equal(st.prompt, null)
  assert.equal(st.promptLoading, false)
  assert.match(st.promptError, /didn't answer.*bullpen web/)
  assert.equal(st.chat.status, "ok")

  promptMode = "ok"
  await c.actions.refresh()
  st = c.getState()
  assert.equal(st.prompt.id, "ab12")
  assert.equal(st.promptError, "")
  assert.equal(st.promptLoading, false)
  c.dispose()
})
