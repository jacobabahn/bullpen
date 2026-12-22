"use strict"

const test = require("node:test")
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")
const ts = require("typescript")

const GUI_DIR = path.resolve(__dirname, "..", "gui")
const ORIGIN = "https://box.tail1234.ts.net"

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

const T = loadTsModule("shell-transport.ts")
const flush = () => new Promise((resolve) => setImmediate(resolve))

test("normalizeOrigin accepts only HTTPS ts.net origins with optional port and trailing slash", () => {
  assert.equal(T.normalizeOrigin("https://box.tail1234.ts.net"), ORIGIN)
  assert.equal(T.normalizeOrigin("https://box.tail1234.ts.net/"), ORIGIN)
  assert.equal(T.normalizeOrigin("https://Box.Tail1234.TS.NET/"), ORIGIN)
  assert.equal(T.normalizeOrigin("https://box.tail1234.ts.net:8444"), `${ORIGIN}:8444`)
  assert.equal(T.normalizeOrigin("https://box.tail1234.ts.net:8444/"), `${ORIGIN}:8444`)
  assert.equal(T.normalizeOrigin("https://a.b.ts.net:1"), "https://a.b.ts.net:1")
  assert.equal(T.normalizeOrigin("https://a.b.ts.net:65535"), "https://a.b.ts.net:65535")
  assert.equal(T.normalizeOrigin("https://a.b.ts.net:0443"), "https://a.b.ts.net:443")
})

test("normalizeOrigin rejects wrong schemes, hosts, ports, and unsafe forms", () => {
  const invalid = [
    "",
    "   ",
    null,
    undefined,
    42,
    {},
    "http://box.tail1234.ts.net",
    "ftp://box.tail1234.ts.net",
    "box.tail1234.ts.net",
    "//box.tail1234.ts.net",
    "https://example.com",
    "https://ts.net",
    "https://example.sample.ts.net@wrong.test",
    "https://user:pass@box.tail1234.ts.net",
    "https://box.tail1234.ts.net.evil.test",
    "https://box.tail1234.ts.net:0",
    "https://box.tail1234.ts.net:65536",
    "https://box.tail1234.ts.net:99999",
    "https://box.tail1234.ts.net:abc",
    "https://box.tail1234.ts.net:",
    "https://box.tail1234.ts.net:80:90",
    "https://box.tail1234.ts.net/path",
    "https://box.tail1234.ts.net/?x=1",
    "https://box.tail1234.ts.net?x=1",
    "https://box.tail1234.ts.net#mission",
    "https://box.tail1234.ts.net//",
    " https://box.tail1234.ts.net",
    "https://box.tail1234.ts.net ",
    "https://box.tail1234.ts.net\n",
    "https://box.tail1234.ts.net\u0000",
    "https://box.tail1234.ts.net\\",
    "https://box_tail.ts.net",
    "https://-box.tail1234.ts.net",
    "https://box-.tail1234.ts.net",
    "https://box..tail1234.ts.net",
  ]
  for (const value of invalid) {
    assert.equal(T.normalizeOrigin(value), "", `should reject ${JSON.stringify(value)}`)
  }
})

test("parseOptions validates origin, applies strict booleans, and trims serverKey", () => {
  const valid = T.parseOptions({ origin: `${ORIGIN}/` })
  assert.deepEqual(valid, {
    origin: ORIGIN,
    configured: true,
    inApp: false,
    notifications: false,
    problem: "",
  })
  assert.equal("serverKey" in valid, false)

  const configured = T.parseOptions({
    origin: ORIGIN,
    inApp: true,
    notifications: true,
    serverKey: "  laptop  ",
  })
  assert.equal(configured.configured, true)
  assert.equal(configured.inApp, true)
  assert.equal(configured.notifications, true)
  assert.equal(configured.serverKey, "laptop")
  assert.equal(configured.problem, "")

  for (const raw of [
    { origin: ORIGIN, inApp: "true", notifications: 1 },
    { origin: ORIGIN, inApp: 1, notifications: "yes" },
    { origin: ORIGIN, inApp: null, notifications: undefined },
  ]) {
    const opts = T.parseOptions(raw)
    assert.equal(opts.inApp, false)
    assert.equal(opts.notifications, false)
  }
  assert.equal("serverKey" in T.parseOptions({ origin: ORIGIN, serverKey: "   " }), false)
  assert.equal("serverKey" in T.parseOptions({ origin: ORIGIN, serverKey: 12 }), false)
})

