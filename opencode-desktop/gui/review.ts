import ui from "@opencode/ui"
import type { Bridge, Feature, Item, Target } from "./shared"
import {
  MAX_RENDER_FILES,
  MAX_RENDER_LINES,
  MAX_RENDER_HUNKS,
  MAX_DIFF_FILES,
  MAX_DIFF_HUNKS,
  MAX_DIFF_LINES,
  MAX_TEXT,
  UNSAFE_TEXT,
  URL_TEXT,
  isObj,
  text,
  clip,
  safeNotice,
  actionError,
  errorMessage,
  getService,
  keyOf,
  itemSig,
  itemDetailSig,
  itemDiffSig,
  targetCopy,
  parseConfirm,
  parseRisk,
  parseReview,
  fleetRepos,
  findFreshTask,
  detailsFrom,
  normalizeDiff,
  patchable,
  buildNativeDiffPatch,
  buildNativeDiff,
  closeNative,
  statusLabel,
  statusTone,
  riskTone,
  availableActions,
  actionWord,
  doingLabel,
  pastWord,
  confirmFor,
  observedSuccess,
  mismatchMessage,
  pendingMessage,
  emptyReason,
  fileTags,
  lineFill,
  lineColor,
  reviewLine,
  noticeTone,
  renderThemedFiles,
} from "./review-model"
import type {
  Action,
  NoticeTone,
  DiffHunk,
  DiffFile,
  DiffPayload,
  ConfirmSet,
  RiskInfo,
  ReviewInfo,
  FreshTask,
  TaskDetails,
  DetailState,
  DiffState,
  ConfirmState,
  ActionRun,
  Notice,
} from "./review-model"

