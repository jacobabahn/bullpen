import ui from "@opencode/ui"
import type { Item, Target } from "./shared"

export type SidebarSection = {
  key: string
  repo: string
  root: string
  coordinator?: Item
  tasks: readonly Item[]
  done: readonly Item[]
  quiet: boolean
  needsCount: number
}

export type ViewCounts = {
  needs: number
  active: number
  done: number
  ready: number
  stopped: number
  running: number
  blocked: number
  repos: number
}

export type ShellViewState = {
  configured: boolean
  loading: boolean
  error: string
  items: readonly Item[]
  sections: readonly SidebarSection[]
  current?: Target
  openSections: Readonly<Record<string, boolean>>
  notifications: boolean
  counts: ViewCounts
}

export type ShellActions = {
  select(item: Item): void
  openWeb(target?: Target): void
  refresh(): void
  next(): void
  mission(): void
  openInbox(): void
  toggle(key: string, open: boolean): void
}

type SemanticColor =
  | "text-strong"
  | "text-base"
  | "text-weak"
  | "text-weaker"
  | "icon-base"
  | "icon-weak"
  | "bg-base"
  | "bg-weak"
  | "surface-1"
  | "surface-2"
  | "surface-hover"
  | "surface-press"
  | "surface-selected"
  | "border-weak"
  | "border-focus"
  | "status-success"
  | "status-warning"
  | "status-danger"
  | "status-info"
  | "status-warning-bg"
  | "status-danger-bg"

type BadgeVariant = "neutral" | "accent" | "subtle" | "warning" | "danger" | "success"

const ROW_LIMIT = 200
const MISSION_CARD_LIMIT = 50
const SECTION_LIMIT = 100

const TASK_STATUS: Record<string, string> = {
  needs: "Needs you",
  stopped: "Stopped",
  ready: "Ready to accept",
  finished: "Finished",
  review: "In review",
  working: "Working",
  triage: "Coordinator on it",
  todo: "Queued",
  done: "Done",
  dropped: "Dropped",
}

const COORD_STATUS: Record<string, string> = {
  working: "Working",
  idle: "Idle",
  blocked: "Blocked at a prompt",
  gone: "Gone",
  unknown: "Not known",
}

function capitalize(value: string): string {
  const text = (value || "").trim()
  if (!text) return "Unknown"
  return text[0].toUpperCase() + text.slice(1)
}

export function sameTarget(a: Target | undefined, b: Target | undefined): boolean {
  if (!a || !b) return false
  return a.repo === b.repo && a.id === b.id && a.who === b.who
}

export function statusLabel(item: Item): string {
  const status = item && typeof item.status === "string" ? item.status : ""
  if (item && item.kind === "coordinator") {
    if (Object.prototype.hasOwnProperty.call(COORD_STATUS, status)) return COORD_STATUS[status]
    return capitalize(status)
  }
  if (Object.prototype.hasOwnProperty.call(TASK_STATUS, status)) return TASK_STATUS[status]
  return capitalize(status)
}

export function needsCount(state: Pick<ShellViewState, "items">): number {
  const items = state && state.items ? state.items : []
  let count = 0
  for (const item of items) {
    if (item && item.group === "needs") count++
  }
  return count
}

function callAction(actions: ShellActions, name: keyof ShellActions, ...args: any[]): void {
  if (!actions) return
  const fn = (actions as any)[name]
  if (typeof fn === "function") fn.apply(actions, args)
}

function on(view: View, fn: (event?: any) => void): (event?: any) => void {
  if (view && typeof (view as any).Handler === "function") return (view as any).Handler(fn)
  return fn
}

function readCounts(state: ShellViewState): ViewCounts {
  const c: any = state && state.counts ? state.counts : {}
  return {
    needs: Number(c.needs) || 0,
    active: Number(c.active) || 0,
    done: Number(c.done) || 0,
    ready: Number(c.ready) || 0,
    stopped: Number(c.stopped) || 0,
    running: Number(c.running) || 0,
    blocked: Number(c.blocked) || 0,
    repos: Number(c.repos) || 0,
  }
}

function needsWords(count: number): string {
  return `${count} ${count === 1 ? "needs" : "need"} you`
}

type ItemTally = { amber: number; red: number; green: number }

