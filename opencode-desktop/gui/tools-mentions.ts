import type { Bridge, Item } from "./shared"
import { cleanNotice } from "./tools-format"

type CachedMention = {
  id: string
  label: string
  description: string
  text: string
  search: string
}

const MAX_CACHE = 200
const MAX_RESULTS = 12
const MAX_LABEL = 100
const MAX_DESCRIPTION = 140

function readItems(bridge: Bridge): Item[] {
  try {
    const raw: unknown = bridge.items()
    if (!Array.isArray(raw)) return []
    const out: Item[] = []
    for (const value of raw) {
      if (!value || typeof value !== "object") continue
      out.push(value as Item)
      if (out.length >= MAX_CACHE * 4) break
    }
    return out
  } catch {
    return []
  }
}

export function installMentions(ctx: WindowContext, bridge: Bridge): void {
  let cache: CachedMention[] = []

  function sync(): void {
    const next: CachedMention[] = []
    const seen = new Set<string>()
    for (const item of readItems(bridge)) {
      if (next.length >= MAX_CACHE) break
      const kind = item.kind === "coordinator" ? "coordinator" : item.kind === "task" ? "task" : null
      if (!kind) continue
      if (kind === "task" && item.group === "done") continue
      const repo = cleanNotice(item.repo, 80)
      const id = cleanNotice(item.id, 60)
      if (!repo || !id) continue
      const dedup = `${kind}:${repo}/${id}`
      if (seen.has(dedup)) continue
      seen.add(dedup)
      const title = cleanNotice(item.title, MAX_DESCRIPTION)
      const status = cleanNotice(item.status, 32)
      const coordinator = cleanNotice(item.coordinator, 60)
      const word = kind === "coordinator" ? "coordinator" : "task"
      const label = cleanNotice(`${repo} · ${id}`, MAX_LABEL)
      const description = cleanNotice(status && title ? `${status} · ${title}` : status || title, MAX_DESCRIPTION)
      const text = cleanNotice(`Bullpen ${word} ${repo}/${id}`, 140)
      next.push({
        id: dedup,
        label: label || `${word} ${id}`,
        description,
        text: text || `Bullpen ${word}`,
        search: `${repo}/${id} ${title} ${status} ${coordinator}`.toLowerCase(),
      })
    }
    cache = next
  }

  sync()
  try {
    bridge.onFleet(() => sync())
  } catch {
    // A host without fleet updates still has the initial cached snapshot.
  }
  try {
    bridge.onSelection(() => sync())
  } catch {
    // Selection changes are only a cache refresh hint.
  }

  ctx.AddMentionProvider({
    id: "tasks",
    label: "Bullpen",
    prefix: "bp:",
    query: (raw: string) => {
      const trimmed = typeof raw === "string" ? raw.slice(0, 200) : ""
      const term = trimmed.toLowerCase().replace(/^@?bp:/, "").trim()
      const matches: Array<{id: string; label: string; description: string; text: string}> = []
      for (const item of cache) {
        if (term && !item.search.includes(term)) continue
        matches.push({
          id: item.id,
          label: item.label,
          description: item.description,
          text: item.text,
        })
        if (matches.length >= MAX_RESULTS) break
      }
      return matches
    },
  })
}
