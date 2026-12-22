import type { Bridge, Item, Target } from "./shared"
import type { ChatItem, ChatState, SendKind, SendRecord } from "./chat-wire-types"
import { BEHIND, LOST } from "./chat-wire-types"
import {
  copyTarget,
  errMessage,
  httpErrorInfo,
  itemText,
  isCoordinatorId,
  lineText,
  localRefusal,
  newSendId,
  payloadRecord,
  refusalWhy,
  unknownWhy,
} from "./chat-wire-parse"

export type SendHost = {
  bridge: Bridge
  state: ChatState
  timeoutMs: number
  schedule: (fn: () => void, ms: number) => () => void
  getSeen: (key: string) => Set<string>
  emit: () => void
  say: (message: string, bad?: boolean) => void
  clearDraft: (target: Target) => void
  expectedWho: (target: Target | undefined, item: Item | undefined) => string
}

export type SendEngine = {
  reconcileSends(chatKey: string): void
  noteEarlierItems(chatKey: string, items: readonly ChatItem[]): void
  send(raw: string, opts?: { now?: boolean }): Promise<void>
  sendReply(): Promise<void>
  sendQueuedNow(item: ChatItem): Promise<void>
  sendNowAll(): Promise<void>
  retry(id: number): Promise<void>
  edit(id: number): string | null
  pruneReplies(t: Target, ask: { why: string } | null): void
  dispose(): void
}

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

export function createSendEngine(host: SendHost): SendEngine {
  const { bridge, state, schedule, timeoutMs } = host
  let disposed = false
  let sendNo = 0
  const metaById = new Map<number, SendMeta>()
  const timers = new Set<() => void>()

  function say(message: string, bad?: boolean): void {
    host.say(message, bad)
  }

  function emit(): void {
    host.emit()
  }

  function seenFor(key: string): Set<string> {
    return host.getSeen(key)
  }

  function clearDraftFor(t: Target): void {
    host.clearDraft(t)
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

  function actUrl(target: Target, action: string): string {
    return bridge.path("act", target) + "/" + action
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

  function pruneReplies(t: Target, ask: { why: string } | null): void {
    state.sends = state.sends.filter((s) => {
      if (s.kind !== "reply" || s.state !== "taken") return true
      if (s.target.repo !== t.repo || s.target.id !== t.id) return true
      const drop = !ask || (s.ask !== undefined && s.ask !== ask.why)
      if (drop) metaById.delete(s.id)
      return !drop
    })
  }

  function noteEarlierItems(chatKey: string, items: readonly ChatItem[]): void {
    for (const s of state.sends) {
      const meta = metaById.get(s.id)
      if (!meta || meta.destKey !== chatKey) continue
      for (const it of items) meta.before.add(it.id)
    }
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
      } else if (rec.again && info && !info.detail) {
        // A bare refusal (a 403 before any route) says nothing of the send this one repeats:
        // its ID stays, or the next Retry could type it twice (web/src/page/sends.js answered).
        finishFailure(rec, { state: "unknown", why: LOST, error: msg, again: false })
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
    if (state.prompt && state.prompt.who === host.expectedWho(target, state.item)) {
      return "Answer the card above first."
    }
    return null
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



  function dispose(): void {
    if (disposed) return
    disposed = true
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
  }

  return {
    reconcileSends,
    noteEarlierItems,
    send,
    sendReply,
    sendQueuedNow,
    sendNowAll,
    retry,
    edit,
    pruneReplies,
    dispose,
  }
}