function awaitingKind(item: Item): "amber" | "red" | "green" | "" {
  if (!item || item.group !== "needs") return ""
  if (item.kind === "coordinator" || item.status === "needs") return "amber"
  if (item.status === "stopped") return "red"
  return "green"
}

function tallyItems(items: readonly Item[]): ItemTally {
  const tally: ItemTally = { amber: 0, red: 0, green: 0 }
  for (const item of items) {
    const kind = awaitingKind(item)
    if (kind) tally[kind] += 1
  }
  return tally
}

function tallyWords(kind: "amber" | "red" | "green", count: number): string {
  if (kind === "amber") return needsWords(count)
  return `${count} ${kind === "red" ? "stopped" : "ready"}`
}

function sidebarSummary(counts: ViewCounts, tally: ItemTally): string {
  const parts: string[] = []
  if (tally.amber > 0) parts.push(tallyWords("amber", tally.amber))
  if (tally.red > 0) parts.push(tallyWords("red", tally.red))
  if (tally.green > 0) parts.push(tallyWords("green", tally.green))
  if (counts.running > 0) parts.push(`${counts.running} running`)
  if (counts.repos > 0) parts.push(`${counts.repos} ${counts.repos === 1 ? "repo" : "repos"}`)
  return parts.length ? parts.join(" · ") : "Nothing needs you"
}

function missionSummary(counts: ViewCounts, tally: ItemTally): string {
  const parts: string[] = []
  if (tally.amber > 0) parts.push(tallyWords("amber", tally.amber))
  if (tally.red > 0) parts.push(tallyWords("red", tally.red))
  if (tally.green > 0) parts.push(tallyWords("green", tally.green))
  if (counts.running > 0) parts.push(`${counts.running} running`)
  parts.push(`${counts.repos} ${counts.repos === 1 ? "repo" : "repos"}`)
  return parts.join(" · ")
}

function itemColor(item: Item): SemanticColor {
  if (item.kind === "coordinator") {
    if (item.status === "blocked") return "status-warning"
    if (item.status === "stopped" || item.status === "error" || item.status === "failed") return "status-danger"
    if (item.group === "needs") return "status-warning"
    return "text-weak"
  }
  switch (item.status) {
    case "needs":
      return "status-warning"
    case "stopped":
      return "status-danger"
    case "ready":
    case "finished":
      return "status-success"
    case "working":
    case "review":
    case "triage":
    case "todo":
      return "text-weak"
    case "done":
    case "dropped":
      return "text-weaker"
    default:
      return item.group === "needs" ? "status-warning" : "text-weak"
  }
}

function badgeVariant(item: Item): BadgeVariant {
  if (item.kind === "coordinator") {
    if (item.status === "blocked" || item.group === "needs") return "warning"
    if (item.status === "stopped" || item.status === "error" || item.status === "failed") return "danger"
    return "subtle"
  }
  switch (item.status) {
    case "needs":
      return "warning"
    case "stopped":
      return "danger"
    case "ready":
    case "finished":
      return "success"
    case "done":
    case "dropped":
      return "subtle"
    default:
      return item.group === "needs" ? "warning" : "subtle"
  }
}

type RowOptions = {
  fallbackRepo?: string
  fallbackRoot?: string
  showRepo?: boolean
  keyPrefix?: string
}

