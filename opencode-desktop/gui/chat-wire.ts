// Wire and state logic for the Bullpen Desktop M2 chat panel.
//
// Pure TypeScript (ES2021): no React, Node or DOM APIs at runtime. All requests go through
// the M1 Bridge (`bridge.path` / `bridge.get` / `bridge.post`) so the configured Bullpen
// origin and credentials stay in one place. Mirrors the real web page's rules from
// web/src/page/{chat,sends,composer,cards,act,steer}.js and web/src/{chat,prompt,act,
// act_routes,sends}.rs; see docs/web.md (Chats, Prompts, Acting from the page, Sent once,
// Send now).
import type { Bridge, Item, Target } from "./shared"

// ---------------------------------------------------------------------------
// Normalized chat items and pages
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
  answer(key: string): Promise<void>
  choose(key: string): void
  submitSeveral(): Promise<void>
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
  dispose(): void
}

export type ChatHooks = {
  notify?: (message: string, bad?: boolean) => void
  timeoutMs?: number
  schedule?: (fn: () => void, ms: number) => () => void
}

// Constants shared with web/src/page/sends.js.
export const ANSWER_TIMEOUT_MS = 60 * 1000
export const LOST =
  "The server's answer didn't come, so it isn't known whether this was sent. Retry sends it only if it wasn't."
export const BEHIND = "Not sent: the one before it wasn't, or may not have been."

// ---------------------------------------------------------------------------
// Small pure helpers
// ---------------------------------------------------------------------------

function isRecord(v: unknown): v is Record<string, unknown> {
  return !!v && typeof v === "object" && !Array.isArray(v)
}

function str(v: unknown): string {
  return typeof v === "string" ? v : ""
}

function optStr(v: unknown): string | undefined {
  return typeof v === "string" ? v : undefined
}

function optBool(v: unknown): boolean | undefined {
  return typeof v === "boolean" ? v : undefined
}

function finiteOrUndef(v: unknown): number | undefined {
  return typeof v === "number" && Number.isFinite(v) ? v : undefined
}

function isCoordinatorId(id: string): boolean {
  return /^c\d+$/.test(id)
}

function copyTarget(t: Target): Target {
  return { repo: t.repo, id: t.id, who: t.who }
}

function sameTarget(a: Target | undefined | null, b: Target | undefined | null): boolean {
  if (!a || !b) return !a && !b
  return a.repo === b.repo && a.id === b.id && a.who === b.who
}

function normalizeTarget(raw: unknown): Target | undefined {
  if (!isRecord(raw)) return undefined
  const repo = str(raw.repo)
  const id = str(raw.id)
  if (!repo || !id) return undefined
  const who: "worker" | "reviewer" = raw.who === "reviewer" ? "reviewer" : "worker"
  return { repo, id, who }
}

/** One line as bullpen sends it: line breaks become spaces, empty lines are dropped. */
export function lineText(raw: string): string {
  if (typeof raw !== "string" || !raw) return ""
  return raw
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0)
    .join(" ")
}

function parseAt(v: unknown): number {
  if (typeof v === "number") return Number.isFinite(v) ? v : 0
  if (typeof v === "string") {
    const t = v.trim()
    if (!t) return 0
    if (/^-?\d+(?:\.\d+)?$/.test(t)) {
      const n = Number(t)
      return Number.isFinite(n) ? n : 0
    }
    const d = Date.parse(t)
    return Number.isFinite(d) ? d : 0
  }
  return 0
}

// ---------------------------------------------------------------------------
// Safe HTML -> plain text
// ---------------------------------------------------------------------------

function decodeEntities(s: string): string {
  return s.replace(/&(#x?[0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]+);/g, (whole, ent: string) => {
    if (ent.charAt(0) === "#") {
      const hex = ent.charAt(1).toLowerCase() === "x"
      const code = parseInt(ent.slice(hex ? 2 : 1), hex ? 16 : 10)
      if (!Number.isFinite(code) || code <= 0 || code > 0x10ffff) return ""
      try {
        return String.fromCodePoint(code)
      } catch {
        return ""
      }
    }
    switch (ent.toLowerCase()) {
      case "amp":
        return "&"
      case "lt":
        return "<"
      case "gt":
        return ">"
      case "quot":
        return '"'
      case "apos":
        return "'"
      case "nbsp":
        return " "
      case "mdash":
        return "\u2014"
      case "ndash":
        return "\u2013"
      case "hellip":
        return "\u2026"
      case "lsquo":
        return "\u2018"
      case "rsquo":
        return "\u2019"
      case "ldquo":
        return "\u201c"
      case "rdquo":
        return "\u201d"
      default:
        return whole
    }
  })
}

function attrOf(attrs: string, name: string): string {
  const re = new RegExp(
    "(?:^|\\s)" + name + "\\s*=\\s*(?:\"([^\"]*)\"|'([^']*)'|([^\\s\"'=<>`]+))",
    "i",
  )
  const m = re.exec(attrs)
  if (!m) return ""
  return m[1] !== undefined ? m[1] : m[2] !== undefined ? m[2] : m[3] !== undefined ? m[3] : ""
}

function isHttpUrl(raw: string): boolean {
  return /^https?:\/\//i.test(raw.trim())
}

function stripTagsToText(input: string, depth: number): string {
  if (depth > 6) return decodeEntities(input.replace(/<[^>]*>/g, ""))
  let s = input
  // Drop comments, scripts, styles and embedded templates altogether.
  s = s.replace(/<!--[\s\S]*?-->/g, "")
  s = s.replace(/<(script|style|noscript|template|svg|math)\b[^>]*>[\s\S]*?<\/\1\s*>/gi, "")
  s = s.replace(/<(script|style|noscript|template)\b[^>]*>[\s\S]*$/gi, "")

  // Images contribute their alt text only, never an address or markup.
  s = s.replace(/<img\b([^>]*?)\/?>/gi, (_m, attrs: string) => {
    const alt = attrOf(attrs, "alt")
    return alt ? " " + alt + " " : ""
  })

  // Links keep their text; an http(s) address is shown beside it.
  s = s.replace(/<a\b([^>]*)>([\s\S]*?)<\/a\s*>/gi, (_m, attrs: string, inner: string) => {
    const text = stripTagsToText(inner, depth + 1).replace(/\s+/g, " ").trim()
    const href = decodeEntities(attrOf(attrs, "href")).trim()
    if (isHttpUrl(href)) {
      if (!text) return " " + href + " "
      if (text === href) return " " + text + " "
      return " " + text + " (" + href + ") "
    }
    return " " + text + " "
  })

  // Headings become a bold-ish plain text line of their own.
  s = s.replace(/<h([1-6])\b[^>]*>([\s\S]*?)<\/h\1\s*>/gi, (_m, _n: string, inner: string) => {
    const text = stripTagsToText(inner, depth + 1).replace(/\s+/g, " ").trim()
    return text ? "\n\n**" + text + "**\n\n" : "\n\n"
  })

  // Block boundaries become line breaks; <br> and <hr> too.
  s = s.replace(/<br\b[^>]*\/?>/gi, "\n")
  s = s.replace(/<hr\b[^>]*\/?>/gi, "\n\n")
  s = s.replace(
    /<\/?(?:p|div|li|ul|ol|blockquote|pre|table|thead|tbody|tfoot|tr|section|article|header|footer|figure|figcaption|details|summary|aside|dl|dt|dd|form|fieldset|address|main|nav)\b[^>]*>/gi,
    "\n",
  )
  s = s.replace(/<\/(?:td|th)\s*>/gi, " ")
  s = s.replace(/<(?:td|th)\b[^>]*>/gi, " ")

  // Any remaining tag is dropped (its text stays).
  s = s.replace(/<[^>]*>/g, "")

  s = decodeEntities(s)
  // Normalize line by line: collapse runs of spaces, trim each line, keep at most one blank line.
  const lines = s.split("\n").map((line) => line.replace(/[ \t\f\v\u00a0]+/g, " ").trim())
  const out: string[] = []
  let blanks = 0
  for (const line of lines) {
    if (!line) {
      blanks++
      if (blanks <= 1 && out.length > 0) out.push("")
    } else {
      blanks = 0
      out.push(line)
    }
  }
  while (out.length && out[out.length - 1] === "") out.pop()
  return out.join("\n")
}

