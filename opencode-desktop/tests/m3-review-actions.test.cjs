"use strict"

const { test, assert, fs, os, path, loadTypescript, loadReview, makeUi, walk, allText, findButton, findButtonKey,
  buttonLabels, findAlert, makeTaskMock, makeContext, makeBridge, item, freshFleet, diffPayload, makeRouter, boot,
  deferred } = require("./m3-review-fixture.test.cjs")

test("renders status-appropriate actions and never offers a force option", async () => {
  const cases = [
    { status: "ready", expected: ["Accept", "Drop"], absent: ["Start", "Resume"] },
    { status: "finished", expected: ["Close", "Drop"], absent: ["Accept", "Start", "Resume"] },
    { status: "todo", expected: ["Start", "Drop"], absent: ["Accept", "Resume"] },
    { status: "stopped", expected: ["Resume", "Drop"], absent: ["Accept", "Start"] },
    { status: "review", expected: [], absent: ["Accept", "Drop", "Start", "Resume"] },
    { status: "working", expected: [], absent: ["Accept", "Drop", "Start", "Resume"] },
  ]
  for (const entry of cases) {
    const bootData = await boot({
      items: [item({ status: entry.status })],
      fleet: freshFleet({ status: entry.status }),
    })
    const tree = bootData.render()
    const labels = buttonLabels(tree)
    for (const label of entry.expected) assert.ok(labels.includes(label), `${entry.status} should have ${label}: ${labels}`)
    for (const label of entry.absent) assert.ok(!labels.includes(label), `${entry.status} should not have ${label}: ${labels}`)
    const visible = allText(tree).toLowerCase()
    assert.doesNotMatch(visible, /drop anyway/)
    assert.doesNotMatch(visible, /force/)
    assert.equal(bootData.state.posts.length, 0)
  }
})

test("accept asks with fresh server confirm text and status, revalidates before posting, and reconciles", async () => {
  let currentFleet = freshFleet({
    confirm: {
      accept: { ask: "Checks passing. Accept and merge?", risky: false },
      drop: { ask: "Drop it?", risky: true },
      force: { ask: "Discard uncommitted changes?", risky: true },
    },
  })
  let phase = "ready"
  const bootData = await boot({
    items: [item({
      confirm: {
        accept: { ask: "Stale cached accept?", risky: false },
        drop: { ask: "Stale cached drop?", risky: true },
      },
    })],
    getHandler: async (path) => {
      if (path === "/api/fleet") {
        if (phase === "done") return freshFleet({ status: "done", group: "done" })
        return currentFleet
      }
      if (path.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + path)
    },
    postHandler: async (path, json) => {
      assert.equal(path, "/api/act/repo/BP-1/accept")
      assert.deepEqual(json, {})
      phase = "done"
      return { ok: true, running: true, act: "act-1" }
    },
  })

  await findButton(bootData.render(), "Accept").onPress()
  let tree = bootData.render()
  const visible = allText(tree)
  assert.match(visible, /Checks passing\. Accept and merge\?/)
  assert.doesNotMatch(visible, /Stale cached/)
  assert.equal(bootData.state.posts.length, 0)

  await findButtonKey(tree, "confirm-cancel").onPress()
  tree = bootData.render()
  assert.doesNotMatch(allText(tree), /Checks passing/)
  assert.equal(bootData.state.posts.length, 0)

  await findButtonKey(tree, "act-accept").onPress()
  tree = bootData.render()
  assert.match(allText(tree), /Checks passing\. Accept and merge\?/)
  currentFleet = freshFleet({
    confirm: {
      accept: { ask: "New question from server?", risky: true },
      drop: { ask: "Drop it?", risky: true },
      force: { ask: "Discard uncommitted changes?", risky: true },
    },
  })
  await findButtonKey(tree, "confirm-yes").onPress()
  await bootData.settle()
  assert.equal(bootData.state.posts.length, 0)
  tree = bootData.render()
  assert.match(allText(tree), /New question from server\?/)
  assert.match(allText(tree), /question changed/i)

  currentFleet = freshFleet({
    confirm: {
      accept: { ask: "New question from server?", risky: true },
      drop: { ask: "Drop it?", risky: true },
      force: { ask: "Discard uncommitted changes?", risky: true },
    },
  })
  await findButtonKey(tree, "confirm-yes").onPress()
  await bootData.settle()
  assert.equal(bootData.state.posts.length, 1)
  assert.deepEqual(bootData.state.posts[0], { path: "/api/act/repo/BP-1/accept", json: {} })
  assert.equal(Object.prototype.hasOwnProperty.call(bootData.state.posts[0].json, "force"), false)
  tree = bootData.render()
  assert.match(allText(tree), /Accepted BP-1/)
  assert.match(allText(tree), /status done/i)
  assert.equal(bootData.state.opened.length, 0)
  assert.equal(bootData.state.refreshes, 1)
})

