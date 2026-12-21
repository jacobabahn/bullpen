import ui from "@opencode/ui"
import type { ChatItem } from "./chat-wire"
import {
  MAX_ASKED_LINES,
  MAX_CALL_TEXT,
  MAX_OPTION_COUNT,
  MAX_QUESTION_COUNT,
  MAX_TEXT_CHARS,
  MAX_TOOL_CALLS,
  bubble,
  clip,
  clock,
  formatDuration,
  itemKey,
  itemParts,
  metaRow,
  normalizePromptOption,
  optionParts,
  sentence,
  textLines,
  toText,
  upperFirst,
} from "./chat-render-kit"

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

export function queuedBase(item: ChatItem, key: string): UiNode {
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

export function buildChatItem(item: ChatItem, key: string): UiNode {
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
