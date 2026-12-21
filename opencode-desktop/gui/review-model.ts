import ui from "@opencode/ui"
import type { Confirmation, Item, Target } from "./shared"

export type Action = "accept" | "drop" | "start" | "resume"
export type NoticeTone = "success" | "warning" | "error"

export type DiffHunk = { at: string; lines: string[] }
export type DiffFile = {
  path: string
  added: number
  removed: number
  uncommitted: boolean
  untracked: boolean
  binary: boolean
  hunks: DiffHunk[]
}
export type DiffPayload = { files: DiffFile[]; note: string; cut: boolean }

export type ConfirmSet = { accept: Confirmation | null; drop: Confirmation | null }
export type RiskInfo = { level: string; why: string }
export type ReviewInfo = { verdict: string; kind: string; round: string; conflict: boolean }
export type FreshTask = {
  repo: string
  id: string
  title: string
  status: string
  group: string
  root: string
  worktree: string
  confirm: ConfirmSet
  risk: RiskInfo | null
  review: ReviewInfo | null
  diffstat: string
  pr: string
  local: boolean
  branch: string
  base: string
  why: string
}
export type TaskDetails = {
  status: string
  group: string
  title: string
  root: string
  worktree: string
  risk: RiskInfo | null
  review: ReviewInfo | null
  diffstat: string
  pr: string
  local: boolean
  branch: string
  base: string
  why: string
  confirmSig: string
}

export type DetailState = {
  token: number
  key: string
  sig: string
  itemSig: string
  status: "loading" | "ready" | "error"
  data?: TaskDetails
  error?: string
}

export type DiffState = {
  token: number
  key: string
  sig: string
  itemSig: string
  status: "loading" | "ready" | "error"
  data?: DiffPayload
  native?: any | null
  fallbackFiles?: DiffFile[]
  error?: string
}

export type ConfirmState = {
  token: number
  key: string
  sig: string
  target: Target
  action: "accept" | "drop"
  verb: string
  loading: boolean
  changed?: boolean
  error?: string
  ask?: string
  risky?: boolean
  status?: string
}

export type ActionRun = {
  id: number
  key: string
  target: Target
  action: Action
  verb: string
  statusBefore: string
  phase: "verifying" | "posting" | "reconciling"
}

export type Notice = { key: string; tone: NoticeTone; text: string }

export const MAX_RENDER_FILES = 80
export const MAX_RENDER_LINES = 1400
export const MAX_RENDER_HUNKS = 400
export const MAX_DIFF_FILES = 500
export const MAX_DIFF_HUNKS = 4000
export const MAX_DIFF_LINES = 12000
export const MAX_TEXT = 4000
export const UNSAFE_TEXT = /[\u0000-\u001f\u007f-\u009f\u2028\u2029\u202a-\u202e\u2066-\u2069]+/g
export const URL_TEXT = /\b(?:https?|file):\/\/[^\s]+/gi

export function isObj(value: unknown): value is Record<string, any> {
  return !!value && typeof value === "object" && !Array.isArray(value)
}

export function text(value: unknown): string {
  return typeof value === "string" ? value : ""
}

export function clip(value: string, max: number): string {
  return value.length > max ? value.slice(0, max - 1) + "…" : value
}

export function safeNotice(value: string, max: number): string {
  const clean = value.replace(UNSAFE_TEXT, " ").replace(/\s+/g, " ").trim().replace(URL_TEXT, "Bullpen web")
  return clip(clean, max)
}

export function actionError(action: Action, raw: string): string {
  let message = safeNotice(raw, 300)
  if (action === "drop" && /(?:--|\b)force\b/i.test(message)) {
    if (/uncommitted changes/i.test(message)) {
      return "The task has uncommitted changes in its worktree; dropping was refused. Commit or remove them before dropping."
    }
    message = message.replace(/[^.]*force[^.]*\.?/gi, "").replace(/\s+/g, " ").trim()
    if (!message) return "The action was refused."
  }
  return message
}

export function errorMessage(error: unknown, fallback: string): string {
  if (error instanceof Error && error.message) return safeNotice(error.message, 400)
  if (typeof error === "string" && error) return safeNotice(error, 400)
  if (isObj(error)) {
    const msg = text(error.error) || text(error.message)
    if (msg) return safeNotice(msg, 400)
  }
  return fallback
}

export function getService(ctx: WindowContext, name: string): any {
  try {
    const services = ctx.services as any
    if (services && services[name]) return services[name]
  } catch {}
  try {
    const getter = (ctx as any).GetService
    if (typeof getter === "function") return getter(name)
  } catch {}
  return undefined
}