test("a stale or failed fresh confirm blocks accept/drop and offers the web fallback", async () => {
  const stale = await boot({
    items: [item({ confirm: { accept: { ask: "Cached accept?", risky: false } } })],
    fleet: freshFleet({ status: "ready", confirm: { accept: null, drop: { ask: "Drop it?", risky: true }, force: null } }),
  })
  await findButton(stale.render(), "Accept").onPress()
  const errorTree = stale.render()
  const visible = allText(errorTree)
  assert.doesNotMatch(visible, /Cached accept/)
  assert.match(visible, /does not ask this confirmation/)
  assert.equal(stale.state.posts.length, 0)
  assert.ok(findAlert(errorTree))
  await findButtonKey(errorTree, "open-bullpen").onPress()
  assert.equal(stale.state.opened.length, 1)
  assert.deepEqual(stale.state.opened[0], { repo: "repo", id: "BP-1", who: "worker" })

  const failing = await boot({
    items: [item({ confirm: { accept: { ask: "Cached accept?", risky: false } } })],
    fleet: freshFleet(),
  })
  failing.state.getHandler = async (path) => {
    if (path === "/api/fleet") throw new Error("Network unavailable")
    if (path.startsWith("/api/diff/")) return diffPayload()
    throw new Error("Unexpected GET " + path)
  }
  await findButton(failing.render(), "Accept").onPress()
  const failTree = failing.render()
  assert.doesNotMatch(allText(failTree), /Cached accept/)
  assert.match(allText(failTree), /Network unavailable/)
  assert.equal(failing.state.posts.length, 0)
})

test("drop uses fresh risky confirmation, never force, and reports refusal or busy failures without retrying", async () => {
  const bootData = await boot({
    items: [item({ confirm: { drop: { ask: "Cached drop?", risky: false } } })],
    fleet: freshFleet({
      confirm: {
        accept: { ask: "Accept?", risky: false },
        drop: { ask: "Drop it and close PR?", risky: true },
        force: { ask: "Discard uncommitted changes?", risky: true },
      },
    }),
    postHandler: async (path, json) => {
      assert.equal(path, "/api/act/repo/BP-1/drop")
      assert.deepEqual(json, {})
      return { ok: false, error: "Uncommitted changes; drop refused." }
    },
  })
  await findButtonKey(bootData.render(), "act-drop").onPress()
  let tree = bootData.render()
  const visible = allText(tree)
  assert.match(visible, /Drop it and close PR\?/)
  assert.doesNotMatch(visible, /Cached drop/)
  assert.doesNotMatch(visible, /drop anyway/i)
  assert.doesNotMatch(visible, /force/i)
  assert.ok(findButtonKey(tree, "confirm-yes").props.variant === "danger")

  await findButtonKey(tree, "confirm-yes").onPress()
  await bootData.settle()
  tree = bootData.render()
  const after = allText(tree)
  assert.match(after, /Drop failed: Uncommitted changes; drop refused\./)
  assert.equal(bootData.state.posts.length, 1)
  assert.deepEqual(bootData.state.posts[0], { path: "/api/act/repo/BP-1/drop", json: {} })
  assert.doesNotMatch(after, /force/i)
  assert.ok(!findButtonKey(tree, "act-drop").props.disabled)

  const busy = await boot({
    items: [item()],
    fleet: freshFleet(),
    getHandler: async (path) => {
      if (path === "/api/fleet") return freshFleet()
      if (path.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + path)
    },
  })
  busy.bridge.post = async (path, json) => {
    busy.state.posts.push({ path, json })
    throw new Error("Another action is running")
  }
  await findButton(busy.render(), "Drop").onPress()
  await findButtonKey(busy.render(), "confirm-yes").onPress()
  await busy.settle()
  const busyTree = busy.render()
  assert.match(allText(busyTree), /Drop failed: Another action is running/)
  assert.match(allText(busyTree), /outcome may be unknown/i)
  assert.match(allText(busyTree), /Nothing will retry automatically/i)
  assert.equal(busy.state.posts.length, 1)
  assert.equal(busy.state.posts[0].path, "/api/act/repo/BP-1/drop")
  assert.equal(busy.state.opened.length, 0)
})

