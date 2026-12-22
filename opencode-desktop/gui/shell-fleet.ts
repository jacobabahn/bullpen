import type { Confirmation, Item, Target } from "./shared"

export type RepoInfo = {
  name: string
  root: string
  dir: string
  running?: { now: number; max: number; queued: number }
  broken: string[]
}

export type SectionData = {
  key: string
  repo: string
  root: string
  coordinator?: Item
  tasks: Item[]
  done: Item[]
  quiet: boolean
  needsCount: number
}

export type FleetCounts = {
  needs: number
  active: number
  done: number
  ready: number
  stopped: number
  running: number
  blocked: number
  repos: number
}

export type FleetModel = {
  items: Item[]
  sections: SectionData[]
  repos: RepoInfo[]
  counts: FleetCounts
}

export type NotificationData = {
  id: string
  title: string
  body: string
  item: Item
}

const TASK_LABELS: Record<string, string> = {
  needs: "Needs you",
  stopped: "Stopped",
  triage: "Coordinator on it",
  ready: "Ready to accept",
  finished: "Finished",
  review: "In review",
  working: "Working",
  todo: "Queued",
  done: "Done",
  dropped: "Dropped",
}

const WAIT_PROP = "__bullpenWaitMs"

/** Parse a task/coordinator timestamp into comparable milliseconds; undefined when absent. */
function parseWaitMs(value: unknown): number | undefined {
  if (typeof value === "number") {
    if (!Number.isFinite(value) || value <= 0) return undefined
    return value < 1e12 ? value * 1000 : value
  }
  if (typeof value === "string") {
    const text = value.trim()
    if (!text) return undefined
    if (/^\d+(?:\.\d+)?$/.test(text)) return parseWaitMs(Number(text))
    const parsed = Date.parse(text)
    return Number.isFinite(parsed) && parsed > 0 ? parsed : undefined
  }
  return undefined
}

function setWait(item: Item, waitMs: number | undefined): void {
  if (waitMs === undefined) return
  Object.defineProperty(item, WAIT_PROP, {
    value: waitMs,
    enumerable: false,
    configurable: true,
    writable: false,
  })
}

/** The waiting timestamp (ms since the epoch) retained for an item, if it had one. */
export function waitOf(item: Item): number | undefined {
  const value = (item as unknown as Record<string, unknown>)[WAIT_PROP]
  return typeof value === "number" && Number.isFinite(value) ? value : undefined
}

function waitValue(item: Item): number {
  return waitOf(item) ?? Infinity
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function nonEmptyString(value: unknown): string | undefined {
  return typeof value === "string" && value.trim().length > 0 ? value : undefined
}

function validGroup(value: unknown): "needs" | "active" | "done" | undefined {
  return value === "needs" || value === "active" || value === "done" ? value : undefined
}

function finiteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value)
}

function taskGroupFromStatus(status: string): "needs" | "active" | "done" {
  switch (status) {
    case "needs":
    case "stopped":
    case "ready":
    case "finished":
      return "needs"
    case "done":
    case "dropped":
      return "done"
    default:
      return "active"
  }
}

function parseConfirm(raw: unknown): Item["confirm"] {
  if (!isRecord(raw)) return undefined
  const out: {
    accept?: Confirmation | null
    drop?: Confirmation | null
    force?: Confirmation | null
  } = {}
  for (const key of ["accept", "drop", "force"] as const) {
    if (!(key in raw)) continue
    const value = raw[key]
    if (value === null) {
      out[key] = null
    } else if (isRecord(value)) {
      out[key] = {
        ask: typeof value.ask === "string" ? value.ask : "",
        risky: value.risky === true,
      }
    }
  }
  return out
}

function coordinatorItem(repo: string, root: string, coord: Record<string, unknown>): Item {
  const id = coord.id == null ? "" : String(coord.id)
  const word = nonEmptyString(coord.word) || ""
  const state = nonEmptyString(coord.state) || ""
  const status = word || state || "unknown"
  const group =
    validGroup(coord.group) || (word === "blocked" || (!word && status === "blocked") ? "needs" : "active")
  const item: Item = {
    kind: "coordinator",
    repo,
    id,
    who: "worker",
    root,
    title: nonEmptyString(coord.text) || "Coordinator",
    group,
    status,
  }
  if (word === "blocked") item.atPrompt = true
  setWait(item, parseWaitMs(coord.at))
  return item
}