test("parseOptions gives an origin-guidance problem when missing or invalid", () => {
  for (const raw of [{}, { origin: "" }, { origin: "   " }, { origin: null }]) {
    const opts = T.parseOptions(raw)
    assert.equal(opts.origin, "")
    assert.equal(opts.configured, false)
    assert.match(opts.problem, /origin/i)
    assert.match(opts.problem, /https/i)
    assert.match(opts.problem, /ts\.net/i)
  }
  for (const origin of ["http://box.tail1234.ts.net", "https://example.com", "https://box.tail1234.ts.net/path"]) {
    const opts = T.parseOptions({ origin })
    assert.equal(opts.origin, "")
    assert.equal(opts.configured, false)
    assert.match(opts.problem, /origin/i)
    assert.match(opts.problem, /https/i)
  }
})

test("targetPath encodes repo and id with no suffix or query", () => {
  const target = { repo: "bullpen", id: "BP-3", who: "worker" }
  assert.equal(T.targetPath("chat", target), "/api/chat/bullpen/BP-3")
  assert.equal(T.targetPath("prompt", target), "/api/prompt/bullpen/BP-3")
  assert.equal(T.targetPath("diff", target), "/api/diff/bullpen/BP-3")
  assert.equal(T.targetPath("act", target), "/api/act/bullpen/BP-3")

  const odd = { repo: "my repo/a?b#c%", id: "BP 1/2#x", who: "reviewer" }
  assert.equal(
    T.targetPath("chat", odd),
    `/api/chat/${encodeURIComponent(odd.repo)}/${encodeURIComponent(odd.id)}`,
  )
  assert.equal(
    T.targetPath("chat", odd),
    "/api/chat/my%20repo%2Fa%3Fb%23c%25/BP%201%2F2%23x",
  )
})

test("validateApiPath accepts only the required GET paths with safe queries", () => {
  const accepted = [
    "/api/fleet",
    "/api/mission",
    "/api/chief/log",
    "/api/chief/asks",
    "/api/chat/bullpen/BP-1",
    "/api/prompt/bullpen/BP-1",
    "/api/diff/bullpen/BP-1",
    "/api/screen/bullpen/BP-1",
    "/api/tour/bullpen/BP-1",
    "/api/chat/chief",
    "/api/chat/chief?before=abc",
    "/api/prompt/chief",
    "/api/screen/chief",
    "/api/mission?panels=limit,stats,backlog,health",
    "/api/chief/log?before=123",
    "/api/chat/bullpen/BP-1?who=worker&before=abc",
    "/api/chat/bullpen/BP-1?who=&before=",
    "/api/screen/bullpen/BP-1?who=reviewer",
    "/api/tour/bullpen/BP-1?step=2",
    "/api/chief/log?before=2026-12-20T12:00:00Z",
    "/api/chat/my%20repo/BP%2D1",
  ]
  for (const path of accepted) {
    assert.equal(T.validateApiPath("GET", path), path)
  }
})