export function keyOf(target: { repo: string; id: string }): string {
  return target.repo + "\u0000" + target.id
}

export function itemSig(item: Item): string {
  return [item.repo, item.id, item.who, item.kind, item.root, item.worktree || ""].join("\u0000")
}

export function itemDetailSig(item: Item): string {
  let confirm = ""
  try {
    confirm = item.confirm ? JSON.stringify(item.confirm) : ""
  } catch {}
  return [
    item.title || "",
    item.status,
    item.group,
    item.root,
    item.worktree || "",
    item.coordinator || "",
    confirm,
  ].join("\u0000")
}

export function itemDiffSig(item: Item): string {
  return [item.status, item.group, item.root, item.worktree || ""].join("\u0000")
}

export function targetCopy(target: Target): Target {
  return { repo: target.repo, id: target.id, who: target.who }
}

export function parseConfirm(raw: unknown): ConfirmSet {
  const root = isObj(raw) ? raw : {}
  const one = (value: unknown): Confirmation | null => {
    if (!isObj(value)) return null
    const ask = safeNotice(text(value.ask), 1000)
    if (!ask) return null
    return { ask, risky: value.risky === true }
  }
  return { accept: one(root.accept), drop: one(root.drop) }
}

export function parseRisk(raw: unknown): RiskInfo | null {
  if (!isObj(raw)) return null
  const level = safeNotice(text(raw.level), 40)
  if (!level) return null
  return { level, why: safeNotice(text(raw.why), 500) }
}

export function parseReview(raw: unknown): ReviewInfo | null {
  if (!isObj(raw)) return null
  return {
    verdict: safeNotice(text(raw.verdict), 80),
    kind: safeNotice(text(raw.kind), 80),
    round: raw.round == null ? "" : safeNotice(String(raw.round), 20),
    conflict: Array.isArray(raw.conflict) ? raw.conflict.length > 0 : raw.conflict === true,
  }
}

export function fleetRepos(raw: unknown): any[] {
  if (!isObj(raw)) throw new Error("Unexpected fleet response.")
  const err = text(raw.error).trim()
  if (err) throw new Error(clip(err, 400))
  if (raw.ok === false) throw new Error(text(raw.error).trim() || "Fleet unavailable.")
  if (!Array.isArray(raw.repos)) throw new Error("Unexpected fleet response.")
  return raw.repos
}

export function findFreshTask(raw: unknown, target: { repo: string; id: string }): FreshTask | undefined {
  const repos = fleetRepos(raw)
  for (const repo of repos) {
    if (!isObj(repo) || repo.name !== target.repo) continue
    const entries = Array.isArray(repo.tasks) ? repo.tasks : []
    for (const entry of entries) {
      if (!isObj(entry) || !isObj(entry.task)) continue
      const task = entry.task
      if (task.id !== target.id) continue
      const rawConfirm = entry.confirm !== undefined ? entry.confirm : task.confirm
      const confirm = parseConfirm(rawConfirm)
      return {
        repo: target.repo,
        id: target.id,
        title: safeNotice(text(task.title), 500),
        status: text(task.status),
        group: text(entry.group),
        root: clip(text(repo.root) || text(repo.dir) || text(task.root), 1000),
        worktree: clip(text(task.worktree), 1000),
        confirm,
        risk: parseRisk(task.risk),
        review: parseReview(task.review),
        diffstat: safeNotice(text(task.diffstat), 200),
        pr: clip(text(task.pr), 500),
        local: task.local === true,
        branch: safeNotice(text(task.branch), 300),
        base: safeNotice(text(task.base), 300),
        why: safeNotice(text(task.why), 500),
      }
    }
  }
  return undefined
}

export function detailsFrom(fresh: FreshTask): TaskDetails {
  return {
    status: fresh.status,
    group: fresh.group,
    title: fresh.title,
    root: fresh.root,
    worktree: fresh.worktree,
    risk: fresh.risk,
    review: fresh.review,
    diffstat: fresh.diffstat,
    pr: fresh.pr,
    local: fresh.local,
    branch: fresh.branch,
    base: fresh.base,
    why: fresh.why,
    confirmSig: JSON.stringify(fresh.confirm),
  }
}