/** Convert the server's escaped markdown HTML into safe, readable plain text. */
export function htmlToText(html: string): string {
  if (typeof html !== "string" || !html) return ""
  try {
    return stripTagsToText(html, 0)
  } catch {
    return decodeEntities(html.replace(/<[^>]*>/g, "")).trim()
  }
}

function partsText(parts: ChatItemPart[] | undefined): string {
  if (!parts || !parts.length) return ""
  let out = ""
  for (const p of parts) {
    if (!p) continue
    if (typeof p.pasted === "string") out += p.pasted
    else if (typeof p.text === "string") out += p.text
  }
  return out
}

function parseParts(raw: unknown): ChatItemPart[] | undefined {
  if (!Array.isArray(raw)) return undefined
  const out: ChatItemPart[] = []
  for (const p of raw) {
    if (!isRecord(p)) continue
    const part: ChatItemPart = {}
    if (typeof p.text === "string") part.text = p.text
    if (typeof p.pasted === "string") part.pasted = p.pasted
    const lines = finiteOrUndef(p.lines)
    if (lines !== undefined) part.lines = lines
    if (part.text !== undefined || part.pasted !== undefined) out.push(part)
  }
  return out
}

function parseQuestions(raw: unknown): ChatQuestion[] | undefined {
  if (!Array.isArray(raw)) return undefined
  const out: ChatQuestion[] = []
  for (const q of raw) {
    if (!isRecord(q)) continue
    const options: ChatQuestionOption[] = []
    if (Array.isArray(q.options)) {
      for (const o of q.options) {
        if (!isRecord(o)) continue
        options.push({ label: str(o.label), description: str(o.description) })
      }
    }
    out.push({
      question: str(q.question),
      header: str(q.header),
      multiSelect: q.multiSelect === true,
      options,
    })
  }
  return out
}

function parseAnswers(raw: unknown): Record<string, string> | null {
  if (!isRecord(raw)) return null
  const out: Record<string, string> = {}
  let any = false
  for (const k of Object.keys(raw)) {
    const v = raw[k]
    if (typeof v === "string") {
      out[k] = v
      any = true
    }
  }
  return any ? out : null
}

function parseCalls(raw: unknown): ChatToolCall[] | undefined {
  if (!Array.isArray(raw)) return undefined
  const out: ChatToolCall[] = []
  for (const c of raw) {
    if (!isRecord(c)) continue
    const name = str(c.name) || "tool"
    const call: ChatToolCall = { name }
    const what = optStr(c.what)
    if (what !== undefined) call.what = what
    const state = optStr(c.state)
    if (state !== undefined) call.state = state
    const doing = optStr(c.doing)
    if (doing !== undefined) call.doing = doing
    const error = optStr(c.error)
    if (error !== undefined) call.error = error
    const tail = optStr(c.tail)
    if (tail !== undefined) call.tail = tail
    out.push(call)
  }
  return out
}

function parseAgent(raw: unknown): ChatAgent | null {
  if (!isRecord(raw)) return null
  const out: ChatAgent = {}
  for (const k of ["repo", "id", "who", "title", "mode"] as const) {
    const v = optStr(raw[k])
    if (v !== undefined) out[k] = v
  }
  if (raw.agy === true) out.agy = true
  if (raw.opencode === true) out.opencode = true
  return out
}

function normalizeItem(raw: unknown): ChatItem | null {
  if (!isRecord(raw)) return null
  const id = str(raw.id)
  if (!id) return null
  const kind = str(raw.kind)
  if (!kind) return null
  if (kind === "queued" && raw.gone === true) return null

  const parts = parseParts(raw.parts)
  let text = str(raw.text)
  if (kind === "said") {
    if (typeof raw.html === "string") text = htmlToText(raw.html)
    else if (!text) text = partsText(parts)
  } else if (!text) {
    if (parts && parts.length) text = partsText(parts)
    else if (typeof raw.html === "string") text = htmlToText(raw.html)
  }

  const item: ChatItem = {
    id,
    at: parseAt(raw.at),
    kind,
    text,
  }
  if (parts && parts.length) item.parts = parts
  const file = raw.file
  if (typeof file === "string" || file === null) item.file = file
  const task = raw.task
  if (typeof task === "string" || task === null) item.task = task
  const gone = optBool(raw.gone)
  if (gone !== undefined) item.gone = gone
  const error = optStr(raw.error)
  if (error !== undefined) item.error = error
  const summary = optStr(raw.summary)
  if (summary !== undefined) item.summary = summary
  const doing = optStr(raw.doing)
  if (doing !== undefined) item.doing = doing
  const ms = finiteOrUndef(raw.ms)
  if (ms !== undefined) item.ms = ms
  if (kind === "tools" || Array.isArray(raw.calls)) {
    const calls = parseCalls(raw.calls)
    item.calls = calls || []
  }
  if (kind === "question" || Array.isArray(raw.questions)) {
    const questions = parseQuestions(raw.questions)
    item.questions = questions || []
    item.answers = parseAnswers(raw.answers)
  } else if (raw.answers !== undefined) {
    const answers = parseAnswers(raw.answers)
    if (answers !== null) item.answers = answers
  }
  return item
}

/**
 * Normalize a `/api/chat` answer. Any malformed shape becomes a safe empty page rather than
 * throwing; unknown item kinds keep their text, and server HTML is never retained.
 */
export function parseChat(raw: unknown): ChatPage {
  if (!isRecord(raw)) {
    return {
      agent: null,
      source: "none",
      why: null,
      items: [],
      cursor: null,
      transcript: null,
      more: false,
    }
  }
  const items: ChatItem[] = []
  if (Array.isArray(raw.items)) {
    for (const r of raw.items) {
      const item = normalizeItem(r)
      if (item) items.push(item)
    }
  }
  const page: ChatPage = {
    agent: parseAgent(raw.agent),
    source: str(raw.source) || "none",
    why: typeof raw.why === "string" ? raw.why : null,
    items,
    more: raw.more === true,
  }
  const cursor = finiteOrUndef(raw.cursor)
  if (cursor !== undefined) page.cursor = cursor
  else if (raw.cursor === null) page.cursor = null
  if (typeof raw.transcript === "string" || raw.transcript === null) {
    page.transcript = raw.transcript as string | null
  }
  return page
}

/** Readable plain text of a normalized chat item (parts are used when `text` is empty). */
export function itemText(item: ChatItem): string {
  if (!item || typeof item !== "object") return ""
  if (typeof item.text === "string" && item.text.length > 0) return item.text
  const fromParts = partsText(item.parts)
  if (fromParts) return fromParts
  if (typeof item.summary === "string") return item.summary
  return ""
}

// ---------------------------------------------------------------------------
// Normalized prompts
// ---------------------------------------------------------------------------

