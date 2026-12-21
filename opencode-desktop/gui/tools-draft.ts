import type { Bridge, Item } from "./shared"
import {
  cleanNotice,
  cleanText,
  errorText,
  notifyError,
  notifyInfo,
  notifySuccess,
  pathInsideOrEqual,
  servicesOf,
  validKey,
  validateAbsolutePath,
} from "./tools-format"

const MAX_OPTIONS = 200

type WorktreeChoice = {
  repo: string
  id: string
  title: string
  worktree: string
  root: string | null
}

type ServerCheck =
  | {ok: true; key: string; label: string}
  | {ok: false; reason: string}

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

function configuredServerKey(ctx: WindowContext): string | null {
  if (!ctx || !ctx.options) return null
  const raw = (ctx.options as Record<string, unknown>)["serverKey"]
  if (typeof raw !== "string") return null
  const key = raw.trim()
  if (!key || Array.from(key).length > 200) return null
  if (/[\u0000-\u001f\u007f-\u009f\u2028\u2029]/.test(key)) return null
  return key
}

function checkConfiguredServer(ctx: WindowContext, key: string): ServerCheck {
  const servers = servicesOf(ctx).Servers
  if (!servers || typeof servers.List !== "function") {
    return {ok: false, reason: "OpenCode's server list is unavailable; nothing was opened."}
  }
  let listed: unknown
  try {
    listed = servers.List()
  } catch {
    return {ok: false, reason: "Could not read OpenCode's server list; nothing was opened."}
  }
  if (!Array.isArray(listed)) {
    return {ok: false, reason: "OpenCode's server list is unavailable; nothing was opened."}
  }
  let match: ServerInfo | null = null
  for (const entry of listed) {
    if (entry && typeof entry === "object" && (entry as ServerInfo).key === key) {
      match = entry as ServerInfo
      break
    }
  }
  if (!match) {
    return {ok: false, reason: "The configured serverKey is not among OpenCode's listed servers; nothing was opened."}
  }
  if (match.state !== "ready") {
    const state = cleanText(match.state, 24) || "not ready"
    return {ok: false, reason: `The configured server is ${state} rather than ready; nothing was opened.`}
  }
  const label = cleanNotice(match.name, 80) || "configured server"
  return {ok: true, key, label}
}

function worktreeChoices(bridge: Bridge): WorktreeChoice[] {
  let rawItems: unknown
  try {
    rawItems = bridge.items()
  } catch {
    return []
  }
  if (!Array.isArray(rawItems)) return []
  const out: WorktreeChoice[] = []
  const seen = new Set<string>()
  for (const raw of rawItems) {
    if (out.length >= MAX_OPTIONS) break
    if (!raw || typeof raw !== "object") continue
    const item = raw as Item
    if (item.kind !== "task") continue
    const repo = validKey(item.repo)
    const id = validKey(item.id)
    if (!repo || !id) continue
    const worktree = validateAbsolutePath(item.worktree)
    if (!worktree) continue
    const root = validateAbsolutePath(item.root)
    if (!root) continue
    if (pathInsideOrEqual(worktree, root) || pathInsideOrEqual(root, worktree)) continue
    const key = JSON.stringify([repo, id])
    if (seen.has(key)) continue
    seen.add(key)
    out.push({
      repo,
      id,
      title: cleanNotice(item.title, 120),
      worktree,
      root,
    })
  }
  return out
}

async function openWorktreeDraft(ctx: WindowContext, bridge: Bridge): Promise<void> {
  const key = configuredServerKey(ctx)
  if (!key) {
    notifyError(
      ctx,
      "Configure serverKey for worktree drafts",
      "Set the plugin's serverKey option to the listed OpenCode server that hosts the worktree; nothing was opened.",
    )
    return
  }
  const server = checkConfiguredServer(ctx, key)
  if (!server.ok) {
    notifyError(ctx, "Worktree draft refused", server.reason)
    return
  }

  const choices = worktreeChoices(bridge)
  if (!choices.length) {
    notifyError(
      ctx,
      "No task worktrees are listed",
      "Nothing was opened; the command only uses worktrees listed by Bullpen's fleet.",
    )
    return
  }
  const dialog = servicesOf(ctx).Dialog
  if (!dialog || typeof dialog.SelectAsync !== "function") {
    notifyError(ctx, "Dialogs are unavailable", "Nothing was opened.")
    return
  }
  const picked = await dialog.SelectAsync({
    title: "Open Worktree Draft",
    body: `Choose a Bullpen task worktree on ${server.label}. This opens a new draft on that server; it does not use the current session's folder.`,
    options: choices.map((choice) => ({
      value: encodeValue("worktree", [choice.repo, choice.id]),
      label: cleanText(`${choice.repo} · ${choice.id}`, 100) || "Task",
      description: cleanNotice(`${choice.title ? `${choice.title} — ` : ""}${choice.worktree}`, 160),
    })),
    placeholder: "Filter tasks",
  })
  if (picked == null) return
  const parts = decodeValue("worktree", picked, 2)
  if (!parts) {
    notifyError(ctx, "The worktree selection is invalid", "Nothing was opened.")
    return
  }
  const repo = parts[0]
  const id = parts[1]
  const chosen = choices.find((choice) => choice.repo === repo && choice.id === id)
  if (!chosen) {
    notifyError(ctx, "The worktree is no longer listed", "Nothing was opened.")
    return
  }

  // Re-check both the configured server and the selected worktree after the dialog.
  const freshServer = checkConfiguredServer(ctx, key)
  if (!freshServer.ok) {
    notifyError(ctx, "Worktree draft refused", freshServer.reason)
    return
  }
  const current = worktreeChoices(bridge).find((choice) => choice.repo === repo && choice.id === id)
  if (!current || current.worktree !== chosen.worktree) {
    notifyError(ctx, "The worktree changed or is no longer listed", "Nothing was opened.")
    return
  }
  const directory = validateAbsolutePath(current.worktree)
  if (!directory || !current.root || pathInsideOrEqual(directory, current.root) || pathInsideOrEqual(current.root, directory)) {
    notifyError(ctx, "The worktree path is not valid", "Nothing was opened.")
    return
  }

  const layout = servicesOf(ctx).Layout
  if (!layout || typeof layout.OpenDraft !== "function") {
    notifyError(ctx, "OpenCode layout is unavailable", "Nothing was opened.")
    return
  }
  try {
    layout.OpenDraft({serverKey: freshServer.key, directory})
  } catch (error) {
    notifyError(ctx, "Could not open worktree draft", errorText(error, "OpenCode did not open the draft."))
    return
  }
  notifySuccess(
    ctx,
    "Opened worktree draft",
    cleanText(`${repo}/${id} · ${freshServer.label}`, 160),
  )
}

export function installDraftCommand(ctx: WindowContext, bridge: Bridge): void {
  let busy = false

  async function run(): Promise<void> {
    if (busy) {
      notifyInfo(ctx, "Worktree draft is already opening", "Finish or cancel the open dialog first.")
      return
    }
    busy = true
    try {
      await openWorktreeDraft(ctx, bridge)
    } catch (error) {
      notifyError(ctx, "Could not open worktree draft", errorText(error, "Nothing was opened."))
    } finally {
      busy = false
    }
  }

  ctx.AddCommand({
    id: "open-worktree-draft",
    title: "Bullpen: Open Worktree Draft",
    description: "Open a new draft in a listed task worktree on the configured OpenCode server",
    group: "Bullpen",
    run: () => run(),
  })
}