function renderItemRow(
  view: View,
  item: Item,
  state: ShellViewState,
  actions: ShellActions,
  options: RowOptions = {},
): UiNode {
  const repo = item.repo || options.fallbackRepo || ""
  const root = item.root || options.fallbackRoot || ""
  const title = item.title || item.id || "Untitled"
  const status = statusLabel(item)
  const color = itemColor(item)
  const selected = sameTarget(item, state ? state.current : undefined)
  const who = item.who || "worker"
  const key = `${options.keyPrefix || "row"}:${repo}/${item.id}/${who}/${item.kind}`

  const labelParts = [`${repo} ${item.id}: ${title}`, status]
  if (who === "reviewer") labelParts.push("reviewer")
  if (item.coordinator) labelParts.push(`coordinator ${item.coordinator}`)
  const label = labelParts.join(" · ")

  const helpLines = [`${repo}/${item.id}${who === "reviewer" ? "/reviewer" : ""}`, title, `Status: ${status}`]
  if (item.coordinator) helpLines.push(`Coordinator: ${item.coordinator}`)
  if (item.worktree) helpLines.push(`Worktree: ${item.worktree}`)
  if (root) helpLines.push(`Root: ${root}`)
  if (item.kind) helpLines.push(`Kind: ${item.kind}`)
  const help = helpLines.join("\n")

  const line: UiNode[] = []
  if (options.showRepo && repo) {
    line.push(ui.text(repo, { key: "repo", size: 11, weight: "medium", color: "text-weak", noWrap: true, truncate: true }))
  }
  line.push(ui.text(item.id, { key: "id", size: 11, weight: "medium", color: "text-weak", mono: true, noWrap: true }))
  line.push(ui.text(title, { key: "title", size: 13, weight: "medium", color, noWrap: true, truncate: true }))

  const meta: UiNode[] = [
    ui.badge({ key: "status", text: status, variant: badgeVariant(item) }),
  ]
  if (item.coordinator) {
    meta.push(ui.text(`coord ${item.coordinator}`, { key: "coord", size: 11, color: "text-weak", noWrap: true, truncate: true }))
  }

  const children: UiNode[] = [
    ui.row({ key: "line", gap: 6, align: "center" }, line),
    ui.row({ key: "meta", gap: 6, align: "center" }, meta),
  ]

  return ui.frame({
    key,
    role: "button",
    focusable: true,
    selected,
    label,
    help,
    onPress: on(view, () => callAction(actions, "select", item)),
    direction: "col",
    gap: 2,
    px: 8,
    py: 6,
    radius: 6,
    fill: selected ? "surface-selected" : "surface-1",
    hover: "surface-hover",
    press: "surface-press",
    border: selected ? "border-focus" : "border-weak",
    borderWidth: 1,
    color,
  }, children)
}

function sectionNeeds(section: SidebarSection): number {
  const provided = Number(section.needsCount) || 0
  let computed = section.coordinator && section.coordinator.group === "needs" ? 1 : 0
  const tasks = section.tasks || []
  for (const task of tasks) {
    if (task && task.group === "needs") computed++
  }
  return Math.max(provided, computed)
}

function sectionTitle(section: SidebarSection): string {
  const coord = section.coordinator
  const repo = section.repo || (coord ? coord.repo : "") || "Repository"
  if (!coord) return repo
  const coordName = coord.title && coord.title !== coord.id ? `${coord.title} (${coord.id})` : (coord.title || coord.id)
  return `${repo} · ${coordName}`
}

function sectionBadge(section: SidebarSection): string {
  const parts: string[] = []
  parts.push(section.coordinator ? statusLabel(section.coordinator) : "No coordinator")
  if (section.quiet) parts.push("Quiet")
  const needs = sectionNeeds(section)
  if (needs > 0) parts.push(needsWords(needs))
  return parts.join(" · ")
}

function sectionOpen(state: ShellViewState, section: SidebarSection): boolean {
  const map = state && state.openSections ? state.openSections : undefined
  return !map || map[section.key] !== false
}

function renderSidebarSection(
  view: View,
  section: SidebarSection,
  state: ShellViewState,
  actions: ShellActions,
): UiNode {
  const open = sectionOpen(state, section)
  const tasks = section.tasks || []
  const done = section.done || []
  const body: UiNode[] = []

  if (section.quiet) {
    body.push(ui.text("Quiet", { key: "quiet", size: 11, color: "text-weaker" }))
  }
  if (tasks.length === 0 && done.length === 0 && !section.quiet) {
    body.push(ui.text("No tasks", { key: "no-tasks", size: 12, color: "text-weaker" }))
  }

  const shownTasks = tasks.slice(0, ROW_LIMIT)
  for (let i = 0; i < shownTasks.length; i++) {
    body.push(renderItemRow(view, shownTasks[i], state, actions, {
      fallbackRepo: section.repo,
      fallbackRoot: section.root,
      keyPrefix: "row",
    }))
  }
  if (tasks.length > shownTasks.length) {
    body.push(ui.text(`and ${tasks.length - shownTasks.length} more`, {
      key: "tasks-more",
      size: 11,
      color: "text-weaker",
    }))
  }

  if (done.length > 0) {
    body.push(ui.divider({ key: "done-divider", color: "border-weak" }))
    body.push(ui.text(`Done (${done.length})`, {
      key: "done-title",
      role: "heading",
      size: 11,
      weight: "semibold",
      color: "text-weak",
    }))
    const remaining = Math.max(0, ROW_LIMIT - shownTasks.length)
    const shownDone = done.slice(0, remaining)
    for (let i = 0; i < shownDone.length; i++) {
      body.push(renderItemRow(view, shownDone[i], state, actions, {
        fallbackRepo: section.repo,
        fallbackRoot: section.root,
        keyPrefix: "done-row",
      }))
    }
    if (done.length > shownDone.length) {
      body.push(ui.text(`and ${done.length - shownDone.length} more`, {
        key: "done-more",
        size: 11,
        color: "text-weaker",
      }))
    }
  }

  return ui.collapsible({
    key: `section:${section.key}`,
    title: sectionTitle(section),
    open,
    badge: sectionBadge(section),
    size: "small",
    arrow: "after-title",
    help: `${section.repo || "Repository"}${section.coordinator ? ` · ${section.coordinator.id}` : ""} · ${section.root || ""}`,
    onToggle: on(view, (event: any) => {
      const next = event && typeof event.open === "boolean" ? event.open : !open
      callAction(actions, "toggle", section.key, next)
    }),
  }, body)
}

