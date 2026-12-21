import type { Bridge, Item, Target } from "./shared"
import {
  cleanNotice,
  cleanText,
  errorText,
  newSendId,
  normalizeText,
  notifyError,
  notifyInfo,
  notifySuccess,
  servicesOf,
  validKey,
} from "./tools-format"

const MAX_OPTIONS = 200
const MAX_SOURCE = 1200
const MAX_MESSAGE = 2000

function encodeValue(tag: string, parts: string[]): string {
  return `${tag}:${JSON.stringify(parts)}`
}

function decodeValue(tag: string, value: unknown, count: number): string[] | null {
  if (typeof value !== "string" || !value.startsWith(`${tag}:`)) return null
  try {
    const parsed: unknown = JSON.parse(value.slice(tag.length + 1))
    if (!Array.isArray(parsed) || parsed.length !== count) return null
    for (const part of parsed) {
      if (typeof part !== "string" || !part) return null
    }
    return parsed as string[]
  } catch {
    return null
  }
}

function safeItems(bridge: Bridge): Item[] {
  try {
    const raw: unknown = bridge.items()
    if (!Array.isArray(raw)) return []
    const out: Item[] = []
    for (const value of raw) {
      if (!value || typeof value !== "object") continue
      out.push(value as Item)
      if (out.length >= 5000) break
    }
    return out
  } catch {
    return []
  }
}

function reposOf(items: readonly Item[]): string[] {
  const out: string[] = []
  const seen = new Set<string>()
  for (const item of items) {
    const repo = validKey(item.repo)
    if (!repo || seen.has(repo)) continue
    seen.add(repo)
    out.push(repo)
    if (out.length >= MAX_OPTIONS) break
  }
  return out
}

function coordinatorsOf(items: readonly Item[], repo: string): Item[] {
  const out: Item[] = []
  const seen = new Set<string>()
  for (const item of items) {
    if (item.kind !== "coordinator" || item.repo !== repo) continue
    const id = validKey(item.id)
    if (!id || seen.has(id)) continue
    seen.add(id)
    out.push(item)
    if (out.length >= MAX_OPTIONS) break
  }
  return out
}

function findCoordinator(bridge: Bridge, repo: string, id: string): Item | null {
  for (const item of safeItems(bridge)) {
    if (item.kind === "coordinator" && item.repo === repo && item.id === id) return item
  }
  return null
}

function draftSource(context?: MessageMenuContext): string {
  if (!context || typeof context.text !== "string") return ""
  return cleanText(context.text, MAX_SOURCE)
}

function initialRequest(repo: string, source: string): string {
  const repoLabel = cleanNotice(repo, 80) || "the repository"
  const title = cleanText(source, 72) || "New task"
  const brief = cleanText(source, 1000) || title
  return cleanText(`Please add a Bullpen task in ${repoLabel}. Title: ${title}. Brief: ${brief}`, MAX_MESSAGE - 1)
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return !!value && typeof value === "object" && !Array.isArray(value)
}

function reportResponse(ctx: WindowContext, response: unknown, repo: string, coordinatorId: string): void {
  const record = isRecord(response) ? response : null
  if (record && record.unknown === true) {
    notifyError(
      ctx,
      "Request outcome is unknown",
      "The message may have been sent. Check the coordinator chat in Bullpen web; nothing will retry automatically.",
    )
    return
  }
  const reason = record && typeof record.error === "string" ? cleanNotice(record.error, 220) : ""
  if (record && record.ok === true && !reason) {
    const said = typeof record.said === "string" ? cleanNotice(record.said, 220) : ""
    notifySuccess(
      ctx,
      "Task request submitted",
      said || `Sent a request message to coordinator ${cleanNotice(coordinatorId, 60)} in ${cleanNotice(repo, 60)}.`,
    )
    return
  }
  if (record && (record.ok === false || reason)) {
    notifyError(ctx, "Task request was not sent", reason || "The coordinator refused the request.")
    return
  }
  notifyError(
    ctx,
    "Unexpected answer from Bullpen web",
    "The request outcome is unknown; check the coordinator chat. Nothing will retry automatically.",
  )
}

