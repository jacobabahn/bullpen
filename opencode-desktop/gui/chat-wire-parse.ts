import type { Target } from "./shared"
import type {
  ChatAgent,
  ChatItem,
  ChatItemPart,
  ChatPage,
  ChatQuestion,
  ChatQuestionOption,
  ChatToolCall,
  PromptCard,
  PromptOption,
  SendRecord,
} from "./chat-wire-types"

// ---------------------------------------------------------------------------
// // Small pure helpers
// ---------------------------------------------------------------------------

export function isRecord(v: unknown): v is Record<string, unknown> {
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

export function isCoordinatorId(id: string): boolean {
  return /^c\d+$/.test(id)
}

export function copyTarget(t: Target): Target {
  return { repo: t.repo, id: t.id, who: t.who }
}

export function sameTarget(a: Target | undefined | null, b: Target | undefined | null): boolean {
  if (!a || !b) return !a && !b
  return a.repo === b.repo && a.id === b.id && a.who === b.who
}

export function normalizeTarget(raw: unknown): Target | undefined {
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

export function validAnswerKey(p: PromptCard, rawKey: unknown): string | null {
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

export function initChosen(p: PromptCard): string[] {
  if (!p.several) return []
  const checked = new Set(p.checked)
  return p.options.map((o) => o.key).filter((k) => checked.has(k))
}

export function filterChosen(p: PromptCard, chosen: string[]): string[] {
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

export function upperFirst(s: string): string {
  return s ? s.charAt(0).toUpperCase() + s.slice(1) : s
}

function cleanSentence(s: string): string {
  return s.trim().replace(/[.\s]+$/, "")
}

export function refusalWhy(error: string): string {
  const detail = cleanSentence(error || "it wasn't sent")
  if (/nothing was sent/i.test(detail)) return upperFirst(detail) + "."
  return "Not sent: " + detail + "."
}

export function unknownWhy(error: string): string {
  const detail = cleanSentence(error || "") || "the server isn't sure"
  return (
    "It may have been sent all the same: " +
    detail +
    ". Look in its pane first: Retry sends it again."
  )
}

export function errMessage(err: unknown): string {
  if (err instanceof Error && typeof err.message === "string") return err.message.trim()
  if (typeof err === "string") return err.trim()
  return ""
}

/** M1's transport reports HTTP status as "Bullpen request failed (HTTP NNN): detail". */
export function httpErrorInfo(err: unknown): { status: number; detail: string } | null {
  const m = errMessage(err)
  const found = /\(HTTP\s+(\d{3})\)(?:\s*:\s*([\s\S]*))?/i.exec(m)
  if (!found) return null
  const status = Number(found[1])
  if (!Number.isFinite(status) || status <= 0) return null
  return { status, detail: (found[2] || "").trim() }
}

/** Errors raised before any request leaves the bridge: definitely nothing was sent. */
export function localRefusal(err: unknown): string | null {
  const m = errMessage(err)
  if (/^Invalid Bullpen API path/i.test(m)) return m
  if (/^Invalid Bullpen POST body/i.test(m)) return m
  if (/^(?:Invalid Bullpen origin option|Bullpen origin is not configured)/i.test(m)) return m
  return null
}

export function readableError(err: unknown, context: "chat" | "earlier" | "prompt" | "answer"): string {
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

export function payloadRecord(out: unknown): Record<string, unknown> | null {
  return isRecord(out) ? out : null
}

export function payloadOk(out: unknown): boolean {
  const p = payloadRecord(out)
  return !!p && p.ok === true
}

export function answerFailure(out: unknown): string {
  const p = payloadRecord(out)
  if (p && typeof p.error === "string" && p.error.trim()) return p.error.trim()
  return "It wasn't pressed."
}

export function defaultSchedule(fn: () => void, ms: number): () => void {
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
