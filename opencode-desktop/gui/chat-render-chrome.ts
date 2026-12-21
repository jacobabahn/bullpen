import ui from "@opencode/ui"
import type { ChatActions, ChatState } from "./chat-wire"
import type { Target } from "./shared"
import { NOW_DOES, bind, clip, toText } from "./chat-render-kit"
import { chatTitle, visibleSends } from "./chat-render-cards"

export function headerNode(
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

export function composerNode(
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