/** Normalize a `/api/prompt` answer; null when there is no valid card. */
export function parsePrompt(raw: unknown): PromptCard | null {
  if (!isRecord(raw)) return null
  if (typeof raw.question !== "string") return null
  const id = str(raw.id).trim()
  if (!id) return null

  const options: PromptOption[] = []
  const seenKeys = new Set<string>()
  if (Array.isArray(raw.options)) {
    for (const o of raw.options) {
      if (!isRecord(o)) continue
      if (typeof o.key !== "string" || typeof o.label !== "string") continue
      const key = o.key.trim()
      if (!key || seenKeys.has(key)) continue
      seenKeys.add(key)
      options.push({ key, label: o.label })
    }
  }
  const asked: string[] = []
  if (Array.isArray(raw.asked)) {
    for (const a of raw.asked) if (typeof a === "string") asked.push(a)
  }
  const checked: string[] = []
  const seenChecked = new Set<string>()
  if (Array.isArray(raw.checked)) {
    for (const c of raw.checked) {
      if (typeof c === "string" && !seenChecked.has(c)) {
        seenChecked.add(c)
        checked.push(c)
      }
    }
  }
  return {
    who: str(raw.who),
    question: raw.question,
    options,
    id,
    asked,
    review: raw.review === true,
    draft: raw.draft === true,
    several: raw.several === true,
    checked,
  }
}

// Server `is_key` from web/src/act.rs: y/n or comma-separated unique 1-2 digit numbers.
function isServerKey(k: string): boolean {
  if (k === "y" || k === "n") return true
  const parts = k.split(",")
  if (!parts.length) return false
  const seen = new Set<string>()
  for (const p of parts) {
    if (!/^\d{1,2}$/.test(p)) return false
    if (seen.has(p)) return false
    seen.add(p)
  }
  return true
}

function optionKeySet(p: PromptCard): Set<string> {
  const set = new Set<string>()
  for (const o of p.options) set.add(o.key.toLowerCase())
  return set
}

function validAnswerKey(p: PromptCard, rawKey: unknown): string | null {
  const raw = typeof rawKey === "string" ? rawKey.trim().toLowerCase() : ""
  if (!raw) return null
  const parts = raw.split(",").map((x) => x.trim())
  if (parts.some((x) => !x)) return null
  const norm = parts.join(",")
  if (!isServerKey(norm)) return null
  const offered = optionKeySet(p)
  for (const part of parts) if (!offered.has(part)) return null
  if (!p.several && parts.length !== 1) return null
  return norm
}

function initChosen(p: PromptCard): string[] {
  if (!p.several) return []
  const checked = new Set(p.checked)
  return p.options.map((o) => o.key).filter((k) => checked.has(k))
}

function filterChosen(p: PromptCard, chosen: string[]): string[] {
  const on = new Set(chosen)
  return p.options.map((o) => o.key).filter((k) => on.has(k))
}

// ---------------------------------------------------------------------------
// Send IDs and constants
// ---------------------------------------------------------------------------

let uidCounter = 0

/** A send ID valid for web/src/sends.rs `is_id` (8..64 ASCII alphanumerics or '-'). */
export function newSendId(): string {
  uidCounter = (uidCounter + 1) % 0x7fffffff
  const time = Date.now().toString(36)
  const seq = uidCounter.toString(36)
  let rand = ""
  for (let i = 0; i < 3; i++) {
    const part = Math.floor(Math.random() * 0x100000000)
      .toString(36)
      .padStart(7, "0")
    rand += part
  }
  const id = "s-" + time + "-" + seq + "-" + rand
  return id.length > 64 ? id.slice(0, 64) : id
}

export function isSendId(id: unknown): boolean {
  return typeof id === "string" && /^[A-Za-z0-9-]{8,64}$/.test(id)
}

/** Send records worth drawing: a taken send whose own landed chat item is shown is hidden. */
export function visibleSends(sends: readonly SendRecord[]): SendRecord[] {
  const out: SendRecord[] = []
  for (const s of sends) {
    // Once the chat has the message's own item, that item takes the bubble's place.
    if (s.itemId || s.landed === true) continue
    out.push(s)
  }
  return out
}

// ---------------------------------------------------------------------------
// Controller
// ---------------------------------------------------------------------------

type SendMeta = {
  attempt: number
  before: Set<string>
  destKey: string
  fromKey: string
  resolve?: () => void
}

type Failure = {
  state: "refused" | "unknown"
  why: string
  error: string
  again: boolean
  maybe?: boolean
}

const OWN_KINDS = new Set(["you", "queued", "coordinator"])

function squash(text: string): string {
  return String(text || "")
    .replace(/\s+/g, " ")
    .trim()
}

function itemPlainText(item: ChatItem): string {
  if (item.parts && item.parts.length) {
    let out = ""
    for (const p of item.parts) {
      if (!p) continue
      if (typeof p.pasted === "string") out += p.pasted
      else if (typeof p.text === "string") out += p.text
    }
    return out
  }
  return typeof item.text === "string" ? item.text : ""
}

function bareText(text: string): string {
  return String(text || "").replace(/\s+/g, "")
}

function isSameWords(item: ChatItem, text: string): boolean {
  const full = itemPlainText(item)
  if (squash(full) === squash(text)) return true
  const want = bareText(text)
  const pastes = (item.parts || []).filter((p) => p && typeof p.pasted === "string")
  if (!pastes.length) return false
  if (bareText(full) === want) return true
  for (const p of pastes) if (bareText(p.pasted || "") === want) return true
  return false
}

function placesIn(item: ChatItem, text: string): number[] {
  if (!item || !OWN_KINDS.has(item.kind)) return []
  if (isSameWords(item, text)) return [-1]
  const lines = String(item.text || "").split("\n")
  if (lines.length < 2) return []
  const want = squash(text)
  const found: number[] = []
  for (let i = 0; i < lines.length; i++) {
    if (squash(lines[i]) === want) found.push(i)
  }
  return found
}

function upperFirst(s: string): string {
  return s ? s.charAt(0).toUpperCase() + s.slice(1) : s
}

function cleanSentence(s: string): string {
  return s.trim().replace(/[.\s]+$/, "")
}

function refusalWhy(error: string): string {
  const detail = cleanSentence(error || "it wasn't sent")
  if (/nothing was sent/i.test(detail)) return upperFirst(detail) + "."
  return "Not sent: " + detail + "."
}

function unknownWhy(error: string): string {
  const detail = cleanSentence(error || "") || "the server isn't sure"
  return (
    "It may have been sent all the same: " +
    detail +
    ". Look in its pane first: Retry sends it again."
  )
}

function errMessage(err: unknown): string {
  if (err instanceof Error && typeof err.message === "string") return err.message.trim()
  if (typeof err === "string") return err.trim()
  return ""
}

/** M1's transport reports HTTP status as "Bullpen request failed (HTTP NNN): detail". */
function httpErrorInfo(err: unknown): { status: number; detail: string } | null {
  const m = errMessage(err)
  const found = /\(HTTP\s+(\d{3})\)(?:\s*:\s*([\s\S]*))?/i.exec(m)
  if (!found) return null
  const status = Number(found[1])
  if (!Number.isFinite(status) || status <= 0) return null
  return { status, detail: (found[2] || "").trim() }
}

/** Errors raised before any request leaves the bridge: definitely nothing was sent. */
function localRefusal(err: unknown): string | null {
  const m = errMessage(err)
  if (/^Invalid Bullpen API path/i.test(m)) return m
  if (/^Invalid Bullpen POST body/i.test(m)) return m
  if (/^(?:Invalid Bullpen origin option|Bullpen origin is not configured)/i.test(m)) return m
  return null
}