test("validateApiPath accepts only the required POST paths", () => {
  const actions = [
    "tell",
    "now",
    "reply",
    "answer",
    "accept",
    "drop",
    "start",
    "resume",
    "tour",
    "go",
    "up",
    "handoff",
    "comment",
    "uncomment",
    "send",
    "place",
  ]
  for (const action of actions) {
    const path = `/api/act/bullpen/BP-1/${action}`
    assert.equal(T.validateApiPath("POST", path), path)
  }
  for (const action of ["tell", "now", "answer", "start", "hold", "release"]) {
    const path = `/api/act/chief/${action}`
    assert.equal(T.validateApiPath("POST", path), path)
  }
  for (const answer of ["yes", "no"]) {
    const path = `/api/act/chief/asks/A3/${answer}`
    assert.equal(T.validateApiPath("POST", path), path)
  }
  for (const action of ["keep", "drop"]) {
    const path = `/api/later/bullpen/IT-1/${action}`
    assert.equal(T.validateApiPath("POST", path), path)
  }
  for (const path of [
    "/api/mission/check",
    "/api/limit/global/clear",
    "/api/limit/fable/clear",
    "/api/act/bullpen/BP%201/tell",
  ]) {
    assert.equal(T.validateApiPath("POST", path), path)
  }
})

test("validateApiPath rejects unsafe, malformed, and unlisted paths", () => {
  const rejected = [
    ["GET", ""],
    ["GET", "api/fleet"],
    ["GET", "https://evil.example/api/fleet"],
    ["GET", "http://evil.example/api/fleet"],
    ["GET", "javascript:alert(1)"],
    ["GET", "//evil.example/api/fleet"],
    ["GET", "/\\evil/api/fleet"],
    ["GET", "/api/chat/a\\b/c"],
    ["GET", "/api//fleet"],
    ["GET", "/api/fleet/"],
    ["GET", "/api/chat/bullpen/BP-1/extra"],
    ["GET", "/api/chat/bullpen"],
    ["GET", "/api/chat/../fleet"],
    ["GET", "/api/chat/./BP-1"],
    ["GET", "/api/chat/%2e%2e/fleet"],
    ["GET", "/api/chat/a%2Fb/BP-1"],
    ["GET", "/api/chat/a%2fb/BP-1"],
    ["GET", "/api/chat/a%5Cb/BP-1"],
    ["GET", "/api/chat/a%00b/BP-1"],
    ["GET", "/api/chat/a%0Ab/BP-1"],
    ["GET", "/api/chat/a b/BP-1"],
    ["GET", "/api/chat/a\tb/BP-1"],
    ["GET", "/api/chat/a\nb/BP-1"],
    ["GET", "/api/chat/a%2/c"],
    ["GET", "/api/chat/a%zz/c"],
    ["GET", "/api/chat/a%/c"],
    ["GET", "/api/chat/a%C0/c"],
    ["GET", "/api/fleet#mission"],
    ["GET", "/api/fleet?x=a b"],
    ["GET", "/api/fleet?x=%ZZ"],
    ["GET", "/api/fleet?x=%00"],
    ["GET", "/api/fleet?x=%5C"],
    ["GET", "/api/fleet?x=a&"],
    ["GET", "/api/fleet?=x"],
    ["GET", "/api/fleet?x"],
    ["GET", "/api/fleet?"],
    ["GET", "/api/fleet??"],
    ["GET", "/api/fleet?x=a/b"],
    ["GET", "/api/fleet?x=1#frag"],
    ["GET", "/api/secret"],
    ["GET", "/api/chief/nope"],
    ["GET", "/api/diff/chief"],
    ["GET", "/api/tour/chief"],
    ["GET", "/api/act/bullpen/BP-1/tell"],
    ["POST", "/api/fleet"],
    ["POST", "/api/chat/bullpen/BP-1"],
    ["POST", "/api/act/bullpen/BP-1/tell?x=1"],
    ["POST", "/api/act/bullpen/BP-1/tell?"],
    ["POST", "/api/act/bullpen/BP-1/nope"],
    ["POST", "/api/act/chief/nope"],
    ["POST", "/api/act/chief/asks/A3/maybe"],
    ["POST", "/api/act/chief/asks/A3"],
    ["POST", "/api/later/bullpen/IT-1/nope"],
    ["POST", "/api/later/bullpen/IT-1/keep/extra"],
    ["POST", "/api/limit/global/other"],
    ["POST", "/api/mission/nope"],
    ["POST", "/api/act/../BP-1/tell"],
    ["POST", "/api/act/bullpen/BP-1/%2e%2e"],
  ]
  for (const [method, path] of rejected) {
    assert.throws(() => T.validateApiPath(method, path), Error, `${method} ${path} should be rejected`)
  }
  assert.throws(() => T.validateApiPath("PUT", "/api/fleet"), Error)
})

