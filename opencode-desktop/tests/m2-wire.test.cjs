"use strict"

const { test, after } = require("node:test")
const assert = require("node:assert/strict")
const { loadWire, tick, deferred, BP3, BP3R, BP4, C1, taskItem, coordItem, defaultGet, makeBridge } = require("./m2-wire-helpers.cjs")

const { wire, cleanup } = loadWire()
after(cleanup)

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