function readableError(err: unknown, context: "chat" | "earlier" | "prompt" | "answer"): string {
  const m = errMessage(err)
  if (!m || /failed to fetch|network|offline|load failed|connection|socket|econn/i.test(m)) {
    return "The server didn't answer. Is bullpen web still running?"
  }
  if (/\b404\b/.test(m)) {
    const rest = m
      .replace(/^[\s\S]*?\b404\b[:\s-]*/i, "")
      .replace(/^[\s.,;:()\-]+/, "")
      .trim()
    if (rest && !/^(not found|status)$/i.test(rest)) return rest
    if (context === "earlier") return "Those earlier messages aren't there any more."
    if (context === "prompt") return "This prompt isn't there any more."
    return "This chat isn't there any more."
  }
  return m
}

function payloadRecord(out: unknown): Record<string, unknown> | null {
  return isRecord(out) ? out : null
}

function payloadOk(out: unknown): boolean {
  const p = payloadRecord(out)
  return !!p && p.ok === true
}

function answerFailure(out: unknown): string {
  const p = payloadRecord(out)
  if (p && typeof p.error === "string" && p.error.trim()) return p.error.trim()
  return "It wasn't pressed."
}

function defaultSchedule(fn: () => void, ms: number): () => void {
  const g = globalThis as unknown as {
    setTimeout?: (fn: () => void, ms: number) => unknown
    clearTimeout?: (id: unknown) => void
  }
  if (typeof g.setTimeout !== "function") return () => {}
  const id = g.setTimeout(fn, ms)
  return () => {
    if (typeof g.clearTimeout === "function") g.clearTimeout(id)
  }
}

