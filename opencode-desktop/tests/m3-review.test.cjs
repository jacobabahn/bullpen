"use strict"

const { test, assert, fs, os, path, loadTypescript, loadReview, makeUi, walk, allText, findButton, findButtonKey,
  buttonLabels, findAlert, makeTaskMock, makeContext, makeBridge, item, freshFleet, diffPayload, makeRouter, boot,
  deferred } = require("./m3-review-fixture.test.cjs")

test("registers native review panel and renders task review, risk and web-hunk diff via bridge", async () => {
  const bootData = await boot({
    items: [item({
      confirm: {
        accept: { ask: "Stale cached accept?", risky: true },
        drop: { ask: "Stale cached drop?", risky: true },
      },
    })],
    fleet: freshFleet({ risk: { level: "high", why: "changes how accept merges" }, review: { verdict: "approved", kind: "full", round: 2 } }),
  })
  assert.equal(bootData.panel.id, "review")
  assert.equal(bootData.panel.title, "Review")

  const tree = bootData.render()
  const visible = allText(tree)
  assert.match(visible, /repo · BP-1/)
  assert.match(visible, /High risk/)
  assert.match(visible, /changes how accept merges/)
  assert.match(visible, /Review: approved · full review · round 2/)
  assert.match(visible, /1 file, \+1 −0/)
  assert.match(visible, /a\.txt/)
  assert.match(visible, /\+1 −1/)
  assert.match(visible, /@@ -1 \+1 @@/)
  assert.match(visible, /-old/)
  assert.match(visible, /\+new/)
  assert.match(visible, / same/)
  assert.match(visible, /From bullpen diff BP-1/)
  assert.doesNotMatch(visible, /Stale cached/)
  assert.equal(bootData.records.diffViewCalls.length, 0)
  assert.equal(bootData.state.posts.length, 0)
  assert.deepEqual(bootData.state.opened, [])
  assert.deepEqual(bootData.state.gets, ["/api/fleet", "/api/diff/repo/BP-1"])
  assert.ok(bootData.state.gets.every((p) => p.startsWith("/api/")))
})

test("native diffView consumes reconstructed web hunks and falls back when it cannot", async () => {
  const patches = []
  const closed = []
  const services = {
    Diff: {
      FromPatch(patch) {
        patches.push(patch)
        return {
          Files: () => [{ path: "a.txt" }],
          Close() { closed.push(true) },
        }
      },
    },
  }
  const bootData = await boot({
    services,
    fleet: freshFleet(),
    diff: diffPayload({
      files: [
        { path: "a.txt", added: 1, removed: 1, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -1 +1 @@", lines: ["-old", "+new"] }] },
        { path: "image.bin", added: 0, removed: 0, uncommitted: false, untracked: false, binary: true, hunks: [] },
        { path: "new.txt", added: 0, removed: 0, uncommitted: true, untracked: true, binary: false, hunks: [] },
      ],
    }),
  })
  const tree = bootData.render()
  assert.equal(bootData.records.diffViewCalls.length, 1)
  assert.equal(bootData.records.diffViewCalls[0].mode, "unified")
  assert.equal(patches.length, 1)
  assert.match(patches[0], /diff --git a\/a\.txt b\/a\.txt/)
  assert.match(patches[0], /--- a\/a\.txt/)
  assert.match(patches[0], /\+\+\+ b\/a\.txt/)
  assert.match(patches[0], /@@ -1 \+1 @@/)
  assert.match(patches[0], /-old\n\+new/)
  assert.doesNotMatch(patches[0], /image\.bin|new\.txt/)
  const visible = allText(tree)
  assert.match(visible, /Other changes/)
  assert.match(visible, /image\.bin/)
  assert.match(visible, /binary/)
  assert.match(visible, /new\.txt/)
  assert.match(visible, /untracked/)
  assert.equal(closed.length, 0)

  const failing = await boot({
    services: {
      Diff: {
        FromPatch() { throw new Error("unsupported patch") },
      },
    },
    fleet: freshFleet(),
    diff: diffPayload(),
  })
  const fallbackTree = failing.render()
  const failingVisible = allText(fallbackTree)
  assert.equal(failing.records.diffViewCalls.length, 0)
  assert.match(failingVisible, /a\.txt/)
  assert.match(failingVisible, /\+new/)
  assert.match(failingVisible, /-old/)
})

test("native diffView fallback closes a mismatched document and handles malformed hunks", async () => {
  let closed = 0
  const bootData = await boot({
    services: {
      Diff: {
        FromPatch() {
          return { Files: () => [], Close() { closed++ } }
        },
      },
    },
    fleet: freshFleet(),
    diff: diffPayload(),
  })
  const visible = allText(bootData.render())
  assert.equal(closed, 1)
  assert.match(visible, /a\.txt/)
  assert.match(visible, /\+new/)

  const spaced = await boot({
    services: {
      Diff: {
        FromPatch(patch) {
          assert.fail("should not parse a file path with spaces into a patch: " + patch)
        },
      },
    },
    fleet: freshFleet(),
    diff: diffPayload({
      files: [
        { path: "has space.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+hello"] }] },
      ],
    }),
  })
  const spacedVisible = allText(spaced.render())
  assert.equal(spaced.records.diffViewCalls.length, 0)
  assert.match(spacedVisible, /has space\.txt/)
  assert.match(spacedVisible, /\+hello/)
})

