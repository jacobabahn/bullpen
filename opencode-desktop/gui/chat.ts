import type { Bridge, Feature } from "./shared"
import { createChatController } from "./chat-wire"
import type { ChatActions, ChatController } from "./chat-wire"
import { renderChat } from "./chat-render"

/**
 * Install the Bullpen conversation panel: one native panel per window for the
 * selected task or coordinator, with prompts and a separate tell/say/reply composer.
 * Selection and navigation stay in the shell; this feature only reads Bridge.
 */
export const installChat: Feature = (ctx, bridge) => {
  const changed = ctx.CreateSignal()
  const services = ctx.services as unknown as {
    Layout?: { OpenPanel?: (id: string) => void }
    Toast?: { Info?: (title: string, detail?: string) => void; Error?: (title: string, detail?: string) => void }
  }
  const notify = (message: string, bad?: boolean) => {
    if (ctx.options.notifications !== true || !message) return
    try {
      if (bad) services.Toast?.Error?.(message)
      else services.Toast?.Info?.(message)
    } catch {
      // A missing toast service must not break the composer or its state.
    }
  }

  let editing = false
  const visible = () => {
    const layout = ctx.services.Layout
    // A narrow window has no side region to ask about: its view is drawn in the switcher.
    if (typeof layout?.PanelState !== "function" || layout.Narrow?.() === true) return true
    const state = layout.PanelState("chat")
    return state === undefined || state === "visible"
  }
  const controller: ChatController = createChatController(bridge, { notify, visible })
  const editor = ctx.CreateEditor("")
  const editorConnection = editor.Changed.Connect((text: string) => {
    editing = true
    controller.actions.setDraft(text)
    editing = false
  })

  const syncDraft = () => {
    if (editing) return
    const draft = controller.getState().draft || ""
    if (editor.Text() !== draft) editor.SetText(draft)
  }

  const connection = controller.subscribe(() => {
    syncDraft()
    changed.Fire()
  })
  syncDraft()

  const actions: ChatActions = {
    ...controller.actions,
    openReview: () => {
      try {
        const open = services.Layout?.OpenPanel
        if (typeof open === "function") open.call(services.Layout, "review")
      } catch (error) {
        notify(error instanceof Error ? error.message : "Review isn't available.", true)
      }
    },
    openWeb: () => {
      const target = controller.getState().target
      try {
        if (target) bridge.openWeb(target)
        else bridge.openWeb()
      } catch (error) {
        notify(error instanceof Error ? error.message : "Couldn't open Bullpen web.", true)
      }
    },
  }

  ctx.AddPanel({
    id: "chat",
    title: "Chat",
    description: "Bullpen conversation and prompts",
    mobile: { title: "Chat", order: 20, kind: "tab" },
    onFocus: () => controller.sync(),
    render: view => {
      // Reading these versions ties the memo to selection, state and typing changes.
      const version = `${changed.Version()}:${editor.Version()}`
      return view.Memo("bullpen-chat", version, () =>
        renderChat(view, controller.getState(), actions, editor),
      )
    },
  })

  try {
    ctx.Disposing.Connect(() => {
      connection()
      editorConnection.Disconnect()
      controller.dispose()
    })
  } catch {
    // Disposing is optional in a scratch host; contributions still withdraw with the half.
  }
}