/** Create the wire/state controller for the chat panel. */
export function createChatController(bridge: Bridge, hooks?: ChatHooks): ChatController {
  const notify = hooks && typeof hooks.notify === "function" ? hooks.notify : undefined
  const timeoutMs =
    hooks && typeof hooks.timeoutMs === "number" && hooks.timeoutMs > 0 && Number.isFinite(hooks.timeoutMs)
      ? hooks.timeoutMs
      : ANSWER_TIMEOUT_MS
  const schedule = hooks && typeof hooks.schedule === "function" ? hooks.schedule : defaultSchedule

  const listeners = new Set<() => void>()
  const drafts = new Map<string, string>()
  const seenByChat = new Map<string, Set<string>>()
  const metaById = new Map<number, SendMeta>()
  const timers = new Set<() => void>()

  const state: ChatState = {
    target: undefined,
    item: undefined,
    coordinator: false,
    writable: false,
    chat: null,
    prompt: null,
    promptLoading: false,
    promptError: "",
    promptSending: false,
    promptSentKey: "",
    promptRefused: "",
    chosen: [],
    sends: [],
    draft: "",
    ask: null,
    loading: false,
    error: "",
  }

  let disposed = false
  let cached: ChatState | null = null
  let sendNo = 0
  let selectionGen = 0
  let chatToken = 0
  let promptToken = 0
  let answerSeq = 0
  let chatLoadSeq = 0

  function say(message: string, bad?: boolean): void {
    if (!notify) return
    try {
      notify(message, bad)
    } catch {
      // A toast hook must not break the queue.
    }
  }

  function targetKey(t: Target): string {
    return t.repo + "/" + t.id + "/" + t.who
  }

  function agentKeyOf(t: Target): string {
    return t.repo + "/" + t.id
  }

  function sendDestKey(t: Target): string {
    if (isCoordinatorId(t.id)) return targetKey(t)
    return t.repo + "/" + t.id + "/worker"
  }

  function seenFor(key: string): Set<string> {
    let set = seenByChat.get(key)
    if (!set) {
      set = new Set<string>()
      seenByChat.set(key, set)
    }
    return set
  }

  function metaOf(rec: SendRecord): SendMeta {
    let meta = metaById.get(rec.id)
    if (!meta) {
      meta = {
        attempt: 0,
        before: new Set<string>(),
        destKey: sendDestKey(rec.target),
        fromKey: targetKey(rec.target),
      }
      metaById.set(rec.id, meta)
    }
    return meta
  }

  function findItem(t: Target | undefined): Item | undefined {
    if (!t) return undefined
    let items: readonly Item[]
    try {
      items = bridge.items()
    } catch {
      return undefined
    }
    if (!Array.isArray(items)) return undefined
    let fallback: Item | undefined
    for (const it of items) {
      if (!it || it.repo !== t.repo || it.id !== t.id) continue
      if (it.who === t.who) return it
      if (!fallback) fallback = it
    }
    return fallback
  }

  function isCoordinator(t: Target | undefined, item: Item | undefined): boolean {
    return !!t && (isCoordinatorId(t.id) || (!!item && item.kind === "coordinator"))
  }

  function isWritable(item: Item | undefined): boolean {
    if (!item) return false
    if (item.group === "done") return false
    if (item.status === "closed") return false
    return true
  }

  function readAsk(item: Item | undefined): { why: string } | null {
    if (!item || item.kind !== "task") return null
    if (item.group === "done" || item.status === "closed") return null
    const rec = item as unknown as {
      ask?: unknown
      why?: unknown
      task?: { ask?: unknown; why?: unknown }
    }
    const nested = isRecord(rec.task) ? rec.task : undefined
    const asked = nested && nested.ask !== undefined ? nested.ask : rec.ask
    if (!asked) return null
    const why =
      nested && typeof nested.why === "string"
        ? nested.why
        : typeof rec.why === "string"
          ? rec.why
          : ""
    return { why }
  }

  function expectedWho(t: Target | undefined, item: Item | undefined): string {
    if (!t) return ""
    if (isCoordinator(t, item)) return "coordinator"
    return t.who === "reviewer" ? "reviewer" : "worker"
  }

  function refreshFlags(): void {
    state.loading =
      !!state.target && ((state.chat ? state.chat.status === "loading" : false) || state.promptLoading)
  }

  function emit(): void {
    if (disposed) return
    refreshFlags()
    cached = null
    for (const fn of Array.from(listeners)) {
      try {
        fn()
      } catch {
        // Keep notifying the other listeners.
      }
    }
  }

  function snapshot(): ChatState {
    const chat = state.chat
      ? { ...state.chat, items: state.chat.items.slice() }
      : null
    const prompt = state.prompt
      ? {
          ...state.prompt,
          options: state.prompt.options.map((o) => ({ key: o.key, label: o.label })),
          asked: state.prompt.asked.slice(),
          checked: state.prompt.checked.slice(),
        }
      : null
    return {
      target: state.target ? copyTarget(state.target) : undefined,
      item: state.item,
      coordinator: state.coordinator,
      writable: state.writable,
      chat,
      prompt,
      promptLoading: state.promptLoading,
      promptError: state.promptError,
      promptSending: state.promptSending,
      promptSentKey: state.promptSentKey,
      promptRefused: state.promptRefused,
      chosen: state.chosen.slice(),
      sends: state.sends.map((s) => ({ ...s, target: copyTarget(s.target) })),
      draft: state.draft,
      ask: state.ask ? { why: state.ask.why } : null,
      loading: state.loading,
      error: state.error,
    }
  }

  function pruneReplies(t: Target, ask: { why: string } | null): void {
    state.sends = state.sends.filter((s) => {
      if (s.kind !== "reply" || s.state !== "taken") return true
      if (s.target.repo !== t.repo || s.target.id !== t.id) return true
      const drop = !ask || (s.ask !== undefined && s.ask !== ask.why)
      if (drop) metaById.delete(s.id)
      return !drop
    })
  }

  function updateFromFleet(): void {
    if (disposed) return
    const t = state.target
    if (!t) return
    const item = findItem(t)
    state.item = item
    state.coordinator = isCoordinator(t, item)
    state.writable = isWritable(item)
    state.ask = readAsk(item)
    pruneReplies(t, state.ask)
    emit()
  }

  function applySelection(rawTarget: Target | undefined): void {
    if (disposed) return
    const t = rawTarget ? normalizeTarget(rawTarget) : undefined
    if (sameTarget(state.target, t)) return

    selectionGen++
    chatToken++
    promptToken++
    answerSeq++
    chatLoadSeq++

    state.target = t
    state.item = findItem(t)
    state.coordinator = isCoordinator(t, state.item)
    state.writable = isWritable(state.item)
    state.ask = readAsk(state.item)
    if (t) pruneReplies(t, state.ask)
    state.error = ""
    state.draft = t ? drafts.get(targetKey(t)) || "" : ""

    state.prompt = null
    state.promptLoading = !!t
    state.promptError = ""
    state.promptSending = false
    state.promptSentKey = ""
    state.promptRefused = ""
    state.chosen = []

    if (t) {
      state.chat = {
        key: targetKey(t),
        status: "loading",
        items: [],
        more: false,
      }
    } else {
      state.chat = null
    }
    emit()

    if (!t) return
    const gen = selectionGen
    void loadChat(t, gen, false)
    void loadPrompt(t, gen)
  }

  function handleSelection(rawTarget: Target | undefined): void {
    if (disposed) return
    const t = rawTarget !== undefined ? rawTarget : bridge.current()
    applySelection(t)
  }

  // ----- paths -----

  function chatUrl(target: Target, before?: string): string {
    const base = bridge.path("chat", target)
    const q: string[] = []
    if (!isCoordinatorId(target.id)) {
      q.push("who=" + encodeURIComponent(target.who === "reviewer" ? "reviewer" : "worker"))
    }
    if (before) q.push("before=" + encodeURIComponent(before))
    return q.length ? base + "?" + q.join("&") : base
  }

  function promptUrl(target: Target): string {
    return bridge.path("prompt", target)
  }

  function actUrl(target: Target, action: string): string {
    return bridge.path("act", target) + "/" + action
  }

  // ----- chat loading -----

  async function loadChat(target: Target, gen: number, manual: boolean): Promise<void> {
    if (disposed || gen !== selectionGen) return
    const t = copyTarget(target)
    const key = targetKey(t)
    const token = ++chatToken
    const seq = ++chatLoadSeq
    const chat = state.chat
    if (!chat || chat.key !== key) return

    if (manual) {
      chat.error = undefined
      chat.stale = false
      chat.loadingEarlier = false
      chat.earlierError = undefined
      if (chat.items.length > 0 && chat.status === "ok") {
        chat.refreshing = true
      } else {
        chat.status = "loading"
        chat.items = []
        chat.more = false
        chat.refreshing = false
      }
      refreshFlags()
      emit()
    }

    try {
      const raw = await bridge.get(chatUrl(t))
      if (
        disposed ||
        gen !== selectionGen ||
        token !== chatToken ||
        seq !== chatLoadSeq ||
        state.chat !== chat ||
        state.chat.key !== key
      ) {
        return
      }
      const page = parseChat(raw)
      chat.status = "ok"
      chat.items = page.items
      chat.more = page.more
      chat.source = page.source
      chat.why = page.why
      chat.error = undefined
      chat.refreshing = false
      chat.stale = false
      chat.loadingEarlier = false
      chat.earlierError = undefined
      const seen = seenFor(key)
      for (const it of page.items) seen.add(it.id)
      reconcileSends(key)
      state.error = state.promptError || ""
      refreshFlags()
      emit()
    } catch (err) {
      if (
        disposed ||
        gen !== selectionGen ||
        token !== chatToken ||
        seq !== chatLoadSeq ||
        state.chat !== chat ||
        state.chat.key !== key
      ) {
        return
      }
      const msg = readableError(err, "chat")
      chat.refreshing = false
      chat.error = msg
      if (chat.items.length > 0) {
        chat.status = "ok"
        chat.stale = true
      } else {
        chat.status = "error"
        chat.stale = false
        chat.items = []
        chat.more = false
      }
      state.error = msg
      refreshFlags()
      emit()
    }
  }

  async function loadEarlier(): Promise<void> {
    if (disposed) return
    const target = state.target
    const chat = state.chat
    if (!target || !chat || chat.status !== "ok" || chat.items.length === 0) return
    if (chat.loadingEarlier) return
    const gen = selectionGen
    const seq = chatLoadSeq
    const key = chat.key
    const firstId = chat.items[0].id
    const t = copyTarget(target)

    chat.loadingEarlier = true
    chat.earlierError = undefined
    emit()

    try {
      const raw = await bridge.get(chatUrl(t, firstId))
      if (
        disposed ||
        gen !== selectionGen ||
        seq !== chatLoadSeq ||
        state.chat !== chat ||
        chat.key !== key
      ) {
        return
      }
      const page = parseChat(raw)
      const have = new Set<string>()
      for (const it of chat.items) have.add(it.id)
      const fresh: ChatItem[] = []
      for (const it of page.items) {
        if (!have.has(it.id)) {
          have.add(it.id)
          fresh.push(it)
        }
      }
      // Earlier items predate every send; they can never be a send's own item.
      const seen = seenFor(key)
      for (const it of page.items) {
        seen.add(it.id)
        for (const s of state.sends) {
          const meta = metaById.get(s.id)
          if (meta && meta.destKey === key) meta.before.add(it.id)
        }
      }
      chat.items = fresh.concat(chat.items)
      chat.more = page.more
      chat.loadingEarlier = false
      chat.earlierError = undefined
      reconcileSends(key)
      refreshFlags()
      emit()
    } catch (err) {
      if (
        disposed ||
        gen !== selectionGen ||
        seq !== chatLoadSeq ||
        state.chat !== chat ||
        chat.key !== key
      ) {
        return
      }
      chat.loadingEarlier = false
      const m = errMessage(err)
      if (/\b404\b/.test(m)) {
        chat.more = false
        chat.earlierError = "Those earlier messages aren't there any more."
      } else {
        chat.earlierError = readableError(err, "earlier")
      }
      refreshFlags()
      emit()
    }
  }

  // ----- prompt loading -----

  async function loadPrompt(target: Target, gen: number): Promise<void> {
    if (disposed || gen !== selectionGen) return
    const t = copyTarget(target)
    const token = ++promptToken
    state.promptLoading = true
    refreshFlags()
    emit()

    try {
      const raw = await bridge.get(promptUrl(t))
      if (disposed || gen !== selectionGen || token !== promptToken || !sameTarget(state.target, t)) {
        return
      }
      const next = parsePrompt(raw)
      const prevId = state.prompt ? state.prompt.id : null
      state.promptLoading = false
      state.promptError = ""
      if (!next) {
        if (prevId !== null) {
          answerSeq++
          state.promptSending = false
        }
        state.prompt = null
        state.promptSentKey = ""
        state.promptRefused = ""
        state.chosen = []
      } else if (prevId !== next.id) {
        answerSeq++
        state.promptSending = false
        state.prompt = next
        state.promptSentKey = ""
        state.promptRefused = ""
        state.chosen = initChosen(next)
      } else {
        state.prompt = next
        state.chosen = filterChosen(next, state.chosen)
      }
      state.error = (state.chat && state.chat.error) || ""
      refreshFlags()
      emit()
    } catch (err) {
      if (disposed || gen !== selectionGen || token !== promptToken || !sameTarget(state.target, t)) {
        return
      }
      state.promptLoading = false
      const msg = readableError(err, "prompt")
      state.promptError = msg
      state.error = msg
      refreshFlags()
      emit()
    }
  }

  async function refresh(): Promise<void> {
    if (disposed) return
    const target = state.target
    if (!target) return
    const gen = selectionGen
    const t = copyTarget(target)
    state.promptLoading = true
    state.promptError = ""
    const chat = state.chat
    if (chat) {
      chat.error = undefined
      chat.stale = false
      chat.loadingEarlier = false
      chat.earlierError = undefined
      if (chat.items.length > 0 && chat.status === "ok") {
        chat.refreshing = true
      } else {
        chat.status = "loading"
        chat.items = []
        chat.more = false
        chat.refreshing = false
      }
    }
    refreshFlags()
    emit()
    await Promise.all([loadChat(t, gen, true), loadPrompt(t, gen)])
  }

  // ----- sends: matching own chat items -----

  function reconcileSends(chatKey: string): void {
    if (disposed) return
    const chat = state.chat
    if (!chat || chat.key !== chatKey || chat.status !== "ok") return
    const items = chat.items
    const byId = new Map<string, ChatItem>()
    for (const it of items) byId.set(it.id, it)

    const mine = state.sends.filter(
      (s) => s.kind === "tell" && metaOf(s).destKey === chatKey,
    )
    const used = new Set<string>()
    for (const s of mine) {
      if (!s.itemId) continue
      const item = byId.get(s.itemId)
      if (item) {
        used.add(s.itemId)
        s.landed = item.kind !== "queued"
      } else if (s.landed === true) {
        // An older landed item scrolled out of the page: keep it claimed.
        used.add(s.itemId)
      } else {
        // Its queued item went before becoming a real bubble; look for its message.
        s.itemId = undefined
        s.landed = false
      }
    }

    for (const s of mine) {
      if (s.state !== "going" && s.state !== "taken" && s.state !== "unknown") continue
      if (!s.itemId) {
        const meta = metaOf(s)
        for (const it of items) {
          if (used.has(it.id)) continue
          if (meta.before.has(it.id)) continue
          if (placesIn(it, s.text).length === 0) continue
          s.itemId = it.id
          used.add(it.id)
          s.landed = it.kind !== "queued"
          break
        }
      }
      if (s.itemId) {
        const item = byId.get(s.itemId)
        if (item) s.landed = item.kind !== "queued"
        if (s.state === "unknown") {
          s.state = "taken"
          s.why = ""
          s.error = undefined
          finishRecord(s)
        }
      }
    }
  }

  // ----- sends: queue -----

  function finishRecord(rec: SendRecord): void {
    const meta = metaById.get(rec.id)
    if (meta && meta.resolve) {
      const resolve = meta.resolve
      meta.resolve = undefined
      try {
        resolve()
      } catch {
        // A completion callback should not break queue processing.
      }
    }
  }

  function waitForRecord(id: number): Promise<void> {
    return new Promise<void>((resolve) => {
      const meta = metaById.get(id)
      if (!meta) {
        resolve()
        return
      }
      if (recIsDone(id)) {
        resolve()
        return
      }
      meta.resolve = resolve
    })
  }

  function recIsDone(id: number): boolean {
    const rec = state.sends.find((s) => s.id === id)
    if (!rec) return true
    return rec.state === "taken" || rec.state === "refused" || rec.state === "unknown"
  }

  function scheduleTimer(fn: () => void, ms: number): () => void {
    let done = false
    let rawCancel: (() => void) | undefined
    const stop = () => {
      if (done) return
      done = true
      timers.delete(stop)
      if (typeof rawCancel === "function") {
        try {
          rawCancel()
        } catch {
          // Cancelling a timer must not throw.
        }
      }
    }
    timers.add(stop)
    try {
      rawCancel = schedule(() => {
        if (done || disposed) return
        done = true
        timers.delete(stop)
        fn()
      }, ms)
    } catch {
      timers.delete(stop)
      done = true
      fn()
      return () => {}
    }
    if (done) {
      if (typeof rawCancel === "function") {
        try {
          rawCancel()
        } catch {
          // ignore
        }
      }
    }
    return stop
  }

  function pruneSends(): void {
    const LIMIT = 100
    if (state.sends.length <= LIMIT) return
    let excess = state.sends.length - LIMIT
    const kept: SendRecord[] = []
    for (const s of state.sends) {
      if (excess > 0 && s.state !== "waiting" && s.state !== "going") {
        excess--
        metaById.delete(s.id)
        continue
      }
      kept.push(s)
    }
    state.sends = kept
  }

  /** How many messages sent from this page are queued in the current chat's agent. */
  function queuedFromHere(target: Target): number {
    const chat = state.chat
    const dest = sendDestKey(target)
    if (!chat || chat.key !== dest || chat.status !== "ok") return 0
    const queuedIds = new Set<string>()
    for (const item of chat.items) {
      if (item.kind === "queued" && !item.gone) queuedIds.add(item.id)
    }
    if (!queuedIds.size) return 0
    let count = 0
    for (const s of state.sends) {
      if (s.kind !== "tell") continue
      if (metaOf(s).destKey !== dest) continue
      if (s.itemId && queuedIds.has(s.itemId)) count++
    }
    return count
  }

  function endpointFor(rec: SendRecord): string {
    switch (rec.kind) {
      case "tell":
        return "tell"
      case "reply":
        return "reply"
      case "now":
        return "now"
      case "answer":
        return "answer"
    }
  }

  function bodyFor(rec: SendRecord): Record<string, unknown> {
    if (rec.kind === "tell") {
      const body: Record<string, unknown> = { text: rec.text, send: rec.uid }
      if (rec.now) {
        body.now = true
        body.others = rec.others === undefined ? queuedFromHere(rec.target) : rec.others
      }
      return body
    }
    if (rec.kind === "reply") {
      return { text: rec.text, send: rec.uid }
    }
    if (rec.kind === "now") {
      return {
        text: rec.text,
        send: rec.uid,
        others: rec.others === undefined ? 0 : rec.others,
      }
    }
    return { text: rec.text, send: rec.uid }
  }

  function flushQueue(agentKey: string): void {
    if (disposed) return
    let going = false
    let next: SendRecord | undefined
    for (const s of state.sends) {
      if (agentKeyOf(s.target) !== agentKey) continue
      if (s.state === "going") {
        going = true
        break
      }
      if (!next && s.state === "waiting") next = s
    }
    if (going || !next) return
    void runSend(next)
  }

  async function runSend(rec: SendRecord): Promise<void> {
    if (disposed || rec.state !== "waiting") return
    const meta = metaOf(rec)
    const attempt = ++meta.attempt
    rec.state = "going"
    rec.why = ""
    rec.error = undefined
    emit()

    const stop = scheduleTimer(() => {
      if (disposed || meta.attempt !== attempt || rec.state !== "going") return
      meta.attempt++
      finishFailure(rec, { state: "unknown", why: LOST, error: "The server didn't answer in time.", again: false })
    }, timeoutMs)

    if (disposed || meta.attempt !== attempt || rec.state !== "going") {
      stop()
      return
    }

    let out: unknown
    let err: unknown
    let threw = false
    try {
      out = await bridge.post(actUrl(rec.target, endpointFor(rec)), bodyFor(rec))
    } catch (e) {
      threw = true
      err = e
    }
    stop()

    if (disposed || meta.attempt !== attempt || rec.state !== "going") return
    if (threw) {
      const msg = errMessage(err) || "The server didn't answer."
      const info = httpErrorInfo(err)
      const local = localRefusal(err)
      if (local) {
        finishFailure(rec, {
          state: "refused",
          why: refusalWhy(local),
          error: local,
          again: false,
        })
      } else if (info && info.status >= 400 && info.status < 500) {
        const detail = info.detail || msg
        finishFailure(rec, {
          state: "refused",
          why: refusalWhy(detail),
          error: detail,
          again: false,
        })
      } else {
        finishFailure(rec, { state: "unknown", why: LOST, error: msg, again: false })
      }
      return
    }
    handlePayload(rec, out)
  }

  function handlePayload(rec: SendRecord, out: unknown): void {
    const p = payloadRecord(out)
    if (p && p.ok === true) {
      rec.state = "taken"
      rec.said = typeof p.said === "string" ? p.said : ""
      rec.why = ""
      rec.error = undefined
      rec.again = false
      rec.maybe = false
      // Send now of a queued item has no message of its own: the queued item
      // in the chat updates in place when it is taken in.
      if (rec.kind === "now" && /^sent\b/i.test(rec.said)) rec.landed = true
      finishRecord(rec)
      emit()
      flushQueue(agentKeyOf(rec.target))
      return
    }
    if (p && p.ok === false) {
      const msg = typeof p.error === "string" ? p.error : ""
      if (p.unknown === true) {
        // The server answered under this ID that it may have typed it: that answer is
        // final, so Retry is a new send with a new ID (web/src/page/sends.js maybe).
        finishFailure(rec, {
          state: "unknown",
          why: unknownWhy(msg),
          error: msg,
          again: false,
          maybe: true,
        })
      } else {
        finishFailure(rec, {
          state: "refused",
          why: refusalWhy(msg),
          error: msg,
          again: false,
        })
      }
      return
    }
    // A bare 2xx without a JSON answer: the answer was lost, so its fate is unknown.
    finishFailure(rec, {
      state: "unknown",
      why: LOST,
      error: "The server gave an unexpected answer.",
      again: false,
    })
  }

  function finishFailure(rec: SendRecord, failure: Failure): void {
    const lostOrUnknown = failure.state === "unknown"
    if (lostOrUnknown && rec.itemId) {
      // Its own item already came: it was sent after all.
      rec.state = "taken"
      rec.why = ""
      rec.error = undefined
      rec.again = false
      finishRecord(rec)
      emit()
      flushQueue(agentKeyOf(rec.target))
      return
    }
    rec.state = failure.state
    rec.why = failure.why
    rec.error = failure.error
    rec.again = failure.again
    rec.maybe = failure.maybe === true
    rec.said = ""
    rec.landed = false
    rec.itemId = undefined

    const agent = agentKeyOf(rec.target)
    for (const s of state.sends) {
      if (s === rec || agentKeyOf(s.target) !== agent || s.state !== "waiting") continue
      if (s.again) {
        s.state = "unknown"
        s.why = LOST
      } else {
        s.state = "refused"
        s.why = BEHIND
      }
      s.maybe = false
      s.error = undefined
      s.said = ""
      s.itemId = undefined
      s.landed = false
      finishRecord(s)
    }
    finishRecord(rec)
    const currentKey = state.target ? targetKey(state.target) : ""
    if (currentKey !== targetKey(rec.target)) {
      say(rec.target.id + ": " + rec.why, true)
    }
    emit()
  }

  function enqueue(
    kind: SendKind,
    target: Target,
    raw: string,
    text: string,
    extra?: { now?: boolean; others?: number; promptId?: string; ask?: string },
  ): Promise<void> {
    const t = copyTarget(target)
    const destKey = sendDestKey(t)
    const rec: SendRecord = {
      id: ++sendNo,
      uid: newSendId(),
      kind,
      target: t,
      text,
      raw,
      at: Date.now(),
      state: "waiting",
      why: "",
      said: "",
      again: false,
    }
    if (extra) {
      if (extra.now) rec.now = true
      if (extra.others !== undefined) rec.others = extra.others
      if (extra.promptId !== undefined) rec.promptId = extra.promptId
      if (extra.ask !== undefined) rec.ask = extra.ask
    }
    const meta: SendMeta = {
      attempt: 0,
      before: new Set<string>(seenFor(destKey)),
      destKey,
      fromKey: targetKey(t),
    }
    metaById.set(rec.id, meta)
    state.sends.push(rec)
    pruneSends()
    const promise = waitForRecord(rec.id)
    emit()
    flushQueue(agentKeyOf(t))
    return promise
  }

  function refuseSend(message: string): Promise<void> {
    state.error = message
    say(message, true)
    emit()
    return Promise.resolve()
  }

  function tellRefusal(target: Target | undefined): string | null {
    if (!target || !state.item || !state.writable) {
      return "It isn't running: there's nothing to type to."
    }
    if (state.prompt && state.prompt.who === expectedWho(target, state.item)) {
      return "Answer the card above first."
    }
    return null
  }

  function clearDraftFor(t: Target): void {
    const key = targetKey(t)
    drafts.set(key, "")
    if (state.target && targetKey(state.target) === key) state.draft = ""
  }

  function send(raw: string, opts?: { now?: boolean }): Promise<void> {
    if (disposed) return Promise.resolve()
    const target = state.target
    const source = typeof raw === "string" ? raw : state.draft
    const text = lineText(source)
    if (!text) return Promise.resolve()
    const refusal = tellRefusal(target)
    if (refusal || !target) return refuseSend(refusal || "It isn't running: there's nothing to type to.")
    const clear = typeof raw !== "string" || raw === state.draft
    if (clear) clearDraftFor(target)
    state.error = ""
    const now = !!(opts && opts.now === true)
    return enqueue("tell", target, source, text, now ? { now: true } : undefined)
  }

  function sendReply(): Promise<void> {
    if (disposed) return Promise.resolve()
    const target = state.target
    const raw = state.draft
    const text = lineText(raw)
    if (!text) return Promise.resolve()
    if (!target || !state.item || !state.writable) {
      return refuseSend("It isn't running: there's nothing to type to.")
    }
    if (!state.ask) {
      return refuseSend("The coordinator's question is gone: nothing was sent.")
    }
    const askWhy = state.ask.why
    clearDraftFor(target)
    state.error = ""
    return enqueue("reply", target, raw, text, { ask: askWhy })
  }

  function sendQueuedNow(item: ChatItem): Promise<void> {
    if (disposed) return Promise.resolve()
    const target = state.target
    const chat = state.chat
    if (!target || !state.item || !state.writable || !chat || chat.status !== "ok") {
      return refuseSend("It isn't running: there's nothing to type to.")
    }
    if (target.who === "reviewer") {
      return refuseSend("Send now isn't available in a reviewer's chat.")
    }
    const queued = chat.items.filter((i) => i.kind === "queued" && !i.gone)
    if (!queued.length) return Promise.resolve()
    if (!item || item.kind !== "queued") return Promise.resolve()
    if (!queued.some((i) => i.id === item.id)) return refuseSend("That message isn't queued now.")
    const text = itemText(item)
    if (!text.trim()) return Promise.resolve()
    const others = Math.max(0, queued.length - 1)
    state.error = ""
    return enqueue("now", target, text, text, { now: true, others })
  }

  function sendNowAll(): Promise<void> {
    if (disposed) return Promise.resolve()
    const chat = state.chat
    if (!chat || chat.status !== "ok" || !state.target) return Promise.resolve()
    const queued = chat.items.filter((i) => i.kind === "queued" && !i.gone)
    if (!queued.length) return Promise.resolve()
    return sendQueuedNow(queued[queued.length - 1])
  }

  function retry(id: number): Promise<void> {
    if (disposed) return Promise.resolve()
    const idx = state.sends.findIndex((s) => s.id === id)
    if (idx < 0) return Promise.resolve()
    const rec = state.sends[idx]
    if (rec.state !== "refused" && rec.state !== "unknown") return Promise.resolve()

    const keepUid = rec.state === "unknown" && rec.maybe !== true && !!rec.uid
    const meta = metaOf(rec)
    if (!keepUid) {
      // A final refusal, or a server answer that may have typed it, is final under its
      // ID: Retry is a new send with a new ID (web/src/page/sends.js sendAgain).
      rec.uid = newSendId()
      rec.at = Date.now()
      meta.before = new Set<string>(seenFor(meta.destKey))
    }
    // Only an answer that never came keeps its ID, so it can't be typed twice.
    rec.again = keepUid
    rec.maybe = false
    meta.attempt = 0
    rec.state = "waiting"
    rec.why = ""
    rec.error = undefined
    rec.said = ""
    rec.itemId = undefined
    rec.landed = false

    // Retry goes again as the last one sent.
    state.sends.splice(idx, 1)
    state.sends.push(rec)
    const promise = waitForRecord(rec.id)
    emit()
    flushQueue(agentKeyOf(rec.target))
    return promise
  }

  function edit(id: number): string | null {
    if (disposed) return null
    const idx = state.sends.findIndex((s) => s.id === id)
    if (idx < 0) return null
    const rec = state.sends[idx]
    if (rec.state !== "refused" && rec.state !== "unknown") return null
    state.sends.splice(idx, 1)
    metaById.delete(rec.id)
    emit()
    return typeof rec.raw === "string" ? rec.raw : ""
  }

  // ----- prompt answers -----

  function answer(key: string): Promise<void> {
    if (disposed) return Promise.resolve()
    const p = state.prompt
    if (!p) return Promise.resolve()
    if (state.promptSending || state.promptSentKey) return Promise.resolve()
    const norm = validAnswerKey(p, key)
    if (!norm) {
      state.promptRefused = "Choose one of the options on the card."
      emit()
      return Promise.resolve()
    }
    const target = state.target
    if (!target) return Promise.resolve()

    const pid = p.id
    const gen = selectionGen
    const seq = ++answerSeq
    const t = copyTarget(target)
    state.promptSending = true
    state.promptRefused = ""
    emit()

    return (async () => {
      let out: unknown
      let err: unknown
      let threw = false
      try {
        out = await bridge.post(actUrl(t, "answer"), { key: norm, prompt: pid })
      } catch (e) {
        threw = true
        err = e
      }
      if (disposed || gen !== selectionGen || seq !== answerSeq) return
      if (!state.prompt || state.prompt.id !== pid || !sameTarget(state.target, t)) {
        state.promptSending = false
        emit()
        return
      }
      state.promptSending = false
      if (!threw && payloadOk(out)) {
        state.promptSentKey = norm
        state.promptRefused = ""
      } else {
        const msg = threw
          ? readableError(err, "answer") || "It wasn't pressed."
          : answerFailure(out)
        state.promptRefused = msg
        say(msg, true)
      }
      emit()
    })()
  }

  function choose(key: string): void {
    if (disposed) return
    const p = state.prompt
    if (!p || !p.several) return
    if (state.promptSending || state.promptSentKey) return
    const k = typeof key === "string" ? key : ""
    if (!p.options.some((o) => o.key === k)) return
    const next = new Set(state.chosen)
    if (next.has(k)) next.delete(k)
    else next.add(k)
    state.chosen = p.options.map((o) => o.key).filter((ok) => next.has(ok))
    emit()
  }

  function submitSeveral(): Promise<void> {
    if (disposed) return Promise.resolve()
    const p = state.prompt
    if (!p || !p.several) return Promise.resolve()
    if (state.promptSending || state.promptSentKey) return Promise.resolve()
    const keys = p.options.map((o) => o.key).filter((k) => state.chosen.indexOf(k) >= 0)
    if (!keys.length) {
      state.promptRefused = "Check one or more, then Submit."
      emit()
      return Promise.resolve()
    }
    return answer(keys.join(","))
  }

  // ----- navigation -----

  function select(target: Target): void {
    if (disposed) return
    const t = normalizeTarget(target)
    if (t) {
      try {
        bridge.select(copyTarget(t))
      } catch {
        // Even if M1 refused, apply what the caller asked to show.
      }
    }
    if (!sameTarget(state.target, t)) applySelection(t)
  }

  function openReview(): void {
    if (disposed) return
    const b = bridge as unknown as {
      openReview?: () => void
      openPanel?: (id: string) => void
    }
    if (typeof b.openReview === "function") {
      b.openReview()
      return
    }
    if (typeof b.openPanel === "function") {
      b.openPanel("review")
      return
    }
    const h = hooks as unknown as {
      openReview?: () => void
      openPanel?: (id: string) => void
    }
    if (h && typeof h.openReview === "function") {
      h.openReview()
      return
    }
    if (h && typeof h.openPanel === "function") {
      h.openPanel("review")
    }
  }

  function openWeb(): void {
    if (disposed) return
    if (state.target) bridge.openWeb(copyTarget(state.target))
    else bridge.openWeb()
  }

  // ----- lifecycle and initial selection -----

  const offSelection = bridge.onSelection((target: Target | undefined) => {
    if (disposed) return
    handleSelection(target)
  }) as unknown
  const offFleet = bridge.onFleet(() => {
    if (disposed) return
    updateFromFleet()
  }) as unknown

  const initial = normalizeTarget(bridge.current())
  if (initial) handleSelection(initial)

  const actions: ChatActions = {
    refresh,
    loadEarlier,
    setDraft(text: string): void {
      if (disposed) return
      const t = state.target
      if (!t) return
      const value = typeof text === "string" ? text : String(text === undefined || text === null ? "" : text)
      drafts.set(targetKey(t), value)
      if (state.draft !== value) {
        state.draft = value
        emit()
      }
    },
    send,
    sendReply,
    sendNowAll,
    answer,
    choose,
    submitSeveral,
    retry,
    edit,
    sendQueuedNow,
    select,
    openReview,
    openWeb,
  }

  return {
    getState(): ChatState {
      if (!cached) cached = snapshot()
      return cached
    },
    subscribe(fn: () => void): () => void {
      if (typeof fn !== "function") return () => {}
      listeners.add(fn)
      return () => {
        listeners.delete(fn)
      }
    },
    actions,
    dispose(): void {
      if (disposed) return
      disposed = true
      selectionGen++
      chatToken++
      promptToken++
      answerSeq++
      chatLoadSeq++
      for (const stop of Array.from(timers)) {
        try {
          stop()
        } catch {
          // ignore
        }
      }
      timers.clear()
      for (const s of state.sends) {
        const meta = metaById.get(s.id)
        if (meta && meta.resolve) {
          const resolve = meta.resolve
          meta.resolve = undefined
          try {
            resolve()
          } catch {
            // ignore
          }
        }
      }
      if (typeof offSelection === "function") {
        try {
          ;(offSelection as () => void)()
        } catch {
          // ignore
        }
      }
      if (typeof offFleet === "function") {
        try {
          ;(offFleet as () => void)()
        } catch {
          // ignore
        }
      }
      listeners.clear()
      cached = null
    },
  }
}