function taskItem(
  repo: string,
  root: string,
  entry: Record<string, unknown>,
  task: Record<string, unknown>,
): Item {
  const id = task.id == null ? "" : String(task.id)
  const status = typeof task.status === "string" ? task.status : ""
  const group = validGroup(entry.group) || taskGroupFromStatus(status)
  const item: Item = {
    kind: "task",
    repo,
    id,
    who: "worker",
    root,
    title: nonEmptyString(task.title) || id,
    group,
    status,
  }
  const worktree = nonEmptyString(task.worktree)
  if (worktree !== undefined) item.worktree = worktree
  const coordinator = nonEmptyString(task.coordinator)
  if (coordinator !== undefined) item.coordinator = coordinator
  if (status === "needs") {
    // `ask` outlives the stop it was asked at, so a task can have both.
    if (task.ask) {
      item.ask = true
      item.why = typeof task.why === "string" ? task.why : ""
    }
    if (isRecord(task.stop) && task.stop.kind === "prompt") item.atPrompt = true
  }
  const confirmRaw = isRecord(entry.confirm)
    ? entry.confirm
    : isRecord(task.confirm)
      ? task.confirm
      : undefined
  if (confirmRaw !== undefined) {
    const confirm = parseConfirm(confirmRaw)
    if (confirm !== undefined) item.confirm = confirm
  }
  setWait(item, parseWaitMs(task.since) ?? parseWaitMs(task.updated))
  return item
}

function taskOrder(status: string): number {
  switch (status) {
    case "needs":
      return 0
    case "stopped":
      return 1
    case "ready":
    case "finished":
      return 2
    case "review":
      return 3
    case "working":
      return 4
    case "triage":
      return 5
    case "todo":
      return 6
    default:
      return 7
  }
}

function finishSection(section: SectionData): void {
  section.tasks = section.tasks
    .map((item, index) => ({ item, index }))
    .sort((a, b) => {
      const rank = taskOrder(a.item.status) - taskOrder(b.item.status)
      if (rank !== 0) return rank
      if (a.item.group === "needs" || b.item.group === "needs") {
        const wait = waitValue(a.item) - waitValue(b.item)
        if (wait !== 0 && !Number.isNaN(wait)) return wait
      }
      return a.index - b.index
    })
    .map((entry) => entry.item)
  section.quiet =
    !!section.coordinator &&
    section.coordinator.status === "gone" &&
    !section.tasks.some((item) => item.group === "needs")
  let needs = section.coordinator && section.coordinator.group === "needs" ? 1 : 0
  for (const task of section.tasks) {
    if (task.group === "needs") needs += 1
  }
  section.needsCount = needs
}

/** A stable key for a repository's section for one coordinator (or its own section). */
export function sectionKey(repo: string, coordinatorId?: string): string {
  return `${String(repo)}/${coordinatorId ? String(coordinatorId) : ""}`
}