test("start/resume reconcile observed state: queued is not success, success updates details", async () => {
  const queued = await boot({
    items: [item({ status: "todo", group: "active" })],
    fleet: freshFleet({ status: "todo", group: "active" }),
    postHandler: async (path, json) => {
      assert.equal(path, "/api/act/repo/BP-1/start")
      assert.deepEqual(json, {})
      return { ok: true, running: true, act: "a-start" }
    },
  })
  await findButton(queued.render(), "Start").onPress()
  await queued.settle()
  const queuedVisible = allText(queued.render())
  assert.match(queuedVisible, /still queued/i)
  assert.match(queuedVisible, /not started yet/i)
  assert.doesNotMatch(queuedVisible, /Started BP-1/)
  assert.equal(queued.state.posts.length, 1)
  assert.ok(queued.taskCtx.waits.length > 0)
  const queuedTree = queued.render()
  assert.ok(!findButtonKey(queuedTree, "act-start").props.disabled)
  await findButtonKey(queuedTree, "open-bullpen").onPress()
  assert.equal(queued.state.opened.length, 1)

  let resumed = false
  let resumeFleetReads = 0
  const resumedBoot = await boot({
    items: [item({ status: "stopped", group: "active" })],
    getHandler: async (path) => {
      if (path === "/api/fleet") {
        resumeFleetReads++
        if (resumed) return freshFleet({ status: "working", group: "active", review: null })
        return freshFleet({ status: "stopped", group: "active" })
      }
      if (path.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + path)
    },
    postHandler: async (path, json) => {
      assert.equal(path, "/api/act/repo/BP-1/resume")
      assert.deepEqual(json, {})
      resumed = true
      return { ok: true, running: true, act: "a-resume" }
    },
  })
  await findButton(resumedBoot.render(), "Resume").onPress()
  await resumedBoot.settle()
  const resumedTree = resumedBoot.render()
  assert.match(allText(resumedTree), /Resumed BP-1: status working/)
  assert.match(allText(resumedTree), /Working/)
  assert.ok(resumeFleetReads >= 2)
  assert.equal(resumedBoot.state.posts.length, 1)
})

test("start/resume verifies fresh status before posting and handles busy/failure", async () => {
  const changed = await boot({
    items: [item({ status: "todo", group: "active" })],
    fleet: freshFleet({ status: "todo", group: "active" }),
  })
  changed.data.fleet = freshFleet({ status: "working", group: "active" })
  await findButton(changed.render(), "Start").onPress()
  const visible = allText(changed.render())
  assert.match(visible, /Task changed to working; start was not sent\./)
  assert.equal(changed.state.posts.length, 0)

  const failure = await boot({
    items: [item({ status: "stopped", group: "active" })],
    fleet: freshFleet({ status: "stopped", group: "active" }),
    postHandler: async () => { throw new Error("busy with another action") },
  })
  await findButton(failure.render(), "Resume").onPress()
  await failure.settle()
  const failedTree = failure.render()
  assert.match(allText(failedTree), /Resume failed: busy with another action/)
  assert.equal(failure.state.posts.length, 1)
  assert.ok(!findButtonKey(failedTree, "act-resume").props.disabled)
  assert.equal(failure.state.posts.length, 1)
})

