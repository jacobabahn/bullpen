import type { Item, Target } from "./shared"

// ---------------------------------------------------------------------------
// // Normalized chat items and pages
// ---------------------------------------------------------------------------

export type ChatItemPart = { text?: string; pasted?: string; lines?: number }
export type ChatToolCall = {
  name: string
  what?: string
  state?: string
  doing?: string
  error?: string
  tail?: string
}
export type ChatQuestionOption = { label: string; description: string }
export type ChatQuestion = {
  question: string
  header: string
  multiSelect: boolean
  options: ChatQuestionOption[]
}
export type ChatItemRaw = Record<string, unknown>

/** A normalized, safe chat item. Never carries server HTML: `said` items are converted to plain text. */
export type ChatItem = {
  id: string
  at: number
  kind: string
  text: string
  html?: never
  raw?: ChatItemRaw
  questions?: ChatQuestion[]
  answers?: Record<string, string> | null
  error?: string
  summary?: string
  calls?: ChatToolCall[]
  doing?: string
  ms?: number
  parts?: ChatItemPart[]
  file?: string | null
  task?: string | null
  gone?: boolean
}

export type ChatAgent = {
  repo?: string
  id?: string
  who?: string
  title?: string
  mode?: string
  agy?: boolean
  opencode?: boolean
}

export type ChatPage = {
  agent?: ChatAgent | null
  source: string
  why: string | null
  items: ChatItem[]
  cursor?: number | null
  transcript?: string | null
  more: boolean
}

export type PromptOption = { key: string; label: string }
export type PromptCard = {
  who: string
  question: string
  options: PromptOption[]
  id: string
  asked: string[]
  review: boolean
  draft: boolean
  several: boolean
  checked: string[]
}

export type SendKind = "tell" | "reply" | "answer" | "now"
export type SendState = "waiting" | "going" | "taken" | "refused" | "unknown"

export type SendRecord = {
  id: number
  uid: string
  kind: SendKind
  target: Target
  text: string
  raw: string
  at: number
  state: SendState
  why: string
  said: string
  again: boolean
  maybe?: boolean
  promptId?: string
  ask?: string
  itemId?: string
  now?: boolean
  others?: number
  error?: string
  landed?: boolean
}

export type ChatState = {
  target: Target | undefined
  item: Item | undefined
  coordinator: boolean
  writable: boolean
  chat: {
    key: string
    status: "idle" | "loading" | "ok" | "error"
    items: ChatItem[]
    more: boolean
    source?: string
    transcript?: string | null
    /** Earlier items were loaded, and are kept as newer ones come. */
    paged?: boolean
    historyFull?: boolean
    why?: string | null
    error?: string
    loadingEarlier?: boolean
    earlierError?: string
    refreshing?: boolean
    stale?: boolean
  } | null
  prompt: PromptCard | null
  promptLoading: boolean
  promptError: string
  promptSending: boolean
  promptSentKey: string
  promptRefused: string
  chosen: string[]
  sends: SendRecord[]
  draft: string
  ask: { why: string } | null
  loading: boolean
  error: string
}

export type ChatActions = {
  refresh(): Promise<void>
  loadEarlier(): Promise<void>
  setDraft(text: string): void
  send(raw: string, opts?: { now?: boolean }): Promise<void>
  sendReply(): Promise<void>
  sendNowAll(): Promise<void>
  /** `prompt` is the ID of the card pressed: refused when another has taken its place. */
  answer(key: string, prompt?: string): Promise<void>
  choose(key: string, prompt?: string): void
  submitSeveral(prompt?: string): Promise<void>
  retry(id: number): Promise<void>
  edit(id: number): string | null
  sendQueuedNow(item: ChatItem): Promise<void>
  select(target: Target): void
  openReview(): void
  openWeb(): void
}

export type ChatController = {
  getState(): ChatState
  subscribe(fn: () => void): () => void
  actions: ChatActions
  /** Read what may have changed, without a word unless it did; nothing while hidden. */
  sync(): void
  dispose(): void
}

export type ChatHooks = {
  notify?: (message: string, bad?: boolean) => void
  timeoutMs?: number
  /** Is the chat on screen? One that is not is not read again until it is. */
  visible?: () => boolean
  schedule?: (fn: () => void, ms: number) => () => void
}

// Constants shared with web/src/page/sends.js.
export const ANSWER_TIMEOUT_MS = 60 * 1000
export const LOST =
  "The server's answer didn't come, so it isn't known whether this was sent. Retry sends it only if it wasn't."
export const BEHIND = "Not sent: the one before it wasn't, or may not have been."
