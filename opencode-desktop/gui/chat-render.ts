import ui from "@opencode/ui"
import type { ChatItem, ChatActions, ChatState, PromptCard, SendRecord } from "./chat-wire"
import type { Target } from "./shared"

// Presentation only: the renderer reads state, keeps no mutable state and never
// touches the network, timers, storage or the DOM. Every action goes through
// the ChatActions handed in by chat.ts, and every text node is plain text.

export const MAX_RENDERED_ITEMS = 200
export const MAX_TOOL_CALLS = 50
export const MAX_QUESTION_COUNT = 20
export const MAX_OPTION_COUNT = 20
const MAX_TEXT_CHARS = 20000
const MAX_CALL_TEXT = 4000
const MAX_ASKED_LINES = 30

const NOW_DOES =
  "Send now cuts short what it's writing or reading; a command it's running goes on in the background."

function bind(view: View, fn: (event: UiEvent) => unknown): UiHandler {
  const wrapped = view && typeof view.Handler === "function" ? view.Handler(fn as unknown as UiHandler) : fn
  return wrapped as UiHandler
}

function toText(value: unknown, fallback = ""): string {
  if (typeof value === "string") return value
  if (typeof value === "number" || typeof value === "boolean") return String(value)
  return fallback
}

function clip(text: string, max: number): string {
  if (typeof text !== "string") return ""
  if (text.length <= max) return text
  return text.slice(0, max) + "…"
}

function upperFirst(text: string): string {
  return text ? text.charAt(0).toUpperCase() + text.slice(1) : text
}

function sentence(text: string): string {
  const t = text.trim()
  if (!t) return ""
  const s = upperFirst(t)
  return /[.!?…]$/.test(s) ? s : s + "."
}

export function clock(at: unknown): string {
  if (typeof at !== "number" || !isFinite(at)) return ""
  const d = new Date(at)
  if (isNaN(d.getTime())) return ""
  const hh = String(d.getHours()).padStart(2, "0")
  const mm = String(d.getMinutes()).padStart(2, "0")
  return hh + ":" + mm
}

function formatDuration(ms: unknown): string {
  if (typeof ms !== "number" || !isFinite(ms) || ms < 1000) return ""
  const total = Math.round(ms / 1000)
  if (total < 60) return total + "s"
  const m = Math.floor(total / 60)
  const s = total % 60
  return s ? m + "m " + s + "s" : m + "m"
}

function textLines(value: unknown, props: UiTextProps, keyPrefix: string): UiNode[] {
  const full = clip(toText(value), MAX_TEXT_CHARS)
  if (!full) return []
  const lines = full.split(/\r?\n/)
  const out: UiNode[] = []
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].length ? lines[i] : " "
    out.push(ui.text(line, { ...props, key: keyPrefix + "-" + i }))
  }
  return out
}

function optionParts(raw: unknown): { label: string; description: string } {
  if (typeof raw === "string") return { label: raw, description: "" }
  if (raw && typeof raw === "object") {
    const o = raw as { label?: unknown; description?: unknown }
    return { label: toText(o.label), description: toText(o.description) }
  }
  return { label: toText(raw), description: "" }
}

function normalizePromptOption(raw: unknown, index: number): { key: string; label: string } {
  if (raw && typeof raw === "object") {
    const o = raw as { key?: unknown; label?: unknown }
    return { key: toText(o.key) || String(index + 1), label: toText(o.label) }
  }
  return { key: String(index + 1), label: toText(raw) }
}

function itemKey(item: ChatItem, suffix = ""): string {
  const id = item && typeof item === "object" ? toText((item as { id?: unknown }).id) : ""
  return "chat-item-" + (id || "item") + suffix
}

function itemParts(item: ChatItem, keyPrefix: string): UiNode[] {
  const rawParts = (item as { parts?: unknown }).parts
  const parts = Array.isArray(rawParts) ? rawParts : []
  if (parts.length) {
    const out: UiNode[] = []
    for (let i = 0; i < parts.length; i++) {
      const raw = parts[i]
      if (!raw || typeof raw !== "object") continue
      const p = raw as { text?: unknown; pasted?: unknown; lines?: unknown }
      if (typeof p.pasted === "string") {
        const pasted = p.pasted
        const lineCount =
          typeof p.lines === "number" && isFinite(p.lines)
            ? Math.max(0, Math.floor(p.lines))
            : pasted.split(/\r?\n/).length
        const first = clip(pasted.split(/\r?\n/)[0] || "", 200)
        out.push(
          ui.col(
            {
              key: keyPrefix + "-part-" + i,
              gap: 2,
              fill: "bg-weak",
              border: "border-weak",
              radius: 6,
              px: 8,
              py: 6,
              w: "full",
            },
            [
              ui.text("Pasted text, " + lineCount + " " + (lineCount === 1 ? "line" : "lines"), {
                key: keyPrefix + "-part-" + i + "-label",
                size: 12,
                weight: "medium",
                color: "text-weak",
              }),
              ...(first
                ? [
                    ui.text(first, {
                      key: keyPrefix + "-part-" + i + "-first",
                      size: 12,
                      color: "text-weak",
                      selectable: true,
                    }),
                  ]
                : []),
            ],
          ),
        )
      } else {
        out.push(
          ...textLines(
            p.text,
            { size: 13, color: "text-base", selectable: true },
            keyPrefix + "-part-" + i + "-line",
          ),
        )
      }
    }
    if (out.length) return out
  }
  return textLines(item.text, { size: 13, color: "text-base", selectable: true }, keyPrefix + "-text")
}

function metaRow(label: string, at: unknown, key: string): UiNode {
  const time = clock(at)
  return ui.row(
    { key: key + "-meta", gap: 6, align: "center", wrap: true },
    [
      ui.text(label, {
        key: key + "-who",
        size: 11,
        weight: "semibold",
        color: "text-weak",
      }),
      ...(time
        ? [
            ui.text(time, {
              key: key + "-at",
              size: 11,
              color: "text-weaker",
              tabular: true,
            }),
          ]
        : []),
    ],
  )
}

function bubble(
  item: ChatItem,
  key: string,
  label: string,
  fill: UiBoxProps["fill"],
  border: UiBoxProps["border"] = "border-weak",
): UiNode {
  return ui.col({ key, gap: 3, w: "full" }, [
    metaRow(label, item.at, key),
    ui.box(
      {
        key: key + "-bubble",
        fill,
        border,
        radius: 8,
        px: 10,
        py: 8,
        gap: 4,
        w: "full",
        color: "text-base",
      },
      itemParts(item, key + "-b"),
    ),
  ])
}