export function normalizeDiff(raw: unknown): DiffPayload {
  if (!isObj(raw)) throw new Error("Unexpected diff response.")
  const err = text(raw.error).trim()
  if (err) throw new Error(safeNotice(err, 400))
  if (raw.ok === false) throw new Error(safeNotice(text(raw.error).trim() || "Diff failed.", 400))
  if (!Array.isArray(raw.files)) throw new Error("No diff was returned.")
  let cut = raw.cut === true
  let totalHunks = 0
  let totalLines = 0
  let full = false
  const files: DiffFile[] = []
  for (const entry of raw.files) {
    if (files.length >= MAX_DIFF_FILES) {
      cut = true
      break
    }
    if (!isObj(entry) || typeof entry.path !== "string" || !entry.path) throw new Error("Unexpected diff response.")
    const hunks: DiffHunk[] = []
    if (Array.isArray(entry.hunks)) {
      for (const rawHunk of entry.hunks) {
        if (totalHunks >= MAX_DIFF_HUNKS) {
          cut = true
          full = true
          break
        }
        if (!isObj(rawHunk)) continue
        const at = typeof rawHunk.at === "string" ? rawHunk.at : ""
        if (!at) continue
        const allLines = Array.isArray(rawHunk.lines)
          ? rawHunk.lines.filter((line: unknown): line is string => typeof line === "string")
          : []
        const room = Math.max(0, MAX_DIFF_LINES - totalLines)
        const kept = allLines.slice(0, room)
        if (kept.length < allLines.length) cut = true
        if (!kept.length && room <= 0) {
          cut = true
          full = true
          break
        }
        totalHunks++
        totalLines += kept.length
        hunks.push({ at: clip(at, 500), lines: kept.map((line: string) => clip(line, MAX_TEXT)) })
      }
    }
    files.push({
      path: clip(entry.path, 1000),
      added: typeof entry.added === "number" && entry.added >= 0 ? Math.floor(entry.added) : 0,
      removed: typeof entry.removed === "number" && entry.removed >= 0 ? Math.floor(entry.removed) : 0,
      uncommitted: entry.uncommitted === true,
      untracked: entry.untracked === true,
      binary: entry.binary === true,
      hunks,
    })
    if (full) break
  }
  return { files, note: safeNotice(text(raw.note), 1000), cut }
}

