import ui from "@opencode/ui"
import type { ChatActions, ChatState } from "./chat-wire"
import { MAX_RENDERED_ITEMS, bind, clip, isCoordinator, itemKey, toText } from "./chat-render-kit"
import { buildChatItem } from "./chat-render-items"
import { askCardNode, expectedPromptWho, promptNodes, queuedItemNode, sendNode, visibleSends } from "./chat-render-cards"
import { composerNode, headerNode } from "./chat-render-chrome"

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
    if (chat.historyFull) {
      body.push(ui.button({
        key: "chat-history-web",
        text: "View earlier messages in Bullpen web",
        size: "small",
        variant: "outline",
        onPress: bind(view, () => actions.openWeb()),
      }))
    } else if (chat.more) {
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
    const shown = chat.paged ? items : items.slice(-MAX_RENDERED_ITEMS)
    if (items.length > shown.length) {
      body.push(
        ui.text("Showing the latest " + shown.length + " of " + items.length + " items.", {
          key: "chat-items-omitted",
          size: 11,
          color: "text-weaker",
        }),
      )
    }
    // Keys go by the item, not its place, so older items coming or going moves no other.
    const times = new Map<string, number>()
    for (let i = 0; i < shown.length; i++) {
      const it = shown[i]
      if (!it || typeof it !== "object") continue
      const nth = times.get(it.id) || 0
      times.set(it.id, nth + 1)
      const key = itemKey(it, "-" + nth)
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

export {
  MAX_OPTION_COUNT,
  MAX_QUESTION_COUNT,
  MAX_RENDERED_ITEMS,
  MAX_TOOL_CALLS,
  clock,
} from "./chat-render-kit"
export { renderChatItem } from "./chat-render-items"
export { chatTitle, expectedPromptWho, visibleSends } from "./chat-render-cards"