test("missionUrl and targetWebUrl build safe fragment URLs", () => {
  assert.equal(T.missionUrl(ORIGIN), `${ORIGIN}/#mission`)
  assert.equal(T.targetWebUrl(ORIGIN), `${ORIGIN}/#mission`)
  assert.equal(T.targetWebUrl(ORIGIN, undefined), `${ORIGIN}/#mission`)
  assert.equal(
    T.targetWebUrl(ORIGIN, { repo: "bullpen", id: "BP-3", who: "worker" }),
    `${ORIGIN}/#bullpen/BP-3`,
  )
  assert.equal(
    T.targetWebUrl(ORIGIN, { repo: "bullpen", id: "BP-3", who: "reviewer" }),
    `${ORIGIN}/#bullpen/BP-3/reviewer`,
  )
  assert.equal(
    T.targetWebUrl(ORIGIN, { repo: "my repo", id: "BP/1", who: "reviewer" }),
    `${ORIGIN}/#my%20repo/BP%2F1/reviewer`,
  )
  assert.equal(
    T.targetWebUrl(ORIGIN, { repo: "my repo", id: "BP/1", who: "other" }),
    `${ORIGIN}/#my%20repo/BP%2F1`,
  )
})

test("configured transport validates paths and throws origin guidance when unconfigured", async () => {
  let calls = 0
  const transport = T.createTransport({
    origin: "",
    configured: false,
    problem: 'Set the "origin" option to https://box.tail1234.ts.net',
    inApp: false,
    http: {
      async FetchAsync() {
        calls += 1
        return { ok: true, status: 200, json: {} }
      },
    },
  })
  await assert.rejects(
    () => transport.get("/api/fleet"),
    (error) => error instanceof Error && /origin/i.test(error.message),
  )
  await assert.rejects(
    () => transport.post("/api/mission/check", {}),
    (error) => error instanceof Error && /origin/i.test(error.message),
  )
  await assert.rejects(() => transport.get("https://evil.example/api/fleet"), Error)
  await assert.rejects(() => transport.get("/api/secret"), Error)
  assert.equal(calls, 0)
})

test("transport without an Http service reports offline/unreachable", async () => {
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: undefined,
  })
  await assert.rejects(
    () => transport.get("/api/fleet"),
    (error) => error instanceof Error && /offline|unreachable/i.test(error.message) && /Http/i.test(error.message),
  )
  await assert.rejects(
    () => transport.post("/api/mission/check", {}),
    (error) => error instanceof Error && /offline|unreachable/i.test(error.message),
  )
})

test("GET sends one request with the configured origin, headers, and timeout", async () => {
  const calls = []
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync(req) {
        calls.push(req)
        return { ok: true, status: 200, json: { repos: [] }, text: '{"repos":[]}' }
      },
    },
  })
  const out = await transport.get("/api/fleet")
  assert.deepEqual(out, { repos: [] })
  assert.equal(calls.length, 1)
  const req = calls[0]
  assert.equal(req.url, `${ORIGIN}/api/fleet`)
  assert.equal(req.method, "GET")
  assert.deepEqual(req.headers, { Accept: "application/json" })
  assert.equal(req.timeout, 8)
  assert.equal(req.json, undefined)
  assert.equal(req.body, undefined)
})