export function patchable(file: DiffFile): boolean {
  if (file.binary || file.untracked || !file.hunks.length) return false
  if (!file.path || file.path.startsWith("/") || /[\s"\\]/.test(file.path)) return false
  for (const hunk of file.hunks) {
    if (!/^@@/.test(hunk.at) || /[\r\n]/.test(hunk.at)) return false
    for (const line of hunk.lines) {
      if (/[\r\n]/.test(line)) return false
    }
  }
  return true
}

export function buildNativeDiffPatch(file: DiffFile): string {
  let out = `diff --git a/${file.path} b/${file.path}\n--- a/${file.path}\n+++ b/${file.path}\n`
  for (const hunk of file.hunks) out += `${hunk.at}\n${hunk.lines.join("\n")}\n`
  return out
}

export function buildNativeDiff(ctx: WindowContext, diff: DiffPayload): { native: any | null; fallbackFiles: DiffFile[] } {
  if (typeof (ui as any).diffView !== "function") return { native: null, fallbackFiles: diff.files }
  const svc = getService(ctx, "Diff")
  if (!svc || typeof svc.FromPatch !== "function") return { native: null, fallbackFiles: diff.files }
  const chosen: DiffFile[] = []
  const fallback: DiffFile[] = []
  let patch = ""
  const maxPatch = 1_500_000
  for (const file of diff.files) {
    if (!patchable(file) || chosen.length >= MAX_RENDER_FILES) {
      fallback.push(file)
      continue
    }
    const addition = buildNativeDiffPatch(file)
    if (patch.length + addition.length > maxPatch) {
      fallback.push(file)
      continue
    }
    chosen.push(file)
    patch += addition
  }
  if (!chosen.length) return { native: null, fallbackFiles: fallback }
  let doc: any = null
  try {
    doc = svc.FromPatch(patch)
    if (!doc || typeof doc.Files !== "function") throw new Error("No diff document")
    const listed = doc.Files()
    if (!Array.isArray(listed) || listed.length !== chosen.length) throw new Error("Diff document did not match")
    const paths = new Set(listed.map((f: any) => (isObj(f) ? text(f.path) : "")))
    if (chosen.some((f) => !paths.has(f.path))) throw new Error("Diff document did not match")
    return { native: doc, fallbackFiles: fallback }
  } catch {
    if (doc && typeof doc.Close === "function") {
      try { doc.Close() } catch {}
    }
    return { native: null, fallbackFiles: diff.files }
  }
}

export function closeNative(doc: any) {
  if (!doc) return
  try {
    if (typeof doc.Close === "function") doc.Close()
  } catch {}
}

export function statusLabel(status: string): string {
  switch (status) {
    case "todo":
    case "queued":
      return "Queued"
    case "working":
      return "Working"
    case "review":
      return "In review"
    case "ready":
      return "Ready"
    case "finished":
      return "Finished"
    case "stopped":
      return "Stopped"
    case "needs":
      return "Needs you"
    case "triage":
      return "Triage"
    case "done":
      return "Done"
    case "dropped":
      return "Dropped"
    default:
      return safeNotice(status, 40) || "Unknown"
  }
}

export function statusTone(status: string): "success" | "warning" | "danger" | "accent" {
  switch (status) {
    case "ready":
    case "finished":
    case "done":
      return "success"
    case "stopped":
    case "dropped":
      return "danger"
    case "working":
    case "review":
    case "needs":
    case "triage":
      return "accent"
    default:
      return "warning"
  }
}

export function riskTone(level: string): "success" | "warning" | "danger" | "accent" {
  switch (level.toLowerCase()) {
    case "low":
      return "success"
    case "high":
      return "danger"
    case "medium":
      return "warning"
    default:
      return "accent"
  }
}

export function availableActions(status: string): Action[] {
  switch (status) {
    case "ready":
    case "finished":
      return ["accept", "drop"]
    case "todo":
    case "queued":
      return ["start", "drop"]
    case "stopped":
      return ["resume", "drop"]
    default:
      return []
  }
}

export function actionWord(action: Action, status: string): string {
  if (action === "accept") return status === "finished" ? "Close" : "Accept"
  if (action === "drop") return "Drop"
  if (action === "start") return "Start"
  return "Resume"
}

export function doingLabel(action: Action, status: string): string {
  if (action === "accept") return status === "finished" ? "Closing…" : "Accepting…"
  if (action === "drop") return "Dropping…"
  if (action === "start") return "Starting…"
  return "Resuming…"
}

export function pastWord(run: ActionRun): string {
  if (run.action === "accept") return run.statusBefore === "finished" ? "Closed" : "Accepted"
  if (run.action === "drop") return "Dropped"
  if (run.action === "start") return "Started"
  return "Resumed"
}

export function confirmFor(fresh: FreshTask, action: "accept" | "drop"): Confirmation | null {
  if (action === "accept") {
    if (fresh.status !== "ready" && fresh.status !== "finished") return null
    return fresh.confirm.accept
  }
  if (!["ready", "finished", "stopped", "todo", "queued"].includes(fresh.status)) return null
  return fresh.confirm.drop
}

export function observedSuccess(action: Action, fresh: FreshTask): boolean {
  const status = fresh.status
  if (action === "start" || action === "resume") {
    return ["working", "review", "ready", "finished", "needs", "triage"].includes(status)
  }
  if (action === "accept") return status === "done"
  return status === "dropped"
}

export function mismatchMessage(run: ActionRun, status: string): string | null {
  const id = run.target.id
  if (run.action === "start" && (status === "stopped" || status === "done" || status === "dropped")) {
    return `Starting ${id} did not start it: its status is ${safeNotice(status, 30)}. Check it in Bullpen web.`
  }
  if (run.action === "resume" && (status === "done" || status === "dropped")) {
    return `Resuming ${id} was not confirmed: its status is ${safeNotice(status, 30)}. Check it in Bullpen web.`
  }
  if (run.action === "accept" && status === "dropped") {
    return `Accepting ${id} was not confirmed: it was dropped instead. Check it in Bullpen web.`
  }
  if (run.action === "drop" && status === "done") {
    return `Dropping ${id} was not confirmed: it was accepted instead. Check it in Bullpen web.`
  }
  return null
}

export function pendingMessage(run: ActionRun, status: string | undefined): string {
  const id = run.target.id
  if (run.action === "start" && (status === "todo" || status === "queued")) {
    return `Starting ${id} is still queued — it has not started yet. Refresh or open it in Bullpen.`
  }
  if (run.action === "resume" && status === "stopped") {
    return `Resuming ${id} has not taken effect yet (still stopped). Refresh or open it in Bullpen.`
  }
  const word = run.action === "accept" ? "Accept" : run.action === "drop" ? "Drop" : run.action === "start" ? "Start" : "Resume"
  const seen = status ? ` (last seen: ${safeNotice(status, 30)})` : ""
  return `${word} for ${id} has not been confirmed yet${seen}. Refresh or open it in Bullpen.`
}

export function emptyReason(file: DiffFile): string {
  if (file.binary) return "A binary file."
  if (file.untracked) return "Not tracked yet."
  return "No lines changed."
}

export function fileTags(file: DiffFile): string {
  const base = file.untracked ? "untracked" : file.binary ? "binary" : `+${file.added} −${file.removed}`
  return file.uncommitted && !file.untracked ? base + " · not committed" : base
}

export function lineFill(prefix: string): Color | undefined {
  if (prefix === "+") return "status-success-bg"
  if (prefix === "-") return "status-danger-bg"
  return undefined
}

export function lineColor(prefix: string): Color {
  if (prefix === "+") return "status-success"
  if (prefix === "-") return "status-danger"
  if (prefix === "\\") return "text-weaker"
  return "text-base"
}

export function reviewLine(review: ReviewInfo | null): string {
  if (!review) return "No review recorded."
  const verdict = review.verdict === "approved" ? "approved" : review.verdict === "changes" ? "changes requested" : "no verdict yet"
  const bits: string[] = [verdict]
  if (review.kind) bits.push(review.kind + " review")
  if (review.round) bits.push("round " + review.round)
  if (review.conflict) bits.push("rebasing after conflicts")
  return "Review: " + bits.join(" · ")
}

export function noticeTone(tone: NoticeTone): { fill: Color; border: Color; color: Color } {
  if (tone === "success") return { fill: "status-success-bg", border: "status-success", color: "status-success" }
  if (tone === "warning") return { fill: "status-warning-bg", border: "status-warning", color: "status-warning" }
  return { fill: "status-danger-bg", border: "status-danger", color: "status-danger-strong" }
}

export function renderThemedFiles(files: DiffFile[]) {
  const out: any[] = []
  let shownFiles = 0
  let shownHunks = 0
  let shownLines = 0
  let truncated = false
  for (let i = 0; i < files.length; i++) {
    if (shownFiles >= MAX_RENDER_FILES) {
      truncated = true
      break
    }
    const file = files[i]
    shownFiles++
    const kids: any[] = [
      ui.row({ key: `file-head-${i}`, gap: 6, wrap: true, align: "center" }, [
        ui.text(file.path, { mono: true, size: 12, weight: "bold", color: "text-strong", wrap: true, selectable: true }),
        ui.text(fileTags(file), { mono: true, size: 11, color: "text-weak" }),
      ]),
    ]
    if (!file.hunks.length) {
      kids.push(ui.text(emptyReason(file), { size: 11, color: "text-weaker" }))
    } else {
      for (let hi = 0; hi < file.hunks.length; hi++) {
        if (shownHunks >= MAX_RENDER_HUNKS || shownLines >= MAX_RENDER_LINES) {
          truncated = true
          break
        }
        shownHunks++
        shownLines++
        const hunk = file.hunks[hi]
        kids.push(ui.box({ key: `hunk-head-${i}-${hi}`, pad: 4, fill: "bg-weak", radius: 4 }, [
          ui.text(hunk.at, { mono: true, size: 11, color: "text-weak", noWrap: true, selectable: true }),
        ]))
        const lineNodes: any[] = []
        for (let li = 0; li < hunk.lines.length; li++) {
          if (shownLines >= MAX_RENDER_LINES) {
            truncated = true
            break
          }
          shownLines++
          const raw = hunk.lines[li]
          const prefix = raw.charAt(0)
          lineNodes.push(ui.box({ key: `line-${hi}-${li}`, fill: lineFill(prefix), px: 4, py: 1 }, [
            ui.text(raw || " ", { mono: true, size: 11, color: lineColor(prefix), noWrap: true, selectable: true }),
          ]))
        }
        kids.push(ui.col({ key: `hunk-${i}-${hi}`, gap: 0, scrollX: true }, lineNodes))
      }
    }
    out.push(ui.col({
      key: `file-${i}`,
      gap: 4,
      pad: 8,
      fill: "surface-1",
      border: "border-weak",
      borderWidth: 1,
      radius: 8,
    }, kids))
  }
  if (truncated) {
    out.push(ui.text("Preview truncated for length. Open in Bullpen for the whole diff.", {
      key: "diff-truncated",
      size: 11,
      color: "status-warning",
      wrap: true,
    }))
  }
  return out
}