test("selection changes mid-confirm and mid-action are never applied to the new task", async () => {
  const reconcileStarted = deferred()
  const reconcileGate = deferred()
  let afterPost = false
  const bootData = await boot({
    items: [
      item({ status: "todo", group: "active" }),
      item({ id: "BP-2", status: "ready", group: "needs", worktree: "/wt/BP-2" }),
    ],
    getHandler: async (path) => {
      if (path === "/api/fleet") {
        if (!afterPost) return freshFleet({ status: "todo", group: "active" })
        reconcileStarted.resolve()
        return await reconcileGate.promise
      }
      if (path.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + path)
    },
    postHandler: async (path, json) => {
      assert.equal(path, "/api/act/repo/BP-1/start")
      assert.deepEqual(json, {})
      afterPost = true
      return { ok: true, running: true, act: "a-old" }
    },
  })
  const press = findButton(bootData.render(), "Start").onPress()
  await reconcileStarted.promise
  bootData.setItems([
    item({ status: "working", group: "active" }),
    item({ id: "BP-2", status: "ready", group: "needs", worktree: "/wt/BP-2" }),
  ], { emit: false })
  bootData.bridge.select({ repo: "repo", id: "BP-2", who: "worker" })
  reconcileGate.resolve(freshFleet({ status: "working", group: "active" }))
  await press
  await bootData.settle()
  const tree = bootData.render()
  const visible = allText(tree)
  assert.match(visible, /BP-2/)
  assert.doesNotMatch(visible, /Started BP-1/)
  assert.doesNotMatch(visible, /Resumed BP-1/)
  assert.equal(bootData.state.posts.length, 1)
  assert.equal(bootData.state.posts[0].path, "/api/act/repo/BP-1/start")
  const accept = findButton(tree, "Accept")
  assert.ok(!accept.props.disabled)
})

test("selection change cancels an open confirmation without posting", async () => {
  const bootData = await boot({
    items: [
      item(),
      item({ id: "BP-2", status: "stopped", group: "active", worktree: "/wt/BP-2" }),
    ],
    fleet: freshFleet(),
  })
  await findButton(bootData.render(), "Accept").onPress()
  let tree = bootData.render()
  assert.match(allText(tree), /Accept and merge\?/)
  bootData.data.fleet = freshFleet({ id: "BP-2", status: "stopped", group: "active", worktree: "/wt/BP-2" })
  bootData.data.diff = diffPayload()
  bootData.bridge.select({ repo: "repo", id: "BP-2", who: "worker" })
  await bootData.settle()
  tree = bootData.render()
  assert.match(allText(tree), /BP-2/)
  assert.doesNotMatch(allText(tree), /Accept and merge\?/)
  assert.equal(bootData.state.posts.length, 0)
})