test("diff and details obey worktree and selection identity and discard stale responses", async () => {
  const firstDiff = deferred()
  let diffReads = 0
  const bootData = await boot({
    items: [item({ worktree: "/wt/old" })],
    fleet: freshFleet({ worktree: "/wt/old" }),
    onDiffRead: async () => {
      diffReads++
      if (diffReads === 1) await firstDiff.promise
    },
  })
  let tree = bootData.render()
  assert.match(allText(tree), /Reading its diff…/)

  bootData.data.diff = diffPayload({
    files: [{ path: "new.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+fresh"] }] }],
  })
  bootData.data.fleet = freshFleet({ worktree: "/wt/new" })
  bootData.setItems([item({ worktree: "/wt/new" })])
  await bootData.settle()
  tree = bootData.render()
  assert.match(allText(tree), /new\.txt/)
  assert.match(allText(tree), /\+fresh/)
  firstDiff.resolve(diffPayload({
    files: [{ path: "old.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+old"] }] }],
  }))
  await bootData.settle()
  tree = bootData.render()
  assert.match(allText(tree), /new\.txt/)
  assert.match(allText(tree), /\+fresh/)
  assert.doesNotMatch(allText(tree), /old\.txt/)
  assert.equal(bootData.state.gets.filter((p) => p.startsWith("/api/diff/")).length, 2)

  const secondDiff = deferred()
  let reads = 0
  const second = await boot({
    items: [item(), item({ id: "BP-2", worktree: "/wt/BP-2", status: "stopped", group: "active" })],
    fleet: freshFleet(),
    onDiffRead: async () => {
      reads++
      if (reads === 1) await secondDiff.promise
    },
  })
  await second.settle()
  const oldTree = second.render()
  assert.match(allText(oldTree), /Reading its diff…/)
  second.data.fleet = freshFleet({ id: "BP-2", status: "stopped", group: "active", worktree: "/wt/BP-2" })
  second.data.diff = diffPayload({
    files: [{ path: "second.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+two"] }] }],
  })
  second.bridge.select({ repo: "repo", id: "BP-2", who: "worker" })
  await second.settle()
  secondDiff.resolve(diffPayload({
    files: [{ path: "first.txt", added: 1, removed: 0, uncommitted: false, untracked: false, binary: false, hunks: [{ at: "@@ -0,0 +1 @@", lines: ["+one"] }] }],
  }))
  await second.settle()
  const newTree = second.render()
  assert.match(allText(newTree), /BP-2/)
  assert.match(allText(newTree), /second\.txt/)
  assert.match(allText(newTree), /\+two/)
  assert.doesNotMatch(allText(newTree), /first\.txt/)
})


test("themed diff fallback bounds empty hunks and reports truncation", async () => {
  const hunks = []
  for (let i = 0; i < 600; i++) hunks.push({ at: `@@ -${i + 1},0 +${i + 1},0 @@`, lines: [] })
  const app = await boot({
    items: [item()],
    fleet: freshFleet(),
    diff: diffPayload({
      files: [{ path: "empty-hunks.txt", added: 0, removed: 0, uncommitted: false, untracked: false, binary: false, hunks }],
    }),
  })
  const visible = allText(app.render())
  assert.match(visible, /empty-hunks\.txt/)
  assert.match(visible, /Preview truncated for length/)
  const headers = visible.match(/@@ -/g) || []
  assert.ok(headers.length > 0 && headers.length <= 400, `rendered ${headers.length} hunk headers`)
})
