import type { Item } from "./shared"
import type { ChatItem, ChatPage, ChatState, SendRecord } from "./chat-wire-types"

/** Read an idle chat once every six fleet snapshots. */
export const IDLE_TICKS = 6
/** How long a message sent from here keeps its chat read on every snapshot. */
const AWAITED_MS = 60 * 1000
const IDLE = new Set(["todo", "ready", "finished", "stopped", "done", "dropped", "closed", "idle", "gone"])

/** Keep five pages at most, including when new items arrive after loading older ones. */
export function limitHistory(chat: NonNullable<ChatState["chat"]>): void {
  const limit = 1000
  chat.historyFull = chat.items.length > limit || (chat.items.length === limit && chat.more)
  if (chat.historyFull) {
    chat.items = chat.items.slice(-limit)
    chat.more = true
  }
}

/** May its chat gain items at any moment: its agent works, or a message from here is awaited. */
export function isLive(item: Item, sends: readonly SendRecord[], now: number): boolean {
  if (!IDLE.has(item.status)) return true
  return sends.some(
    (s) =>
      s.target.repo === item.repo &&
      s.target.id === item.id &&
      (s.state === "going" || (s.state === "taken" && !s.landed && now - s.at < AWAITED_MS)),
  )
}

/**
 * The newest page put after the earlier items the person loaded. A page of another transcript,
 * or one that doesn't reach back to what's shown, stands alone: joining it would hide a gap.
 */
export function joinPage(
  chat: NonNullable<ChatState["chat"]>,
  page: ChatPage,
): { items: ChatItem[]; more: boolean; paged: boolean } {
  const alone = { items: page.items, more: page.more, paged: false }
  if (!chat.paged || !page.items.length || !page.transcript || page.transcript !== chat.transcript) return alone
  const at = chat.items.findIndex((i) => i.id === page.items[0].id)
  if (at < 0) return alone
  const fresh = new Set(page.items.map((i) => i.id))
  // One queued before the page can't be known to wait still, so it isn't offered to Send now.
  const kept = chat.items.slice(0, at).filter((i) => i.kind !== "queued" && !fresh.has(i.id))
  if (!kept.length) return alone
  return { items: kept.concat(page.items), more: chat.more, paged: true }
}