test("diff and details failures show accessible alerts, retry, and open web fallback", async () => {
  let failDiff = true
  let failDetails = true
  const bootData = await boot({
    items: [item()],
    getHandler: async (path) => {
      if (path === "/api/fleet") {
        if (failDetails) throw new Error("Fleet unavailable")
        return freshFleet()
      }
      if (path.startsWith("/api/diff/")) {
        if (failDiff) throw new Error("Diff server error")
        return diffPayload()
      }
      throw new Error("Unexpected GET " + path)
    },
  })
  let tree = bootData.render()
  let visible = allText(tree)
  assert.match(visible, /Couldn't read the diff: Diff server error/)
  assert.match(visible, /Couldn't read current details: Fleet unavailable/)
  assert.ok(findAlert(tree))
  assert.equal(bootData.state.posts.length, 0)

  await findButtonKey(tree, "open-bullpen").onPress()
  assert.deepEqual(bootData.state.opened[0], { repo: "repo", id: "BP-1", who: "worker" })

  failDiff = false
  failDetails = false
  await findButtonKey(tree, "retry-diff").onPress()
  await findButtonKey(bootData.render(), "retry-details").onPress()
  await bootData.settle()
  tree = bootData.render()
  visible = allText(tree)
  assert.match(visible, /\+new/)
  assert.match(visible, /Review: approved/)
  assert.doesNotMatch(visible, /Couldn't read/)

  const payloadError = await boot({
    items: [item()],
    getHandler: async (path) => {
      if (path === "/api/fleet") return freshFleet()
      if (path.startsWith("/api/diff/")) return { ok: false, error: "nothing to diff" }
      throw new Error("Unexpected GET " + path)
    },
  })
  assert.match(allText(payloadError.render()), /Couldn't read the diff: nothing to diff/)
})

test("no selection renders a safe empty state with no unprompted reads or writes", async () => {
  const taskMock = makeTaskMock()
  const records = { diffViewCalls: [] }
  const mod = loadReview(makeUi(records), taskMock.task)
  const mock = makeBridge({ items: [], current: undefined })
  const context = makeContext({})
  mod.installReview(context.ctx, mock.bridge)
  await taskMock.settle()
  const tree = context.render()
  const visible = allText(tree)
  assert.match(visible, /Select a Bullpen task to review/)
  assert.equal(mock.state.gets.length, 0)
  assert.equal(mock.state.posts.length, 0)
  await findButton(tree, "Open Mission").onPress()
  assert.equal(mock.state.opened.length, 1)
  assert.equal(mock.state.opened[0], undefined)
})

test("coordinator or missing selected task renders an informative state without posting", async () => {
  const coordinator = await boot({
    items: [item({ id: "c1", kind: "coordinator", title: "Coordinator chat", status: "blocked", worktree: undefined })],
    fleet: freshFleet(),
  })
  let tree = coordinator.render()
  assert.match(allText(tree), /Review is for tasks/)
  assert.equal(coordinator.state.posts.length, 0)
  assert.equal(coordinator.state.gets.length, 0)

  const missing = await boot({
    items: [],
    current: { repo: "repo", id: "BP-9", who: "worker" },
    fleet: freshFleet(),
  })
  tree = missing.render()
  assert.match(allText(tree), /no longer in the fleet/)
  assert.equal(missing.state.gets.length, 0)
  assert.equal(missing.state.posts.length, 0)
  await findButtonKey(tree, "retry-missing").onPress()
  await missing.settle()
  assert.equal(missing.state.refreshes, 1)
  assert.equal(missing.state.posts.length, 0)
})

test("actions credit only their own observed terminal states and surface mismatches", async () => {
  let startedFailed = false
  const startFail = await boot({
    items: [item({ status: "todo", group: "active" })],
    getHandler: async (requestPath) => {
      if (requestPath === "/api/fleet") {
        return startedFailed
          ? freshFleet({ status: "stopped", group: "active" })
          : freshFleet({ status: "todo", group: "active" })
      }
      if (requestPath.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + requestPath)
    },
    postHandler: async (requestPath, json) => {
      assert.equal(requestPath, "/api/act/repo/BP-1/start")
      assert.deepEqual(json, {})
      startedFailed = true
      return { ok: true, running: true, act: "a-start-failed" }
    },
  })
  await findButton(startFail.render(), "Start").onPress()
  await startFail.settle()
  const startTree = startFail.render()
  assert.match(allText(startTree), /did not start it/i)
  assert.match(allText(startTree), /stopped/i)
  assert.doesNotMatch(allText(startTree), /Started BP-1/)
  assert.equal(startFail.state.posts.length, 1)

  let acceptedElsewhere = false
  const acceptDropped = await boot({
    items: [item()],
    getHandler: async (requestPath) => {
      if (requestPath === "/api/fleet") {
        return acceptedElsewhere
          ? freshFleet({ status: "dropped", group: "done" })
          : freshFleet({ status: "ready", group: "needs" })
      }
      if (requestPath.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + requestPath)
    },
    postHandler: async (requestPath, json) => {
      assert.equal(requestPath, "/api/act/repo/BP-1/accept")
      assert.deepEqual(json, {})
      acceptedElsewhere = true
      return { ok: true, running: true, act: "a-accept-dropped" }
    },
  })
  await findButtonKey(acceptDropped.render(), "act-accept").onPress()
  await findButtonKey(acceptDropped.render(), "confirm-yes").onPress()
  await acceptDropped.settle()
  const acceptTree = acceptDropped.render()
  assert.match(allText(acceptTree), /was not confirmed: it was dropped instead/i)
  assert.doesNotMatch(allText(acceptTree), /Accepted BP-1/)
  assert.equal(acceptDropped.state.posts.length, 1)

  let droppedElsewhere = false
  const dropDone = await boot({
    items: [item()],
    getHandler: async (requestPath) => {
      if (requestPath === "/api/fleet") {
        return droppedElsewhere
          ? freshFleet({ status: "done", group: "done" })
          : freshFleet({ status: "ready", group: "needs" })
      }
      if (requestPath.startsWith("/api/diff/")) return diffPayload()
      throw new Error("Unexpected GET " + requestPath)
    },
    postHandler: async (requestPath, json) => {
      assert.equal(requestPath, "/api/act/repo/BP-1/drop")
      assert.deepEqual(json, {})
      droppedElsewhere = true
      return { ok: true, running: true, act: "a-drop-done" }
    },
  })
  await findButtonKey(dropDone.render(), "act-drop").onPress()
  await findButtonKey(dropDone.render(), "confirm-yes").onPress()
  await dropDone.settle()
  const dropTree = dropDone.render()
  assert.match(allText(dropTree), /was not confirmed: it was accepted instead/i)
  assert.doesNotMatch(allText(dropTree), /Dropped BP-1/)
  assert.equal(dropDone.state.posts.length, 1)
})

test("fleet updates refresh same-status details and reload diff when task status changes", async () => {
  let fleetData = freshFleet({
    status: "working",
    group: "active",
    risk: { level: "low", why: "old risk" },
    review: { verdict: "", kind: "full", round: 1 },
  })
  let diffData = diffPayload({
    files: [{ path: "first.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+first"] }] }],
  })
  const app = await boot({
    items: [item({ status: "working", group: "active" })],
    getHandler: async (requestPath) => {
      if (requestPath === "/api/fleet") return fleetData
      if (requestPath.startsWith("/api/diff/")) return diffData
      throw new Error("Unexpected GET " + requestPath)
    },
  })
  let visible = allText(app.render())
  assert.match(visible, /old risk/)
  assert.match(visible, /first\.txt/)
  const firstDiffReads = app.state.gets.filter((p) => p.startsWith("/api/diff/")).length

  fleetData = freshFleet({
    status: "working",
    group: "active",
    risk: { level: "high", why: "fresh risk" },
    review: { verdict: "changes", kind: "full", round: 2 },
  })
  app.emitFleet()
  await app.settle()
  visible = allText(app.render())
  assert.match(visible, /High risk/)
  assert.match(visible, /fresh risk/)
  assert.match(visible, /Review: changes requested · full review · round 2/)
  assert.doesNotMatch(visible, /old risk/)
  assert.equal(app.state.gets.filter((p) => p.startsWith("/api/diff/")).length, firstDiffReads)

  fleetData = freshFleet({
    status: "ready",
    group: "needs",
    risk: { level: "low", why: "ready risk" },
    review: { verdict: "approved", kind: "full", round: 2 },
  })
  diffData = diffPayload({
    files: [{ path: "second.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+second"] }] }],
  })
  app.setItems([item({ status: "ready", group: "needs" })])
  await app.settle()
  visible = allText(app.render())
  assert.match(visible, /second\.txt/)
  assert.match(visible, /ready risk/)
  assert.doesNotMatch(visible, /first\.txt/)
  const secondDiffReads = app.state.gets.filter((p) => p.startsWith("/api/diff/")).length
  assert.equal(secondDiffReads, firstDiffReads + 1)
})

test("real dirty-worktree drop refusal never offers or mentions force", async () => {
  const app = await boot({
    items: [item()],
    fleet: freshFleet(),
    postHandler: async (requestPath, json) => {
      assert.equal(requestPath, "/api/act/repo/BP-1/drop")
      assert.deepEqual(json, {})
      return { ok: false, error: "BP-1 has uncommitted changes in /wt/BP-1; pass --force to discard them" }
    },
  })
  await findButtonKey(app.render(), "act-drop").onPress()
  await findButtonKey(app.render(), "confirm-yes").onPress()
  await app.settle()
  const tree = app.render()
  const visible = allText(tree)
  assert.match(visible, /uncommitted changes/i)
  assert.doesNotMatch(visible, /force/i)
  assert.doesNotMatch(visible, /drop anyway/i)
  assert.equal(app.state.posts.length, 1)
  assert.equal(app.state.posts[0].path, "/api/act/repo/BP-1/drop")
  assert.deepEqual(app.state.posts[0].json, {})
})