test("GET parses JSON from json, falls back to text, and returns null for empty bodies", async () => {
  const responses = [
    { ok: true, status: 200, json: null },
    { ok: true, status: 200, text: '{"a":1}' },
    { ok: true, status: 200, text: "   " },
    { ok: true, status: 204, text: "" },
    { ok: true, status: 200, text: "true" },
    { status: 200, json: { fromStatusOnly: true } },
  ]
  const queue = responses.slice()
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        return queue.shift()
      },
    },
  })
  assert.equal(await transport.get("/api/fleet"), null)
  assert.deepEqual(await transport.get("/api/fleet"), { a: 1 })
  assert.equal(await transport.get("/api/fleet"), null)
  assert.equal(await transport.get("/api/fleet"), null)
  assert.equal(await transport.get("/api/fleet"), true)
  assert.deepEqual(await transport.get("/api/fleet"), { fromStatusOnly: true })
})

test("2xx responses resolve payloads even when ok is false or written error", async () => {
  const payloads = [
    { ok: false, status: 200, json: { ok: false, error: "caller must inspect this" } },
    { ok: false, status: 200, json: { ok: false, error: "still a 2xx body" } },
    { ok: false, status: 201, text: '{"ok":false,"error":"created but refused"}' },
  ]
  const queue = payloads.slice()
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        return queue.shift()
      },
    },
  })
  assert.deepEqual(await transport.get("/api/fleet"), { ok: false, error: "caller must inspect this" })
  assert.deepEqual(await transport.get("/api/fleet"), { ok: false, error: "still a 2xx body" })
  assert.deepEqual(await transport.get("/api/fleet"), { ok: false, error: "created but refused" })
})

test("2xx invalid JSON throws an error", async () => {
  let calls = 0
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        calls += 1
        return { ok: true, status: 200, text: "{not json" }
      },
    },
  })
  await assert.rejects(
    () => transport.get("/api/fleet"),
    (error) => error instanceof Error && /json/i.test(error.message),
  )
  assert.equal(calls, 1)
})

test("transport failures throw offline/unreachable errors without retry", async () => {
  let calls = 0
  const throwing = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        calls += 1
        throw new Error("ECONNREFUSED")
      },
    },
  })
  await assert.rejects(
    () => throwing.get("/api/fleet"),
    (error) =>
      error instanceof Error &&
      /offline|unreachable/i.test(error.message) &&
      /ECONNREFUSED/.test(error.message),
  )
  assert.equal(calls, 1)

  let syncCalls = 0
  const syncThrow = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      FetchAsync() {
        syncCalls += 1
        throw new Error("socket exploded")
      },
    },
  })
  await assert.rejects(
    () => syncThrow.get("/api/fleet"),
    (error) => error instanceof Error && /offline|unreachable/i.test(error.message),
  )
  assert.equal(syncCalls, 1)

  for (const response of [
    { ok: false, status: 0, error: "timed out" },
    { ok: false, status: 0 },
    { ok: false, error: "socket closed" },
    null,
  ]) {
    let count = 0
    const transport = T.createTransport({
      origin: ORIGIN,
      configured: true,
      problem: "",
      inApp: false,
      http: {
        async FetchAsync() {
          count += 1
          return response
        },
      },
    })
    await assert.rejects(
      () => transport.get("/api/fleet"),
      (error) => error instanceof Error && /offline|unreachable/i.test(error.message),
    )
    assert.equal(count, 1)
  }
})

test("401 and 403 responses report Access denied with Tailscale and web_users guidance", async () => {
  for (const status of [401, 403]) {
    let calls = 0
    const transport = T.createTransport({
      origin: ORIGIN,
      configured: true,
      problem: "",
      inApp: false,
      http: {
        async FetchAsync() {
          calls += 1
          return { ok: false, status, text: "" }
        },
      },
    })
    await assert.rejects(
      () => transport.get("/api/fleet"),
      (error) =>
        error instanceof Error &&
        /Access denied/.test(error.message) &&
        /Tailscale/.test(error.message) &&
        /web_users/.test(error.message),
    )
    assert.equal(calls, 1)
  }
})