function renderMessageBox(key: string, title: string, message: string, tone: "warning" | "danger" | "neutral"): UiNode {
  const color: SemanticColor = tone === "danger" ? "status-danger" : tone === "warning" ? "status-warning" : "text-weak"
  const fill: SemanticColor = tone === "danger" ? "status-danger-bg" : tone === "warning" ? "status-warning-bg" : "surface-1"
  return ui.col({
    key,
    role: tone === "danger" ? "alert" : "status",
    label: title,
    gap: 3,
    px: 8,
    py: 6,
    radius: 6,
    fill,
    border: "border-weak",
    borderWidth: 1,
  }, [
    ui.text(title, { key: `${key}-title`, size: 12, weight: "semibold", color }),
    ui.text(message, { key: `${key}-message`, size: 12, color: "text-weak", wrap: true }),
  ])
}

function renderLoading(key: string, text: string): UiNode {
  return ui.row({ key, gap: 6, align: "center" }, [
    ui.loader({ key: `${key}-spinner`, size: 12 }),
    ui.text(text, { key: `${key}-text`, size: 11, color: "text-weaker" }),
  ])
}

function renderSidebarButtons(view: View, state: ShellViewState, actions: ShellActions, counts: ViewCounts, needsTotal: number): UiNode {
  const configured = !!(state && state.configured)
  const loading = !!(state && state.loading)
  return ui.row({ key: "sidebar-actions", gap: 6, align: "center", wrap: true }, [
    ui.button({
      key: "sidebar-mission",
      text: "Mission",
      variant: "ghost",
      size: "small",
      label: "Mission",
      help: "Open Mission: the whole fleet",
      onPress: on(view, () => callAction(actions, "mission")),
    }),
    ui.button({
      key: "sidebar-inbox",
      text: "Inbox",
      variant: "ghost",
      size: "small",
      label: "Inbox",
      help: "Open the Bullpen inbox",
      onPress: on(view, () => callAction(actions, "openInbox")),
    }),
    ui.button({
      key: "sidebar-next",
      text: "Next needing you",
      variant: "ghost",
      size: "small",
      label: "Next needing you",
      help: needsTotal > 0 ? "Go to the next item that needs you" : "Nothing needs you right now",
      disabled: needsTotal === 0,
      onPress: on(view, () => callAction(actions, "next")),
    }),
    ui.button({
      key: "sidebar-refresh",
      text: "Refresh",
      variant: "ghost",
      size: "small",
      label: loading ? "Refreshing Bullpen" : "Refresh Bullpen",
      help: !configured ? "Set the Bullpen HTTPS origin first" : "Refresh Bullpen data",
      disabled: !configured || loading,
      loading: configured && loading,
      onPress: on(view, () => callAction(actions, "refresh")),
    }),
  ])
}