function briefNode(item: ChatItem, key: string): UiNode {
  const file = toText((item as { file?: unknown }).file)
  const time = clock(item.at)
  return ui.row({ key, gap: 6, align: "center", wrap: true, w: "full" }, [
    ui.text(file ? "Started from its brief" : "Started by bullpen", {
      key: key + "-title",
      size: 12,
      color: "text-weak",
    }),
    ...(file
      ? [
          ui.text(clip(file, 1000), {
            key: key + "-file",
            size: 12,
            color: "text-weaker",
            mono: true,
            selectable: true,
          }),
        ]
      : []),
    ...(time
      ? [
          ui.text(time, {
            key: key + "-at",
            size: 11,
            color: "text-weaker",
            tabular: true,
          }),
        ]
      : []),
  ])
}

function callNode(raw: unknown, key: string): UiNode {
  const call = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {}
  const name = toText(call.name) || "Tool"
  const what = toText(call.what) || toText(call.doing)
  const state = toText(call.state)
  const failed = state === "failed" || state === "error"
  const done = state === "done" || state === "completed"
  let stateText = "… running"
  let stateColor: UiTextProps["color"] = "text-weak"
  if (failed) {
    stateText = "✗ failed"
    stateColor = "status-danger"
  } else if (done) {
    stateText = "✓ done"
    stateColor = "status-success"
  } else if (state && state !== "running") {
    stateText = "… " + state
  }
  const children: UiNode[] = [
    ui.row({ key: key + "-top", gap: 6, align: "center", wrap: true, w: "full" }, [
      ui.text(clip(name, 200), {
        key: key + "-name",
        size: 12,
        mono: true,
        weight: "medium",
        color: "text-strong",
      }),
      ...(what
        ? [
            ui.text(clip(what, 400), {
              key: key + "-what",
              size: 12,
              color: "text-weak",
              selectable: true,
              grow: 1,
            }),
          ]
        : []),
      ui.text(stateText, {
        key: key + "-state",
        size: 11,
        color: stateColor,
      }),
    ]),
  ]
  const error = toText(call.error)
  if (error) {
    children.push(
      ui.text(clip(error, MAX_CALL_TEXT), {
        key: key + "-error",
        size: 12,
        color: "status-danger",
        selectable: true,
      }),
    )
  }
  const tail = toText(call.tail)
  if (tail) {
    children.push(
      ui.text(clip(tail, MAX_CALL_TEXT), {
        key: key + "-tail",
        size: 11,
        mono: true,
        color: "text-weak",
        selectable: true,
      }),
    )
  }
  return ui.col({ key, gap: 2, pl: 4, w: "full" }, children)
}

function toolsNode(item: ChatItem, key: string): UiNode {
  const allCalls = Array.isArray(item.calls) ? item.calls : []
  const calls = allCalls.slice(0, MAX_TOOL_CALLS)
  const doing = toText(item.doing)
  const summary = toText(item.summary)
  const title = clip(doing || summary || "Used tools", 1000)
  const duration = formatDuration(item.ms)
  const head: UiNode[] = [
    ui.text(title || "Used tools", {
      key: key + "-title",
      size: 12,
      weight: "medium",
      color: "text-strong",
      selectable: true,
      grow: 1,
    }),
  ]
  if (doing) {
    head.push(
      ui.text("Working", {
        key: key + "-working",
        size: 11,
        color: "status-info",
      }),
    )
  }
  if (duration) {
    head.push(
      ui.text(duration, {
        key: key + "-dur",
        size: 11,
        color: "text-weaker",
        tabular: true,
      }),
    )
  }
  const children: UiNode[] = [ui.row({ key: key + "-head", gap: 6, align: "center", wrap: true, w: "full" }, head)]
  if (doing && summary && summary !== doing) {
    children.push(
      ui.text(clip(summary, 1000), {
        key: key + "-summary",
        size: 11,
        color: "text-weak",
        selectable: true,
      }),
    )
  }
  if (!calls.length && !doing && !summary) {
    children.push(
      ui.text("No tool calls recorded.", {
        key: key + "-none",
        size: 12,
        color: "text-weak",
      }),
    )
  }
  for (let i = 0; i < calls.length; i++) {
    children.push(callNode(calls[i], key + "-call-" + i))
  }
  if (allCalls.length > calls.length) {
    children.push(
      ui.text("… " + (allCalls.length - calls.length) + " more calls not shown", {
        key: key + "-more",
        size: 11,
        color: "text-weaker",
      }),
    )
  }
  return ui.box(
    {
      key,
      fill: "bg-weak",
      border: "border-weak",
      radius: 8,
      px: 10,
      py: 8,
      gap: 4,
      w: "full",
    },
    children,
  )
}

