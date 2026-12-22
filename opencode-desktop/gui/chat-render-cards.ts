import ui from "@opencode/ui"
import type { ChatActions, ChatItem, ChatState, PromptCard, SendRecord } from "./chat-wire"
import type { Target } from "./shared"
import {
  NOW_DOES,
  MAX_ASKED_LINES,
  MAX_CALL_TEXT,
  isCoordinator,
  MAX_OPTION_COUNT,
  bind,
  clip,
  clock,
  itemKey,
  normalizePromptOption,
  sentence,
  textLines,
  toText,
} from "./chat-render-kit"
import { queuedBase } from "./chat-render-items"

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

export function sendNode(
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
            return actions.answer(o.key, prompt.id)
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
            return actions.choose(o.key, prompt.id)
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
            return actions.submitSeveral(prompt.id)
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
            return actions.answer(o.key, prompt.id)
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

export function promptNodes(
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

export function askCardNode(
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

export function queuedItemNode(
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