test("other non-2xx responses include status and available payload detail", async () => {
  const cases = [
    [{ ok: false, status: 500, json: { error: "boom" }, text: "ignored" }, [/500/, /boom/]],
    [{ ok: false, status: 502, text: '{"error":"bad gateway"}' }, [/502/, /bad gateway/]],
    [{ ok: false, status: 404, text: "not   found\nhere" }, [/404/, /not found here/]],
    [{ ok: false, status: 503, text: "", error: "upstream unavailable" }, [/503/, /upstream unavailable/]],
  ]
  for (const [response, patterns] of cases) {
    const transport = T.createTransport({
      origin: ORIGIN,
      configured: true,
      problem: "",
      inApp: false,
      http: {
        async FetchAsync() {
          return response
        },
      },
    })
    await assert.rejects(
      () => transport.get("/api/fleet"),
      (error) => {
        assert.ok(error instanceof Error)
        for (const pattern of patterns) assert.match(error.message, pattern)
        return true
      },
    )
  }
})

test("POST sends one JSON request with Origin, X-Bullpen, and Content-Type", async () => {
  const calls = []
  const body = { text: "hello" }
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync(req) {
        calls.push(req)
        return { ok: true, status: 200, json: { ok: true, done: true } }
      },
    },
  })
  const result = await transport.post("/api/act/bullpen/BP-1/tell", body)
  assert.deepEqual(result, { ok: true, done: true })
  assert.equal(calls.length, 1)
  const req = calls[0]
  assert.equal(req.url, `${ORIGIN}/api/act/bullpen/BP-1/tell`)
  assert.equal(req.method, "POST")
  assert.deepEqual(req.headers, {
    Accept: "application/json",
    "Content-Type": "application/json",
    "X-Bullpen": "1",
    Origin: ORIGIN,
  })
  assert.equal(req.timeout, 60)
  assert.equal(req.json, body)
  for (const action of ["now", "reply", "answer", "accept"]) {
    await transport.post(`/api/act/bullpen/BP-1/${action}`, {})
    assert.equal(calls.at(-1).timeout, ["now", "reply"].includes(action) ? 60 : 8)
  }
})

test("POST rejects non-object bodies and query strings before sending", async () => {
  let calls = 0
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        calls += 1
        return { ok: true, status: 200, json: {} }
      },
    },
  })
  for (const body of [null, [], "text", 3, true, undefined]) {
    await assert.rejects(
      () => transport.post("/api/act/bullpen/BP-1/tell", body),
      (error) => error instanceof Error && /object|json/i.test(error.message),
    )
  }
  await assert.rejects(() => transport.post("/api/act/bullpen/BP-1/tell?x=1", {}), Error)
  await assert.rejects(() => transport.post("/api/mission/check?", {}), Error)
  await assert.rejects(() => transport.post("https://evil.example/api/mission/check", {}), Error)
  assert.equal(calls, 0)
})

test("POST does not retry on HTTP error or transport failure", async () => {
  let calls = 0
  const failing = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        calls += 1
        return { ok: false, status: 500, json: { error: "write failed" } }
      },
    },
  })
  await assert.rejects(
    () => failing.post("/api/act/bullpen/BP-1/tell", { text: "x" }),
    (error) => error instanceof Error && /500/.test(error.message) && /write failed/.test(error.message),
  )
  assert.equal(calls, 1)

  let rejectedCalls = 0
  const offline = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync() {
        rejectedCalls += 1
        throw new Error("offline now")
      },
    },
  })
  await assert.rejects(
    () => offline.post("/api/mission/check", {}),
    (error) => error instanceof Error && /offline|unreachable/i.test(error.message),
  )
  assert.equal(rejectedCalls, 1)
})

test("transport.path delegates to targetPath", () => {
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: undefined,
  })
  for (const kind of ["chat", "prompt", "diff", "act"]) {
    const target = { repo: "my repo", id: "BP/1", who: "worker" }
    assert.equal(transport.path(kind, target), T.targetPath(kind, target))
  }
})