function questionNode(item: ChatItem, key: string): UiNode {
  const questions = Array.isArray(item.questions) ? item.questions : []
  const rawAnswers = (item as { answers?: unknown }).answers
  const answers =
    rawAnswers && typeof rawAnswers === "object" && !Array.isArray(rawAnswers)
      ? (rawAnswers as Record<string, unknown>)
      : null
  const errorText = toText((item as { error?: unknown }).error)
  const done = !!(answers || errorText)
  const time = clock(item.at)
  const children: UiNode[] = [
    ui.row({ key: key + "-head", gap: 6, align: "center", wrap: true }, [
      ui.text(errorText ? "Question failed" : done ? "Question answered" : "Question", {
        key: key + "-title",
        size: 12,
        weight: "semibold",
        color: "text-strong",
      }),
      ...(time
        ? [
            ui.text(time, {
              key: key + "-at",
              size: 11,
              color: "text-weaker",
              tabular: true,
            }),
          ]
        : []),
    ]),
  ]
  if (errorText) {
    children.push(
      ui.text(clip(errorText, 2000), {
        key: key + "-error",
        size: 12,
        color: "status-danger",
        selectable: true,
      }),
    )
  }
  if (!questions.length) {
    children.push(
      ui.text("Its question isn't available here.", {
        key: key + "-none",
        size: 12,
        color: "text-weak",
      }),
    )
  }
  const shown = questions.slice(0, MAX_QUESTION_COUNT)
  for (let j = 0; j < shown.length; j++) {
    const raw = shown[j]
    const q = raw && typeof raw === "object" ? (raw as Record<string, unknown>) : {}
    const header = toText(q.header) || "Question " + (j + 1)
    const question = toText(q.question)
    const options = Array.isArray(q.options) ? q.options : []
    const qChildren: UiNode[] = [
      ui.text(clip(header, 400), {
        key: key + "-q-" + j + "-header",
        size: 12,
        weight: "medium",
        color: "text-weak",
      }),
    ]
    if (question) {
      qChildren.push(
        ...textLines(
          clip(question, 4000),
          { size: 13, color: "text-base", selectable: true },
          key + "-q-" + j + "-text",
        ),
      )
    }
    const optsShown = options.slice(0, MAX_OPTION_COUNT)
    if (optsShown.length) {
      const optNodes: UiNode[] = []
      for (let oi = 0; oi < optsShown.length; oi++) {
        const opt = optionParts(optsShown[oi])
        const line = oi + 1 + ". " + (opt.label || "Option") + (opt.description ? " — " + opt.description : "")
        optNodes.push(
          ...textLines(
            clip(line, 2000),
            { size: 12, color: "text-weak", selectable: true },
            key + "-q-" + j + "-opt-" + oi,
          ),
        )
      }
      if (options.length > optsShown.length) {
        optNodes.push(
          ui.text("… " + (options.length - optsShown.length) + " more options not shown", {
            key: key + "-q-" + j + "-opt-more",
            size: 11,
            color: "text-weaker",
          }),
        )
      }
      qChildren.push(ui.col({ key: key + "-q-" + j + "-opts", gap: 2, pl: 8 }, optNodes))
    }
    if (answers) {
      const rawAnswer = Object.prototype.hasOwnProperty.call(answers, question) ? answers[question] : undefined
      const said = toText(rawAnswer)
      qChildren.push(
        ui.row({ key: key + "-q-" + j + "-ans", gap: 4, align: "start", wrap: true }, [
          ui.text("Answer:", {
            key: key + "-q-" + j + "-ans-label",
            size: 12,
            weight: "medium",
            color: "text-weak",
          }),
          ui.text(clip(said || "Not recorded", 4000), {
            key: key + "-q-" + j + "-ans-text",
            size: 12,
            color: said ? "text-base" : "text-weaker",
            selectable: true,
          }),
        ]),
      )
    } else if (!errorText && q.multiSelect) {
      qChildren.push(
        ui.text("Several can be chosen here: answer this one in its pane.", {
          key: key + "-q-" + j + "-several",
          size: 12,
          color: "status-warning",
        }),
      )
    }
    children.push(ui.col({ key: key + "-q-" + j, gap: 2, w: "full" }, qChildren))
  }
  if (questions.length > shown.length) {
    children.push(
      ui.text("… " + (questions.length - shown.length) + " more questions not shown", {
        key: key + "-q-more",
        size: 11,
        color: "text-weaker",
      }),
    )
  }
  return ui.box(
    {
      key,
      fill: "surface-1",
      border: "border-weak",
      radius: 8,
      px: 10,
      py: 8,
      gap: 6,
      w: "full",
    },
    children,
  )
}

function queuedBase(item: ChatItem, key: string): UiNode {
  const time = clock(item.at)
  return ui.col({ key, gap: 3, w: "full" }, [
    ui.row({ key: key + "-meta", gap: 6, align: "center", wrap: true }, [
      ui.text("Queued", {
        key: key + "-who",
        size: 11,
        weight: "semibold",
        color: "text-weak",
      }),
      ...(time
        ? [
            ui.text(time, {
              key: key + "-at",
              size: 11,
              color: "text-weaker",
              tabular: true,
            }),
          ]
        : []),
    ]),
    ui.box(
      {
        key: key + "-bubble",
        fill: "surface-1",
        border: "border-weak",
        radius: 8,
        px: 10,
        py: 8,
        gap: 4,
        w: "full",
        color: "text-base",
      },
      itemParts(item, key + "-b"),
    ),
    ui.text("Queued: it's taken in after the step it's on", {
      key: key + "-status",
      size: 11,
      color: "text-weak",
      selectable: true,
    }),
  ])
}

function buildChatItem(item: ChatItem, key: string): UiNode {
  if (!item || typeof item !== "object") {
    return ui.text("Unsupported chat item.", {
      key,
      size: 12,
      color: "text-weak",
    })
  }
  const kind = toText((item as { kind?: unknown }).kind)
  switch (kind) {
    case "brief":
      return briefNode(item, key)
    case "you":
      return bubble(item, key, "You", "accent-subtle", "border-weak")
    case "coordinator":
      return bubble(item, key, "Coordinator", "surface-1")
    case "chief":
      return bubble(item, key, "The chief", "surface-1")
    case "logged":
      return bubble(item, key, "Logged", "bg-weak")
    case "news":
      return bubble(item, key, "News", "bg-weak")
    case "said":
      return bubble(item, key, "Agent", "surface-1")
    case "queued":
      return queuedBase(item, key)
    case "tools":
      return toolsNode(item, key)
    case "question":
      return questionNode(item, key)
    case "worked":
    case "compacted":
    case "interrupted": {
      const fallback =
        kind === "worked" ? "Worked" : kind === "compacted" ? "Compacted the conversation" : "Interrupted"
      return ui.text(clip(toText(item.text) || fallback, MAX_TEXT_CHARS), {
        key,
        size: 12,
        color: "text-weak",
        selectable: true,
      })
    }
    case "error": {
      const children: UiNode[] = [
        ui.text(clip(toText(item.text) || "Something went wrong.", MAX_TEXT_CHARS), {
          key: key + "-text",
          size: 12,
          color: "status-danger",
          selectable: true,
        }),
      ]
      const time = clock(item.at)
      if (time) {
        children.push(
          ui.text(time, {
            key: key + "-at",
            size: 11,
            color: "text-weaker",
            tabular: true,
          }),
        )
      }
      return ui.box(
        {
          key,
          fill: "status-danger-bg",
          border: "border-weak",
          radius: 8,
          px: 10,
          py: 8,
          gap: 2,
          w: "full",
          role: "alert",
        },
        children,
      )
    }
    default: {
      const text = toText(item.text)
      const fallback = kind ? "[" + kind + "] " + text : text
      return ui.text(clip(fallback || "Unsupported chat item.", MAX_TEXT_CHARS), {
        key,
        size: 12,
        color: "text-weak",
        selectable: true,
      })
    }
  }
}