/** Build the client fleet model from the server's /api/fleet payload. */
export function parseFleet(payload: unknown): FleetModel {
  if (!isRecord(payload)) throw new Error("Invalid fleet response")
  if (typeof payload.error === "string" && payload.error.length > 0) {
    throw new Error(String(payload.error))
  }
  if (!Array.isArray(payload.repos)) throw new Error("Invalid fleet response")

  const repos: RepoInfo[] = []
  const items: Item[] = []
  const sections: SectionData[] = []
  const seen = new Set<string>()

  for (const rawRepo of payload.repos) {
    if (!isRecord(rawRepo)) continue
    const name = String(rawRepo.name || "")
    const root = String(rawRepo.root || rawRepo.dir || "")
    const dir = String(rawRepo.dir || "")
    const info: RepoInfo = { name, root, dir, broken: [] }
    if (isRecord(rawRepo.running)) {
      const running = rawRepo.running
      if (finiteNumber(running.now) && finiteNumber(running.max) && finiteNumber(running.queued)) {
        info.running = { now: running.now, max: running.max, queued: running.queued }
      }
    }
    if (Array.isArray(rawRepo.broken)) {
      info.broken = rawRepo.broken.filter((entry): entry is string => typeof entry === "string")
    }
    repos.push(info)

    const coordItems: Item[] = []
    const taskItems: Item[] = []
    if (Array.isArray(rawRepo.coordinators)) {
      for (const rawCoord of rawRepo.coordinators) {
        if (!isRecord(rawCoord)) continue
        const item = coordinatorItem(name, root, rawCoord)
        const identity = `${item.kind}:${item.repo}:${item.id}:${item.who}`
        if (seen.has(identity)) continue
        seen.add(identity)
        coordItems.push(item)
        items.push(item)
      }
    }
    if (Array.isArray(rawRepo.tasks)) {
      for (const rawEntry of rawRepo.tasks) {
        if (!isRecord(rawEntry) || !isRecord(rawEntry.task)) continue
        const item = taskItem(name, root, rawEntry, rawEntry.task)
        const identity = `${item.kind}:${item.repo}:${item.id}:${item.who}`
        if (seen.has(identity)) continue
        seen.add(identity)
        taskItems.push(item)
        items.push(item)
      }
    }

    const sectionStart = sections.length
    const byCoordinator = new Map<string, SectionData>()
    for (const coordinator of coordItems) {
      const section: SectionData = {
        key: sectionKey(name, coordinator.id),
        repo: name,
        root,
        coordinator,
        tasks: [],
        done: [],
        quiet: false,
        needsCount: 0,
      }
      sections.push(section)
      byCoordinator.set(coordinator.id, section)
    }
    let first: SectionData | undefined = sections[sectionStart]
    for (const task of taskItems) {
      let section = task.coordinator !== undefined ? byCoordinator.get(task.coordinator) : undefined
      if (!section) section = first
      if (!section) {
        section = {
          key: sectionKey(name, ""),
          repo: name,
          root,
          tasks: [],
          done: [],
          quiet: false,
          needsCount: 0,
        }
        sections.push(section)
        first = section
      }
      if (task.group === "done") section.done.push(task)
      else section.tasks.push(task)
    }
    if (sections.length === sectionStart) {
      sections.push({
        key: sectionKey(name, ""),
        repo: name,
        root,
        tasks: [],
        done: [],
        quiet: false,
        needsCount: 0,
      })
    }
    for (let i = sectionStart; i < sections.length; i += 1) {
      finishSection(sections[i])
    }
  }

  const counts: FleetCounts = {
    needs: 0,
    active: 0,
    done: 0,
    ready: 0,
    stopped: 0,
    running: 0,
    blocked: 0,
    repos: repos.length,
  }
  for (const item of items) {
    if (item.group === "needs") counts.needs += 1
    else if (item.group === "active") counts.active += 1
    else if (item.group === "done") counts.done += 1
    if (item.kind === "task") {
      if (item.status === "ready" || item.status === "finished") counts.ready += 1
      if (item.status === "stopped") counts.stopped += 1
      if (item.status === "working" || item.status === "review") counts.running += 1
    } else if (item.kind === "coordinator" && item.status === "blocked") {
      counts.blocked += 1
    }
  }

  return { items, sections, repos, counts }
}

function needsRank(item: Item): number {
  if (item.kind === "coordinator") return item.status === "blocked" ? 3 : 4
  switch (item.status) {
    case "needs":
    case "stopped":
      return 0
    case "ready":
      return 1
    case "finished":
      return 2
    default:
      return 4
  }
}

/** The next item needing the person, in inbox order, wrapping past the current target. */
export function nextNeeding(items: readonly Item[], current?: Target): Item | undefined {
  const needs = items
    .map((item, index) => ({ item, index }))
    .filter((entry) => entry.item.group === "needs")
    .sort((a, b) => {
      const rank = needsRank(a.item) - needsRank(b.item)
      if (rank !== 0) return rank
      const wait = waitValue(a.item) - waitValue(b.item)
      if (wait !== 0 && !Number.isNaN(wait)) return wait
      return a.index - b.index
    })
    .map((entry) => entry.item)
  if (needs.length === 0) return undefined
  if (current) {
    // A task's worker and reviewer are the same row in the needs list: advance past it.
    const at = needs.findIndex((item) => item.repo === current.repo && item.id === current.id)
    if (at >= 0) return needs[(at + 1) % needs.length]
  }
  return needs[0]
}

/** Stable deduplication key for a notification about an item needing the person. */
export function notificationKey(item: Item): string {
  return `bullpen:${item.repo}:${item.id}:${item.who}:${item.status}`
}

function notificationBody(item: Item): string {
  if (item.kind === "coordinator") {
    const base = item.status === "blocked" ? "Coordinator blocked at a prompt" : "Coordinator needs you"
    const text = item.title && item.title !== "Coordinator" ? item.title : ""
    return text ? `${base} · ${text}` : base
  }
  const label = TASK_LABELS[item.status] || item.status || "Needs you"
  return item.title ? `${label} · ${item.title}` : label
}

/** New needs notifications since previousKeys, and the keys to remember for next time. */
export function collectNotifications(
  previousKeys: ReadonlySet<string>,
  items: readonly Item[],
): { keys: Set<string>; notifications: NotificationData[] } {
  const keys = new Set<string>()
  const notifications: NotificationData[] = []
  for (const item of items) {
    if (item.group !== "needs") continue
    const id = notificationKey(item)
    keys.add(id)
    if (previousKeys.has(id)) continue
    notifications.push({
      id,
      title: `Bullpen: ${item.repo} ${item.id}`,
      body: notificationBody(item),
      item,
    })
  }
  return { keys, notifications }
}