test("the origin is immutable in the transport closure and response data cannot change it", async () => {
  const urls = []
  let reply = { ok: true, status: 200, json: { repos: [], origin: "https://evil.tail.ts.net" } }
  const deps = {
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: {
      async FetchAsync(req) {
        urls.push(req.url)
        return reply
      },
    },
  }
  const transport = T.createTransport(deps)
  deps.origin = "https://mutated.tail.ts.net"
  await transport.get("/api/fleet")
  reply = { ok: true, status: 200, json: { repos: [{ name: "x", root: "https://evil.tail.ts.net" }] } }
  await transport.get("/api/fleet")
  assert.deepEqual(urls, [`${ORIGIN}/api/fleet`, `${ORIGIN}/api/fleet`])
  assert.equal("origin" in transport, false)
  assert.equal(typeof transport.setOrigin, "undefined")
  assert.deepEqual(Object.keys(transport).sort(), ["get", "openWeb", "path", "post"])
})

test("openWeb is a no-op when unconfigured and opens Mission externally by default", () => {
  const opened = []
  let browserCalls = 0
  const unconfigured = T.createTransport({
    origin: "",
    configured: false,
    problem: "missing origin",
    inApp: true,
    http: undefined,
    system: { OpenExternal: (url) => opened.push(url) },
    browser: {
      Available: () => true,
      OpenAsync: async () => {
        browserCalls += 1
        return { id: "tab" }
      },
    },
    sessions: { Routed: () => ({ id: "ses_1" }) },
  })
  assert.doesNotThrow(() => unconfigured.openWeb())
  assert.deepEqual(opened, [])
  assert.equal(browserCalls, 0)

  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: undefined,
    system: { OpenExternal: (url) => opened.push(url) },
    browser: {
      Available: () => true,
      OpenAsync: async () => {
        browserCalls += 1
        return { id: "tab" }
      },
    },
    sessions: { Routed: () => ({ id: "ses_1" }) },
  })
  transport.openWeb()
  transport.openWeb({ repo: "bullpen", id: "BP-3", who: "worker" })
  transport.openWeb({ repo: "bullpen", id: "BP-3", who: "reviewer" })
  transport.openWeb({ repo: "my repo", id: "BP/1", who: "reviewer" })
  assert.deepEqual(opened, [
    `${ORIGIN}/#mission`,
    `${ORIGIN}/#bullpen/BP-3`,
    `${ORIGIN}/#bullpen/BP-3/reviewer`,
    `${ORIGIN}/#my%20repo/BP%2F1/reviewer`,
  ])
  assert.equal(browserCalls, 0)
})

test("openWeb uses the in-app browser only when enabled, available, and routed", async () => {
  const opened = []
  const specs = []
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: true,
    http: undefined,
    system: { OpenExternal: (url) => opened.push(url) },
    browser: {
      Available: () => true,
      OpenAsync: async (spec) => {
        specs.push(spec)
        return { id: "tab-1" }
      },
    },
    sessions: { Routed: () => ({ id: "ses_1" }) },
  })
  const target = { repo: "bullpen", id: "BP-3", who: "reviewer" }
  transport.openWeb(target)
  assert.deepEqual(specs, [{ sessionId: "ses_1", url: `${ORIGIN}/#bullpen/BP-3/reviewer` }])
  await flush()
  assert.deepEqual(opened, [])
})