/** A single chat item, with no actions or host state: safe to call on its own. */
export function renderChatItem(item: ChatItem): UiNode {
  const key = itemKey(item)
  return buildChatItem(item, key)
}

function isCoordinator(state: ChatState): boolean {
  return !!(state && (state.coordinator || (state.item && state.item.kind === "coordinator")))
}

export function expectedPromptWho(state: ChatState): "worker" | "reviewer" | "coordinator" {
  if (isCoordinator(state)) return "coordinator"
  return state && state.target && state.target.who === "reviewer" ? "reviewer" : "worker"
}

export function chatTitle(state: ChatState): string {
  if (!state) return "Chat"
  const item = state.item
  const title = item && typeof item.title === "string" ? item.title.trim() : ""
  if (title) return title
  const target = state.target
  if (target && toText(target.id)) return toText(target.id)
  if (item && toText(item.id)) return toText(item.id)
  return "Chat"
}

export function visibleSends(sends: SendRecord[], state: ChatState): SendRecord[] {
  const target = state && state.target
  if (!target || !Array.isArray(sends)) return []
  const out: SendRecord[] = []
  for (const s of sends) {
    if (!s || typeof s !== "object" || !s.target) continue
    if (s.target.repo !== target.repo || s.target.id !== target.id) continue
    // The item in the chat takes the bubble's place once it has the words.
    if (s.itemId || s.landed === true) continue
    out.push(s)
  }
  return out
}

function sendStatus(s: SendRecord): string {
  switch (s.state) {
    case "waiting":
      return "Waiting: it goes after the one before it"
    case "going":
      return "On its way…"
    case "taken": {
      const said = toText(s.said)
      if (said && /^(sent|typed)\b/i.test(said)) return sentence(said)
      if (said) return sentence(said)
      return "Sent"
    }
    case "refused":
      return toText(s.why) || "It wasn't sent."
    case "unknown":
      return toText(s.why) || "It isn't known whether this was sent."
  }
  return ""
}

function sendNode(
  s: SendRecord,
  key: string,
  view: View,
  actions: ChatActions,
  state: ChatState,
  editor?: Editor,
): UiNode {
  const failed = s.state === "refused" || s.state === "unknown"
  const children: UiNode[] = [
    ui.box(
      {
        key: key + "-bubble",
        fill: failed ? "status-danger-bg" : "surface-1",
        border: failed ? "status-danger" : "border-weak",
        radius: 8,
        px: 10,
        py: 8,
        gap: 2,
        w: "full",
        color: "text-base",
      },
      textLines(s.text, { size: 13, color: "text-base", selectable: true }, key + "-text"),
    ),
    ui.text(sendStatus(s), {
      key: key + "-status",
      size: 11,
      color: failed ? "status-danger" : "text-weak",
      selectable: failed,
    }),
  ]
  if (failed) {
    children.push(
      ui.row({ key: key + "-actions", gap: 6, align: "center", wrap: true }, [
        ui.button({
          key: key + "-retry",
          text: "Retry",
          size: "small",
          variant: "outline",
          onPress: bind(view, () => actions.retry(s.id)),
        }),
        ui.button({
          key: key + "-edit",
          text: "Edit",
          size: "small",
          variant: "ghost",
          disabled: !state.writable,
          onPress: bind(view, () => {
            if (!state.writable) return
            const raw = actions.edit(s.id)
            if (typeof raw === "string") {
              // Edit puts the failed words back before what's typed since (docs/web.md).
              const current =
                editor && typeof editor.Text === "function" ? editor.Text() : toText(state.draft)
              const words = raw.trim()
              const sep = s.kind === "reply" ? " " : "\n"
              const combined = current.trim() ? words + sep + current : words
              actions.setDraft(combined)
              if (editor && typeof editor.SetText === "function") editor.SetText(combined)
              if (editor && typeof editor.Focus === "function") editor.Focus()
            }
            return raw
          }),
        }),
      ]),
    )
  }
  return ui.col({ key, gap: 3, w: "full" }, children)
}