export function installReview(ctx: WindowContext, bridge: Bridge): void {
  const changed = ctx.CreateSignal()
  const actionRuns = new Map<string, ActionRun>()

  let selected: Target | undefined = bridge.current()
  let activeKey = ""
  let activeSig = ""
  let detailToken = 0
  let detail: DetailState | null = null
  let diffToken = 0
  let diffState: DiffState | null = null
  let confirmToken = 0
  let confirm: ConfirmState | null = null
  let actionSeq = 0
  let notice: Notice | null = null
  let fleetRefreshQueued = false

  function bump() {
    try { changed.Fire() } catch {}
  }

  function schedule(work: () => Promise<void>): void {
    const start = () => {
      try {
        return work().catch(() => {})
      } catch {
        return undefined
      }
    }
    if (typeof task !== "undefined" && task && typeof task.spawn === "function") {
      try {
        task.spawn(start)
        return
      } catch {}
    }
    void Promise.resolve().then(start)
  }

  async function pause(seconds: number): Promise<void> {
    if (typeof task !== "undefined" && task && typeof task.wait === "function") {
      try {
        await task.wait(seconds)
        return
      } catch {}
    }
    await Promise.resolve()
  }

  function askBridgeRefresh() {
    try {
      const pending = bridge.refresh()
      if (pending && typeof (pending as any).catch === "function") (pending as any).catch(() => {})
    } catch {}
  }

  function selectedItem(): Item | undefined {
    if (!selected) return undefined
    const items = bridge.items() || []
    let fallback: Item | undefined
    for (const item of items) {
      if (!item || item.repo !== selected.repo || item.id !== selected.id) continue
      if (item.who === selected.who) return item
      if (!fallback) fallback = item
    }
    return fallback
  }

  function clearDiff() {
    diffToken++
    if (diffState) closeNative(diffState.native)
    diffState = null
  }

  function syncSelection() {
    const item = selectedItem()
    const nextKey = selected ? keyOf(selected) : ""
    const nextSig = item ? itemSig(item) : selected ? ["missing", selected.repo, selected.id, selected.who].join("\u0000") : ""
    if (nextKey === activeKey && nextSig === activeSig) return
    const keyChanged = nextKey !== activeKey
    activeKey = nextKey
    activeSig = nextSig
    confirmToken++
    confirm = null
    detailToken++
    detail = null
    clearDiff()
    if (keyChanged || !item) notice = null
    bump()
    if (item && item.kind === "task") {
      schedule(() => loadDetails(item))
      schedule(() => loadDiff(item))
    }
  }

  async function loadDetails(item: Item, quiet = false): Promise<void> {
    const token = ++detailToken
    const key = keyOf(item)
    const sig = itemSig(item)
    const itemSigNow = itemDetailSig(item)
    const keep = quiet && detail && detail.key === key && detail.sig === sig && detail.status === "ready"
    if (keep && detail) {
      detail = { ...detail, token, itemSig: itemSigNow }
    } else {
      detail = { token, key, sig, itemSig: itemSigNow, status: "loading" }
      bump()
    }
    try {
      const raw = await bridge.get("/api/fleet")
      if (token !== detailToken || activeKey !== key || activeSig !== sig) return
      const fresh = findFreshTask(raw, item)
      if (!fresh) {
        detail = { token, key, sig, itemSig: itemSigNow, status: "error", error: "Task is no longer listed." }
        bump()
        return
      }
      detail = { token, key, sig, itemSig: itemSigNow, status: "ready", data: detailsFrom(fresh) }
      bump()
    } catch (error) {
      if (token !== detailToken || activeKey !== key || activeSig !== sig) return
      detail = { token, key, sig, itemSig: itemSigNow, status: "error", error: errorMessage(error, "Couldn't read current task details.") }
      bump()
    }
  }

  async function loadDiff(item: Item): Promise<void> {
    const token = ++diffToken
    const key = keyOf(item)
    const sig = itemSig(item)
    const itemSigNow = itemDiffSig(item)
    if (diffState) closeNative(diffState.native)
    diffState = { token, key, sig, itemSig: itemSigNow, status: "loading" }
    bump()
    try {
      const raw = await bridge.get(bridge.path("diff", item))
      if (token !== diffToken || activeKey !== key || activeSig !== sig) return
      const data = normalizeDiff(raw)
      const built = buildNativeDiff(ctx, data)
      if (token !== diffToken || activeKey !== key || activeSig !== sig) {
        closeNative(built.native)
        return
      }
      diffState = { token, key, sig, itemSig: itemSigNow, status: "ready", data, native: built.native, fallbackFiles: built.fallbackFiles }
      bump()
    } catch (error) {
      if (token !== diffToken || activeKey !== key || activeSig !== sig) return
      diffState = { token, key, sig, itemSig: itemSigNow, status: "error", error: errorMessage(error, "Couldn't read the diff.") }
      bump()
    }
  }

  function applyFreshDetails(fresh: FreshTask, key: string) {
    if (activeKey !== key) return
    detailToken++
    const item = selectedItem()
    const sourceSig = item && keyOf(item) === key ? itemDetailSig(item) : ""
    detail = { token: detailToken, key, sig: activeSig, itemSig: sourceSig, status: "ready", data: detailsFrom(fresh) }
    bump()
  }

  async function refreshSelected(): Promise<void> {
    const item = selectedItem()
    if (!selected || !item || item.kind !== "task") {
      if (selected) askBridgeRefresh()
      return
    }
    notice = null
    bump()
    askBridgeRefresh()
    await Promise.all([loadDetails(item), loadDiff(item)])
  }

  function removeRun(run: ActionRun) {
    const current = actionRuns.get(run.key)
    if (current && current.id === run.id) actionRuns.delete(run.key)
  }

  function finishRun(run: ActionRun, result: { tone: NoticeTone; text: string }) {
    removeRun(run)
    if (activeKey === run.key) {
      notice = { key: run.key, tone: result.tone, text: safeNotice(result.text, 600) }
      bump()
    }
    askBridgeRefresh()
  }

  async function reconcile(run: ActionRun, response: Record<string, any>) {
    run.phase = "reconciling"
    if (activeKey === run.key) bump()
    const delays = [0, 0.35, 0.75, 1.25, 2, 3]
    let lastStatus: string | undefined
    let lastError: string | undefined
    for (let i = 0; i < delays.length; i++) {
      if (i > 0) await pause(delays[i])
      if (activeKey !== run.key) {
        removeRun(run)
        askBridgeRefresh()
        return
      }
      let raw: unknown
      try {
        raw = await bridge.get("/api/fleet")
      } catch (error) {
        lastError = errorMessage(error, "Couldn't read the fleet.")
        continue
      }
      if (activeKey !== run.key) {
        removeRun(run)
        askBridgeRefresh()
        return
      }
      let fresh: FreshTask | undefined
      try {
        fresh = findFreshTask(raw, run.target)
      } catch (error) {
        lastError = errorMessage(error, "Unexpected fleet response.")
        continue
      }
      if (fresh) {
        lastStatus = fresh.status
        applyFreshDetails(fresh, run.key)
        if (observedSuccess(run.action, fresh)) {
          const said = text(response.said).trim()
          finishRun(run, {
            tone: "success",
            text: `${pastWord(run)} ${run.target.id}: status ${fresh.status}.${said ? " " + said : ""}`,
          })
          return
        }
        const mismatch = mismatchMessage(run, fresh.status)
        if (mismatch) {
          finishRun(run, { tone: "error", text: mismatch })
          return
        }
      } else {
        lastStatus = "not listed"
      }
    }
    if (activeKey !== run.key) {
      removeRun(run)
      askBridgeRefresh()
      return
    }
    if (lastError && lastStatus === undefined) {
      finishRun(run, { tone: "error", text: `Couldn't confirm ${run.action} for ${run.target.id}: ${lastError}` })
      return
    }
    finishRun(run, { tone: "warning", text: pendingMessage(run, lastStatus) })
  }

  async function postAction(run: ActionRun) {
    run.phase = "posting"
    if (activeKey === run.key) bump()
    const url = bridge.path("act", run.target) + "/" + encodeURIComponent(run.action)
    let response: unknown
    try {
      response = await bridge.post(url, {})
    } catch (error) {
      finishRun(run, {
        tone: "error",
        text: `${run.verb} failed: ${actionError(run.action, errorMessage(error, "The server refused it."))} The outcome may be unknown; check Bullpen web before trying again. Nothing will retry automatically.`,
      })
      return
    }
    if (activeKey !== run.key) {
      removeRun(run)
      askBridgeRefresh()
      return
    }
    if (!isObj(response)) {
      finishRun(run, { tone: "error", text: `${run.verb} failed: unexpected server response.` })
      return
    }
    const errRaw = text(response.error).trim()
    if (response.ok !== true || errRaw) {
      const err = errRaw ? actionError(run.action, errRaw) : ""
      const said = text(response.said).trim() ? safeNotice(text(response.said).trim(), 300) : ""
      const extra = response.unknown === true || response.lost === true ? " It may have run; check before retrying." : ""
      const why = err || said || "The server did not confirm it."
      finishRun(run, { tone: "error", text: `${run.verb} failed: ${why}${extra}` })
      return
    }
    await reconcile(run, response)
  }

  async function openConfirm(action: "accept" | "drop"): Promise<void> {
    const target = selected
    const item = selectedItem()
    if (!target || !item || item.kind !== "task") return
    const key = keyOf(target)
    if (actionRuns.has(key)) return
    const token = ++confirmToken
    const sig = itemSig(item)
    const state: ConfirmState = {
      token,
      key,
      sig,
      target: targetCopy(target),
      action,
      verb: actionWord(action, item.status),
      loading: true,
    }
    confirm = state
    notice = null
    bump()
    try {
      const raw = await bridge.get("/api/fleet")
      if (confirm !== state || token !== confirmToken || activeKey !== key || activeSig !== sig) return
      const fresh = findFreshTask(raw, target)
      if (!fresh) {
        state.loading = false
        state.error = "Task is no longer listed."
        bump()
        return
      }
      const q = confirmFor(fresh, action)
      if (!q) {
        state.loading = false
        state.error = `Task status is ${statusLabel(fresh.status).toLowerCase()}; it does not ask this confirmation.`
        bump()
        return
      }
      state.loading = false
      state.ask = q.ask
      state.risky = q.risky
      state.verb = actionWord(action, fresh.status)
      state.status = fresh.status
      bump()
    } catch (error) {
      if (confirm !== state || token !== confirmToken) return
      state.loading = false
      state.error = errorMessage(error, "Couldn't read the current confirmation from the server.")
      bump()
    }
  }

  function cancelConfirm() {
    confirmToken++
    confirm = null
    bump()
  }

  async function confirmYes(): Promise<void> {
    const state = confirm
    if (!state || state.loading || state.error || !state.ask) return
    const token = confirmToken
    const key = state.key
    const sig = state.sig
    state.loading = true
    bump()
    let raw: unknown
    try {
      raw = await bridge.get("/api/fleet")
    } catch (error) {
      if (confirm === state && confirmToken === token) {
        state.loading = false
        state.error = errorMessage(error, "Couldn't verify the confirmation with the server.")
        bump()
      }
      return
    }
    if (confirm !== state || confirmToken !== token || activeKey !== key || activeSig !== sig) return
    let fresh: FreshTask | undefined
    try {
      fresh = findFreshTask(raw, state.target)
    } catch (error) {
      state.loading = false
      state.error = errorMessage(error, "Couldn't verify the confirmation with the server.")
      bump()
      return
    }
    if (!fresh) {
      state.loading = false
      state.error = "Task is no longer listed; no action was sent."
      bump()
      return
    }
    const q = confirmFor(fresh, state.action)
    if (!q) {
      state.loading = false
      state.error = `Task changed to ${fresh.status}; no action was sent.`
      bump()
      return
    }
    if (fresh.status !== state.status || q.ask !== state.ask || q.risky !== state.risky) {
      const changedState: ConfirmState = {
        token: ++confirmToken,
        key,
        sig,
        target: state.target,
        action: state.action,
        verb: actionWord(state.action, fresh.status),
        loading: false,
        changed: true,
        ask: q.ask,
        risky: q.risky,
        status: fresh.status,
      }
      confirm = changedState
      bump()
      return
    }
    const item = selectedItem()
    if (!item || keyOf(item) !== key || itemSig(item) !== sig) {
      cancelConfirm()
      return
    }
    const run: ActionRun = {
      id: ++actionSeq,
      key,
      target: state.target,
      action: state.action,
      verb: state.verb,
      statusBefore: fresh.status,
      phase: "posting",
    }
    confirm = null
    actionRuns.set(key, run)
    bump()
    await postAction(run)
  }

  async function startOrResume(action: "start" | "resume"): Promise<void> {
    const target = selected
    const item = selectedItem()
    if (!target || !item || item.kind !== "task") return
    const key = keyOf(target)
    if (actionRuns.has(key) || (confirm && confirm.key === key)) return
    const sig = itemSig(item)
    const run: ActionRun = {
      id: ++actionSeq,
      key,
      target: targetCopy(target),
      action,
      verb: actionWord(action, item.status),
      statusBefore: item.status,
      phase: "verifying",
    }
    actionRuns.set(key, run)
    notice = null
    bump()
    let raw: unknown
    try {
      raw = await bridge.get("/api/fleet")
    } catch (error) {
      finishRun(run, { tone: "error", text: `Couldn't verify the task before ${run.verb.toLowerCase()}: ${errorMessage(error, "server unavailable")}` })
      return
    }
    if (activeKey !== key || activeSig !== sig) {
      removeRun(run)
      askBridgeRefresh()
      return
    }
    let fresh: FreshTask | undefined
    try {
      fresh = findFreshTask(raw, target)
    } catch (error) {
      finishRun(run, { tone: "error", text: `Couldn't verify the task before ${run.verb.toLowerCase()}: ${errorMessage(error, "unexpected fleet response")}` })
      return
    }
    if (!fresh) {
      finishRun(run, { tone: "error", text: `Task is no longer listed; ${run.verb.toLowerCase()} was not sent.` })
      return
    }
    const allowed = action === "start" ? ["todo", "queued"] : ["stopped"]
    if (!allowed.includes(fresh.status)) {
      applyFreshDetails(fresh, key)
      finishRun(run, { tone: "error", text: `Task changed to ${fresh.status}; ${run.verb.toLowerCase()} was not sent.` })
      return
    }
    run.statusBefore = fresh.status
    await postAction(run)
  }

  function onSelection(target: Target | undefined) {
    selected = target
    syncSelection()
  }

  function queueFleetDetails(item: Item) {
    if (fleetRefreshQueued) return
    fleetRefreshQueued = true
    schedule(async () => {
      fleetRefreshQueued = false
      const current = selectedItem()
      if (!current || current.kind !== "task" || keyOf(current) !== activeKey) return
      if (detail && detail.key === activeKey && detail.status === "loading") return
      await loadDetails(current, true)
    })
  }

  function onFleet() {
    const item = selectedItem()
    const nextKey = selected ? keyOf(selected) : ""
    const nextSig = item ? itemSig(item) : selected ? ["missing", selected.repo, selected.id, selected.who].join("\u0000") : ""
    if (nextKey !== activeKey || nextSig !== activeSig) {
      syncSelection()
      return
    }
    bump()
    if (!item || item.kind !== "task") return
    const currentDetail = detail && detail.key === activeKey && detail.sig === activeSig ? detail : null
    if (currentDetail && currentDetail.status === "loading") return
    if (!currentDetail || currentDetail.status !== "ready") {
      schedule(() => loadDetails(item))
    } else if (currentDetail.itemSig !== itemDetailSig(item)) {
      schedule(() => loadDetails(item, true))
    } else {
      queueFleetDetails(item)
    }
    const currentDiff = diffState && diffState.key === activeKey && diffState.sig === activeSig ? diffState : null
    if (!currentDiff || currentDiff.status !== "loading") {
      if (!currentDiff || currentDiff.itemSig !== itemDiffSig(item)) schedule(() => loadDiff(item))
    }
  }

  function openWeb(target?: Target) {
    try { bridge.openWeb(target ? targetCopy(target) : undefined) } catch {}
  }

  function openWebButton(view: View, target?: Target) {
    const label = target ? "Open in Bullpen" : "Open Mission"
    return ui.button({
      key: "open-bullpen",
      text: label,
      variant: "ghost",
      size: "small",
      onPress: view.Handler(() => openWeb(target)),
    })
  }

  function renderConfirmCard(view: View, state: ConfirmState, item: Item) {
    const risky = state.risky === true
    const kids: any[] = []
    if (state.loading) {
      kids.push(ui.text(`Checking the current question for ${item.id}…`, { size: 12, color: "text-weak", wrap: true }))
    } else if (state.error) {
      kids.push(ui.text(state.error, { size: 12, color: "status-danger-strong", wrap: true, maxLines: 3 }))
    } else {
      if (state.changed) {
        kids.push(ui.text("The question changed. Review it again before confirming.", { size: 11, color: "status-warning", wrap: true }))
      }
      kids.push(ui.text(`${item.id}: ${state.ask || ""}`, { size: 13, weight: "bold", color: "text-strong", wrap: true, maxLines: 4 }))
      if (risky) kids.push(ui.text("This action is risky.", { size: 11, color: "status-danger-strong" }))
    }
    const buttons: any[] = [
      ui.button({
        key: "confirm-cancel",
        text: "Cancel",
        variant: "ghost",
        size: "small",
        onPress: view.Handler(() => cancelConfirm()),
      }),
    ]
    if (state.error) {
      buttons.push(ui.button({
        key: "confirm-retry",
        text: "Check again",
        variant: "outline",
        size: "small",
        onPress: view.Handler(() => openConfirm(state.action)),
      }))
    } else if (!state.loading) {
      buttons.push(ui.button({
        key: "confirm-yes",
        text: state.verb || actionWord(state.action, state.status || item.status),
        variant: risky ? "danger" : "primary",
        size: "small",
        disabled: state.loading,
        onPress: view.Handler(() => confirmYes()),
      }))
    }
    kids.push(ui.row({ key: "confirm-actions", gap: 8, wrap: true, align: "center" }, buttons))
    return ui.col({
      key: "review-confirm",
      gap: 8,
      pad: 10,
      radius: 8,
      borderWidth: 1,
      border: risky ? "status-danger" : state.error ? "status-danger" : "border-weak",
      fill: risky ? "status-danger-bg" : state.error ? "status-danger-bg" : "surface-2",
      role: state.error ? "alert" : "group",
      label: `${state.verb || actionWord(state.action, state.status || item.status)} ${item.id}`,
    }, kids)
  }

  function renderDiffSection(view: View, item: Item) {
    const state = diffState && diffState.key === activeKey && diffState.sig === activeSig ? diffState : null
    const kids: any[] = [
      ui.row({ key: "diff-head", gap: 8, wrap: true, align: "center" }, [
        ui.text("Diff", { size: 13, weight: "bold", color: "text-strong", role: "heading" }),
        ui.box({ grow: 1 }),
        ui.button({
          key: "reload-diff",
          text: state && state.status === "loading" ? "Reading…" : "Reload diff",
          variant: "ghost",
          size: "small",
          disabled: !!state && state.status === "loading",
          onPress: view.Handler(async () => {
            const current = selectedItem()
            if (current && current.kind === "task") await loadDiff(current)
          }),
        }),
      ]),
    ]
    if (!state || state.status === "loading") {
      kids.push(ui.text("Reading its diff…", { size: 12, color: "text-weak" }))
      return ui.col({ key: "review-diff", gap: 6 }, kids)
    }
    if (state.status === "error") {
      kids.push(ui.box({ key: "diff-error", role: "alert", gap: 6, pad: 8, radius: 8, fill: "status-danger-bg", border: "status-danger", borderWidth: 1 }, [
        ui.text(`Couldn't read the diff: ${state.error || "Unknown error."}`, { size: 12, color: "status-danger-strong", wrap: true, maxLines: 4 }),
        ui.row({ gap: 8, wrap: true }, [
          ui.button({
            key: "retry-diff",
            text: "Retry diff",
            variant: "outline",
            size: "small",
            onPress: view.Handler(async () => {
              const current = selectedItem()
              if (current && current.kind === "task") await loadDiff(current)
            }),
          }),
          openWebButton(view, selected),
        ]),
      ]))
      return ui.col({ key: "review-diff", gap: 6 }, kids)
    }
    const data = state.data!
    if (!data.files.length) {
      kids.push(ui.text(data.note || "No changes.", { size: 12, color: "text-weak", wrap: true, maxLines: 4 }))
    } else if (state.native && typeof (ui as any).diffView === "function") {
      kids.push(ui.box({
        key: "native-diff",
        fill: "surface-1",
        border: "border-weak",
        borderWidth: 1,
        radius: 8,
        clip: true,
      }, [
        ui.diffView({ key: "review-diff-view", diff: state.native, mode: "unified" }),
      ]))
      const fallbackFiles = state.fallbackFiles || []
      if (fallbackFiles.length) {
        kids.push(ui.text("Other changes", { size: 12, weight: "bold", color: "text-weak" }))
        kids.push(...renderThemedFiles(fallbackFiles))
      }
    } else {
      const files = state.fallbackFiles && state.fallbackFiles.length ? state.fallbackFiles : data.files
      kids.push(...renderThemedFiles(files))
    }
    if (data.cut) {
      kids.push(ui.text("It's long: the rest is cut. bullpen diff shows it whole.", {
        key: "diff-cut",
        size: 11,
        color: "status-warning",
        wrap: true,
      }))
    }
    if (data.note) {
      kids.push(ui.text(data.note, { size: 11, color: "text-weak", wrap: true, maxLines: 3 }))
    }
    if (data.files.length) {
      kids.push(ui.text(`From bullpen diff ${item.id}: its branch against the base, then what isn't committed yet.`, {
        size: 11,
        color: "text-weaker",
        wrap: true,
        maxLines: 2,
      }))
    }
    return ui.col({ key: "review-diff", gap: 6 }, kids)
  }

  function renderDetails(view: View, item: Item) {
    const state = detail && detail.key === activeKey && detail.sig === activeSig ? detail : null
    if (!state || state.status === "loading") {
      return ui.col({ key: "review-details", gap: 4 }, [
        ui.text("Reading review and risk details…", { size: 12, color: "text-weak" }),
      ])
    }
    if (state.status === "error") {
      return ui.box({
        key: "details-error",
        role: "alert",
        gap: 6,
        pad: 8,
        radius: 8,
        fill: "status-danger-bg",
        border: "status-danger",
        borderWidth: 1,
      }, [
        ui.text(`Couldn't read current details: ${state.error || "Unknown error."}`, { size: 12, color: "status-danger-strong", wrap: true, maxLines: 4 }),
        ui.row({ gap: 8, wrap: true }, [
          ui.button({
            key: "retry-details",
            text: "Retry details",
            variant: "outline",
            size: "small",
            onPress: view.Handler(async () => {
              const current = selectedItem()
              if (current && current.kind === "task") await loadDetails(current)
            }),
          }),
          openWebButton(view, selected),
        ]),
      ])
    }
    const data = state.data!
    const kids: any[] = []
    const status = data.status || item.status
    kids.push(ui.row({ key: "detail-status", gap: 6, wrap: true, align: "center" }, [
      ui.pill({ text: statusLabel(status), tone: statusTone(status) }),
      data.risk
        ? ui.pill({ text: `${data.risk.level.charAt(0).toUpperCase()}${data.risk.level.slice(1)} risk`, tone: riskTone(data.risk.level) })
        : ui.text("No risk label", { size: 11, color: "text-weaker" }),
      data.diffstat ? ui.text(data.diffstat, { size: 11, mono: true, color: "text-weak" }) : null,
    ]))
    if (data.risk && data.risk.why) {
      kids.push(ui.text(data.risk.why, { size: 12, color: "text-base", wrap: true, maxLines: 3 }))
    }
    kids.push(ui.text(reviewLine(data.review), { size: 12, color: "text-base", wrap: true, maxLines: 3 }))
    const meta: string[] = []
    if (data.pr) {
      const prNum = (data.pr.match(/\/pull\/(\d+)/) || [])[1]
      meta.push(prNum ? `Pull request #${prNum}` : "Pull request")
    } else if (data.local) meta.push(data.branch ? `Local branch ${data.branch}` : "Local branch")
    if (data.base) meta.push(`Base ${data.base}`)
    if (meta.length) kids.push(ui.text(meta.join(" · "), { size: 11, color: "text-weak", wrap: true, maxLines: 2 }))
    if (data.why) kids.push(ui.text(data.why, { size: 11, color: "text-weaker", wrap: true, maxLines: 2 }))
    const worktree = data.worktree || item.worktree || ""
    if (worktree) {
      kids.push(ui.text(`Worktree: ${worktree}`, {
        size: 11,
        mono: true,
        color: "text-weaker",
        truncate: true,
        help: worktree,
        selectable: true,
      }))
    }
    if (data.root) {
      kids.push(ui.text(`Repository root: ${data.root}`, {
        size: 11,
        mono: true,
        color: "text-weaker",
        truncate: true,
        help: data.root,
        selectable: true,
      }))
    }
    return ui.col({ key: "review-details", gap: 5 }, kids)
  }

  function renderActions(view: View, item: Item) {
    const state = detail && detail.key === activeKey && detail.sig === activeSig && detail.status === "ready" ? detail : null
    const status = state && state.data ? state.data.status : item.status
    const actions = availableActions(status)
    const busy = actionRuns.get(activeKey)
    const confirming = !!confirm && confirm.key === activeKey
    if (!actions.length) {
      return ui.text(`No review actions for status ${statusLabel(status).toLowerCase()}.`, {
        key: "no-actions",
        size: 11,
        color: "text-weaker",
        wrap: true,
      })
    }
    const buttons = actions.map((action) => {
      const own = !!busy && busy.action === action
      const disabled = !!busy || confirming
      const label = own ? doingLabel(action, status) : actionWord(action, status)
      return ui.button({
        key: `act-${action}`,
        text: label,
        variant: action === "drop" ? "danger" : "primary",
        size: "small",
        disabled,
        loading: own,
        help: action === "accept" ? "Confirm on the server before running" : undefined,
        onPress: view.Handler(async () => {
          if (action === "accept" || action === "drop") await openConfirm(action)
          else await startOrResume(action)
        }),
      })
    })
    return ui.row({ key: "review-actions", gap: 8, wrap: true, align: "center" }, buttons)
  }

  function renderTask(view: View, item: Item) {
    const kids: any[] = []
    const status = detail && detail.key === activeKey && detail.sig === activeSig && detail.status === "ready" && detail.data
      ? detail.data.status
      : item.status
    kids.push(ui.col({ key: "task-head", gap: 4 }, [
      ui.row({ key: "task-id", gap: 6, wrap: true, align: "center" }, [
        ui.text(`${item.repo} · ${item.id}`, { size: 14, weight: "bold", color: "text-strong", noWrap: true, role: "heading" }),
        ui.pill({ text: statusLabel(status), tone: statusTone(status) }),
      ]),
      ui.text(safeNotice(item.title || "(untitled)", 500), { size: 12, color: "text-base", wrap: true, maxLines: 3 }),
    ]))
    if (confirm && confirm.key === activeKey) kids.push(renderConfirmCard(view, confirm, item))
    if (notice && notice.key === activeKey) {
      const colors = noticeTone(notice.tone)
      kids.push(ui.box({
        key: "review-notice",
        role: notice.tone === "error" ? "alert" : "status",
        pad: 8,
        radius: 8,
        fill: colors.fill,
        border: colors.border,
        borderWidth: 1,
      }, [
        ui.text(notice.text, { size: 12, color: colors.color, wrap: true, maxLines: 4 }),
      ]))
    }
    kids.push(renderDetails(view, item))
    kids.push(renderActions(view, item))
    kids.push(ui.divider({ key: "divider" }))
    kids.push(renderDiffSection(view, item))
    kids.push(ui.divider({ key: "divider-2" }))
    kids.push(ui.row({ key: "review-footer", gap: 8, wrap: true, align: "center" }, [
      ui.button({
        key: "refresh-all",
        text: "Refresh",
        variant: "ghost",
        size: "small",
        onPress: view.Handler(async () => { await refreshSelected() }),
      }),
      openWebButton(view, selected),
    ]))
    return ui.col({
      key: "review-root",
      gap: 10,
      pad: 12,
      scrollY: true,
      fill: "bg-base",
      role: "region",
      label: "Bullpen review",
    }, kids)
  }

  function renderPanel(view: View) {
    const kids: any[] = [
      ui.row({ key: "review-title-row", gap: 8, wrap: true, align: "center" }, [
        ui.text("Bullpen review", { size: 15, weight: "bold", color: "text-strong", role: "heading" }),
        ui.box({ grow: 1 }),
        openWebButton(view),
      ]),
    ]
    if (!selected) {
      kids.push(ui.text("Select a Bullpen task to review.", { size: 12, color: "text-weak", wrap: true }))
      return ui.col({ key: "review-root", gap: 10, pad: 12, scrollY: true, fill: "bg-base", role: "region", label: "Bullpen review" }, kids)
    }
    const item = selectedItem()
    if (!item) {
      kids.push(ui.text("This task is no longer in the fleet.", { size: 12, color: "text-weak", wrap: true }))
      kids.push(ui.row({ gap: 8, wrap: true }, [
        ui.button({
          key: "retry-missing",
          text: "Refresh",
          variant: "ghost",
          size: "small",
          onPress: view.Handler(async () => {
            askBridgeRefresh()
            syncSelection()
          }),
        }),
        openWebButton(view, selected),
      ]))
      return ui.col({ key: "review-root", gap: 10, pad: 12, scrollY: true, fill: "bg-base", role: "region", label: "Bullpen review" }, kids)
    }
    if (item.kind !== "task") {
      kids.push(ui.text("Review is for tasks. Select a task to see its diff, risk and actions.", {
        size: 12,
        color: "text-weak",
        wrap: true,
      }))
      kids.push(ui.text(safeNotice(item.title || item.id, 300), { size: 12, color: "text-base", wrap: true, maxLines: 2 }))
      kids.push(openWebButton(view, selected))
      return ui.col({ key: "review-root", gap: 10, pad: 12, scrollY: true, fill: "bg-base", role: "region", label: "Bullpen review" }, kids)
    }
    return renderTask(view, item)
  }

  ctx.AddPanel({
    id: "review",
    title: "Review",
    description: "Review the selected Bullpen task: diff, risk and actions",
    width: 420,
    render(view: View) {
      return view.Memo("bullpen-review", changed.Version(), () => renderPanel(view))
    },
  })

  bridge.onSelection(onSelection)
  bridge.onFleet(onFleet)
  try {
    const disposing = (ctx as any).Disposing
    if (disposing && typeof disposing.Connect === "function") {
      disposing.Connect(() => {
        clearDiff()
        detailToken++
        confirmToken++
      })
    }
  } catch {}
  syncSelection()
}