export function renderSidebar(view: View, state: ShellViewState, actions: ShellActions): UiNode | null | undefined {
  const safeState: ShellViewState = state || ({} as ShellViewState)
  const configured = !!safeState.configured
  const loading = !!safeState.loading
  const error = safeState.error ? String(safeState.error) : ""
  const items = safeState.items || []
  const sections = safeState.sections || []
  const counts = readCounts(safeState)
  const tally = tallyItems(items)
  const needs = needsCount({ items })
  const needsTotal = Math.max(needs, counts.needs)

  const header: UiNode[] = [
    ui.text("Bullpen", {
      key: "sidebar-title",
      role: "heading",
      size: 15,
      weight: "semibold",
      color: "text-strong",
    }),
    ui.text(sidebarSummary(counts, tally), {
      key: "sidebar-summary",
      size: 11,
      color: tally.amber > 0 || tally.red > 0 ? "status-warning" : "text-weak",
      wrap: true,
    }),
    renderSidebarButtons(view, safeState, actions, counts, needsTotal),
  ]
  if (configured && loading) {
    header.push(renderLoading("sidebar-loading", items.length === 0 ? "Loading…" : "Refreshing…"))
  }

  const children: UiNode[] = header

  if (!configured) {
    const message = error || "Set the Bullpen HTTPS origin in plugin options"
    children.push(renderMessageBox("sidebar-unconfigured", "Bullpen isn't configured", message, error ? "danger" : "neutral"))
    return ui.col({
      key: "bullpen-sidebar",
      role: "region",
      label: "Bullpen",
      gap: 8,
      px: 12,
      py: 10,
      w: "full",
      fill: "bg-weak",
      color: "text-base",
    }, children)
  }

  if (error) {
    children.push(renderMessageBox("sidebar-error", "Bullpen is unavailable", error, "danger"))
  }

  if (!error) {
    if (loading && items.length === 0) {
      // The header already shows the loading indicator.
    } else if (items.length === 0) {
      children.push(ui.text("Nothing needs you", {
        key: "sidebar-empty",
        role: "status",
        size: 12,
        color: "text-weak",
        wrap: true,
      }))
    }
  }

  if (sections.length > 0) {
    const sectionChildren: UiNode[] = []
    const shown = sections.slice(0, SECTION_LIMIT)
    for (let i = 0; i < shown.length; i++) {
      sectionChildren.push(renderSidebarSection(view, shown[i], safeState, actions))
    }
    if (sections.length > shown.length) {
      sectionChildren.push(ui.text(`and ${sections.length - shown.length} more sections`, {
        key: "sections-more",
        size: 11,
        color: "text-weaker",
      }))
    }
    children.push(ui.col({ key: "sidebar-sections", gap: 6, scrollY: true }, sectionChildren))
  }

  return ui.col({
    key: "bullpen-sidebar",
    role: "region",
    label: "Bullpen",
    gap: 8,
    px: 12,
    py: 10,
    w: "full",
    fill: "bg-weak",
    color: "text-base",
  }, children)
}

function inboxRank(item: Item): number {
  if (item.kind === "coordinator") return 2
  if (item.status === "needs" || item.status === "stopped") return 0
  if (item.status === "ready" || item.status === "finished") return 1
  return 3
}

function itemWait(item: Item): number {
  const value = (item as unknown as Record<string, unknown>).__bullpenWaitMs
  return typeof value === "number" && Number.isFinite(value) ? value : Infinity
}

function inboxOrder(items: readonly Item[]): Item[] {
  const indexed = items.map((item, index) => ({ item, index, rank: inboxRank(item), wait: itemWait(item) }))
  indexed.sort((a, b) => {
    if (a.rank !== b.rank) return a.rank - b.rank
    if (a.wait !== b.wait) return a.wait < b.wait ? -1 : 1
    return a.index - b.index
  })
  return indexed.map((entry) => entry.item)
}

function renderMissionButtons(view: View, state: ShellViewState, actions: ShellActions, needsTotal: number): UiNode {
  const configured = !!(state && state.configured)
  const loading = !!(state && state.loading)
  return ui.row({ key: "mission-actions", gap: 6, align: "center", wrap: true }, [
    ui.button({
      key: "mission-web",
      text: "Mission web",
      variant: "ghost",
      size: "small",
      label: "Open Mission in Bullpen web",
      help: "Open Mission in Bullpen web",
      onPress: on(view, () => callAction(actions, "mission")),
    }),
    ui.button({
      key: "mission-next",
      text: "Next needing you",
      variant: "ghost",
      size: "small",
      label: "Next needing you",
      help: needsTotal > 0 ? "Go to the next item that needs you" : "Nothing needs you right now",
      disabled: needsTotal === 0,
      onPress: on(view, () => callAction(actions, "next")),
    }),
    ui.button({
      key: "mission-refresh",
      text: "Refresh",
      variant: "ghost",
      size: "small",
      label: loading ? "Refreshing Bullpen" : "Refresh Bullpen",
      help: !configured ? "Set the Bullpen HTTPS origin first" : "Refresh Bullpen data",
      disabled: !configured || loading,
      loading: configured && loading,
      onPress: on(view, () => callAction(actions, "refresh")),
    }),
  ])
}