function promptCardNode(
  state: ChatState,
  view: View,
  actions: ChatActions,
  key: string,
  prompt: PromptCard,
  target: Target | undefined,
): UiNode {
  const idText = toText(target && target.id) || "This agent"
  const rawAsked = Array.isArray(prompt.asked) ? prompt.asked : []
  const asked = rawAsked.map((line) => toText(line)).filter((line) => line.length > 0)
  const askedShown = asked.slice(0, MAX_ASKED_LINES)
  const rawOptions = Array.isArray(prompt.options) ? prompt.options : []
  const optionShown = rawOptions.slice(0, MAX_OPTION_COUNT).map((raw, i) => normalizePromptOption(raw, i))
  const sentKey = toText(state.promptSentKey)
  const busy = !!state.promptSending || !!sentKey
  const refused = toText(state.promptRefused)
  const children: UiNode[] = [
    ui.text(idText + " needs your answer", {
      key: key + "-title",
      size: 13,
      weight: "semibold",
      color: "text-strong",
      selectable: true,
    }),
  ]
  if (refused) {
    children.push(
      ui.text(refused.replace(/\.\s*$/, "") + ". This is the prompt there now.", {
        key: key + "-refused",
        size: 12,
        color: "status-danger",
        selectable: true,
      }),
    )
  }
  if (asked.length) {
    const askedChildren: UiNode[] = []
    for (let i = 0; i < askedShown.length; i++) {
      const line = askedShown[i]
      askedChildren.push(
        ...textLines(
          clip(line, MAX_CALL_TEXT),
          {
            size: 12,
            mono: i > 0,
            color: /^⚠/.test(line) ? "status-warning" : "text-base",
            selectable: true,
          },
          key + "-asked-" + i,
        ),
      )
    }
    if (asked.length > askedShown.length) {
      askedChildren.push(
        ui.text("… " + (asked.length - askedShown.length) + " more lines", {
          key: key + "-asked-more",
          size: 11,
          color: "text-weaker",
        }),
      )
    }
    children.push(
      ui.box(
        {
          key: key + "-asked",
          fill: "bg-weak",
          border: "border-weak",
          radius: 6,
          px: 8,
          py: 6,
          gap: 2,
          w: "full",
        },
        askedChildren,
      ),
    )
  }
  const question = toText(prompt.question)
  if (question) {
    children.push(
      ...textLines(
        clip(question, 8000),
        { size: 13, color: "text-base", selectable: true },
        key + "-question",
      ),
    )
  } else {
    children.push(
      ui.text("Answer in its pane.", {
        key: key + "-question-empty",
        size: 13,
        color: "text-weak",
      }),
    )
  }

  const optChildren: UiNode[] = []
  if (prompt.review) {
    for (let i = 0; i < optionShown.length; i++) {
      const o = optionShown[i]
      optChildren.push(
        ui.button({
          key: key + "-review-" + o.key + "-" + i,
          text: o.label || o.key || "Option " + (i + 1),
          variant: o.key === "1" ? "primary" : "ghost",
          size: "small",
          disabled: busy,
          pressed: !!sentKey && sentKey === o.key,
          onPress: bind(view, () => {
            if (busy) return
            return actions.answer(o.key)
          }),
        }),
      )
    }
  } else if (prompt.several) {
    const chosen = Array.isArray(state.chosen)
      ? state.chosen.map((k) => toText(k))
      : Array.isArray(prompt.checked)
        ? prompt.checked.map((k) => toText(k))
        : []
    for (let i = 0; i < optionShown.length; i++) {
      const o = optionShown[i]
      optChildren.push(
        ui.checkbox({
          key: key + "-check-" + o.key + "-" + i,
          text: o.label || o.key || "Option " + (i + 1),
          checked: chosen.indexOf(o.key) >= 0,
          disabled: busy,
          onChange: bind(view, () => {
            if (busy) return
            return actions.choose(o.key)
          }),
        }),
      )
    }
    const chosenCount = chosen.length
    let severalNote = chosenCount
      ? "Those checked here are checked in its pane, then submitted."
      : "Check one or more, then Submit."
    if (busy) {
      severalNote = sentKey
        ? "Pressed " + sentKey + " in its pane: the chat goes on when it does."
        : "Pressing the checked options in its pane…"
    }
    optChildren.push(
      ui.row({ key: key + "-several-foot", gap: 6, align: "center", wrap: true }, [
        ui.button({
          key: key + "-submit",
          text: "Submit",
          variant: "primary",
          size: "small",
          disabled: chosenCount === 0 || busy,
          onPress: bind(view, () => {
            if (busy || chosenCount === 0) return
            return actions.submitSeveral()
          }),
        }),
        ui.text(severalNote, {
          key: key + "-several-note",
          size: 12,
          color: "text-weak",
        }),
      ]),
    )
  } else {
    for (let i = 0; i < optionShown.length; i++) {
      const o = optionShown[i]
      optChildren.push(
        ui.button({
          key: key + "-option-" + o.key + "-" + i,
          text: (o.key || i + 1) + "  " + (o.label || "Option"),
          variant: "outline",
          disabled: busy,
          pressed: !!sentKey && sentKey === o.key,
          onPress: bind(view, () => {
            if (busy) return
            return actions.answer(o.key)
          }),
        }),
      )
    }
  }
  if (!optionShown.length) {
    optChildren.push(
      ui.text("This prompt lists no options.", {
        key: key + "-no-options",
        size: 12,
        color: "text-weak",
      }),
    )
  }
  children.push(ui.col({ key: key + "-options", gap: 4, w: "full" }, optChildren))

  if (!prompt.several) {
    let foot = "Its option is pressed in its pane."
    if (sentKey) foot = "Pressed " + sentKey + " in its pane: the chat goes on when it does."
    else if (state.promptSending) foot = "Pressing the option in its pane…"
    else if (prompt.review) foot = "As its pane asks"
    children.push(
      ui.text(foot, {
        key: key + "-foot",
        size: 12,
        color: "text-weak",
      }),
    )
  }
  if (prompt.draft) {
    children.push(
      ui.text("Tell it what to do instead", {
        key: key + "-draft-hint",
        size: 12,
        color: "text-weak",
      }),
    )
  }
  return ui.box(
    {
      key,
      role: "region",
      label: idText + " needs your answer",
      fill: "surface-1",
      border: "border-base",
      radius: 10,
      px: 10,
      py: 8,
      gap: 6,
      w: "full",
    },
    children,
  )
}

function promptNodes(
  state: ChatState,
  view: View,
  actions: ChatActions,
  keyPrefix: string,
  target: Target | undefined,
): UiNode[] {
  const out: UiNode[] = []
  if (state.promptLoading) {
    out.push(
      ui.text("Checking its prompt…", {
        key: keyPrefix + "-loading",
        size: 12,
        color: "text-weak",
      }),
    )
  }
  if (state.promptError) {
    out.push(
      ui.text(clip(toText(state.promptError), 2000), {
        key: keyPrefix + "-error",
        size: 12,
        color: "status-danger",
        role: "alert",
        selectable: true,
      }),
    )
  }
  const prompt = state.prompt
  if (!prompt || typeof prompt !== "object") return out
  const expected = expectedPromptWho(state)
  if (toText(prompt.who) !== expected) {
    const who = toText(prompt.who) || "agent"
    const canSelect = (who === "worker" || who === "reviewer") && !!target
    const mismatchChildren: UiNode[] = [
      ui.text("Its " + who + " is at a prompt: answer it in the " + who + "'s chat", {
        key: keyPrefix + "-mismatch-text",
        size: 12,
        color: "text-base",
        selectable: true,
      }),
    ]
    if (canSelect && target) {
      mismatchChildren.push(
        ui.button({
          key: keyPrefix + "-mismatch-open",
          text: "Open the " + who + "'s chat",
          size: "small",
          variant: "outline",
          onPress: bind(view, () =>
            actions.select({ repo: target.repo, id: target.id, who: who as "worker" | "reviewer" }),
          ),
        }),
      )
    }
    out.push(
      ui.box(
        {
          key: keyPrefix + "-mismatch",
          role: "region",
          label: "Its " + who + " is at a prompt",
          fill: "status-warning-bg",
          border: "border-weak",
          radius: 8,
          px: 10,
          py: 8,
          gap: 6,
          w: "full",
        },
        mismatchChildren,
      ),
    )
    return out
  }
  out.push(promptCardNode(state, view, actions, keyPrefix + "-card", prompt, target))
  return out
}