async function draftFlow(ctx: WindowContext, bridge: Bridge, context?: MessageMenuContext): Promise<void> {
  const source = draftSource(context)
  if (!source) {
    notifyError(ctx, "Nothing to draft from this message", "Pick a message with text to ask the coordinator for a task.")
    return
  }
  const dialog = servicesOf(ctx).Dialog
  if (
    !dialog ||
    typeof dialog.SelectAsync !== "function" ||
    typeof dialog.PromptAsync !== "function" ||
    typeof dialog.ConfirmAsync !== "function"
  ) {
    notifyError(ctx, "Dialogs are unavailable", "Nothing was sent; no task request was created.")
    return
  }

  const items = safeItems(bridge)
  const repos = reposOf(items)
  if (!repos.length) {
    notifyError(ctx, "No Bullpen repositories are listed", "Refresh the Bullpen fleet and try again; nothing was sent.")
    return
  }

  let repo = repos.length === 1 ? repos[0] : null
  if (!repo) {
    const picked = await dialog.SelectAsync({
      title: "Draft Bullpen task",
      body: "Choose the Bullpen repository for this task request. The request is sent as a chat message to its coordinator; it runs no shell commands.",
      options: repos.map((name) => ({
        value: encodeValue("repo", [name]),
        label: cleanNotice(name, 100) || "Repository",
      })),
      placeholder: "Filter repositories",
    })
    if (picked == null) return
    const parts = decodeValue("repo", picked, 1)
    if (!parts || !repos.includes(parts[0])) {
      notifyError(ctx, "The repository is no longer listed", "Nothing was sent.")
      return
    }
    repo = parts[0]
  }

  const coordinators = coordinatorsOf(safeItems(bridge), repo)
  if (!coordinators.length) {
    notifyError(
      ctx,
      `No coordinator is listed for ${cleanNotice(repo, 80) || "that repository"}`,
      "Start a coordinator for the repository first; nothing was sent.",
    )
    return
  }

  let coordinatorId: string | null = coordinators.length === 1 ? coordinators[0].id : null
  if (!coordinatorId) {
    const picked = await dialog.SelectAsync({
      title: "Choose coordinator",
      body: "Choose the coordinator to ask for the task. Bullpen has no direct add endpoint; the coordinator receives a request message.",
      options: coordinators.map((coordinator) => ({
        value: encodeValue("coord", [repo as string, coordinator.id]),
        label: cleanNotice(`${repo}/${coordinator.id}`, 100) || "Coordinator",
        description: cleanNotice(coordinator.title, 140),
      })),
      placeholder: "Filter coordinators",
    })
    if (picked == null) return
    const parts = decodeValue("coord", picked, 2)
    if (!parts || parts[0] !== repo || !coordinators.some((coordinator) => coordinator.id === parts[1])) {
      notifyError(ctx, "The coordinator is no longer listed", "Nothing was sent.")
      return
    }
    coordinatorId = parts[1]
  }

  const coordinatorLabel = cleanNotice(coordinatorId, 60)
  const repoLabel = cleanNotice(repo, 80)
  const initial = initialRequest(repo, source)
  const edited = await dialog.PromptAsync({
    title: "Draft Bullpen task",
    body: `Edit the request message for coordinator ${coordinatorLabel} in ${repoLabel}. This is a chat message asking the coordinator to add the task; it does not create the task directly, and nothing is sent until you confirm.`,
    initial,
    placeholder: "Describe the task request",
    confirmLabel: "Preview",
    cancelLabel: "Cancel",
  })
  if (edited == null) return
  const normalized = normalizeText(edited)
  if (!normalized) {
    notifyError(ctx, "The request message is empty", "Nothing was sent.")
    return
  }
  if (Array.from(normalized).length > MAX_MESSAGE) {
    notifyError(ctx, "The request message is too long", `Keep it under ${MAX_MESSAGE} characters; nothing was sent.`)
    return
  }
  const text = normalized

  if (!coordinatorId || !findCoordinator(bridge, repo, coordinatorId)) {
    notifyError(ctx, "The coordinator is no longer listed", "Nothing was sent.")
    return
  }

  const confirmed = await dialog.ConfirmAsync({
    title: "Send task request?",
    body: `Send this request message to coordinator ${coordinatorLabel} in ${repoLabel}?\n\nThis is a web chat message asking the coordinator to create the task. It does not create the task directly, and it runs no shell commands.\n\nMessage:\n${text}`,
    confirmLabel: "Send request",
    cancelLabel: "Cancel",
  })
  if (confirmed !== true) return

  const current = findCoordinator(bridge, repo, coordinatorId)
  if (!current) {
    notifyError(ctx, "The coordinator is no longer listed", "Nothing was sent.")
    return
  }
  const target: Target = {repo: current.repo, id: current.id, who: "worker"}
  let response: unknown
  try {
    // The web's tell endpoint, with a per-request dedup ID. A lost answer is reported,
    // never posted again automatically.
    response = await bridge.post(bridge.path("act", target) + "/tell", { text, send: newSendId(ctx) })
  } catch (error) {
    notifyError(
      ctx,
      "Task request outcome is unknown",
      `${errorText(error, "Bullpen web did not answer.")} The request may have been sent; check the coordinator chat. Nothing will retry automatically.`,
    )
    return
  }
  reportResponse(ctx, response, repo, coordinatorId)
}

export function installTaskDraft(ctx: WindowContext, bridge: Bridge): void {
  let busy = false

  async function run(context?: MessageMenuContext): Promise<void> {
    if (busy) {
      notifyInfo(ctx, "A task request is already being drafted", "Finish or cancel the open dialog first.")
      return
    }
    busy = true
    try {
      await draftFlow(ctx, bridge, context)
    } catch (error) {
      notifyError(ctx, "Could not draft a Bullpen task", errorText(error, "Nothing was sent."))
    } finally {
      busy = false
    }
  }

  ctx.AddMenuItem({
    menu: "session.message",
    id: "draft-task",
    title: "Draft Bullpen task",
    order: 10,
    when: (_messageId: string, context?: MessageMenuContext) => draftSource(context).length > 0,
    enabled: (_messageId: string, context?: MessageMenuContext) => draftSource(context).length > 0,
    run: (_messageId: string, context?: MessageMenuContext) => run(context),
  })
}