test("openWeb falls back externally when unavailable, unrouted, or OpenAsync refuses", async () => {
  const target = { repo: "bullpen", id: "BP-3", who: "worker" }

  async function checkCase(name, overrides, expectedOpenAsync) {
    const opened = []
    let openAsyncCalls = 0
    const hasBrowser = Object.prototype.hasOwnProperty.call(overrides, "browser")
    let browser = hasBrowser
      ? overrides.browser
      : {
          Available: () => true,
          OpenAsync: async () => {
            openAsyncCalls += 1
            return { id: "tab" }
          },
        }
    if (browser && typeof browser.OpenAsync === "function" && hasBrowser) {
      const custom = browser.OpenAsync
      browser = {
        ...browser,
        OpenAsync: (...args) => {
          openAsyncCalls += 1
          return custom(...args)
        },
      }
    }
    const transport = T.createTransport({
      origin: ORIGIN,
      configured: true,
      problem: "",
      inApp: true,
      http: undefined,
      system: { OpenExternal: (url) => opened.push(url) },
      sessions: { Routed: () => ({ id: "ses_1" }) },
      ...overrides,
      browser,
    })
    assert.doesNotThrow(() => transport.openWeb(target), name)
    await flush()
    assert.equal(openAsyncCalls, expectedOpenAsync, `${name}: OpenAsync calls`)
    assert.deepEqual(opened, [`${ORIGIN}/#bullpen/BP-3`], `${name}: fallback external`)
  }

  await checkCase("no sessions service", { sessions: undefined }, 0)
  await checkCase("routed null", { sessions: { Routed: () => null } }, 0)
  await checkCase("routed undefined", { sessions: { Routed: () => undefined } }, 0)
  await checkCase("routed without string id", { sessions: { Routed: () => ({ id: 3 }) } }, 0)
  await checkCase("routed with empty id", { sessions: { Routed: () => ({ id: "" }) } }, 0)
  await checkCase("routed throws", { sessions: { Routed: () => { throw new Error("gone") } } }, 0)
  await checkCase("browser unavailable", { browser: { Available: () => false, OpenAsync: async () => ({ id: "tab" }) } }, 0)
  await checkCase("browser missing", { browser: undefined }, 0)
  await checkCase("browser available throws", { browser: { Available: () => { throw new Error("no engine") }, OpenAsync: async () => ({ id: "tab" }) } }, 0)
  await checkCase(
    "OpenAsync resolves null",
    { browser: { Available: () => true, OpenAsync: async () => null } },
    1,
  )
  await checkCase(
    "OpenAsync resolves false",
    { browser: { Available: () => true, OpenAsync: async () => false } },
    1,
  )
  await checkCase(
    "OpenAsync rejects",
    { browser: { Available: () => true, OpenAsync: async () => { throw new Error("tab refused") } } },
    1,
  )
  await checkCase(
    "OpenAsync throws synchronously",
    { browser: { Available: () => true, OpenAsync: () => { throw new Error("sync refused") } } },
    1,
  )

  const opened = []
  const syncThrow = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: true,
    http: undefined,
    system: { OpenExternal: (url) => opened.push(url) },
    browser: { Available: () => true, OpenAsync: () => { throw new Error("sync") } },
    sessions: { Routed: () => ({ id: "ses_1" }) },
  })
  assert.doesNotThrow(() => syncThrow.openWeb(target))
  assert.deepEqual(opened, [`${ORIGIN}/#bullpen/BP-3`])

  const noOpen = []
  const missingOpen = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: true,
    http: undefined,
    system: { OpenExternal: (url) => noOpen.push(url) },
    browser: { Available: () => true },
    sessions: { Routed: () => ({ id: "ses_1" }) },
  })
  assert.doesNotThrow(() => missingOpen.openWeb(target))
  assert.deepEqual(noOpen, [`${ORIGIN}/#bullpen/BP-3`])
})

test("openWeb never throws when external or browser services fail", async () => {
  const transport = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: true,
    http: undefined,
    system: {
      OpenExternal() {
        throw new Error("no browser")
      },
    },
    browser: {
      Available() {
        throw new Error("no engine")
      },
    },
    sessions: {
      Routed() {
        throw new Error("no session")
      },
    },
  })
  assert.doesNotThrow(() => transport.openWeb({ repo: "bullpen", id: "BP-1", who: "worker" }))
  await flush()

  const noSystem = T.createTransport({
    origin: ORIGIN,
    configured: true,
    problem: "",
    inApp: false,
    http: undefined,
  })
  assert.doesNotThrow(() => noSystem.openWeb())
})