function askCardNode(
  state: ChatState,
  view: View,
  actions: ChatActions,
  key: string,
  target: Target | undefined,
  item: ChatState["item"],
): UiNode {
  const ask = state.ask
  const why = ask ? toText(ask.why) : ""
  const coordinator = (item && toText(item.coordinator)) || "the coordinator"
  const taskId = (target && toText(target.id)) || (item && toText(item.id)) || "this task"
  const canReply = !!state.writable && !!toText(state.draft).trim()
  return ui.box(
    {
      key,
      role: "region",
      label: "Coordinator asks about " + taskId,
      fill: "surface-1",
      border: "border-base",
      radius: 10,
      px: 10,
      py: 8,
      gap: 6,
      w: "full",
    },
    [
      ui.text(coordinator + " asks about " + taskId, {
        key: key + "-title",
        size: 13,
        weight: "semibold",
        color: "text-strong",
      }),
      ...(why
        ? textLines(clip(why, 8000), { size: 13, color: "text-base", selectable: true }, key + "-why")
        : [
            ui.text("Answer the coordinator's question.", {
              key: key + "-why-empty",
              size: 13,
              color: "text-weak",
            }),
          ]),
      ui.text("Reply to the coordinator", {
        key: key + "-reply-title",
        size: 12,
        weight: "medium",
        color: "text-weak",
      }),
      ui.row({ key: key + "-reply-row", gap: 6, align: "center", wrap: true }, [
        ui.button({
          key: key + "-reply",
          text: "Reply",
          variant: "primary",
          size: "small",
          disabled: !canReply,
          help: "Send this reply to " + coordinator,
          onPress: bind(view, () => {
            if (!canReply) return
            return actions.sendReply()
          }),
        }),
        ui.text("Uses the message box below.", {
          key: key + "-reply-hint",
          size: 11,
          color: "text-weak",
        }),
      ]),
      ui.text("Goes to " + coordinator + ", not to " + taskId + "'s worker.", {
        key: key + "-note",
        size: 11,
        color: "text-weak",
      }),
    ],
  )
}

function queuedItemNode(
  item: ChatItem,
  key: string,
  state: ChatState,
  actions: ChatActions,
  view: View,
): UiNode {
  const disabled = !state.writable
  // A reviewer's chat's box tells its worker, but a message queued in the
  // reviewer's own pane has no Send now button (docs/web.md, Send now).
  const reviewerPane = !!state.target && state.target.who === "reviewer" && !state.coordinator
  const children: UiNode[] = [queuedBase(item, key + "-base")]
  if (!reviewerPane) {
    children.push(
      ui.row({ key: key + "-now-row", gap: 6, align: "center", wrap: true }, [
        ui.button({
          key: key + "-now",
          text: "Send now",
          size: "small",
          variant: "outline",
          disabled,
          help: NOW_DOES,
          onPress: bind(view, () => {
            if (disabled) return
            return actions.sendQueuedNow(item)
          }),
        }),
      ]),
    )
  }
  return ui.col({ key, gap: 4, w: "full" }, children)
}

function headerNode(
  state: ChatState,
  view: View,
  actions: ChatActions,
  target: Target,
  coordinator: boolean,
): UiNode {
  const item = state.item
  const chat = state.chat
  const refreshDisabled =
    !!state.loading || (!!chat && (chat.refreshing === true || chat.status === "loading"))
  const role = coordinator ? "Coordinator" : target.who === "reviewer" ? "Reviewer" : "Worker"
  const children: UiNode[] = [
    ui.row({ key: "chat-header-top", gap: 8, align: "center", wrap: true, w: "full" }, [
      ui.text(chatTitle(state), {
        key: "chat-title",
        size: 16,
        weight: "semibold",
        color: "text-strong",
        grow: 1,
        truncate: true,
        selectable: true,
      }),
      ui.button({
        key: "chat-refresh",
        text: "Refresh",
        size: "small",
        variant: "ghost",
        disabled: refreshDisabled,
        onPress: bind(view, () => {
          if (refreshDisabled) return
          return actions.refresh()
        }),
      }),
      ui.button({
        key: "chat-review",
        text: "Review",
        size: "small",
        variant: "outline",
        onPress: bind(view, () => actions.openReview()),
      }),
      ui.button({
        key: "chat-open-web",
        text: "Open web",
        size: "small",
        variant: "outline",
        onPress: bind(view, () => actions.openWeb()),
      }),
    ]),
    ui.row({ key: "chat-meta", gap: 6, align: "center", wrap: true, w: "full" }, [
      ui.text(target.repo + "/" + target.id, {
        key: "chat-target",
        size: 12,
        color: "text-weak",
        selectable: true,
      }),
      ui.text(role, {
        key: "chat-role",
        size: 11,
        weight: "semibold",
        color: coordinator ? "text-weak" : target.who === "reviewer" ? "status-info" : "text-weak",
      }),
      ...(item && toText(item.status)
        ? [
            ui.text("Status: " + toText(item.status), {
              key: "chat-status",
              size: 12,
              color: "text-weak",
            }),
          ]
        : []),
      ...(item && item.group === "done"
        ? [
            ui.text("Closed", {
              key: "chat-closed",
              size: 11,
              color: "text-weak",
            }),
          ]
        : []),
    ]),
  ]
  if (!coordinator) {
    const workerActive = target.who === "worker"
    const reviewerActive = target.who === "reviewer"
    children.push(
      ui.row({ key: "chat-who", gap: 6, align: "center", wrap: true, role: "group", label: "Who to talk to" }, [
        ui.button({
          key: "chat-who-worker",
          text: "Worker",
          size: "small",
          variant: workerActive ? "primary" : "outline",
          pressed: workerActive,
          disabled: workerActive,
          onPress: bind(view, () => {
            if (workerActive) return
            actions.select({ repo: target.repo, id: target.id, who: "worker" })
          }),
        }),
        ui.button({
          key: "chat-who-reviewer",
          text: "Reviewer",
          size: "small",
          variant: reviewerActive ? "primary" : "outline",
          pressed: reviewerActive,
          disabled: reviewerActive,
          onPress: bind(view, () => {
            if (reviewerActive) return
            actions.select({ repo: target.repo, id: target.id, who: "reviewer" })
          }),
        }),
      ]),
    )
  }
  const indicators: UiNode[] = []
  if (state.loading) {
    indicators.push(
      ui.text("Loading…", {
        key: "chat-ind-loading",
        size: 11,
        color: "text-weak",
      }),
    )
  }
  if (chat && chat.refreshing) {
    indicators.push(
      ui.text("Refreshing…", {
        key: "chat-ind-refreshing",
        size: 11,
        color: "text-weak",
      }),
    )
  }
  if (chat && chat.stale) {
    indicators.push(
      ui.text("This chat may be out of date.", {
        key: "chat-ind-stale",
        size: 11,
        color: "status-warning",
      }),
    )
  }
  if (indicators.length) {
    children.push(ui.row({ key: "chat-indicators", gap: 8, align: "center", wrap: true }, indicators))
  }
  return ui.col({ key: "chat-header", gap: 6, w: "full" }, children)
}

