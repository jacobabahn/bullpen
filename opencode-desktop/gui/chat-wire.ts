import type { Bridge, Item, Target } from "./shared"
import type {
  ChatActions,
  ChatController,
  ChatHooks,
  ChatItem,
  ChatPage,
  ChatState,
  PromptCard,
  SendRecord,
} from "./chat-wire-types"
import { ANSWER_TIMEOUT_MS, BEHIND, LOST } from "./chat-wire-types"
import {
  answerFailure,
  copyTarget,
  defaultSchedule,
  errMessage,
  filterChosen,
  initChosen,
  isCoordinatorId,
  isRecord,
  normalizeTarget,
  parseChat,
  parsePrompt,
  payloadOk,
  readableError,
  sameTarget,
  validAnswerKey,
} from "./chat-wire-parse"
import { IDLE_TICKS, isLive, joinPage, limitHistory } from "./chat-wire-refresh"
import { createSendEngine } from "./chat-wire-send"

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
  let selectionGen = 0
  let chatToken = 0
  let promptToken = 0
  let answerSeq = 0
  let chatLoadSeq = 0
  // Quiet reads: the token each went with (still the newest: it's on its way), the last page
  // as it came, and whether a closed chat has been read since it closed.
  let quietChat = 0
  let quietPrompt = 0
  let lastPage = ""
  let settled = false
  let idleTicks = 0
  let wasHidden = false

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

  function clearDraftFor(t: Target): void {
    const key = targetKey(t)
    drafts.set(key, "")
    if (state.target && targetKey(state.target) === key) state.draft = ""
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

  function updateFromFleet(): void {
    if (disposed) return
    const t = state.target
    if (!t) return
    const facts = () => JSON.stringify([state.item, state.coordinator, state.writable, state.ask])
    const before = facts()
    const sends = state.sends.length
    const item = findItem(t)
    state.item = item
    state.coordinator = isCoordinator(t, item)
    state.writable = isWritable(item)
    state.ask = readAsk(item)
    sendEngine.pruneReplies(t, state.ask)
    const changed = facts() !== before
    if (changed || state.sends.length !== sends) emit()
    sync(changed)
  }

  function isVisible(): boolean {
    if (!hooks || typeof hooks.visible !== "function") return true
    try {
      return hooks.visible() !== false
    } catch {
      return true
    }
  }

  /**
   * Read the shown chat and its prompt again, quietly. Each fleet snapshot calls this, so it
   * has the shell's polling, its backoff and its end; one read of each is on its way at most.
   */
  function sync(now: boolean): void {
    const { target, item, chat } = state
    if (disposed || !target || !item || !chat) return
    if (!isVisible()) {
      wasHidden = true
      return
    }
    const soon = now || wasHidden || isLive(item, state.sends, Date.now())
    wasHidden = false
    idleTicks = soon ? 0 : (idleTicks + 1) % IDLE_TICKS

    const failed = chat.status === "error" || !!chat.stale
    const reading =
      chat.status === "loading" || !!chat.refreshing || !!chat.loadingEarlier || quietChat === chatToken
    if (!reading && (failed || ((state.writable || !settled) && idleTicks === 0))) {
      void loadChat(target, selectionGen, false, true)
    }
    // Reading a prompt runs a command on the server: only while there's one, or one is shown.
    const asking = !!item.atPrompt || !!state.prompt || !!state.promptError
    if (asking && !state.promptLoading && !state.promptSending && quietPrompt !== promptToken) {
      void loadPrompt(target, selectionGen, true)
    }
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
    lastPage = ""
    settled = false
    idleTicks = 0

    state.target = t
    state.item = findItem(t)
    state.coordinator = isCoordinator(t, state.item)
    state.writable = isWritable(state.item)
    state.ask = readAsk(state.item)
    if (t) sendEngine.pruneReplies(t, state.ask)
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

  async function loadChat(target: Target, gen: number, manual: boolean, quiet = false): Promise<void> {
    if (disposed || gen !== selectionGen) return
    const t = copyTarget(target)
    const key = targetKey(t)
    const token = ++chatToken
    const seq = quiet ? chatLoadSeq : ++chatLoadSeq
    const chat = state.chat
    if (!chat || chat.key !== key) return
    if (quiet) quietChat = token
    const closed = !!state.item && !state.writable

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
      settled = closed
      if (quiet) quietChat = 0
      const came = JSON.stringify(raw)
      if (quiet && came === lastPage && chat.status === "ok" && !chat.stale) return
      lastPage = came
      const page = parseChat(raw)
      const joined = quiet ? joinPage(chat, page) : { items: page.items, more: page.more, paged: false }
      const saidOfChat = !quiet || state.error === chat.error
      chat.status = "ok"
      chat.items = joined.items
      chat.more = joined.more
      chat.paged = joined.paged
      limitHistory(chat)
      chat.source = page.source
      chat.transcript = page.transcript
      chat.why = page.why
      chat.error = undefined
      chat.refreshing = false
      chat.stale = false
      chat.loadingEarlier = false
      chat.earlierError = undefined
      const seen = seenFor(key)
      for (const it of page.items) seen.add(it.id)
      sendEngine.reconcileSends(key)
      if (saidOfChat) state.error = state.promptError || ""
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
      if (quiet) {
        quietChat = 0
        if (chat.error === msg && (chat.stale || chat.status === "error")) return
        chat.error = msg
        if (chat.status === "ok") chat.stale = true
        emit()
        return
      }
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
    if (chat.loadingEarlier || chat.historyFull) return
    // A quiet read on its way would replace the items these go before: the next one will do.
    if (quietChat === chatToken) chatToken++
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
      for (const it of page.items) seen.add(it.id)
      sendEngine.noteEarlierItems(key, page.items)
      chat.items = fresh.concat(chat.items)
      chat.more = page.more
      chat.paged = true
      limitHistory(chat)
      chat.loadingEarlier = false
      chat.earlierError = undefined
      sendEngine.reconcileSends(key)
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

  async function loadPrompt(target: Target, gen: number, quiet = false): Promise<void> {
    if (disposed || gen !== selectionGen) return
    const t = copyTarget(target)
    const token = ++promptToken
    if (quiet) {
      quietPrompt = token
    } else {
      state.promptLoading = true
      refreshFlags()
      emit()
    }
    const facts = () =>
      JSON.stringify([
        state.prompt, state.promptLoading, state.promptError, state.promptSending,
        state.promptSentKey, state.promptRefused, state.chosen, state.error,
      ])

    try {
      const raw = await bridge.get(promptUrl(t))
      if (disposed || gen !== selectionGen || token !== promptToken || !sameTarget(state.target, t)) {
        return
      }
      if (quiet) quietPrompt = 0
      const before = facts()
      const saidOfPrompt = !quiet || (!!state.promptError && state.error === state.promptError)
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
      if (saidOfPrompt) state.error = (state.chat && state.chat.error) || ""
      refreshFlags()
      if (!quiet || facts() !== before) emit()
    } catch (err) {
      if (disposed || gen !== selectionGen || token !== promptToken || !sameTarget(state.target, t)) {
        return
      }
      if (quiet) {
        quietPrompt = 0 // what's shown stays: an answer names its prompt, and the next read is soon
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

  const sendEngine = createSendEngine({
    bridge,
    state,
    timeoutMs,
    schedule,
    getSeen: seenFor,
    emit,
    say,
    clearDraft: clearDraftFor,
    expectedWho,
  })
  const { send, sendReply, sendQueuedNow, sendNowAll, retry, edit } = sendEngine

  // ----- prompt answers -----

  /** Is the card pressed the one there now? One that came in its place isn't answered by it. */
  function isShown(p: PromptCard, pressed: string | undefined): boolean {
    if (pressed === undefined || pressed === p.id) return true
    state.promptRefused = "The prompt changed: nothing was pressed."
    emit()
    return false
  }

  function answer(key: string, pressed?: string): Promise<void> {
    if (disposed) return Promise.resolve()
    const p = state.prompt
    if (!p || !isShown(p, pressed)) return Promise.resolve()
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

  function choose(key: string, pressed?: string): void {
    if (disposed) return
    const p = state.prompt
    if (!p || !isShown(p, pressed) || !p.several) return
    if (state.promptSending || state.promptSentKey) return
    const k = typeof key === "string" ? key : ""
    if (!p.options.some((o) => o.key === k)) return
    const next = new Set(state.chosen)
    if (next.has(k)) next.delete(k)
    else next.add(k)
    state.chosen = p.options.map((o) => o.key).filter((ok) => next.has(ok))
    emit()
  }

  function submitSeveral(pressed?: string): Promise<void> {
    if (disposed) return Promise.resolve()
    const p = state.prompt
    if (!p || !isShown(p, pressed) || !p.several) return Promise.resolve()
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
    sync: () => sync(true),
    dispose(): void {
      if (disposed) return
      disposed = true
      selectionGen++
      chatToken++
      promptToken++
      answerSeq++
      chatLoadSeq++
      sendEngine.dispose()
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

export type {
  ChatAgent,
  ChatActions,
  ChatController,
  ChatHooks,
  ChatItem,
  ChatItemPart,
  ChatItemRaw,
  ChatPage,
  ChatQuestion,
  ChatQuestionOption,
  ChatState,
  ChatToolCall,
  PromptCard,
  PromptOption,
  SendKind,
  SendRecord,
  SendState,
} from "./chat-wire-types"
export { ANSWER_TIMEOUT_MS, BEHIND, LOST } from "./chat-wire-types"
export {
  htmlToText,
  isSendId,
  itemText,
  lineText,
  newSendId,
  parseChat,
  parsePrompt,
  visibleSends,
} from "./chat-wire-parse"