function renderInbox(view: View, items: readonly Item[], state: ShellViewState, actions: ShellActions, counts: ViewCounts): UiNode {
  const needs = inboxOrder(items.filter((item) => item && item.group === "needs"))
  const repos = new Set(needs.map((item) => item.repo)).size
  const headChildren: UiNode[] = [
    ui.text("Inbox", { key: "inbox-title", role: "heading", size: 13, weight: "semibold", color: "text-strong" }),
  ]
  if (needs.length > 0) {
    headChildren.push(ui.text(`across ${repos === 1 ? "1 repository" : `${repos} repositories`}`, {
      key: "inbox-sub",
      size: 11,
      color: "text-weak",
    }))
  }
  const body: UiNode[] = []
  if (needs.length === 0) {
    const calm: UiNode[] = [
      ui.text("Nothing needs you", { key: "inbox-empty", size: 12, color: "text-weak" }),
    ]
    if (counts.running > 0) {
      calm.push(ui.text(`· ${counts.running} running`, { key: "inbox-running", size: 11, color: "text-weaker" }))
    }
    body.push(ui.row({ key: "inbox-calm", gap: 6, align: "center" }, calm))
  } else {
    const shown = needs.slice(0, ROW_LIMIT)
    for (let i = 0; i < shown.length; i++) {
      body.push(renderItemRow(view, shown[i], state, actions, { showRepo: true, keyPrefix: "inbox" }))
    }
    if (needs.length > shown.length) {
      body.push(ui.text(`and ${needs.length - shown.length} more`, {
        key: "inbox-more",
        size: 11,
        color: "text-weaker",
      }))
    }
  }
  return ui.col({ key: "mission-inbox", role: "region", label: "Inbox", gap: 6 }, [
    ui.row({ key: "inbox-head", gap: 8, align: "center", wrap: true }, headChildren),
    ...body,
  ])
}

function renderMissionSection(view: View, section: SidebarSection, state: ShellViewState, actions: ShellActions): UiNode {
  const open = sectionOpen(state, section)
  const activeTasks = (section.tasks || []).filter((task) => task && task.group !== "needs" && task.group !== "done")
  const doneCount = (section.done || []).length
  const body: UiNode[] = []

  if (section.coordinator) {
    body.push(renderItemRow(view, section.coordinator, state, actions, {
      fallbackRepo: section.repo,
      fallbackRoot: section.root,
      showRepo: true,
      keyPrefix: "card-row",
    }))
  }

  const shown = activeTasks.slice(0, MISSION_CARD_LIMIT)
  for (let i = 0; i < shown.length; i++) {
    body.push(renderItemRow(view, shown[i], state, actions, {
      fallbackRepo: section.repo,
      fallbackRoot: section.root,
      showRepo: true,
      keyPrefix: "card-row",
    }))
  }
  if (activeTasks.length > shown.length) {
    body.push(ui.text(`and ${activeTasks.length - shown.length} more`, {
      key: "card-more",
      size: 11,
      color: "text-weaker",
    }))
  }
  if (activeTasks.length === 0 && !section.coordinator) {
    body.push(ui.text("No active tasks", { key: "card-empty", size: 11, color: "text-weaker" }))
  }
  body.push(ui.text(`Done (${doneCount})`, {
    key: "card-done",
    size: 11,
    weight: "semibold",
    color: "text-weak",
  }))

  return ui.collapsible({
    key: `mission-section:${section.key}`,
    title: sectionTitle(section),
    open,
    badge: sectionBadge(section),
    size: "small",
    arrow: "after-title",
    help: `${section.repo || "Repository"}${section.coordinator ? ` · ${section.coordinator.id}` : ""} · ${section.root || ""}`,
    onToggle: on(view, (event: any) => {
      const next = event && typeof event.open === "boolean" ? event.open : !open
      callAction(actions, "toggle", section.key, next)
    }),
  }, body)
}