function composerNode(
  state: ChatState,
  view: View,
  actions: ChatActions,
  editor: Editor | undefined,
  target: Target,
  coordinator: boolean,
  expectedWho: "worker" | "reviewer" | "coordinator",
  queuedCount: number,
): UiNode {
  const item = state.item
  const rawDraft =
    editor && typeof editor.Text === "function" ? editor.Text() : (state as { draft?: unknown }).draft
  const draft = typeof rawDraft === "string" ? rawDraft : ""
  const closed =
    !item ||
    item.group === "done" ||
    /^(closed|finished|done|cancelled|dropped)$/i.test(toText(item.status).trim())
  const writable = !!state.writable && !closed
  const prompt = state.prompt
  const promptActive = !!(prompt && typeof prompt === "object" && toText(prompt.who) === expectedWho)
  const fieldOff = !writable || promptActive
  const reviewerTask = !coordinator && target.who === "reviewer"
  const promptDraft = !!(promptActive && prompt && prompt.draft)
  let placeholder: string
  if (promptDraft) placeholder = "Tell it what to do instead"
  else if (coordinator) placeholder = "Message " + target.id + ", " + target.repo + "'s coordinator"
  else placeholder = "Message " + target.id + "'s worker"

  const working = !!(item && toText(item.status).trim().toLowerCase() === "working")
  let stopHint = ""
  if (!writable) stopHint = "It isn't running: there's nothing to type to."
  else if (promptActive) stopHint = "Answer the card above first."
  const keyHint = working
    ? "⌘⏎ queues · Send now takes it in at once" + (reviewerTask ? " to its worker" : "")
    : "⌘⏎ sends" + (reviewerTask ? " to its worker" : "")

  const currentValue = (): string => {
    const cur = editor && typeof editor.Text === "function" ? editor.Text() : (state as { draft?: unknown }).draft
    return typeof cur === "string" ? cur : ""
  }
  const canSend = !fieldOff && draft.trim().length > 0
  const submit = (text: string, now: boolean) => {
    const value = typeof text === "string" ? text : ""
    if (fieldOff || !value.trim()) return
    if (now) return actions.send(value, { now: true })
    return actions.send(value)
  }

  const field: UiNode = editor
    ? ui.field({
        key: "chat-composer-field",
        editor,
        placeholder,
        label: placeholder,
        multiline: true,
        disabled: fieldOff,
        help: stopHint || keyHint,
        onSubmit: bind(view, (event: UiEvent) => {
          if (fieldOff) return
          const text = event && typeof event.text === "string" ? event.text : currentValue()
          if (!text || !text.trim()) return
          return submit(text, false)
        }),
      })
    : ui.box(
        {
          key: "chat-composer-fallback",
          fill: "surface-2",
          border: "border-base",
          radius: 8,
          px: 10,
          py: 8,
          gap: 2,
          w: "full",
          label: placeholder,
        },
        [
          ui.text(draft ? clip(draft, 4000) : placeholder, {
            key: "chat-composer-fallback-text",
            size: 13,
            color: draft ? "text-base" : "text-weaker",
            selectable: !!draft,
          }),
        ],
      )

  const actionRow: UiNode[] = [
    ui.button({
      key: "composer-send",
      text: "Send",
      variant: "primary",
      size: "small",
      disabled: !canSend,
      help: "Send this message",
      onPress: bind(view, () => {
        if (!canSend) return
        return submit(currentValue(), false)
      }),
    }),
    ui.button({
      key: "composer-send-now",
      text: "Send now",
      variant: "outline",
      size: "small",
      disabled: !canSend,
      help: NOW_DOES,
      onPress: bind(view, () => {
        if (!canSend) return
        return submit(currentValue(), true)
      }),
    }),
  ]
  const sendAllDisabled = queuedCount === 0 || !state.writable
  actionRow.push(
    ui.button({
      key: "composer-send-all-now",
      text: "Send all now",
      variant: "ghost",
      size: "small",
      disabled: sendAllDisabled,
      help: queuedCount ? "Send all " + queuedCount + " queued messages now." : "Nothing is queued to send now.",
      onPress: bind(view, () => {
        if (sendAllDisabled) return
        return actions.sendNowAll()
      }),
    }),
  )

  const hintChildren: UiNode[] = []
  if (stopHint) {
    hintChildren.push(
      ui.text(stopHint, {
        key: "composer-stop-hint",
        size: 12,
        color: "status-warning",
      }),
    )
  } else {
    hintChildren.push(
      ui.text(keyHint, {
        key: "composer-key-hint",
        size: 11,
        color: "text-weak",
      }),
    )
  }
  if (reviewerTask) {
    hintChildren.push(
      ui.text("Goes to its worker", {
        key: "composer-worker-hint",
        size: 11,
        color: "text-weak",
      }),
    )
  }
  if (visibleSends(state.sends, state).some((s) => s.state === "refused" || s.state === "unknown")) {
    hintChildren.push(
      ui.text("Retry sends it again; Edit puts its words back in the box.", {
        key: "composer-retry-hint",
        size: 11,
        color: "text-weak",
      }),
    )
  }
  if (state.error) {
    hintChildren.push(
      ui.text(clip(toText(state.error), 2000), {
        key: "composer-error",
        size: 12,
        color: "status-danger",
        role: "alert",
        selectable: true,
      }),
    )
  }
  return ui.col({ key: "chat-composer", gap: 6, w: "full" }, [
    field,
    ui.row({ key: "chat-composer-actions", gap: 6, align: "center", wrap: true }, actionRow),
    ui.col({ key: "chat-composer-hints", gap: 2, w: "full" }, hintChildren),
  ])
}

/**
 * Render the chat panel from a ChatState. Pure presentation: no network, timers,
 * module state or DOM APIs. `editor` is the native composer's Editor created by
 * chat.ts via ctx.CreateEditor; when omitted a plain fallback box shows the draft.
 */
export function renderChat(view: View, state: ChatState, actions: ChatActions, editor?: Editor): UiNode {
  const target = state && state.target
  if (!target) {
    return ui.col(
      {
        key: "bullpen-chat",
        gap: 8,
        w: "full",
        h: "full",
        pad: 10,
        fill: "bg-base",
        color: "text-base",
      },
      [
        ui.col({ key: "chat-empty", gap: 8, pad: 10, w: "full" }, [
          ui.text("Pick a task or coordinator in Bullpen.", {
            key: "chat-empty-title",
            size: 14,
            weight: "medium",
            color: "text-strong",
          }),
          ui.text("Select one in the panel or Mission to read its chat.", {
            key: "chat-empty-help",
            size: 12,
            color: "text-weak",
          }),
          ui.button({
            key: "chat-empty-open",
            text: "Open Mission",
            variant: "outline",
            size: "small",
            onPress: bind(view, () => actions.openWeb()),
          }),
        ]),
      ],
    )
  }

  const item = state.item
  const coordinator = isCoordinator(state)
  const expectedWho = expectedPromptWho(state)
  const chat = state.chat
  const chatOk = !!(chat && chat.status === "ok")
  const items = chatOk && Array.isArray(chat.items) ? chat.items : []
  const queuedCount =
    target.who === "reviewer" ? 0 : items.filter((it) => it && it.kind === "queued" && !it.gone).length

  const body: UiNode[] = []
  if (!chat || chat.status === "loading" || chat.status === "idle") {
    body.push(
      ui.text("Reading its chat…", {
        key: "chat-reading",
        size: 13,
        color: "text-weak",
      }),
    )
  } else if (chat.status === "error") {
    const refreshDisabled = !!state.loading || chat.refreshing === true
    body.push(
      ui.box(
        {
          key: "chat-error",
          fill: "status-danger-bg",
          border: "border-weak",
          radius: 8,
          px: 10,
          py: 8,
          gap: 6,
          w: "full",
          role: "alert",
        },
        [
          ui.text("This chat can't be read", {
            key: "chat-error-title",
            size: 13,
            weight: "semibold",
            color: "status-danger",
            selectable: true,
          }),
          ui.text(clip(toText(chat.error) || "The server didn't answer.", 4000), {
            key: "chat-error-text",
            size: 12,
            color: "status-danger",
            selectable: true,
          }),
          ui.button({
            key: "chat-error-retry",
            text: "Retry",
            size: "small",
            variant: "outline",
            disabled: refreshDisabled,
            onPress: bind(view, () => {
              if (refreshDisabled) return
              return actions.refresh()
            }),
          }),
        ],
      ),
    )
  } else {
    if (chat.more) {
      const earlierDisabled = !!chat.loadingEarlier
      body.push(
        ui.row({ key: "chat-earlier-row", gap: 6, align: "center", wrap: true }, [
          ui.button({
            key: "chat-earlier",
            text: "Earlier",
            size: "small",
            variant: "outline",
            disabled: earlierDisabled,
            onPress: bind(view, () => {
              if (earlierDisabled) return
              return actions.loadEarlier()
            }),
          }),
          ...(chat.loadingEarlier
            ? [
                ui.text("Loading earlier…", {
                  key: "chat-earlier-loading",
                  size: 11,
                  color: "text-weak",
                }),
              ]
            : []),
        ]),
      )
    }
    if (chat.earlierError) {
      body.push(
        ui.text(clip(toText(chat.earlierError), 2000), {
          key: "chat-earlier-error",
          size: 12,
          color: "status-danger",
          selectable: true,
        }),
      )
    }
    if (chat.source === "title") {
      body.push(
        ui.text("Found by its title, so this may be an earlier conversation.", {
          key: "chat-source-title",
          size: 12,
          color: "text-weak",
        }),
      )
    }
    if (chat.source === "none" || items.length === 0) {
      const why =
        toText(chat.why) ||
        (chat.source === "none"
          ? "Its transcript wasn't found: it may not have started, or it isn't Claude Code."
          : "Nothing has been said yet.")
      body.push(
        ui.col({ key: "chat-empty-state", gap: 4, py: 8, w: "full" }, [
          ui.text("No chat to show", {
            key: "chat-empty-state-title",
            size: 13,
            weight: "semibold",
            color: "text-strong",
          }),
          ui.text(clip(why, 2000), {
            key: "chat-empty-state-why",
            size: 12,
            color: "text-weak",
            selectable: true,
          }),
        ]),
      )
    }
    const shown = items.slice(Math.max(0, items.length - MAX_RENDERED_ITEMS))
    if (items.length > shown.length) {
      body.push(
        ui.text("Showing the latest " + shown.length + " of " + items.length + " items.", {
          key: "chat-items-omitted",
          size: 11,
          color: "text-weaker",
        }),
      )
    }
    const startIndex = items.length - shown.length
    for (let i = 0; i < shown.length; i++) {
      const it = shown[i]
      if (!it || typeof it !== "object") continue
      const index = startIndex + i
      const key = itemKey(it, "-" + index)
      if (it.kind === "queued") body.push(queuedItemNode(it, key, state, actions, view))
      else body.push(buildChatItem(it, key))
    }
  }

  const sends = visibleSends(state.sends, state)
  for (let i = 0; i < sends.length; i++) {
    const s = sends[i]
    body.push(sendNode(s, "send-" + toText(String(s.id)) + "-" + i, view, actions, state, editor))
  }
  if (!body.length) {
    body.push(
      ui.text("Nothing has been said yet.", {
        key: "chat-body-empty",
        size: 12,
        color: "text-weak",
      }),
    )
  }

  const scroll = ui.col(
    {
      key: "chat-scroll",
      w: "full",
      grow: 1,
      minH: 120,
      gap: 6,
      scrollY: true,
      stickBottom: true,
      px: 2,
      py: 2,
    },
    body,
  )

  const cards: UiNode[] = []
  if (state.ask && typeof state.ask === "object") {
    cards.push(askCardNode(state, view, actions, "ask-card", target, item))
  }
  cards.push(...promptNodes(state, view, actions, "prompt", target))

  const children: UiNode[] = [
    headerNode(state, view, actions, target, coordinator),
    scroll,
    ...(cards.length ? [ui.col({ key: "chat-cards", gap: 6, w: "full" }, cards)] : []),
    composerNode(state, view, actions, editor, target, coordinator, expectedWho, queuedCount),
  ]
  return ui.col(
    {
      key: "bullpen-chat",
      gap: 8,
      w: "full",
      h: "full",
      pad: 10,
      fill: "bg-base",
      color: "text-base",
    },
    children,
  )
}