export function renderMission(view: View, state: ShellViewState, actions: ShellActions): UiNode | null | undefined {
  const safeState: ShellViewState = state || ({} as ShellViewState)
  const configured = !!safeState.configured
  const loading = !!safeState.loading
  const error = safeState.error ? String(safeState.error) : ""
  const items = safeState.items || []
  const sections = safeState.sections || []
  const counts = readCounts(safeState)
  const tally = tallyItems(items)
  const needs = needsCount({ items })
  const needsTotal = Math.max(needs, counts.needs)

  const header = ui.col({ key: "mission-head", gap: 6 }, [
    ui.row({ key: "mission-title-row", gap: 8, align: "center", justify: "between", wrap: true }, [
      ui.col({ key: "mission-heading", gap: 2, grow: 1 }, [
        ui.text("Mission", {
          key: "mission-title",
          role: "heading",
          size: 16,
          weight: "semibold",
          color: "text-strong",
        }),
        ui.text(missionSummary(counts, tally), {
          key: "mission-summary",
          size: 11,
          color: tally.amber > 0 || tally.red > 0 ? "status-warning" : "text-weak",
          wrap: true,
        }),
      ]),
      renderMissionButtons(view, safeState, actions, needsTotal),
    ]),
  ])
  const children: UiNode[] = [header]

  if (!configured) {
    const message = error || "Set the Bullpen HTTPS origin in plugin options"
    children.push(renderMessageBox("mission-unconfigured", "Bullpen isn't configured", message, error ? "danger" : "neutral"))
    return ui.col({
      key: "bullpen-mission",
      role: "region",
      label: "Mission",
      gap: 10,
      px: 12,
      py: 10,
      w: "full",
      fill: "bg-base",
      color: "text-base",
    }, children)
  }

  if (loading) {
    children.push(renderLoading("mission-loading", items.length === 0 ? "Loading…" : "Refreshing…"))
  }

  if (error) {
    children.push(renderMessageBox("mission-error", "Bullpen is unavailable", error, "danger"))
  }

  if (loading && items.length === 0) {
    return ui.col({
      key: "bullpen-mission",
      role: "region",
      label: "Mission",
      gap: 10,
      px: 12,
      py: 10,
      w: "full",
      fill: "bg-base",
      color: "text-base",
    }, children)
  }

  if (!error || items.length > 0 || sections.length > 0) {
    children.push(renderInbox(view, items, safeState, actions, counts))
    const sectionChildren: UiNode[] = [
      ui.text("Repositories", {
        key: "repos-title",
        role: "heading",
        size: 13,
        weight: "semibold",
        color: "text-strong",
      }),
    ]
    if (sections.length > 0) {
      const shown = sections.slice(0, SECTION_LIMIT)
      for (let i = 0; i < shown.length; i++) {
        sectionChildren.push(renderMissionSection(view, shown[i], safeState, actions))
      }
      if (sections.length > shown.length) {
        sectionChildren.push(ui.text(`and ${sections.length - shown.length} more sections`, {
          key: "repos-more",
          size: 11,
          color: "text-weaker",
        }))
      }
    } else {
      sectionChildren.push(ui.text("No repositories yet", { key: "repos-empty", size: 12, color: "text-weaker" }))
    }
    children.push(ui.col({ key: "mission-repos", role: "region", label: "Repositories", gap: 6 }, sectionChildren))
  }

  return ui.col({
    key: "bullpen-mission",
    role: "region",
    label: "Mission",
    gap: 10,
    px: 12,
    py: 10,
    w: "full",
    fill: "bg-base",
    color: "text-base",
  }, children)
}

export function renderTitlebar(state: ShellViewState): TitlebarItemView | null {
  if (!state || !state.configured) return null
  const count = Math.max(needsCount(state), readCounts(state).needs)
  if (count > 0) {
    return {
      label: String(count),
      title: `Bullpen: ${count} ${count === 1 ? "item needs" : "items need"} attention`,
      icon: "notifications",
    }
  }
  return {
    label: "0",
    title: "Bullpen: nothing needs attention",
    icon: "notifications",
  }
}
